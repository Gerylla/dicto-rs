//! Versteht die Zeilen und baut daraus den Syntaxbaum.
//!
//! Jede Zeile beginnt mit einem Befehl (`show`, `remember`, `when`, `for each`, `if` …).
//! Blöcke enden mit `:` und darunter steht eingerückt der Inhalt.

use crate::ast::*;
use crate::diag::{Error, suggest};
use crate::lexer::{Line, Tok, Token, lex_range};

type R<T> = Result<T, Error>;

const COLORS: &[&str] = &["green", "red", "blue", "orange", "gray", "purple", "yellow", "pink"];
const GERMAN_COLORS: &[(&str, &str)] = &[
    ("grün", "green"),
    ("gruen", "green"),
    ("rot", "red"),
    ("blau", "blue"),
    ("grau", "gray"),
    ("gelb", "yellow"),
    ("lila", "purple"),
    ("violett", "purple"),
    ("rosa", "pink"),
];
const STYLES: &[&str] = &["bold", "italic", "small", "big", "crossed"];
const ACCENTS: &[&str] = &["indigo", "blue", "teal", "green", "orange", "red", "pink", "purple", "gray"];
pub(crate) const STATEMENTS: &[&str] = &[
    "page",
    "language",
    "accent",
    "navigation",
    "check",
    "api",
    "use",
    "theme",
    "icon",
    "remember",
    "keep",
    "make",
    "every",
    "screen",
    "show",
    "when",
    "for",
    "if",
    "otherwise",
];
/// Wörter, die eine Zeile beginnen können, aber trotzdem als Name erlaubt bleiben
/// (`description` ist ein häufiger Feld- und Variablenname).
pub(crate) const OPEN_STATEMENTS: &[&str] = &["description"];
const STATEMENTS_NICE: &str = "page, description, language, accent, navigation, check, api, use, theme, icon, remember, keep, make, every, screen, show, when, for each, if, otherwise";
pub(crate) const ACTIONS: &[&str] = &[
    "add",
    "remove",
    "clear",
    "set",
    "increase",
    "decrease",
    "toggle",
    "reload",
    "send",
    "update",
    "delete",
    "go",
    "notify",
    "confirm",
    "sort",
    "reverse",
    "shuffle",
    "if",
    "otherwise",
];
/// Aktionen, deren Wort trotzdem als Name erlaubt bleibt (`copy` ist auch ein üblicher Variablenname).
const OPEN_ACTIONS: &[&str] = &["copy"];
const ACTIONS_NICE: &str = "add, remove, clear, set, increase, decrease, toggle, sort, reverse, shuffle, reload, send, update, delete, go to, notify, copy, confirm, if";
pub(crate) const SHOW_KINDS: &[&str] = &[
    "heading", "button", "input", "checkbox", "card", "link", "image", "text", "stat", "badge", "progress", "table",
    "grid", "chart", "date", "email", "choice", "textarea", "code", "details",
];
pub(crate) const RESERVED: &[&str] = &[
    "not",
    "and",
    "or",
    "is",
    "are",
    "than",
    "greater",
    "bigger",
    "larger",
    "more",
    "less",
    "smaller",
    "fewer",
    "above",
    "over",
    "below",
    "under",
    "at",
    "empty",
    "true",
    "false",
    "yes",
    "no",
    "nothing",
    "the",
    "in",
    "to",
    "from",
    "by",
    "as",
    "of",
    "called",
    "named",
    "with",
    "for",
    "where",
    "sorted",
    "ordered",
    "descending",
    "reversed",
    "contains",
    "includes",
    "current",
];
/// Wörter aus anderen Sprachen, die Leute aus Gewohnheit schreiben.
const SYNONYMS: &[(&str, &str)] = &[
    ("display", "show"),
    ("print", "show"),
    ("render", "show"),
    ("zeige", "show"),
    ("zeig", "show"),
    ("let", "remember"),
    ("var", "remember"),
    ("const", "remember"),
    ("merke", "remember"),
    ("merk", "remember"),
    ("store", "remember"),
    ("save", "remember"),
    ("elif", "otherwise if"),
    ("wenn", "if"),
    ("falls", "if"),
    ("sonst", "otherwise"),
    ("on", "when"),
    ("onclick", "when button is clicked:"),
    ("foreach", "for each"),
    ("loop", "for each"),
    ("while", "for each"),
    ("push", "add"),
    ("append", "add"),
    ("insert", "add"),
    ("lösche", "remove"),
    ("inc", "increase"),
    ("dec", "decrease"),
    ("füge", "add"),
    ("refresh", "reload"),
    ("define", "make"),
    ("component", "make"),
    ("function", "make"),
    ("fn", "make"),
    ("def", "make"),
    ("persist", "keep"),
    ("interval", "every"),
    ("filter", "where"),
    ("jede", "every"),
    ("navigate", "go to"),
    ("goto", "go to"),
    ("redirect", "go to"),
    ("post", "send"),
    ("upload", "send"),
    ("fetch", "reload"),
    ("alert", "notify"),
    ("toast", "notify"),
    ("ask", "confirm"),
    ("theme", "accent"),
    ("favicon", "icon"),
    ("logo", "icon"),
    ("sidebar", "navigation left"),
    ("ping", "check"),
    ("monitor", "check"),
    ("view", "screen"),
    ("route", "screen"),
    ("seite", "screen"),
];

// ───────────────────────────── Cursor über die Tokens einer Zeile ─────────────────────────────

pub struct Cur<'a> {
    t: &'a [Token],
    i: usize,
    /// Position direkt hinter der Zeile – für „hier fehlt …“-Meldungen.
    end: usize,
}

impl<'a> Cur<'a> {
    fn new(t: &'a [Token], end: usize) -> Self {
        Cur { t, i: 0, end }
    }
    fn peek(&self) -> Option<&'a Token> {
        self.t.get(self.i)
    }
    fn peek_at(&self, n: usize) -> Option<&'a Token> {
        self.t.get(self.i + n)
    }
    fn word(&self) -> Option<&'a str> {
        match self.peek() {
            Some(Token { tok: Tok::Word(w), .. }) => Some(w),
            _ => None,
        }
    }
    fn is(&self, kw: &str) -> bool {
        self.word().is_some_and(|w| w.eq_ignore_ascii_case(kw))
    }
    /// Steht an Stelle `n` (ab der aktuellen) dieses Wort?
    fn word_at(&self, n: usize, kw: &str) -> bool {
        matches!(self.peek_at(n), Some(Token { tok: Tok::Word(w), .. }) if w.eq_ignore_ascii_case(kw))
    }
    /// `item 2 of …` / `item n from …` an Stelle `n`: `item`, danach eine Zahl, eine Klammer
    /// oder ein Name, auf den `end` folgt. So bleibt eine Variable namens `item` weiter benutzbar.
    fn item_follows(&self, n: usize, end: &str) -> bool {
        self.word_at(n, "item")
            && match self.peek_at(n + 1) {
                Some(Token { tok: Tok::Num(_), .. }) | Some(Token { tok: Tok::Sym("("), .. }) => true,
                Some(Token { tok: Tok::Word(w), .. }) => {
                    !RESERVED.contains(&w.to_lowercase().as_str()) && self.word_at(n + 2, end)
                }
                _ => false,
            }
    }
    fn eat(&mut self, kw: &str) -> bool {
        let yes = self.is(kw);
        if yes {
            self.i += 1;
        }
        yes
    }
    fn sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Token { tok: Tok::Sym(x), .. }) if *x == s)
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        let yes = self.sym(s);
        if yes {
            self.i += 1;
        }
        yes
    }
    fn bump(&mut self) -> Option<&'a Token> {
        let t = self.t.get(self.i);
        self.i += 1;
        t
    }
    fn done(&self) -> bool {
        self.i >= self.t.len()
    }
    fn pos(&self) -> Span {
        match self.peek() {
            Some(t) => (t.start, t.end),
            None => (self.end, self.end),
        }
    }
    fn prev_end(&self) -> usize {
        self.t.get(self.i.wrapping_sub(1)).map_or(self.end, |t| t.end)
    }
    fn is_str(&self) -> bool {
        matches!(self.peek(), Some(Token { tok: Tok::Str { .. }, .. }))
    }
}

/// Trennt ein abschließendes `:` ab.
fn split(line: &Line) -> (Cur<'_>, Option<&Token>) {
    match line.tokens.last() {
        Some(t @ Token { tok: Tok::Sym(":"), .. }) => {
            (Cur::new(&line.tokens[..line.tokens.len() - 1], t.start), Some(t))
        }
        _ => (Cur::new(&line.tokens, line.end), None),
    }
}

fn need_block(line: &Line, colon: Option<&Token>) -> R<()> {
    if colon.is_none() {
        return Err(Error::new(
            tr!("Am Ende dieser Zeile fehlt ein `:`.", "This line is missing a `:` at the end."),
            line.end,
            line.end,
        )
        .label(tr!("hier fehlt `:`", "`:` is missing here"))
        .help(tr!(
            "Darunter kommt dann, eingerückt, was passieren soll.",
            "Below it, indented, goes what should happen."
        )));
    }
    Ok(())
}

fn no_block(colon: Option<&Token>) -> R<()> {
    if let Some(t) = colon {
        return Err(Error::new(
            tr!("Diese Zeile braucht kein `:` am Ende.", "This line doesn't need a `:` at the end."),
            t.start,
            t.end,
        )
        .label(tr!("das kann weg", "this can go")));
    }
    Ok(())
}

/// Der reine Text eines Labels, falls er keine Platzhalter enthält.
fn literal(e: &Expr) -> Option<String> {
    match e {
        Expr::Text { parts } => parts
            .iter()
            .map(|p| match p {
                Part::Lit { v } => Some(v.as_str()),
                Part::Expr { .. } => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(|v| v.concat()),
        _ => None,
    }
}

// ───────────────────────────── Parser ─────────────────────────────

pub struct Parser<'s> {
    src: &'s str,
    title: Option<String>,
    lang: Option<String>,
    accent: Option<String>,
    nav_left: bool,
    checks: Vec<Check>,
    apis: Vec<Api>,
    theme: Option<(String, Span)>,
    icon: Option<(String, Span)>,
    description: Option<String>,
    state: Vec<State>,
    components: Vec<Component>,
    timers: Vec<Timer>,
    /// Namen aller Bausteine (vorab eingesammelt, damit die Reihenfolge egal ist) → Parameter
    comp_names: Vec<(String, Option<String>)>,
    screens: Vec<Screen>,
    /// Gesammelte Fehler – es wird nach einem Fehler mit der nächsten Anweisung weitergemacht.
    errors: Vec<Error>,
}

/// "Über uns & Kontakt" → "ueber-uns-kontakt"
fn slugify(name: &str) -> String {
    let slug = anchor(name);
    if slug.is_empty() { "seite".into() } else { slug }
}

/// Sprungziel einer Überschrift: "Über uns & Kontakt" → "ueber-uns-kontakt" (leer, wenn nichts übrig bleibt).
/// Muss zu `anchorOf` in `runtime/dicto.js` passen.
pub(crate) fn anchor(name: &str) -> String {
    let mut out = String::new();
    for ch in name.to_lowercase().chars() {
        match ch {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            c if c.is_alphanumeric() => out.push(c),
            _ if !out.ends_with('-') => out.push('-'),
            _ => {}
        }
    }
    out.trim_matches('-').to_string()
}

pub fn parse(src: &str, lines: &[Line]) -> Result<Program, Vec<Error>> {
    let mut p = Parser {
        src,
        title: None,
        lang: None,
        accent: None,
        nav_left: false,
        checks: Vec::new(),
        apis: Vec::new(),
        theme: None,
        icon: None,
        description: None,
        state: Vec::new(),
        components: Vec::new(),
        timers: Vec::new(),
        comp_names: Vec::new(),
        screens: Vec::new(),
        errors: Vec::new(),
    };
    // Vorab: alle `make NAME [with PARAM]:` einsammeln.
    for line in lines {
        let (mut c, _) = split(line);
        if !c.eat("make") {
            continue;
        }
        if let Some(Token { tok: Tok::Word(name), .. }) = c.bump() {
            let param = if c.eat("with") { c.word().map(str::to_string) } else { None };
            p.comp_names.push((name.clone(), param));
        }
    }
    let body = p.nodes_collecting(lines, true);
    // `check …` legt automatisch die Liste `checks` an, die der Server befüllt.
    if let Some(first) = p.checks.first() {
        if let Some(own) = p.state.iter().find(|s| s.name == "checks") {
            p.errors.push(
                Error::new(
                    tr!(
                        "Der Name `checks` ist für die Ergebnisse von `check …` reserviert.",
                        "The name `checks` is reserved for the results of `check …`."
                    ),
                    own.span.0,
                    own.span.1,
                )
                .help(tr!("Nimm einen anderen Namen.", "Pick another name.")),
            );
        } else {
            p.state.push(State {
                name: "checks".into(),
                init: Expr::List,
                fetch: Some("__dicto/checks".into()),
                fetch_url: None,
                fetch_api: None,
                keep: false,
                span: first.span,
            });
        }
    }
    if !p.errors.is_empty() {
        return Err(p.errors);
    }
    Ok(Program {
        title: p.title.unwrap_or_else(|| "Dicto App".into()),
        lang: p.lang,
        accent: p.accent,
        nav_left: p.nav_left,
        checks: p.checks,
        apis: p.apis,
        theme: p.theme,
        theme_css: None,
        icon_span: p.icon.as_ref().map(|(_, s)| *s).unwrap_or((0, 0)),
        icon: p.icon.map(|(path, _)| path),
        description: p.description,
        state: p.state,
        components: p.components,
        timers: p.timers,
        screens: p.screens,
        body,
    })
}

impl<'s> Parser<'s> {
    // ─────────── Anzeige-Befehle ───────────

    /// Liest einen Block und bricht beim ersten Fehler ab.
    fn nodes(&mut self, lines: &[Line], top: bool) -> R<Vec<Node>> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            self.node_line(lines, &mut i, top, &mut out)?;
            i += 1;
        }
        Ok(out)
    }

    /// Liest einen Block und sammelt Fehler, statt abzubrechen (ganz außen und in `screen`s).
    fn nodes_collecting(&mut self, lines: &[Line], top: bool) -> Vec<Node> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            if let Err(e) = self.node_line(lines, &mut i, top, &mut out) {
                self.errors.push(e);
            }
            i += 1;
        }
        out
    }

    fn node_line(&mut self, lines: &[Line], i: &mut usize, top: bool, out: &mut Vec<Node>) -> R<()> {
        {
            let line = &lines[*i];
            let (mut c, colon) = split(line);
            let Some(word) = c.word() else {
                let t = c.peek().unwrap_or(&line.tokens[0]);
                return Err(Error::new(
                    tr!("Eine Zeile sollte mit einem Befehl anfangen.", "A line should start with a command."),
                    t.start,
                    t.end,
                )
                .help(tr!("Möglich sind: {STATEMENTS_NICE}", "Possible: {STATEMENTS_NICE}")));
            };
            let tok = c.peek().unwrap();
            let kw = word.to_lowercase();

            match kw.as_str() {
                "page" => {
                    if !top {
                        return Err(Error::new(
                            tr!(
                                "`page` gehört ganz nach oben, nicht in einen Block.",
                                "`page` belongs at the very top, not inside a block."
                            ),
                            tok.start,
                            tok.end,
                        ));
                    }
                    if colon.is_some() {
                        return Err(Error::new(tr!("Für mehrere Seiten heißt es `screen`.", "For multiple pages, use `screen`."), tok.start, tok.end)
                            .label("→ screen")
                            .help(tr!("`page \"…\"` ist nur der Titel der App. Seiten legst du so an:\n\n    screen \"Start\":\n        show \"…\"", "`page \"…\"` is only the title of the app. Create pages like this:\n\n    screen \"Start\":\n        show \"…\"")));
                    }
                    c.bump();
                    let t = self.plain_str(
                        &mut c,
                        tr!("Wie soll die App heißen?", "What should the app be called?"),
                        "page \"Meine App\"",
                    )?;
                    self.end(&c)?;
                    no_block(colon)?;
                    self.title = Some(t);
                }
                "language" => {
                    if !top {
                        return Err(Error::new(
                            tr!("`language` gehört ganz nach oben.", "`language` belongs at the very top."),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    let (s, _) = c.pos();
                    let code = self.plain_str(
                        &mut c,
                        tr!("Welche Sprache hat die App?", "Which language is the app in?"),
                        "language \"de\"",
                    )?;
                    let ok = code.len() >= 2
                        && code.len() <= 10
                        && code.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-');
                    if !ok {
                        return Err(Error::new(
                            tr!("`{code}` ist kein Sprachcode.", "`{code}` is not a language code."),
                            s,
                            c.prev_end(),
                        )
                        .help(tr!(
                            "z.B. `language \"de\"`, `language \"en\"` oder `language \"de-AT\"`",
                            "e.g. `language \"en\"`, `language \"de\"` or `language \"en-GB\"`"
                        )));
                    }
                    self.end(&c)?;
                    no_block(colon)?;
                    self.lang = Some(code);
                }
                "accent" => {
                    if !top {
                        return Err(Error::new(
                            tr!("`accent` gehört ganz nach oben.", "`accent` belongs at the very top."),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    let (s, e) = c.pos();
                    let word = c.word().map(str::to_lowercase).unwrap_or_default();
                    let word = if word == "grey" { "gray".to_string() } else { word };
                    if !ACCENTS.contains(&word.as_str()) {
                        let mut err = Error::new(
                            tr!("Diese Akzentfarbe kenne ich nicht.", "I don't know this accent color."),
                            s,
                            e,
                        )
                        .help(tr!("Möglich sind: {}", "Possible: {}", ACCENTS.join(", ")));
                        if let Some(sug) = suggest(&word, ACCENTS.iter().copied()) {
                            err = err.label(tr!("meintest du `{sug}`?", "did you mean `{sug}`?"));
                        }
                        return Err(err);
                    }
                    c.bump();
                    self.end(&c)?;
                    no_block(colon)?;
                    self.accent = Some(word);
                }
                "navigation" => {
                    if !top {
                        return Err(Error::new(
                            tr!("`navigation` gehört ganz nach oben.", "`navigation` belongs at the very top."),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    let _ = c.eat("on") && c.eat("the");
                    let (s, e) = c.pos();
                    match c.word().map(str::to_lowercase).as_deref() {
                        Some("left" | "side" | "sidebar") => self.nav_left = true,
                        Some("top") => self.nav_left = false,
                        _ => {
                            return Err(Error::new(
                                tr!("Wo soll die Navigation stehen?", "Where should the navigation go?"),
                                s,
                                e,
                            )
                            .help(tr!(
                                "`navigation left` (Seitenleiste) oder `navigation top` (oben)",
                                "`navigation left` (sidebar) or `navigation top`"
                            )));
                        }
                    }
                    c.bump();
                    self.end(&c)?;
                    no_block(colon)?;
                }
                "check" => {
                    if !top {
                        return Err(Error::new(
                            tr!("`check` gehört ganz nach oben.", "`check` belongs at the very top."),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    let (s, _) = c.pos();
                    let url = self.plain_str(
                        &mut c,
                        tr!("Welche Adresse soll ich prüfen?", "Which address should I check?"),
                        "check \"https://example.com\" as \"Web\"",
                    )?;
                    let span = (s, c.prev_end());
                    let lower = url.to_lowercase();
                    if lower.starts_with("tcp://") {
                        if crate::apis::tcp_address(&url).is_none() {
                            return Err(Error::new(
                                tr!(
                                    "Ein TCP-Check braucht Server und Port, z.B. `tcp://example.com:2593`.",
                                    "A TCP check needs a host and a port, e.g. `tcp://example.com:2593`."
                                ),
                                span.0,
                                span.1,
                            ));
                        }
                    } else if !(lower.starts_with("https://") || lower.starts_with("http://"))
                        || url.chars().any(char::is_whitespace)
                        || url.len() > 2000
                    {
                        return Err(Error::new(
                            tr!(
                                "`check` braucht eine vollständige Adresse mit http:// oder https://.",
                                "`check` needs a full address with http:// or https://."
                            ),
                            span.0,
                            span.1,
                        )
                        .help(tr!(
                            "Für Server ohne Webseite (Gameserver, Datenbank, SSH …): `check \"tcp://example.com:2593\" as \"Gameserver\"`",
                            "For servers without a website (game server, database, SSH …): `check \"tcp://example.com:2593\" as \"Game server\"`"
                        )));
                    }
                    self.need(
                        &mut c,
                        "as",
                        tr!(
                            "Wie soll der Check heißen? Hier fehlt `as`.",
                            "What should the check be called? `as` is missing here."
                        ),
                        "check \"https://example.com\" as \"Web\"",
                    )?;
                    let name = self.plain_str(
                        &mut c,
                        tr!("Wie soll der Check heißen?", "What should the check be called?"),
                        "check \"https://example.com\" as \"Web\"",
                    )?;
                    self.end(&c)?;
                    no_block(colon)?;
                    if self.checks.iter().any(|k| k.name == name) {
                        return Err(Error::new(
                            tr!("Einen Check \"{name}\" gibt es schon.", "A check \"{name}\" already exists."),
                            span.0,
                            span.1,
                        ));
                    }
                    if self.checks.len() >= 50 {
                        return Err(Error::new(
                            tr!("Mehr als 50 Checks sind nicht erlaubt.", "More than 50 checks are not allowed."),
                            span.0,
                            span.1,
                        ));
                    }
                    self.checks.push(Check { name, url, span });
                }
                "theme" => {
                    if !top {
                        return Err(Error::new(
                            tr!("`theme` gehört ganz nach oben.", "`theme` belongs at the very top."),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    let (s, _) = c.pos();
                    let path =
                        self.plain_str(&mut c, tr!("Welche CSS-Datei?", "Which CSS file?"), "theme \"site.css\"")?;
                    let span = (s, c.prev_end());
                    self.end(&c)?;
                    no_block(colon)?;
                    if !path.to_lowercase().ends_with(".css")
                        || path.starts_with(['/', '\\'])
                        || path.contains("..")
                        || path.contains(':')
                    {
                        return Err(Error::new(
                            tr!(
                                "Ein Theme ist eine `.css`-Datei im Projektordner, z.B. `theme \"site.css\"`.",
                                "A theme is a `.css` file in the project folder, e.g. `theme \"site.css\"`."
                            ),
                            span.0,
                            span.1,
                        ));
                    }
                    if self.theme.is_some() {
                        return Err(Error::new(
                            tr!("Es gibt schon ein `theme`.", "There already is a `theme`."),
                            span.0,
                            span.1,
                        ));
                    }
                    self.theme = Some((path, span));
                }
                "icon" => {
                    if !top {
                        return Err(Error::new(
                            tr!("`icon` gehört ganz nach oben.", "`icon` belongs at the very top."),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    let (s, _) = c.pos();
                    let path = self.plain_str(&mut c, tr!("Welches Bild?", "Which image?"), "icon \"logo.svg\"")?;
                    let span = (s, c.prev_end());
                    self.end(&c)?;
                    no_block(colon)?;
                    let lower = path.to_lowercase();
                    if ![".svg", ".png", ".ico", ".webp"].iter().any(|ext| lower.ends_with(ext))
                        || path.starts_with(['/', '\\'])
                        || path.contains("..")
                        || path.contains(':')
                        || path.contains(['"', '<', '>', '&', '\''])
                    {
                        return Err(Error::new(
                            tr!(
                                "Ein Icon ist eine `.svg`-, `.png`-, `.ico`- oder `.webp`-Datei im Projektordner, z.B. `icon \"logo.svg\"`.",
                                "An icon is a `.svg`, `.png`, `.ico` or `.webp` file in the project folder, e.g. `icon \"logo.svg\"`."
                            ),
                            span.0,
                            span.1,
                        ));
                    }
                    if self.icon.is_some() {
                        return Err(Error::new(
                            tr!("Es gibt schon ein `icon`.", "There already is an `icon`."),
                            span.0,
                            span.1,
                        ));
                    }
                    self.icon = Some((path, span));
                }
                "description" => {
                    if !top {
                        return Err(Error::new(
                            tr!("`description` gehört ganz nach oben.", "`description` belongs at the very top."),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    let (s, _) = c.pos();
                    let text = self.plain_str(
                        &mut c,
                        tr!("Wie lautet die Beschreibung?", "What's the description?"),
                        "description \"A small app for planning lunch.\"",
                    )?;
                    let span = (s, c.prev_end());
                    self.end(&c)?;
                    no_block(colon)?;
                    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    if text.is_empty() {
                        return Err(Error::new(
                            tr!("Die Beschreibung ist leer.", "The description is empty."),
                            span.0,
                            span.1,
                        )
                        .help(tr!(
                            "Ein, zwei Sätze, worum es in der App geht. Suchmaschinen zeigen sie unter dem Titel an.",
                            "One or two sentences about what the app is for. Search engines show it below the title."
                        )));
                    }
                    if self.description.is_some() {
                        return Err(Error::new(
                            tr!("Es gibt schon eine `description`.", "There already is a `description`."),
                            span.0,
                            span.1,
                        ));
                    }
                    self.description = Some(text);
                }
                "use" => {
                    // Gültige `use`-Zeilen entfernt schon `compile_file` – hier landen nur die anderen.
                    return Err(if top {
                        Error::new(
                            tr!(
                                "Andere Dateien kann ich hier nicht einbinden.",
                                "I can't include other files here."
                            ),
                            tok.start,
                            tok.end,
                        )
                        .help(tr!(
                            "`use \"datei.dicto\"` funktioniert mit `dicto dev`, `build`, `serve` und `check` – nicht im Playground.",
                            "`use \"file.dicto\"` works with `dicto dev`, `build`, `serve` and `check` – not in the playground."
                        ))
                    } else {
                        Error::new(
                            tr!(
                                "`use` gehört ganz nach links an den Zeilenanfang, nicht in einen Block.",
                                "`use` belongs at the very start of a line, not inside a block."
                            ),
                            tok.start,
                            tok.end,
                        )
                    });
                }
                "api" => {
                    if !top {
                        return Err(Error::new(
                            tr!("`api` gehört ganz nach oben.", "`api` belongs at the very top."),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    self.api(&mut c)?;
                    no_block(colon)?;
                }
                "screen" => {
                    if !top {
                        return Err(Error::new(
                            tr!(
                                "`screen` geht nur ganz außen, nicht eingerückt in einem Block.",
                                "`screen` only works at the top level, not indented inside a block."
                            ),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    let (s, _) = c.pos();
                    let name = self.plain_str(
                        &mut c,
                        tr!("Wie soll die Seite heißen?", "What should the page be called?"),
                        "screen \"Start\":",
                    )?;
                    let span = (s, c.prev_end());
                    let icon = if c.eat("with") {
                        self.need(
                            &mut c,
                            "icon",
                            tr!("Nach `with` erwarte ich `icon`.", "After `with` I expect `icon`."),
                            "screen \"Server\" with icon \"🖥\":",
                        )?;
                        let icon = self.plain_str(
                            &mut c,
                            tr!("Welches Symbol? Am besten ein Emoji.", "Which icon? An emoji works best."),
                            "screen \"Server\" with icon \"🖥\":",
                        )?;
                        Some(icon.chars().take(8).collect())
                    } else {
                        None
                    };
                    self.end(&c)?;
                    need_block(line, colon)?;
                    if self.screens.iter().any(|x| x.name == name) {
                        return Err(Error::new(
                            tr!("Die Seite \"{name}\" gibt es schon.", "The page \"{name}\" already exists."),
                            span.0,
                            span.1,
                        ));
                    }
                    // `screen "Server/{name}"`: Detailseite mit Platzhaltern
                    let mut params: Vec<String> = Vec::new();
                    let mut slug_parts = Vec::new();
                    for seg in name.split('/') {
                        let seg = seg.trim();
                        if let Some(p) = seg.strip_prefix('{').and_then(|x| x.strip_suffix('}')) {
                            let p = p.trim();
                            let ok = p.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
                                && p.chars().all(|c| c.is_alphanumeric() || c == '_')
                                && !RESERVED.contains(&p.to_lowercase().as_str());
                            if !ok || params.iter().any(|x| x == p) {
                                return Err(Error::new(
                                    tr!(
                                        "`{{{p}}}` ist kein gültiger Platzhalter für eine Seite.",
                                        "`{{{p}}}` is not a valid placeholder for a page."
                                    ),
                                    span.0,
                                    span.1,
                                )
                                .help(tr!(
                                    "z.B. `screen \"Server/{{name}}\":` – danach ist `name` auf der Seite verfügbar.",
                                    "e.g. `screen \"Server/{{name}}\":` – then `name` is available on the page."
                                )));
                            }
                            params.push(p.to_string());
                            slug_parts.push(format!("{{{p}}}"));
                        } else if seg.contains(['{', '}']) {
                            return Err(Error::new(
                                tr!(
                                    "Ein Platzhalter muss allein zwischen zwei `/` stehen, z.B. `Server/{{name}}`.",
                                    "A placeholder must stand alone between two `/`, e.g. `Server/{{name}}`."
                                ),
                                span.0,
                                span.1,
                            ));
                        } else {
                            slug_parts.push(slugify(seg));
                        }
                    }
                    let slug = slug_parts.join("/");
                    if self.screens.iter().any(|x| x.slug == slug) {
                        return Err(Error::new(
                            tr!(
                                "Eine Seite mit der Adresse „{slug}“ gibt es schon.",
                                "A page with the address \"{slug}\" already exists."
                            ),
                            span.0,
                            span.1,
                        ));
                    }
                    let body = self.nodes_collecting(&line.children, false);
                    self.screens.push(Screen { name, slug, params, icon, body, span });
                }
                "remember" | "keep" => {
                    if !top {
                        return Err(Error::new(
                            tr!(
                                "`{word}` geht nur ganz außen, nicht eingerückt in einem Block.",
                                "`{word}` only works at the top level, not indented inside a block."
                            ),
                            tok.start,
                            tok.end,
                        )
                        .help(tr!(
                            "Schreib alle `{kw} …`-Zeilen an den Anfang der Datei.",
                            "Put all `{kw} …` lines at the beginning of the file."
                        )));
                    }
                    c.bump();
                    self.remember(&mut c, kw == "keep")?;
                    no_block(colon)?;
                }
                "make" => {
                    if !top {
                        return Err(Error::new(
                            tr!(
                                "`make` geht nur ganz außen, nicht eingerückt in einem Block.",
                                "`make` only works at the top level, not indented inside a block."
                            ),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    self.make(&mut c, line, colon)?;
                }
                "every" => {
                    if !top {
                        return Err(Error::new(
                            tr!(
                                "`every` geht nur ganz außen, nicht eingerückt in einem Block.",
                                "`every` only works at the top level, not indented inside a block."
                            ),
                            tok.start,
                            tok.end,
                        ));
                    }
                    c.bump();
                    self.every(&mut c, line, colon)?;
                }
                "show" => {
                    c.bump();
                    let n = self.show(&mut c, line, colon)?;
                    out.push(n);
                }
                "when" => {
                    c.bump();
                    self.when(&mut c, line, colon, out)?;
                }
                "for" => {
                    c.bump();
                    let _ = c.eat("each") || c.eat("every");
                    let (s, _) = c.pos();
                    let var = self.name(
                        &mut c,
                        tr!("Wie soll ein einzelnes Element heißen?", "What should a single item be called?"),
                        "for each server in servers:",
                    )?;
                    let span = (s, c.prev_end());
                    if !c.eat("in") {
                        let (s, e) = c.pos();
                        return Err(Error::new(tr!("Hier fehlt `in`.", "`in` is missing here."), s, e)
                            .label(tr!("hier fehlt `in …`", "`in …` is missing here"))
                            .help(tr!("z.B. `for each {var} in {var}s:`", "e.g. `for each {var} in {var}s:`")));
                    }
                    let list = self.expr(&mut c)?;
                    let (mut filter, mut sort, mut desc) = (None, None, false);
                    loop {
                        if c.eat("where") {
                            filter = Some(self.condition(&mut c, line)?);
                        } else if c.eat("sorted") || c.eat("ordered") {
                            self.need(
                                &mut c,
                                "by",
                                tr!(
                                    "Wonach soll ich sortieren? Hier fehlt `by`.",
                                    "What should I sort by? `by` is missing here."
                                ),
                                "sorted by server.name",
                            )?;
                            sort = Some(self.expr(&mut c)?);
                            desc = c.eat("descending") || c.eat("reversed");
                        } else {
                            break;
                        }
                    }
                    self.end(&c)?;
                    need_block(line, colon)?;
                    let children = self.nodes(&line.children, false)?;
                    out.push(Node::Each { var, list, filter, sort, desc, children, span });
                }
                "if" => {
                    c.bump();
                    let cond = self.condition(&mut c, line)?;
                    self.end(&c)?;
                    need_block(line, colon)?;
                    let then = self.nodes(&line.children, false)?;
                    let otherwise = self.otherwise_nodes(lines, i)?;
                    out.push(Node::If { cond, then, otherwise });
                }
                "otherwise" | "else" => {
                    return Err(Error::new(
                        tr!(
                            "`otherwise` steht hier ohne passendes `if` davor.",
                            "`otherwise` has no matching `if` before it."
                        ),
                        tok.start,
                        tok.end,
                    )
                    .help(tr!(
                        "`otherwise:` muss direkt unter dem `if`-Block stehen – gleich weit eingerückt wie das `if`.",
                        "`otherwise:` must come right after the `if` block – indented exactly like the `if`."
                    )));
                }
                "title" if matches!(c.peek_at(1), Some(Token { tok: Tok::Word(w), .. }) if w.eq_ignore_ascii_case("is")) =>
                {
                    return Err(Error::new(
                        tr!(
                            "`title is …` geht nur direkt in einer `show card:`.",
                            "`title is …` only works directly inside a `show card:`."
                        ),
                        tok.start,
                        tok.end,
                    )
                    .help(tr!("Für eine Überschrift: `show heading \"…\"`", "For a heading: `show heading \"…\"`")));
                }
                a if ACTIONS.contains(&a) || OPEN_ACTIONS.contains(&a) => {
                    return Err(Error::new(tr!("`{word}` geht nur als Reaktion auf einen Klick.", "`{word}` only works as a reaction to a click."), tok.start, tok.end)
                        .label(tr!("hier ist kein `when` drumherum", "there is no `when` around this"))
                        .help(tr!("Pack es in einen `when`-Block:\n\n    show button \"…\"\n    when button is clicked:\n        {word} …", "Put it inside a `when` block:\n\n    show button \"…\"\n    when button is clicked:\n        {word} …")));
                }
                _ => {
                    let known: Vec<&str> = STATEMENTS.iter().chain(OPEN_STATEMENTS).copied().collect();
                    return Err(self.unknown(&c, word, tok, &known, STATEMENTS_NICE));
                }
            }
        }
        Ok(())
    }

    fn otherwise_nodes(&mut self, lines: &[Line], i: &mut usize) -> R<Vec<Node>> {
        let Some(next) = lines.get(*i + 1) else { return Ok(vec![]) };
        let (mut c, colon) = split(next);
        if !(c.is("otherwise") || c.is("else")) {
            return Ok(vec![]);
        }
        *i += 1;
        c.bump();
        if c.eat("if") {
            let cond = self.condition(&mut c, next)?;
            self.end(&c)?;
            need_block(next, colon)?;
            let then = self.nodes(&next.children, false)?;
            let otherwise = self.otherwise_nodes(lines, i)?;
            return Ok(vec![Node::If { cond, then, otherwise }]);
        }
        self.end(&c)?;
        need_block(next, colon)?;
        self.nodes(&next.children, false)
    }

    /// `api "weather" is "https://…?q={city}" [with key from env "KEY" [as header "X-Key" | as query "appid"]]`
    fn api(&mut self, c: &mut Cur) -> R<()> {
        let example =
            "api \"weather\" is \"https://api.example.com/weather?q={city}\" with key from env \"WEATHER_KEY\"";
        let (s, _) = c.pos();
        let name = self.plain_str(c, tr!("Wie soll die API heißen?", "What should the API be called?"), example)?;
        let span = (s, c.prev_end());
        if !c.eat("is") && !c.eat("at") {
            let (s, e) = c.pos();
            return Err(Error::new(
                tr!(
                    "Unter welcher Adresse? Hier fehlt `is \"https://…\"`.",
                    "At which address? `is \"https://…\"` is missing here."
                ),
                s,
                e,
            )
            .help(tr!("z.B. `{example}`", "e.g. `{example}`")));
        }
        let (us, _) = c.pos();
        let url = self.plain_str(c, tr!("Wie lautet die Adresse?", "What is the address?"), example)?;
        let url_span = (us, c.prev_end());
        let params = match crate::apis::template_params(&url) {
            Ok(p) => p,
            Err(e) => {
                use crate::apis::TemplateError as T;
                let msg = match e {
                    T::NoScheme => tr!(
                        "Die Adresse muss mit https:// oder http:// beginnen.",
                        "The address must start with https:// or http://."
                    ),
                    T::Whitespace => {
                        tr!("Die Adresse darf keine Leerzeichen enthalten.", "The address must not contain spaces.")
                    }
                    T::PlaceholderInHost => tr!(
                        "Der Server-Teil der Adresse muss fest sein – Platzhalter erst danach.",
                        "The host part of the address must be fixed – placeholders only after it."
                    ),
                    T::BadPlaceholder => tr!(
                        "Platzhalter in der Adresse sind Namen wie `{{id}}` oder `{{city}}`.",
                        "Placeholders in the address are names like `{{id}}` or `{{city}}`."
                    ),
                    T::Unclosed => tr!("Hier fehlt eine schließende `}}`.", "A closing `}}` is missing here."),
                };
                return Err(Error::new(msg, url_span.0, url_span.1).help(tr!(
                    "z.B. `\"https://api.example.com/todos/{{id}}\"`. So kann niemand die Anfrage auf einen anderen Server umlenken.",
                    "e.g. `\"https://api.example.com/todos/{{id}}\"`. That way nobody can redirect the request to another server."
                )));
            }
        };
        let key = if c.eat("with") {
            self.need(c, "key", tr!("Nach `with` erwarte ich `key`.", "After `with` I expect `key`."), example)?;
            self.need(
                c,
                "from",
                tr!(
                    "Woher kommt der Schlüssel? Hier fehlt `from env`.",
                    "Where does the key come from? `from env` is missing here."
                ),
                example,
            )?;
            self.need(
                c,
                "env",
                tr!(
                    "Woher kommt der Schlüssel? Hier fehlt `env`.",
                    "Where does the key come from? `env` is missing here."
                ),
                example,
            )?;
            let (es, _) = c.pos();
            let env = self.plain_str(
                c,
                tr!("Wie heißt die Umgebungsvariable?", "What is the environment variable called?"),
                example,
            )?;
            if env.is_empty() || !env.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
                return Err(Error::new(
                    tr!(
                        "`{env}` ist kein gültiger Name für eine Umgebungsvariable.",
                        "`{env}` is not a valid environment variable name."
                    ),
                    es,
                    c.prev_end(),
                )
                .help(tr!("z.B. `WEATHER_KEY`", "e.g. `WEATHER_KEY`")));
            }
            let place = if c.eat("as") {
                if c.eat("header") {
                    let h = self.plain_str(c, tr!("Welcher Header?", "Which header?"), "as header \"X-Api-Key\"")?;
                    if h.is_empty() || !h.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
                        let (s, e) = (es, c.prev_end());
                        return Err(Error::new(
                            tr!("`{h}` ist kein gültiger Header-Name.", "`{h}` is not a valid header name."),
                            s,
                            e,
                        ));
                    }
                    KeyPlace::Header(h)
                } else if c.eat("query") {
                    let q = self.plain_str(c, tr!("Welcher Parameter?", "Which parameter?"), "as query \"appid\"")?;
                    KeyPlace::Query(q)
                } else {
                    let (s, e) = c.pos();
                    return Err(Error::new(
                        tr!("Wo soll der Schlüssel hin?", "Where should the key go?"),
                        s,
                        e,
                    )
                    .help(tr!(
                        "`as header \"X-Api-Key\"` oder `as query \"appid\"` – ohne Angabe: `Authorization: Bearer …`",
                        "`as header \"X-Api-Key\"` or `as query \"appid\"` – by default: `Authorization: Bearer …`"
                    )));
                }
            } else {
                KeyPlace::Bearer
            };
            Some(ApiKey { env, place })
        } else {
            None
        };
        self.end(c)?;
        if self.apis.iter().any(|a| a.name == name) {
            return Err(Error::new(
                tr!("Eine API \"{name}\" gibt es schon.", "An API \"{name}\" already exists."),
                span.0,
                span.1,
            ));
        }
        self.apis.push(Api { name, params, url, key, methods: Vec::new(), span });
        Ok(())
    }

    /// Ziel einer Seite: `"Start"` oder `"Server/{site.name}"` (dann wird es beim Klick berechnet).
    fn page_target(&mut self, c: &mut Cur, example: &str) -> R<(String, Option<Expr>)> {
        let Some(Token { tok: Tok::Str { a, b }, .. }) = c.peek() else {
            let (s, e) = c.pos();
            return Err(Error::new(tr!("Zu welcher Seite?", "Which page?"), s, e)
                .label(tr!("hier erwarte ich einen Text in Anführungszeichen", "I expect a text in quotes here"))
                .help(tr!("z.B. `{example}`", "e.g. `{example}`")));
        };
        let (a, b) = (*a, *b);
        c.bump();
        let raw = self.plain(a, b);
        let text = self.text(a, b)?;
        let dynamic = matches!(&text, Expr::Text { parts } if parts.iter().any(|p| matches!(p, Part::Expr { .. })));
        Ok((raw, dynamic.then_some(text)))
    }

    /// Ein einzelner Wert ohne Verknüpfungen (für `where name is …`).
    fn atom_value(&mut self, c: &mut Cur) -> R<Expr> {
        self.expr(c)
    }

    /// Wohin `add` einfügt: `to meals` (hinten), `to the front of meals` oder `to meals before item 2`.
    fn add_place(&mut self, c: &mut Cur) -> R<(Target, bool, Option<Expr>)> {
        let front = c.is("the") && (c.word_at(1, "front") || c.word_at(1, "start") || c.word_at(1, "beginning"));
        if front {
            c.bump();
            c.bump();
            self.need(
                c,
                "of",
                tr!("Vor welcher Liste? Hier fehlt `of`.", "The front of which list? `of` is missing here."),
                "add \"Soup\" to the front of meals",
            )?;
        }
        let target = self.target(c)?;
        let before = if !front && c.eat("before") {
            self.need(
                c,
                "item",
                tr!("Vor welchem Eintrag? Hier fehlt `item`.", "Before which entry? `item` is missing here."),
                "add \"Soup\" to meals before item 2",
            )?;
            Some(self.atom(c)?)
        } else {
            None
        };
        Ok((target, front, before))
    }

    /// `…, keeping the last 100` – wie viele Einträge eine Liste höchstens behält.
    fn keeping(&mut self, c: &mut Cur) -> R<Option<u32>> {
        let comma = c.eat_sym(",");
        if !c.eat("keeping") {
            if comma {
                let (s, e) = c.pos();
                return Err(Error::new(
                    tr!(
                        "Nach dem Komma erwarte ich `keeping the last …`.",
                        "After the comma I expect `keeping the last …`."
                    ),
                    s,
                    e,
                ));
            }
            return Ok(None);
        }
        c.eat("only");
        c.eat("the");
        self.need(
            c,
            "last",
            tr!("Hier fehlt `last`.", "`last` is missing here."),
            "add all checks to history, keeping the last 300",
        )?;
        let (s, _) = c.pos();
        match self.expr(c)? {
            Expr::Num { v } if (1.0..=100_000.0).contains(&v) && v.fract() == 0.0 => {
                c.eat("entries");
                c.eat("items");
                Ok(Some(v as u32))
            }
            _ => Err(Error::new(
                tr!(
                    "Hier erwarte ich eine ganze Zahl zwischen 1 und 100000.",
                    "I expect a whole number between 1 and 100000 here."
                ),
                s,
                c.prev_end(),
            )),
        }
    }

    /// Felder eines Eintrags als eingerückter Block: `text is new_todo` / `done is false`
    fn record_fields(&mut self, line: &Line) -> R<Vec<Field>> {
        let mut fields: Vec<Field> = Vec::new();
        for ch in &line.children {
            let (mut cc, ccolon) = split(ch);
            let (s, _) = cc.pos();
            let name = self.name(
                &mut cc,
                tr!("Welches Feld soll der Eintrag haben?", "Which field should the entry have?"),
                "done is false",
            )?;
            if fields.iter().any(|f| f.name == name) {
                return Err(Error::new(
                    tr!("Das Feld `{name}` gibt es hier schon.", "The field `{name}` already exists here."),
                    s,
                    cc.prev_end(),
                ));
            }
            if !(cc.eat("is") || cc.eat("as")) {
                let (s, e) = cc.pos();
                return Err(Error::new(tr!("Hier fehlt `is`.", "`is` is missing here."), s, e)
                    .label(tr!("hier fehlt `is …`", "`is …` is missing here"))
                    .help(tr!(
                        "Jede Zeile hier hat die Form `feld is wert`, z.B. `{name} is false`",
                        "Every line here looks like `field is value`, e.g. `{name} is false`"
                    )));
            }
            let e = self.expr(&mut cc)?;
            self.end(&cc)?;
            no_block(ccolon)?;
            fields.push(Field { name, e });
        }
        Ok(fields)
    }

    /// `send x to "…"`, `update x at api "…"`, `delete x at api "…"` – samt `and remember answer as y`.
    fn request(&mut self, c: &mut Cur, kw: &str, start: usize) -> R<Action> {
        let method = match kw {
            "send" => "POST",
            "update" => "PUT",
            _ => "DELETE",
        };
        let joiner = if kw == "send" { "to" } else { "at" };
        let value = if c.is("at") || c.is("to") { None } else { Some(self.expr(c)?) };
        if kw == "delete" && c.is("from") {
            let (s, e) = c.pos();
            return Err(Error::new(
                tr!(
                    "Aus Listen entfernst du mit `remove`, nicht mit `delete`.",
                    "To take something out of a list, use `remove`, not `delete`."
                ),
                start,
                e.max(s),
            )
            .help(tr!(
                "`remove todo from todos` – `delete` ist für APIs: `delete todo at api \"todo\"`",
                "`remove todo from todos` – `delete` is for APIs: `delete todo at api \"todo\"`"
            )));
        }
        if !(c.eat(joiner) || c.eat(if joiner == "to" { "at" } else { "to" })) {
            let (s, e) = c.pos();
            return Err(Error::new(
                tr!("Wohin? Hier fehlt `{joiner}`.", "Where to? `{joiner}` is missing here."),
                s,
                e,
            )
            .label(tr!("hier fehlt `{joiner} …`", "`{joiner} …` is missing here"))
            .help(tr!(
                "z.B. `{kw} todo {joiner} api \"todos\"` oder `{kw} todo {joiner} \"/data/todos.json\"`",
                "e.g. `{kw} todo {joiner} api \"todos\"` or `{kw} todo {joiner} \"/data/todos.json\"`"
            )));
        }
        let (url, api) = if c.eat("api") {
            let name = self.plain_str(
                c,
                tr!("Welche API? Den Namen in Anführungszeichen.", "Which API? Its name in quotes."),
                "send todo to api \"todos\"",
            )?;
            (None, Some(name))
        } else {
            (Some(self.expr(c)?), None)
        };
        let answer = if c.eat("and") {
            self.need(
                c,
                "remember",
                tr!("Nach `and` erwarte ich `remember answer as …`.", "After `and` I expect `remember answer as …`."),
                "send todo to api \"todos\" and remember answer as created",
            )?;
            c.eat("the");
            if !(c.eat("answer") || c.eat("response")) {
                let (s, e) = c.pos();
                return Err(Error::new(tr!("Hier fehlt `answer`.", "`answer` is missing here."), s, e)
                    .help(tr!("z.B. `… and remember answer as created`", "e.g. `… and remember answer as created`")));
            }
            self.need(
                c,
                "as",
                tr!(
                    "Wie soll die Antwort heißen? Hier fehlt `as`.",
                    "What should the answer be called? `as` is missing here."
                ),
                "and remember answer as created",
            )?;
            Some(self.name(
                c,
                tr!("Wie soll die Antwort heißen?", "What should the answer be called?"),
                "and remember answer as created",
            )?)
        } else {
            None
        };
        Ok(Action::Request { method: method.into(), value, url, api, answer, span: (start, c.prev_end()) })
    }

    fn make(&mut self, c: &mut Cur, line: &Line, colon: Option<&Token>) -> R<()> {
        let (s, _) = c.pos();
        let name = self.name(
            c,
            tr!("Wie soll der Baustein heißen?", "What should the component be called?"),
            "make status with server:",
        )?;
        let span = (s, c.prev_end());
        if SHOW_KINDS.contains(&name.to_lowercase().as_str()) {
            return Err(Error::new(
                tr!(
                    "`{name}` ist schon ein eingebauter Baustein – nimm einen anderen Namen.",
                    "`{name}` is already a built-in element – pick another name."
                ),
                span.0,
                span.1,
            ));
        }
        if self.components.iter().any(|k| k.name == name) {
            return Err(Error::new(
                tr!("Den Baustein `{name}` gibt es schon.", "The component `{name}` already exists."),
                span.0,
                span.1,
            )
            .help(tr!("Jeder Baustein braucht einen eigenen Namen.", "Every component needs its own name.")));
        }
        let param = if c.eat("with") {
            Some(self.name(
                c,
                tr!(
                    "Wie soll der Wert heißen, den der Baustein bekommt?",
                    "What should the value passed to the component be called?"
                ),
                "make status with server:",
            )?)
        } else {
            None
        };
        self.end(c)?;
        need_block(line, colon)?;
        let body = self.nodes(&line.children, false)?;
        self.components.push(Component { name, param, body, span });
        Ok(())
    }

    fn every(&mut self, c: &mut Cur, line: &Line, colon: Option<&Token>) -> R<()> {
        let (s, _) = c.pos();
        let n = match c.peek() {
            Some(Token { tok: Tok::Num(n), .. }) => {
                c.bump();
                *n
            }
            _ => 1.0,
        };
        let Some(Token { tok: Tok::Word(unit), start, end }) = c.peek() else {
            let (s, e) = c.pos();
            return Err(Error::new(tr!("Wie oft?", "How often?"), s, e)
                .label(tr!("hier fehlt die Zeiteinheit", "the time unit is missing here"))
                .help(tr!(
                    "z.B. `every 30 seconds:`, `every minute:` oder `every 2 hours:`",
                    "e.g. `every 30 seconds:`, `every minute:` or `every 2 hours:`"
                )));
        };
        let factor = match unit.to_lowercase().as_str() {
            "second" | "seconds" => 1_000.0,
            "minute" | "minutes" => 60_000.0,
            "hour" | "hours" => 3_600_000.0,
            de => {
                let en = match de {
                    "sekunde" | "sekunden" => Some("seconds"),
                    "minuten" => Some("minutes"),
                    "stunde" | "stunden" => Some("hours"),
                    _ => None,
                };
                let e = Error::new(
                    tr!("Die Zeiteinheit `{unit}` kenne ich nicht.", "I don't know the time unit `{unit}`."),
                    *start,
                    *end,
                )
                .help(tr!("Möglich sind: seconds, minutes, hours", "Possible: seconds, minutes, hours"));
                return Err(match en {
                    Some(en) => e.label(format!("→ {en}")),
                    None => e,
                });
            }
        };
        c.bump();
        let ms = n * factor;
        if ms < 1_000.0 {
            return Err(Error::new(
                tr!("Öfter als einmal pro Sekunde geht nicht.", "More often than once per second isn't possible."),
                s,
                c.prev_end(),
            )
            .help(tr!("z.B. `every second:` oder `every 5 seconds:`", "e.g. `every second:` or `every 5 seconds:`")));
        }
        self.end(c)?;
        need_block(line, colon)?;
        let actions = self.actions(&line.children)?;
        self.timers.push(Timer { ms: ms as u64, actions });
        Ok(())
    }

    fn remember(&mut self, c: &mut Cur, keep: bool) -> R<()> {
        let verb = if keep { "keep" } else { "remember" };
        let (s, _) = c.pos();
        let name = self.name(
            c,
            tr!("Was soll ich mir merken? Hier fehlt ein Name.", "What should I remember? A name is missing here."),
            &format!("{verb} count as 0"),
        )?;
        let span = (s, c.prev_end());
        let st = if c.eat("as") || c.eat("is") {
            if c.done() {
                let (s, e) = c.pos();
                return Err(Error::new(tr!("Was ist `{name}` am Anfang?", "What is `{name}` at the start?"), s, e)
                    .label(tr!("hier fehlt ein Wert", "a value is missing here"))
                    .help(tr!(
                        "z.B. `{verb} {name} as 0`, `as \"\"`, `as false`, `as empty list` oder `as \"a\", \"b\"`",
                        "e.g. `{verb} {name} as 0`, `as \"\"`, `as false`, `as empty list` or `as \"a\", \"b\"`"
                    )));
            }
            let first = self.expr(c)?;
            // Mehrere Werte mit Komma ergeben eine Liste: `remember meals as "Veggie", "Fish"`
            let init = if c.eat_sym(",") {
                let mut items = vec![first];
                loop {
                    if c.done() {
                        let (s, e) = c.pos();
                        return Err(Error::new(
                            tr!("Nach dem Komma fehlt noch ein Eintrag.", "An entry is missing after the comma."),
                            s,
                            e,
                        )
                        .help(tr!(
                            "z.B. `{verb} {name} as \"Veggie\", \"Fish\", \"Surprise me\"`",
                            "e.g. `{verb} {name} as \"Veggie\", \"Fish\", \"Surprise me\"`"
                        )));
                    }
                    items.push(self.expr(c)?);
                    if !c.eat_sym(",") {
                        break;
                    }
                }
                Expr::Items { items }
            } else {
                first
            };
            State { name, init, fetch: None, fetch_url: None, fetch_api: None, keep, span }
        } else if c.eat("from") {
            if keep {
                return Err(Error::new(
                    tr!("`keep` und `from` gehen nicht zusammen.", "`keep` and `from` don't go together."),
                    span.0,
                    span.1,
                )
                .help(tr!(
                    "Geladene Daten werden ohnehin jedes Mal frisch geholt: `remember {name} from \"…\"`",
                    "Loaded data is fetched fresh every time anyway: `remember {name} from \"…\"`"
                )));
            }
            if c.eat("api") {
                let api = self.plain_str(
                    c,
                    tr!("Welche API? Den Namen in Anführungszeichen.", "Which API? Its name in quotes."),
                    "remember weather from api \"weather\"",
                )?;
                State {
                    name,
                    init: Expr::List,
                    fetch: Some(format!("api \"{api}\"")),
                    fetch_url: None,
                    fetch_api: Some(api),
                    keep: false,
                    span,
                }
            } else {
                let Some(Token { tok: Tok::Str { a, b }, .. }) = c.peek() else {
                    let (s, e) = c.pos();
                    return Err(Error::new(tr!("Von wo soll ich es laden?", "Where should I load it from?"), s, e)
                        .label(tr!(
                            "hier erwarte ich einen Text in Anführungszeichen",
                            "I expect a text in quotes here"
                        ))
                        .help(tr!(
                            "z.B. `remember servers from \"servers.json\"` oder `remember weather from api \"weather\"`",
                            "e.g. `remember servers from \"servers.json\"` or `remember weather from api \"weather\"`"
                        )));
                };
                let (a, b) = (*a, *b);
                c.bump();
                // Mit Platzhaltern (`…?q={city}`) wird die Adresse im Browser berechnet und bei Änderung neu geladen.
                let text = self.text(a, b)?;
                let dynamic =
                    matches!(&text, Expr::Text { parts } if parts.iter().any(|p| matches!(p, Part::Expr { .. })));
                State {
                    name,
                    init: Expr::List,
                    fetch: Some(self.plain(a, b)),
                    fetch_url: dynamic.then_some(text),
                    fetch_api: None,
                    keep: false,
                    span,
                }
            }
        } else if c.sym("=") {
            let (s, e) = c.pos();
            return Err(Error::new(
                tr!("In Dicto schreibst du `as` statt `=`.", "In Dicto you write `as` instead of `=`."),
                s,
                e,
            )
            .label("→ as")
            .help(tr!("z.B. `{verb} {name} as 0`", "e.g. `{verb} {name} as 0`")));
        } else {
            let (s, e) = c.pos();
            return Err(Error::new(
                tr!("Was soll ich mir als `{name}` merken?", "What should I remember as `{name}`?"),
                s,
                e,
            )
            .label(tr!("hier fehlt `as …`", "`as …` is missing here"))
            .help(tr!(
                "z.B. `{verb} {name} as 0`, `{verb} {name} as \"\"` oder `{verb} {name} as empty list`",
                "e.g. `{verb} {name} as 0`, `{verb} {name} as \"\"` or `{verb} {name} as empty list`"
            )));
        };
        self.end(c)?;
        self.state.push(st);
        Ok(())
    }

    fn show(&mut self, c: &mut Cur, line: &Line, colon: Option<&Token>) -> R<Node> {
        if c.done() {
            return Err(Error::new(tr!("Was soll ich anzeigen?", "What should I show?"), line.start, line.end)
                .label(tr!("hier fehlt etwas", "something is missing here"))
                .help(tr!(
                    "z.B. `show \"Hallo\"` oder `show heading \"Willkommen\"`",
                    "e.g. `show \"Hello\"` or `show heading \"Welcome\"`"
                )));
        }
        // Eigener Baustein? `show status with server`
        if let Some(word) = c.word()
            && let Some((name, param)) = self.comp_names.iter().find(|(n, _)| n == word).cloned()
        {
            let t = c.bump().unwrap();
            let arg = if c.eat("with") { Some(self.expr(c)?) } else { None };
            match (&param, &arg) {
                (Some(p), None) => {
                    return Err(Error::new(
                        tr!("`{name}` braucht einen Wert für `{p}`.", "`{name}` needs a value for `{p}`."),
                        t.start,
                        t.end,
                    )
                    .label(tr!("hier fehlt `with …`", "`with …` is missing here"))
                    .help(tr!("z.B. `show {name} with …`", "e.g. `show {name} with …`")));
                }
                (None, Some(_)) => {
                    return Err(Error::new(
                        tr!("`{name}` nimmt keinen Wert entgegen.", "`{name}` doesn't take a value."),
                        t.start,
                        t.end,
                    )
                    .help(tr!(
                        "Entweder `show {name}` – oder den Baustein mit `make {name} with …:` anlegen.",
                        "Either `show {name}` – or create the component with `make {name} with …:`."
                    )));
                }
                _ => {}
            }
            self.end(c)?;
            no_block(colon)?;
            return Ok(Node::Use { name, arg, span: (t.start, t.end) });
        }
        let kind = c.word().map(|w| w.to_lowercase());
        match kind.as_deref() {
            Some("heading" | "headline" | "title") => {
                c.bump();
                let text = self.expr(c)?;
                let style = self.style(c)?;
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Heading { text, style })
            }
            Some("button") => {
                c.bump();
                let label = self.expr(c)?;
                let style = self.style(c)?;
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Button { label, style, on_click: Vec::new() })
            }
            Some(
                "input" | "field" | "textbox" | "textfield" | "textarea" | "date" | "email" | "choice" | "dropdown"
                | "select",
            ) => {
                let first = c.word().unwrap_or_default().to_lowercase();
                c.bump();
                let kind = match first.as_str() {
                    "textarea" => "area",
                    "date" => "date",
                    "email" => "email",
                    "choice" | "dropdown" | "select" => "choice",
                    _ => "text",
                };
                // `show date field called …`, `show email input called …`
                if kind != "text" {
                    let _ = c.eat("field") || c.eat("input");
                }
                self.field(c, colon, kind)
            }
            Some("checkbox") => {
                c.bump();
                let label = if c.is("called") || c.is("named") || c.is("for") {
                    Expr::Text { parts: vec![] }
                } else {
                    self.expr(c)?
                };
                let (bind, creates) = if c.eat("called") || c.eat("named") {
                    let (s, _) = c.pos();
                    let var = self.name(
                        c,
                        tr!("Wie soll die Checkbox heißen?", "What should the checkbox be called?"),
                        "show checkbox \"Dunkelmodus\" called dark_mode",
                    )?;
                    (Target { path: vec![var], span: (s, c.prev_end()) }, true)
                } else if c.eat("for") {
                    (self.target(c)?, false)
                } else {
                    let (s, e) = c.pos();
                    return Err(Error::new(tr!("Wo soll das Häkchen gespeichert werden?", "Where should the checkmark be stored?"), s, e)
                        .label(tr!("hier fehlt `called …` oder `for …`", "`called …` or `for …` is missing here"))
                        .help(tr!("Neu: `show checkbox \"Dunkelmodus\" called dark_mode`\nIn einer Liste: `show checkbox todo.text for todo.done`", "New: `show checkbox \"Dark mode\" called dark_mode`\nIn a list: `show checkbox todo.text for todo.done`")));
                };
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Checkbox { label, bind, creates })
            }
            Some("link") => {
                c.bump();
                let label = self.expr(c)?;
                if !c.eat("to") {
                    let (s, e) = c.pos();
                    return Err(Error::new(
                        tr!(
                            "Wohin soll der Link führen? Hier fehlt `to`.",
                            "Where should the link go? `to` is missing here."
                        ),
                        s,
                        e,
                    )
                    .help(tr!(
                        "z.B. `show link \"Zu Google\" to \"https://google.at\"`",
                        "e.g. `show link \"Docs\" to \"https://example.com\"`"
                    )));
                }
                let (ls, _) = c.pos();
                if c.eat("page") || c.eat("screen") {
                    let (name, to) = self.page_target(c, "show link \"Details\" to page \"Server/{site.name}\"")?;
                    let span = (ls, c.prev_end());
                    let style = self.style(c)?;
                    self.end(c)?;
                    no_block(colon)?;
                    let url = to.unwrap_or(Expr::Text { parts: vec![Part::Lit { v: name }] });
                    return Ok(Node::Link { label, url, page: true, span, style });
                }
                let url = self.expr(c)?;
                let span = (ls, c.prev_end());
                let style = self.style(c)?;
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Link { label, url, page: false, span, style })
            }
            Some("stat" | "metric" | "kpi") => {
                c.bump();
                let label = self.expr(c)?;
                self.need(
                    c,
                    "with",
                    tr!(
                        "Welcher Wert soll angezeigt werden? Hier fehlt `with`.",
                        "Which value should be shown? `with` is missing here."
                    ),
                    "show stat \"Online\" with online_count",
                )?;
                let value = self.expr(c)?;
                let style = self.style(c)?;
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Stat { label, value, style })
            }
            Some("badge" | "tag" | "pill") => {
                c.bump();
                let text = self.expr(c)?;
                let style = self.style(c)?;
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Badge { text, style })
            }
            Some("progress") => {
                c.bump();
                let value = self.expr(c)?;
                let max = if c.eat("of") { Some(self.expr(c)?) } else { None };
                let style = self.style(c)?;
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Progress { value, max, style })
            }
            Some("table") => {
                c.bump();
                let list = self.expr(c)?;
                self.need(
                    c,
                    "with",
                    tr!("Welche Spalten? Hier fehlt `with`.", "Which columns? `with` is missing here."),
                    "show table servers with name, host as \"Address\"",
                )?;
                let mut columns: Vec<Column> = Vec::new();
                loop {
                    let field = self.name(
                        c,
                        tr!("Welches Feld soll die Spalte zeigen?", "Which field should the column show?"),
                        "show table servers with name, host",
                    )?;
                    let label = if c.eat("as") {
                        self.plain_str(
                            c,
                            tr!("Wie soll die Spalte heißen?", "What should the column be called?"),
                            "host as \"Address\"",
                        )?
                    } else {
                        let pretty = field.replace('_', " ");
                        let mut chars = pretty.chars();
                        chars.next().map(|f| f.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
                    };
                    columns.push(Column { field, label });
                    if !(c.eat_sym(",") || c.eat("and")) {
                        break;
                    }
                }
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Table { list, columns })
            }
            Some("code") => {
                c.bump();
                let style = self.style(c)?;
                self.end(c)?;
                if colon.is_none() || line.children.is_empty() {
                    let (s, e) = c.pos();
                    return Err(Error::new(
                        tr!(
                            "Welcher Code? Schreib ihn eingerückt unter `show code:`.",
                            "Which code? Write it indented below `show code:`."
                        ),
                        s,
                        e,
                    )
                    .help(tr!(
                        "z.B.\n\n    show code:\n        cargo install dicto",
                        "e.g.\n\n    show code:\n        cargo install dicto"
                    )));
                }
                let text = line.children.iter().map(|l| &self.src[l.start..l.end]).collect::<Vec<_>>().join("\n");
                Ok(Node::Code { text, style })
            }
            Some("chart" | "bar" | "line" | "diagram" | "graph") => {
                let first = c.word().unwrap_or_default().to_lowercase();
                c.bump();
                let kind = if first == "bar" || first == "line" {
                    if !(c.eat("chart") || c.eat("diagram") || c.eat("graph")) {
                        let (s, e) = c.pos();
                        return Err(Error::new(
                            tr!("Nach `{first}` erwarte ich `chart`.", "After `{first}` I expect `chart`."),
                            s,
                            e,
                        )
                        .help(tr!(
                            "z.B. `show {first} chart todos with hours`",
                            "e.g. `show {first} chart todos with hours`"
                        )));
                    }
                    first
                } else {
                    "line".to_string()
                };
                let example = if kind == "bar" {
                    "show bar chart todos with hours by title"
                } else {
                    "show chart history with ms by name over checked"
                };
                let list = self.expr(c)?;
                let (mut only, mut only_not, mut only_is) = (None, false, None);
                if c.eat("where") {
                    only_not = c.eat("not");
                    only = Some(self.name(
                        c,
                        tr!("Welches Feld muss zutreffen?", "Which field has to be true?"),
                        "show chart history where online with ms",
                    )?);
                    if !only_not && c.eat("is") {
                        only_is = Some(self.atom_value(c)?);
                    }
                }
                self.need(
                    c,
                    "with",
                    tr!(
                        "Welcher Wert soll ins Diagramm? Hier fehlt `with`.",
                        "Which value should go into the chart? `with` is missing here."
                    ),
                    example,
                )?;
                let value =
                    self.name(c, tr!("Welches Feld enthält die Zahl?", "Which field holds the number?"), example)?;
                let mut by = None;
                let mut over = None;
                loop {
                    if c.eat("by") || c.eat("per") {
                        by = Some(self.name(
                            c,
                            tr!("Nach welchem Feld soll ich aufteilen?", "Which field should I split by?"),
                            example,
                        )?);
                    } else if c.eat("over") {
                        if kind == "bar" {
                            let (s, e) = c.pos();
                            return Err(Error::new(
                                tr!(
                                    "Balkendiagramme haben keine Zeitachse – nimm `by` für die Beschriftung.",
                                    "Bar charts have no time axis – use `by` for the labels."
                                ),
                                s,
                                e,
                            ));
                        }
                        over = Some(self.name(
                            c,
                            tr!(
                                "Welches Feld kommt auf die waagrechte Achse?",
                                "Which field goes on the horizontal axis?"
                            ),
                            example,
                        )?);
                    } else {
                        break;
                    }
                }
                let style = self.style(c)?;
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Chart { kind, list, only, only_not, only_is, value, by, over, style })
            }
            Some("grid" | "columns") => {
                c.bump();
                let style = self.style(c)?;
                self.end(c)?;
                need_block(line, colon)?;
                let children = self.nodes(&line.children, false)?;
                Ok(Node::Grid { children, style })
            }
            Some("image" | "picture") => {
                c.bump();
                let src = self.expr(c)?;
                let alt = if c.eat("described") {
                    if !c.eat("as") {
                        let (s, e) = c.pos();
                        return Err(Error::new(
                            tr!("Nach `described` fehlt `as`.", "`as` is missing after `described`."),
                            s,
                            e,
                        )
                        .help(tr!(
                            "z.B. `show image \"gilde.webp\" described as \"Unsere Gilde vor Sturmwind\"`",
                            "e.g. `show image \"guild.webp\" described as \"Our guild in front of Stormwind\"`"
                        )));
                    }
                    Some(self.expr(c)?)
                } else {
                    None
                };
                self.end(c)?;
                no_block(colon)?;
                Ok(Node::Image { src, alt })
            }
            // nur mit Text dahinter – `show details` allein zeigt weiter eine Variable namens `details`
            Some("details" | "question") if matches!(c.peek_at(1), Some(Token { tok: Tok::Str { .. }, .. })) => {
                c.bump();
                let summary = self.expr(c)?;
                let open = c.eat("open") || c.eat("opened");
                let style = self.style(c)?;
                self.end(c)?;
                need_block(line, colon)?;
                let children = self.nodes(&line.children, false)?;
                Ok(Node::Details { summary, open, children, style })
            }
            Some("card" | "box") => {
                c.bump();
                let mut title = if c.is_str() { Some(self.expr(c)?) } else { None };
                let style = self.style(c)?;
                self.end(c)?;
                need_block(line, colon)?;
                let mut rest = Vec::new();
                for ch in &line.children {
                    let (mut cc, ccolon) = split(ch);
                    let title_line = cc.is("title")
                        && matches!(cc.peek_at(1), Some(Token { tok: Tok::Word(w), .. }) if w.eq_ignore_ascii_case("is"));
                    if title_line {
                        cc.bump();
                        cc.bump();
                        title = Some(self.expr(&mut cc)?);
                        self.end(&cc)?;
                        no_block(ccolon)?;
                    } else {
                        rest.push(ch.clone());
                    }
                }
                let children = self.nodes(&rest, false)?;
                Ok(Node::Card { title, children, style })
            }
            Some("text") if matches!(c.peek_at(1), Some(Token { tok: Tok::Word(w), .. }) if w.eq_ignore_ascii_case("area") || w.eq_ignore_ascii_case("box")) =>
            {
                c.bump();
                c.bump();
                self.field(c, colon, "area")
            }
            Some("text") => {
                c.bump();
                self.para(c, colon)
            }
            // Vermutlich vertippt: `show buton "Hallo"`
            Some(w) if !RESERVED.contains(&w) && matches!(c.peek_at(1), Some(Token { tok: Tok::Str { .. }, .. })) => {
                let t = c.peek().unwrap();
                let orig = c.word().unwrap();
                Err(match suggest(w, SHOW_KINDS.iter().copied()) {
                    Some(s) => Error::new(tr!("`{orig}` kenne ich nicht. Meintest du `{s}`?", "I don't know `{orig}`. Did you mean `{s}`?"), t.start, t.end)
                        .label(tr!("meintest du `{s}`?", "did you mean `{s}`?")),
                    None => Error::new(tr!("Ich weiß nicht, was `{orig}` anzeigen soll.", "I don't know what `{orig}` should show."), t.start, t.end)
                        .help(tr!("Möglich sind: heading, button, input, checkbox, card, link, image – oder einfach ein Text: `show \"Hallo\"`", "Possible: heading, button, input, checkbox, card, link, image – or just a text: `show \"Hello\"`")),
                })
            }
            // Vermutlich ein vertippter Baustein: `show statsu with server`
            Some(w) if matches!(c.peek_at(1), Some(Token { tok: Tok::Word(n), .. }) if n.eq_ignore_ascii_case("with")) =>
            {
                let t = c.peek().unwrap();
                let orig = c.word().unwrap();
                let e = Error::new(
                    tr!("Einen Baustein `{orig}` kenne ich nicht.", "I don't know a component called `{orig}`."),
                    t.start,
                    t.end,
                );
                Err(match suggest(w, self.comp_names.iter().map(|(n, _)| n.as_str())) {
                    Some(s) => e.label(tr!("meintest du `{s}`?", "did you mean `{s}`?")),
                    None => e.help(tr!(
                        "Eigene Bausteine legst du so an:\n\n    make {orig} with wert:\n        show \"…\"",
                        "Create your own components like this:\n\n    make {orig} with value:\n        show \"…\""
                    )),
                })
            }
            _ => self.para(c, colon),
        }
    }

    fn para(&mut self, c: &mut Cur, colon: Option<&Token>) -> R<Node> {
        let text = self.expr(c)?;
        let style = self.style(c)?;
        self.end(c)?;
        no_block(colon)?;
        Ok(Node::Para { text, style })
    }

    /// Eingabefelder aller Art: `called name [from …] [with hint "…"] [required]`
    fn field(&mut self, c: &mut Cur, colon: Option<&Token>, kind: &str) -> R<Node> {
        let example = match kind {
            "area" => "show text area called note with hint \"Notiz\"",
            "date" => "show date called due",
            "email" => "show email called mail required",
            "choice" => "show choice called priority from \"low\", \"medium\", \"high\"",
            _ => "show input called name",
        };
        self.called(
            c,
            example,
            tr!("Danach steht die Eingabe in dieser Variable.", "The input then ends up in this variable."),
        )?;
        let (s, _) = c.pos();
        let var =
            self.name(c, tr!("Wie soll das Eingabefeld heißen?", "What should the input field be called?"), example)?;
        let span = (s, c.prev_end());
        let mut options = Vec::new();
        if kind == "choice" {
            if !c.eat("from") {
                let (s, e) = c.pos();
                return Err(Error::new(
                    tr!(
                        "Welche Möglichkeiten gibt es? Hier fehlt `from …`.",
                        "Which options are there? `from …` is missing here."
                    ),
                    s,
                    e,
                )
                .help(tr!(
                    "z.B. `{example}` oder `show choice called server from checks`",
                    "e.g. `{example}` or `show choice called server from checks`"
                )));
            }
            loop {
                options.push(self.expr(c)?);
                if !c.eat_sym(",") {
                    break;
                }
            }
        }
        let mut hint = None;
        let mut required = false;
        loop {
            if c.eat("with") {
                c.eat("the");
                if !(c.eat("hint") || c.eat("placeholder")) {
                    let (s, e) = c.pos();
                    return Err(Error::new(
                        tr!("Nach `with` erwarte ich `hint`.", "After `with` I expect `hint`."),
                        s,
                        e,
                    )
                    .help(tr!(
                        "z.B. `show input called {var} with hint \"Was ist zu tun?\"`",
                        "e.g. `show input called {var} with hint \"What needs doing?\"`"
                    )));
                }
                hint = Some(self.plain_str(
                    c,
                    tr!("Welcher Hinweis soll im leeren Feld stehen?", "What hint should the empty field show?"),
                    "with hint \"Dein Name\"",
                )?);
            } else if c.eat("required") || c.eat("mandatory") {
                required = true;
            } else {
                break;
            }
        }
        self.end(c)?;
        no_block(colon)?;
        Ok(Node::Input { var, hint, kind: kind.into(), options, required, span })
    }

    fn called(&self, c: &mut Cur, example: &str, explain: impl std::fmt::Display) -> R<()> {
        if c.eat("called") || c.eat("named") {
            return Ok(());
        }
        let (s, e) = c.pos();
        Err(Error::new(
            tr!("Wie soll das heißen? Hier fehlt `called …`.", "What should it be called? `called …` is missing here."),
            s,
            e,
        )
        .label(tr!("hier fehlt `called …`", "`called …` is missing here"))
        .help(tr!("z.B. `{example}`. {explain}", "e.g. `{example}`. {explain}")))
    }

    /// `in green`, `in red and bold`, `in gray, small`
    fn style(&self, c: &mut Cur) -> R<Vec<String>> {
        let mut out = if c.eat("in") { self.style_words(c)? } else { Vec::new() };
        // `as button` / `as "hero"` – eigene Klasse für Themes (`is-hero`)
        if c.eat("as") {
            let (s, e) = c.pos();
            let name = if c.eat("button") {
                "button".to_string()
            } else if c.is_str() {
                self.plain_str(c, tr!("Welcher Name?", "Which name?"), "as \"hero\"")?
            } else {
                return Err(Error::new(tr!("Als was soll das aussehen?", "What should it look like?"), s, e).help(tr!(
                    "`as button` (ein Link, der wie ein Knopf aussieht) oder ein eigener Name für dein Theme: `as \"hero\"`",
                    "`as button` (a link that looks like a button) or your own name for your theme: `as \"hero\"`"
                )));
            };
            let ok = !name.is_empty()
                && name.len() <= 40
                && name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
                && name.starts_with(|ch: char| ch.is_ascii_lowercase());
            if !ok {
                return Err(Error::new(
                    tr!(
                        "`{name}` geht nicht als Name – nur Kleinbuchstaben, Ziffern und `-`, z.B. `hero` oder `big-quote`.",
                        "`{name}` doesn't work as a name – only lowercase letters, digits and `-`, e.g. `hero` or `big-quote`."
                    ),
                    s,
                    c.prev_end(),
                ));
            }
            out.push(format!("x-{name}"));
        }
        Ok(out)
    }

    fn style_words(&self, c: &mut Cur) -> R<Vec<String>> {
        let help = tr!("Farben: {}\nStile: {}", "Colors: {}\nStyles: {}", COLORS.join(", "), STYLES.join(", "));
        let mut out = Vec::new();
        loop {
            let Some(Token { tok: Tok::Word(w), start, end }) = c.peek() else {
                let (s, e) = c.pos();
                return Err(Error::new(tr!("Welche Farbe oder welcher Stil?", "Which color or style?"), s, e)
                    .label(tr!("hier fehlt etwas", "something is missing here"))
                    .help(help));
            };
            c.bump();
            let l = w.to_lowercase();
            let l = if l == "grey" { "gray".to_string() } else { l };
            if COLORS.contains(&l.as_str()) || STYLES.contains(&l.as_str()) {
                out.push(l);
            } else if let Some((_, en)) = GERMAN_COLORS.iter().find(|(de, _)| *de == l) {
                return Err(Error::new(
                    tr!(
                        "Farben schreibst du in Dicto auf Englisch: `{en}` statt `{w}`.",
                        "Colors are written in English in Dicto: `{en}` instead of `{w}`."
                    ),
                    *start,
                    *end,
                )
                .label(format!("→ {en}")));
            } else {
                let mut e = Error::new(
                    tr!("`{w}` kenne ich nicht als Farbe oder Stil.", "I don't know `{w}` as a color or style."),
                    *start,
                    *end,
                )
                .help(help);
                if let Some(s) = suggest(&l, COLORS.iter().chain(STYLES).copied()) {
                    e = e.label(tr!("meintest du `{s}`?", "did you mean `{s}`?"));
                }
                return Err(e);
            }
            if !(c.eat("and") || c.eat_sym(",")) {
                return Ok(out);
            }
        }
    }

    fn when(&mut self, c: &mut Cur, line: &Line, colon: Option<&Token>, out: &mut [Node]) -> R<()> {
        c.eat("the");
        if !c.eat("button") {
            let (s, e) = c.pos();
            return Err(Error::new(
                tr!("Im Moment kann `when` nur auf Knöpfe reagieren.", "Right now `when` can only react to buttons."),
                s,
                e,
            )
            .help(tr!("z.B. `when button is clicked:`", "e.g. `when button is clicked:`")));
        }
        let label = match c.peek() {
            Some(Token { tok: Tok::Str { a, b }, .. }) => {
                c.bump();
                Some(self.plain(*a, *b))
            }
            _ => None,
        };
        let _ = c.eat("is") || c.eat("gets") || c.eat("got") || c.eat("was");
        if !(c.eat("clicked") || c.eat("pressed") || c.eat("tapped")) {
            let (s, e) = c.pos();
            let mut err = Error::new(tr!("Hier fehlt `clicked`.", "`clicked` is missing here."), s, e)
                .help(tr!("So geht's: `when button is clicked:`", "Here's how: `when button is clicked:`"));
            if let Some(w) = c.word()
                && let Some(sug) = suggest(w, ["clicked", "pressed"])
            {
                err = Error::new(
                    tr!("`{w}` kenne ich nicht. Meintest du `{sug}`?", "I don't know `{w}`. Did you mean `{sug}`?"),
                    s,
                    e,
                )
                .label(tr!("meintest du `{sug}`?", "did you mean `{sug}`?"));
            }
            return Err(err);
        }
        self.end(c)?;
        need_block(line, colon)?;
        let actions = self.actions(&line.children)?;

        let target = out.iter_mut().rev().find_map(|n| match n {
            Node::Button { label: l, on_click, .. }
                if label.as_deref().is_none_or(|want| literal(l).as_deref() == Some(want)) =>
            {
                Some(on_click)
            }
            _ => None,
        });
        match target {
            Some(on_click) => {
                on_click.extend(actions);
                Ok(())
            }
            None => Err(match label {
                Some(l) => Error::new(
                    tr!(
                        "Ich finde keinen Knopf \"{l}\" über dieser Zeile.",
                        "I can't find a button \"{l}\" above this line."
                    ),
                    line.start,
                    line.end,
                )
                .help(tr!(
                    "`when` muss im selben Block unter dem passenden `show button \"{l}\"` stehen.",
                    "`when` must be in the same block, below the matching `show button \"{l}\"`."
                )),
                None => Error::new(
                    tr!(
                        "Auf welchen Knopf bezieht sich das? Darüber steht kein `show button`.",
                        "Which button does this belong to? There is no `show button` above."
                    ),
                    line.start,
                    line.end,
                )
                .help(tr!(
                    "Schreib zuerst `show button \"…\"` und direkt darunter `when button is clicked:`",
                    "First write `show button \"…\"` and right below it `when button is clicked:`"
                )),
            }),
        }
    }

    // ─────────── Aktionen (innerhalb von `when`) ───────────

    fn actions(&mut self, lines: &[Line]) -> R<Vec<Action>> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let line = &lines[i];
            let (mut c, colon) = split(line);
            let Some(word) = c.word() else {
                let t = c.peek().unwrap_or(&line.tokens[0]);
                return Err(Error::new(
                    tr!("Eine Zeile sollte mit einem Befehl anfangen.", "A line should start with a command."),
                    t.start,
                    t.end,
                )
                .help(tr!("Möglich sind hier: {ACTIONS_NICE}", "Possible here: {ACTIONS_NICE}")));
            };
            let tok = c.peek().unwrap();
            let kw = word.to_lowercase();

            let action = match kw.as_str() {
                // Eintrag mit Feldern:
                //   add to todos:
                //       text is new_todo
                //       done is false
                "add" if matches!(c.peek_at(1), Some(Token { tok: Tok::Word(w), .. }) if w.eq_ignore_ascii_case("to")) =>
                {
                    c.bump();
                    c.bump();
                    let (target, front, before) = self.add_place(&mut c)?;
                    let keep = self.keeping(&mut c)?;
                    self.end(&c)?;
                    need_block(line, colon)?;
                    let fields = self.record_fields(line)?;
                    out.push(Action::Add { value: Expr::Record { fields }, target, all: false, keep, front, before });
                    i += 1;
                    continue;
                }
                "add" => {
                    c.bump();
                    // `add all checks to history` – jeden Eintrag einzeln
                    let all = matches!(c.peek(), Some(Token { tok: Tok::Word(w), .. }) if w.eq_ignore_ascii_case("all"))
                        && !matches!(c.peek_at(1), Some(Token { tok: Tok::Word(w), .. }) if w.eq_ignore_ascii_case("to"));
                    if all {
                        c.bump();
                    }
                    let value = self.expr(&mut c)?;
                    self.need(
                        &mut c,
                        "to",
                        tr!(
                            "Wohin soll ich es hinzufügen? Hier fehlt `to`.",
                            "Where should I add it? `to` is missing here."
                        ),
                        "add new_todo to todos",
                    )?;
                    let (target, front, before) = self.add_place(&mut c)?;
                    let keep = self.keeping(&mut c)?;
                    Action::Add { value, target, all, keep, front, before }
                }
                // `remove all "Fish" from meals` / `remove all todos where done`
                "remove" if c.word_at(1, "all") && !c.word_at(2, "from") => {
                    c.bump();
                    c.bump();
                    let value = self.expr(&mut c)?;
                    if c.eat("where") {
                        let Expr::Var { path, span } = value else {
                            let (s, e) = c.pos();
                            return Err(Error::new(
                                tr!(
                                    "Vor `where` erwarte ich den Namen einer Liste.",
                                    "Before `where` I expect the name of a list."
                                ),
                                s,
                                e,
                            )
                            .help(tr!("z.B. `remove all todos where done`", "e.g. `remove all todos where done`")));
                        };
                        let neg = c.eat("not");
                        let field = self.name(
                            &mut c,
                            tr!("Welche Einträge soll ich entfernen?", "Which entries should I remove?"),
                            "remove all todos where done",
                        )?;
                        let is = if !neg && c.eat("is") { Some(self.expr(&mut c)?) } else { None };
                        Action::RemoveWhere { target: Target { path, span }, field, neg, is }
                    } else {
                        self.need(
                            &mut c,
                            "from",
                            tr!(
                                "Woraus soll ich es entfernen? Hier fehlt `from` oder `where`.",
                                "Where should I remove it from? `from` or `where` is missing here."
                            ),
                            "remove all \"Fish\" from meals",
                        )?;
                        Action::RemoveAll { value, target: self.target(&mut c)? }
                    }
                }
                // `remove the first from meals`, `remove the last item from meals`, `remove item 2 from meals`
                "remove"
                    if {
                        let o = if c.word_at(1, "the") { 2 } else { 1 };
                        (c.word_at(o, "first") || c.word_at(o, "last"))
                            && (c.word_at(o + 1, "from") || (c.word_at(o + 1, "item") && c.word_at(o + 2, "from")))
                            || c.item_follows(1, "from")
                    } =>
                {
                    c.bump();
                    c.eat("the");
                    let which = c.word().unwrap_or_default().to_lowercase();
                    c.bump();
                    let index = if which == "item" { Some(self.atom(&mut c)?) } else { None };
                    c.eat("item");
                    self.need(
                        &mut c,
                        "from",
                        tr!("Aus welcher Liste? Hier fehlt `from`.", "From which list? `from` is missing here."),
                        "remove item 2 from meals",
                    )?;
                    Action::RemoveAt { which, index, target: self.target(&mut c)? }
                }
                "remove" => {
                    c.bump();
                    let value = self.expr(&mut c)?;
                    self.need(
                        &mut c,
                        "from",
                        tr!(
                            "Woraus soll ich es entfernen? Hier fehlt `from`.",
                            "Where should I remove it from? `from` is missing here."
                        ),
                        "remove todo from todos",
                    )?;
                    let target = self.target(&mut c)?;
                    Action::Remove { value, target }
                }
                "clear" => {
                    c.bump();
                    Action::Clear { target: self.target(&mut c)? }
                }
                // `set item 2 of meals to "Soup"`
                "set" if c.item_follows(1, "of") => {
                    c.bump();
                    c.bump();
                    let index = self.atom(&mut c)?;
                    self.need(
                        &mut c,
                        "of",
                        tr!("Von welcher Liste? Hier fehlt `of`.", "Of which list? `of` is missing here."),
                        "set item 2 of meals to \"Soup\"",
                    )?;
                    let target = self.target(&mut c)?;
                    self.need(
                        &mut c,
                        "to",
                        tr!(
                            "Worauf soll ich es setzen? Hier fehlt `to`.",
                            "What should I set it to? `to` is missing here."
                        ),
                        "set item 2 of meals to \"Soup\"",
                    )?;
                    let value = self.expr(&mut c)?;
                    Action::SetAt { index, target, value }
                }
                "sort" => {
                    c.bump();
                    let target = self.target(&mut c)?;
                    let by = if c.eat("by") {
                        Some(self.name(
                            &mut c,
                            tr!("Nach welchem Feld soll ich sortieren?", "Which field should I sort by?"),
                            "sort todos by text",
                        )?)
                    } else {
                        None
                    };
                    let desc = c.eat("descending") || c.eat("reversed");
                    Action::Sort { target, by, desc }
                }
                "reverse" => {
                    c.bump();
                    Action::Reverse { target: self.target(&mut c)? }
                }
                "shuffle" => {
                    c.bump();
                    Action::Shuffle { target: self.target(&mut c)? }
                }
                "set" => {
                    c.bump();
                    let target = self.target(&mut c)?;
                    if c.sym("=") {
                        let (s, e) = c.pos();
                        return Err(Error::new(
                            tr!("In Dicto schreibst du `to` statt `=`.", "In Dicto you write `to` instead of `=`."),
                            s,
                            e,
                        )
                        .label("→ to")
                        .help(tr!(
                            "z.B. `set {} to 5`",
                            "e.g. `set {} to 5`",
                            target.path.join(".")
                        )));
                    }
                    self.need(
                        &mut c,
                        "to",
                        tr!(
                            "Worauf soll ich es setzen? Hier fehlt `to`.",
                            "What should I set it to? `to` is missing here."
                        ),
                        "set count to 0",
                    )?;
                    let value = self.expr(&mut c)?;
                    Action::Set { target, value }
                }
                "increase" | "decrease" => {
                    c.bump();
                    let target = self.target(&mut c)?;
                    let by = if c.eat("by") { self.expr(&mut c)? } else { Expr::Num { v: 1.0 } };
                    if kw == "increase" { Action::Increase { target, by } } else { Action::Decrease { target, by } }
                }
                "toggle" => {
                    c.bump();
                    Action::Toggle { target: self.target(&mut c)? }
                }
                "reload" => {
                    c.bump();
                    Action::Reload { target: self.target(&mut c)? }
                }
                "send" | "update" | "delete" => {
                    let (s0, _) = c.pos();
                    c.bump();
                    let mut action = self.request(&mut c, &kw, s0)?;
                    // Blockform: `send to api "posts":` mit `feld is wert` darunter.
                    if colon.is_some() {
                        self.end(&c)?;
                        if let Action::Request { value: value @ None, .. } = &mut action {
                            *value = Some(Expr::Record { fields: self.record_fields(line)? });
                        } else {
                            no_block(colon)?;
                        }
                        out.push(action);
                        i += 1;
                        continue;
                    }
                    action
                }
                "notify" => {
                    c.bump();
                    let text = self.expr(&mut c)?;
                    let style = self.style(&mut c)?;
                    Action::Notify { text, style }
                }
                "confirm" => {
                    c.bump();
                    let text = self.expr(&mut c)?;
                    Action::Confirm { text }
                }
                "copy" => {
                    c.bump();
                    if c.done() {
                        let (s, e) = c.pos();
                        return Err(Error::new(tr!("Was soll ich kopieren?", "What should I copy?"), s, e).help(tr!(
                            "z.B. `copy \"Novus Orbis\"` oder `copy name`",
                            "e.g. `copy \"Novus Orbis\"` or `copy name`"
                        )));
                    }
                    let value = self.expr(&mut c)?;
                    // `copy name to clipboard` liest sich auch gut
                    if c.eat("to") {
                        c.eat("the");
                        self.need(
                            &mut c,
                            "clipboard",
                            tr!("Nach `to` erwarte ich `clipboard`.", "After `to` I expect `clipboard`."),
                            "copy name to clipboard",
                        )?;
                    }
                    Action::Copy { value }
                }
                "go" => {
                    c.bump();
                    if c.eat("back") {
                        Action::Back
                    } else {
                        self.need(
                            &mut c,
                            "to",
                            tr!("Wohin? Hier fehlt `to`.", "Where to? `to` is missing here."),
                            "go to \"Start\"",
                        )?;
                        let (s, _) = c.pos();
                        c.eat("page");
                        let (screen, to) = self.page_target(&mut c, "go to \"Start\"")?;
                        Action::Go { screen, to, span: (s, c.prev_end()) }
                    }
                }
                "if" => {
                    c.bump();
                    let cond = self.condition(&mut c, line)?;
                    self.end(&c)?;
                    need_block(line, colon)?;
                    let then = self.actions(&line.children)?;
                    let otherwise = self.otherwise_actions(lines, &mut i)?;
                    out.push(Action::If { cond, then, otherwise });
                    i += 1;
                    continue;
                }
                "otherwise" | "else" => {
                    return Err(Error::new(
                        tr!(
                            "`otherwise` steht hier ohne passendes `if` davor.",
                            "`otherwise` has no matching `if` before it."
                        ),
                        tok.start,
                        tok.end,
                    )
                    .help(tr!(
                        "`otherwise:` muss direkt unter dem `if`-Block stehen – gleich weit eingerückt.",
                        "`otherwise:` must come right after the `if` block – indented the same."
                    )));
                }
                s if STATEMENTS.contains(&s) => {
                    return Err(Error::new(tr!("Innerhalb von `when` geht `{word}` nicht.", "`{word}` doesn't work inside `when`."), tok.start, tok.end)
                        .label(tr!("hier wird nur etwas verändert", "only changes happen here"))
                        .help(tr!("Hier sind nur Änderungen möglich: {ACTIONS_NICE}.\nWas angezeigt wird, aktualisiert sich danach automatisch.", "Only changes are possible here: {ACTIONS_NICE}.\nWhat is shown updates automatically afterwards.")));
                }
                _ => {
                    let known: Vec<&str> = ACTIONS.iter().chain(OPEN_ACTIONS).copied().collect();
                    return Err(self.unknown(&c, word, tok, &known, ACTIONS_NICE));
                }
            };
            self.end(&c)?;
            no_block(colon)?;
            out.push(action);
            i += 1;
        }
        Ok(out)
    }

    fn otherwise_actions(&mut self, lines: &[Line], i: &mut usize) -> R<Vec<Action>> {
        let Some(next) = lines.get(*i + 1) else { return Ok(vec![]) };
        let (mut c, colon) = split(next);
        if !(c.is("otherwise") || c.is("else")) {
            return Ok(vec![]);
        }
        *i += 1;
        c.bump();
        if c.eat("if") {
            let cond = self.condition(&mut c, next)?;
            self.end(&c)?;
            need_block(next, colon)?;
            let then = self.actions(&next.children)?;
            let otherwise = self.otherwise_actions(lines, i)?;
            return Ok(vec![Action::If { cond, then, otherwise }]);
        }
        self.end(&c)?;
        need_block(next, colon)?;
        self.actions(&next.children)
    }

    fn target(&self, c: &mut Cur) -> R<Target> {
        let (s, _) = c.pos();
        let first = self.name(
            c,
            tr!("Was soll ich verändern? Hier fehlt ein Name.", "What should I change? A name is missing here."),
            "increase count",
        )?;
        let mut path = vec![first];
        while c.eat_sym(".") {
            match c.peek() {
                Some(Token { tok: Tok::Word(w), .. }) => {
                    path.push(w.clone());
                    c.bump();
                }
                _ => {
                    let (s, e) = c.pos();
                    return Err(Error::new(
                        tr!("Nach dem Punkt erwarte ich einen Namen.", "After the dot I expect a name."),
                        s,
                        e,
                    )
                    .help(tr!("z.B. `todo.done`", "e.g. `todo.done`")));
                }
            }
        }
        Ok(Target { path, span: (s, c.prev_end()) })
    }

    // ─────────── Hilfsfunktionen ───────────

    fn need(&self, c: &mut Cur, kw: &str, msg: impl Into<String>, example: &str) -> R<()> {
        if c.eat(kw) {
            return Ok(());
        }
        let (s, e) = c.pos();
        Err(Error::new(msg, s, e)
            .label(tr!("hier fehlt `{kw}`", "`{kw}` is missing here"))
            .help(tr!("z.B. `{example}`", "e.g. `{example}`")))
    }

    fn name(&self, c: &mut Cur, question: impl Into<String>, example: &str) -> R<String> {
        let question: String = question.into();
        match c.peek() {
            Some(Token { tok: Tok::Word(w), start, end }) => {
                let l = w.to_lowercase();
                if RESERVED.contains(&l.as_str()) || STATEMENTS.contains(&l.as_str()) || ACTIONS.contains(&l.as_str()) {
                    return Err(Error::new(
                        tr!(
                            "`{w}` ist ein Dicto-Wort und kann nicht als Name verwendet werden.",
                            "`{w}` is a Dicto word and can't be used as a name."
                        ),
                        *start,
                        *end,
                    )
                    .help(tr!(
                        "Nimm einen anderen Namen, z.B. `my_list` oder `anzahl`.",
                        "Pick another name, e.g. `my_list` or `amount`."
                    )));
                }
                c.bump();
                Ok(w.clone())
            }
            Some(t) => Err(Error::new(question, t.start, t.end)
                .label(tr!("hier sollte ein Name stehen", "a name should be here"))
                .help(tr!("z.B. `{example}`", "e.g. `{example}`"))),
            None => {
                let (s, e) = c.pos();
                Err(Error::new(question, s, e)
                    .label(tr!("hier fehlt ein Name", "a name is missing here"))
                    .help(tr!("z.B. `{example}`", "e.g. `{example}`")))
            }
        }
    }

    fn plain_str(&self, c: &mut Cur, question: impl Into<String>, example: &str) -> R<String> {
        let question: String = question.into();
        match c.peek() {
            Some(Token { tok: Tok::Str { a, b }, .. }) => {
                c.bump();
                Ok(self.plain(*a, *b))
            }
            _ => {
                let (s, e) = c.pos();
                Err(Error::new(question, s, e)
                    .label(tr!("hier erwarte ich einen Text in Anführungszeichen", "I expect a text in quotes here"))
                    .help(tr!("z.B. `{example}`", "e.g. `{example}`")))
            }
        }
    }

    fn end(&self, c: &Cur) -> R<()> {
        let Some(t) = c.peek() else { return Ok(()) };
        if t.tok == Tok::Sym("=") {
            return Err(Error::new(
                tr!("Ein einzelnes `=` gibt es in Dicto nicht.", "There is no single `=` in Dicto."),
                t.start,
                t.end,
            )
            .help(tr!(
                "Merken: `remember x as 5` · Ändern: `set x to 5` · Vergleichen: `if x is 5`",
                "Remember: `remember x as 5` · Change: `set x to 5` · Compare: `if x is 5`"
            )));
        }
        let last = c.t.last().unwrap();
        Err(Error::new(
            tr!(
                "Mit dem Rest der Zeile kann ich nichts anfangen.",
                "I don't know what to do with the rest of this line."
            ),
            t.start,
            last.end,
        )
        .label(tr!("das ist zu viel oder steht an der falschen Stelle", "this is too much or in the wrong place")))
    }

    fn unknown(&self, c: &Cur, word: &str, t: &Token, allowed: &[&str], nice: &str) -> Error {
        let l = word.to_lowercase();
        if matches!(c.peek_at(1), Some(Token { tok: Tok::Sym("="), .. })) {
            return Error::new(
                tr!("Willst du dir `{word}` merken?", "Do you want to remember `{word}`?"),
                t.start,
                t.end,
            )
            .help(tr!(
                "In Dicto schreibst du `remember {word} as …` – und zum Ändern `set {word} to …`",
                "In Dicto you write `remember {word} as …` – and to change it `set {word} to …`"
            ));
        }
        if let Some((_, to)) = SYNONYMS.iter().find(|(from, _)| *from == l) {
            return Error::new(
                tr!(
                    "`{word}` gibt es in Dicto nicht – das heißt hier `{to}`.",
                    "`{word}` doesn't exist in Dicto – here it's called `{to}`."
                ),
                t.start,
                t.end,
            )
            .label(format!("→ {to}"));
        }
        if let Some(s) = suggest(&l, allowed.iter().copied()) {
            return Error::new(
                tr!(
                    "Den Befehl `{word}` kenne ich nicht. Meintest du `{s}`?",
                    "I don't know the command `{word}`. Did you mean `{s}`?"
                ),
                t.start,
                t.end,
            )
            .label(tr!("meintest du `{s}`?", "did you mean `{s}`?"));
        }
        Error::new(
            tr!("Ich weiß nicht, was `{word}` hier bedeuten soll.", "I don't know what `{word}` means here."),
            t.start,
            t.end,
        )
        .help(tr!(
            "Eine Zeile beginnt hier mit einem dieser Befehle: {nice}",
            "A line here starts with one of these commands: {nice}"
        ))
    }

    // ─────────── Ausdrücke ───────────

    fn condition(&self, c: &mut Cur, line: &Line) -> R<Expr> {
        if c.done() {
            return Err(Error::new(tr!("Was soll ich prüfen?", "What should I check?"), line.start, line.end)
                .label(tr!("hier fehlt eine Bedingung", "a condition is missing here"))
                .help(tr!(
                    "z.B. `if count is greater than 5:` oder `if todos is empty:`",
                    "e.g. `if count is greater than 5:` or `if todos is empty:`"
                )));
        }
        self.expr(c)
    }

    fn expr(&self, c: &mut Cur) -> R<Expr> {
        self.or(c)
    }

    fn or(&self, c: &mut Cur) -> R<Expr> {
        let mut l = self.and(c)?;
        while c.eat("or") {
            l = bin("or", l, self.and(c)?);
        }
        Ok(l)
    }

    fn and(&self, c: &mut Cur) -> R<Expr> {
        let mut l = self.not(c)?;
        while c.eat("and") {
            l = bin("and", l, self.not(c)?);
        }
        Ok(l)
    }

    fn not(&self, c: &mut Cur) -> R<Expr> {
        if c.eat("not") {
            return Ok(Expr::Not { e: Box::new(self.not(c)?) });
        }
        self.cmp(c)
    }

    fn cmp(&self, c: &mut Cur) -> R<Expr> {
        let l = self.sum(c)?;
        if c.eat("contains") || c.eat("includes") {
            return Ok(bin("contains", l, self.sum(c)?));
        }
        if c.eat("is") || c.eat("are") {
            let neg = c.eat("not");
            let e = if c.eat("greater") || c.eat("bigger") || c.eat("larger") || c.eat("more") {
                self.than(c)?;
                bin(">", l, self.sum(c)?)
            } else if c.eat("less") || c.eat("smaller") || c.eat("fewer") {
                self.than(c)?;
                bin("<", l, self.sum(c)?)
            } else if c.eat("above") || c.eat("over") {
                bin(">", l, self.sum(c)?)
            } else if c.eat("below") || c.eat("under") {
                bin("<", l, self.sum(c)?)
            } else if c.is("at")
                && matches!(c.peek_at(1), Some(Token { tok: Tok::Word(w), .. }) if w == "least" || w == "most")
            {
                c.bump();
                let op = if c.eat("least") {
                    ">="
                } else {
                    c.bump();
                    "<="
                };
                bin(op, l, self.sum(c)?)
            } else if c.eat("empty") {
                Expr::Empty { e: Box::new(l) }
            } else if c.done() {
                let (s, e) = c.pos();
                return Err(Error::new(tr!("Nach `is` fehlt etwas.", "Something is missing after `is`."), s, e)
                    .label(tr!("womit soll ich vergleichen?", "what should I compare with?"))
                    .help(tr!(
                        "z.B. `is 5`, `is empty`, `is greater than 3` oder `is online`",
                        "e.g. `is 5`, `is empty`, `is greater than 3` or `is online`"
                    )));
            } else if let Some((word, start, end)) = self.adjective(c) {
                c.bump();
                Expr::IsWord { e: Box::new(l), word, span: (start, end) }
            } else {
                bin("==", l, self.sum(c)?)
            };
            return Ok(if neg { Expr::Not { e: Box::new(e) } } else { e });
        }
        for op in [">=", "<=", "==", "!=", ">", "<"] {
            if c.eat_sym(op) {
                return Ok(bin(op, l, self.sum(c)?));
            }
        }
        Ok(l)
    }

    /// `server is online` – ein einzelnes Wort nach `is`, das eine Eigenschaft beschreibt.
    fn adjective(&self, c: &Cur) -> Option<(String, usize, usize)> {
        let Some(Token { tok: Tok::Word(w), start, end }) = c.peek() else { return None };
        let next_ok = match c.peek_at(1) {
            None => true,
            Some(Token { tok: Tok::Word(n), .. }) => RESERVED.contains(&n.to_lowercase().as_str()),
            Some(Token { tok: Tok::Sym(")" | ","), .. }) => true,
            _ => false,
        };
        (!RESERVED.contains(&w.to_lowercase().as_str()) && next_ok).then(|| (w.clone(), *start, *end))
    }

    fn than(&self, c: &mut Cur) -> R<()> {
        if c.eat("than") {
            return Ok(());
        }
        let (s, e) = c.pos();
        Err(Error::new(tr!("Hier fehlt `than`.", "`than` is missing here."), s, e)
            .label(tr!("hier fehlt `than`", "`than` is missing here"))
            .help(tr!("z.B. `if count is greater than 5:`", "e.g. `if count is greater than 5:`")))
    }

    fn sum(&self, c: &mut Cur) -> R<Expr> {
        let mut l = self.term(c)?;
        loop {
            if c.eat_sym("+") {
                l = bin("+", l, self.term(c)?);
            } else if c.eat_sym("-") {
                l = bin("-", l, self.term(c)?);
            } else {
                return Ok(l);
            }
        }
    }

    fn term(&self, c: &mut Cur) -> R<Expr> {
        let mut l = self.atom(c)?;
        loop {
            if c.eat_sym("*") {
                l = bin("*", l, self.atom(c)?);
            } else if c.eat_sym("/") {
                l = bin("/", l, self.atom(c)?);
            } else {
                return Ok(l);
            }
        }
    }

    fn atom(&self, c: &mut Cur) -> R<Expr> {
        c.eat("the");
        let Some(t) = c.peek() else {
            let (s, e) = c.pos();
            return Err(Error::new(tr!("Hier fehlt noch etwas.", "Something is still missing here."), s, e)
                .label(tr!("hier sollte ein Wert stehen", "a value should be here")));
        };
        match &t.tok {
            Tok::Str { a, b } => {
                c.bump();
                self.text(*a, *b)
            }
            Tok::Num(n) => {
                c.bump();
                Ok(Expr::Num { v: *n })
            }
            Tok::Sym("(") => {
                c.bump();
                let e = self.expr(c)?;
                if !c.eat_sym(")") {
                    let (s, e) = c.pos();
                    return Err(Error::new(
                        tr!("Hier fehlt eine schließende Klammer `)`.", "A closing bracket `)` is missing here."),
                        s,
                        e,
                    ));
                }
                Ok(e)
            }
            Tok::Sym("-") => {
                c.bump();
                Ok(bin("-", Expr::Num { v: 0.0 }, self.atom(c)?))
            }
            Tok::Sym(s) => Err(Error::new(
                tr!("`{s}` hab ich hier nicht erwartet.", "I didn't expect `{s}` here."),
                t.start,
                t.end,
            )),
            Tok::Word(w) => {
                let l = w.to_lowercase();
                let next_is = |kw: &str| matches!(c.peek_at(1), Some(Token { tok: Tok::Word(n), .. }) if n.eq_ignore_ascii_case(kw));
                match l.as_str() {
                    "true" | "yes" => {
                        c.bump();
                        Ok(Expr::Bool { v: true })
                    }
                    "false" | "no" => {
                        c.bump();
                        Ok(Expr::Bool { v: false })
                    }
                    "nothing" => {
                        c.bump();
                        Ok(Expr::Text { parts: vec![] })
                    }
                    "empty" if next_is("list") => {
                        c.bump();
                        c.bump();
                        Ok(Expr::List)
                    }
                    "current" if next_is("time") || next_is("date") => {
                        c.bump();
                        let what = c.word().unwrap_or("time").to_lowercase();
                        c.bump();
                        Ok(Expr::Now { what })
                    }
                    // `days until due`, `days since start`
                    "days" if next_is("until") || next_is("since") => {
                        c.bump();
                        let dir = c.word().unwrap_or("until").to_lowercase();
                        c.bump();
                        let e = Box::new(self.atom(c)?);
                        Ok(Expr::Days { dir, e })
                    }
                    // `first of meals`, `the last item of meals`
                    "first" | "last" if next_is("of") || (next_is("item") && c.word_at(2, "of")) => {
                        c.bump();
                        c.eat("item");
                        c.bump();
                        let e = Box::new(self.atom(c)?);
                        Ok(Expr::Pick { which: l, index: None, e })
                    }
                    // `item 2 of meals`
                    "item" if c.item_follows(0, "of") => {
                        c.bump();
                        let index = Box::new(self.atom(c)?);
                        self.need(
                            c,
                            "of",
                            tr!("Von welcher Liste? Hier fehlt `of`.", "Of which list? `of` is missing here."),
                            "item 2 of meals",
                        )?;
                        let e = Box::new(self.atom(c)?);
                        Ok(Expr::Pick { which: l, index: Some(index), e })
                    }
                    // `total of prices`, `total hours of projects`, `average ms of checks`
                    "total" | "sum" | "average" | "highest" | "lowest"
                        if next_is("of")
                            || matches!(c.peek_at(1), Some(Token { tok: Tok::Word(f), .. })
                                if !RESERVED.contains(&f.to_lowercase().as_str()))
                                && c.word_at(2, "of") =>
                    {
                        c.bump();
                        let field = if c.is("of") {
                            None
                        } else {
                            let f = c.word().unwrap_or_default().to_string();
                            c.bump();
                            Some(f)
                        };
                        c.bump();
                        let e = Box::new(self.atom(c)?);
                        let op = if l == "sum" { "total".to_string() } else { l };
                        Ok(Expr::Agg { op, field, e })
                    }
                    "number" | "count" if next_is("of") => {
                        c.bump();
                        c.bump();
                        let e = Box::new(self.atom(c)?);
                        if c.eat("where") {
                            let neg = c.eat("not");
                            let field = self.name(
                                c,
                                tr!("Welche Eigenschaft soll ich zählen?", "Which property should I count?"),
                                "number of todos where done",
                            )?;
                            return Ok(Expr::Count { e, field: Some(field), neg });
                        }
                        Ok(Expr::Count { e, field: None, neg: false })
                    }
                    _ if RESERVED.contains(&l.as_str()) => Err(Error::new(
                        tr!("`{w}` hab ich hier nicht erwartet.", "I didn't expect `{w}` here."),
                        t.start,
                        t.end,
                    )
                    .label(tr!("hier sollte ein Wert stehen", "a value should be here"))),
                    _ => {
                        c.bump();
                        let mut path = vec![w.clone()];
                        while c.sym(".") && matches!(c.peek_at(1), Some(Token { tok: Tok::Word(_), .. })) {
                            c.bump();
                            if let Some(Token { tok: Tok::Word(n), .. }) = c.bump() {
                                path.push(n.clone());
                            }
                        }
                        Ok(Expr::Var { path, span: (t.start, c.prev_end()) })
                    }
                }
            }
        }
    }

    /// Text mit Platzhaltern: "Hallo {name}, du hast {number of todos} Aufgaben."
    fn text(&self, a: usize, b: usize) -> R<Expr> {
        let raw = &self.src[a..b];
        let mut parts = Vec::new();
        let mut lit = String::new();
        let mut it = raw.char_indices().peekable();
        while let Some((i, ch)) = it.next() {
            match ch {
                '\\' => {
                    if let Some((_, n)) = it.next() {
                        lit.push(match n {
                            'n' => '\n',
                            't' => '\t',
                            o => o,
                        });
                    }
                }
                '{' if matches!(it.peek(), Some((_, '{'))) => {
                    it.next();
                    lit.push('{');
                }
                '}' if matches!(it.peek(), Some((_, '}'))) => {
                    it.next();
                    lit.push('}');
                }
                '{' => {
                    let open = a + i;
                    let mut close = None;
                    for (j, c2) in it.by_ref() {
                        if c2 == '}' {
                            close = Some(a + j);
                            break;
                        }
                    }
                    let Some(close) = close else {
                        return Err(Error::new(
                            tr!(
                                "Hier öffnest du `{{`, aber schließt es nie.",
                                "You open `{{` here, but never close it."
                            ),
                            open,
                            open + 1,
                        )
                        .help(tr!(
                            "Für ein echtes `{{` im Text schreib `{{{{`.",
                            "For a literal `{{` in the text, write `{{{{`."
                        )));
                    };
                    let toks = lex_range(self.src, open + 1, close)?;
                    if toks.is_empty() {
                        return Err(Error::new(
                            tr!("Leere `{{}}` – was soll hier stehen?", "Empty `{{}}` – what should go here?"),
                            open,
                            close + 1,
                        )
                        .help(tr!("z.B. \"Hallo {{name}}\"", "e.g. \"Hello {{name}}\"")));
                    }
                    if !lit.is_empty() {
                        parts.push(Part::Lit { v: std::mem::take(&mut lit) });
                    }
                    let mut c = Cur::new(&toks, close);
                    let e = self.expr(&mut c)?;
                    self.end(&c)?;
                    parts.push(Part::Expr { e });
                }
                _ => lit.push(ch),
            }
        }
        if !lit.is_empty() {
            parts.push(Part::Lit { v: lit });
        }
        Ok(Expr::Text { parts })
    }

    /// Text ohne Platzhalter (Seitentitel, Adressen, Hinweise).
    fn plain(&self, a: usize, b: usize) -> String {
        let mut out = String::new();
        let mut it = self.src[a..b].chars().peekable();
        while let Some(ch) = it.next() {
            match ch {
                '\\' => {
                    if let Some(n) = it.next() {
                        out.push(if n == 'n' { '\n' } else { n });
                    }
                }
                '{' | '}' if it.peek() == Some(&ch) => {
                    it.next();
                    out.push(ch);
                }
                _ => out.push(ch),
            }
        }
        out
    }
}
