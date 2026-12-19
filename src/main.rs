//! `dicto` – die Kommandozeile: new, dev, build, serve, check.

mod http;
mod lsp;
mod proxy;
mod server;

use std::fs;
use std::path::{Path, PathBuf};

use dicto::i18n::{self, Lang};
use dicto::{codegen, compile_file, tr};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    i18n::set_lang(detect_lang(&mut args));

    let code = match args.first().map(String::as_str) {
        Some("new") => cmd_new(args.get(1)),
        Some("check") => cmd_check(&args[1..]),
        Some("build") => cmd_build(&args[1..]),
        Some("dev") => cmd_dev(&args[1..]),
        Some("serve") => cmd_serve(&args[1..]),
        Some("fmt" | "format") => cmd_fmt(&args[1..]),
        Some("lsp") => lsp::run(),
        // Intern: wie der Playground – Quelltext von stdin, JSON auf stdout (für Tests und Editoren).
        Some("__compile-json") => {
            let mut src = String::new();
            let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut src);
            println!("{}", dicto::compile_to_json(&src));
            0
        }
        Some("--version" | "-V" | "version") => {
            println!("dicto {}", env!("CARGO_PKG_VERSION"));
            0
        }
        None | Some("help" | "--help" | "-h") => {
            help();
            0
        }
        Some(other) => {
            eprintln!("{}\n", tr!("Den Befehl `{other}` kenne ich nicht.", "I don't know the command `{other}`."));
            help();
            1
        }
    };
    std::process::exit(code);
}

/// `--lang de|en`, sonst `DICTO_LANG`, sonst die Sprache des Betriebssystems.
fn detect_lang(args: &mut Vec<String>) -> Lang {
    if let Some(i) = args.iter().position(|a| a == "--lang") {
        args.remove(i);
        if i < args.len() {
            return i18n::parse(&args.remove(i));
        }
    }
    if let Ok(l) = std::env::var("DICTO_LANG") {
        return i18n::parse(&l);
    }
    sys_locale::get_locale().map(|l| i18n::parse(&l)).unwrap_or(Lang::En)
}

fn help() {
    let v = env!("CARGO_PKG_VERSION");
    if i18n::is_de() {
        println!(
            "Dicto {v} – Web-Apps schreiben, als würdest du sie beschreiben.

Benutzung:
  dicto new <name>            Neues Projekt anlegen
  dicto dev [app.dicto]       Entwicklungsserver mit Live-Reload  (--port 3000)
  dicto build [app.dicto]     Fertige Seite nach ./dist bauen     (--out <ordner>)
  dicto serve [app.dicto]     App im echten Betrieb ausliefern    (--host, --port 8080, --data ./data)
  dicto check [app.dicto]     Nur auf Fehler prüfen
  dicto fmt [app.dicto]       Einrückung & Leerzeilen aufräumen   (--check: nur prüfen)
  dicto lsp                   Language Server für Editoren (VS Code, Neovim, Helix, Zed …)

Überall:  --lang de|en       Sprache der Meldungen (sonst wie das System)"
        );
    } else {
        println!(
            "Dicto {v} – write web apps the way you'd describe them.

Usage:
  dicto new <name>            Create a new project
  dicto dev [app.dicto]       Dev server with live reload         (--port 3000)
  dicto build [app.dicto]     Build the finished page into ./dist (--out <dir>)
  dicto serve [app.dicto]     Serve the app in production         (--host, --port 8080, --data ./data)
  dicto check [app.dicto]     Only check for errors
  dicto fmt [app.dicto]       Tidy up indentation & blank lines   (--check: only check)
  dicto lsp                   Language server for editors (VS Code, Neovim, Helix, Zed …)

Everywhere:  --lang de|en    Language of messages (default: system language)"
        );
    }
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1))
}

/// Erstes Argument, das kein `--flag wert` ist – sonst `app.dicto`, falls vorhanden.
fn file_arg(args: &[String]) -> Option<PathBuf> {
    let mut skip = false;
    let pos = args.iter().find(|a| {
        if skip {
            skip = false;
            return false;
        }
        if a.starts_with("--") {
            skip = true;
            return false;
        }
        true
    });
    match pos {
        Some(a) => Some(PathBuf::from(a)),
        None if Path::new("app.dicto").exists() => Some(PathBuf::from("app.dicto")),
        None => {
            eprintln!("{}", tr!("Welche Datei? z.B. `dicto dev app.dicto`", "Which file? e.g. `dicto dev app.dicto`"));
            None
        }
    }
}

fn cmd_check(args: &[String]) -> i32 {
    let Some(file) = file_arg(args) else { return 1 };
    match compile_file(&file) {
        Ok(p) => {
            println!(
                "✔ {}",
                tr!(
                    "{} ist in Ordnung (Variablen: {}, Seiten: {}, Bausteine: {}).",
                    "{} is fine (variables: {}, pages: {}, components: {}).",
                    file.display(),
                    p.state.len(),
                    p.screens.len(),
                    p.components.len()
                )
            );
            0
        }
        Err(r) => {
            eprintln!("{r:?}");
            1
        }
    }
}

fn cmd_build(args: &[String]) -> i32 {
    let Some(file) = file_arg(args) else { return 1 };
    let program = match compile_file(&file) {
        Ok(p) => p,
        Err(r) => {
            eprintln!("{r:?}");
            return 1;
        }
    };
    let src_dir = file.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let out = flag(args, "--out").map(PathBuf::from).unwrap_or_else(|| src_dir.join("dist"));
    if let Err(e) = fs::create_dir_all(&out) {
        eprintln!(
            "{}",
            tr!("Ich kann den Ordner {} nicht anlegen: {e}", "I can't create the folder {}: {e}", out.display())
        );
        return 1;
    }
    let html = codegen::html(&program, None);
    let index = out.join("index.html");
    if let Err(e) = fs::write(&index, &html) {
        eprintln!("{}", tr!("Ich kann {} nicht schreiben: {e}", "I can't write {}: {e}", index.display()));
        return 1;
    }
    // Nur mitkopieren, was die App benutzt, dazu alles aus `public/` (Ordner bleiben erhalten).
    let assets = dicto::assets::collect(&program, src_dir);
    let mut copied = 0;
    let mut failed = Vec::new();
    let jobs = assets.to_copy(src_dir).into_iter().map(|f| (src_dir.join(&f), out.join(&f), f)).chain(
        dicto::assets::public_files(src_dir).into_iter().map(|f| {
            (src_dir.join(dicto::assets::PUBLIC).join(&f), out.join(&f), format!("{}/{f}", dicto::assets::PUBLIC))
        }),
    );
    for (from, to, name) in jobs {
        // die eben erzeugte Seite nie überschreiben (z.B. ein alter Build in `public/`)
        if from == to || to == index {
            continue;
        }
        let done = to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|_| fs::copy(&from, &to));
        match done {
            Ok(_) => copied += 1,
            Err(e) => failed.push(format!("{name}: {e}")),
        }
    }
    println!("✔ {}", tr!("Fertig: {} ({:.1} KB)", "Done: {} ({:.1} KB)", index.display(), html.len() as f64 / 1024.0));
    if copied > 0 {
        println!("  {}", tr!("+ {copied} Datei(en) mitkopiert", "+ {copied} file(s) copied"));
    }
    for f in &failed {
        eprintln!("  ⚠ {}", tr!("Nicht kopiert: {f}", "Not copied: {f}"));
    }
    for f in &assets.missing {
        eprintln!(
            "  ⚠ {}",
            tr!("`{f}` wird benutzt, aber die Datei gibt es nicht.", "`{f}` is used, but the file doesn't exist.")
        );
    }
    for f in &assets.outside {
        eprintln!(
            "  ⚠ {}",
            tr!(
                "`{f}` liegt außerhalb des Projektordners und kommt nicht mit.",
                "`{f}` is outside the project folder and is not included."
            )
        );
    }
    if !assets.dynamic.is_empty() && !src_dir.join(dicto::assets::PUBLIC).is_dir() {
        println!(
            "  {}",
            tr!(
                "Hinweis: Bei `{}` steht die Datei erst im Browser fest. Leg solche Dateien in einen Ordner `public/`, der kommt komplett mit.",
                "Note: for `{}` the file is only known in the browser. Put such files in a folder `public/`, it is included as a whole.",
                assets.dynamic[0]
            )
        );
    }
    if !program.checks.is_empty() {
        println!(
            "  {}",
            tr!(
                "Hinweis: Server-Checks (`check …`) brauchen einen Server – starte die App dafür mit `dicto serve`.",
                "Note: server checks (`check …`) need a server – run the app with `dicto serve` for them."
            )
        );
    }
    if !program.apis.is_empty() {
        println!(
            "  {}",
            tr!(
                "Hinweis: APIs (`api …`) laufen über den Server, damit Schlüssel geheim bleiben – starte die App dafür mit `dicto serve`.",
                "Note: APIs (`api …`) go through the server so keys stay secret – run the app with `dicto serve` for them."
            )
        );
    }
    if !program.send_targets().is_empty() {
        println!(
            "  {}",
            tr!(
                "Hinweis: Die App verschickt Daten (`send`). Dafür braucht der Server einen Endpunkt – oder du nutzt `dicto serve`.",
                "Note: the app sends data (`send`). The server needs an endpoint for that – or use `dicto serve`."
            )
        );
    }
    0
}

/// `dicto fmt [app.dicto] [--check]` – formatiert die Datei und alles, was sie per `use` einbindet.
fn cmd_fmt(args: &[String]) -> i32 {
    let check = args.iter().any(|a| a == "--check");
    let rest: Vec<String> = args.iter().filter(|a| *a != "--check").cloned().collect();
    let Some(file) = existing(&rest) else { return 1 };
    let mut changed = Vec::new();
    let mut failed = false;
    for f in dicto::source_files(&file) {
        let Ok(src) = fs::read_to_string(&f) else { continue };
        let shown = f.strip_prefix(std::env::current_dir().unwrap_or_default()).unwrap_or(&f).display().to_string();
        match dicto::fmt::format(&src) {
            Err((line, msg)) => {
                eprintln!("✖ {shown}:{line}: {msg}");
                failed = true;
            }
            Ok(out) if out != src => {
                if !check && let Err(e) = fs::write(&f, &out) {
                    eprintln!(
                        "✖ {}",
                        tr!("{shown} konnte nicht gespeichert werden: {e}", "Couldn't save {shown}: {e}")
                    );
                    failed = true;
                    continue;
                }
                changed.push(shown);
            }
            Ok(_) => {}
        }
    }
    if failed {
        return 1;
    }
    match (check, changed.is_empty()) {
        (_, true) => {
            println!("✔ {}", tr!("Alles ist schon ordentlich formatiert.", "Everything is already formatted."))
        }
        (true, false) => {
            for c in &changed {
                println!("  {c}");
            }
            println!(
                "✖ {}",
                tr!(
                    "{} Datei(en) sind nicht formatiert – `dicto fmt` räumt sie auf.",
                    "{} file(s) are not formatted – `dicto fmt` tidies them up.",
                    changed.len()
                )
            );
            return 1;
        }
        (false, false) => {
            for c in &changed {
                println!("✔ {} {c}", tr!("formatiert:", "formatted:"));
            }
        }
    }
    0
}

fn existing(args: &[String]) -> Option<PathBuf> {
    let file = file_arg(args)?;
    if !file.exists() {
        eprintln!("{}", tr!("Die Datei {} gibt es nicht.", "The file {} doesn't exist.", file.display()));
        return None;
    }
    Some(file)
}

fn cmd_dev(args: &[String]) -> i32 {
    let Some(file) = existing(args) else { return 1 };
    let port = flag(args, "--port").and_then(|p| p.parse().ok()).unwrap_or(3000);
    server::dev(file, port)
}

fn cmd_serve(args: &[String]) -> i32 {
    let Some(file) = existing(args) else { return 1 };
    server::serve(server::ServeOptions {
        file,
        host: flag(args, "--host").cloned().unwrap_or_else(|| "127.0.0.1".into()),
        port: flag(args, "--port").and_then(|p| p.parse().ok()).unwrap_or(8080),
        data: flag(args, "--data").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("data")),
        auth: flag(args, "--auth").cloned().or_else(|| std::env::var("DICTO_AUTH").ok()),
    })
}

fn cmd_new(name: Option<&String>) -> i32 {
    let Some(name) = name else {
        eprintln!(
            "{}",
            tr!(
                "Wie soll das Projekt heißen? z.B. `dicto new meine-app`",
                "What should the project be called? e.g. `dicto new my-app`"
            )
        );
        return 1;
    };
    let dir = PathBuf::from(name);
    if dir.exists() {
        eprintln!("{}", tr!("Den Ordner `{name}` gibt es schon.", "The folder `{name}` already exists."));
        return 1;
    }
    let starter = if i18n::is_de() {
        r#"# Deine erste Dicto-App.
# Starte sie mit `dicto dev app.dicto`, ändere etwas und speichere –
# der Browser lädt automatisch neu.

page "Meine erste Dicto-App"
language "de"

remember clicks as 0

show heading "Hallo Welt 👋"
show "Du hast {clicks} mal geklickt."

show button "Klick mich"
when button is clicked:
    increase clicks

if clicks is greater than 4:
    show "Okay, okay – du kannst klicken. 😄" in green
"#
    } else {
        r#"# Your first Dicto app.
# Start it with `dicto dev app.dicto`, change something and save –
# the browser reloads automatically.

page "My first Dicto app"

remember clicks as 0

show heading "Hello world 👋"
show "You clicked {clicks} times."

show button "Click me"
when button is clicked:
    increase clicks

if clicks is greater than 4:
    show "Okay, okay – you can click. 😄" in green
"#
    };
    if let Err(e) = fs::create_dir_all(&dir).and_then(|_| fs::write(dir.join("app.dicto"), starter)) {
        eprintln!("{}", tr!("Ich kann das Projekt nicht anlegen: {e}", "I can't create the project: {e}"));
        return 1;
    }
    println!(
        "✔ {}\n\n  cd {name}\n  dicto dev app.dicto\n",
        tr!("Projekt `{name}` angelegt.", "Project `{name}` created.")
    );
    0
}
