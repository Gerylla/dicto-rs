//! Der API-Proxy: `/__dicto/api/NAME?platzhalter=wert`
//!
//! Der Browser kennt nur den Namen einer API und ihre Platzhalter. Adresse und Schlüssel stehen
//! ausschließlich hier auf dem Server:
//! - Es werden nur Methoden weitergeleitet, die die App wirklich benutzt (`remember … from api` → GET,
//!   `send` → POST, `update` → PUT, `delete` → DELETE).
//! - Platzhalter-Werte werden prozent-kodiert eingesetzt; Schema und Host sind fest.
//! - Der Schlüssel kommt aus einer Umgebungsvariable und wird nie ausgegeben oder geloggt.
//! - Weiterleitungen werden nicht verfolgt, Antworten sind begrenzt, Header der API werden verworfen.

use std::time::Duration;

use dicto::apis;
use dicto::ast::{Api, KeyPlace, Program};
use dicto::tr;

use crate::http::{Method, Request};
use crate::server::{MAX_BODY, Resp, describe_error, percent_decode, respond, text};

/// Größte Antwort, die von einer API durchgereicht wird.
const MAX_ANSWER: u64 = 5_000_000;

/// Präfix aller API-Adressen.
pub const PREFIX: &str = "__dicto/api/";

/// Bearbeitet eine Anfrage an `/__dicto/api/NAME?…`.
pub fn handle(p: &Program, req: &Request) -> Resp {
    let raw_url = req.url();
    // Meldungen gehen an den Browser – also in der Sprache der App, nicht der des Servers.
    let log_de = dicto::i18n::is_de();
    dicto::i18n::with_lang(p.lang.as_deref().map(dicto::i18n::parse), || forward(p, raw_url, req, log_de))
}

fn forward(p: &Program, raw_url: &str, req: &Request, log_de: bool) -> Resp {
    let path = raw_url.trim_start_matches('/').split(['?', '#']).next().unwrap_or("");
    let name = percent_decode(path.strip_prefix(PREFIX).unwrap_or(""));
    let Some(api) = p.api(&name) else {
        return text(404, tr!("Eine API \"{name}\" gibt es nicht.", "There is no API \"{name}\"."));
    };
    let method = match req.method() {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Put => "PUT",
        Method::Delete => "DELETE",
        _ => "",
    };
    if !api.methods.iter().any(|m| m == method) {
        let allow = api.methods.join(", ");
        return text(
            405,
            tr!(
                "Die App benutzt die API \"{name}\" nicht so – erlaubt: {allow}",
                "The app doesn't use the API \"{name}\" this way – allowed: {allow}"
            ),
        )
        .with_header("Allow", &allow);
    }

    let query = raw_url.split_once('?').map(|(_, q)| q.split('#').next().unwrap_or("")).unwrap_or("");
    let url = match target(api, query) {
        Ok(u) => u,
        Err(missing) => {
            return text(
                400,
                tr!(
                    "Für die API \"{name}\" fehlt der Wert `{missing}`.",
                    "The API \"{name}\" is missing the value `{missing}`."
                ),
            );
        }
    };
    let key = match &api.key {
        None => None,
        Some(k) => match std::env::var(&k.env) {
            Ok(v) if !v.is_empty() => Some((v, &k.place)),
            _ => {
                return text(
                    503,
                    tr!(
                        "Dem Server fehlt der Schlüssel für die API \"{name}\" (Umgebungsvariable {}).",
                        "The server is missing the key for the API \"{name}\" (environment variable {}).",
                        k.env
                    ),
                );
            }
        },
    };
    let url = match &key {
        Some((v, KeyPlace::Query(q))) => {
            let sep = if url.contains('?') { '&' } else { '?' };
            format!("{url}{sep}{}={}", apis::percent_encode(q), apis::percent_encode(v))
        }
        _ => url,
    };

    let body = if matches!(method, "POST" | "PUT") {
        let body = req.body();
        if body.len() > MAX_BODY {
            return text(413, tr!("Zu groß (max. 1 MB)", "Too large (max. 1 MB)"));
        }
        if serde_json::from_slice::<serde_json::Value>(body).is_err() {
            return text(400, tr!("Das ist kein gültiges JSON.", "That is not valid JSON."));
        }
        Some(body.to_vec())
    } else {
        None
    };

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .max_redirects(0)
        .user_agent(concat!("Dicto/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    // Der Schlüssel als Header – `as query` wurde oben schon an die Adresse gehängt.
    let (kh, kv) = match &key {
        Some((v, KeyPlace::Bearer)) => ("Authorization".to_string(), format!("Bearer {v}")),
        Some((v, KeyPlace::Header(h))) => (h.clone(), v.clone()),
        _ => (String::new(), String::new()),
    };
    let result = match (method, body) {
        ("GET" | "DELETE", _) => {
            let mut b = if method == "GET" { agent.get(&url) } else { agent.delete(&url) };
            if !kh.is_empty() {
                b = b.header(kh.as_str(), kv.as_str());
            }
            b.header("Accept", "application/json").call()
        }
        (m, body) => {
            let mut b = if m == "POST" { agent.post(&url) } else { agent.put(&url) };
            if !kh.is_empty() {
                b = b.header(kh.as_str(), kv.as_str());
            }
            b.header("Accept", "application/json")
                .header("Content-Type", "application/json")
                .send(body.unwrap_or_default())
        }
    };
    let mut resp = match result {
        Ok(r) => r,
        Err(e) => {
            println!("  ↳ api \"{name}\" {method} → {}", describe_error(&e, log_de));
            return text(502, describe_error(&e, dicto::i18n::is_de()));
        }
    };
    let status = resp.status().as_u16();
    println!("  ↳ api \"{name}\" {method} → {status}");
    if (300..400).contains(&status) {
        return text(
            502,
            tr!(
                "Die API leitet um ({status}) – Weiterleitungen folgt Dicto aus Sicherheitsgründen nicht.",
                "The API redirects ({status}) – Dicto doesn't follow redirects for security reasons."
            ),
        );
    }
    let json = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|c| c.contains("json"));
    let bytes = match resp.body_mut().with_config().limit(MAX_ANSWER).read_to_vec() {
        Ok(b) => b,
        Err(_) => {
            return text(
                502,
                tr!("Die Antwort der API ist zu groß (max. 5 MB).", "The API's answer is too large (max. 5 MB)."),
            );
        }
    };
    // Nur JSON oder reiner Text – nie HTML, das im Namen dieser Seite laufen könnte.
    let ctype = if json { "application/json" } else { "text/plain; charset=utf-8" };
    respond(bytes, ctype).with_status_code(status).with_header("X-Content-Type-Options", "nosniff")
}

/// Setzt die Werte aus `a=1&b=2` in die Vorlage ein. `Err(name)`, wenn einer fehlt.
fn target(api: &Api, query: &str) -> Result<String, String> {
    let pairs: Vec<(String, String)> = query
        .split('&')
        .filter_map(|kv| kv.split_once('=').or(Some((kv, ""))))
        .filter(|(k, _)| !k.is_empty())
        .map(|(k, v)| (percent_decode(k), percent_decode(v)))
        .collect();
    apis::fill(&api.url, |n| pairs.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone()))
}

/// Warnt beim Start, wenn ein Schlüssel fehlt – ohne seinen Wert zu zeigen.
pub fn warn_missing_keys(p: &Program) {
    let mut warned: Vec<&str> = Vec::new();
    for a in &p.apis {
        if let Some(k) = &a.key
            && std::env::var(&k.env).map_or(true, |v| v.is_empty())
            && !warned.contains(&k.env.as_str())
        {
            warned.push(&k.env);
            println!(
                "  {}",
                tr!(
                    "Achtung: Für die API \"{}\" fehlt die Umgebungsvariable {} – Anfragen schlagen fehl.",
                    "Warning: the environment variable {1} for the API \"{0}\" is not set – requests will fail.",
                    a.name,
                    k.env
                )
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(url: &str) -> Api {
        Api {
            name: "t".into(),
            params: apis::template_params(url).unwrap(),
            url: url.into(),
            key: None,
            methods: vec!["GET".into()],
            span: (0, 0),
        }
    }

    #[test]
    fn platzhalter_aus_der_anfrage() {
        let a = api("https://api.example.com/todos/{id}?q={q}");
        assert_eq!(target(&a, "id=5&q=Wien%20S%C3%BCd").unwrap(), "https://api.example.com/todos/5?q=Wien%20S%C3%BCd");
        // Ausbruchsversuche bleiben im Platzhalter.
        assert_eq!(
            target(&a, "id=..%2F..%2Fadmin&q=x%26key%3D1").unwrap(),
            "https://api.example.com/todos/..%2F..%2Fadmin?q=x%26key%3D1"
        );
        assert_eq!(target(&a, "id=@evil.com&q=").unwrap(), "https://api.example.com/todos/%40evil.com?q=");
        assert_eq!(target(&a, "q=1"), Err("id".into()));
        // Unbekannte Werte werden ignoriert.
        assert_eq!(target(&a, "id=1&q=2&host=evil.com").unwrap(), "https://api.example.com/todos/1?q=2");
    }
}
