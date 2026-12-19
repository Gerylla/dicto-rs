//! Welche Dateien gehören zur App?
//!
//! `dicto build` kopiert, `dicto dev` und `dicto serve` liefern nur Dateien aus, die die App
//! wirklich benutzt, und alles im Ordner `public/`:
//!
//! - `icon "logo.svg"`, `show image "foto.webp"`, `remember x from "daten.json"`
//! - Links auf eigene Dateien: `show link "Plan" to "plan.pdf"`
//! - Schriften und Bilder, die das Theme mit `url(…)` einbindet
//! - berechnete Pfade mit festem Ordner: `show image "fotos/{m.name}.webp"` → alle `fotos/*.webp`
//!
//! So landen keine `package.json` oder Notizen aus Versehen im Netz. Pfade, die erst im Browser
//! feststehen (`show image m.foto`), funktionieren über `public/`.

use std::fs;
use std::path::Path;

use crate::ast::{Expr, Node, Part, Program};

/// Der Ordner, der unverändert mit ausgeliefert wird.
pub const PUBLIC: &str = "public";

#[derive(Debug, Default, PartialEq)]
pub struct Assets {
    /// Dateien relativ zum App-Ordner, mit `/` getrennt
    pub files: Vec<String>,
    /// Berechnete Pfade mit festem Ordner: (Ordner, Endung)
    pub patterns: Vec<(String, String)>,
    /// Pfade, die erst im Browser feststehen, wie sie im Code stehen (für Hinweise)
    pub dynamic: Vec<String>,
    /// Verweise auf Dateien, die es nicht gibt
    pub missing: Vec<String>,
    /// Verweise aus dem Projektordner hinaus (`../geheim.json`)
    pub outside: Vec<String>,
}

enum Local {
    /// keine eigene Datei: Webadresse, Sprungziel, `data:` …
    Not,
    Outside,
    Path(String),
}

/// Ein Verweis aus der App → Pfad relativ zum App-Ordner.
fn local(url: &str) -> Local {
    let url = url.split(['?', '#']).next().unwrap_or("").trim();
    if url.is_empty() || url.starts_with("//") || url.starts_with("__dicto/") {
        return Local::Not;
    }
    // `https:`, `mailto:`, `data:` … (ein Doppelpunkt vor dem ersten `/`)
    if url.split('/').next().is_some_and(|first| first.contains(':')) {
        return Local::Not;
    }
    match normalize(url.trim_start_matches('/')) {
        Some(p) if p.is_empty() => Local::Not,
        Some(p) => Local::Path(p),
        None => Local::Outside,
    }
}

/// `a/./b/../c.png` → `a/c.png`; `None`, wenn der Pfad aus dem Ordner hinausführt
/// oder versteckte Dateien (`.env`) betrifft.
fn normalize(path: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                out.pop()?;
            }
            s if s.starts_with('.') => return None,
            s => out.push(s),
        }
    }
    Some(out.join("/"))
}

fn ext_of(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    name.rsplit_once('.').map(|(_, e)| e).filter(|e| !e.is_empty())
}

impl Assets {
    /// Darf `url` (relativ zum App-Ordner) ausgeliefert werden?
    pub fn allows(&self, url: &str) -> bool {
        let Some(url) = normalize(url) else { return false };
        if self.files.contains(&url) {
            return true;
        }
        let (dir, name) = url.rsplit_once('/').unwrap_or(("", &url));
        self.patterns.iter().any(|(d, e)| d == dir && ext_of(name).is_some_and(|x| x.eq_ignore_ascii_case(e)))
    }

    /// Alle Dateien, die `dicto build` kopiert, ohne `public/` (siehe [`public_files`]).
    pub fn to_copy(&self, dir: &Path) -> Vec<String> {
        let mut all = self.files.clone();
        for (d, e) in &self.patterns {
            let Ok(entries) = fs::read_dir(dir.join(d)) else { continue };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let rel = if d.is_empty() { name.clone() } else { format!("{d}/{name}") };
                if entry.path().is_file()
                    && !name.starts_with('.')
                    && ext_of(&name).is_some_and(|x| x.eq_ignore_ascii_case(e))
                    && !all.contains(&rel)
                {
                    all.push(rel);
                }
            }
        }
        all.sort();
        all
    }

    fn add(&mut self, url: &str, dir: &Path, must_exist: bool) {
        match local(url) {
            Local::Not => {}
            Local::Outside => push(&mut self.outside, url),
            Local::Path(p) => {
                if dir.join(&p).is_file() {
                    push(&mut self.files, &p);
                } else if dir.join(PUBLIC).join(&p).is_file() {
                    // kommt über `public/`
                } else if must_exist {
                    push(&mut self.missing, &p);
                }
            }
        }
    }

    /// Ein Pfad mit `{…}`: fester Ordner und feste Endung → alle passenden Dateien.
    fn add_computed(&mut self, parts: &[Part], shown: String) {
        let first = match parts.first() {
            Some(Part::Lit { v }) => v.as_str(),
            _ => "",
        };
        let last = match parts.last() {
            Some(Part::Lit { v }) => v.as_str(),
            _ => "",
        };
        // Webadressen und alles mit `?`, `#` vor dem Platzhalter interessiert hier nicht
        if !matches!(local(&format!("{first}x")), Local::Path(_) | Local::Outside) {
            return;
        }
        let dir = first.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let ext = last.rsplit_once('.').map(|(_, e)| e).filter(|e| !e.is_empty() && !e.contains(['/', '?', '#']));
        match (normalize(dir), ext, first.contains('/')) {
            (Some(d), Some(e), true) if !d.is_empty() => {
                let pat = (d, e.to_lowercase());
                if !self.patterns.contains(&pat) {
                    self.patterns.push(pat);
                }
            }
            (None, _, _) => push(&mut self.outside, &shown),
            _ => push(&mut self.dynamic, &shown),
        }
    }

    fn expr(&mut self, e: &Expr, dir: &Path, must_exist: bool, shown: impl FnOnce() -> String) {
        match e {
            Expr::Text { parts } => {
                if parts.iter().all(|p| matches!(p, Part::Lit { .. })) {
                    let s: String = parts
                        .iter()
                        .map(|p| match p {
                            Part::Lit { v } => v.as_str(),
                            Part::Expr { .. } => "",
                        })
                        .collect();
                    self.add(&s, dir, must_exist);
                } else {
                    self.add_computed(parts, shown());
                }
            }
            _ => push(&mut self.dynamic, &shown()),
        }
    }

    fn nodes(&mut self, nodes: &[Node], dir: &Path) {
        for n in nodes {
            match n {
                Node::Image { src, .. } => self.expr(src, dir, true, || format!("show image {}", show(src))),
                // Links zeigen oft auf Seiten des Servers – nur mitnehmen, was es als Datei gibt
                Node::Link { url, page: false, .. } => {
                    if let Expr::Text { parts } = url
                        && parts.iter().all(|p| matches!(p, Part::Lit { .. }))
                    {
                        self.expr(url, dir, false, String::new);
                    }
                }
                Node::Card { children, .. }
                | Node::Details { children, .. }
                | Node::Each { children, .. }
                | Node::Grid { children, .. } => self.nodes(children, dir),
                Node::If { then, otherwise, .. } => {
                    self.nodes(then, dir);
                    self.nodes(otherwise, dir);
                }
                _ => {}
            }
        }
    }
}

fn push(list: &mut Vec<String>, s: &str) {
    if !list.iter().any(|x| x == s) {
        list.push(s.to_string());
    }
}

/// Kurz, wie ein Ausdruck im Code aussieht (für Hinweise).
fn show(e: &Expr) -> String {
    match e {
        Expr::Text { parts } => {
            let inner: String = parts
                .iter()
                .map(|p| match p {
                    Part::Lit { v } => v.clone(),
                    Part::Expr { .. } => "{…}".into(),
                })
                .collect();
            format!("\"{inner}\"")
        }
        Expr::Var { path, .. } => path.join("."),
        _ => "…".into(),
    }
}

/// Sammelt alles ein, was die App aus ihrem Ordner `dir` braucht.
pub fn collect(p: &Program, dir: &Path) -> Assets {
    let mut a = Assets::default();
    if let Some(icon) = &p.icon {
        a.add(icon, dir, true);
    }
    for s in &p.state {
        if s.fetch_api.is_some() {
            continue;
        }
        match (&s.fetch_url, &s.fetch) {
            // Startdaten dürfen fehlen: `keep`/`send` legen sie beim Speichern an
            (None, Some(f)) => a.add(f, dir, false),
            (Some(e), _) => a.expr(e, dir, false, || format!("remember {} from {}", s.name, show(e))),
            _ => {}
        }
    }
    a.nodes(&p.body, dir);
    for k in &p.components {
        a.nodes(&k.body, dir);
    }
    for sc in &p.screens {
        a.nodes(&sc.body, dir);
    }
    if let Some(css) = &p.theme_css {
        for url in css_urls(css) {
            a.add(&url, dir, true);
        }
    }
    a.files.sort();
    a
}

/// Alle Dateien in `public/`, relativ zu diesem Ordner (versteckte Dateien nicht).
pub fn public_files(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, rel: &str, out: &mut Vec<String>, depth: usize) {
        let Ok(entries) = fs::read_dir(base.join(rel)) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let path = if rel.is_empty() { name } else { format!("{rel}/{name}") };
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && depth < 16 {
                walk(base, &path, out, depth + 1);
            } else if kind.is_file() {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(&dir.join(PUBLIC), "", &mut out, 0);
    out.sort();
    out
}

/// Die Adressen in `url(…)` eines Stylesheets.
fn css_urls(css: &str) -> Vec<String> {
    let mut out = Vec::new();
    each_url(css, |u| out.push(u.to_string()));
    out
}

fn each_url(css: &str, mut f: impl FnMut(&str)) {
    let lower = css.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("url(") {
        let start = from + i + 4;
        let Some(len) = css[start..].find(')') else { break };
        f(css[start..start + len].trim().trim_matches(['"', '\'']).trim());
        from = start + len;
    }
}

/// `theme "styles/site.css"` wird in die Seite eingebettet. Damit `url(../fonts/a.woff2)` danach
/// noch stimmt, werden eigene Pfade auf den App-Ordner umgerechnet (`prefix` = Ordner des Themes).
pub fn rebase_css(css: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        return css.to_string();
    }
    let lower = css.to_ascii_lowercase();
    let mut out = String::with_capacity(css.len());
    let mut from = 0;
    while let Some(i) = lower[from..].find("url(") {
        let start = from + i + 4;
        let Some(len) = css[start..].find(')') else { break };
        out.push_str(&css[from..start]);
        let raw = &css[start..start + len];
        let inner = raw.trim();
        let quote = inner.chars().next().filter(|c| *c == '"' || *c == '\'');
        let url = inner.trim_matches(['"', '\'']).trim();
        // `../fonts/a.woff2` führt erst zusammen mit dem Ordner des Themes wieder in die App
        let rebased = match local(url) {
            Local::Path(_) | Local::Outside if !url.starts_with('/') => {
                // Anhang wie `?v=2` oder `#iefix` behalten
                let cut = url.find(['?', '#']).unwrap_or(url.len());
                normalize(&format!("{prefix}/{}", &url[..cut])).map(|p| format!("{p}{}", &url[cut..]))
            }
            _ => None,
        };
        match rebased {
            Some(r) => {
                let q = quote.map(String::from).unwrap_or_default();
                out.push_str(&format!("{q}{r}{q}"));
            }
            None => out.push_str(raw),
        }
        from = start + len;
    }
    out.push_str(&css[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pfade() {
        assert!(matches!(local("https://x.at/a.png"), Local::Not));
        assert!(matches!(local("data:image/png;base64,xx"), Local::Not));
        assert!(matches!(local("#kontakt"), Local::Not));
        assert!(matches!(local("mailto:a@b.at"), Local::Not));
        assert!(matches!(local("../geheim.json"), Local::Outside));
        assert!(matches!(local(".env"), Local::Outside));
        assert!(matches!(local("./bilder/../a.png?v=2"), Local::Path(p) if p == "a.png"));
        assert!(matches!(local("/fonts/a.woff2"), Local::Path(p) if p == "fonts/a.woff2"));
    }

    #[test]
    fn css_umrechnen() {
        let css = "@font-face{src:url(\"../fonts/a.woff2?v=1\") format('woff2')}\n.h{background:url(img/b.png)}\n.x{background:url(data:image/png;base64,AA) , url(https://x.at/c.png)}";
        let r = rebase_css(css, "styles");
        assert!(r.contains("url(\"fonts/a.woff2?v=1\")"), "{r}");
        assert!(r.contains("url(styles/img/b.png)"), "{r}");
        assert!(r.contains("url(data:image/png;base64,AA)") && r.contains("url(https://x.at/c.png)"), "{r}");
        assert_eq!(css_urls(&r)[..2], ["fonts/a.woff2?v=1".to_string(), "styles/img/b.png".to_string()]);
        assert_eq!(rebase_css(css, ""), css);
    }

    /// Ein kleines Projekt auf der Platte: was kommt mit, was nicht?
    #[test]
    fn projekt() {
        let dir = std::env::temp_dir().join(format!("dicto-assets-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let files = [
            (
                "app.dicto",
                "page \"Gilde\"\ntheme \"styles/site.css\"\nicon \"bilder/icon.svg\"\nremember mitglieder from \"daten/mitglieder.json\"\nremember neu from \"neu.json\"\nshow image \"bilder/hero.webp\"\nshow image \"fehlt.png\"\nshow image \"robots-bild.png\"\nshow link \"Plan\" to \"plan.pdf\"\nshow link \"Seite\" to \"https://example.com/a.png\"\nfor each m in mitglieder:\n    show image \"fotos/{m.name}.webp\"\n    show image m.bild\n",
            ),
            ("styles/site.css", "@font-face{src:url(../fonts/a.woff2)}\n.h{background:url('img/b.png')}"),
            ("styles/img/b.png", "png"),
            ("fonts/a.woff2", "font"),
            ("fonts/unbenutzt.woff2", "font"),
            ("bilder/icon.svg", "<svg/>"),
            ("bilder/hero.webp", "webp"),
            ("bilder/alt.webp", "webp"),
            ("daten/mitglieder.json", "[]"),
            ("fotos/anna.webp", "webp"),
            ("fotos/anna.png", "png"),
            ("plan.pdf", "pdf"),
            ("package.json", "{}"),
            ("links.json", "{}"),
            ("notizen.txt", "geheim"),
            ("public/robots.txt", "User-agent: *"),
            ("public/robots-bild.png", "png"),
            ("public/schriften/x.woff2", "font"),
            ("public/.env", "GEHEIM=1"),
        ];
        for (name, content) in files {
            fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
            fs::write(dir.join(name), content).unwrap();
        }
        let p = crate::compile_file(&dir.join("app.dicto")).unwrap();
        // das Theme wird eingebettet, die Pfade zeigen jetzt vom App-Ordner aus
        let css = p.theme_css.as_deref().unwrap();
        assert!(css.contains("url(fonts/a.woff2)") && css.contains("url('styles/img/b.png')"), "{css}");
        let a = collect(&p, &dir);
        assert_eq!(
            a.files,
            [
                "bilder/hero.webp",
                "bilder/icon.svg",
                "daten/mitglieder.json",
                "fonts/a.woff2",
                "plan.pdf",
                "styles/img/b.png"
            ]
        );
        assert_eq!(a.patterns, [("fotos".to_string(), "webp".to_string())]);
        assert_eq!(a.missing, ["fehlt.png"]);
        assert_eq!(a.dynamic, ["show image m.bild"]);
        assert!(a.to_copy(&dir).contains(&"fotos/anna.webp".to_string()));
        assert!(!a.to_copy(&dir).contains(&"fotos/anna.png".to_string()));
        for nein in
            ["package.json", "links.json", "notizen.txt", "fonts/unbenutzt.woff2", "bilder/alt.webp", "styles/site.css"]
        {
            assert!(!a.allows(nein), "{nein} darf nicht mit");
        }
        assert_eq!(public_files(&dir), ["robots-bild.png", "robots.txt", "schriften/x.woff2"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn muster() {
        let a = Assets {
            files: vec!["a.png".into()],
            patterns: vec![("fotos".into(), "webp".into())],
            ..Default::default()
        };
        assert!(a.allows("a.png") && a.allows("./a.png"));
        assert!(a.allows("fotos/x.webp") && a.allows("fotos/Y.WEBP"));
        assert!(!a.allows("fotos/x.png") && !a.allows("fotos/sub/x.webp") && !a.allows("package.json"));
        assert!(!a.allows("../a.png"));
    }
}
