# Die Sprache Dicto

[English](language.md) · [Zurück zur README](../README.de.md)

Das hier beschreibt Dicto 0.8.2. `dicto --version` zeigt, welche Version du hast, `cargo install dicto` holt die neueste.

Eine Dicto-App ist eine einzige `.dicto`-Datei. Jede Zeile beginnt mit einem Befehl. Zeilen, die mit
`:` enden, öffnen einen Block; alles, was darunter eingerückt ist, gehört dazu (empfohlen: 4 Leerzeichen).
`#` beginnt einen Kommentar.

```
page "Hallo"                 # ein Befehl

show button "Klick"          # ein Befehl …
when button is clicked:      # … und ein Block
    increase clicks          # im Block
```

Bei Schlüsselwörtern ist Groß-/Kleinschreibung egal, bei Namen (Variablen, Bausteine, Felder) nicht.
Die Schlüsselwörter sind englisch – so bleibt Dicto international lesbar. Fehlermeldungen gibt es auf
Deutsch und Englisch.

---

## Inhalt

1. [Die App](#1-die-app)
2. [Merken](#2-merken)
3. [Werte und Ausdrücke](#3-werte-und-ausdrücke)
4. [Anzeigen](#4-anzeigen)
5. [Farben und Stile](#5-farben-und-stile)
6. [Auf Klicks reagieren](#6-auf-klicks-reagieren)
7. [Bedingungen](#7-bedingungen)
8. [Listen](#8-listen)
9. [Eigene Bausteine](#9-eigene-bausteine)
10. [Seiten](#10-seiten)
11. [Daten laden und speichern](#11-daten-laden-und-speichern)
12. [APIs](#12-apis)
13. [Timer](#13-timer)
14. [Dashboards](#14-dashboards)
15. [Server-Checks](#15-server-checks)
16. [Reservierte Wörter](#16-reservierte-wörter)

---

## 1. Die App

| Befehl | Bedeutung |
|---|---|
| `page "Meine App"` | Titel der App (Browser-Tab) |
| `description "Mittagessen im Team planen."` | Kurze Beschreibung der App. Suchmaschinen zeigen sie unter dem Titel, Chat-Apps in der Linkvorschau. Ein, zwei Sätze reichen. |
| `language "de"` | Sprache der App: setzt `<html lang>` und die Sprache der eingebauten Texte (ja/nein, Ladefehler). Ohne Angabe gilt die Browsersprache der Besucher. |
| `accent teal` | Akzentfarbe: `indigo` (Standard), `blue`, `teal`, `green`, `orange`, `red`, `pink`, `purple`, `gray` |
| `navigation left` | Seiten in einer Seitenleiste statt als Reiter oben (`navigation top`) |
| `icon "logo.svg"` | Symbol im Browser-Tab und, mit `navigation left`, in der Seitenleiste. Eine `.svg`-, `.png`-, `.ico`- oder `.webp`-Datei im Projektordner; `dicto build` kopiert sie mit. |

Das alles gehört an den Anfang der Datei. Jede App hat ein helles und ein dunkles Design; es folgt dem System
und lässt sich mit dem Knopf neben der Navigation umschalten.

### Mehrere Dateien

Größere Apps lassen sich aufteilen. `use` bindet eine andere Datei ein – der Pfad ist relativ zur aktuellen Datei, `.dicto` darf fehlen:

```
page "Mein Dashboard"
navigation left

use "server"               # server.dicto: Checks und ihre Bausteine
use "seiten/uebersicht"    # eine Datei pro Seite – in dieser Reihenfolge in der Navigation
use "seiten/aufgaben"
```

- Zuerst kommt die Hauptdatei, dann jede eingebundene Datei in der Reihenfolge der `use`-Zeilen. Jede Datei wird nur einmal eingebunden.
- Eingebundene Dateien müssen im Projektordner (oder darunter) liegen; sie können alles aus den anderen Dateien benutzen.
- Fehlermeldungen zeigen auf die richtige Datei und Zeile, und `dicto dev` lädt neu, sobald sich irgendeine der Dateien ändert.
- `use` steht ganz am Zeilenanfang. Der Playground hat nur eine Datei, dort geht `use` nicht.

## 2. Merken

```
remember count as 0
remember name as ""
remember dark as false
remember todos as empty list
remember meals as "Veggie", "Fisch", "Überrasch mich"
remember servers from "servers.json"
keep todos as empty list
```

- `remember` legt eine Variable an. Der Wert lebt, solange die Seite offen ist.
- `keep` macht dasselbe, aber der Wert **bleibt im Browser gespeichert** (localStorage) – auch nach dem Neuladen.
- `remember … from "datei.json"` lädt JSON beim Start. Bis die Daten da sind, ist der Wert eine leere Liste.
- Eingabefelder (`show input called x`) und Checkboxen (`show checkbox … called x`) legen ihre Variable automatisch an.

Alle `remember`- und `keep`-Zeilen stehen ganz außen (nicht eingerückt).

## 3. Werte und Ausdrücke

| Art | Beispiele |
|---|---|
| Zahlen | `0`, `42`, `3.5` |
| Texte | `"Hallo"`, `„Hallo“` (deutsche Anführungszeichen gehen auch) |
| Ja/Nein | `true`, `false` (auch `yes`, `no`) |
| Leer | `empty list`, `nothing` (leerer Text) |
| Listen | `"Veggie", "Fisch", "Überrasch mich"`, `2, 3, 5` (nach `remember … as`) |
| Variablen | `count`, `server.name`, `todo.done` |
| Länge | `number of todos`, `count of todos` |
| Einträge einer Liste | `first of meals`, `last of meals`, `item 2 of meals` (gezählt ab 1) |
| Summen und Durchschnitt | `total of prices`, `total hours of projects`, `average ms of checks`, `highest score of players`, `lowest of prices` |
| Zählen mit Bedingung | `number of todos where done`, `number of checks where not online` |
| Datum und Uhrzeit | `current time` (z.B. 14:05), `current date` – bleibt automatisch aktuell |
| Tage bis zu einem Datum | `days until due`, `days since start` – ganze Tage, negativ, sobald das Datum vorbei ist (`due` aus `show date called due`, oder z.B. `"2026-12-24"`) |
| Rechnen | `price * 2`, `a + b`, `(a + b) / 2` |

**Platzhalter in Texten.** Alles in `{…}` wird ausgerechnet und eingesetzt:

```
show "Hallo {name}, du hast {number of todos} Aufgaben."
show "Summe: {price * amount} €"
```

Für ein echtes `{` schreibst du `{{`.

`+` addiert Zahlen und hängt Texte aneinander. Ja/Nein-Werte erscheinen als *ja*/*nein* (bzw. *yes*/*no*).

## 4. Anzeigen

| Befehl | Ergebnis |
|---|---|
| `show "Text"` | Absatz (auch `show text "…"` oder ein Wert: `show count`) |
| `show heading "Titel"` | Überschrift |
| `show button "Speichern"` | Knopf – siehe [Auf Klicks reagieren](#6-auf-klicks-reagieren) |
| `show input called name` | Textfeld; was eingetippt wird, steht in `name` |
| `show input called name with hint "Dein Name"` | … mit Hinweis im leeren Feld |
| `show checkbox "Dunkelmodus" called dark` | Checkbox; `dark` ist `true` oder `false` |
| `show checkbox todo.text for todo.done` | Checkbox für ein Feld eines Listeneintrags |
| `show link "Doku" to "https://example.com"` | Link |
| `show image "logo.png"` | Bild |
| `show image "gilde.webp" described as "Unsere Gilde vor Sturmwind"` | Bild mit Beschreibung für Screenreader und Suchmaschinen. Ohne Beschreibung gilt ein Bild als Schmuck, Screenreader überspringen es dann. |
| `show card:` | Karte; der Inhalt steht eingerückt darunter. Darin setzt `title is …` den Titel. |
| `show details "Sind Anfänger willkommen?":` | Eine Zeile zum Anklicken, der eingerückte Inhalt darunter klappt auf. Mit `open` ist sie von Anfang an offen. Gut für ein FAQ, Tastatur und Screenreader können es von Haus aus. |
| `show status with server` | Eigener Baustein – siehe [Eigene Bausteine](#9-eigene-bausteine) |
| `show code:` | Code-Block mit Kopier-Knopf – die eingerückten Zeilen darunter erscheinen genau so, wie sie dastehen |

Text in Backticks in `show "…"` wird als Code gezeigt: ``show "Starte mit `dicto dev`."``. Ein echtes `{` oder `}`
schreibst du doppelt: `"{{name}}"`.

Eingabefelder, Knöpfe und Checkboxen, die direkt hintereinander stehen, kommen automatisch in eine Zeile.
Enter in einem Eingabefeld drückt den nächsten Knopf.

### Sprungziele

Jede Überschrift ist ein Sprungziel. Der Name kommt aus dem Text: klein geschrieben, Umlaute ausgeschrieben,
Leer- und Satzzeichen werden zu `-`. So springt ein Link weiter nach unten:

```
show link "Kontakt" to "#kontakt"
show link "Über uns" to "#ueber-uns"

show heading "Über uns"
…
show heading "Kontakt"
```

- Kartentitel zählen auch. Kommt dieselbe Überschrift zweimal vor, heißt die zweite `#faq-2`.
- `#top` führt zurück an den Anfang der Seite.
- Der Compiler prüft die Links: `"#kontak"` gibt einen Fehler mit Vorschlag.
- Ein Sprungziel bleibt auf der aktuellen Seite, und die Zurück-Taste im Browser funktioniert wie gewohnt.
  Seitenwechsel gehen mit `to page "…"` (siehe [Seiten](#10-seiten)).
- In einer Reaktion geht es genauso: `go to "#kontakt"`.

### Formularfelder

| Befehl | Ergebnis |
|---|---|
| `show text area called note with hint "Notizen"` | Mehrzeiliger Text (`Strg+Enter` drückt den nächsten Knopf) |
| `show date called due` | Datumsauswahl; `due` enthält z.B. `2026-12-24` |
| `show email called mail` | E-Mail-Feld – ein Knopf läuft nur, wenn die Adresse gültig aussieht |
| `show choice called prio from "niedrig", "mittel", "hoch"` | Auswahlliste; ohne Hinweis ist die erste Möglichkeit vorausgewählt |
| `show choice called server from servers with hint "Server wählen"` | … mit den Möglichkeiten aus einer Liste |
| `… required` | Pflichtfeld, z.B. `show input called name with hint "Name" required` |

Ein Knopf prüft die Pflichtfelder **seiner eigenen Karte** (außerhalb von Karten: die Felder, die in keiner Karte stehen),
bevor seine Aktionen laufen. Fehlende Felder werden rot umrandet, das erste bekommt den Fokus und ein Hinweis sagt, was fehlt.

Zur Sicherheit akzeptieren Links und Bilder nur `http(s)`, relative Adressen, `mailto:`/`tel:` (Links)
und `data:image/…` (Bilder). Alles andere, etwa `javascript:`, wird blockiert.

## 5. Farben und Stile

Das Aussehen einer App kommt aus drei Schichten. Jede liegt über der vorigen und gewinnt, wo beide etwas sagen.

1. **Das eingebaute Design.** Der Compiler packt in jede App ein fertiges Stylesheet, mit hellem und dunklem Modus,
   der dem System folgt (der Knopf neben der Navigation schaltet um). Jedes Element bekommt eine feste CSS-Klasse,
   siehe die Tabelle am Ende dieses Kapitels.
2. **Einstellungen in Dicto.** `accent teal` und `navigation left` am Anfang der Datei, `in green`, `bold` oder `small`
   an einzelnen Elementen. Reicht für die meisten Apps, ganz ohne CSS.
3. **Dein eigenes Theme.** `theme "site.css"` hängt dein Stylesheet nach dem eingebauten an, deine Regeln gewinnen
   also. Mit `as "hero"` gibst du Elementen Namen, die du gestalten kannst.

Die `.dicto`-Datei sagt, *was* auf der Seite steht, das Design entscheidet, wie es aussieht. So bleibt der Code kurz und lesbar.

### Farben und Hervorhebungen

`in …` hinter Texten, Überschriften und Knöpfen:

```
show "Gespeichert" in green
show "Fehler" in red and bold
show "Hinweis" in gray, small
show button "Löschen" in red
```

- Farben: `green`, `red`, `blue`, `orange`, `gray`, `purple`, `yellow`, `pink`
- Stile: `bold`, `italic`, `small`, `big`, `crossed`
- `show link "Loslegen" to page "Start" as button` – ein Link, der wie ein Knopf aussieht

### Eigener Look: Themes

Für ein eigenes Aussehen gibst du ein Stylesheet an und Elementen mit `as "…"` Namen:

```
theme "site.css"

show "Web-Apps, so wie du sie beschreibst." as "hero"
show card as "preise":
    title is "Pro"
```

- `as "hero"` vergibt die CSS-Klasse `is-hero` (Texte, Überschriften, Knöpfe, Links, Karten, Raster, `show code`).
  Namen bestehen aus Kleinbuchstaben, Ziffern und `-`.
- `theme "site.css"` wird in die Seite eingebaut und von ihrer Content-Security-Policy erlaubt – ganz ohne `unsafe-inline`.
  Schriften und Bilder, die es mit `url(…)` lädt, kommen mit, auch aus anderen Ordnern (`url(../fonts/a.woff2)`).
- Die eingebauten Farben sind CSS-Variablen (`--bg`, `--surface`, `--ink`, `--muted`, `--line`, `--accent`, …) – überschreib
  sie im Theme, auch für den dunklen Modus (`:root[data-theme=dark]`).
- `dicto dev` lädt neu, wenn sich das Stylesheet ändert. Ein vollständiges Beispiel ist `examples/website`.

Ein kleines Theme:

```css
:root { --accent: #ff4d8d; --r: 4px; }               /* andere Akzentfarbe, schärfere Ecken */
:root[data-theme=dark] { --bg: #07060b; }            /* dunklerer Hintergrund im dunklen Modus */
.dicto-text.is-hero { font-size: 3rem; font-weight: 700; }
.dicto-card.is-preise { border: 2px solid var(--accent); }
```

### CSS-Klassen der eingebauten Elemente

| Element | Klasse |
|---|---|
| `show "…"` | `dicto-text` |
| `show heading` | `dicto-heading` |
| `show button` | `dicto-button` |
| `show link` | `dicto-link` |
| `show input`, `email`, `date`, `choice`, `textarea` | `dicto-input` |
| `show checkbox` | `dicto-check` |
| `show card` | `dicto-card` |
| `show details` | `dicto-details`, die Zeile zum Anklicken `dicto-summary`, der Inhalt `dicto-details-body` |
| `show grid` | `dicto-grid` |
| `show stat` | `dicto-stat` (mit `dicto-stat-label`, `dicto-stat-value`) |
| `show badge` | `dicto-badge` |
| `show table` | `dicto-table` |
| `show progress` | `dicto-progress` |
| `show chart …` | `dicto-chart` |
| `show image` | `dicto-image` |
| `show code` | `dicto-code` |
| Navigation | `dicto-topnav` (oben) oder `dicto-sidebar` (links), Links `dicto-nav-link` |
| Seiteninhalt | `dicto-main` |
| `notify` | `dicto-toast` |

Dazu kommt: `as "name"` ergänzt `is-name`, `in green` ergänzt `c-green` und `bold` ergänzt `c-bold`.
Die Akzentfarbe steht an `<html data-accent="…">`, heller oder dunkler Modus an `<html data-theme="…">`.

## 6. Auf Klicks reagieren

```
show button "+1"
when button is clicked:
    increase count
```

`when button is clicked:` gehört zum **letzten Knopf darüber im selben Block**.
Bei mehreren Knöpfen nennst du den gemeinten: `when button "Zurücksetzen" is clicked:`.

Innerhalb von `when` wird nur **verändert** – was angezeigt wird, aktualisiert sich von selbst:

| Aktion | Bedeutung |
|---|---|
| `set count to 5` | Wert setzen |
| `increase count` / `decrease count by 2` | Zahl ändern (ohne `by` um 1) |
| `toggle dark` | Ja/Nein umschalten |
| `clear name` | Leeren (Text → `""`, Zahl → `0`, Liste → leer) |
| `add new_todo to todos` | Zur Liste hinzufügen (leere Texte werden ignoriert) |
| `add to todos:` + eingerückt `feld is wert` | Eintrag mit mehreren Feldern hinzufügen |
| `remove todo from todos` | Aus der Liste entfernen |
| `sort meals`, `reverse meals`, `shuffle cards` | Liste umordnen – siehe [Listen](#8-listen) |
| `reload servers` | Daten neu laden (`remember … from`) |
| `send notes to "notes.json"` | Als JSON verschicken (POST) – siehe [Speichern](#11-daten-laden-und-speichern) |
| `go to "Über"` / `go back` | Seite wechseln / zurück |
| `notify "Gespeichert ✓" in green` | Kurze Meldung in der Ecke |
| `copy name` | Kopiert einen Wert in die Zwischenablage (`copy name to clipboard` geht auch). Klappt das nicht, erscheint eine Meldung und die folgenden Aktionen fallen aus. |
| `confirm "Wirklich löschen?"` | Fragt nach – bei *Abbrechen* passiert nichts mehr danach |
| `if …:` / `otherwise:` | Entscheiden (siehe unten) |

Felder von Listeneinträgen lassen sich auch ändern: `toggle todo.done`, `set item.count to 0`.
Variablen aus `for each` und Werte von Bausteinen kann man nicht als Ganzes ersetzen.

## 7. Bedingungen

```
if count is greater than 5:
    show "Ganz schön viel"
otherwise if count is 0:
    show "Noch nichts"
otherwise:
    show "{count}"
```

| Bedingung | Bedeutung |
|---|---|
| `a is b` / `a is not b` | Gleich / ungleich (bei Texten egal ob groß oder klein) |
| `a is greater than b`, `a is less than b` | Vergleich (auch `bigger`, `more`, `smaller`, `fewer`) |
| `a is above b`, `a is below b` | Dasselbe, kürzer |
| `a is at least b`, `a is at most b` | ≥ und ≤ |
| `a > b`, `a < b`, `a >= b`, `a <= b`, `a == b`, `a != b` | Kurzformen |
| `x is empty` | Leerer Text, leere Liste, nichts |
| `text contains teil` | Text enthält einen Teil (egal ob groß/klein) – oder eine Liste enthält ein Element |
| `servers is loading` | Daten aus `remember … from` werden gerade geladen |
| `a and b`, `a or b`, `not a` | Verknüpfen |

**Eigenschaften.** `server is online` ist wahr, wenn `server.online` wahr ist **oder** `server.status`
(bzw. `state`/`type`) `"online"` ist. Heißt eine Variable `online`, ist es stattdessen ein normaler Vergleich.

`if` funktioniert beim Anzeigen und innerhalb von `when`.

## 8. Listen

Eine Liste mit festen Einträgen schreibst du mit Kommas:

```
remember meals as "Veggie", "Fisch", "Überrasch mich"

show choice called meal from meals
for each m in meals:
    show m
```

Das ist eine ganz normale Liste: `add "Pasta" to meals` fügt etwas hinzu, `meals contains "Fisch"` prüft,
`number of meals` zählt.

**Lesen.** Gezählt wird ab 1. Eine Stelle, die es nicht gibt, ergibt *nichts*.

| Ausdruck | Ergebnis |
|---|---|
| `first of meals`, `last of meals` | Der erste / letzte Eintrag (auch `the first item of meals`) |
| `item 2 of meals` | Der zweite Eintrag |
| `number of meals` | Wie viele Einträge es gibt |
| `meals contains "Fisch"` | Ob die Liste den Wert enthält |
| `total of prices` / `total hours of projects` | Summe der Zahlen oder eines Felds aller Einträge (auch `sum`) |
| `average of prices`, `highest of prices`, `lowest of prices` | Durchschnitt, größte und kleinste Zahl (auch mit Feld: `average ms of checks`) |

**Ändern.** Innerhalb von `when`:

| Aktion | Ergebnis |
|---|---|
| `add "Pasta" to meals` | Hängt hinten an |
| `add "Suppe" to the front of meals` | Fügt vorne ein |
| `add "Suppe" to meals before item 2` | Fügt an Stelle 2 ein, der Rest rückt nach hinten |
| `set item 2 of meals to "Suppe"` | Ersetzt den zweiten Eintrag |
| `remove "Fisch" from meals` | Entfernt den ersten Eintrag mit diesem Wert |
| `remove all "Fisch" from meals` | Entfernt alle Einträge mit diesem Wert |
| `remove item 2 from meals` | Entfernt den zweiten Eintrag |
| `remove the first from meals`, `remove the last from meals` | Entfernt den ersten / letzten Eintrag |
| `remove all todos where done` | Entfernt alle Einträge mit dieser Eigenschaft (`where not done`, `where room is "Küche"`) |
| `clear meals` | Leert die Liste |
| `sort meals` / `sort meals descending` | Sortiert die Liste selbst |
| `sort todos by text` | Sortiert Einträge nach einem Feld |
| `reverse meals` | Dreht die Reihenfolge um |
| `shuffle cards` | Mischt die Einträge zufällig |

`add to the front of todos:` und `add to todos before item 2:` gehen auch mit einem Block aus Feldern.

```
for each todo in todos:
    show todo.text
```

Filtern und sortieren:

```
for each server in servers where server is offline sorted by server.name:
    …
for each todo in todos sorted by todo.done:          # Unerledigtes zuerst
for each score in scores sorted by score.points descending:
```

Sortiert wird nach Zahlengröße, Texte alphabetisch (`a2` vor `a10`), und *nein* kommt vor *ja*.

Einträge mit Feldern:

```
when button is clicked:
    add to todos:
        text is new_todo
        done is false
```

Jeder Eintrag bekommt seine eigene Checkbox, seinen Knopf usw. Besteht ein `for each`-Block nur aus
Texten, Knöpfen, Checkboxen und Links, steht jeder Eintrag in einer Zeile.

## 9. Eigene Bausteine

```
make status with server:
    if server is online:
        show "läuft" in green
    otherwise:
        show "down" in red

show status with server
```

- `make name:` (ohne Wert) oder `make name with wert:`.
- Ein Baustein sieht nur seinen eigenen Wert und die Variablen aus `remember`/`keep`.
- Bausteine dürfen überall in der Datei stehen und andere Bausteine verwenden.

## 10. Seiten

```
show heading "Meine App"       # steht auf jeder Seite

screen "Start":
    show "Willkommen"
    show button "Einstellungen"
    when button is clicked:
        go to "Einstellungen"

screen "Einstellungen":
    show checkbox "Dunkelmodus" called dark
```

- Ab zwei Seiten erscheint automatisch eine Navigation.
- Jede Seite hat eine eigene Adresse: `#/start`, `#/einstellungen` (Umlaute werden zu `ae`, `oe`, `ue`). Die Zurück-Taste funktioniert.
- Zuerst wird die erste Seite gezeigt. Groß-/Kleinschreibung ist bei Seitennamen in `go to` egal.

### Detailseiten

Eine Seite mit Platzhalter im Namen gibt es einmal pro Wert – z.B. eine Seite pro Server:

```
screen "Server":
    for each site in checks:
        show link site.name to page "Server/{site.name}"

screen "Server/{name}":
    show link "← Alle Server" to page "Server"
    for each site in checks where site.name is name:
        show heading site.name
        show site.url in gray
```

- Auf der Seite ist der Platzhalter eine Variable (`name`). Die Adresse lautet `#/server/Mailserver` – man kann sie als Lesezeichen speichern und teilen.
- Detailseiten stehen nicht in der Navigation; solange eine offen ist, bleibt ihre Hauptseite (`Server`) markiert.
- Hin kommt man mit `show link "…" to page "Server/{site.name}"` oder der Aktion `go to "Server/{site.name}"`.

## 11. Daten laden und speichern

```
remember notes from "notes.json"

show button "Speichern"
when button is clicked:
    send notes to "notes.json"
```

- `remember … from` lädt JSON (GET). Klappt das nicht, erscheint oben in der App ein Hinweis.
- `send … to` verschickt einen Wert als JSON (POST), `update … at` ersetzt ihn (PUT). Weitere Aktionen im selben `when`
  warten auf die Antwort – und entfallen, wenn die Anfrage scheitert.
- **Beim Entwickeln** (`dicto dev`) schreibt `send` direkt in die `.json`-Datei neben deiner `.dicto`-Datei.
- **Im echten Betrieb** speichert `dicto serve` die Daten im Datenordner – aber nur für Adressen, die in
  deiner App wörtlich als `send … to "…"` oder `update … at "…"` vorkommen. Auf statischem Hosting brauchst du einen eigenen Endpunkt für POST.

### Welche Dateien mitkommen

`dicto build` kopiert, `dicto dev` und `dicto serve` liefern nur die Dateien aus, die deine App benutzt:

- `icon "…"`, `show image "…"`, `remember … from "….json"` und Links auf eigene Dateien (`show link "Plan" to "plan.pdf"`)
- Schriften und Bilder aus `url(…)` in deinem Theme
- mit Platzhalter und festem Ordner der ganze Ordner mit dieser Endung: `show image "fotos/{p.name}.webp"` nimmt alle
  `fotos/*.webp`

Alles in einem Ordner `public/` neben der App kommt komplett mit und landet ganz oben, aus `public/robots.txt` wird
also `/robots.txt`. Dorthin gehören Dateien, deren Name erst im Browser feststeht (`show image p.foto`). Alles andere
bleibt privat, auch eine `package.json` oder Notizen im Projektordner. `dicto build` warnt bei Bildern, die benutzt
werden, aber fehlen.

## 12. APIs

Echte Web-APIs laufen über den Dicto-Server. Adresse und Schlüssel bleiben dort – der Browser sieht nur den Namen der API.

```
api "weather" is "https://api.openweathermap.org/data/2.5/weather?q={city}&units=metric" with key from env "WEATHER_KEY" as query "appid"
api "todos" is "https://api.example.com/todos?user={user}" with key from env "TODO_KEY"
api "todo" is "https://api.example.com/todos/{id}" with key from env "TODO_KEY"

remember city as "Wien"
remember weather from api "weather"
remember user as 1
remember todos from api "todos"
show input called new_title with hint "Titel"          # lädt neu, sobald sich `city` ändert

for each todo in todos:
    show checkbox todo.title for todo.done
    show button "Speichern"
    when button is clicked:
        update todo at api "todo"              # PUT  …/todos/{todo.id}
    show button "Löschen"
    when button is clicked:
        confirm "Wirklich löschen?"
        delete todo at api "todo"              # DELETE
        remove todo from todos

show button "Neu"
when button is clicked:
    send to api "todos" and remember answer as created:      # POST
        title is new_title
        done is false
    add created to todos
```

**Anlegen** – `api "name" is "https://…"` ganz oben in der Datei:

| Teil | Bedeutung |
|---|---|
| `{city}` | Platzhalter. Erst nach dem Server-Teil erlaubt (`https://host/…`), damit niemand die Anfrage umlenken kann. |
| `with key from env "NAME"` | Der Server liest den Schlüssel aus dieser Umgebungsvariable und schickt ihn als `Authorization: Bearer …` |
| `… as header "X-Api-Key"` | … oder in einem eigenen Header |
| `… as query "appid"` | … oder als Parameter in der Adresse |

**Benutzen** –

| Befehl | HTTP | Platzhalter kommen aus |
|---|---|---|
| `remember x from api "name"` | GET | gleichnamigen Variablen; lädt neu, wenn sie sich ändern |
| `send wert to api "name"` | POST | den Feldern des gesendeten Eintrags, sonst Variablen |
| `update wert at api "name"` | PUT | den Feldern des Eintrags (z.B. `{id}` → `todo.id`), sonst Variablen |
| `delete wert at api "name"` | DELETE | den Feldern des Eintrags, sonst Variablen |
| `… and remember answer as x` | | speichert die Antwort der API in `x` (JSON, sonst Text) |

`send`, `update` und `delete` gehen auch mit einem Block aus Feldern (`send to api "todos":` + `title is …`) und mit
normalen Adressen (`update note at "notes.json"`). Auch Adressen in `remember … from "…"` dürfen Platzhalter haben:
`remember weather from "data/{city}.json"`.

**Wenn etwas schiefgeht** (keine Verbindung, die API meldet einen Fehler), erscheint oben in der App ein Hinweis und die
restlichen Aktionen dieses Klicks werden **nicht** ausgeführt – `remove todo from todos` passiert also erst, wenn die API
das Löschen bestätigt hat. Solange ein Platzhalter leer ist, wird nichts geladen.

**Sicherheit** – der Server

- leitet nur die Methoden weiter, die deine App wirklich benutzt (ein `remember` erlaubt GET, ein `update` PUT, …) – alles andere bekommt `405`,
- kodiert jeden Platzhalter-Wert, folgt keinen Weiterleitungen und gibt nur JSON oder reinen Text zurück (max. 5 MB, 10 s Zeitlimit),
- loggt Schlüssel nie und gibt sie nie heraus; fehlt einer, meldet er das beim Start,
- zählt API-Aufrufe in `dicto serve`: höchstens 120 pro Minute und Besucher; der Login (`DICTO_AUTH`) schützt sie mit.

APIs brauchen `dicto dev` oder `dicto serve`; in einem statischen Build und im Playground melden sie, dass der Server fehlt.

## 13. Timer

```
every 30 seconds:
    reload servers

every minute:
    increase uptime
```

Einheiten: `seconds`, `minutes`, `hours` (Einzahl geht auch). Höchstens einmal pro Sekunde.

## 14. Dashboards

```
show grid:
    show stat "Online" with "{number of checks where online} / {number of checks}"
    show stat "Offene Aufgaben" with number of todos where not done
    show stat "Erledigt" with number of todos where done in green

show badge "beta" in purple
show progress done of total in green          # ohne `of`: von 100
show table servers with name, host as "Adresse", ms as "Antwortzeit (ms)"
```

| Befehl | Ergebnis |
|---|---|
| `show grid:` | Ordnet den Inhalt in Spalten an, die sich der Bildschirmbreite anpassen |
| `show stat "Bezeichnung" with wert` | Kennzahl-Kachel |
| `show badge "text"` | Kleine farbige Markierung |
| `show progress wert of maximum` | Fortschrittsbalken mit Prozent |
| `show table liste with feld, feld as "Titel"` | Tabelle; ohne `as` wird der Feldname zur Überschrift |

Seiten können Symbole haben: `screen "Server" with icon "🖥":`. Zusammen mit `navigation left` entsteht eine
Seitenleiste, die auf dem Handy zu einer kompakten Leiste oben wird.

### Diagramme

```
remember history as empty list

every 5 seconds:
    reload checks
    add all checks to history, keeping the last 300      # nur die letzten 300 Einträge behalten

show chart history where online with ms by name over checked
show bar chart projekte with stunden by titel
```

| Teil | Bedeutung |
|---|---|
| `show chart liste with feld` | Liniendiagramm eines Zahlenfelds, in der Reihenfolge der Liste |
| `… by name` | Eine Linie pro Wert von `name`, mit Legende und aktuellem Wert |
| `… over checked` | Waagrechte Achse aus einem Feld – Zeitpunkte (Millisekunden seit 1970, wie `checked`) werden als Uhrzeit gezeigt |
| `… where online` / `where not done` / `where name is server` | Nur diese Einträge |
| `show bar chart liste with feld by beschriftung` | Balkendiagramm, beschriftet mit einem Feld |
| `… in green` | Farbe (sonst die Akzentfarbe und eine Palette) |

`add all xs to liste` fügt jeden Eintrag von `xs` einzeln hinzu; `…, keeping the last 300` wirft die ältesten Einträge
weg, damit die Liste nicht ewig wächst. Diagramme werden als SVG in ihrer echten Breite gezeichnet – die Schrift bleibt
auch in kleinen Karten lesbar.

## 15. Server-Checks

```
check "https://example.com" as "Website"
check "https://api.example.com" as "API"

for each site in checks sorted by site.name:
    show site.name
    if site is online:
        show badge "online" in green
    otherwise:
        show badge site.problem in red

every 30 seconds:
    reload checks
```

Der **Server** (`dicto dev` oder `dicto serve`) ruft diese Adressen auf und meldet das Ergebnis. Jeder `check` legt
einen Eintrag in der Liste `checks` an, mit den Feldern `name`, `url`, `online`, `status` (HTTP-Code), `ms`
(Antwortzeit) und `problem` (z.B. *Zeitüberschreitung*, *Verbindung abgelehnt*, *Serverfehler 500* – in der Sprache der App).

- Geprüft werden nur Adressen, die im Programm stehen – nie Adressen, die ein Besucher schickt.
- Ergebnisse werden 3 Sekunden zwischengespeichert, damit viele offene Dashboards deine Server nicht fluten – egal wie
  viele zuschauen, jede Adresse wird höchstens alle 3 Sekunden abgefragt. Mit `every 5 seconds: reload checks` bekommst
  du eine Live-Ansicht; das Auffrischen per Timer passiert leise im Hintergrund, ohne Ladebalken.
- Eine Adresse gilt als online, wenn sie mit einem Status unter 500 antwortet.
- Server ohne Webseite (Gameserver, Datenbanken, SSH …) prüfst du mit `check "tcp://host:port" as "Name"`:
  online heißt, dass sich eine Verbindung aufbauen lässt. `status` bleibt leer, `ms` ist die Verbindungszeit.
- Eine statische Seite (`dicto build`) hat keinen Server – dort funktionieren Checks nicht.

## 16. Reservierte Wörter

Diese Wörter haben in Dicto eine Bedeutung und können nicht als Namen verwendet werden:

`page` `language` `accent` `navigation` `theme` `icon` `check` `use` `remember` `keep` `make` `every` `screen` `show` `when` `for` `if` `otherwise`
`api` `add` `remove` `clear` `set` `increase` `decrease` `toggle` `sort` `reverse` `shuffle` `reload` `send` `update` `delete` `go` `notify` `confirm`
`is` `are` `not` `and` `or` `than` `greater` `bigger` `larger` `more` `less` `smaller` `fewer`
`above` `over` `below` `under` `at` `empty` `true` `false` `yes` `no` `nothing` `the`
`in` `to` `from` `by` `as` `of` `called` `named` `with` `where` `sorted` `ordered` `descending` `reversed`
`contains` `includes` `current`
