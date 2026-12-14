//! Hover im Editor: Was steckt in einem Namen? Zeigt für Variablen, Listen, Schleifenvariablen, Eingabefelder,
//! Bausteine und `checks`, woher der Wert kommt und was drin ist – feste Einträge, die Felder der Einträge
//! und bei `remember … from "datei.json"` den aktuellen Inhalt der Datei.
//!
//! Funktioniert auch, während die Datei gerade Fehler hat: Das Meiste wird direkt aus dem Text gelesen.

use std::path::Path;

use crate::ast::{Expr, Part as TextPart};
use crate::{Part, lexer, parser};

/// Höchstens so viele Einträge einer Liste zeigen
const MAX_ITEMS: usize = 12;
/// JSON-Dateien bis zu dieser Größe lesen
const MAX_JSON: u64 = 1024 * 1024;

/// Markdown für die Stelle `offset` (Byte) in Datei `file`, oder `None`, wenn es dort nichts zu erklären gibt.
pub fn hover(parts: &[Part], file: usize, offset: usize) -> Option<String> {
    let src = &parts.get(file)?.src;
    let (start, end) = word_at(src, offset)?;
    let word = &src[start..end];
    if word.chars().next()?.is_ascii_digit() || in_plain_text(src, start) {
        return None;
    }
    // `todo.done` – auf `done`: das Feld eines Eintrags
    if start > 0 && src.as_bytes()[start - 1] == b'.' {
        let (bs, _) = word_at(src, start - 1)?;
        return Some(tr!("**{word}** · Feld von `{}`", "**{word}** · field of `{}`", &src[bs..start - 1]));
    }
    let lower = word.to_lowercase();
    if parser::RESERVED.contains(&lower.as_str())
        || parser::STATEMENTS.contains(&lower.as_str())
        || parser::ACTIONS.contains(&lower.as_str())
    {
        return None;
    }
    // `description "…"` am Zeilenanfang ist der Befehl, nicht eine Variable gleichen Namens
    if parser::OPEN_STATEMENTS.contains(&lower.as_str())
        && src[..start].rsplit('\n').next().is_some_and(|l| l.trim().is_empty())
    {
        return None;
    }
    let lines = all_lines(parts);
    let here = lines.iter().position(|l| l.file == file && l.start <= offset && offset <= l.start + l.text.len());
    let program = parse(parts);

    if let Some(md) = state(word, &lines, parts, program.as_ref()) {
        return Some(md);
    }
    if let Some(md) = loop_var(word, &lines, here, parts, program.as_ref()) {
        return Some(md);
    }
    if let Some(md) = field_input(word, &lines) {
        return Some(md);
    }
    if let Some(md) = component(word, &lines) {
        return Some(md);
    }
    if lower == "checks" {
        return checks(&lines);
    }
    None
}

/// Eine Zeile mit der Datei, aus der sie stammt.
struct Line<'a> {
    file: usize,
    /// Zeilennummer in der Datei, ab 1
    no: usize,
    /// Byte-Position des Zeilenanfangs in der Datei
    start: usize,
    text: &'a str,
}

impl Line<'_> {
    fn indent(&self) -> usize {
        self.text.len() - self.text.trim_start().len()
    }
    /// Die Zeile ohne Kommentar und ohne Leerraum am Rand
    fn code(&self) -> &str {
        strip_comment(self.text).trim()
    }
}

fn all_lines(parts: &[Part]) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    for (file, p) in parts.iter().enumerate() {
        let mut start = 0;
        for (i, text) in p.src.split('\n').enumerate() {
            out.push(Line { file, no: i + 1, start, text: text.trim_end_matches('\r') });
            start += text.len() + 1;
        }
    }
    out
}

/// Das ganze Programm, falls es sich gerade lesen lässt.
fn parse(parts: &[Part]) -> Option<crate::ast::Program> {
    let mut text = String::new();
    for p in parts {
        text.push_str(&p.src);
        if !p.src.ends_with('\n') {
            text.push('\n');
        }
    }
    let lines = lexer::lines(&text).ok()?;
    parser::parse(&text, &lines).ok()
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Das Wort an `offset` (auch direkt dahinter, wie Editoren es meinen).
fn word_at(src: &str, offset: usize) -> Option<(usize, usize)> {
    let offset = offset.min(src.len());
    if !src.is_char_boundary(offset) {
        return None;
    }
    let start =
        src[..offset].char_indices().rev().take_while(|&(_, c)| is_word_char(c)).last().map_or(offset, |(i, _)| i);
    let end = offset + src[offset..].chars().take_while(|&c| is_word_char(c)).map(char::len_utf8).sum::<usize>();
    (start < end).then_some((start, end))
}

/// Steht `pos` in einem Text in Anführungszeichen (aber nicht in einem `{…}`-Platzhalter) oder in einem Kommentar?
fn in_plain_text(src: &str, pos: usize) -> bool {
    let line_start = src[..pos].rfind('\n').map_or(0, |i| i + 1);
    let (mut in_str, mut depth) = (false, 0);
    for c in src[line_start..pos].chars() {
        match c {
            '#' if !in_str => return true,
            '"' | '„' | '“' | '”' if depth == 0 => in_str = !in_str,
            '{' if in_str => depth += 1,
            '}' if in_str && depth > 0 => depth -= 1,
            _ => {}
        }
    }
    in_str && depth == 0
}

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' | '„' | '“' | '”' => in_str = !in_str,
            '#' if !in_str => return &line[..i],
            _ => {}
        }
    }
    line
}

/// Erstes Wort von `s` und der Rest
fn split_word(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    let end = s.find(|c: char| !is_word_char(c)).unwrap_or(s.len());
    (&s[..end], s[end..].trim_start())
}

fn same(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

fn line_ref(l: &Line, parts: &[Part]) -> String {
    if parts.len() == 1 {
        tr!("Zeile {}", "line {}", l.no)
    } else {
        tr!("{}, Zeile {}", "{}, line {}", parts[l.file].name, l.no)
    }
}

// ---------------------------------------------------------------- Variablen

/// `remember …` / `keep …`
fn state(word: &str, lines: &[Line], parts: &[Part], program: Option<&crate::ast::Program>) -> Option<String> {
    let (line, keep, rest) = lines.iter().find_map(|l| {
        let (verb, rest) = split_word(l.code());
        let keep = match verb {
            "remember" => false,
            "keep" => true,
            _ => return None,
        };
        let (name, rest) = split_word(rest);
        same(name, word).then_some((l, keep, rest))
    })?;
    let name = split_word(split_word(line.code()).1).0;
    let kept = if keep {
        tr!(" · bleibt im Browser gespeichert (`keep`)", " · stays saved in the browser (`keep`)")
    } else {
        String::new()
    };
    let mut md = tr!("**{name}**{kept} · {}", "**{name}**{kept} · {}", line_ref(line, parts));
    md.push_str("\n\n");

    let (how, value) = split_word(rest);
    if how == "from" {
        let (api, after) = split_word(value);
        if api == "api" {
            md.push_str(&tr!("Antwort der API {}", "Answer of the API {}", after.trim()));
        } else {
            let file = value.trim().trim_matches(|c| c == '"' || c == '„' || c == '“');
            md.push_str(&tr!("Geladen aus `{file}`", "Loaded from `{file}`"));
            if !file.contains('{') && !file.contains("://") {
                let dir = parts[line.file].path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
                if let Some(dir) = dir {
                    md.push_str(&json_preview(&dir.join(file)));
                }
            }
        }
    } else {
        let items =
            program.and_then(|p| p.state.iter().find(|s| same(&s.name, name))).and_then(|s| describe_init(&s.init));
        match items {
            Some(text) => md.push_str(&text),
            None => md.push_str(&tr!("Startwert: `{}`", "Starts as `{}`", value.trim())),
        }
    }
    let fields = added_fields(name, lines);
    if !fields.is_empty() {
        md.push_str(&tr!(
            "\n\nNeue Einträge bekommen: {}",
            "\n\nNew entries get: {}",
            fields.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ")
        ));
    }
    Some(md)
}

/// Der Startwert als Text, mit allen Einträgen einer Liste.
fn describe_init(e: &Expr) -> Option<String> {
    match e {
        Expr::List => Some(tr!("Startet als leere Liste", "Starts as an empty list")),
        Expr::Items { items } => {
            let mut md = tr!("Liste mit {} Einträgen:", "List with {} entries:", items.len());
            if items.len() == 1 {
                md = tr!("Liste mit 1 Eintrag:", "List with 1 entry:");
            }
            for it in items.iter().take(MAX_ITEMS) {
                md.push_str(&format!("\n- {}", literal(it).unwrap_or_else(|| "…".into())));
            }
            if items.len() > MAX_ITEMS {
                md.push_str(&tr!("\n- … und {} weitere", "\n- … and {} more", items.len() - MAX_ITEMS));
            }
            Some(md)
        }
        Expr::Record { fields } => Some(tr!(
            "Eintrag mit den Feldern {}",
            "Entry with the fields {}",
            fields.iter().map(|f| format!("`{}`", f.name)).collect::<Vec<_>>().join(", ")
        )),
        other => literal(other).map(|v| tr!("Startwert: {v}", "Starts as {v}")),
    }
}

fn literal(e: &Expr) -> Option<String> {
    match e {
        Expr::Num { v } if v.fract() == 0.0 && v.abs() < 1e15 => Some(format!("`{}`", *v as i64)),
        Expr::Num { v } => Some(format!("`{v}`")),
        Expr::Bool { v } => Some(format!("`{}`", if *v { "yes" } else { "no" })),
        Expr::Text { parts } => {
            let mut s = String::new();
            for p in parts {
                match p {
                    TextPart::Lit { v } => s.push_str(v),
                    TextPart::Expr { .. } => s.push_str("{…}"),
                }
            }
            Some(format!("`\"{s}\"`"))
        }
        _ => None,
    }
}

/// Felder aus `add to <list>:` mit eingerückten `feld is …`-Zeilen.
fn added_fields(list: &str, lines: &[Line]) -> Vec<String> {
    let mut fields: Vec<String> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let code = l.code();
        let Some(rest) = code.strip_prefix("add to ") else { continue };
        let rest = rest.trim_start_matches("the front of ");
        let (name, after) = split_word(rest);
        if !same(name, list) || !after.ends_with(':') {
            continue;
        }
        for f in
            lines[i + 1..].iter().take_while(|f| f.file == l.file && (f.code().is_empty() || f.indent() > l.indent()))
        {
            let (field, after) = split_word(f.code());
            if !field.is_empty() && after.starts_with("is ") && !fields.iter().any(|x| same(x, field)) {
                fields.push(field.to_string());
            }
        }
    }
    fields
}

/// Was gerade in der JSON-Datei steht.
fn json_preview(path: &Path) -> String {
    let Ok(meta) = std::fs::metadata(path) else {
        return tr!(" – die Datei gibt es noch nicht.", " – the file doesn't exist yet.");
    };
    if meta.len() > MAX_JSON {
        return tr!(
            " – die Datei ist groß, ich zeige sie hier nicht.",
            " – the file is large, so it isn't shown here."
        );
    }
    let Ok(value) = std::fs::read_to_string(path)
        .map_err(|_| ())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|_| ()))
    else {
        return tr!(" – die Datei ist kein gültiges JSON.", " – the file isn't valid JSON.");
    };
    let mut md = String::new();
    match &value {
        serde_json::Value::Array(items) => {
            md.push_str(&tr!(
                "\n\nIn der Datei gerade: **{}** Einträge",
                "\n\nIn the file right now: **{}** entries",
                items.len()
            ));
            let mut keys: Vec<&str> = Vec::new();
            for it in items.iter().take(50) {
                if let serde_json::Value::Object(o) = it {
                    for k in o.keys() {
                        if !keys.contains(&k.as_str()) {
                            keys.push(k);
                        }
                    }
                }
            }
            if !keys.is_empty() {
                md.push_str(&tr!(
                    " mit den Feldern {}",
                    " with the fields {}",
                    keys.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")
                ));
            }
            if !items.is_empty() {
                md.push_str("\n\n```json\n");
                for it in items.iter().take(5) {
                    md.push_str(&short(&it.to_string(), 120));
                    md.push('\n');
                }
                if items.len() > 5 {
                    md.push_str("…\n");
                }
                md.push_str("```");
            }
        }
        other => {
            md.push_str(&tr!("\n\nIn der Datei gerade:", "\n\nIn the file right now:"));
            md.push_str("\n\n```json\n");
            md.push_str(&short(&serde_json::to_string_pretty(other).unwrap_or_default(), 800));
            md.push_str("\n```");
        }
    }
    md
}

fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { format!("{}…", s.chars().take(max).collect::<String>()) }
}

// ---------------------------------------------------------------- Schleifen, Felder, Bausteine, Checks

/// `for each todo in todos` – die nächste passende Schleife oberhalb (oder in) der Zeile.
fn loop_var(
    word: &str,
    lines: &[Line],
    here: Option<usize>,
    parts: &[Part],
    program: Option<&crate::ast::Program>,
) -> Option<String> {
    let here = here?;
    let file = lines[here].file;
    let (_, list) = lines[..=here].iter().rev().take_while(|l| l.file == file).find_map(|l| {
        let rest = l.code().strip_prefix("for each ")?;
        let (var, rest) = split_word(rest);
        let rest = rest.strip_prefix("in ")?;
        same(var, word).then(|| (var, split_word(rest).0))
    })?;
    let mut md = tr!("**{word}** · ein Eintrag aus `{list}`", "**{word}** · one entry of `{list}`");
    let fields = added_fields(list, lines);
    if !fields.is_empty() {
        md.push_str(&tr!(
            "\n\nFelder: {}",
            "\n\nFields: {}",
            fields.iter().map(|f| format!("`{word}.{f}`")).collect::<Vec<_>>().join(", ")
        ));
    } else if same(list, "checks") {
        md.push_str(&format!("\n\n{}", check_fields(word)));
    } else if let Some(desc) = state(list, lines, parts, program) {
        // z.B. feste Einträge oder der Inhalt der JSON-Datei
        md.push_str("\n\n---\n\n");
        md.push_str(&desc);
    }
    Some(md)
}

/// `show input called name`, `show checkbox "…" called dark`, `show date called due`, …
fn field_input(word: &str, lines: &[Line]) -> Option<String> {
    lines.iter().find_map(|l| {
        let code = l.code();
        let rest = code.strip_prefix("show ")?;
        let i = code.find(" called ").or_else(|| code.find(" named "))?;
        let after = code[i..].trim_start().split_once(' ')?.1;
        if !same(split_word(after).0, word) {
            return None;
        }
        let kind = split_word(rest).0;
        let what = match kind {
            "checkbox" => tr!("ja/nein aus einer Checkbox", "yes/no from a checkbox"),
            "date" => {
                tr!("Datum aus der Datumsauswahl, z.B. `2026-12-24`", "date from the date picker, e.g. `2026-12-24`")
            }
            "email" => tr!("E-Mail-Adresse aus einem Eingabefeld", "email address from an input field"),
            "choice" => {
                let from = code.split_once(" from ").map(|(_, f)| f.split(" with hint").next().unwrap_or(f).trim());
                match from {
                    Some(f) => tr!("die Auswahl aus {f}", "the choice from {f}"),
                    None => tr!("die Auswahl einer Liste", "the choice from a list"),
                }
            }
            "text" | "textarea" => tr!("mehrzeiliger Text aus einem Textfeld", "multi-line text from a text area"),
            _ => tr!("Text aus einem Eingabefeld", "text from an input field"),
        };
        Some(tr!("**{word}** · {what} · Zeile {}", "**{word}** · {what} · line {}", l.no))
    })
}

/// `make status with server:`
fn component(word: &str, lines: &[Line]) -> Option<String> {
    lines.iter().find_map(|l| {
        let rest = l.code().strip_prefix("make ")?;
        let (name, rest) = split_word(rest);
        if !same(name, word) {
            return None;
        }
        let param = rest.strip_prefix("with ").map(|r| split_word(r).0);
        Some(match param {
            Some(p) => tr!(
                "**{name}** · eigener Baustein, bekommt `{p}` · Zeile {}\n\nVerwenden: `show {name} with …`",
                "**{name}** · your own component, takes `{p}` · line {}\n\nUse it: `show {name} with …`",
                l.no
            ),
            None => tr!(
                "**{name}** · eigener Baustein · Zeile {}\n\nVerwenden: `show {name}`",
                "**{name}** · your own component · line {}\n\nUse it: `show {name}`",
                l.no
            ),
        })
    })
}

fn check_fields(var: &str) -> String {
    let f = ["name", "url", "online", "status", "ms", "problem"].map(|f| format!("`{var}.{f}`")).join(", ");
    tr!("Felder: {f}", "Fields: {f}")
}

/// `checks` – die Liste aller `check "…"`-Zeilen.
fn checks(lines: &[Line]) -> Option<String> {
    let found: Vec<String> = lines
        .iter()
        .filter_map(|l| {
            let rest = l.code().strip_prefix("check ")?;
            Some(match rest.split_once(" as ") {
                Some((url, name)) => {
                    format!("- {} · `{}`", name.trim().trim_matches('"'), url.trim().trim_matches('"'))
                }
                None => format!("- `{}`", rest.trim().trim_matches('"')),
            })
        })
        .collect();
    if found.is_empty() {
        return None;
    }
    Some(format!(
        "{}\n\n{}\n\n{}",
        tr!(
            "**checks** · {} Server-Checks, der Server prüft sie",
            "**checks** · {} server checks, run by the server",
            found.len()
        ),
        found.join("\n"),
        check_fields("check")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(src: &str, needle: &str) -> Option<String> {
        crate::i18n::set_thread_lang(crate::i18n::Lang::En);
        let parts = vec![Part { name: "app.dicto".into(), src: src.into(), path: None }];
        let off = src.find(needle).expect("needle");
        hover(&parts, 0, off + 1)
    }

    const APP: &str = r#"page "Test"
check "https://example.com" as "Website"
remember meals as "Veggie", "Fish", "Surprise me"
keep todos as empty list
remember count as 3
show input called new_todo with hint "What?"
show date called due
make status with site:
    show site.name
show button "Add"
when button is clicked:
    add to todos:
        text is new_todo
        done is false
for each todo in todos:
    show checkbox todo.text for todo.done   # a comment about meals
for each m in meals:
    show m
show "Hello {count} meals"
show "meals in text"
for each c in checks:
    show c.name
"#;

    #[test]
    fn listen_und_werte() {
        let h = at(APP, "meals as").unwrap();
        assert!(h.contains("List with 3 entries"), "{h}");
        assert!(h.contains("`\"Surprise me\"`"), "{h}");
        let h = at(APP, "todos as").unwrap();
        assert!(h.contains("stays saved") && h.contains("empty list") && h.contains("`text`, `done`"), "{h}");
        let h = at(APP, "count}").unwrap();
        assert!(h.contains("Starts as `3`"), "{h}");
    }

    #[test]
    fn schleifen_felder_und_mehr() {
        let h = at(APP, "todo in").unwrap();
        assert!(h.contains("one entry of `todos`") && h.contains("`todo.done`"), "{h}");
        let h = at(APP, "m\n").unwrap();
        assert!(h.contains("one entry of `meals`") && h.contains("Veggie"), "{h}");
        let h = at(APP, "done   #").unwrap();
        assert!(h.contains("field of `todo`"), "{h}");
        assert!(at(APP, "new_todo with").unwrap().contains("input field"));
        assert!(at(APP, "due").unwrap().contains("date picker"));
        assert!(at(APP, "status with").unwrap().contains("takes `site`"));
        let h = at(APP, "c.name").unwrap();
        assert!(h.contains("`c.online`"), "{h}");
        let h = at(APP, "checks:").unwrap();
        assert!(h.contains("1 server checks") && h.contains("Website"), "{h}");
    }

    #[test]
    fn nichts_bei_text_kommentar_und_schluesselwort() {
        assert_eq!(at(APP, "meals in text"), None);
        assert_eq!(at(APP, "meals:\n"), at(APP, "meals as"));
        assert_eq!(at(APP, "a comment"), None);
        assert_eq!(at(APP, "show button"), None);
        assert_eq!(at(APP, "remember count"), None);
    }

    #[test]
    fn json_datei() {
        let dir = std::env::temp_dir().join(format!("dicto-hover-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.json"), r#"[{"title":"Milk","done":false},{"title":"Bread","done":true}]"#)
            .unwrap();
        let src = "remember notes from \"notes.json\"\nremember gone from \"missing.json\"\n";
        let parts = vec![Part { name: "app.dicto".into(), src: src.into(), path: Some(dir.join("app.dicto")) }];
        crate::i18n::set_thread_lang(crate::i18n::Lang::En);
        let h = hover(&parts, 0, src.find("notes from").unwrap()).unwrap();
        assert!(
            h.contains("**2** entries") && h.contains("`title`") && h.contains("`done`") && h.contains("Bread"),
            "{h}"
        );
        let h = hover(&parts, 0, src.find("gone").unwrap()).unwrap();
        assert!(h.contains("doesn't exist yet"), "{h}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
