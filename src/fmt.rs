//! `dicto fmt` – bringt eine Datei in die übliche Form, ohne etwas am Inhalt zu ändern:
//!
//! - Einrückung: 4 Leerzeichen pro Ebene (auch wenn mit Tabs oder 2 Leerzeichen geschrieben)
//! - keine Leerzeichen am Zeilenende, höchstens eine Leerzeile am Stück, genau ein Zeilenumbruch am Ende
//! - Kommentare bleiben, wo sie sind
//!
//! Texte in Anführungszeichen werden nie angefasst – nur der Anfang und das Ende jeder Zeile.

/// Formatiert `src`. `Err` mit der Zeilennummer (ab 1), wenn die Einrückung nicht eindeutig ist.
pub fn format(src: &str) -> Result<String, (usize, String)> {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    // 1. Ebene jeder Code-Zeile aus ihrer Einrückung (Tab = 4 Spalten)
    let lines: Vec<&str> = src.lines().map(str::trim_end).collect();
    let mut levels: Vec<Option<usize>> = vec![None; lines.len()];
    // Zeilen in `show code:`-Blöcken: (Ebene des Blocks, Einrückung relativ zur ersten Code-Zeile) – bleiben, wie sie sind
    let mut raw: Vec<Option<(usize, usize)>> = vec![None; lines.len()];
    let width_of = |line: &str| -> usize {
        line.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum()
    };
    let mut stack: Vec<usize> = vec![0];
    let mut code: Option<(usize, usize)> = None; // (Breite der `show code:`-Zeile, ihre Ebene)
    for (i, line) in lines.iter().enumerate() {
        let body = line.trim_start();
        if let Some((open_width, level)) = code {
            if body.is_empty() {
                raw[i] = Some((level + 1, usize::MAX));
                continue;
            }
            let w = width_of(line);
            if w > open_width {
                raw[i] = Some((level + 1, w));
                continue;
            }
            code = None;
        }
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        let width: usize = width_of(line);
        if width > *stack.last().unwrap_or(&0) {
            stack.push(width);
        } else {
            let Some(p) = stack.iter().position(|w| *w == width) else {
                return Err((
                    i + 1,
                    tr!(
                        "Diese Zeile ist anders eingerückt als alle Zeilen davor – ich weiß nicht, wozu sie gehört.",
                        "This line is indented differently from every line before it – I can't tell where it belongs."
                    ),
                ));
            };
            stack.truncate(p + 1);
        }
        levels[i] = Some(stack.len() - 1);
        let lower = body.to_lowercase();
        if lower.starts_with("show code") && lower.ends_with(':') {
            code = Some((width, stack.len() - 1));
        }
    }
    // In jedem Code-Block zählt die Einrückung relativ zur am wenigsten eingerückten Zeile.
    let mut i = 0;
    while i < lines.len() {
        if raw[i].is_none() {
            i += 1;
            continue;
        }
        let start = i;
        while i < lines.len() && raw[i].is_some() {
            i += 1;
        }
        let base = raw[start..i].iter().flatten().map(|(_, w)| *w).filter(|w| *w != usize::MAX).min().unwrap_or(0);
        for r in raw[start..i].iter_mut().flatten() {
            r.1 = if r.1 == usize::MAX { 0 } else { r.1 - base };
        }
    }
    // Leere Zeilen am Ende eines Code-Blocks gehören nicht mehr dazu.
    for i in (0..lines.len()).rev() {
        if raw[i].is_some() && lines[i].trim().is_empty() && (i + 1 == lines.len() || raw[i + 1].is_none()) {
            raw[i] = None;
        }
    }
    // 2. Kommentare beschreiben, was folgt: Sie bekommen die Ebene der nächsten Code-Zeile.
    let mut next = 0;
    for i in (0..lines.len()).rev() {
        match levels[i] {
            Some(l) => next = l,
            None if raw[i].is_none() && lines[i].trim_start().starts_with('#') => levels[i] = Some(next),
            None => {}
        }
    }
    // 3. Zusammensetzen: höchstens eine Leerzeile am Stück, keine am Anfang und am Ende
    let mut out = String::with_capacity(src.len());
    let mut blank = false;
    for ((line, level), raw) in lines.iter().zip(levels).zip(raw) {
        if let Some((level, extra)) = raw {
            if blank {
                out.push('\n');
                blank = false;
            }
            if !line.trim().is_empty() {
                out.push_str(&" ".repeat(level * 4 + extra));
                out.push_str(line.trim_start());
            }
            out.push('\n');
            continue;
        }
        let Some(level) = level else {
            blank = !out.is_empty();
            continue;
        };
        if blank {
            out.push('\n');
            blank = false;
        }
        for _ in 0..level {
            out.push_str("    ");
        }
        out.push_str(line.trim_start());
        out.push('\n');
    }
    // Zeilenenden der Datei beibehalten: unter Windows haben Dateien oft CRLF
    if src.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_zeilenenden_bleiben() {
        let lf = "show button \"a\"\nwhen button is clicked:\n    increase n\n";
        let crlf = lf.replace('\n', "\r\n");
        // Schon formatiert: nichts ändert sich, egal welche Zeilenenden
        assert_eq!(format(lf).unwrap(), lf);
        assert_eq!(format(&crlf).unwrap(), crlf);
        // Formatieren behält CRLF bei
        let messy = "show button \"a\"\r\nwhen button is clicked:\r\n\tincrease n\r\n\r\n\r\n";
        assert_eq!(format(messy).unwrap(), crlf);
    }

    #[test]
    fn einrueckung_und_leerzeilen() {
        let src = "\u{feff}page \"x\"   \n\n\n\nshow button \"a\"\nwhen button is clicked:\n\tincrease n\n\tif n is 3:\n\t  set n to 0\n\n  # Kommentar\nshow \"  Text  mit   Leerzeichen  \"\n\n";
        let want = "page \"x\"\n\nshow button \"a\"\nwhen button is clicked:\n    increase n\n    if n is 3:\n        set n to 0\n\n# Kommentar\nshow \"  Text  mit   Leerzeichen  \"\n";
        assert_eq!(format(src).unwrap(), want);
        assert_eq!(format(want).unwrap(), want, "formatierter Code bleibt gleich");
        let two = "screen \"A\":\n  show \"x\"\n  if a:\n    show \"y\"\n";
        assert_eq!(format(two).unwrap(), "screen \"A\":\n    show \"x\"\n    if a:\n        show \"y\"\n");
    }

    #[test]
    fn kommentare_vor_bloecken() {
        let src = "make k with x:\n        # erklärt den Block\n        show x\n";
        assert_eq!(format(src).unwrap(), "make k with x:\n    # erklärt den Block\n    show x\n");
    }

    #[test]
    fn code_bloecke_bleiben_unangetastet() {
        let src = "show card:\n  show code:\n      fn main() {\n          println!(\"hi\");\n\n\n      }\n      # kein Dicto-Kommentar\n\n  show \"x\"\n";
        let want = "show card:\n    show code:\n        fn main() {\n            println!(\"hi\");\n\n\n        }\n        # kein Dicto-Kommentar\n\n    show \"x\"\n";
        assert_eq!(format(src).unwrap(), want);
        assert_eq!(format(want).unwrap(), want);
    }

    #[test]
    fn unklare_einrueckung() {
        crate::i18n::set_thread_lang(crate::i18n::Lang::De);
        let err = format("if a:\n    show \"x\"\n  show \"y\"\n").unwrap_err();
        assert_eq!(err.0, 3);
        assert!(err.1.contains("eingerückt"));
    }
}
