//! Ein kleiner HTTP/1.1-Server – genau so viel, wie `dicto dev` und `dicto serve` brauchen.
//!
//! - Ein Thread pro Verbindung (höchstens [`MAX_CONNECTIONS`] gleichzeitig), Keep-Alive.
//! - Der Body wird vor dem Aufruf des Handlers vollständig gelesen – begrenzt auf [`MAX_REQUEST_BODY`].
//! - Bewusst streng: kein `Transfer-Encoding` (Schutz vor Request Smuggling), widersprüchliche
//!   `Content-Length` werden abgelehnt, Kopfzeilen sind begrenzt, untätige Verbindungen werden geschlossen.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

/// Höchstens so viele Verbindungen gleichzeitig – darüber gibt es `503`.
pub const MAX_CONNECTIONS: usize = 256;
/// Größter angenommener Body (etwas mehr als die 1 MB, die Dicto selbst erlaubt – die genaue Meldung
/// kommt dann vom Handler).
pub const MAX_REQUEST_BODY: usize = 1_100_000;
const MAX_HEAD: usize = 16 * 1024;
const MAX_HEADERS: usize = 100;
const IDLE: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Delete,
    Other,
}

#[derive(Debug)]
pub struct Request {
    method: Method,
    url: String,
    headers: Vec<(String, String)>,
    remote: Option<SocketAddr>,
    body: Vec<u8>,
}

impl Request {
    pub fn method(&self) -> Method {
        self.method
    }
    /// Pfad samt `?…`, so wie er angefragt wurde.
    pub fn url(&self) -> &str {
        &self.url
    }
    pub fn remote_addr(&self) -> Option<SocketAddr> {
        self.remote
    }
    pub fn body(&self) -> &[u8] {
        &self.body
    }
    /// Wert einer Kopfzeile (Groß-/Kleinschreibung egal).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

pub struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    pub fn from_data(body: Vec<u8>) -> Self {
        Self { status: 200, headers: Vec::new(), body }
    }
    pub fn with_status_code(mut self, status: u16) -> Self {
        self.status = status;
        self
    }
    /// Setzt eine Kopfzeile – eine gleichnamige wird ersetzt. Zeilenumbrüche werden entfernt.
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        let clean = |s: &str| s.chars().filter(|c| *c != '\r' && *c != '\n').collect::<String>();
        self.headers.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
        self.headers.push((clean(name), clean(value)));
        self
    }
}

pub type Handler = dyn Fn(&Request) -> Response + Send + Sync;

/// Bindet an `host:port` und beantwortet Anfragen mit `handler`, bis der Prozess endet.
pub fn listen(host: &str, port: u16) -> io::Result<TcpListener> {
    TcpListener::bind((host, port))
}

pub fn serve(listener: TcpListener, handler: Arc<Handler>) {
    let active = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        if active.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
            let mut s = stream;
            let _ = write_response(&mut s, &busy(), false, true);
            continue;
        }
        active.fetch_add(1, Ordering::SeqCst);
        let (handler, active) = (handler.clone(), active.clone());
        thread::spawn(move || {
            let _ = connection(stream, &*handler);
            active.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

fn busy() -> Response {
    Response::from_data(b"Server busy".to_vec()).with_status_code(503).with_header("Retry-After", "1")
}

fn plain(status: u16, msg: &str) -> Response {
    Response::from_data(msg.as_bytes().to_vec())
        .with_status_code(status)
        .with_header("Content-Type", "text/plain; charset=utf-8")
}

/// Beantwortet alle Anfragen einer Verbindung nacheinander.
fn connection(stream: TcpStream, handler: &Handler) -> io::Result<()> {
    stream.set_read_timeout(Some(IDLE))?;
    stream.set_write_timeout(Some(IDLE))?;
    let _ = stream.set_nodelay(true);
    let remote = stream.peer_addr().ok();
    let mut writer = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    loop {
        match read_request(&mut reader, &mut writer, remote) {
            Ok(None) => return Ok(()),
            Ok(Some((req, keep_alive))) => {
                let resp = handler(&req);
                let head = req.method == Method::Head;
                write_response(&mut writer, &resp, head, !keep_alive)?;
                if !keep_alive {
                    return Ok(());
                }
            }
            Err(Bad(status, msg)) => {
                let _ = write_response(&mut writer, &plain(status, msg), false, true);
                return Ok(());
            }
        }
    }
}

/// Fehlerhafte Anfrage: Status und kurze Meldung; die Verbindung wird danach geschlossen.
#[derive(Debug, PartialEq)]
struct Bad(u16, &'static str);

/// Liest eine Anfrage. `Ok(None)`: Verbindung zu (oder untätig) – einfach schließen.
fn read_request<R: BufRead, W: Write>(
    r: &mut R,
    w: &mut W,
    remote: Option<SocketAddr>,
) -> Result<Option<(Request, bool)>, Bad> {
    let mut head_len = 0;
    let mut line = String::new();
    // Leere Zeilen vor der Anfrage sind laut RFC erlaubt.
    loop {
        line.clear();
        match read_line(r, &mut line, &mut head_len) {
            Ok(0) => return Ok(None),
            Ok(_) if line.trim().is_empty() => continue,
            Ok(_) => break,
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(Bad(431, "Request header too large")),
            Err(_) => return Ok(None),
        }
    }
    let request_line = line.trim_end().to_string();
    let mut parts = request_line.split(' ');
    let (Some(m), Some(url), Some(version), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err(Bad(400, "Bad request line"));
    };
    let method = match m {
        "GET" => Method::Get,
        "HEAD" => Method::Head,
        "POST" => Method::Post,
        "PUT" => Method::Put,
        "DELETE" => Method::Delete,
        _ if m.chars().all(|c| c.is_ascii_uppercase()) && !m.is_empty() => Method::Other,
        _ => return Err(Bad(400, "Bad method")),
    };
    let http10 = match version {
        "HTTP/1.1" => false,
        "HTTP/1.0" => true,
        _ => return Err(Bad(505, "HTTP version not supported")),
    };
    if !url.starts_with('/') || url.bytes().any(|b| b < 0x21 || b == 0x7f) {
        return Err(Bad(400, "Bad path"));
    }

    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        line.clear();
        match read_line(r, &mut line, &mut head_len) {
            Ok(0) => return Ok(None),
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Err(Bad(431, "Request header too large")),
            Err(_) => return Ok(None),
        }
        let l = line.trim_end_matches(['\r', '\n']);
        if l.is_empty() {
            break;
        }
        if l.starts_with([' ', '\t']) {
            return Err(Bad(400, "Folded headers are not supported"));
        }
        let Some((k, v)) = l.split_once(':') else { return Err(Bad(400, "Bad header")) };
        if k.is_empty() || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_!#$%&'*+.^`|~".contains(&b)) {
            return Err(Bad(400, "Bad header name"));
        }
        if headers.len() >= MAX_HEADERS {
            return Err(Bad(431, "Too many headers"));
        }
        headers.push((k.to_string(), v.trim().to_string()));
    }
    fn get<'a>(headers: &'a [(String, String)], name: &'a str) -> impl Iterator<Item = &'a str> {
        headers.iter().filter(move |(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    if get(&headers, "Transfer-Encoding").next().is_some() {
        return Err(Bad(501, "Transfer-Encoding is not supported – send a Content-Length"));
    }
    let lengths: Vec<&str> = get(&headers, "Content-Length").collect();
    let len = match lengths.as_slice() {
        [] => 0,
        [one] => one.parse::<usize>().map_err(|_| Bad(400, "Bad Content-Length"))?,
        _ => return Err(Bad(400, "Multiple Content-Length headers")),
    };
    if len > MAX_REQUEST_BODY {
        return Err(Bad(413, "Request body too large"));
    }
    if len > 0 && get(&headers, "Expect").any(|v| v.eq_ignore_ascii_case("100-continue")) {
        let _ = w.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        let _ = w.flush();
    }
    let mut body = vec![0; len];
    if r.read_exact(&mut body).is_err() {
        return Ok(None);
    }

    let connection = get(&headers, "Connection").next().unwrap_or("").to_ascii_lowercase();
    let keep_alive = if http10 { connection.contains("keep-alive") } else { !connection.contains("close") };
    let url = url.to_string();
    Ok(Some((Request { method, url, headers, remote, body }, keep_alive)))
}

/// Liest eine Zeile, aber nie mehr als `MAX_HEAD` Bytes für Anfragezeile und Kopfzeilen zusammen.
fn read_line<R: BufRead>(r: &mut R, out: &mut String, used: &mut usize) -> io::Result<usize> {
    let mut buf = Vec::new();
    let limit = (MAX_HEAD - *used) as u64 + 1;
    let n = r.by_ref().take(limit).read_until(b'\n', &mut buf)?;
    *used += n;
    if *used > MAX_HEAD || (n > 0 && !buf.ends_with(b"\n")) && n as u64 == limit {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "head too large"));
    }
    out.push_str(&String::from_utf8_lossy(&buf));
    Ok(n)
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Payload Too Large",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        505 => "HTTP Version Not Supported",
        _ => "",
    }
}

fn write_response<W: Write>(w: &mut W, resp: &Response, head_only: bool, close: bool) -> io::Result<()> {
    // Status 1xx/204/304 haben keinen Body.
    let status = if (100..=999).contains(&resp.status) { resp.status } else { 500 };
    let no_body = head_only || status == 204 || status == 304;
    let mut out = format!("HTTP/1.1 {status} {}\r\n", reason(status));
    for (k, v) in &resp.headers {
        if k.eq_ignore_ascii_case("Content-Length") || k.eq_ignore_ascii_case("Connection") {
            continue;
        }
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    if !(status == 204 || status == 304) {
        out.push_str(&format!("Content-Length: {}\r\n", resp.body.len()));
    }
    out.push_str(if close { "Connection: close\r\n\r\n" } else { "Connection: keep-alive\r\n\r\n" });
    let mut bytes = out.into_bytes();
    if !no_body {
        bytes.extend_from_slice(&resp.body);
    }
    w.write_all(&bytes)?;
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn parse(raw: &str) -> Result<Option<(Request, bool)>, Bad> {
        let mut out = Vec::new();
        read_request(&mut Cursor::new(raw.as_bytes().to_vec()), &mut out, None)
    }

    #[test]
    fn anfragen_lesen() {
        let (r, keep) =
            parse("POST /notes.json?x=1 HTTP/1.1\r\nHost: a\r\nContent-Length: 4\r\n\r\n[1,]").unwrap().unwrap();
        assert_eq!((r.method(), r.url(), r.body(), keep), (Method::Post, "/notes.json?x=1", &b"[1,]"[..], true));
        assert_eq!(r.header("host"), Some("a"));
        let (_, keep) = parse("GET / HTTP/1.1\r\nConnection: close\r\n\r\n").unwrap().unwrap();
        assert!(!keep);
        let (_, keep) = parse("GET / HTTP/1.0\r\n\r\n").unwrap().unwrap();
        assert!(!keep);
        assert!(parse("").unwrap().is_none());
    }

    #[test]
    fn strenge_regeln() {
        assert_eq!(
            parse("POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n").unwrap_err().0,
            501,
            "kein chunked – schützt vor Request Smuggling"
        );
        assert_eq!(parse("POST / HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab").unwrap_err().0, 400);
        assert_eq!(parse("POST / HTTP/1.1\r\nContent-Length: -1\r\n\r\n").unwrap_err().0, 400);
        assert_eq!(
            parse(&format!("POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n", MAX_REQUEST_BODY + 1)).unwrap_err().0,
            413
        );
        assert_eq!(parse("GET / HTTP/2.0\r\n\r\n").unwrap_err().0, 505);
        assert_eq!(parse("GET http://evil/ HTTP/1.1\r\n\r\n").unwrap_err().0, 400);
        assert_eq!(parse("GET / HTTP/1.1\r\nX: a\r\n folded\r\n\r\n").unwrap_err().0, 400);
        assert_eq!(parse("GET / HTTP/1.1\r\nBad Name: a\r\n\r\n").unwrap_err().0, 400);
        let huge = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(MAX_HEAD));
        assert_eq!(parse(&huge).unwrap_err().0, 431);
    }

    #[test]
    fn antwort_schreiben() {
        let mut out = Vec::new();
        let r =
            Response::from_data(b"hi".to_vec()).with_header("X-Test", "a\r\nSet-Cookie: evil").with_status_code(404);
        write_response(&mut out, &r, false, false).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.starts_with("HTTP/1.1 404 Not Found\r\n"));
        assert!(s.contains("X-Test: aSet-Cookie: evil\r\n"), "keine eingeschleusten Kopfzeilen");
        assert!(s.contains("Content-Length: 2\r\n") && s.ends_with("\r\n\r\nhi"));
        let mut out = Vec::new();
        write_response(&mut out, &r, true, true).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("Connection: close") && s.ends_with("\r\n\r\n"), "HEAD ohne Body");
    }
}
