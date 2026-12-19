//! Dicto – write web apps the way you'd describe them.
//!
//! Die Bibliothek enthält den kompletten Compiler: `.dicto`-Quelltext → Syntaxbaum → HTML.
//! Das Kommandozeilen-Programm (`src/main.rs`) und der Playground (`src/wasm.rs`) bauen darauf auf.

#[macro_use]
pub mod i18n;
pub mod apis;
pub mod assets;
pub mod ast;
pub mod codegen;
pub mod diag;
pub mod fmt;
pub mod hover;
pub mod lexer;
pub mod parser;
pub mod resolve;
#[cfg(not(target_arch = "wasm32"))]
mod sources;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use miette::{GraphicalReportHandler, GraphicalTheme, Report};

/// Höchstens so viele Fehler auf einmal anzeigen.
const MAX_ERRORS: usize = 10;

/// Ein oder mehrere Fehler, fertig zum Anzeigen.
pub struct Errors(pub Vec<Report>);

impl std::fmt::Debug for Errors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for r in &self.0 {
            writeln!(f, "{r:?}")?;
        }
        if self.0.len() > 1 {
            writeln!(f, "  {}", tr!("{} Fehler gefunden.", "{} errors found.", self.0.len()))?;
        }
        Ok(())
    }
}

/// Liest, prüft und übersetzt eine `.dicto`-Datei.
pub fn compile(name: &str, src: &str) -> Result<ast::Program, Errors> {
    compile_parts(&[Part { name: name.to_string(), src: src.to_string(), path: None }])
}

/// Eine Quelldatei eines Programms (die Hauptdatei oder eine per `use` eingebundene).
#[derive(Debug, Clone)]
pub struct Part {
    pub name: String,
    pub src: String,
    /// Echter Pfad auf der Platte, falls bekannt
    pub path: Option<std::path::PathBuf>,
}

/// Übersetzt mehrere Dateien als ein Programm. Fehler zeigen auf die richtige Datei und Zeile.
pub fn compile_parts(parts: &[Part]) -> Result<ast::Program, Errors> {
    analyze(parts).map_err(|errs| {
        Errors(errs.into_iter().take(MAX_ERRORS).map(|(i, e)| e.report(&parts[i].name, &parts[i].src)).collect())
    })
}

/// Wie [`compile_parts`], aber mit den Fehlern als Daten: `(Nummer der Datei, Fehler mit Positionen in dieser Datei)`.
/// Für den Language Server.
pub fn analyze(parts: &[Part]) -> Result<ast::Program, Vec<(usize, diag::Error)>> {
    // Alles hintereinander – jede Datei beginnt auf einer neuen Zeile, `use`-Zeilen sind schon leer.
    let mut text = String::new();
    let mut starts = Vec::with_capacity(parts.len());
    for p in parts {
        starts.push(text.len());
        text.push_str(&p.src);
        if !p.src.ends_with('\n') {
            text.push('\n');
        }
    }
    let run = || -> Result<ast::Program, Vec<diag::Error>> {
        let lines = lexer::lines(&text).map_err(|e| vec![e])?;
        let mut program = parser::parse(&text, &lines)?;
        resolve::resolve(&mut program)?;
        Ok(program)
    };
    let locate = |mut e: diag::Error| {
        let i = starts.iter().rposition(|&s| s <= e.start).unwrap_or(0);
        e.start -= starts[i];
        e.end = e.end.saturating_sub(starts[i]).max(e.start);
        (i, e)
    };
    let mut program = run().map_err(|errs| errs.into_iter().map(locate).collect::<Vec<_>>())?;
    // `theme "site.css"`: die Datei liegt neben der Datei, in der `theme` steht.
    if let Some((path, span)) = program.theme.clone() {
        let (i, e) = locate(diag::Error::new(String::new(), span.0, span.1));
        let dir = parts[i].path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()));
        let fail = |msg: String| Err(vec![(i, diag::Error::new(msg, e.start, e.end))]);
        let Some(dir) = dir else {
            return fail(tr!(
                "Ein Theme geht nur mit Dateien (`dicto dev`, `build`, `serve`) – nicht im Playground.",
                "A theme only works with files (`dicto dev`, `build`, `serve`) – not in the playground."
            ));
        };
        match std::fs::read_to_string(dir.join(&path)) {
            Err(err) => return fail(tr!("Ich kann `{path}` nicht lesen: {err}", "I can't read `{path}`: {err}")),
            Ok(css) if css.len() > 256 * 1024 => {
                return fail(tr!("`{path}` ist zu groß (max. 256 KB).", "`{path}` is too large (max. 256 KB)."));
            }
            Ok(css) if css.to_lowercase().contains("</style") => {
                return fail(tr!("`{path}` darf kein `</style` enthalten.", "`{path}` must not contain `</style`."));
            }
            Ok(css) => {
                // Eigene Pfade in `url(…)` gelten ab dem Ordner des Themes, die Seite liegt im App-Ordner
                let prefix = parts[0]
                    .path
                    .as_ref()
                    .and_then(|p| p.parent())
                    .and_then(|main| {
                        dir.join(&path)
                            .parent()
                            .and_then(|d| d.strip_prefix(main).ok())
                            .map(std::path::Path::to_path_buf)
                    })
                    .map(|d| d.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                program.theme_css = Some(assets::rebase_css(&css, &prefix));
            }
        }
    }
    // `icon "logo.svg"`: muss neben der Datei liegen, in der `icon` steht – der Pfad bleibt relativ zur App.
    if let Some(path) = program.icon.clone() {
        let span = program.icon_span;
        let (i, e) = locate(diag::Error::new(String::new(), span.0, span.1));
        let dir = parts[i].path.as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()));
        let fail = |msg: String| Err(vec![(i, diag::Error::new(msg, e.start, e.end))]);
        let Some(dir) = dir else {
            return fail(tr!(
                "Ein Icon geht nur mit Dateien (`dicto dev`, `build`, `serve`) – nicht im Playground.",
                "An icon only works with files (`dicto dev`, `build`, `serve`) – not in the playground."
            ));
        };
        if !dir.join(&path).is_file() {
            return fail(tr!("`{path}` gibt es nicht.", "`{path}` doesn't exist."));
        }
        // In einer eingebundenen Datei: den Pfad auf den Ordner der Haupt-App umrechnen
        if let Some(main_dir) = parts[0].path.as_ref().and_then(|p| p.parent())
            && let Ok(rel) = dir.strip_prefix(main_dir)
            && !rel.as_os_str().is_empty()
        {
            program.icon = Some(rel.join(&path).to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(program)
}

/// Übersetzt eine Datei samt allem, was sie mit `use "…"` einbindet.
#[cfg(not(target_arch = "wasm32"))]
pub fn compile_file(path: &Path) -> Result<ast::Program, Errors> {
    let parts = sources::collect(path)?;
    compile_parts(&parts)
}

/// Für den Language Server: das Programm ab `main`, wobei Dateien aus `overrides` (noch nicht gespeicherte
/// Editor-Inhalte) Vorrang vor der Platte haben. Liefert Fehler als Daten, jeweils mit Datei.
#[cfg(not(target_arch = "wasm32"))]
pub fn analyze_file(
    main: &Path,
    overrides: &std::collections::HashMap<std::path::PathBuf, String>,
) -> (Vec<Part>, Vec<(usize, diag::Error)>) {
    let (parts, mut errors) = sources::collect_for_editor(main, overrides);
    if errors.is_empty()
        && let Err(e) = analyze(&parts)
    {
        errors = e;
    }
    (parts, errors)
}

/// Alle Dateien, aus denen das Programm besteht (für den Live-Reload).
#[cfg(not(target_arch = "wasm32"))]
pub fn source_files(path: &Path) -> Vec<std::path::PathBuf> {
    sources::files(path)
}

/// Fehlermeldungen ohne Terminal-Farben (für die Fehlerseite im Browser).
pub fn plain_report(errs: &Errors) -> String {
    let handler = GraphicalReportHandler::new_themed(GraphicalTheme::unicode_nocolor());
    let mut s = String::new();
    for r in &errs.0 {
        let _ = handler.render_report(&mut s, r.as_ref());
        s.push('\n');
    }
    if errs.0.len() > 1 {
        s.push_str(&tr!("{} Fehler gefunden.\n", "{} errors found.\n", errs.0.len()));
    }
    s
}

/// Für den Playground: übersetzt Quelltext und liefert JSON
/// `{"ok":true,"html":"…","title":"…"}` oder `{"ok":false,"errors":"…","count":2}`.
pub fn compile_to_json(src: &str) -> String {
    let value = match compile("app.dicto", src) {
        Ok(p) => serde_json::json!({ "ok": true, "html": codegen::html_preview(&p), "title": p.title }),
        Err(e) => serde_json::json!({ "ok": false, "errors": plain_report(&e), "count": e.0.len() }),
    };
    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn ok(src: &str) -> ast::Program {
        i18n::set_thread_lang(i18n::Lang::De);
        compile("test.dicto", src).unwrap_or_else(|r| panic!("sollte kompilieren:\n{}", plain_report(&r)))
    }

    fn err(src: &str) -> String {
        i18n::set_thread_lang(i18n::Lang::De);
        match compile("test.dicto", src) {
            Ok(_) => panic!("sollte einen Fehler liefern:\n{src}"),
            Err(r) => plain_report(&r),
        }
    }

    #[test]
    fn beispiele_kompilieren() {
        for f in [
            "examples/zaehler.dicto",
            "examples/todo.dicto",
            "examples/server-status/app.dicto",
            "examples/dashboard/app.dicto",
        ] {
            compile_file(Path::new(f)).unwrap_or_else(|r| panic!("{f}:\n{}", plain_report(&r)));
        }
    }

    #[test]
    fn zaehler() {
        let p = ok("remember c as 0\nshow \"{c}\"\nshow button \"+\"\nwhen button is clicked:\n    increase c");
        assert_eq!(p.state.len(), 1);
        assert!(matches!(&p.body[1], ast::Node::Button { on_click, .. } if on_click.len() == 1));
    }

    #[test]
    fn eingabefeld_legt_variable_an() {
        let p = ok("show input called name\nshow \"Hallo {name}\"");
        assert_eq!(p.state[0].name, "name");
    }

    #[test]
    fn eigenschaft_oder_vergleich() {
        let json = serde_json::to_string(
            &ok("remember limit as 3\nremember n as 1\nif n is limit:\n    show \"a\"\nif n is big:\n    show \"b\"")
                .body,
        )
        .unwrap();
        assert!(json.contains(r#""op":"==""#), "`n is limit` sollte ein Vergleich sein");
        assert!(
            json.contains(r#""k":"adj","e":{"k":"var","path":["n"]},"word":"big""#),
            "`n is big` sollte eine Eigenschaft sein"
        );
    }

    #[test]
    fn bausteine() {
        let p = ok("make chip with s:\n    show s\nremember xs as empty list\nfor each x in xs:\n    show chip with x");
        assert_eq!(p.components.len(), 1);
        assert!(err("make chip with s:\n    show s\nshow chip").contains("braucht einen Wert"));
        assert!(err("make chip with s:\n    show s\nshow chpi with 1").contains("meintest du `chip`?"));
        assert!(
            err("make chip with s:\n    show button \"x\"\n    when button is clicked:\n        set s to 1\n")
                .contains("kann nicht direkt verändert")
        );
    }

    #[test]
    fn eintraege_mit_feldern() {
        ok(
            "keep todos as empty list\nshow input called t\nshow button \"+\"\nwhen button is clicked:\n    add to todos:\n        text is t\n        done is false\nfor each todo in todos where todo is not done:\n    show checkbox todo.text for todo.done",
        );
        assert!(err("remember todos as empty list\nshow button \"+\"\nwhen button is clicked:\n    add to todos:\n        text new").contains("Hier fehlt `is`"));
    }

    #[test]
    fn timer() {
        let p = ok("remember s from \"s.json\"\nevery 30 seconds:\n    reload s");
        assert_eq!(p.timers[0].ms, 30_000);
        assert!(err("remember s from \"s.json\"\nevery 30 sekunden:\n    reload s").contains("→ seconds"));
        assert!(err("remember c as 0\nevery 0.5 seconds:\n    increase c").contains("einmal pro Sekunde"));
    }

    #[test]
    fn hilfreiche_fehler() {
        assert!(err("shwo \"x\"").contains("Meintest du `show`?"));
        assert!(err("print \"x\"").contains("das heißt hier `show`"));
        assert!(err("show \"x\" in rot").contains("`red` statt `rot`"));
        assert!(err("x = 5").contains("remember x as"));
        assert!(err("remember c as 0\nshow \"{cc}\"").contains("meintest du `c`?"));
        assert!(err("remember c as 0\nincrease c").contains("Reaktion auf einen Klick"));
        assert!(
            err("remember c as 0\nshow button \"x\"\nwhen button is clicked:\n    add 1 to c").contains("keine Liste")
        );
        assert!(err("keep s from \"x.json\"").contains("`keep` und `from`"));
        assert!(err("show \"a\"\n    show \"b\"").contains("endet nicht mit `:`"));
    }
}

#[cfg(test)]
mod tests_v03 {
    use super::*;

    fn err(src: &str) -> String {
        i18n::set_thread_lang(i18n::Lang::De);
        match compile("test.dicto", src) {
            Ok(_) => panic!("sollte einen Fehler liefern:\n{src}"),
            Err(r) => plain_report(&r),
        }
    }

    #[test]
    fn seiten() {
        i18n::set_thread_lang(i18n::Lang::De);
        let p = compile("t.dicto", "screen \"Über uns\":\n    show \"x\"\nscreen \"Start\":\n    show button \"b\"\n    when button is clicked:\n        go to \"Über uns\"")
            .unwrap_or_else(|r| panic!("{}", plain_report(&r)));
        assert_eq!(p.screens[0].slug, "ueber-uns");
        // Groß-/Kleinschreibung ist bei Seitennamen egal, Tippfehler bekommen einen Vorschlag.
        compile("t.dicto", "screen \"A\":\n    show button \"b\"\n    when button is clicked:\n        go to \"a\"")
            .unwrap();
        assert!(
            err("screen \"Start\":\n    show button \"b\"\n    when button is clicked:\n        go to \"Stat\"")
                .contains("meintest du \"Start\"?")
        );
        assert!(err("show button \"b\"\nwhen button is clicked:\n    go to \"A\"").contains("noch keine Seiten"));
        assert!(err("page \"X\":\n    show \"a\"").contains("heißt es `screen`"));
    }

    #[test]
    fn senden() {
        i18n::set_thread_lang(i18n::Lang::De);
        compile(
            "t.dicto",
            "remember n from \"n.json\"\nshow button \"s\"\nwhen button is clicked:\n    send n to \"n.json\"",
        )
        .unwrap_or_else(|r| panic!("{}", plain_report(&r)));
        assert!(
            err("remember n as 0\nshow button \"s\"\nwhen button is clicked:\n    send n \"x\"").contains("fehlt `to`")
        );
    }

    #[test]
    fn mehrere_fehler() {
        let out = err("shwo \"a\"\nshow buton \"x\"\nprint \"y\"");
        assert!(out.contains("3 Fehler gefunden"), "{out}");
    }
}

#[cfg(test)]
mod tests_v05 {
    use super::*;
    use i18n::Lang;

    fn err_in(lang: Lang, src: &str) -> String {
        i18n::set_thread_lang(lang);
        match compile("test.dicto", src) {
            Ok(_) => panic!("sollte einen Fehler liefern:\n{src}"),
            Err(r) => plain_report(&r),
        }
    }

    #[test]
    fn englische_fehlermeldungen() {
        assert!(err_in(Lang::En, "shwo \"x\"").contains("Did you mean `show`?"));
        assert!(err_in(Lang::En, "print \"x\"").contains("here it's called `show`"));
        assert!(err_in(Lang::En, "remember c as 0\nshow \"{cc}\"").contains("did you mean `c`?"));
        assert!(err_in(Lang::En, "shwo \"a\"\nshow buton \"x\"").contains("2 errors found"));
        assert!(err_in(Lang::De, "shwo \"x\"").contains("Meintest du `show`?"));
    }

    #[test]
    fn anfuehrungszeichen_im_text() {
        i18n::set_thread_lang(Lang::De);
        let p = compile("t.dicto", "show \"„zitiert“ und “quoted”\"\nshow „deutsch“\nshow “english”")
            .unwrap_or_else(|r| panic!("{}", plain_report(&r)));
        let json = serde_json::to_string(&p.body).unwrap();
        assert!(json.contains("„zitiert“ und “quoted”"), "{json}");
        assert!(json.contains(r#""v":"deutsch""#) && json.contains(r#""v":"english""#), "{json}");
    }

    #[test]
    fn sprache_der_app() {
        i18n::set_thread_lang(Lang::En);
        let p = compile("t.dicto", "language \"de-AT\"\nshow \"x\"").unwrap_or_else(|r| panic!("{}", plain_report(&r)));
        assert_eq!(p.lang.as_deref(), Some("de-AT"));
        assert!(codegen::html(&p, None).contains(r#"<html lang="de-AT" "#));
        assert!(err_in(Lang::En, "language \"<script>\"").contains("not a language code"));
    }

    #[test]
    fn send_ziele() {
        i18n::set_thread_lang(Lang::En);
        let p = compile(
            "t.dicto",
            "remember n from \"n.json\"\nmake x:\n    show button \"a\"\n    when button is clicked:\n        send n to \"a.json\"\nshow button \"b\"\nwhen button is clicked:\n    if n is empty:\n        send n to \"n.json\"\n    send n to \"{n}.json\"",
        )
        .unwrap_or_else(|r| panic!("{}", plain_report(&r)));
        let mut t = p.send_targets();
        t.sort();
        assert_eq!(t, vec!["a.json", "n.json"], "Adressen mit Platzhaltern zählen nicht");
    }

    #[test]
    fn runtime_sichert_links_ab() {
        let js = include_str!("../runtime/dicto.js");
        assert!(js.contains("safeUrl(str(ev(n.url, sc)), false)"));
        assert!(js.contains("safeUrl(str(ev(n.src, sc)), true)"));
    }
}

#[cfg(test)]
mod tests_playground {
    use super::*;

    #[test]
    fn json_fuer_den_playground() {
        i18n::set_thread_lang(i18n::Lang::En);
        let ok: serde_json::Value = serde_json::from_str(&compile_to_json("page \"Hi\"\nshow \"x\"")).unwrap();
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["title"], "Hi");
        assert!(ok["html"].as_str().unwrap().starts_with("<!DOCTYPE html>"));
        let bad: serde_json::Value = serde_json::from_str(&compile_to_json("shwo \"x\"\nprnt \"y\"")).unwrap();
        assert_eq!(bad["ok"], false);
        assert_eq!(bad["count"], 2);
        assert!(bad["errors"].as_str().unwrap().contains("Did you mean `show`?"));
    }
}

#[cfg(test)]
mod tests_v06 {
    use super::*;
    use i18n::Lang;

    fn ok(src: &str) -> ast::Program {
        i18n::set_thread_lang(Lang::De);
        compile("t.dicto", src).unwrap_or_else(|r| panic!("sollte kompilieren:\n{}", plain_report(&r)))
    }

    fn err(src: &str) -> String {
        i18n::set_thread_lang(Lang::De);
        match compile("t.dicto", src) {
            Ok(_) => panic!("sollte einen Fehler liefern:\n{src}"),
            Err(r) => plain_report(&r),
        }
    }

    fn json(p: &ast::Program) -> String {
        serde_json::to_string(p).unwrap()
    }

    #[test]
    fn dashboard_bausteine() {
        let p = ok(
            "remember xs as empty list\nshow grid:\n    show stat \"Anzahl\" with number of xs in green\n    show badge \"neu\" in red\nshow progress 3 of 4\nshow table xs with name, host as \"Adresse\"",
        );
        let j = json(&p);
        for k in [r#""k":"grid""#, r#""k":"stat""#, r#""k":"badge""#, r#""k":"progress""#, r#""k":"table""#] {
            assert!(j.contains(k), "{k} fehlt in {j}");
        }
        assert!(
            j.contains(r#"{"field":"name","label":"Name"}"#) && j.contains(r#"{"field":"host","label":"Adresse"}"#)
        );
        assert!(err("show stat \"Anzahl\" 5").contains("fehlt `with`"));
        assert!(
            err("show table xs").contains("fehlt `with`")
                || err("remember xs as empty list\nshow table xs").contains("fehlt `with`")
        );
    }

    #[test]
    fn zaehlen_mit_bedingung_und_contains() {
        let j = json(&ok(
            "remember todos as empty list\nremember q as \"\"\nshow number of todos where not done\nfor each t in todos where t.text contains q:\n    show t.text",
        ));
        assert!(j.contains(r#""k":"count""#) && j.contains(r#""field":"done","neg":true"#), "{j}");
        assert!(j.contains(r#""op":"contains""#));
    }

    #[test]
    fn checks_und_laden() {
        let p = ok(
            "check \"https://example.com\" as \"Web\"\nif checks is loading:\n    show \"…\"\nshow number of checks where online",
        );
        assert_eq!(p.checks.len(), 1);
        assert!(p.state.iter().any(|s| s.name == "checks" && s.fetch.as_deref() == Some("__dicto/checks")));
        assert!(json(&p).contains(r#""k":"loading","name":"checks""#));
        assert!(err("check \"ftp://x\" as \"X\"").contains("http://"));
        assert!(err("check \"javascript:alert(1)\" as \"X\"").contains("http://"));
        assert!(err("check \"https://a.at\" as \"A\"\ncheck \"https://b.at\" as \"A\"").contains("gibt es schon"));
        assert!(err("remember checks as 0\ncheck \"https://a.at\" as \"A\"").contains("reserviert"));
    }

    #[test]
    fn aussehen_und_navigation() {
        let p = ok("accent teal\nnavigation left\nscreen \"Start\" with icon \"🏠\":\n    show \"x\"");
        assert_eq!(p.accent.as_deref(), Some("teal"));
        assert!(p.nav_left);
        assert_eq!(p.screens[0].icon.as_deref(), Some("🏠"));
        assert!(codegen::html(&p, None).contains(r#"data-accent="teal""#));
        assert!(err("accent tael").contains("meintest du `teal`?"));
        assert!(err("navigation unten").contains("navigation left"));
    }

    #[test]
    fn rueckfrage_und_meldung() {
        let p = ok(
            "show \"{current time}\"\nshow button \"x\"\nwhen button is clicked:\n    confirm \"Sicher?\"\n    notify \"Fertig\" in green",
        );
        let j = json(&p);
        assert!(j.contains(r#""k":"confirm""#) && j.contains(r#""k":"notify""#), "{j}");
        assert!(j.contains(r#""k":"now","what":"time""#), "{j}");
    }

    #[test]
    fn csp_passt_zur_seite() {
        use sha2::{Digest, Sha256};
        let p = ok("show \"x\"");
        let page = codegen::page(&p, None);
        assert!(!page.csp.contains("unsafe-inline") && !page.csp.contains("unsafe-eval"));
        // Jedes eingebettete Skript muss genau mit seinem Hash in der Policy stehen.
        let mut rest = page.html.as_str();
        let mut found = 0;
        while let Some(i) = rest.find("<script>") {
            let body = &rest[i + 8..];
            let end = body.find("</script>").unwrap();
            let hash = Sha256::digest(&body.as_bytes()[..end]);
            let b64 = {
                // Gleiche Kodierung wie im Code-Generator, unabhängig nachgerechnet.
                const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
                let mut s = String::new();
                for c in hash.chunks(3) {
                    let n = c.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
                    for k in 0..4 {
                        s.push(if k <= c.len() { ABC[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
                    }
                }
                s
            };
            assert!(page.csp.contains(&format!("'sha256-{b64}'")), "Hash für Skript fehlt");
            found += 1;
            rest = &body[end..];
        }
        assert_eq!(found, 2);
        assert!(page.html.contains("http-equiv=\"Content-Security-Policy\""));
        assert!(!codegen::html_preview(&p).contains("Content-Security-Policy"));
    }
}

#[cfg(test)]
mod tests_v07 {
    use super::*;
    use i18n::Lang;

    fn ok(src: &str) -> ast::Program {
        i18n::set_thread_lang(Lang::De);
        compile("t.dicto", src).unwrap_or_else(|r| panic!("sollte kompilieren:\n{}", plain_report(&r)))
    }

    fn err(src: &str) -> String {
        i18n::set_thread_lang(Lang::De);
        match compile("t.dicto", src) {
            Ok(_) => panic!("sollte einen Fehler liefern:\n{src}"),
            Err(r) => plain_report(&r),
        }
    }

    const APIS: &str = "api \"todos\" is \"https://api.example.com/todos?user={user}\" with key from env \"TODO_KEY\" as header \"X-Api-Key\"\napi \"todo\" is \"https://api.example.com/todos/{id}\"\n";

    #[test]
    fn apis_und_methoden() {
        let p = ok(&format!(
            "{APIS}remember user as 1\nremember todos from api \"todos\"\nfor each t in todos:\n    show t.title\n    show button \"Fertig\"\n    when button is clicked:\n        set t.done to true\n        update t at api \"todo\" and remember answer as saved\n    show button \"Weg\"\n    when button is clicked:\n        delete t at api \"todo\"\n        remove t from todos\nshow button \"Neu\"\nwhen button is clicked:\n    send to api \"todos\":\n        title is \"x\"\n        done is false"
        ));
        let todos = p.api("todos").unwrap();
        assert_eq!(todos.params, vec!["user".to_string()]);
        assert_eq!(todos.methods, vec!["POST".to_string(), "GET".to_string()]);
        assert!(
            matches!(&todos.key, Some(ast::ApiKey { env, place: ast::KeyPlace::Header(h) }) if env == "TODO_KEY" && h == "X-Api-Key")
        );
        assert_eq!(p.api("todo").unwrap().methods, vec!["PUT".to_string(), "DELETE".to_string()]);
        // Adresse und Schlüssel landen nie im Browser.
        let j = serde_json::to_string(&p).unwrap();
        assert!(!j.contains("api.example.com") && !j.contains("TODO_KEY"), "{j}");
        assert!(j.contains(r#""apis":[{"name":"todos","params":["user"]}"#), "{j}");
        assert!(j.contains(r#""answer":"saved""#));
        assert!(p.state.iter().any(|s| s.name == "saved"), "Antwort-Variable wird angelegt");
    }

    #[test]
    fn adressen_mit_platzhaltern() {
        let p = ok(
            "remember city as \"Wien\"\nremember weather from \"data/{city}.json\"\nremember fixed from \"data.json\"",
        );
        assert!(p.state.iter().find(|s| s.name == "weather").unwrap().fetch_url.is_some());
        assert!(p.state.iter().find(|s| s.name == "fixed").unwrap().fetch_url.is_none());
        assert!(err("remember weather from \"data/{town}.json\"").contains("town"));
        // `update … at "…"` (PUT) darf `dicto serve` ebenfalls speichern.
        let p =
            ok("remember n as empty list\nshow button \"x\"\nwhen button is clicked:\n    update n at \"notes.json\"");
        assert_eq!(p.send_targets(), vec!["notes.json".to_string()]);
    }

    #[test]
    fn api_fehler() {
        assert!(err("api \"x\" is \"https://{host}/a\"").contains("Server-Teil"));
        assert!(err("api \"x\" is \"https://user@evil.com/a\"").contains("Server-Teil"));
        assert!(err("api \"x\" is \"ftp://a.at\"").contains("https://"));
        assert!(err("api \"x\" is \"https://a.at/{a-b}\"").contains("Platzhalter"));
        assert!(err("api \"x\" is \"https://a.at\" with key from env \"my key\"").contains("Umgebungsvariable"));
        assert!(err("api \"x\" is \"https://a.at\"\napi \"x\" is \"https://b.at\"").contains("gibt es schon"));
        let e = err(&format!("{APIS}remember user as 1\nremember todos from api \"todoz\""));
        assert!(e.contains("\"todoz\" gibt es nicht") && e.contains("\"todos\""), "{e}");
        assert!(err(&format!("{APIS}remember todos from api \"todos\"")).contains("braucht `user`"));
        let e = err(&format!("{APIS}show button \"x\"\nwhen button is clicked:\n    send 1 to api \"nope\""));
        assert!(e.contains("\"nope\" gibt es nicht"), "{e}");
        assert!(err("remember xs as empty list\nremember x as 1\nshow button \"x\"\nwhen button is clicked:\n    delete x from xs").contains("remove"));
        assert!(err("show button \"x\"\nwhen button is clicked:\n    send 1").contains("fehlt `to`"));
        assert!(
            err("show button \"x\"\nwhen button is clicked:\n    api \"x\" is \"https://a.at\"")
                .contains("geht `api` nicht")
        );
    }
}

#[cfg(test)]
mod tests_v08 {
    use super::*;
    use i18n::Lang;

    fn ok(src: &str) -> ast::Program {
        i18n::set_thread_lang(Lang::De);
        compile("t.dicto", src).unwrap_or_else(|r| panic!("sollte kompilieren:\n{}", plain_report(&r)))
    }

    fn err(src: &str) -> String {
        i18n::set_thread_lang(Lang::De);
        match compile("t.dicto", src) {
            Ok(_) => panic!("sollte einen Fehler liefern:\n{src}"),
            Err(r) => plain_report(&r),
        }
    }

    fn json(p: &ast::Program) -> String {
        serde_json::to_string(p).unwrap()
    }

    #[test]
    fn listen_mit_eintraegen() {
        let p = ok(
            "remember meals as \"Veggie\", \"Fish\", \"Surprise me\"\nkeep primes as 2, 3, 5\nshow choice called meal from meals\nfor each m in meals:\n    show m\nif primes contains 3:\n    show \"ok\"",
        );
        let j = json(&p);
        assert!(j.contains(r#""init":{"k":"items","items":[{"k":"text""#), "{j}");
        assert!(j.contains(r#"{"k":"num","v":5.0}]}"#), "{j}");
        assert!(err("remember a as \"x\",").contains("Nach dem Komma fehlt"));
        assert!(err("remember a as \"x\", nope").contains("nope"));
    }

    #[test]
    fn tage_rechnen() {
        let p = ok(
            "show date called due\nremember start as \"2026-01-01\"\nshow \"{days until due} / {days since start}\"\nif days until due is less than 0:\n    show \"overdue\"\nremember days as 3\nshow days",
        );
        let j = json(&p);
        assert!(j.contains(r#"{"k":"days","dir":"until","e":{"k":"var","path":["due"]}}"#), "{j}");
        assert!(j.contains(r#""k":"days","dir":"since""#), "{j}");
        assert!(err("show days until").contains("fehlt"));
    }

    #[test]
    fn listen_bearbeiten() {
        let p = ok(r#"remember meals as "Veggie", "Fish"
remember prices as 4, 10
remember todos as empty list
remember item as "x"
show "{first of meals} {the last item of meals} {item 2 of meals} {total of prices} {average hours of todos} {highest of prices}"
show button "x"
when button is clicked:
    add "Soup" to the front of meals
    add "Pasta" to meals before item 2
    add to the front of todos, keeping the last 5:
        text is "a"
    set item 1 of meals to "Tacos"
    remove the first from meals
    remove the last item from meals
    remove item 2 from meals
    remove all "Fish" from meals
    remove all todos where done
    remove all todos where text is "a"
    remove item from meals
    sort meals descending
    sort todos by text
    reverse meals
    shuffle prices"#);
        let j = json(&p);
        for needle in [
            r#""k":"pick","which":"first""#,
            r#""k":"pick","which":"last""#,
            r#""which":"item","index":{"k":"num","v":2.0}"#,
            r#""k":"agg","op":"total","e""#,
            r#""k":"agg","op":"average","field":"hours""#,
            r#""front":true"#,
            r#""before":{"k":"num","v":2.0}"#,
            r#""k":"set_at""#,
            r#""k":"remove_at","which":"first""#,
            r#""k":"remove_at","which":"item""#,
            r#""k":"remove_all""#,
            r#""k":"remove_where","target":{"path":["todos"]},"field":"done","neg":false"#,
            r#""field":"text","neg":false,"is":{"k":"text""#,
            r#""k":"remove","value":{"k":"var","path":["item"]}"#,
            r#""k":"sort","target":{"path":["meals"]},"desc":true"#,
            r#""by":"text","desc":false"#,
            r#""k":"reverse""#,
            r#""k":"shuffle""#,
        ] {
            assert!(j.contains(needle), "{needle} fehlt in {j}");
        }
        assert!(err("remember n as 0\nshow button \"x\"\nwhen button is clicked:\n    sort n").contains("keine Liste"));
        assert!(
            err("remember xs as 1, 2\nshow button \"x\"\nwhen button is clicked:\n    remove item 2 of xs")
                .contains("`from`")
        );
        assert!(err("remember sort as 1").contains("Dicto-Wort"));
    }

    #[test]
    fn diagramme() {
        let p = ok(
            "remember h as empty list\nremember n as \"x\"\nshow chart h where online with ms by name over checked in green\nshow bar chart h with hours by title\nshow chart h where name is n with ms\nevery 5 seconds:\n    add all h to h, keeping the last 100",
        );
        let j = json(&p);
        assert!(
            j.contains(r#""k":"chart","kind":"line""#)
                && j.contains(r#""only":"online""#)
                && j.contains(r#""by":"name","over":"checked""#),
            "{j}"
        );
        assert!(j.contains(r#""kind":"bar""#) && j.contains(r#""only_is":{"k":"var","path":["n"]}"#), "{j}");
        assert!(j.contains(r#""all":true,"keep":100"#), "{j}");
        assert!(err("remember h as empty list\nshow chart h").contains("fehlt `with`"));
        assert!(err("remember h as empty list\nshow bar chart h with x over t").contains("keine Zeitachse"));
        assert!(err("remember h as empty list\nshow bar h with x").contains("erwarte ich `chart`"));
        assert!(
            err("remember h as empty list\nshow button \"x\"\nwhen button is clicked:\n    add 1 to h, keeping the last 0")
                .contains("ganze Zahl")
        );
    }

    #[test]
    fn formularfelder() {
        let p = ok(
            "remember xs as empty list\nshow text area called note with hint \"Notiz\"\nshow date called due required\nshow email called mail required\nshow choice called prio from \"a\", \"b\" with hint \"Bitte\"\nshow dropdown called pick from xs\nshow input called name with hint \"Name\" required",
        );
        let j = json(&p);
        for k in [
            r#""kind":"area""#,
            r#""kind":"date","required":true"#,
            r#""kind":"email","required":true"#,
            r#""kind":"choice","options":[{"k":"text""#,
        ] {
            assert!(j.contains(k), "{k} fehlt in {j}");
        }
        assert_eq!(
            p.state
                .iter()
                .filter(|s| ["note", "due", "mail", "prio", "pick", "name"].contains(&s.name.as_str()))
                .count(),
            6
        );
        assert!(err("show choice called prio").contains("fehlt `from"));
        assert!(err("show date due").contains("called"));
    }

    #[test]
    fn code_bloecke() {
        let p = ok(
            "show card:\n    show code:\n        fn main() {\n            let v = [1, 2]; // {kein Platzhalter} % ü\n\n        }\n    show \"danach\"\nshow code:\n    cargo install dicto",
        );
        let j = json(&p);
        assert!(
            j.contains(r#""k":"code","text":"fn main() {\n    let v = [1, 2]; // {kein Platzhalter} % ü\n\n}""#),
            "{j}"
        );
        assert!(j.contains(r#""text":"cargo install dicto""#), "{j}");
        assert!(err("show code").contains("show code:"));
    }

    #[test]
    fn themes_und_eigene_klassen() {
        let p = ok(
            "show \"x\" as \"hero\"\nshow card as \"pricing\":\n    show link \"Go\" to \"https://example.com\" as button\nshow grid in green as \"a-1\":\n    show \"y\"",
        );
        let j = json(&p);
        assert!(
            j.contains(r#""style":["x-hero"]"#)
                && j.contains(r#""style":["x-button"]"#)
                && j.contains(r#""style":["green","x-a-1"]"#),
            "{j}"
        );
        assert!(err("show \"x\" as \"Hero!\"").contains("geht nicht als Name"));
        assert!(err("theme \"../x.css\"").contains("Projektordner"));
        assert!(err("theme \"site.css\"").contains("nicht im Playground"), "ohne Dateien kein Theme");
        // mit Datei: CSS landet in der Seite und ist per Hash erlaubt
        let dir = std::env::temp_dir().join(format!("dicto-theme-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("site.css"), ".is-hero{color:red}").unwrap();
        std::fs::write(dir.join("app.dicto"), "theme \"site.css\"\nshow \"x\" as \"hero\"").unwrap();
        let p = compile_file(&dir.join("app.dicto")).unwrap_or_else(|e| panic!("{}", plain_report(&e)));
        let page = codegen::page(&p, None);
        assert!(page.html.contains("<style>.is-hero{color:red}</style>"));
        assert_eq!(page.csp.matches("'sha256-").count(), 4, "Daten, Skript, Stil und Theme: {}", page.csp);
        std::fs::write(dir.join("site.css"), "x</style><script>").unwrap();
        assert!(plain_report(&compile_file(&dir.join("app.dicto")).unwrap_err()).contains("</style"));
    }

    #[test]
    fn kopieren() {
        let p = ok(
            "remember name as \"Novus Orbis\"\nshow button \"Kopieren\"\nwhen button is clicked:\n    copy name\n    copy \"Gilde: {name}\" to clipboard\n    notify \"Kopiert\" in green",
        );
        let j = json(&p);
        assert_eq!(j.matches("\"k\":\"copy\"").count(), 2, "{j}");
        assert!(err("show button \"x\"\nwhen button is clicked:\n    copy").contains("Was soll ich kopieren?"));
        assert!(err("show button \"x\"\nwhen button is clicked:\n    copy wer").contains("wer"));
        assert!(err("show button \"x\"\nwhen button is clicked:\n    copy \"a\" to tasche").contains("clipboard"));
        assert!(err("copy \"a\"").contains("nur als Reaktion"));
        assert!(err("show button \"x\"\nwhen button is clicked:\n    cpy \"a\"").contains("copy"), "Tippfehler");
        // `copy` bleibt als Name erlaubt
        ok("remember copy as \"x\"\nshow copy");
    }

    #[test]
    fn aufklappen() {
        let p = ok(
            "show details \"Sind Anfänger willkommen?\":\n    show \"Ja, sehr gerne.\"\nshow details \"Mehr\" open as \"faq\":\n    show \"offen\"",
        );
        let j = json(&p);
        assert!(j.contains("\"details\"") && j.contains("Sind Anfänger willkommen?"), "{j}");
        assert_eq!(j.matches("\"open\":true").count(), 1, "{j}");
        assert!(j.contains("\"x-faq\""), "{j}");
        // Inhalt wird geprüft wie überall
        assert!(err("show details \"F\":\n    show wer").contains("wer"));
        // ohne Inhalt geht es nicht
        assert!(err("show details \"F\"").contains(':'));
        // die Frage ist ein Sprungziel
        ok(
            "show link \"FAQ\" to \"#sind-anfaenger-willkommen\"\nshow details \"Sind Anfänger willkommen?\":\n    show \"Ja\"",
        );
        // eine Variable namens `details` bleibt erlaubt
        ok("remember details as \"x\"\nshow details");
        // in Schleifen mit berechnetem Text
        ok(
            "remember fragen as empty list\nfor each f in fragen:\n    show details \"{f.frage}\":\n        show f.antwort",
        );
    }

    #[test]
    fn bildbeschreibung() {
        let p = ok("show image \"gilde.webp\" described as \"Unsere Gilde vor Sturmwind\"\nshow image \"deko.svg\"");
        let j = json(&p);
        assert!(j.contains("\"alt\"") && j.contains("Unsere Gilde vor Sturmwind"), "{j}");
        assert_eq!(j.matches("\"alt\"").count(), 1, "ohne Beschreibung kein alt: {j}");
        // auch berechnet, aus Variablen
        ok(
            "remember leute as empty list\nfor each m in leute:\n    show image m.bild described as \"Foto von {m.name}\"",
        );
        ok("remember t as \"x\"\nshow image \"a.png\" described as t");
        assert!(err("show image \"a.png\" described \"x\"").contains("Nach `described` fehlt `as`"));
        assert!(err("show image \"a.png\" described as wer").contains("wer"));
    }

    #[test]
    fn sprungziele() {
        // Überschriften und Kartentitel sind Sprungziele, auch auf Seiten und in Bausteinen
        ok("show link \"a\" to \"#ueber-uns\"\nshow heading \"Über uns\"");
        ok("show link \"a\" to \"#faq-2\"\nshow heading \"FAQ\"\nshow heading \"FAQ\"");
        ok("show link \"a\" to \"#team\"\nshow card:\n    title is \"Team\"");
        ok("screen \"Start\":\n    show link \"a\" to \"#kontakt\"\nscreen \"Hilfe\":\n    show heading \"Kontakt\"");
        // nach oben, Seitenwechsel und fremde Adressen prüft niemand
        ok("show link \"a\" to \"#top\"\nshow link \"b\" to \"#\"\nshow link \"c\" to \"https://example.com/#x\"");
        // steht eine Überschrift erst zur Laufzeit fest, lässt sich nichts prüfen
        ok("remember t as \"x\"\nshow heading t\nshow link \"a\" to \"#irgendwas\"");
        let e = err("show heading \"Kontakt\"\nshow link \"a\" to \"#kontak\"");
        assert!(e.contains("Sprungziel \"#kontak\" gibt es nicht") && e.contains("#kontakt"), "{e}");
        let e = err("show heading \"Über uns\"\nshow link \"a\" to \"#Über uns\"");
        assert!(e.contains("meintest du \"#ueber-uns\""), "{e}");
        let e = err("show link \"a\" to \"#nirgends\"");
        assert!(e.contains("Jede Überschrift ist ein Sprungziel"), "{e}");
    }

    #[test]
    fn beschreibung_fuer_suchmaschinen() {
        let p = ok("page \"Lunch\"\ndescription \"Pick what's for lunch,   in <one> click & done.\"\nshow \"x\"");
        let html = codegen::page(&p, None).html;
        let d = "Pick what's for lunch, in &lt;one&gt; click &amp; done.";
        assert!(html.contains(&format!(r#"<meta name="description" content="{d}">"#)), "{html}");
        assert!(html.contains(&format!(r#"<meta property="og:description" content="{d}">"#)), "{html}");
        assert!(html.contains(r#"<meta property="og:title" content="Lunch">"#), "{html}");
        // gehört nicht in die Daten für die Laufzeit
        assert!(!json(&p).contains("description"));
        // ohne Beschreibung keine Meta-Zeilen
        assert!(!codegen::page(&ok("show \"x\""), None).html.contains("og:"));
        assert!(err("description \"  \"").contains("leer"));
        assert!(err("description \"a\"\ndescription \"b\"").contains("schon eine"));
        assert!(err("show \"x\"\nwhen button is clicked:\n    description \"a\"").contains("description"));
        assert!(err("descripton \"a\"").contains("description"), "Tippfehler wird erkannt");
        // bleibt als Name erlaubt
        ok(
            "remember description as \"x\"\nshow description\nremember items as empty list\nfor each i in items:\n    show i.description",
        );
    }

    #[test]
    fn eigenes_icon() {
        assert!(err("icon \"logo.gif\"").contains("Projektordner"));
        assert!(err("icon \"../logo.svg\"").contains("Projektordner"));
        assert!(err("icon \"logo.svg\"").contains("nicht im Playground"));
        assert!(err("show \"x\"\nwhen button is clicked:\n    icon \"a.svg\"").contains("icon"));
        let dir = std::env::temp_dir().join(format!("dicto-icon-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bilder")).unwrap();
        std::fs::write(dir.join("app.dicto"), "icon \"logo.svg\"\nnavigation left\nshow \"x\"").unwrap();
        // fehlt die Datei, sagt der Compiler das
        assert!(plain_report(&compile_file(&dir.join("app.dicto")).unwrap_err()).contains("gibt es nicht"));
        std::fs::write(dir.join("logo.svg"), "<svg/>").unwrap();
        let p = compile_file(&dir.join("app.dicto")).unwrap_or_else(|e| panic!("{}", plain_report(&e)));
        let page = codegen::page(&p, None);
        assert!(page.html.contains(r#"<link rel="icon" href="logo.svg">"#), "{}", page.html);
        assert!(json(&p).contains(r#""icon":"logo.svg""#));
        // in einer eingebundenen Datei: Pfad relativ zur Haupt-App
        std::fs::write(dir.join("bilder/logo.png"), "x").unwrap();
        std::fs::write(dir.join("bilder/marke.dicto"), "icon \"logo.png\"").unwrap();
        std::fs::write(dir.join("app.dicto"), "use \"bilder/marke\"\nshow \"x\"").unwrap();
        let p = compile_file(&dir.join("app.dicto")).unwrap_or_else(|e| panic!("{}", plain_report(&e)));
        assert_eq!(p.icon.as_deref(), Some("bilder/logo.png"));
        // ohne icon bleibt das leere Favicon (kein Abruf von /favicon.ico)
        assert!(codegen::page(&ok("show \"x\""), None).html.contains(r#"<link rel="icon" href="data:,">"#));
    }

    #[test]
    fn detailseiten() {
        let p = ok(
            "remember checks2 as empty list\nscreen \"Server\":\n    for each site in checks2:\n        show link site.name to page \"Server/{site.name}\"\n        show button \"Mehr\"\n        when button is clicked:\n            go to \"server/{site.name}\"\nscreen \"Server/{name}\":\n    show heading name\n    show link \"Zurück\" to page \"Server\"",
        );
        assert_eq!(p.screens[1].slug, "server/{name}");
        assert_eq!(p.screens[1].params, vec!["name".to_string()]);
        let j = json(&p);
        assert!(j.contains(r#""page":true"#) && j.contains(r#""to":{"k":"text""#), "{j}");
        assert!(
            err("screen \"A/{x}\":\n    show \"a\"\nscreen \"B\":\n    show link \"x\" to page \"C/{x}\"")
                .contains("\"C/{…}\" gibt es nicht")
        );
        assert!(err("screen \"A/{1x}\":\n    show \"a\"").contains("kein gültiger Platzhalter"));
        assert!(err("screen \"A/x{y}\":\n    show \"a\"").contains("allein zwischen zwei `/`"));
        assert!(
            err("screen \"A\":\n    show name").contains("`name` kenne ich nicht"),
            "Platzhalter gibt es nur auf ihrer Seite"
        );
    }
}
