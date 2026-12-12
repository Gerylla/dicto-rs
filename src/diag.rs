//! Fehlermeldungen, die sich lesen, als hätte sie ein Mensch geschrieben.

use miette::{LabeledSpan, MietteDiagnostic, NamedSource, Report};

#[derive(Debug)]
pub struct Error {
    pub msg: String,
    pub start: usize,
    pub end: usize,
    pub label: Option<String>,
    pub help: Option<String>,
}

impl Error {
    pub fn new(msg: impl Into<String>, start: usize, end: usize) -> Self {
        Error { msg: msg.into(), start, end, label: None, help: None }
    }

    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    pub fn help(mut self, h: impl Into<String>) -> Self {
        self.help = Some(h.into());
        self
    }

    /// Macht aus dem Fehler eine hübsche Meldung mit Codeausschnitt.
    pub fn report(self, name: &str, src: &str) -> Report {
        let len = src.len();
        let start = self.start.min(len);
        let mut end = self.end.min(len).max(start);
        if end == start && start < len {
            end = start + src[start..].chars().next().map_or(0, |c| c.len_utf8());
        }
        let mut d = MietteDiagnostic::new(self.msg).with_label(LabeledSpan::new_with_span(self.label, start..end));
        if let Some(h) = self.help {
            d = d.with_help(h);
        }
        Report::new(d).with_source_code(NamedSource::new(name, src.to_string()))
    }
}

/// Findet das ähnlichste Wort – für „Meintest du …?“.
pub fn suggest<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let w = word.to_lowercase();
    let max = if w.chars().count() <= 4 { 1 } else { 2 };
    let mut best: Option<(&'a str, usize)> = None;
    for c in candidates {
        let d = strsim::damerau_levenshtein(&w, &c.to_lowercase());
        // Nur Groß-/Kleinschreibung anders → sicher gemeint.
        if d == 0 {
            if c != word {
                return Some(c);
            }
            continue;
        }
        if d > max {
            continue;
        }
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((c, d));
        }
    }
    best.map(|(c, _)| c)
}
