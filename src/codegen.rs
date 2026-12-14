//! Macht aus dem Syntaxbaum eine fertige, eigenständige HTML-Seite.

use crate::ast::Program;

const CSS: &str = include_str!("../runtime/dicto.css");
const JS: &str = include_str!("../runtime/dicto.js");

/// Runtime ohne Kommentare und Einrückung – verändert keinen Code, spart aber rund ein Drittel.
fn compact_js() -> &'static str {
    static JS_COMPACT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    JS_COMPACT.get_or_init(|| {
        JS.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")).collect::<Vec<_>>().join("\n")
    })
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Eine fertige Seite samt ihrer Content-Security-Policy.
pub struct Page {
    pub html: String,
    /// Für den HTTP-Header (`dicto serve`/`dev`); steht zusätzlich als `<meta>` in der Seite.
    pub csp: String,
}

/// `dev` = aktuelle Versionsnummer im Dev-Modus (für Live-Reload), sonst `None`.
pub fn html(p: &Program, dev: Option<u64>) -> String {
    page(p, dev).html
}

/// Seite mit strenger Content-Security-Policy: Nur genau die eingebauten Skripte dürfen laufen.
pub fn page(p: &Program, dev: Option<u64>) -> Page {
    render(p, dev, true)
}

/// Für eingebettete Vorschauen (Playground), die eigene Hilfsskripte einschleusen – ohne CSP.
pub fn html_preview(p: &Program) -> String {
    render(p, None, false).html
}

fn render(p: &Program, dev: Option<u64>, with_csp: bool) -> Page {
    let json = serde_json::to_string(p).expect("Programm lässt sich immer serialisieren").replace("</", "<\\/");
    let title = esc(&p.title);
    let lang = esc(p.lang.as_deref().unwrap_or("en"));
    let accent = esc(p.accent.as_deref().unwrap_or("indigo"));
    let dev = dev.map(|v| format!("window.__DICTO_DEV__={v};")).unwrap_or_default();
    let data = format!("window.__DICTO__={json};{dev}");
    let js = compact_js();
    // `theme "site.css"`: eigenes Stylesheet nach dem eingebauten – ebenfalls per Hash erlaubt
    let theme = p.theme_css.as_deref().unwrap_or("");
    let theme_hash = if theme.is_empty() { String::new() } else { format!(" {}", sha256_source(theme)) };
    let csp = format!(
        "default-src 'self'; script-src {} {}; style-src {}{theme_hash}; img-src 'self' https: data:; connect-src 'self' https:; \
         font-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'",
        sha256_source(&data),
        sha256_source(js),
        sha256_source(CSS),
    );
    let icon = p.icon.as_deref().map(esc).unwrap_or_else(|| "data:,".to_string());
    // `description "…"`: für Suchmaschinen und Link-Vorschauen (Messenger, Discord, …)
    let description = p
        .description
        .as_deref()
        .map(|d| {
            let d = esc(d);
            format!(
                "<meta name=\"description\" content=\"{d}\">\n<meta property=\"og:title\" content=\"{title}\">\n<meta property=\"og:description\" content=\"{d}\">\n"
            )
        })
        .unwrap_or_default();
    let theme_tag = if theme.is_empty() { String::new() } else { format!("\n<style>{theme}</style>") };
    let meta = if with_csp {
        format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{csp}\">\n")
    } else {
        String::new()
    };
    let html = format!(
        r#"<!DOCTYPE html>
<html lang="{lang}" data-accent="{accent}">
<head>
<meta charset="utf-8">
{meta}<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<meta name="generator" content="Dicto {version}">
{description}<title>{title}</title>
<link rel="icon" href="{icon}">
<style>{CSS}</style>{theme_tag}
</head>
<body>
<div id="app" class="dicto-app"></div>
<script>{data}</script>
<script>{js}</script>
</body>
</html>
"#,
        version = env!("CARGO_PKG_VERSION"),
    );
    Page { html, csp: format!("{csp}; frame-ancestors 'self'") }
}

/// `'sha256-…'` für ein eingebettetes Skript oder Stylesheet.
fn sha256_source(content: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("'sha256-{}'", base64(&Sha256::digest(content.as_bytes())))
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Seite, die im Dev-Modus statt der App erscheint, solange ein Fehler im Code ist.
pub fn error_page(report: &str, version: u64) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<title>Dicto – {title}</title>
<style>
body{{margin:0;background:#16140f;color:#ece8df;font:15px/1.5 ui-sans-serif,system-ui,sans-serif}}
.wrap{{max-width:900px;margin:0 auto;padding:48px 24px}}
h1{{font-size:1.2rem;margin:0 0 4px;color:#f2b8a6}}
p{{margin:0 0 20px;color:#9a9488}}
pre{{background:#1f1d18;border:1px solid #34312a;border-radius:12px;padding:20px;overflow:auto;font:14px/1.5 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace}}
</style>
</head>
<body>
<div class="wrap">
<h1>{title}</h1>
<p>{hint}</p>
<pre>{report}</pre>
</div>
<script>
setInterval(async()=>{{try{{const r=await fetch("/__dicto/version",{{cache:"no-store"}});if(Number(await r.text())!=={version})location.reload();}}catch(_){{}}}},600);
</script>
</body>
</html>
"#,
        lang = if crate::i18n::is_de() { "de" } else { "en" },
        report = esc(report),
        title = crate::tr!("Da stimmt noch etwas nicht", "Something isn't right yet"),
        hint = crate::tr!(
            "Sobald du den Fehler behebst und speicherst, lädt die Seite automatisch neu.",
            "As soon as you fix the error and save, the page reloads automatically."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_wie_ueblich() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"gery:geheim"), "Z2VyeTpnZWhlaW0=");
    }
}
