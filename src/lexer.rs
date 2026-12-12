//! Zerlegt den Quelltext in Zeilen (mit Einrückung) und jede Zeile in Wörter, Texte, Zahlen und Zeichen.

use crate::diag::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Word(String),
    /// Text in Anführungszeichen; `a..b` ist der Inhalt ohne die Anführungszeichen.
    Str {
        a: usize,
        b: usize,
    },
    Num(f64),
    Sym(&'static str),
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub start: usize,
    pub end: usize,
}

/// Eine Zeile samt der darunter eingerückten Zeilen.
#[derive(Debug, Clone)]
pub struct Line {
    pub tokens: Vec<Token>,
    pub start: usize,
    pub end: usize,
    pub children: Vec<Line>,
    /// Zeile aus einem `show code:`-Block – wird nicht zerlegt, `start..end` ist der Text
    pub raw: bool,
}

const SYMS: &[&str] = &[">=", "<=", "==", "!=", ":", ".", ",", "(", ")", "+", "-", "*", "/", ">", "<", "="];

fn is_open_quote(c: char) -> bool {
    matches!(c, '"' | '„' | '“' | '”')
}

/// Passt das schließende Anführungszeichen zum öffnenden?
/// `"…"` schließt nur mit `"`, damit „deutsche“ Anführungszeichen im Text stehen dürfen.
fn closes(open: char, c: char) -> bool {
    match open {
        '"' => c == '"',
        '„' => matches!(c, '“' | '”' | '"'),
        '“' => matches!(c, '”' | '“'),
        _ => c == '”',
    }
}

/// Zerlegt `src[from..to]` in Tokens.
pub fn lex_range(src: &str, from: usize, to: usize) -> Result<Vec<Token>, Error> {
    let s = &src[from..to];
    let mut out = Vec::new();
    let mut it = s.char_indices().peekable();

    while let Some(&(i, ch)) = it.peek() {
        let at = from + i;

        if ch.is_whitespace() {
            it.next();
            continue;
        }
        // Kommentar bis zum Zeilenende
        if ch == '#' {
            break;
        }
        // Text in Anführungszeichen (auch deutsche „…“)
        if is_open_quote(ch) {
            it.next();
            let a = at + ch.len_utf8();
            let mut close = None;
            while let Some((j, c)) = it.next() {
                if c == '\\' {
                    it.next();
                    continue;
                }
                if closes(ch, c) {
                    close = Some((from + j, from + j + c.len_utf8()));
                    break;
                }
            }
            let Some((b, end)) = close else {
                return Err(Error::new(
                    tr!(
                        "Hier beginnt ein Text, aber er wird nie geschlossen.",
                        "A text starts here, but it is never closed."
                    ),
                    at,
                    at + ch.len_utf8(),
                )
                .label(tr!("dieses Anführungszeichen hat kein Gegenstück", "this quote has no closing partner"))
                .help(tr!("Setz am Ende des Textes noch ein \" .", "Add a \" at the end of the text.")));
            };
            out.push(Token { tok: Tok::Str { a, b }, start: at, end });
            continue;
        }
        // Zahl
        if ch.is_ascii_digit() {
            let mut end = at;
            let mut seen_dot = false;
            while let Some(&(j, c)) = it.peek() {
                let next_is_digit = s[j + c.len_utf8()..].chars().next().is_some_and(|n| n.is_ascii_digit());
                if c.is_ascii_digit() || (c == '.' && !seen_dot && next_is_digit) {
                    seen_dot |= c == '.';
                    it.next();
                    end = from + j + 1;
                } else {
                    break;
                }
            }
            out.push(Token { tok: Tok::Num(src[at..end].parse().unwrap_or(0.0)), start: at, end });
            continue;
        }
        // Wort
        if ch.is_alphabetic() || ch == '_' {
            let mut end = at;
            while let Some(&(j, c)) = it.peek() {
                if c.is_alphanumeric() || c == '_' {
                    it.next();
                    end = from + j + c.len_utf8();
                } else {
                    break;
                }
            }
            out.push(Token { tok: Tok::Word(src[at..end].to_string()), start: at, end });
            continue;
        }
        // Zeichen
        if let Some(sym) = SYMS.iter().find(|sy| s[i..].starts_with(**sy)) {
            for _ in 0..sym.len() {
                it.next();
            }
            out.push(Token { tok: Tok::Sym(sym), start: at, end: at + sym.len() });
            continue;
        }
        return Err(Error::new(
            tr!(
                "Mit dem Zeichen `{ch}` kann ich nichts anfangen.",
                "I don't know what to do with the character `{ch}`."
            ),
            at,
            at + ch.len_utf8(),
        ));
    }
    Ok(out)
}

struct Flat {
    indent: usize,
    tokens: Vec<Token>,
    start: usize,
    end: usize,
    raw: bool,
}

/// Eine Zeile eines `show code:`-Blocks: (Anfang, Länge, Einrückung – `None` bei leeren Zeilen)
type CodeRow = (usize, usize, Option<usize>);

/// `show code:` – alles darunter Eingerückte ist Text, kein Dicto.
fn opens_code(tokens: &[Token]) -> bool {
    let word =
        |i: usize, w: &str| matches!(tokens.get(i), Some(Token { tok: Tok::Word(x), .. }) if x.eq_ignore_ascii_case(w));
    word(0, "show") && word(1, "code") && matches!(tokens.last(), Some(Token { tok: Tok::Sym(":"), .. }))
}

/// Byte-Position nach `cols` Spalten Einrückung (Tab = 4).
fn skip_cols(line: &str, cols: usize) -> usize {
    let mut seen = 0;
    for (i, c) in line.char_indices() {
        if seen >= cols {
            return i;
        }
        match c {
            ' ' => seen += 1,
            '\t' => seen += 4,
            _ => return i,
        }
    }
    line.len()
}

/// Liest die ganze Datei und baut aus der Einrückung einen Baum von Zeilen.
pub fn lines(src: &str) -> Result<Vec<Line>, Error> {
    let mut flat = Vec::new();
    let mut off = 0;
    // Offener `show code:`-Block: Einrückung der `show`-Zeile und die gesammelten Zeilen (Anfang, Inhalt, Einrückung)
    let mut code: Option<(usize, Vec<CodeRow>)> = None;
    // Ein Block wird erst am Ende übernommen: die am wenigsten eingerückte Zeile bestimmt, wo der Code beginnt.
    let flush = |flat: &mut Vec<Flat>, parent: usize, rows: &mut Vec<CodeRow>| {
        while rows.last().is_some_and(|r| r.2.is_none()) {
            rows.pop(); // leere Zeilen am Ende gehören nicht dazu
        }
        let base = rows.iter().filter_map(|r| r.2).min().unwrap_or(0);
        for (line_start, len, width) in rows.drain(..) {
            let (start, end) = match width {
                None => (line_start, line_start),
                Some(_) => (line_start + skip_cols(&src[line_start..line_start + len], base), line_start + len),
            };
            flat.push(Flat { indent: parent + 1, tokens: Vec::new(), start, end, raw: true });
        }
    };
    for raw in src.split('\n') {
        let line_start = off;
        off += raw.len() + 1;
        let content = raw.trim_end_matches('\r');
        if let Some((parent, rows)) = code.as_mut() {
            let width: usize =
                content.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum();
            if content.trim().is_empty() {
                rows.push((line_start, 0, None));
                continue;
            }
            if width > *parent {
                rows.push((line_start, content.len(), Some(width)));
                continue;
            }
            let parent = *parent;
            flush(&mut flat, parent, rows);
            code = None;
        }

        let mut indent = 0;
        let mut first = None;
        for (i, c) in content.char_indices() {
            match c {
                ' ' => indent += 1,
                '\t' => indent += 4,
                _ => {
                    first = Some(i);
                    break;
                }
            }
        }
        let Some(first) = first else { continue };
        let tokens = lex_range(src, line_start + first, line_start + content.len())?;
        if tokens.is_empty() {
            continue; // nur ein Kommentar
        }
        let end = tokens.last().map_or(line_start + content.len(), |t| t.end);
        if opens_code(&tokens) {
            code = Some((indent, Vec::new()));
        }
        flat.push(Flat { indent, tokens, start: line_start + first, end, raw: false });
    }

    if let Some((parent, mut rows)) = code.take() {
        flush(&mut flat, parent, &mut rows);
    }
    if let Some(f) = flat.first()
        && f.indent > 0
    {
        return Err(Error::new(
            tr!("Die erste Zeile sollte nicht eingerückt sein.", "The first line should not be indented."),
            f.start,
            f.end,
        )
        .label(tr!("unerwartete Einrückung", "unexpected indentation")));
    }
    let mut i = 0;
    build(&flat, &mut i, 0)
}

fn build(flat: &[Flat], i: &mut usize, indent: usize) -> Result<Vec<Line>, Error> {
    let mut out = Vec::new();
    while *i < flat.len() {
        let f = &flat[*i];
        if f.indent < indent {
            break;
        }
        if f.indent > indent {
            return Err(Error::new(
                tr!(
                    "Diese Zeile ist eingerückt, aber ich weiß nicht, wozu sie gehört.",
                    "This line is indented, but I don't know what it belongs to."
                ),
                f.start,
                f.end,
            )
            .label(tr!("unerwartete Einrückung", "unexpected indentation"))
            .help(tr!(
                "Eingerückt wird nur unter Zeilen, die mit `:` enden – und alle Zeilen eines Blocks gleich weit.",
                "Only indent below lines that end with `:` – and indent all lines of a block equally."
            )));
        }
        *i += 1;

        let colon = matches!(f.tokens.last(), Some(Token { tok: Tok::Sym(":"), .. }));
        let mut children = Vec::new();
        if *i < flat.len() && flat[*i].indent > indent {
            if !colon {
                let n = &flat[*i];
                return Err(Error::new(
                    tr!(
                        "Diese Zeile ist eingerückt, aber die Zeile darüber endet nicht mit `:`.",
                        "This line is indented, but the line above doesn't end with `:`."
                    ),
                    n.start,
                    n.end,
                )
                .label(tr!("eingerückt", "indented"))
                .help(tr!(
                    "Entweder die Zeile darüber mit `:` beenden oder hier die Einrückung entfernen.",
                    "Either end the line above with `:` or remove the indentation here."
                )));
            }
            let child_indent = flat[*i].indent;
            children = build(flat, i, child_indent)?;
        } else if colon {
            let t = f.tokens.last().unwrap();
            return Err(Error::new(
                tr!(
                    "Nach dem `:` erwarte ich darunter eingerückte Zeilen.",
                    "After `:` I expect indented lines below."
                ),
                t.start,
                t.end,
            )
            .label(tr!("und was soll hier passieren?", "and what should happen here?"))
            .help(tr!(
                "Schreib darunter, mit 4 Leerzeichen eingerückt, was passieren soll.",
                "Write below, indented by 4 spaces, what should happen."
            )));
        }
        out.push(Line { tokens: f.tokens.clone(), start: f.start, end: f.end, children, raw: f.raw });
    }
    Ok(out)
}
