<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo/dicto-logo-dark.svg">
  <img src="assets/logo/dicto-logo-light.svg" alt="Dicto.rs" width="300">
</picture>

# Dicto.rs

**Web-Apps schreiben, als würdest du sie beschreiben.**

[Playground](https://gerylla.github.io/dicto-rs) · [Sprachreferenz](docs/sprache.md) · [English](README.md)

<a href="https://gerylla.github.io/dicto-rs"><img src="assets/demo.gif" alt="Ein paar Zeilen Dicto im Playground getippt, daneben entsteht die App" width="800"></a>

</div>

```
page "Meine Aufgaben"
language "de"

keep todos as empty list

show heading "Meine Aufgaben"
show input called new_todo with hint "Was ist zu tun?"
show button "Hinzufügen"
when button is clicked:
    add to todos:
        text is new_todo
        done is false
    clear new_todo

for each todo in todos sorted by todo.done:
    show checkbox todo.text for todo.done
```

Das ist eine vollständige, funktionierende Todo-App. Sie merkt sich die Aufgaben, sortiert Erledigtes
nach unten und streicht es durch. Dicto übersetzt sie in **eine einzige HTML-Datei** (rund 42 KB, komprimiert 14 KB),
die überall läuft: kein Framework, keine Build-Kette, kein `node_modules`.

## Warum Dicto?

Immer mehr Code entsteht mit KI-Unterstützung oder wird gleich ganz generiert. Damit wird eine Fähigkeit
wichtiger denn je: **Code anschauen und auf einen Blick verstehen, was er tut.** Wer eine App veröffentlicht,
ist für sie verantwortlich, egal wer oder was sie getippt hat.

Moderne Web-Stacks machen genau das schwer. Ein einziger Knopf, der etwas speichert, verteilt sich auf eine
Komponente, einen State, einen Event-Handler, einen Fetch-Aufruf und eine API-Route, über mehrere Dateien und
Frameworks hinweg. Wer das prüfen will, muss all das kennen. In Dicto steht einfach da, was passiert:

```
show button "Speichern"
when button is clicked:
    send notes to "notes.json"
    notify "Gespeichert" in green
```

Das kann jeder lesen und beurteilen, ob es stimmt: wer sich die Funktion gewünscht hat, wer den Code prüft,
oder du selbst in sechs Monaten. Code, den man auf einen Blick kontrollieren kann, lässt dich die Kontrolle
über deine App behalten. Alles andere an Dicto folgt daraus:

- **Liest sich wie eine Beschreibung.** `show`, `remember`, `when button is clicked`,
  `for each … where … sorted by …` – wenn du es beschreiben kannst, kannst du es bauen.
- **Fehlermeldungen wie von einem Menschen.** Tippfehler bekommen ein *„Meintest du …?“*, Gewohnheiten
  aus anderen Sprachen werden erkannt (`print`, `let`, `else`, `=` …), und du siehst bis zu 10 Probleme
  auf einmal – auf Deutsch oder Englisch.
- **Klein und schnell.** Der Compiler ist in Rust geschrieben, das Ergebnis ist eine HTML-Datei mit einer
  winzigen Runtime, die nur aktualisiert, was sich geändert hat.
- **Alles dabei.** Seiten mit Seitenleiste, eigene Bausteine, Listen mit Filtern und Sortierung, Daten, die
  im Browser gespeichert bleiben, JSON laden und speichern, Timer – und ein Server für den echten Betrieb.
- **Dashboards ab Werk.** Kennzahl-Kacheln, Tabellen, Badges, Fortschrittsbalken, ein anpassungsfähiges Raster,
  helles und dunkles Design – und echte Server-Checks mit `check "https://…" as "Name"`.
- **Sicher von Haus aus.** Strenge Content-Security-Policy (nur Dictos eigener Code läuft, per Hash geprüft),
  blockierte `javascript:`-Links, ein Server mit Login, Upload-Grenzen und einer Erlaubnisliste fürs Speichern.

```
  × Den Befehl `shwo` kenne ich nicht. Meintest du `show`?
   ╭─[app.dicto:3:1]
 3 │ shwo "Hallo"
   · ──┬─
   ·   ╰── meintest du `show`?
   ╰────
```

## Ausprobieren

Am schnellsten im **[Online-Playground](https://gerylla.github.io/dicto-rs)** – der echte Compiler,
als WebAssembly direkt im Browser.

## Installieren

**Fertige Programme** für Linux, macOS und Windows hängen an jedem
[Release](https://github.com/Gerylla/dicto-rs/releases). Herunterladen, entpacken, `dicto` in den `PATH` legen.

**Mit Rust** (ab 1.88):

```bash
cargo install dicto
```

## Loslegen

```bash
dicto new meine-app
cd meine-app
dicto dev            # http://localhost:3000 – lädt beim Speichern neu und behält den Zustand der App
```

| Befehl | Was er macht |
|---|---|
| `dicto new <name>` | Neues Projekt mit Start-App anlegen |
| `dicto dev [app.dicto]` | Entwicklungsserver mit Live-Reload (`--port 3000`) |
| `dicto build [app.dicto]` | Fertige `index.html` nach `./dist` bauen (`--out <ordner>`) |
| `dicto serve [app.dicto]` | App im echten Betrieb ausliefern (`--host`, `--port 8080`, `--data ./data`) |
| `dicto check [app.dicto]` | Nur auf Fehler prüfen |
| `dicto fmt [app.dicto]` | Einrückung und Leerzeilen aufräumen (`--check`: nur prüfen) |
| `dicto lsp` | Language Server für Editoren |

Die Meldungen folgen der Systemsprache. Mit `--lang de` oder `--lang en` (oder `DICTO_LANG`) wählst du selbst.

## Die Sprache in Kürze

```
remember count as 0                      # merken
keep todos as empty list                 # merken und im Browser speichern
remember servers from "servers.json"     # JSON laden

show heading "Hallo {name}!"             # anzeigen, mit Platzhaltern
show "Noch {number of todos} offen" in gray and small

show button "+1"                         # auf Klicks reagieren
when button is clicked:
    increase count

if todos is empty:                       # entscheiden
    show "Nichts zu tun"

for each server in servers where server is offline sorted by server.name:   # wiederholen
    show status with server

make status with server:                 # eigene Bausteine
    if server is online:
        show "läuft ✅" in green
    otherwise:
        show "nicht erreichbar ❌" in red and bold

check "https://example.com" as "Web"              # echte Server-Checks
show chart history with ms by name over checked   # Diagramme
show choice called prio from "niedrig", "hoch"    # Formularfelder (auch date, email, text area, required)
screen "Server/{name}":                  # Detailseiten: #/server/Mailserver
    show heading name

show grid:                               # Dashboards
    show stat "Online" with "{number of checks where online} / {number of checks}"

api "wetter" is "https://api.example.com/weather?q={city}" with key from env "WETTER_KEY"
remember wetter from api "wetter"        # echte APIs – der Schlüssel bleibt auf dem Server

screen "Notizen" with icon "📝":         # mehrere Seiten
    show button "Speichern"
    when button is clicked:
        send notes to "notes.json"       # speichern

every 30 seconds:                        # regelmäßig
    reload servers
```

Alles im Detail: **[Sprachreferenz](docs/sprache.md)**.

## Veröffentlichen

`dicto build` erzeugt eine statische `index.html` – die läuft auf jedem Webspace, GitHub Pages oder Netlify.

Mit kommen nur Dateien, die deine App wirklich benutzt: Bilder, das Icon, JSON-Daten, Links auf eigene Dateien und
Schriften oder Bilder aus dem `url(…)` im Theme, jeweils in ihrem Ordner. Ein Ordner `public/` kommt komplett mit,
und zwar ganz oben (gut für `robots.txt` oder Bilder, deren Name erst im Browser feststeht). Andere Dateien im
Projekt, etwa eine `package.json`, bleiben privat. `dicto dev` und `dicto serve` halten sich an dieselbe Regel.

Wenn deine App mit `send` **Daten speichert** oder **APIs** nutzt, nimm den eingebauten Server:

```bash
dicto serve app.dicto --host 0.0.0.0 --port 8080 --data ./data
```

Er ist bewusst streng: Er nimmt Daten nur für Adressen an, die in deiner App als `send … to "…"`
vorkommen, speichert sie im Datenordner, begrenzt Uploads auf 1 MB und 60 Speicherungen pro Minute, liefert nie
versteckte Dateien oder deinen Quelltext aus und sendet eine Hash-basierte Content-Security-Policy samt weiteren
Sicherheits-Headern. Server-Checks rufen nur die Adressen auf, die in deinem Programm stehen.

**APIs** laufen über denselben Server: Er liest Schlüssel aus Umgebungsvariablen, leitet nur die Methoden weiter, die
deine App benutzt, kodiert alle Platzhalter-Werte, folgt keinen Weiterleitungen und gibt Schlüssel nie an den Browser.
Starten mit gesetzten Schlüsseln, z.B. `WETTER_KEY=… dicto serve app.dicto`.

**Login:** Mit `DICTO_AUTH="name:passwort"` (oder `--auth name:passwort`) braucht alles – Seite, Daten, Checks und APIs –
eine Anmeldung. Bitte HTTPS davorschalten (z.B. nginx oder Caddy), weil das Passwort bei jeder Anfrage mitgeht.

**Docker:**

```bash
docker build -t dicto .
docker run -p 8080:8080 -v "$PWD:/app" -v dicto-data:/data dicto
```

## Editor

`editors/vscode` enthält eine VS-Code-Erweiterung: **Fehler schon beim Tippen** (auch über mehrere Dateien mit `use`),
**Formatieren** (*Dokument formatieren* oder beim Speichern), **Hover** (mit der Maus über eine Variable oder Liste
zeigt, woher sie kommt und was drin ist, auch den aktuellen Inhalt einer JSON-Datei), Syntax-Highlighting, `#`-Kommentare, automatisches
Einrücken nach `:` und Einklappen von Blöcken. Installieren über den
[VS Code Marketplace](https://marketplace.visualstudio.com/items?itemName=Geha-Projects.dicto-lang) (in der Erweiterungsansicht nach *Dicto* suchen);
jedes Release enthält sie außerdem als `.vsix`-Datei.

Dahinter steckt `dicto lsp`, ein normaler Language Server – damit klappt es auch in Neovim, Helix, Zed und anderen
LSP-Editoren. `dicto fmt` räumt Einrückung und Leerzeilen auf der Kommandozeile auf; `dicto fmt --check` schlägt in
der CI fehl, wenn etwas nicht formatiert ist.

## Wie es funktioniert

```
app.dicto ─▶ Lexer ─▶ Parser ─▶ Resolver ─▶ Codegen ─▶ index.html
             Zeilen &  Syntax-   Namen &      HTML + CSS + Runtime
             Blöcke    baum      Typen        (≈ 42 KB, ohne Abhängigkeiten)
```

Ein Überblick über die Dateien steht in der [englischen README](README.md#how-it-works),
Hinweise zum Mitmachen in [CONTRIBUTING.md](CONTRIBUTING.md).

## Lizenz

Wahlweise [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE).

Entwickelt von Gerhard Haschka in Wien 🇦🇹.
