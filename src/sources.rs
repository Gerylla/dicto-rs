//! Programme aus mehreren Dateien: `use "bausteine.dicto"` bindet eine andere Datei ein.
//!
//! Die `use`-Zeilen werden durch Leerzeichen ersetzt (damit Zeilen und Spalten gleich bleiben) und alle Dateien
//! hintereinander übersetzt: zuerst die Hauptdatei, dann jede eingebundene Datei in der Reihenfolge der `use`-Zeilen.
//! Jede Datei kommt nur einmal vor – doppelte `use` und Kreise sind also kein Problem.
//! Eingebundene Dateien müssen im Projektordner liegen.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::diag::Error;
use crate::{Errors, Part};

const MAX_FILES: usize = 200;

struct Collector<'a> {
    root: PathBuf,
    seen: Vec<PathBuf>,
    parts: Vec<Part>,
    /// Fehler mit Position: (Nummer der Datei in `parts`, Fehler)
    errors: Vec<(usize, Error)>,
    /// Fehler ohne Position (Datei nicht lesbar …)
    other: Vec<String>,
    /// Noch nicht gespeicherte Inhalte aus dem Editor
    overrides: Option<&'a HashMap<PathBuf, String>>,
}

pub(crate) fn collect(main: &Path) -> Result<Vec<Part>, Errors> {
    let src = match fs::read_to_string(main) {
        Ok(s) => s,
        Err(e) => {
            return Err(Errors(vec![miette::miette!(
                "{}",
                tr!("Ich kann `{}` nicht lesen: {e}", "I can't read `{}`: {e}", main.display())
            )]));
        }
    };
    let name = main.file_name().map_or_else(|| "app.dicto".into(), |n| n.to_string_lossy().to_string());
    let canonical = main.canonicalize().unwrap_or_else(|_| main.to_path_buf());
    let mut c = Collector::new(&canonical, None);
    c.add(&canonical, name, src);
    if c.errors.is_empty() && c.other.is_empty() {
        return Ok(c.parts);
    }
    let mut reports: Vec<miette::Report> = c.other.iter().map(|m| miette::miette!("{m}")).collect();
    for (i, e) in c.errors {
        reports.push(e.report(&c.parts[i].name, &c.parts[i].src));
    }
    Err(Errors(reports))
}

/// Für den Editor: wie [`collect`], aber mit noch nicht gespeicherten Inhalten und Fehlern als Daten.
pub(crate) fn collect_for_editor(
    main: &Path,
    overrides: &HashMap<PathBuf, String>,
) -> (Vec<Part>, Vec<(usize, Error)>) {
    let canonical = main.canonicalize().unwrap_or_else(|_| main.to_path_buf());
    let Some(src) = overrides.get(&canonical).cloned().or_else(|| fs::read_to_string(&canonical).ok()) else {
        return (Vec::new(), Vec::new());
    };
    let name = canonical.file_name().map_or_else(|| "app.dicto".into(), |n| n.to_string_lossy().to_string());
    let mut c = Collector::new(&canonical, Some(overrides));
    c.add(&canonical, name, src);
    (c.parts, c.errors)
}

/// Alle Dateien des Programms – Fehler werden ignoriert (für den Live-Reload und den Editor).
pub(crate) fn files(main: &Path) -> Vec<PathBuf> {
    let Ok(canonical) = main.canonicalize() else { return vec![main.to_path_buf()] };
    let mut c = Collector::new(&canonical, None);
    if let Ok(src) = fs::read_to_string(&canonical) {
        c.add(&canonical, String::new(), src);
    }
    c.seen
}

impl<'a> Collector<'a> {
    fn new(main: &Path, overrides: Option<&'a HashMap<PathBuf, String>>) -> Self {
        let root = main.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        Collector {
            root,
            seen: vec![main.to_path_buf()],
            parts: Vec::new(),
            errors: Vec::new(),
            other: Vec::new(),
            overrides,
        }
    }

    fn add(&mut self, path: &Path, name: String, mut src: String) {
        let index = self.parts.len();
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| self.root.clone());
        let mut includes: Vec<PathBuf> = Vec::new();
        let mut offset = 0;
        let mut blank: Vec<(usize, usize)> = Vec::new();
        for line in src.split_inclusive('\n') {
            let start = offset;
            offset += line.len();
            let content = line.trim_end_matches(['\n', '\r']);
            let Some(rest) = content.strip_prefix("use") else { continue };
            if !rest.starts_with([' ', '\t']) {
                continue;
            }
            let end = start + content.len();
            blank.push((start, end));
            match parse_use(rest.trim()) {
                Err(msg) => self.errors.push((
                    index,
                    Error::new(msg, start, end).help(tr!(
                        "So bindest du eine andere Datei ein: `use \"bausteine.dicto\"`",
                        "This is how you include another file: `use \"components.dicto\"`"
                    )),
                )),
                Ok(rel) => match self.resolve(&dir, &rel) {
                    Ok(target) => includes.push(target),
                    Err(msg) => self.errors.push((index, Error::new(msg, start, end))),
                },
            }
        }
        // `use`-Zeilen leeren, ohne Längen zu ändern – so stimmen alle Positionen weiter.
        for (s, e) in blank {
            src.replace_range(s..e, &" ".repeat(e - s));
        }
        self.parts.push(Part { name, src, path: Some(path.to_path_buf()) });

        for target in includes {
            if self.seen.contains(&target) {
                continue;
            }
            if self.seen.len() >= MAX_FILES {
                self.other.push(tr!(
                    "Mehr als {MAX_FILES} Dateien – das ist zu viel.",
                    "More than {MAX_FILES} files – that's too many."
                ));
                return;
            }
            self.seen.push(target.clone());
            let rel_name = target
                .strip_prefix(&self.root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| target.display().to_string());
            let text = match self.overrides.and_then(|o| o.get(&target)) {
                Some(t) => Ok(t.clone()),
                None => fs::read_to_string(&target),
            };
            match text {
                Ok(s) => self.add(&target, rel_name, s),
                Err(e) => {
                    self.other.push(tr!("Ich kann `{rel_name}` nicht lesen: {e}", "I can't read `{rel_name}`: {e}"))
                }
            }
        }
    }

    /// Pfad relativ zur einbindenden Datei → echter Pfad im Projektordner.
    fn resolve(&self, dir: &Path, rel: &str) -> Result<PathBuf, String> {
        let candidate = dir.join(rel);
        let Ok(real) = candidate.canonicalize() else {
            return Err(tr!("Die Datei `{rel}` gibt es nicht.", "The file `{rel}` doesn't exist."));
        };
        if !real.starts_with(&self.root) {
            return Err(tr!(
                "`{rel}` liegt außerhalb des Projektordners – eingebundene Dateien müssen im selben Ordner oder darunter liegen.",
                "`{rel}` is outside the project folder – included files must be in the same folder or below it."
            ));
        }
        if !real.is_file() {
            return Err(tr!("`{rel}` ist keine Datei.", "`{rel}` is not a file."));
        }
        Ok(real)
    }
}

/// `"bausteine"` / `"seiten/start.dicto"` (samt optionalem `# Kommentar`) → relativer Pfad.
fn parse_use(rest: &str) -> Result<String, String> {
    let bad = || {
        tr!(
            "Welche Datei soll ich einbinden? Den Namen in Anführungszeichen.",
            "Which file should I include? Its name in quotes."
        )
    };
    let inner = rest.strip_prefix('"').ok_or_else(bad)?;
    let (path, after) = inner.split_once('"').ok_or_else(bad)?;
    let after = after.trim();
    if !after.is_empty() && !after.starts_with('#') {
        return Err(tr!("Nach dem Dateinamen darf nichts mehr kommen.", "Nothing may follow the file name."));
    }
    let path = path.trim();
    if path.is_empty() {
        return Err(bad());
    }
    if path.starts_with(['/', '\\']) || path.contains(':') {
        return Err(tr!(
            "Bitte einen Pfad relativ zu dieser Datei angeben, z.B. `seiten/start.dicto`.",
            "Please give a path relative to this file, e.g. `pages/start.dicto`."
        ));
    }
    let path = if Path::new(path).extension().is_none() { format!("{path}.dicto") } else { path.to_string() };
    if !path.ends_with(".dicto") {
        return Err(tr!("Einbinden kann ich nur `.dicto`-Dateien.", "I can only include `.dicto` files."));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile_file, i18n, plain_report};

    fn project(files: &[(&str, &str)]) -> PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "dicto-use-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        for (name, text) in files {
            let p = dir.join(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        dir
    }

    #[test]
    fn dateien_einbinden() {
        i18n::set_thread_lang(i18n::Lang::De);
        let dir = project(&[
            (
                "app.dicto",
                "page \"Test\"\nuse \"bausteine\"\nuse \"seiten/start.dicto\"  # Startseite\nremember n as 1\n",
            ),
            ("bausteine.dicto", "make gruss with name:\n    show \"Hallo {name}\"\n"),
            ("seiten/start.dicto", "use \"../bausteine.dicto\"\nscreen \"Start\":\n    show gruss with n\n"),
        ]);
        let p = compile_file(&dir.join("app.dicto")).unwrap_or_else(|e| panic!("{}", plain_report(&e)));
        assert_eq!(p.components.len(), 1, "doppelt eingebunden zählt nur einmal");
        assert_eq!(p.screens.len(), 1);
        assert_eq!(files(&dir.join("app.dicto")).len(), 3);
    }

    #[test]
    fn fehler_zeigen_auf_die_richtige_datei() {
        i18n::set_thread_lang(i18n::Lang::De);
        let dir = project(&[
            ("app.dicto", "page \"Test\"\nuse \"seiten/start\"\n"),
            ("seiten/start.dicto", "screen \"Start\":\n    shwo \"x\"\n"),
        ]);
        let e = plain_report(&compile_file(&dir.join("app.dicto")).unwrap_err());
        assert!(e.contains("seiten/start.dicto:2"), "{e}");
        assert!(e.contains("shwo"), "{e}");

        let dir = project(&[("app.dicto", "use \"fehlt\"\nuse \"../../etc/passwd.dicto\"\nuse x\n")]);
        let e = plain_report(&compile_file(&dir.join("app.dicto")).unwrap_err());
        assert!(e.contains("`fehlt.dicto` gibt es nicht"), "{e}");
        assert!(e.contains("Anführungszeichen"), "{e}");

        assert!(parse_use("\"/etc/x\"").is_err() && parse_use("\"a.txt\"").is_err() && parse_use("\"a\" b").is_err());
    }
}
