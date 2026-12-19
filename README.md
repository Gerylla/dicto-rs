<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo/dicto-logo-dark.svg">
  <img src="assets/logo/dicto-logo-light.svg" alt="Dicto.rs" width="300">
</picture>

# Dicto.rs

**Write web apps the way you'd describe them.**

[![CI](https://github.com/Gerylla/dicto-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/Gerylla/dicto-rs/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Playground](https://img.shields.io/badge/try_it-playground-f0a866.svg)](https://gerylla.github.io/dicto-rs)

[Playground](https://gerylla.github.io/dicto-rs) · [Language guide](docs/language.md) · [Deutsch](README.de.md)

<a href="https://gerylla.github.io/dicto-rs"><img src="assets/demo.gif" alt="A few lines of Dicto typed in the playground, the app appears right next to them" width="800"></a>

</div>

```
page "My tasks"

keep todos as empty list

show heading "My tasks"
show input called new_todo with hint "What needs doing?"
show button "Add"
when button is clicked:
    add to todos:
        text is new_todo
        done is false
    clear new_todo

for each todo in todos sorted by todo.done:
    show checkbox todo.text for todo.done
```

That's a complete, working todo app. It remembers your tasks, sorts finished ones to the bottom
and crosses them out. Dicto compiles it into **a single HTML file** (about 42 KB, 14 KB compressed) that runs anywhere:
no framework, no build chain, no `node_modules`.

## Why Dicto?

More and more code is written with AI assistance, or generated outright. That makes one skill more important
than ever: **looking at code and seeing at once what it does.** Whoever ships an app is responsible for it,
no matter who or what typed it.

Modern web stacks make that hard. A single button that saves something touches a component, state, an event
handler, a fetch call and an API route, spread over several files and frameworks. Checking it means knowing
all of them. In Dicto, the code says what happens:

```
show button "Save"
when button is clicked:
    send notes to "notes.json"
    notify "Saved" in green
```

Anyone can read that and judge whether it is right: the person who asked for the feature, a reviewer,
or you six months later. Code you can check at a glance keeps you in control of your app.
Everything else in Dicto follows from that:

- **Reads like a description.** `show`, `remember`, `when button is clicked`, `for each … where … sorted by …`.
  If you can describe it, you can build it.
- **Errors that talk like a person.** Typos get a *“did you mean …?”*, habits from other languages are
  recognized (`print`, `let`, `else`, `=` …), and you see up to 10 problems at once – in English or German.
- **Small and fast.** The compiler is written in Rust, the output is one self-contained HTML file with a
  tiny runtime that only updates what changed.
- **Batteries included.** Pages with a sidebar, components, lists with filters and sorting, data that
  stays in the browser, loading and saving JSON, timers – and a production server.
- **Dashboards out of the box.** Key figure tiles, tables, badges, progress bars, a responsive grid,
  light and dark theme – and real server health checks with `check "https://…" as "Name"`.
- **Secure by default.** Strict Content Security Policy (no inline code except Dicto's own, verified by hash),
  blocked `javascript:` links, a production server with login, upload limits and an allow-list for saving.

```
  × I don't know the command `shwo`. Did you mean `show`?
   ╭─[app.dicto:3:1]
 2 │
 3 │ shwo "Hello"
   · ──┬─
   ·   ╰── did you mean `show`?
   ╰────
```

## Try it

The fastest way is the **[online playground](https://gerylla.github.io/dicto-rs)** – the real compiler,
running in your browser as WebAssembly.

## Install

**Prebuilt binaries** for Linux, macOS and Windows are attached to every
[release](https://github.com/Gerylla/dicto-rs/releases). Download, unpack, put `dicto` on your `PATH`.

**With Rust** (1.88 or newer):

```bash
cargo install dicto
```

## Quick start

```bash
dicto new my-app
cd my-app
dicto dev            # http://localhost:3000 – reloads when you save, keeps your app's state
```

| Command | What it does |
|---|---|
| `dicto new <name>` | Create a project with a starter app |
| `dicto dev [app.dicto]` | Dev server with live reload (`--port 3000`) |
| `dicto build [app.dicto]` | Build the finished `index.html` into `./dist` (`--out <dir>`) |
| `dicto serve [app.dicto]` | Serve the app in production (`--host`, `--port 8080`, `--data ./data`) |
| `dicto check [app.dicto]` | Only check for errors |
| `dicto fmt [app.dicto]` | Tidy up indentation and blank lines (`--check`: only check) |
| `dicto lsp` | Language server for editors |

Messages follow your system language. Use `--lang en` or `--lang de` (or `DICTO_LANG`) to choose.

## A tour of the language

**Remember things**

```
remember count as 0
remember name as ""
remember servers from "servers.json"     # load JSON
keep todos as empty list                 # like remember, but stays saved in the browser
```

**Show things** – texts can contain placeholders:

```
show heading "Hello {name}!"
show "You have {number of todos} tasks." in gray and small
show input called name with hint "Your name"
show checkbox "Dark mode" called dark
show link "Docs" to "https://example.com"
show image "logo.png"
```

**React to clicks**

```
show button "+1"
when button is clicked:
    increase count

show button "Reset" in red
when button "Reset" is clicked:
    set count to 0
```

**Decide and repeat**

```
if todos is empty:
    show "Nothing to do"
otherwise if number of todos is greater than 5:
    show "That's a lot!"

for each server in servers where server is offline sorted by server.name:
    show card:
        title is server.name
        show "{server.host} is unreachable" in red
```

**Components** – describe once, use everywhere:

```
make status with server:
    if server is online:
        show "running ✅" in green
    otherwise:
        show "unreachable ❌" in red and bold

for each server in servers:
    show status with server
```

**Dashboards**

```
accent indigo
navigation left

check "https://example.com" as "Website"
check "https://api.example.com" as "API"

screen "Overview" with icon "🏠":
    show grid:
        show stat "Online" with "{number of checks where online} / {number of checks}"
        show stat "Open tasks" with number of todos where not done
    show table checks with name, ms as "Response (ms)", problem

every 30 seconds:
    reload checks
```

**Web APIs – keys stay on the server**

```
api "weather" is "https://api.openweathermap.org/data/2.5/weather?q={city}" with key from env "WEATHER_KEY" as query "appid"
api "todo" is "https://api.example.com/todos/{id}" with key from env "TODO_KEY"

remember city as "Vienna"
remember weather from api "weather"      # reloads when `city` changes
show "{weather.name}: {weather.main.temp} °C"

show button "Delete"
when button is clicked:
    delete todo at api "todo"            # DELETE …/todos/{todo.id} – stops here if it fails
    remove todo from todos
```

**Forms, charts and detail pages**

```
show card:
    show input called name with hint "Name" required
    show email called mail required
    show choice called prio from "low", "medium", "high"
    show date called due
    show button "Send"                    # only runs when the card's required fields are filled in
    when button is clicked:
        add to requests:
            name is name
            due is due

show chart history where online with ms by name over checked

screen "Servers/{name}":                  # one page per server: #/servers/Mailserver
    show heading name
```

**Pages, saving and timers**

```
screen "Notes":
    show button "Save"
    when button is clicked:
        send notes to "notes.json"

screen "About":
    show button "Back"
    when button is clicked:
        go to "Notes"

every 30 seconds:
    reload servers
```

The complete reference is in the **[language guide](docs/language.md)**.

## Deploy

`dicto build` produces a static `index.html` – host it anywhere (GitHub Pages, Netlify, any web server).

Only files your app actually uses come along: images, the icon, JSON data, links to your own files and fonts or
images from the theme's `url(…)`, each in its folder. Everything in a folder `public/` comes along as a whole, at the
top level (good for `robots.txt` or images whose name is only known in the browser). Other files in the project,
like a `package.json`, stay private. `dicto dev` and `dicto serve` follow the same rule.

If your app **saves data** with `send` or uses **APIs**, use the built-in production server:

```bash
dicto serve app.dicto --host 0.0.0.0 --port 8080 --data ./data
```

It is deliberately strict: it only accepts data for addresses that literally appear in a
`send … to "…"` of your app, stores them in the data folder, limits uploads to 1 MB and 60 saves per minute,
never serves hidden files or your source, and sends a hash-based Content Security Policy and other security headers.
Server checks only ever request the addresses written in your program.

**APIs** run through the same server: it reads keys from environment variables, only forwards the methods your app
uses, encodes all placeholder values, never follows redirects and never hands a key to the browser. Start it with the
keys set, e.g. `WEATHER_KEY=… dicto serve app.dicto`.

**Login:** set `DICTO_AUTH="name:password"` (or `--auth name:password`) and everything – page, data, checks and APIs –
requires a login. Use HTTPS in front of it (e.g. nginx or Caddy), since passwords are sent with every request.

**Docker:**

```bash
docker build -t dicto .
docker run -p 8080:8080 -v "$PWD:/app" -v dicto-data:/data dicto
```

## Editor support

`editors/vscode` contains a VS Code extension: **errors while you type** (across files joined with `use`),
**formatting** (*Format Document* or format on save), **hover** (point at a variable or list to see where it comes
from and what's in it, including the current contents of a JSON file), syntax highlighting, `#` comments, auto-indent after `:` and
code folding. Install it from the [VS Code Marketplace](https://marketplace.visualstudio.com/items?itemName=Geha-Projects.dicto-lang) (search for *Dicto* in the Extensions view);
each release also ships it as a `.vsix` file.

Under the hood it runs `dicto lsp`, a standard language server – so Neovim, Helix, Zed and other LSP editors work too
(see `editors/vscode/README.md`). `dicto fmt` tidies up indentation and blank lines from the command line;
`dicto fmt --check` fails in CI if something isn't formatted.

## How it works

```
app.dicto ─▶ lexer ─▶ parser ─▶ resolver ─▶ codegen ─▶ index.html
             lines &   syntax     names &      HTML + CSS + runtime
             blocks    tree       types        (≈ 42 KB, no dependencies)
```

| Part | File |
|---|---|
| Lines, indentation → blocks | `src/lexer.rs` |
| Commands → syntax tree | `src/parser.rs`, `src/ast.rs` |
| Name and type checks, collected errors | `src/resolve.rs` |
| Error messages and *did you mean?* | `src/diag.rs`, `src/i18n.rs` |
| HTML output | `src/codegen.rs` |
| Browser runtime (state → keyed DOM diffing) | `runtime/dicto.js` |
| Dev and production server, API proxy | `src/server.rs`, `src/proxy.rs` |
| Small strict HTTP/1.1 server | `src/http.rs` |
| Playground (compiler as WebAssembly) | `src/wasm.rs`, `playground/` |

## Status

Dicto is young. The language is usable and tested, but its syntax may still change before 1.0.
Ideas and bug reports are very welcome – see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.

Created by Gerhard Haschka in Vienna 🇦🇹.
