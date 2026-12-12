//! Adress-Vorlagen für `api "name" is "https://…/{id}"`.
//!
//! Sicherheitsregeln:
//! - Schema und Host stehen fest im Code – Platzhalter dürfen erst danach kommen.
//! - Eingesetzte Werte werden vollständig prozent-kodiert. Ein Wert wie `../admin` oder
//!   `x?evil=1` bleibt so ein harmloser Text innerhalb seines Platzhalters.

/// Warum eine Vorlage ungültig ist.
#[derive(Debug, PartialEq, Eq)]
pub enum TemplateError {
    NoScheme,
    Whitespace,
    PlaceholderInHost,
    BadPlaceholder,
    Unclosed,
}

/// Prüft eine Vorlage und liefert die Namen ihrer Platzhalter (ohne Doppelte, in Reihenfolge).
pub fn template_params(url: &str) -> Result<Vec<String>, TemplateError> {
    let lower = url.to_ascii_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return Err(TemplateError::NoScheme);
    };
    if url.chars().any(char::is_whitespace) {
        return Err(TemplateError::Whitespace);
    }
    // Der Host endet beim ersten `/`, `?` oder `#` – bis dahin darf kein Platzhalter stehen.
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..host_end];
    if host.is_empty() || host.contains('{') || host.contains('}') || host.contains('@') {
        return Err(TemplateError::PlaceholderInHost);
    }
    let mut params = Vec::new();
    let mut chars = url.char_indices();
    while let Some((_, c)) = chars.next() {
        match c {
            '{' => {
                let mut name = String::new();
                loop {
                    match chars.next() {
                        Some((_, '}')) => break,
                        Some((_, ch)) if ch.is_ascii_alphanumeric() || ch == '_' => name.push(ch),
                        Some(_) => return Err(TemplateError::BadPlaceholder),
                        None => return Err(TemplateError::Unclosed),
                    }
                }
                if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
                    return Err(TemplateError::BadPlaceholder);
                }
                if !params.contains(&name) {
                    params.push(name);
                }
            }
            '}' => return Err(TemplateError::BadPlaceholder),
            _ => {}
        }
    }
    Ok(params)
}

/// Kodiert alles außer `A–Z a–z 0–9 - . _ ~` (RFC 3986 „unreserved“).
pub fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Setzt die Werte in die Vorlage ein. `Err(name)`, wenn ein Wert fehlt.
pub fn fill(url: &str, value: impl Fn(&str) -> Option<String>) -> Result<String, String> {
    let mut out = String::with_capacity(url.len());
    let mut rest = url;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let end = rest[start..].find('}').map(|e| start + e).ok_or_else(String::new)?;
        let name = &rest[start + 1..end];
        let v = value(name).ok_or_else(|| name.to_string())?;
        out.push_str(&percent_encode(&v));
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// `tcp://host:port` → `(host, port)`. Nur Hostname oder IPv4, ein Port, nichts danach.
pub fn tcp_address(url: &str) -> Option<(String, u16)> {
    let rest = url.get(..6).filter(|p| p.eq_ignore_ascii_case("tcp://")).map(|_| &url[6..])?;
    let (host, port) = rest.rsplit_once(':')?;
    let ok_host = !host.is_empty()
        && host.len() <= 253
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && !host.starts_with(['.', '-']);
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    ok_host.then(|| (host.to_ascii_lowercase(), port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tcp_adressen() {
        assert_eq!(tcp_address("tcp://game.example.com:2593"), Some(("game.example.com".into(), 2593)));
        assert_eq!(tcp_address("TCP://10.0.0.5:22"), Some(("10.0.0.5".into(), 22)));
        for bad in [
            "tcp://host",
            "tcp://:80",
            "tcp://host:0",
            "tcp://host:70000",
            "tcp://ho st:1",
            "tcp://h/x:1",
            "tcp://user@h:1",
            "http://h:1",
        ] {
            assert_eq!(tcp_address(bad), None, "{bad}");
        }
    }

    #[test]
    fn vorlagen_pruefen() {
        assert_eq!(template_params("https://api.example.com/posts/{id}"), Ok(vec!["id".into()]));
        assert_eq!(
            template_params("https://x.at/w?q={city}&u={unit}&c={city}"),
            Ok(vec!["city".into(), "unit".into()])
        );
        assert_eq!(template_params("https://x.at"), Ok(vec![]));
        assert_eq!(template_params("ftp://x.at"), Err(TemplateError::NoScheme));
        assert_eq!(template_params("https://{host}/x"), Err(TemplateError::PlaceholderInHost));
        assert_eq!(template_params("https://api.{tld}/x"), Err(TemplateError::PlaceholderInHost));
        assert_eq!(template_params("https://user@evil.com/x"), Err(TemplateError::PlaceholderInHost));
        assert_eq!(template_params("https://x.at/{a b}"), Err(TemplateError::Whitespace));
        assert_eq!(template_params("https://x.at/{a-b}"), Err(TemplateError::BadPlaceholder));
        assert_eq!(template_params("https://x.at/{1a}"), Err(TemplateError::BadPlaceholder));
        assert_eq!(template_params("https://x.at/{id"), Err(TemplateError::Unclosed));
    }

    #[test]
    fn werte_koennen_nicht_ausbrechen() {
        let url = "https://api.example.com/posts/{id}?q={q}";
        let filled = fill(url, |n| Some(if n == "id" { "../../admin".into() } else { "a&b=c#x".into() })).unwrap();
        assert_eq!(filled, "https://api.example.com/posts/..%2F..%2Fadmin?q=a%26b%3Dc%23x");
        let at = fill("https://api.example.com/{id}", |_| Some("@evil.com".into())).unwrap();
        assert!(at.starts_with("https://api.example.com/%40evil.com"));
        assert_eq!(fill(url, |n| (n == "id").then(|| "1".into())), Err("q".into()));
        assert_eq!(percent_encode("Wien Süd"), "Wien%20S%C3%BCd");
    }
}
