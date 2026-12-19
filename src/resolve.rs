//! Zweiter Durchgang: prüft, ob alle Namen existieren und ob Änderungen zum Typ passen.

use std::collections::HashMap;

use crate::ast::*;
use crate::diag::{Error, suggest};

type R<T> = Result<T, Error>;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Num,
    Text,
    Bool,
    List,
    Fetch,
    Unknown,
}

/// Prüft das ganze Programm und sammelt dabei alle Fehler (nicht nur den ersten).
pub fn resolve(p: &mut Program) -> Result<(), Vec<Error>> {
    let mut errors = Vec::new();
    let mut kinds: HashMap<String, Kind> = HashMap::new();
    for s in &p.state {
        if kinds.contains_key(&s.name) {
            errors.push(
                Error::new(
                    tr!("`{}` merkst du dir schon weiter oben.", "You already remember `{}` further up.", s.name),
                    s.span.0,
                    s.span.1,
                )
                .help(tr!(
                    "Jeder Name darf nur einmal mit `remember` angelegt werden. Zum Ändern: `set … to …`",
                    "Each name can only be created once with `remember`. To change it: `set … to …`"
                )),
            );
            continue;
        }
        let kind = if s.fetch.is_some() {
            Kind::Fetch
        } else {
            match &s.init {
                Expr::Num { .. } => Kind::Num,
                Expr::Text { .. } => Kind::Text,
                Expr::Bool { .. } => Kind::Bool,
                Expr::List | Expr::Items { .. } => Kind::List,
                _ => Kind::Unknown,
            }
        };
        kinds.insert(s.name.clone(), kind);
    }

    // Eingabefelder und Checkboxen legen automatisch eine Variable an.
    let mut implicit = Vec::new();
    collect(&p.body, &mut implicit);
    for k in &p.components {
        collect(&k.body, &mut implicit);
    }
    for sc in &p.screens {
        collect(&sc.body, &mut implicit);
    }
    // `… and remember answer as x` legt `x` an – mehrfach dieselbe Antwort-Variable ist erlaubt.
    let mut answers: Vec<(String, Span)> = Vec::new();
    p.visit_actions(&mut |a| {
        if let Action::Request { answer: Some(n), span, .. } = a
            && !answers.iter().any(|(x, _)| x == n)
        {
            answers.push((n.clone(), *span));
        }
    });
    for (name, span) in answers {
        implicit.push((name, Kind::Fetch, span));
    }
    // Welche Methoden die App pro API wirklich benutzt – nur diese leitet der Server weiter.
    let mut used: Vec<(String, String)> = Vec::new();
    p.visit_actions(&mut |a| {
        if let Action::Request { api: Some(n), method, .. } = a {
            used.push((n.clone(), method.clone()));
        }
    });
    for s in &p.state {
        if let Some(n) = &s.fetch_api {
            used.push((n.clone(), "GET".into()));
        }
    }
    let api_names: Vec<String> = p.apis.iter().map(|a| a.name.clone()).collect();
    for (n, m) in used {
        if let Some(api) = p.apis.iter_mut().find(|a| a.name == n)
            && !api.methods.contains(&m)
        {
            api.methods.push(m);
        }
    }
    for s in &p.state {
        if let Some(n) = &s.fetch_api {
            match p.apis.iter().find(|a| &a.name == n) {
                None => errors.push(unknown_api(n, s.span, &api_names)),
                Some(api) => {
                    for param in &api.params {
                        if !kinds.contains_key(param) && !implicit.iter().any(|(x, _, _)| x == param) {
                            errors.push(
                                Error::new(
                                    tr!(
                                        "Die API \"{n}\" braucht `{param}` – so eine Variable gibt es nicht.",
                                        "The API \"{n}\" needs `{param}` – there is no such variable."
                                    ),
                                    s.span.0,
                                    s.span.1,
                                )
                                .help(tr!(
                                    "Beim Laden werden Platzhalter wie `{{{param}}}` aus gleichnamigen Variablen gefüllt, z.B. `remember {param} as \"…\"` oder `show input \"…\" as {param}`.",
                                    "When loading, placeholders like `{{{param}}}` are filled from variables of the same name, e.g. `remember {param} as \"…\"` or `show input \"…\" as {param}`."
                                )),
                            );
                        }
                    }
                }
            }
        }
    }
    for (name, kind, span) in implicit {
        if kinds.contains_key(&name) {
            errors.push(
                Error::new(
                    tr!("Den Namen `{name}` gibt es schon.", "The name `{name}` already exists."),
                    span.0,
                    span.1,
                )
                .help(tr!(
                    "Jedes Eingabefeld und jede Checkbox braucht einen eigenen Namen.",
                    "Every input field and checkbox needs its own name."
                )),
            );
            continue;
        }
        kinds.insert(name.clone(), kind);
        let init = if kind == Kind::Bool { Expr::Bool { v: false } } else { Expr::Text { parts: vec![] } };
        p.state.push(State { name, init, fetch: None, fetch_url: None, fetch_api: None, keep: false, span });
    }

    for k in &p.components {
        if kinds.contains_key(&k.name) {
            errors.push(
                Error::new(
                    tr!("`{}` ist schon der Name einer Variable.", "`{}` is already the name of a variable.", k.name),
                    k.span.0,
                    k.span.1,
                )
                .help(tr!(
                    "Bausteine und Variablen brauchen unterschiedliche Namen.",
                    "Components and variables need different names."
                )),
            );
        }
    }

    let screens = p.screens.iter().map(|s| s.name.clone()).collect();
    let mut anchors = Some(Vec::new());
    collect_anchors(&p.body, &mut anchors);
    for k in &p.components {
        collect_anchors(&k.body, &mut anchors);
    }
    for sc in &p.screens {
        collect_anchors(&sc.body, &mut anchors);
    }
    let mut r = Res { kinds, scopes: Vec::new(), screens, apis: p.apis.clone(), anchors };
    let mut check = |res: R<()>| {
        if let Err(e) = res {
            errors.push(e);
        }
    };
    for s in p.state.iter_mut() {
        check(r.expr(&mut s.init));
        if let Some(u) = s.fetch_url.as_mut() {
            check(r.expr(u));
        }
    }
    // Bausteine sehen nur ihren eigenen Wert und die globalen Variablen.
    for k in p.components.iter_mut() {
        r.scopes = k.param.iter().cloned().collect();
        for n in k.body.iter_mut() {
            check(r.nodes(std::slice::from_mut(n)));
        }
    }
    r.scopes.clear();
    for t in p.timers.iter_mut() {
        check(r.actions(&mut t.actions));
    }
    for n in p.body.iter_mut() {
        check(r.nodes(std::slice::from_mut(n)));
    }
    for sc in p.screens.iter_mut() {
        // Detailseiten: die Platzhalter (`Server/{name}`) sind auf der Seite als Variablen da.
        r.scopes = sc.params.clone();
        for n in sc.body.iter_mut() {
            check(r.nodes(std::slice::from_mut(n)));
        }
    }
    r.scopes.clear();
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

fn collect(nodes: &[Node], out: &mut Vec<(String, Kind, Span)>) {
    for n in nodes {
        match n {
            Node::Input { var, span, .. } => out.push((var.clone(), Kind::Text, *span)),
            Node::Checkbox { bind, creates: true, .. } => out.push((bind.path[0].clone(), Kind::Bool, bind.span)),
            Node::Card { children, .. }
            | Node::Details { children, .. }
            | Node::Each { children, .. }
            | Node::Grid { children, .. } => collect(children, out),
            Node::If { then, otherwise, .. } => {
                collect(then, out);
                collect(otherwise, out);
            }
            _ => {}
        }
    }
}

/// Sprungziele der Überschriften einsammeln. Steht eine Überschrift erst zur Laufzeit fest
/// (`show heading name`), lässt sich nichts prüfen → `None`.
fn collect_anchors(nodes: &[Node], out: &mut Option<Vec<String>>) {
    let add = |text: &Expr, out: &mut Option<Vec<String>>| match literal(text) {
        Some(t) => {
            if let Some(v) = out {
                v.push(crate::parser::anchor(&t));
            }
        }
        None => *out = None,
    };
    for n in nodes {
        match n {
            Node::Heading { text, .. } => add(text, out),
            Node::Card { title, children, .. } => {
                if let Some(t) = title {
                    add(t, out);
                }
                collect_anchors(children, out);
            }
            Node::Details { summary, children, .. } => {
                add(summary, out);
                collect_anchors(children, out);
            }
            Node::Each { children, .. } | Node::Grid { children, .. } => collect_anchors(children, out),
            Node::If { then, otherwise, .. } => {
                collect_anchors(then, out);
                collect_anchors(otherwise, out);
            }
            _ => {}
        }
    }
}

/// Der Text, wenn er ganz ohne `{…}` auskommt.
fn literal(e: &Expr) -> Option<String> {
    match e {
        Expr::Text { parts } => parts
            .iter()
            .map(|p| match p {
                Part::Lit { v } => Some(v.as_str()),
                Part::Expr { .. } => None,
            })
            .collect::<Option<String>>(),
        _ => None,
    }
}

/// Passt ein Ziel wie `Server/Web` oder `Server/{site.name}` zur Seite `Server/{name}`?
fn route_matches(pattern: &str, target: &str) -> bool {
    let p: Vec<&str> = pattern.split('/').map(str::trim).collect();
    let t: Vec<&str> = target.split('/').map(str::trim).collect();
    p.len() == t.len()
        && p.iter().zip(&t).all(|(a, b)| {
            (a.starts_with('{') && a.ends_with('}') && !b.is_empty())
                || b.contains('{')
                || a.to_lowercase() == b.to_lowercase()
        })
}

fn unknown_api(name: &str, span: Span, known: &[String]) -> Error {
    let e = Error::new(tr!("Eine API \"{name}\" gibt es nicht.", "There is no API \"{name}\"."), span.0, span.1);
    if known.is_empty() {
        return e.help(tr!(
            "APIs legst du ganz oben an:\n\n    api \"{name}\" is \"https://…\"",
            "Declare APIs at the very top:\n\n    api \"{name}\" is \"https://…\""
        ));
    }
    match suggest(name, known.iter().map(String::as_str)) {
        Some(s) => e.label(tr!("meintest du \"{s}\"?", "did you mean \"{s}\"?")),
        None => e.help(tr!("Vorhandene APIs: {}", "Existing APIs: {}", known.join(", "))),
    }
}

struct Res {
    apis: Vec<Api>,
    kinds: HashMap<String, Kind>,
    /// Namen aus `for each`, von außen nach innen.
    scopes: Vec<String>,
    /// Alle Seiten (`screen "…":`)
    screens: Vec<String>,
    /// Sprungziele aller Überschriften (`#ueber-uns`); `None`, wenn eine Überschrift erst zur Laufzeit feststeht.
    anchors: Option<Vec<String>>,
}

impl Res {
    fn known(&self, n: &str) -> bool {
        self.kinds.contains_key(n) || self.scopes.iter().any(|s| s == n)
    }

    fn unknown(&self, name: &str, span: Span) -> Error {
        let all = self.kinds.keys().map(String::as_str).chain(self.scopes.iter().map(String::as_str));
        let e = Error::new(tr!("`{name}` kenne ich nicht.", "I don't know `{name}`."), span.0, span.1);
        match suggest(name, all) {
            Some(s) => e.label(tr!("meintest du `{s}`?", "did you mean `{s}`?")),
            None => e.label(tr!("unbekannter Name", "unknown name")).help(tr!(
                "Merk es dir zuerst ganz oben, z.B. `remember {name} as …`",
                "Remember it at the top first, e.g. `remember {name} as …`"
            )),
        }
    }

    fn expr(&mut self, e: &mut Expr) -> R<()> {
        match e {
            Expr::Var { path, span } => {
                if !self.known(&path[0]) {
                    return Err(self.unknown(&path[0], *span));
                }
            }
            Expr::Text { parts } => {
                for p in parts {
                    if let Part::Expr { e } = p {
                        self.expr(e)?;
                    }
                }
            }
            Expr::Count { e, .. } | Expr::Not { e } | Expr::Empty { e } | Expr::Adj { e, .. } => self.expr(e)?,
            Expr::Bin { l, r, .. } => {
                self.expr(l)?;
                self.expr(r)?;
            }
            Expr::IsWord { .. } => {
                let Expr::IsWord { e: mut inner, word, span } = std::mem::replace(e, Expr::List) else {
                    unreachable!()
                };
                self.expr(&mut inner)?;
                // `servers is loading` – nur bei Daten, die mit `from` geladen werden.
                if word.eq_ignore_ascii_case("loading")
                    && let Expr::Var { path, .. } = inner.as_ref()
                    && path.len() == 1
                    && self.kinds.get(&path[0]) == Some(&Kind::Fetch)
                    && !self.scopes.contains(&path[0])
                {
                    *e = Expr::Loading { name: path[0].clone() };
                    return Ok(());
                }
                // `count is limit` mit bekanntem `limit` → Vergleich, sonst Eigenschaft (`server is online`).
                *e = if self.known(&word) {
                    Expr::Bin { op: "==".into(), l: inner, r: Box::new(Expr::Var { path: vec![word], span }) }
                } else {
                    Expr::Adj { e: inner, word }
                };
            }
            Expr::Record { fields } => {
                for f in fields {
                    self.expr(&mut f.e)?;
                }
            }
            Expr::Pick { index, e, .. } => {
                if let Some(i) = index {
                    self.expr(i)?;
                }
                self.expr(e)?;
            }
            Expr::Agg { e, .. } | Expr::Days { e, .. } => self.expr(e)?,
            Expr::Items { items } => {
                for e in items {
                    self.expr(e)?;
                }
            }
            Expr::Num { .. } | Expr::Bool { .. } | Expr::List | Expr::Loading { .. } | Expr::Now { .. } => {}
        }
        Ok(())
    }

    fn page_exists(&self, target: &str, span: Span) -> R<()> {
        if self.screens.iter().any(|p| route_matches(p, target)) {
            return Ok(());
        }
        let e =
            Error::new(tr!("Eine Seite \"{target}\" gibt es nicht.", "There is no page \"{target}\"."), span.0, span.1);
        Err(match suggest(target, self.screens.iter().map(String::as_str)) {
            Some(s) => e.label(tr!("meintest du \"{s}\"?", "did you mean \"{s}\"?")),
            None => e.help(tr!(
                "Vorhanden: {}",
                "Available: {}",
                self.screens.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ")
            )),
        })
    }

    /// `show link "Kontakt" to "#kontakt"`: gibt es eine Überschrift dazu?
    fn anchor_exists(&self, target: &str, span: Span) -> R<()> {
        let Some(id) = target.strip_prefix('#') else { return Ok(()) };
        // `#/seite` ist ein Seitenwechsel, `#` und `#top` führen nach oben
        if id.is_empty() || id.starts_with('/') || id.eq_ignore_ascii_case("top") {
            return Ok(());
        }
        let Some(anchors) = &self.anchors else { return Ok(()) };
        // gleiche Überschriften heißen `#faq`, `#faq-2`, …
        let base = match id.rsplit_once('-') {
            Some((b, n)) if !b.is_empty() && n.parse::<u32>().is_ok_and(|n| n > 1) => b,
            _ => id,
        };
        if anchors.iter().any(|a| a == id || a == base) {
            return Ok(());
        }
        let e = Error::new(
            tr!("Ein Sprungziel \"{target}\" gibt es nicht.", "There is no jump target \"{target}\"."),
            span.0,
            span.1,
        );
        let fix = crate::parser::anchor(id);
        Err(if !fix.is_empty() && fix != id && anchors.contains(&fix) {
            e.label(tr!("meintest du \"#{fix}\"?", "did you mean \"#{fix}\"?"))
        } else if let Some(s) = suggest(id, anchors.iter().map(String::as_str)) {
            e.label(tr!("meintest du \"#{s}\"?", "did you mean \"#{s}\"?"))
        } else {
            e.help(tr!(
                "Jede Überschrift ist ein Sprungziel: `show heading \"Über uns\"` → `#ueber-uns`.",
                "Every heading is a jump target: `show heading \"About us\"` → `#about-us`."
            ))
        })
    }

    fn nodes(&mut self, nodes: &mut [Node]) -> R<()> {
        for n in nodes {
            match n {
                Node::Heading { text, .. } | Node::Para { text, .. } => self.expr(text)?,
                Node::Code { .. } => {}
                Node::Button { label, on_click, .. } => {
                    self.expr(label)?;
                    self.actions(on_click)?;
                }
                Node::Input { options, .. } => {
                    for o in options {
                        self.expr(o)?;
                    }
                }
                Node::Checkbox { label, bind, creates } => {
                    self.expr(label)?;
                    if !*creates {
                        self.target(bind, "toggle")?;
                    }
                }
                Node::Stat { label, value, .. } => {
                    self.expr(label)?;
                    self.expr(value)?;
                }
                Node::Badge { text, .. } => self.expr(text)?,
                Node::Progress { value, max, .. } => {
                    self.expr(value)?;
                    if let Some(m) = max {
                        self.expr(m)?;
                    }
                }
                Node::Table { list, .. } => self.expr(list)?,
                Node::Chart { list, only_is, .. } => {
                    self.expr(list)?;
                    if let Some(e) = only_is {
                        self.expr(e)?;
                    }
                }
                Node::Grid { children, .. } => self.nodes(children)?,
                Node::Use { arg, .. } => {
                    if let Some(a) = arg {
                        self.expr(a)?;
                    }
                }
                Node::Link { label, url, page, span, .. } => {
                    if *page {
                        let target = match url {
                            Expr::Text { parts } => parts
                                .iter()
                                .map(|p| match p {
                                    Part::Lit { v } => v.clone(),
                                    Part::Expr { .. } => "{…}".into(),
                                })
                                .collect::<String>(),
                            _ => String::new(),
                        };
                        self.page_exists(&target, *span)?;
                    } else if let Some(target) = literal(url) {
                        self.anchor_exists(&target, *span)?;
                    }
                    self.expr(label)?;
                    self.expr(url)?;
                }
                Node::Image { src, alt } => {
                    self.expr(src)?;
                    if let Some(a) = alt {
                        self.expr(a)?;
                    }
                }
                Node::Card { title, children, .. } => {
                    if let Some(t) = title {
                        self.expr(t)?;
                    }
                    self.nodes(children)?;
                }
                Node::Details { summary, children, .. } => {
                    self.expr(summary)?;
                    self.nodes(children)?;
                }
                Node::Each { var, list, filter, sort, children, span, .. } => {
                    self.expr(list)?;
                    if self.known(var) {
                        return Err(Error::new(
                            tr!(
                                "`{var}` gibt es schon – nimm für `for each` einen anderen Namen.",
                                "`{var}` already exists – pick another name for `for each`."
                            ),
                            span.0,
                            span.1,
                        )
                        .help(tr!("z.B. `for each item in items:`", "e.g. `for each item in items:`")));
                    }
                    self.scopes.push(var.clone());
                    for e in [filter, sort].into_iter().flatten() {
                        self.expr(e)?;
                    }
                    self.nodes(children)?;
                    self.scopes.pop();
                }
                Node::If { cond, then, otherwise } => {
                    self.expr(cond)?;
                    self.nodes(then)?;
                    self.nodes(otherwise)?;
                }
            }
        }
        Ok(())
    }

    fn actions(&mut self, acts: &mut [Action]) -> R<()> {
        for a in acts {
            match a {
                Action::Add { value, target, before, .. } => {
                    self.expr(value)?;
                    if let Some(b) = before {
                        self.expr(b)?;
                    }
                    self.target(target, "add")?;
                }
                Action::RemoveAt { index, target, .. } => {
                    if let Some(i) = index {
                        self.expr(i)?;
                    }
                    self.target(target, "remove")?;
                }
                Action::RemoveAll { value, target } => {
                    self.expr(value)?;
                    self.target(target, "remove")?;
                }
                Action::RemoveWhere { target, is, .. } => {
                    if let Some(v) = is {
                        self.expr(v)?;
                    }
                    self.target(target, "remove")?;
                }
                Action::SetAt { index, target, value } => {
                    self.expr(index)?;
                    self.expr(value)?;
                    self.target(target, "set item")?;
                }
                Action::Sort { target, .. } => self.target(target, "sort")?,
                Action::Reverse { target } => self.target(target, "reverse")?,
                Action::Shuffle { target } => self.target(target, "shuffle")?,
                Action::Remove { value, target } => {
                    self.expr(value)?;
                    self.target(target, "remove")?;
                }
                Action::Set { target, value } => {
                    self.expr(value)?;
                    self.target(target, "set")?;
                }
                Action::Increase { target, by } | Action::Decrease { target, by } => {
                    self.expr(by)?;
                    self.target(target, "increase")?;
                }
                Action::Clear { target } => self.target(target, "clear")?,
                Action::Toggle { target } => self.target(target, "toggle")?,
                Action::Reload { target } => self.target(target, "reload")?,
                Action::Request { value, url, api, span, .. } => {
                    if let Some(v) = value {
                        self.expr(v)?;
                    }
                    if let Some(u) = url {
                        self.expr(u)?;
                    }
                    if let Some(n) = api {
                        let known: Vec<String> = self.apis.iter().map(|a| a.name.clone()).collect();
                        if !known.contains(n) {
                            return Err(unknown_api(n, *span, &known));
                        }
                    }
                }
                Action::Go { screen, span, to } => {
                    if let Some(t) = to {
                        self.expr(t)?;
                    }
                    if self.screens.is_empty() {
                        return Err(Error::new(
                            tr!(
                                "Es gibt noch keine Seiten, zu denen ich wechseln könnte.",
                                "There are no pages yet that I could switch to."
                            ),
                            span.0,
                            span.1,
                        )
                        .help(tr!(
                            "Seiten legst du so an:\n\n    screen \"Start\":\n        show \"…\"",
                            "Create pages like this:\n\n    screen \"Start\":\n        show \"…\""
                        )));
                    }
                    if !self.screens.iter().any(|p| route_matches(p, screen)) {
                        let e = Error::new(
                            tr!("Eine Seite \"{screen}\" gibt es nicht.", "There is no page \"{screen}\"."),
                            span.0,
                            span.1,
                        );
                        return Err(match suggest(screen, self.screens.iter().map(String::as_str)) {
                            Some(s) => e.label(tr!("meintest du \"{s}\"?", "did you mean \"{s}\"?")),
                            None => e.help(tr!(
                                "Vorhanden: {}",
                                "Available: {}",
                                self.screens.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ")
                            )),
                        });
                    }
                }
                Action::Back => {}
                Action::Notify { text, .. } | Action::Confirm { text } | Action::Copy { value: text } => {
                    self.expr(text)?
                }
                Action::If { cond, then, otherwise } => {
                    self.expr(cond)?;
                    self.actions(then)?;
                    self.actions(otherwise)?;
                }
            }
        }
        Ok(())
    }

    fn target(&self, t: &Target, verb: &str) -> R<()> {
        let name = &t.path[0];
        if !self.known(name) {
            return Err(self.unknown(name, t.span));
        }
        let from_loop = self.scopes.iter().any(|s| s == name);
        if t.path.len() > 1 {
            return Ok(());
        }
        if from_loop {
            return Err(Error::new(tr!("`{name}` kommt von außen (aus `for each` oder einem Baustein) und kann nicht direkt verändert werden.", "`{name}` comes from outside (from `for each` or a component) and can't be changed directly."), t.span.0, t.span.1)
                .help(tr!("Verändern kannst du alles, was du mit `remember` angelegt hast – oder einzelne Felder wie `{name}.done`.", "You can change everything you created with `remember` – or single fields like `{name}.done`.")));
        }
        let k = self.kinds[name];
        let bad = match verb {
            "add" | "remove" | "set item" | "sort" | "reverse" | "shuffle" => {
                !matches!(k, Kind::List | Kind::Fetch | Kind::Unknown)
            }
            "increase" => !matches!(k, Kind::Num | Kind::Unknown),
            "toggle" => !matches!(k, Kind::Bool | Kind::Unknown),
            "reload" => k != Kind::Fetch,
            _ => false,
        };
        if !bad {
            return Ok(());
        }
        let (msg, help) = match verb {
            "add" | "remove" | "set item" | "sort" | "reverse" | "shuffle" => (
                tr!(
                    "`{name}` ist keine Liste – `{verb}` geht nur bei Listen.",
                    "`{name}` is not a list – `{verb}` only works on lists."
                ),
                tr!(
                    "Leg es als Liste an: `remember {name} as empty list`",
                    "Create it as a list: `remember {name} as empty list`"
                ),
            ),
            "increase" => (
                tr!(
                    "`{name}` ist keine Zahl – `increase` und `decrease` gehen nur bei Zahlen.",
                    "`{name}` is not a number – `increase` and `decrease` only work on numbers."
                ),
                tr!("z.B. `remember {name} as 0`", "e.g. `remember {name} as 0`"),
            ),
            "toggle" => (
                tr!(
                    "`{name}` ist kein Ja/Nein-Wert – das geht nur bei true/false.",
                    "`{name}` is not a yes/no value – this only works with true/false."
                ),
                tr!("z.B. `remember {name} as false`", "e.g. `remember {name} as false`"),
            ),
            _ => (
                tr!(
                    "`{name}` wird nicht geladen – `reload` geht nur bei `remember … from \"…\"`.",
                    "`{name}` isn't loaded – `reload` only works with `remember … from \"…\"`."
                ),
                tr!("z.B. `remember {name} from \"daten.json\"`", "e.g. `remember {name} from \"data.json\"`"),
            ),
        };
        Err(Error::new(msg, t.span.0, t.span.1).help(help))
    }
}
