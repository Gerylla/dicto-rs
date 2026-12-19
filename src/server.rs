//! Die beiden Server:
//! - `dicto dev`: lokal, mit Live-Reload; `send` schreibt in die JSON-Dateien im Projektordner.
//! - `dicto serve`: für den echten Betrieb mit mehreren Threads. Nimmt Daten nur für Adressen an,
//!   die im Programm als `send … to "…"` vorkommen, und speichert sie im Datenordner.
//! - Beide leiten `/__dicto/api/NAME` über [`crate::proxy`] an die erklärten APIs weiter.

use std::collections::HashMap;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::http::{self, Method, Request, Response};

use dicto::ast::{Check, Program};
use dicto::{assets, codegen, compile_file, plain_report, tr};

use crate::proxy;

pub(crate) type Resp = Response;

/// Größte Datenmenge, die per `send` angenommen wird.
pub(crate) const MAX_BODY: usize = 1_000_000;

/// Dateitypen, die ausgeliefert werden – alles andere (z.B. `.env`, `.dicto`) bleibt privat.
const STATIC_TYPES: &[(&str, &str)] = &[
    ("json", "application/json"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("svg", "image/svg+xml"),
    ("webp", "image/webp"),
    ("ico", "image/x-icon"),
    ("css", "text/css; charset=utf-8"),
    ("txt", "text/plain; charset=utf-8"),
    ("woff2", "font/woff2"),
    ("woff", "font/woff"),
    ("ttf", "font/ttf"),
    ("otf", "font/otf"),
    ("avif", "image/avif"),
    ("xml", "application/xml; charset=utf-8"),
    ("webmanifest", "application/manifest+json"),
    ("pdf", "application/pdf"),
    ("csv", "text/csv; charset=utf-8"),
    ("mp3", "audio/mpeg"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
];

fn bind(host: &str, port: u16) -> Option<std::net::TcpListener> {
    match http::listen(host, port) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!(
                "{}",
                tr!(
                    "Der Port {port} ist nicht verfügbar ({e}). Versuch z.B. `--port {}`.",
                    "Port {port} is not available ({e}). Try e.g. `--port {}`.",
                    port + 1
                )
            );
            None
        }
    }
}

fn dir_of(file: &Path) -> PathBuf {
    file.parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
}

// ───────────────────────────── dicto dev ─────────────────────────────

pub fn dev(file: PathBuf, port: u16) -> i32 {
    let Some(server) = bind("127.0.0.1", port) else { return 1 };
    let version = Arc::new(AtomicU64::new(1));
    let dir = dir_of(&file);
    let name = file.file_name().map_or_else(|| "app.dicto".into(), |n| n.to_string_lossy().to_string());

    println!();
    println!("  {}", tr!("Dicto läuft auf  http://localhost:{port}", "Dicto is running at  http://localhost:{port}"));
    println!(
        "  {}",
        tr!(
            "Änderungen an {name} werden beim Speichern automatisch übernommen.",
            "Changes to {name} are picked up automatically when you save."
        )
    );
    println!("  {}", tr!("Beenden mit Strg+C", "Stop with Ctrl+C"));
    println!();
    match compile_file(&file) {
        Ok(p) => proxy::warn_missing_keys(&p),
        Err(r) => eprintln!("{r:?}"),
    }

    {
        let (file, version) = (file.clone(), version.clone());
        thread::spawn(move || watch(&file, &version));
    }

    // Jede Verbindung hat ihren eigenen Thread: Ein langsamer Server-Check hält nichts anderes auf.
    http::serve(server, Arc::new(move |req: &Request| dev_request(req, &file, &dir, &version)));
    0
}

fn dev_request(req: &Request, file: &Path, dir: &Path, version: &AtomicU64) -> Resp {
    let url = clean_url(req.url());
    let v = version.load(Ordering::SeqCst);
    if url.starts_with(proxy::PREFIX) {
        match compile_file(file) {
            Ok(p) => proxy::handle(&p, req),
            Err(_) => text(503, tr!("Das Programm hat noch Fehler.", "The program still has errors.")),
        }
    } else if matches!(req.method(), Method::Post | Method::Put) {
        // Im Dev-Modus darf jede .json-Datei im Projektordner beschrieben werden.
        if url.ends_with(".json") {
            save_json(&dir.join(&url), &url, req)
        } else {
            text(
                400,
                tr!(
                    "Im Dev-Modus kann ich nur .json-Dateien im Projektordner speichern.",
                    "In dev mode I can only save .json files in the project folder."
                ),
            )
        }
    } else if !matches!(req.method(), Method::Get | Method::Head) {
        text(405, tr!("Diese Methode wird hier nicht unterstützt.", "This method is not supported here."))
    } else {
        match url.as_str() {
            "" | "index.html" => match compile_file(file) {
                Ok(p) => {
                    let page = codegen::page(&p, Some(v));
                    respond(page.html.into_bytes(), "text/html; charset=utf-8")
                        .with_header("Content-Security-Policy", &page.csp)
                }
                Err(r) => respond(codegen::error_page(&plain_report(&r), v).into_bytes(), "text/html; charset=utf-8"),
            },
            "__dicto/version" => respond(v.to_string().into_bytes(), "text/plain"),
            "__dicto/checks" => match compile_file(file) {
                Ok(p) => respond(checks_json(&p).into_bytes(), "application/json"),
                Err(_) => text(503, tr!("Das Programm hat noch Fehler.", "The program still has errors.")),
            },
            _ => {
                // Nur was die App benutzt, und alles aus `public/` (wie bei `dicto build`)
                let allowed = compile_file(file).is_ok_and(|p| assets::collect(&p, dir).allows(&url));
                app_file(None, dir, allowed, &url)
            }
        }
    }
}

fn css_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        let skip = name.starts_with('.') || ["node_modules", "dist", "target", assets::PUBLIC].contains(&name.as_str());
        if path.is_dir() && depth < 3 && !skip {
            css_files(&path, depth + 1, out);
        } else if path.extension().is_some_and(|x| x == "css") {
            out.push(path);
        }
    }
}

fn watch(file: &Path, version: &AtomicU64) {
    // Beobachtet die Hauptdatei und alles, was sie per `use` einbindet.
    let stamp = || {
        let mut files = dicto::source_files(file);
        // dazu Stylesheets im Projektordner, auch in Unterordnern (`theme "styles/site.css"`)
        if let Some(dir) = file.parent().map(|d| if d.as_os_str().is_empty() { Path::new(".") } else { d }) {
            css_files(dir, 0, &mut files);
        }
        files
            .iter()
            .map(|f| (f.clone(), fs::metadata(f).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)))
            .collect::<Vec<_>>()
    };
    let mut last = stamp();
    loop {
        thread::sleep(Duration::from_millis(250));
        let now = stamp();
        if now == last {
            continue;
        }
        last = now;
        version.fetch_add(1, Ordering::SeqCst);
        match compile_file(file) {
            Ok(_) => println!("  ✔ {}", tr!("neu gebaut", "rebuilt")),
            Err(r) => eprintln!("{r:?}"),
        }
    }
}

// ───────────────────────────── dicto serve ─────────────────────────────

pub struct ServeOptions {
    pub file: PathBuf,
    pub host: String,
    pub port: u16,
    pub data: PathBuf,
    /// "benutzer:passwort" – wenn gesetzt, ist alles hinter einem Login (HTTP Basic Auth).
    pub auth: Option<String>,
}

pub fn serve(o: ServeOptions) -> i32 {
    let program = match compile_file(&o.file) {
        Ok(p) => p,
        Err(r) => {
            eprintln!("{r:?}");
            return 1;
        }
    };
    let built = codegen::page(&program, None);
    let page = Arc::new(built.html.into_bytes());
    let csp = Arc::new(built.csp);
    let targets: Arc<Vec<String>> = Arc::new(
        program
            .send_targets()
            .into_iter()
            .map(|u| clean_url(&u))
            .filter(|u| u.ends_with(".json") && is_safe_path(u))
            .collect(),
    );
    let auth = Arc::new(o.auth.clone().filter(|a| a.contains(':')));
    if o.auth.as_deref().is_some_and(|a| !a.contains(':')) {
        eprintln!(
            "{}",
            tr!("Login muss die Form \"name:passwort\" haben.", "The login must look like \"name:password\".")
        );
        return 1;
    }
    if let Err(e) = fs::create_dir_all(&o.data) {
        eprintln!(
            "{}",
            tr!(
                "Ich kann den Datenordner {} nicht anlegen: {e}",
                "I can't create the data folder {}: {e}",
                o.data.display()
            )
        );
        return 1;
    }
    let Some(server) = bind(&o.host, o.port) else { return 1 };
    let dir = Arc::new(dir_of(&o.file));
    let data = Arc::new(o.data.clone());
    let limiter = Arc::new(RateLimiter::default());
    let api_limiter = Arc::new(RateLimiter::new(RateLimiter::API_LIMIT));

    println!();
    println!(
        "  {}",
        tr!(
            "Dicto liefert {} aus auf  http://{}:{}",
            "Dicto is serving {} at  http://{}:{}",
            o.file.display(),
            o.host,
            o.port
        )
    );
    println!("  {}", tr!("Daten werden gespeichert in {}", "Data is stored in {}", o.data.display()));
    if auth.is_some() {
        println!("  {}", tr!("Login ist aktiv.", "Login is enabled."));
    } else {
        println!(
            "  {}",
            tr!(
                "Hinweis: Ohne Login kann jeder die App öffnen. Mit DICTO_AUTH=\"name:passwort\" schaltest du einen ein.",
                "Note: without a login anyone can open the app. Set DICTO_AUTH=\"name:password\" to require one."
            )
        );
    }
    if !program.checks.is_empty() {
        println!("  {} {}", tr!("Server-Checks:", "Server checks:"), program.checks.len());
    }
    if !program.apis.is_empty() {
        let list: Vec<String> = program.apis.iter().map(|a| format!("{} ({})", a.name, a.methods.join("/"))).collect();
        println!("  {} {}", tr!("APIs:", "APIs:"), list.join(", "));
        proxy::warn_missing_keys(&program);
    }
    if targets.is_empty() {
        println!(
            "  {}",
            tr!(
                "Die App verschickt nichts – Speichern ist deaktiviert.",
                "The app doesn't send anything – saving is disabled."
            )
        );
    } else {
        println!("  {} {}", tr!("Speichern erlaubt für:", "Saving allowed for:"), targets.join(", "));
    }
    println!();

    let assets = Arc::new(assets::collect(&program, &dir));
    let program = Arc::new(program);
    let handler = move |req: &Request| -> Resp {
        let url = clean_url(req.url());
        let ip = req.remote_addr().map(|a| a.ip());
        let resp = if let Some(expected) = auth.as_deref()
            && !authorized(req, expected)
        {
            // Kurz warten erschwert das Durchprobieren von Passwörtern.
            thread::sleep(Duration::from_millis(300));
            text(401, tr!("Bitte anmelden.", "Please log in."))
                .with_header("WWW-Authenticate", "Basic realm=\"Dicto\", charset=\"UTF-8\"")
        } else if url.starts_with(proxy::PREFIX) {
            if api_limiter.allow(ip) {
                proxy::handle(&program, req)
            } else {
                text(
                    429,
                    tr!("Zu viele API-Anfragen – bitte kurz warten.", "Too many API requests – please wait a moment."),
                )
            }
        } else if matches!(req.method(), Method::Post | Method::Put) {
            if !targets.contains(&url) {
                text(403, tr!("Hierhin darf nichts gespeichert werden.", "Saving to this address is not allowed."))
            } else if !limiter.allow(ip) {
                text(429, tr!("Zu viele Speicherungen – bitte kurz warten.", "Too many saves – please wait a moment."))
            } else {
                save_json(&data.join(&url), &url, req)
            }
        } else if !matches!(req.method(), Method::Get | Method::Head) {
            text(405, tr!("Diese Methode wird hier nicht unterstützt.", "This method is not supported here."))
        } else if url.is_empty() || url == "index.html" {
            respond(page.to_vec(), "text/html; charset=utf-8").with_header("Content-Security-Policy", &csp)
        } else if url == "__dicto/checks" {
            respond(checks_json(&program).into_bytes(), "application/json")
        } else {
            // Gespeicherte Daten haben Vorrang vor den mitgelieferten Startdaten.
            app_file(Some(&data), &dir, assets.allows(&url), &url)
        };
        harden(resp)
    };
    http::serve(server, Arc::new(handler));
    0
}

/// Sicherheits-Header für den echten Betrieb.
fn harden(r: Resp) -> Resp {
    r.with_header("X-Content-Type-Options", "nosniff")
        .with_header("Referrer-Policy", "same-origin")
        .with_header("X-Frame-Options", "SAMEORIGIN")
        .with_header("Permissions-Policy", "camera=(), microphone=(), geolocation=()")
}

/// Begrenzt Anfragen pro Minute und Adresse (60 Speicherungen bzw. 120 API-Aufrufe).
struct RateLimiter {
    hits: Mutex<HashMap<Option<IpAddr>, (Instant, u32)>>,
    limit: u32,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new(Self::LIMIT)
    }
}

impl RateLimiter {
    const LIMIT: u32 = 60;
    const API_LIMIT: u32 = 120;

    fn new(limit: u32) -> Self {
        Self { hits: Mutex::new(HashMap::new()), limit }
    }

    const WINDOW: Duration = Duration::from_secs(60);

    fn allow(&self, ip: Option<IpAddr>) -> bool {
        let mut hits = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if hits.len() > 10_000 {
            hits.retain(|_, (start, _)| now.duration_since(*start) < Self::WINDOW);
        }
        let entry = hits.entry(ip).or_insert((now, 0));
        if now.duration_since(entry.0) >= Self::WINDOW {
            *entry = (now, 0);
        }
        entry.1 += 1;
        entry.1 <= self.limit
    }
}

/// Prüft `Authorization: Basic …` – in konstanter Zeit, damit man das Passwort nicht erraten kann.
fn authorized(req: &Request, expected: &str) -> bool {
    let Some(value) = req.header("Authorization") else { return false };
    let Some(encoded) = value.strip_prefix("Basic ").or_else(|| value.strip_prefix("basic ")) else { return false };
    let Some(given) = base64_decode(encoded.trim()) else { return false };
    constant_time_eq(&given, expected.as_bytes())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = u8::from(a.len() != b.len());
    for i in 0..a.len().max(b.len()) {
        diff |= a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0);
    }
    diff == 0
}

fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let bytes = s.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= val(c)? << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

// ───────────────────────────── Server-Checks ─────────────────────────────

/// Ergebnisse werden kurz zwischengespeichert, damit viele offene Dashboards die Server nicht fluten.
const CHECK_TTL: Duration = Duration::from_secs(3);

struct CheckCache {
    key: String,
    at: Option<Instant>,
    json: String,
}

fn check_cache() -> &'static Mutex<CheckCache> {
    static CACHE: OnceLock<Mutex<CheckCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(CheckCache { key: String::new(), at: None, json: "[]".into() }))
}

/// Prüft alle `check`-Adressen des Programms gleichzeitig – nur diese, nie Adressen von außen.
fn checks_json(p: &Program) -> String {
    if p.checks.is_empty() {
        return "[]".into();
    }
    let de = p.lang.as_deref().is_some_and(|l| l.to_lowercase().starts_with("de"));
    let urls: Vec<&str> = p.checks.iter().map(|c| c.url.as_str()).collect();
    let key = format!("{de}|{}", urls.join("\n"));
    let fresh = || {
        let cache = check_cache().lock().unwrap_or_else(|e| e.into_inner());
        (cache.key == key && cache.at.is_some_and(|t| t.elapsed() < CHECK_TTL)).then(|| cache.json.clone())
    };
    if let Some(json) = fresh() {
        return json;
    }
    // Nur ein Durchlauf gleichzeitig: Wer wartet, bekommt danach das frische Ergebnis.
    static RUNNING: Mutex<()> = Mutex::new(());
    let _running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(json) = fresh() {
        return json;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(6)))
        .http_status_as_error(false)
        .max_redirects(3)
        .user_agent(concat!("Dicto-Check/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let handles: Vec<_> = p
        .checks
        .iter()
        .cloned()
        .map(|c| {
            let agent = agent.clone();
            thread::spawn(move || check_one(&agent, &c, de))
        })
        .collect();
    let results: Vec<serde_json::Value> =
        handles.into_iter().map(|h| h.join().unwrap_or(serde_json::Value::Null)).collect();
    let json = serde_json::Value::Array(results).to_string();
    let mut cache = check_cache().lock().unwrap_or_else(|e| e.into_inner());
    *cache = CheckCache { key, at: Some(Instant::now()), json: json.clone() };
    json
}

fn check_one(agent: &ureq::Agent, c: &Check, de: bool) -> serde_json::Value {
    if let Some((host, port)) = dicto::apis::tcp_address(&c.url) {
        return check_tcp(c, &host, port, de);
    }
    let started = Instant::now();
    let result = agent.get(&c.url).call();
    let ms = started.elapsed().as_millis() as u64;
    let checked = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let (online, status, problem) = match result {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let problem =
                (code >= 500).then(|| if de { format!("Serverfehler {code}") } else { format!("Server error {code}") });
            (code < 500, Some(code), problem)
        }
        Err(e) => (false, None, Some(describe_error(&e, de))),
    };
    serde_json::json!({
        "name": c.name,
        "url": c.url,
        "online": online,
        "status": status,
        "ms": ms,
        "problem": problem,
        "checked": checked,
    })
}

/// `check "tcp://host:port"`: online, wenn sich eine Verbindung aufbauen lässt (z.B. Gameserver, Datenbank, SSH).
fn check_tcp(c: &Check, host: &str, port: u16, de: bool) -> serde_json::Value {
    use std::net::{TcpStream, ToSocketAddrs};
    let started = Instant::now();
    let checked = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let result = match (host, port).to_socket_addrs() {
        Err(_) => Err(if de { "Adresse nicht gefunden" } else { "Host not found" }.to_string()),
        Ok(addrs) => {
            let mut last = if de { "Adresse nicht gefunden" } else { "Host not found" }.to_string();
            let mut ok = false;
            for addr in addrs.take(4) {
                match TcpStream::connect_timeout(&addr, Duration::from_secs(5)) {
                    Ok(_) => {
                        ok = true;
                        break;
                    }
                    Err(e) => {
                        last = match e.kind() {
                            std::io::ErrorKind::ConnectionRefused => {
                                if de {
                                    "Verbindung abgelehnt"
                                } else {
                                    "Connection refused"
                                }
                            }
                            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => {
                                if de {
                                    "Zeitüberschreitung"
                                } else {
                                    "Timeout"
                                }
                            }
                            _ => {
                                if de {
                                    "Nicht erreichbar"
                                } else {
                                    "Unreachable"
                                }
                            }
                        }
                        .to_string()
                    }
                }
            }
            if ok { Ok(()) } else { Err(last) }
        }
    };
    let ms = started.elapsed().as_millis() as u64;
    serde_json::json!({
        "name": c.name,
        "url": c.url,
        "online": result.is_ok(),
        "status": serde_json::Value::Null,
        "ms": ms,
        "problem": result.err(),
        "checked": checked,
    })
}

pub(crate) fn describe_error(e: &ureq::Error, de: bool) -> String {
    let s = e.to_string().to_lowercase();
    let (d, en) = if s.contains("timeout") || s.contains("timed out") {
        ("Zeitüberschreitung", "Timeout")
    } else if s.contains("refused") {
        ("Verbindung abgelehnt", "Connection refused")
    } else if s.contains("dns") || s.contains("resolve") || s.contains("lookup") || s.contains("name or service") {
        ("Adresse nicht gefunden", "Host not found")
    } else if s.contains("certificate") || s.contains("tls") || s.contains("ssl") {
        ("Zertifikatsfehler", "Certificate error")
    } else {
        ("Nicht erreichbar", "Unreachable")
    };
    if de { d.into() } else { en.into() }
}

// ───────────────────────────── gemeinsam ─────────────────────────────

/// "/notes.json?x=1" → "notes.json"
fn clean_url(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or("");
    percent_decode(path.trim_start_matches('/'))
}

pub(crate) fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && s.is_char_boundary(i + 3)
            && let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Keine Pfade nach oben, keine versteckten Dateien, keine absoluten Pfade.
fn is_safe_path(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with('/')
        && !rel.contains('\\')
        && !rel.contains(':')
        && rel.split('/').all(|seg| !seg.is_empty() && seg != ".." && !seg.starts_with('.'))
}

pub(crate) fn respond(body: Vec<u8>, content_type: &str) -> Resp {
    Response::from_data(body).with_header("Content-Type", content_type).with_header("Cache-Control", "no-store")
}

pub(crate) fn text(status: u16, msg: String) -> Resp {
    Response::from_data(msg.into_bytes())
        .with_status_code(status)
        .with_header("Content-Type", "text/plain; charset=utf-8")
}

/// Eine Datei der App: erst gespeicherte Daten (`serve`), dann `public/`, dann der App-Ordner,
/// aber nur, wenn die App die Datei benutzt (`allowed`).
fn app_file(data: Option<&Path>, dir: &Path, allowed: bool, url: &str) -> Resp {
    let public = dir.join(assets::PUBLIC);
    let mut dirs: Vec<&Path> = data.into_iter().collect();
    dirs.push(&public);
    if allowed {
        dirs.push(dir);
    }
    static_file(&dirs, url)
}

fn static_file(dirs: &[&Path], url: &str) -> Resp {
    let ext = Path::new(url).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let Some((_, ctype)) = STATIC_TYPES.iter().find(|(e, _)| *e == ext) else {
        return text(404, tr!("{url} gibt es nicht", "{url} not found"));
    };
    if !is_safe_path(url) {
        return text(403, tr!("Nicht erlaubt", "Not allowed"));
    }
    for dir in dirs {
        if let Ok(bytes) = fs::read(dir.join(url)) {
            return respond(bytes, ctype);
        }
    }
    text(404, tr!("{url} gibt es nicht", "{url} not found"))
}

fn save_json(path: &Path, url: &str, req: &Request) -> Resp {
    if !is_safe_path(url) {
        return text(403, tr!("Nicht erlaubt", "Not allowed"));
    }
    let body = req.body();
    if body.len() > MAX_BODY {
        return text(413, tr!("Zu groß (max. 1 MB)", "Too large (max. 1 MB)"));
    }
    let value: serde_json::Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return text(400, tr!("Das ist kein gültiges JSON.", "That is not valid JSON.")),
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    // Erst in eine Hilfsdatei schreiben, dann umbenennen – so ist die Datei nie halb geschrieben.
    let tmp = path.with_extension("json.tmp");
    let pretty = serde_json::to_vec_pretty(&value).unwrap_or_default();
    match fs::write(&tmp, pretty).and_then(|_| fs::rename(&tmp, path)) {
        Ok(_) => {
            println!("  ↳ {}", tr!("{url} gespeichert", "{url} saved"));
            respond(b"{\"ok\":true}".to_vec(), "application/json")
        }
        Err(e) => text(500, tr!("Konnte {url} nicht speichern: {e}", "Couldn't save {url}: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sichere_pfade() {
        assert!(is_safe_path("notes.json"));
        assert!(is_safe_path("data/notes.json"));
        assert!(!is_safe_path("../secret.json"));
        assert!(!is_safe_path(".env"));
        assert!(!is_safe_path("a/.git/config"));
        assert!(!is_safe_path("/etc/passwd"));
        assert!(!is_safe_path("C:/x.json"));
        assert!(!is_safe_path("a\\..\\b.json"));
        assert_eq!(clean_url("/n%20otes.json?x=1"), "n otes.json");
        assert_eq!(clean_url("/%2e%2e/x.json"), "../x.json");
        assert!(!is_safe_path(&clean_url("/%2e%2e/x.json")));
    }

    #[test]
    fn login_pruefung() {
        assert_eq!(base64_decode("Z2VyeTpnZWhlaW0=").as_deref(), Some(&b"gery:geheim"[..]));
        assert_eq!(base64_decode("YQ").as_deref(), Some(&b"a"[..]));
        assert!(base64_decode("@@@@").is_none());
        assert!(constant_time_eq(b"gery:geheim", b"gery:geheim"));
        assert!(!constant_time_eq(b"gery:geheim", b"gery:geheiM"));
        assert!(!constant_time_eq(b"gery:geheim", b"gery:geheim2"));
        assert!(!constant_time_eq(b"", b"x"));
    }

    #[test]
    fn schreib_limit() {
        let l = RateLimiter::default();
        let ip = Some("10.0.0.1".parse().unwrap());
        for _ in 0..RateLimiter::LIMIT {
            assert!(l.allow(ip));
        }
        assert!(!l.allow(ip));
        assert!(l.allow(Some("10.0.0.2".parse().unwrap())), "andere Adressen sind nicht betroffen");
    }
}
