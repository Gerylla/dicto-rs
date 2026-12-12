//! `dicto lsp` – ein kleiner Language Server (LSP über stdin/stdout).
//!
//! Kann: Fehler beim Tippen anzeigen (auch über mehrere Dateien mit `use`), Dateien formatieren und beim
//! Darüberfahren zeigen, was in einer Variable oder Liste steckt.
//! Funktioniert mit jedem Editor, der LSP spricht – VS Code (Erweiterung in `editors/vscode`), Neovim, Helix, Zed …
//!
//! Ist eine Datei per `use` in eine `app.dicto` eingebunden, wird das ganze Programm geprüft – so kennt der
//! Editor auch Bausteine und Variablen aus den anderen Dateien.

use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use dicto::i18n;

const MAX_MESSAGE: usize = 32 * 1024 * 1024;

pub fn run() -> i32 {
    let mut input = io::BufReader::new(io::stdin().lock());
    let mut s = Lsp { docs: HashMap::new(), shutdown: false };
    loop {
        let msg = match read_message(&mut input) {
            Ok(Some(m)) => m,
            Ok(None) | Err(_) => return if s.shutdown { 0 } else { 1 },
        };
        let Ok(msg) = serde_json::from_slice::<Value>(&msg) else { continue };
        if let Some(code) = s.handle(&msg) {
            return code;
        }
    }
}

struct Lsp {
    /// Offene Dokumente: URI → aktueller Text
    docs: HashMap<String, String>,
    shutdown: bool,
}

impl Lsp {
    /// Liefert `Some(exitcode)`, wenn der Server beendet werden soll.
    fn handle(&mut self, msg: &Value) -> Option<i32> {
        let method = msg["method"].as_str().unwrap_or("");
        let id = msg.get("id").cloned();
        let params = &msg["params"];
        match method {
            "initialize" => {
                if std::env::var("DICTO_LANG").is_err()
                    && let Some(locale) = params["locale"].as_str()
                {
                    i18n::set_lang(i18n::parse(locale));
                }
                reply(
                    id,
                    json!({
                        "capabilities": {
                            "textDocumentSync": { "openClose": true, "change": 1, "save": true },
                            "documentFormattingProvider": true,
                            "hoverProvider": true
                        },
                        "serverInfo": { "name": "dicto", "version": env!("CARGO_PKG_VERSION") }
                    }),
                );
            }
            "shutdown" => {
                self.shutdown = true;
                reply(id, Value::Null);
            }
            "exit" => return Some(if self.shutdown { 0 } else { 1 }),
            "textDocument/didOpen" => {
                let doc = &params["textDocument"];
                if let (Some(uri), Some(text)) = (doc["uri"].as_str(), doc["text"].as_str()) {
                    self.docs.insert(uri.to_string(), text.to_string());
                    self.publish_all();
                }
            }
            "textDocument/didChange" => {
                let uri = params["textDocument"]["uri"].as_str().unwrap_or("");
                if let Some(text) =
                    params["contentChanges"].as_array().and_then(|c| c.last()).and_then(|c| c["text"].as_str())
                {
                    self.docs.insert(uri.to_string(), text.to_string());
                    self.publish_all();
                }
            }
            "textDocument/didSave" => self.publish_all(),
            "textDocument/didClose" => {
                if let Some(uri) = params["textDocument"]["uri"].as_str() {
                    self.docs.remove(uri);
                    notify("textDocument/publishDiagnostics", json!({ "uri": uri, "diagnostics": [] }));
                    self.publish_all();
                }
            }
            "textDocument/hover" => {
                let uri = params["textDocument"]["uri"].as_str().unwrap_or("");
                let pos = &params["position"];
                let (line, character) =
                    (pos["line"].as_u64().unwrap_or(0) as usize, pos["character"].as_u64().unwrap_or(0) as usize);
                let result = self
                    .hover(uri, line, character)
                    .map_or(Value::Null, |md| json!({ "contents": { "kind": "markdown", "value": md } }));
                reply(id, result);
            }
            "textDocument/formatting" => {
                let uri = params["textDocument"]["uri"].as_str().unwrap_or("");
                let edits = match self.docs.get(uri).map(|t| (t, dicto::fmt::format(t))) {
                    Some((old, Ok(new))) if *old != new => {
                        let lines = old.split('\n').count();
                        json!([{ "range": { "start": { "line": 0, "character": 0 }, "end": { "line": lines, "character": 0 } }, "newText": new }])
                    }
                    _ => json!([]),
                };
                reply(id, edits);
            }
            _ => {
                // Unbekannte Anfragen beantworten, damit der Editor nicht wartet; Benachrichtigungen ignorieren.
                if id.is_some() && !method.starts_with("$/") {
                    write_message(
                        &json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("unsupported: {method}") } }),
                    );
                }
            }
        }
        None
    }

    /// Prüft alle offenen Dokumente – eine Änderung in einer Datei kann Fehler in einer anderen beheben.
    fn publish_all(&self) {
        let overrides: HashMap<PathBuf, String> =
            self.docs.iter().filter_map(|(uri, text)| Some((canonical(&uri_to_path(uri)?), text.clone()))).collect();
        for (uri, text) in &self.docs {
            let diagnostics = self.diagnose(uri, text, &overrides);
            notify("textDocument/publishDiagnostics", json!({ "uri": uri, "diagnostics": diagnostics }));
        }
    }

    /// Was steckt an dieser Stelle? Liest das ganze Programm (alle `use`-Dateien), damit auch Listen aus
    /// anderen Dateien erklärt werden.
    fn hover(&self, uri: &str, line: usize, character: usize) -> Option<String> {
        let text = self.docs.get(uri)?;
        let offset = byte_offset(text, line, character);
        let Some(path) = uri_to_path(uri).map(|p| canonical(&p)) else {
            let parts = [dicto::Part { name: "app.dicto".into(), src: text.clone(), path: None }];
            return dicto::hover::hover(&parts, 0, offset);
        };
        let overrides: HashMap<PathBuf, String> =
            self.docs.iter().filter_map(|(uri, text)| Some((canonical(&uri_to_path(uri)?), text.clone()))).collect();
        let (parts, _) = dicto::analyze_file(&find_main(&path), &overrides);
        match parts.iter().position(|p| p.path.as_ref() == Some(&path)) {
            Some(i) => dicto::hover::hover(&parts, i, offset),
            None => {
                let parts = [dicto::Part { name: "app.dicto".into(), src: text.clone(), path: Some(path) }];
                dicto::hover::hover(&parts, 0, offset)
            }
        }
    }

    fn diagnose(&self, uri: &str, text: &str, overrides: &HashMap<PathBuf, String>) -> Vec<Value> {
        let Some(path) = uri_to_path(uri).map(|p| canonical(&p)) else {
            // Ungespeichert (`untitled:`): nur diese Datei
            return match dicto::analyze(&[dicto::Part { name: "app.dicto".into(), src: text.into(), path: None }]) {
                Ok(_) => Vec::new(),
                Err(errs) => errs.iter().map(|(_, e)| diagnostic(text, e)).collect(),
            };
        };
        let main = find_main(&path);
        let (parts, errors) = dicto::analyze_file(&main, overrides);
        errors
            .iter()
            .filter(|(i, _)| parts.get(*i).and_then(|p| p.path.as_ref()) == Some(&path))
            .map(|(_, e)| diagnostic(text, e))
            .collect()
    }
}

/// Die Hauptdatei, zu der `path` gehört: eine `app.dicto` in diesem oder einem übergeordneten Ordner,
/// die die Datei (direkt oder über andere) per `use` einbindet. Sonst die Datei selbst.
fn find_main(path: &Path) -> PathBuf {
    let mut dir = path.parent();
    for _ in 0..6 {
        let Some(d) = dir else { break };
        let candidate = d.join("app.dicto");
        if candidate.is_file() {
            let candidate = canonical(&candidate);
            if candidate == path || dicto::source_files(&candidate).iter().any(|f| f == path) {
                return candidate;
            }
        }
        dir = d.parent();
    }
    path.to_path_buf()
}

fn canonical(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// Fehler → LSP-Diagnose. Positionen zählen in UTF-16-Einheiten, wie es LSP verlangt.
fn diagnostic(text: &str, e: &dicto::diag::Error) -> Value {
    let start = position(text, e.start);
    let end = position(text, e.end.max(e.start + 1));
    let mut message = e.msg.clone();
    if let Some(l) = &e.label
        && !e.msg.to_lowercase().contains(&l.to_lowercase())
    {
        message.push_str(&format!(" ({l})"));
    }
    if let Some(h) = &e.help {
        message.push_str("\n\n");
        message.push_str(h);
    }
    json!({ "range": { "start": start, "end": end }, "severity": 1, "source": "dicto", "message": message })
}

fn position(text: &str, byte: usize) -> Value {
    let mut byte = byte.min(text.len());
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    let before = &text[..byte];
    let line = before.matches('\n').count();
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let character: usize = text[line_start..byte].chars().map(char::len_utf16).sum();
    json!({ "line": line, "character": character })
}

/// LSP-Position (Zeile, UTF-16-Spalte) → Byte im Text
fn byte_offset(text: &str, line: usize, character: usize) -> usize {
    let line_start = text.split_inclusive('\n').take(line).map(str::len).sum::<usize>().min(text.len());
    let mut units = 0;
    for (i, c) in text[line_start..].char_indices() {
        if units >= character || c == '\n' {
            return line_start + i;
        }
        units += c.len_utf16();
    }
    text.len()
}

/// `file:///home/gery/a%20b.dicto` → `/home/gery/a b.dicto` (auch `file:///c%3A/…` unter Windows)
fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    let mut s = String::from_utf8(out).ok()?;
    // Windows: `/c:/Users/…` → `c:/Users/…`
    if s.len() > 2 && s.as_bytes()[0] == b'/' && s.as_bytes()[2] == b':' {
        s.remove(0);
    }
    Some(PathBuf::from(s))
}

fn read_message(r: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut len = None;
    let mut line = String::new();
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':')
            && k.eq_ignore_ascii_case("content-length")
        {
            len = v.trim().parse::<usize>().ok();
        }
    }
    let Some(len) = len.filter(|l| *l <= MAX_MESSAGE) else {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "missing Content-Length"));
    };
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    Ok(Some(body))
}

fn write_message(v: &Value) {
    let body = v.to_string();
    let mut out = io::stdout().lock();
    let _ = write!(out, "Content-Length: {}\r\n\r\n{body}", body.len());
    let _ = out.flush();
}

fn reply(id: Option<Value>, result: Value) {
    write_message(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
}

fn notify(method: &str, params: Value) {
    write_message(&json!({ "jsonrpc": "2.0", "method": method, "params": params }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adressen_und_positionen() {
        assert_eq!(
            uri_to_path("file:///home/gery/mein%20app/app.dicto"),
            Some(PathBuf::from("/home/gery/mein app/app.dicto"))
        );
        assert_eq!(uri_to_path("file:///c%3A/Users/x.dicto"), Some(PathBuf::from("c:/Users/x.dicto")));
        assert_eq!(uri_to_path("untitled:Untitled-1"), None);
        let text = "show \"ä😀\"\nshwo x";
        assert_eq!(position(text, text.find("shwo").unwrap()), json!({ "line": 1, "character": 0 }));
        // 😀 zählt in UTF-16 doppelt
        assert_eq!(position(text, text.find('"').unwrap() + 1 + "ä😀".len()), json!({ "line": 0, "character": 9 }));
        assert_eq!(byte_offset(text, 1, 0), text.find("shwo").unwrap());
        assert_eq!(byte_offset(text, 0, 9), text.find('"').unwrap() + 1 + "ä😀".len());
        assert_eq!(byte_offset(text, 1, 99), text.len());
        assert_eq!(byte_offset(text, 7, 0), text.len());
    }
}
