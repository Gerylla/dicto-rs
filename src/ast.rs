//! Der Syntaxbaum: so sieht ein Dicto-Programm aus, nachdem es gelesen wurde.
//! Er wird als JSON in die fertige Seite eingebettet und dort von der Runtime ausgeführt.

use serde::Serialize;

/// Bereich im Quelltext (Byte-Offsets) – nur für Fehlermeldungen.
pub type Span = (usize, usize);

#[derive(Debug, Serialize)]
pub struct Program {
    pub title: String,
    /// `language "de"` – Sprache der App (für `<html lang>` und eingebaute Texte).
    pub lang: Option<String>,
    /// `accent blue` – Akzentfarbe der App.
    pub accent: Option<String>,
    /// `navigation left` – Seiten-Navigation als Seitenleiste statt oben.
    pub nav_left: bool,
    /// `check "https://…" as "Name"` – Erreichbarkeits-Checks, die der Server ausführt.
    pub checks: Vec<Check>,
    /// `api "name" is "https://…" with key from env "KEY"` – Schnittstellen, die der Server aufruft.
    pub apis: Vec<Api>,
    /// `theme "site.css"` – eigenes Stylesheet; der Inhalt wird beim Übersetzen eingelesen
    #[serde(skip)]
    pub theme: Option<(String, Span)>,
    #[serde(skip)]
    pub theme_css: Option<String>,
    /// `icon "logo.svg"` – Bild für den Browser-Tab und die Seitenleiste
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip)]
    pub icon_span: Span,
    /// `description "…"` – Beschreibung für Suchmaschinen und Link-Vorschauen
    #[serde(skip)]
    pub description: Option<String>,
    pub state: Vec<State>,
    pub components: Vec<Component>,
    pub timers: Vec<Timer>,
    pub screens: Vec<Screen>,
    /// Inhalt, der auf jeder Seite erscheint (bzw. die ganze App, wenn es keine `screen`s gibt).
    pub body: Vec<Node>,
}

/// `check "https://example.com" as "Web"`
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub url: String,
    #[serde(skip)]
    pub span: Span,
}

/// `api "weather" is "https://api.example.com/weather?q={city}" with key from env "WEATHER_KEY"`
///
/// Im Browser landen nur Name und Platzhalter – Adresse und Schlüssel bleiben auf dem Server.
#[derive(Debug, Clone, Serialize)]
pub struct Api {
    pub name: String,
    /// Platzhalter der Vorlage, z.B. `["city"]`
    pub params: Vec<String>,
    #[serde(skip)]
    pub url: String,
    #[serde(skip)]
    pub key: Option<ApiKey>,
    /// Methoden, die die App wirklich benutzt – nur diese leitet der Server weiter.
    #[serde(skip)]
    pub methods: Vec<String>,
    #[serde(skip)]
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ApiKey {
    /// Name der Umgebungsvariable, aus der der Server den Schlüssel liest.
    pub env: String,
    pub place: KeyPlace,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KeyPlace {
    /// `Authorization: Bearer …` (Standard)
    Bearer,
    /// `as header "X-Api-Key"`
    Header(String),
    /// `as query "appid"`
    Query(String),
}

/// Eine eigene Seite: `screen "Server" with icon "🖥":`
#[derive(Debug, Serialize)]
pub struct Screen {
    pub name: String,
    /// Bei Detailseiten mit Platzhaltern, z.B. `server/{name}`
    pub slug: String,
    /// `screen "Server/{name}"` → `["name"]` – solche Seiten stehen nicht in der Navigation
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<String>,
    pub icon: Option<String>,
    pub body: Vec<Node>,
    #[serde(skip)]
    pub span: Span,
}

/// Etwas, das sich die App merkt (`remember …`, `keep …`, Eingabefelder, Checkboxen).
#[derive(Debug, Serialize)]
pub struct State {
    pub name: String,
    pub init: Expr,
    /// Gesetzt bei `remember x from "datei.json"` – die Adresse, wie sie im Code steht (für Meldungen).
    pub fetch: Option<String>,
    /// Adresse mit Platzhaltern (`"…?q={city}"`) – wird neu geladen, wenn sich die Werte ändern.
    pub fetch_url: Option<Expr>,
    /// `remember x from api "name"` – läuft über den Server.
    pub fetch_api: Option<String>,
    /// `keep …` – bleibt im Browser gespeichert.
    pub keep: bool,
    #[serde(skip)]
    pub span: Span,
}

/// Ein eigener Baustein: `make status with server:`
#[derive(Debug, Serialize)]
pub struct Component {
    pub name: String,
    pub param: Option<String>,
    pub body: Vec<Node>,
    #[serde(skip)]
    pub span: Span,
}

/// `every 30 seconds:`
#[derive(Debug, Serialize)]
pub struct Timer {
    pub ms: u64,
    pub actions: Vec<Action>,
}

/// Alles, was angezeigt wird.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Node {
    Heading {
        text: Expr,
        style: Vec<String>,
    },
    Para {
        text: Expr,
        style: Vec<String>,
    },
    Button {
        label: Expr,
        style: Vec<String>,
        on_click: Vec<Action>,
    },
    /// `show input called name`, `show text area called note`, `show date called due`,
    /// `show email called mail`, `show choice called prio from "low", "high"` – jeweils optional `required`
    Input {
        var: String,
        hint: Option<String>,
        /// "text", "area", "date", "email" oder "choice"
        kind: String,
        /// Auswahl: einzelne Werte oder eine Liste
        #[serde(skip_serializing_if = "Vec::is_empty")]
        options: Vec<Expr>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        required: bool,
        #[serde(skip)]
        span: Span,
    },
    /// `called x` legt `x` neu an, `for todo.done` hängt sich an ein bestehendes Feld.
    Checkbox {
        label: Expr,
        bind: Target,
        #[serde(skip)]
        creates: bool,
    },
    Link {
        label: Expr,
        url: Expr,
        /// `show link "Details" to page "Server/{site.name}"`
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        page: bool,
        /// `… as button`, `… as "ghost"`
        #[serde(skip_serializing_if = "Vec::is_empty")]
        style: Vec<String>,
        #[serde(skip)]
        span: Span,
    },
    Image {
        src: Expr,
        /// `… described as "Unsere Gilde vor Sturmwind"` – Text für Screenreader und Suchmaschinen
        #[serde(skip_serializing_if = "Option::is_none")]
        alt: Option<Expr>,
    },
    Card {
        title: Option<Expr>,
        children: Vec<Node>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        style: Vec<String>,
    },
    Each {
        var: String,
        list: Expr,
        filter: Option<Expr>,
        sort: Option<Expr>,
        desc: bool,
        children: Vec<Node>,
        #[serde(skip)]
        span: Span,
    },
    If {
        cond: Expr,
        then: Vec<Node>,
        otherwise: Vec<Node>,
    },
    /// `show stat "Online" with online_count`
    Stat {
        label: Expr,
        value: Expr,
        style: Vec<String>,
    },
    /// `show badge "neu" in green`
    Badge {
        text: Expr,
        style: Vec<String>,
    },
    /// `show progress cpu of 100 in red`
    Progress {
        value: Expr,
        max: Option<Expr>,
        style: Vec<String>,
    },
    /// `show table servers with name, host as "Adresse"`
    Table {
        list: Expr,
        columns: Vec<Column>,
    },
    /// `show chart history with ms by name over checked` / `show bar chart todos with hours by title`
    Chart {
        /// "line" oder "bar"
        kind: String,
        list: Expr,
        /// `where online` / `where not done` / `where name is server` – nur diese Einträge
        #[serde(skip_serializing_if = "Option::is_none")]
        only: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        only_is: Option<Expr>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        only_not: bool,
        /// Feld mit dem Zahlenwert
        value: String,
        /// Linie: ein Verlauf pro Wert dieses Feldes · Balken: Beschriftung
        by: Option<String>,
        /// Linie: Feld für die waagrechte Achse (z.B. ein Zeitpunkt)
        over: Option<String>,
        style: Vec<String>,
    },
    /// `show code:` – der eingerückte Text darunter, unverändert als Code-Block (mit Kopier-Knopf)
    Code {
        text: String,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        style: Vec<String>,
    },
    /// `show details "Frage?":` – aufklappbar (natives `<details>`), mit `open` von Anfang an offen
    Details {
        summary: Expr,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        open: bool,
        children: Vec<Node>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        style: Vec<String>,
    },
    /// `show grid:` – Inhalt in automatischen Spalten
    Grid {
        children: Vec<Node>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        style: Vec<String>,
    },
    /// Einen eigenen Baustein anzeigen: `show status with server`
    Use {
        name: String,
        arg: Option<Expr>,
        #[serde(skip)]
        span: Span,
    },
}

/// Eine Spalte von `show table`.
#[derive(Debug, Clone, Serialize)]
pub struct Column {
    pub field: String,
    pub label: String,
}

/// Alles, was als Reaktion auf einen Klick oder Timer passiert.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Action {
    Add {
        value: Expr,
        target: Target,
        /// `add all checks to history` – jeden Eintrag einer Liste einzeln hinzufügen
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        all: bool,
        /// `…, keeping the last 100` – ältere Einträge fallen weg
        #[serde(skip_serializing_if = "Option::is_none")]
        keep: Option<u32>,
        /// `add x to the front of list` – vorne statt hinten
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        front: bool,
        /// `add x to list before item 2` – an dieser Stelle (ab 1 gezählt)
        #[serde(skip_serializing_if = "Option::is_none")]
        before: Option<Expr>,
    },
    Remove {
        value: Expr,
        target: Target,
    },
    /// `remove item 2 from list`, `remove the first from list`, `remove the last from list`
    RemoveAt {
        /// "first", "last" oder "item"
        which: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        index: Option<Expr>,
        target: Target,
    },
    /// `remove all "Fish" from meals` – jeden gleichen Eintrag
    RemoveAll {
        value: Expr,
        target: Target,
    },
    /// `remove all todos where done` / `where not done` / `where room is "Kitchen"`
    RemoveWhere {
        target: Target,
        field: String,
        neg: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        is: Option<Expr>,
    },
    /// `set item 2 of meals to "Soup"`
    SetAt {
        index: Expr,
        target: Target,
        value: Expr,
    },
    /// `sort meals`, `sort todos by text descending`
    Sort {
        target: Target,
        #[serde(skip_serializing_if = "Option::is_none")]
        by: Option<String>,
        desc: bool,
    },
    /// `reverse meals`
    Reverse {
        target: Target,
    },
    /// `shuffle cards`
    Shuffle {
        target: Target,
    },
    Clear {
        target: Target,
    },
    Set {
        target: Target,
        value: Expr,
    },
    Increase {
        target: Target,
        by: Expr,
    },
    Decrease {
        target: Target,
        by: Expr,
    },
    Toggle {
        target: Target,
    },
    Reload {
        target: Target,
    },
    /// `send …` (POST), `update …` (PUT), `delete …` (DELETE) – an eine Adresse oder eine `api`.
    Request {
        method: String,
        value: Option<Expr>,
        url: Option<Expr>,
        api: Option<String>,
        /// `… and remember answer as result`
        answer: Option<String>,
        #[serde(skip)]
        span: Span,
    },
    /// `go to "Server"`
    Go {
        /// Ziel, wie es im Code steht – z.B. `Server/{site.name}`
        screen: String,
        /// Bei Platzhaltern: das Ziel als Text, der beim Klick berechnet wird
        #[serde(skip_serializing_if = "Option::is_none")]
        to: Option<Expr>,
        #[serde(skip)]
        span: Span,
    },
    /// `go back`
    Back,
    /// `notify "Gespeichert" in green` – kurze Meldung unten rechts
    Notify {
        text: Expr,
        style: Vec<String>,
    },
    /// `copy name` – in die Zwischenablage; klappt das nicht, endet die Aktion hier.
    Copy {
        value: Expr,
    },
    /// `confirm "Wirklich löschen?"` – fragt nach; bei Nein endet die Aktion hier.
    Confirm {
        text: Expr,
    },
    If {
        cond: Expr,
        then: Vec<Action>,
        otherwise: Vec<Action>,
    },
}

/// Das Ziel einer Änderung, z.B. `count` oder `todo.done`.
#[derive(Debug, Clone, Serialize)]
pub struct Target {
    pub path: Vec<String>,
    #[serde(skip)]
    pub span: Span,
}

/// Werte und Bedingungen.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Expr {
    /// Text mit optionalen Platzhaltern: "Hallo {name}"
    Text {
        parts: Vec<Part>,
    },
    Num {
        v: f64,
    },
    Bool {
        v: bool,
    },
    /// `empty list`
    List,
    /// Eine Liste mit festen Einträgen: `"Veggie", "Fish", "Surprise me"` oder `2, 3, 5`
    Items {
        items: Vec<Expr>,
    },
    /// Ein Eintrag mit Feldern (aus `add to todos:`)
    Record {
        fields: Vec<Field>,
    },
    Var {
        path: Vec<String>,
        #[serde(skip)]
        span: Span,
    },
    /// `number of todos` – oder gefiltert: `number of todos where done`, `… where not done`
    Count {
        e: Box<Expr>,
        field: Option<String>,
        neg: bool,
    },
    Bin {
        op: String,
        l: Box<Expr>,
        r: Box<Expr>,
    },
    Not {
        e: Box<Expr>,
    },
    /// `x is empty`
    Empty {
        e: Box<Expr>,
    },
    /// `first of meals`, `last of meals`, `item 2 of meals`
    Pick {
        /// "first", "last" oder "item"
        which: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        index: Option<Box<Expr>>,
        e: Box<Expr>,
    },
    /// `total of prices`, `total hours of projects`, `average ms of checks`, `highest score of players`
    Agg {
        /// "total", "average", "highest" oder "lowest"
        op: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        field: Option<String>,
        e: Box<Expr>,
    },
    /// `server is online` – noch nicht aufgelöst (wird zu `Adj` oder zu einem Vergleich).
    IsWord {
        e: Box<Expr>,
        word: String,
        #[serde(skip)]
        span: Span,
    },
    /// `server is online` – Eigenschaft prüfen.
    Adj {
        e: Box<Expr>,
        word: String,
    },
    /// `servers is loading` – Daten werden gerade geladen.
    Loading {
        name: String,
    },
    /// `current time` / `current date`
    Now {
        what: String,
    },
    /// `days until due`, `days since start` – ganze Tage bis zu / seit einem Datum
    Days {
        /// "until" oder "since"
        dir: String,
        e: Box<Expr>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Field {
    pub name: String,
    pub e: Expr,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Part {
    Lit { v: String },
    Expr { e: Expr },
}

pub fn bin(op: &str, l: Expr, r: Expr) -> Expr {
    Expr::Bin { op: op.into(), l: Box::new(l), r: Box::new(r) }
}

impl Program {
    /// Ruft `f` für jede Aktion im Programm auf (Knöpfe, Bausteine, Seiten, Timer, verschachtelte `if`).
    pub fn visit_actions<'a>(&'a self, f: &mut impl FnMut(&'a Action)) {
        fn actions<'a>(acts: &'a [Action], f: &mut impl FnMut(&'a Action)) {
            for a in acts {
                f(a);
                if let Action::If { then, otherwise, .. } = a {
                    actions(then, f);
                    actions(otherwise, f);
                }
            }
        }
        fn nodes<'a>(ns: &'a [Node], f: &mut impl FnMut(&'a Action)) {
            for n in ns {
                match n {
                    Node::Button { on_click, .. } => actions(on_click, f),
                    Node::Card { children, .. }
                    | Node::Details { children, .. }
                    | Node::Each { children, .. }
                    | Node::Grid { children, .. } => nodes(children, f),
                    Node::If { then, otherwise, .. } => {
                        nodes(then, f);
                        nodes(otherwise, f);
                    }
                    _ => {}
                }
            }
        }
        nodes(&self.body, f);
        for c in &self.components {
            nodes(&c.body, f);
        }
        for s in &self.screens {
            nodes(&s.body, f);
        }
        for t in &self.timers {
            actions(&t.actions, f);
        }
    }

    /// Alle festen Adressen aus `send … to "…"` / `update … at "…"` – nur dorthin nimmt `dicto serve` Daten an.
    pub fn send_targets(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        self.visit_actions(&mut |a| {
            if let Action::Request { url: Some(Expr::Text { parts }), api: None, method, .. } = a
                && (method == "POST" || method == "PUT")
                && let [Part::Lit { v }] = parts.as_slice()
                && !out.contains(v)
            {
                out.push(v.clone());
            }
        });
        out
    }

    /// Die API mit diesem Namen.
    pub fn api(&self, name: &str) -> Option<&Api> {
        self.apis.iter().find(|a| a.name == name)
    }
}
