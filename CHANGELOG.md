# Changelog

All notable changes to Dicto are listed here. Dicto follows [Semantic Versioning](https://semver.org/);
before 1.0, minor versions may change the language.

## [0.8.2] – jump targets, foldouts, copy, cleaner builds

### Language
- `copy name` copies a value to the clipboard. If that fails, a message appears and the following actions are skipped. Works without HTTPS too
- `show details "Are beginners welcome?":` folds out the content below on click, `open` starts it open. A native `<details>`, so keyboard and screen readers work, and a jump target to the question opens it
- `show image "guild.webp" described as "Our guild in front of Stormwind"`: a description for screen readers and search engines. Images without one count as decoration
- Jump targets: every heading can be reached with a link like `show link "Contact" to "#contact"`. The compiler checks that the target exists
- `description "Plan lunch with your team."`: a short description for search engines and link previews. `description` stays allowed as a name for your own variables and fields

### Heads up
- `dicto build`, `dev` and `serve` now only ship files the app uses. An image whose path is only known in the browser (`show image p.photo`) has to sit in `public/` now, `dicto build` points this out

### Fixes
- `dicto build` no longer copies every JSON, CSS and text file next to the app (a `package.json` ended up online). It copies what the app uses, keeps folders, and takes everything from `public/`. `dicto dev` and `dicto serve` deliver the same files
- Theme paths like `url(../fonts/a.woff2)` work when the theme sits in its own folder, and `dicto dev` reloads when it changes
- Links to `#something` no longer jump back to the top of the page. Only `#/…` changes the page, the back button returns to the previous jump target, and opening a page with `#contact` scrolls there

### Tools
- Browser tests for the runtime (`tests/browser`), run in CI

## [0.8.1] – hover, Marketplace, crates.io

### Tools
- Dicto is on crates.io: `cargo install dicto`. Releases publish there automatically
- VS Code extension 0.8.1: the icon shows the logo (0.8.0 had a broken image)
- The VS Code extension is in the VS Code Marketplace: search for *Dicto* in the Extensions view
- Hover in the editor: point at a variable, list, loop variable, input or component to see where it comes from and what's in it (fixed entries, fields of new entries, the current contents of a JSON file)

## [0.8.0] – charts, forms, detail pages, editor

### Language
- Counting days: `days until due`, `days since start` (whole days, negative once the date has passed)
- `icon "logo.svg"`: your own icon in the browser tab and in the sidebar (`.svg`, `.png`, `.ico`, `.webp`)
- Lists with fixed entries: `remember meals as "Veggie", "Fish", "Surprise me"` (also numbers: `keep primes as 2, 3, 5`)
- Reading lists: `first of meals`, `last of meals`, `item 2 of meals`; `total of prices`, `total hours of projects`,
  `average ms of checks`, `highest score of players`, `lowest of prices`
- Changing lists: `add x to the front of list`, `add x to list before item 2`, `set item 2 of list to x`,
  `remove item 2 from list`, `remove the first/last from list`, `remove all x from list`, `remove all todos where done`,
  `sort list` (also `by field`, `descending`), `reverse list`, `shuffle list`
- Charts: `show chart history with ms by name over checked` (lines, one per value of `name`, time axis) and
  `show bar chart projects with hours by title`; `where online` / `where name is x` filters entries
- Charts of whole numbers (votes, counts) only label whole numbers on their axis
- `add all checks to history` adds every entry of a list; `…, keeping the last 300` drops the oldest ones
- Form fields: `show text area`, `show date`, `show email`, `show choice … from "a", "b"` (or from a list),
  `required` – a button only runs when the required fields of its card are filled in (and emails look valid)
- Detail pages: `screen "Servers/{name}":` exists once per value (`#/servers/Mailserver`), with `name` as a variable;
  reach them with `show link "…" to page "Servers/{site.name}"` or `go to "Servers/{site.name}"`
- Page names in `go to` are no longer case-sensitive
- Themes: `theme "site.css"` adds your own stylesheet (allowed by the CSP via its hash, reloaded by `dicto dev`);
  `as "hero"` gives texts, headings, buttons, links, cards, grids and code blocks a CSS class (`is-hero`);
  `show link "…" to "…" as button` looks like a button; links next to each other share a row
- `show code:` shows the indented lines below as a code block with a copy button (kept as written, also by `dicto fmt`);
  text in backticks inside `show "…"` is shown as inline code

### Tools
- The VS Code extension uses vscode-languageclient 12 and needs VS Code 1.91 or newer
- A logo: the speaking d (`assets/logo/`), used in the README, the playground, the website and as the VS Code file icon
- `dicto lsp`: language server – errors while you type (across `use` files) and formatting, for any LSP editor
- `dicto fmt` / `dicto fmt --check`: consistent indentation (4 spaces), no trailing spaces, at most one blank line, keeps Windows line endings (CRLF)
- The VS Code extension now shows errors while typing and formats documents (it starts `dicto lsp`)

### Examples
- `examples/website` – the Dicto.rs website, written in Dicto with its own dark "forge" theme (fonts: Unbounded,
  Instrument Sans and Martian Mono, SIL Open Font License) live demos (todo list, poll with bar chart, signup form) and the complete documentation in 21 chapters,
  one detail page per chapter (`docs.dicto`)
- `examples/formular.dicto` – all form fields and validation

## [0.7.0] – APIs

### Language
- `api "name" is "https://…/{id}" with key from env "KEY"` – declare web APIs; the key can also go
  `as header "X-Api-Key"` or `as query "appid"` (default: `Authorization: Bearer …`)
- `remember x from api "name"` – loads through the server and reloads automatically when a placeholder variable changes
- New actions `update … at …` (PUT) and `delete … at …` (DELETE), next to `send … to …` (POST) – for APIs and plain addresses
- `… and remember answer as x` stores the answer; `send to api "x":` accepts a block of fields
- Placeholders in load addresses: `remember weather from "data/{city}.json"` (debounced while typing)
- `use "pages/overview"` splits an app into several files; errors point to the right file and line,
  `dicto dev` reloads when any of them changes
- TCP checks for servers without a website: `check "tcp://game.example.com:2593" as "Game server"`
- **Changed:** `delete` is no longer a synonym for `remove` – `delete x from list` explains the difference

### Runtime
- A failed request shows a notice and stops the remaining actions of that click (so nothing is removed locally
  that the API didn't delete); error texts include the API's own message when it sends one
- Outdated answers that arrive after newer ones are discarded
- Refreshing from a timer (`every …: reload …`) happens quietly – no loading bar flashing every few seconds

### Server
- API proxy at `/__dicto/api/NAME` in `dicto dev` and `dicto serve`: keys from environment variables (never sent
  to the browser or logged), only the methods the app uses, encoded placeholders, no redirects, 10 s timeout,
  5 MB answer limit, JSON or plain text only, 120 calls per minute and visitor, protected by the login
- Own small HTTP/1.1 server instead of `tiny_http`: fixes requests that could hang for several seconds when a page
  loaded many things at once; rejects `Transfer-Encoding` and conflicting `Content-Length` (request smuggling),
  limits headers, closes idle connections; unknown methods now get `405`
- Server check results are cached for 3 instead of 10 seconds, so dashboards can show live response times
- The `--threads` option of `dicto serve` is gone – every connection gets its own thread (max. 256)

## [0.6.0] – dashboards

### Language
- Dashboard building blocks: `show grid:`, `show stat "…" with …`, `show badge`, `show progress … of …`,
  `show table … with field, field as "Label"`
- Real server health checks: `check "https://…" as "Name"` fills the list `checks` (online, status, response time, problem)
- `accent teal`, `navigation left` (sidebar), `screen "…" with icon "🏠":`
- `notify "…"` (toast), `confirm "…"` (asks first; *Cancel* stops the action)
- `number of todos where done` / `where not done`, `text contains part`, `current time`, `current date`, `x is loading`

### Design
- New design system: sidebar layout, cards, key figure tiles, tables, badges, progress bars, toasts, dialogs,
  loading bar, light/dark theme with toggle, accent colors, mobile layout, reduced motion, skip link

### Security
- Hash-based Content Security Policy in every page and as a header – no `unsafe-inline`, no `unsafe-eval`
- `dicto serve`: login via `DICTO_AUTH` (constant-time check), 60 saves per minute and address, `Permissions-Policy`
- Server checks only request addresses written in the program, with timeouts and a 10-second cache

### Fixes
- Texts in `"…"` may now contain „German“ and “English” quotes
- Navigation works inside embedded previews

## [0.5.0] – first public release

### Language
- `page`, `language`, `remember`, `keep` (saved in the browser), `remember … from "file.json"`
- `show` texts with `{placeholders}`, `heading`, `button`, `input … with hint`, `checkbox … called` / `… for item.field`,
  `link … to`, `image`, `card:` with `title is`
- Colors and styles: `in red and bold`, `in gray, small`
- `when button is clicked:` / `when button "Label" is clicked:` with
  `add`, `add to list:` (entries with fields), `remove`, `clear`, `set`, `increase`/`decrease … by`, `toggle`,
  `reload`, `send … to`, `go to "Page"`, `go back`, `if`/`otherwise`
- Conditions in plain words: `is`, `is not`, `is empty`, `is greater than`, `is at least`, `server is online`, `and`/`or`/`not`
- Lists: `for each … in … where … sorted by … descending`, `number of …`
- Components: `make status with server:` and `show status with server`
- Pages: `screen "Name":` with automatic navigation and addresses (`#/name`)
- Timers: `every 30 seconds:`

### Tooling
- Friendly error messages in English and German with *did you mean …?*, up to 10 at once
- `dicto new`, `dev` (live reload that keeps the app's state), `build`, `serve` (production server), `check`
- Online playground: the compiler runs in the browser as WebAssembly
- VS Code extension with syntax highlighting
- Prebuilt binaries for Linux, macOS and Windows

### Security
- Links and images block `javascript:` and other dangerous addresses
- `dicto serve` only accepts data for addresses used in `send`, never serves hidden files or source code,
  limits uploads to 1 MB and sets security headers

## Before 0.5

Internal prototypes (0.1–0.3) under the working title “Rue”.
