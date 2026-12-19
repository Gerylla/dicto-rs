# The Dicto language

[Deutsch](sprache.md) · [Back to the README](../README.md)

This describes Dicto 0.8.2. `dicto --version` shows which one you have, `cargo install dicto` gets the newest.

A Dicto app is a single `.dicto` file. Every line starts with a command. Lines that end with `:`
open a block; everything indented below belongs to it (4 spaces are recommended). `#` starts a comment.

```
page "Hello"                 # a command

show button "Click"          # a command …
when button is clicked:      # … and a block
    increase clicks          # inside the block
```

Keywords are not case-sensitive. Names (of variables, components, fields) are.

---

## Contents

1. [The app](#1-the-app)
2. [Remembering things](#2-remembering-things)
3. [Values and expressions](#3-values-and-expressions)
4. [Showing things](#4-showing-things)
5. [Colors and styles](#5-colors-and-styles)
6. [Reacting to clicks](#6-reacting-to-clicks)
7. [Conditions](#7-conditions)
8. [Lists](#8-lists)
9. [Components](#9-components)
10. [Pages](#10-pages)
11. [Loading and saving data](#11-loading-and-saving-data)
12. [APIs](#12-apis)
13. [Timers](#13-timers)
14. [Dashboards](#14-dashboards)
15. [Server checks](#15-server-checks)
16. [Reserved words](#16-reserved-words)

---

## 1. The app

| Command | Meaning |
|---|---|
| `page "My app"` | Title of the app (browser tab) |
| `description "Plan lunch with your team."` | Short description of the app. Search engines show it below the title, and chat apps show it in link previews. One or two sentences are enough. |
| `language "de"` | Language of the app: sets `<html lang>` and the language of built-in texts (yes/no, load errors). Without it, the visitor's browser language is used. |
| `accent teal` | Accent color: `indigo` (default), `blue`, `teal`, `green`, `orange`, `red`, `pink`, `purple`, `gray` |
| `navigation left` | Show the pages in a sidebar instead of tabs on top (`navigation top`) |
| `icon "logo.svg"` | Icon in the browser tab and, with `navigation left`, in the sidebar. An `.svg`, `.png`, `.ico` or `.webp` file in the project folder; `dicto build` copies it along. |

All of these belong at the top of the file. Every app has a light and a dark theme; it follows the system
and can be switched with the button next to the navigation.

### Several files

Larger apps can be split up. `use` includes another file – the path is relative to the current file, `.dicto` is optional:

```
page "My dashboard"
navigation left

use "servers"              # servers.dicto: checks and their components
use "pages/overview"       # one file per page – in this order in the navigation
use "pages/tasks"
```

- The main file comes first, then every included file in the order of the `use` lines. Each file is included only once.
- Included files must be in the project folder (or below it); they can use everything from the other files.
- Error messages point to the right file and line, and `dicto dev` reloads when any of the files changes.
- `use` starts at the beginning of a line. The playground has only one file, so `use` doesn't work there.

## 2. Remembering things

```
remember count as 0
remember name as ""
remember dark as false
remember todos as empty list
remember meals as "Veggie", "Fish", "Surprise me"
remember servers from "servers.json"
keep todos as empty list
```

- `remember` creates a variable. Its value lives as long as the page is open.
- `keep` does the same, but the value **stays saved in the browser** (localStorage) – reload the page and it's still there.
- `remember … from "file.json"` loads JSON when the app starts. Until it has arrived, the value is an empty list.
- Input fields (`show input called x`) and checkboxes (`show checkbox … called x`) create their variable automatically.

All `remember` and `keep` lines go at the top level (not indented).

## 3. Values and expressions

| Kind | Examples |
|---|---|
| Numbers | `0`, `42`, `3.5` |
| Texts | `"Hello"`, `„Hallo“` (German quotes work too) |
| Yes/no | `true`, `false` (also `yes`, `no`) |
| Empty | `empty list`, `nothing` (empty text) |
| Lists | `"Veggie", "Fish", "Surprise me"`, `2, 3, 5` (after `remember … as`) |
| Variables | `count`, `server.name`, `todo.done` |
| Length | `number of todos`, `count of todos` |
| Entries of a list | `first of meals`, `last of meals`, `item 2 of meals` (counted from 1) |
| Sums and averages | `total of prices`, `total hours of projects`, `average ms of checks`, `highest score of players`, `lowest of prices` |
| Counting with a condition | `number of todos where done`, `number of checks where not online` |
| Date and time | `current time` (e.g. 14:05), `current date` – kept up to date automatically |
| Days to a date | `days until due`, `days since start` – whole days, negative once the date has passed (`due` from `show date called due`, or e.g. `"2026-12-24"`) |
| Arithmetic | `price * 2`, `a + b`, `(a + b) / 2` |

**Placeholders in texts.** Anything in `{…}` is calculated and inserted:

```
show "Hello {name}, you have {number of todos} tasks."
show "Total: {price * amount} €"
```

Write `{{` for a literal `{`.

`+` adds numbers and joins texts. Yes/no values are shown as *yes*/*no* (or *ja*/*nein*).

## 4. Showing things

| Command | Result |
|---|---|
| `show "Text"` | Paragraph (also `show text "…"`, or any value: `show count`) |
| `show heading "Title"` | Heading |
| `show button "Save"` | Button – see [Reacting to clicks](#6-reacting-to-clicks) |
| `show input called name` | Text field; whatever is typed ends up in `name` |
| `show input called name with hint "Your name"` | … with a hint in the empty field |
| `show checkbox "Dark mode" called dark` | Checkbox; `dark` is `true` or `false` |
| `show checkbox todo.text for todo.done` | Checkbox bound to a field of a list entry |
| `show link "Docs" to "https://example.com"` | Link |
| `show image "logo.png"` | Image |
| `show image "guild.webp" described as "Our guild in front of Stormwind"` | Image with a description for screen readers and search engines. Without one, an image counts as decoration and screen readers skip it. |
| `show card:` | Card; its content is indented below. Inside, `title is …` sets the title. |
| `show details "Are beginners welcome?":` | A line to click on, the content indented below folds out. With `open` it starts open. Good for an FAQ, and keyboard and screen readers handle it out of the box. |
| `show status with server` | Your own component – see [Components](#9-components) |
| `show code:` | Code block with a copy button – the indented lines below are shown exactly as written |

Text in backticks inside `show "…"` is shown as code: ``show "Run `dicto dev` to start."``. To show a literal `{` or `}`,
write it twice: `"{{name}}"`.

Input fields, buttons and checkboxes that follow each other are placed in one row automatically.
Pressing Enter in an input field presses the next button.

### Jump targets

Every heading is a jump target. Its name comes from the text: lowercase, umlauts written out, spaces and
punctuation become `-`. So a link can jump down the page:

```
show link "Contact" to "#contact"
show link "About us" to "#about-us"

show heading "About us"
…
show heading "Contact"
```

- Card titles count too. If the same heading appears twice, the second one is `#faq-2`.
- `#top` leads back to the top of the page.
- The compiler checks the links: `"#contct"` gives an error with a suggestion.
- A jump target stays on the current page, and the browser's back button works as usual.
  Page changes use `to page "…"` (see [Pages](#10-pages)).
- In a reaction it works the same way: `go to "#contact"`.

### Form fields

| Command | Result |
|---|---|
| `show text area called note with hint "Notes"` | Multi-line text (`Ctrl+Enter` presses the next button) |
| `show date called due` | Date picker; `due` holds e.g. `2026-12-24` |
| `show email called mail` | Email field – a button only runs if the address looks valid |
| `show choice called prio from "low", "medium", "high"` | Drop-down list; without a hint the first option is preselected |
| `show choice called server from servers with hint "Pick a server"` | … with the options from a list |
| `… required` | Must be filled in, e.g. `show input called name with hint "Name" required` |

A button checks the required fields **of its own card** (or, outside of cards, the fields that aren't in a card)
before its actions run. Missing fields are outlined in red, the first one gets the focus and a notice says what's missing.

For safety, links and images only accept `http(s)`, relative addresses, `mailto:`/`tel:` (links)
and raster `data:image/…` (images). Anything else (like `javascript:`) is blocked.

## 5. Colors and styles

The look of an app comes from three layers. Each one sits above the one before and wins where both say something.

1. **The built-in design.** The compiler puts a finished stylesheet into every app, with a light and a dark theme
   that follow the system (the button next to the navigation switches). Every element gets a fixed CSS class, see the
   table at the end of this chapter.
2. **Settings in Dicto.** `accent teal` and `navigation left` at the top of the file, `in green`, `bold` or `small` on
   single elements. Enough for most apps, no CSS needed.
3. **Your own theme.** `theme "site.css"` adds your stylesheet after the built-in one, so your rules win. With
   `as "hero"` you give elements names you can style.

The `.dicto` file says *what* is on the page, the design decides how it looks. That keeps the code short and readable.

### Colors and emphasis

Add `in …` to texts, headings and buttons:

```
show "Saved" in green
show "Error" in red and bold
show "Note" in gray, small
show button "Delete" in red
```

- Colors: `green`, `red`, `blue`, `orange`, `gray`, `purple`, `yellow`, `pink`
- Styles: `bold`, `italic`, `small`, `big`, `crossed`
- `show link "Get started" to page "Start" as button` – a link that looks like a button

### Your own look: themes

For a look of your own, add a stylesheet and give elements names with `as "…"`:

```
theme "site.css"

show "Write web apps the way you'd describe them." as "hero"
show card as "pricing":
    title is "Pro"
```

- `as "hero"` adds the CSS class `is-hero` (texts, headings, buttons, links, cards, grids, `show code`).
  Names use lowercase letters, digits and `-`.
- `theme "site.css"` is built into the page and allowed by its Content-Security-Policy – no `unsafe-inline` needed.
  Fonts and images it loads with `url(…)` come along, also from other folders (`url(../fonts/a.woff2)`).
- The built-in colors are CSS variables (`--bg`, `--surface`, `--ink`, `--muted`, `--line`, `--accent`, …) – override
  them in your theme, also for dark mode (`:root[data-theme=dark]`).
- `dicto dev` reloads when the stylesheet changes. `examples/website` is a complete example.

A small theme:

```css
:root { --accent: #ff4d8d; --r: 4px; }               /* new accent color, sharper corners */
:root[data-theme=dark] { --bg: #07060b; }            /* darker background in dark mode */
.dicto-text.is-hero { font-size: 3rem; font-weight: 700; }
.dicto-card.is-pricing { border: 2px solid var(--accent); }
```

### CSS classes of the built-in elements

| Element | Class |
|---|---|
| `show "…"` | `dicto-text` |
| `show heading` | `dicto-heading` |
| `show button` | `dicto-button` |
| `show link` | `dicto-link` |
| `show input`, `email`, `date`, `choice`, `textarea` | `dicto-input` |
| `show checkbox` | `dicto-check` |
| `show card` | `dicto-card` |
| `show details` | `dicto-details`, the line to click `dicto-summary`, the content `dicto-details-body` |
| `show grid` | `dicto-grid` |
| `show stat` | `dicto-stat` (with `dicto-stat-label`, `dicto-stat-value`) |
| `show badge` | `dicto-badge` |
| `show table` | `dicto-table` |
| `show progress` | `dicto-progress` |
| `show chart …` | `dicto-chart` |
| `show image` | `dicto-image` |
| `show code` | `dicto-code` |
| Navigation | `dicto-topnav` (top) or `dicto-sidebar` (left), links `dicto-nav-link` |
| Page content | `dicto-main` |
| `notify` | `dicto-toast` |

On top of that, `as "name"` adds `is-name`, `in green` adds `c-green` and `bold` adds `c-bold`.
The accent color sits on `<html data-accent="…">`, light or dark mode on `<html data-theme="…">`.

## 6. Reacting to clicks

```
show button "+1"
when button is clicked:
    increase count
```

`when button is clicked:` belongs to the **last button above it in the same block**.
With several buttons, name the one you mean: `when button "Reset" is clicked:`.

Inside `when` you can only **change** things – what is shown updates automatically:

| Action | Meaning |
|---|---|
| `set count to 5` | Set a value |
| `increase count` / `decrease count by 2` | Change a number (by 1 if no `by`) |
| `toggle dark` | Flip yes/no |
| `clear name` | Empty it (text → `""`, number → `0`, list → empty) |
| `add new_todo to todos` | Add to a list (empty texts are ignored) |
| `add to todos:` + indented `field is value` lines | Add an entry with several fields |
| `remove todo from todos` | Remove from a list |
| `sort meals`, `reverse meals`, `shuffle cards` | Reorder a list – see [Lists](#8-lists) |
| `reload servers` | Load data again (`remember … from`) |
| `send notes to "notes.json"` | Send as JSON (POST) – see [Saving](#11-loading-and-saving-data) |
| `go to "About"` / `go back` | Switch page / go back |
| `notify "Saved ✓" in green` | Short message in the corner |
| `copy name` | Copies a value to the clipboard (`copy name to clipboard` works too). If that fails, a message appears and the following actions are skipped. |
| `confirm "Really delete?"` | Asks first – if the answer is *Cancel*, nothing after it happens |
| `if …:` / `otherwise:` | Decide (see below) |

Fields of list entries can be changed too: `toggle todo.done`, `set item.count to 0`.
Variables from `for each` and component values can't be replaced as a whole.

## 7. Conditions

```
if count is greater than 5:
    show "That's a lot"
otherwise if count is 0:
    show "Nothing yet"
otherwise:
    show "{count}"
```

| Condition | Meaning |
|---|---|
| `a is b` / `a is not b` | Equal / not equal (texts ignore case) |
| `a is greater than b`, `a is less than b` | Comparison (also `bigger`, `more`, `smaller`, `fewer`) |
| `a is above b`, `a is below b` | Same, shorter |
| `a is at least b`, `a is at most b` | ≥ and ≤ |
| `a > b`, `a < b`, `a >= b`, `a <= b`, `a == b`, `a != b` | Short forms |
| `x is empty` | Empty text, empty list, nothing |
| `text contains part` | Text contains a part (ignores case) – or a list contains an element |
| `servers is loading` | Data from `remember … from` is being loaded right now |
| `a and b`, `a or b`, `not a` | Combine |

**Properties.** `server is online` is true if `server.online` is true **or** if `server.status`
(or `state`/`type`) is `"online"`. If `online` is the name of a variable, it's a normal comparison instead.

`if` works both for showing things and inside `when`.

## 8. Lists

A list with fixed entries is written with commas:

```
remember meals as "Veggie", "Fish", "Surprise me"

show choice called meal from meals
for each m in meals:
    show m
```

It's an ordinary list: `add "Pasta" to meals` adds to it, `meals contains "Fish"` checks it,
`number of meals` counts it.

**Reading.** Positions are counted from 1. A position that doesn't exist gives *nothing*.

| Expression | Result |
|---|---|
| `first of meals`, `last of meals` | The first / last entry (also `the first item of meals`) |
| `item 2 of meals` | The second entry |
| `number of meals` | How many entries there are |
| `meals contains "Fish"` | Whether the list holds the value |
| `total of prices` / `total hours of projects` | Sum of the numbers, or of a field of every entry (`sum` works too) |
| `average of prices`, `highest of prices`, `lowest of prices` | Average, largest and smallest number (also with a field: `average ms of checks`) |

**Changing.** Inside `when`:

| Action | Result |
|---|---|
| `add "Pasta" to meals` | Adds at the end |
| `add "Soup" to the front of meals` | Adds at the start |
| `add "Soup" to meals before item 2` | Adds at position 2; the rest moves back |
| `set item 2 of meals to "Soup"` | Replaces the second entry |
| `remove "Fish" from meals` | Removes the first entry that equals the value |
| `remove all "Fish" from meals` | Removes every entry that equals the value |
| `remove item 2 from meals` | Removes the second entry |
| `remove the first from meals`, `remove the last from meals` | Removes the first / last entry |
| `remove all todos where done` | Removes every entry with that property (`where not done`, `where room is "Kitchen"`) |
| `clear meals` | Empties the list |
| `sort meals` / `sort meals descending` | Sorts the list itself |
| `sort todos by text` | Sorts entries by a field |
| `reverse meals` | Reverses the order |
| `shuffle cards` | Puts the entries in random order |

`add to the front of todos:` and `add to todos before item 2:` also work with a block of fields.

```
for each todo in todos:
    show todo.text
```

Filter and sort:

```
for each server in servers where server is offline sorted by server.name:
    …
for each todo in todos sorted by todo.done:          # unfinished first
for each score in scores sorted by score.points descending:
```

Sorting compares numbers by size, texts alphabetically (`a2` before `a10`) and puts *no* before *yes*.

Entries with fields:

```
when button is clicked:
    add to todos:
        text is new_todo
        done is false
```

Each entry gets its own checkbox, button and so on. Lines in a `for each` block are laid out in one row
when they are only texts, buttons, checkboxes and links.

## 9. Components

```
make status with server:
    if server is online:
        show "running" in green
    otherwise:
        show "down" in red

show status with server
```

- `make name:` (without a value) or `make name with value:`.
- A component sees only its own value and the variables from `remember`/`keep`.
- Components can stand anywhere in the file and can use other components.

## 10. Pages

```
show heading "My app"          # shown on every page

screen "Start":
    show "Welcome"
    show button "Settings"
    when button is clicked:
        go to "Settings"

screen "Settings":
    show checkbox "Dark mode" called dark
```

- From two pages on, a navigation bar appears automatically.
- Each page has its own address: `#/start`, `#/settings` (umlauts become `ae`, `oe`, `ue`). The browser's back button works.
- The first page is shown by default. Page names are not case-sensitive in `go to`.

### Detail pages

A page with a placeholder in its name exists once per value – e.g. one page per server:

```
screen "Servers":
    for each site in checks:
        show link site.name to page "Servers/{site.name}"

screen "Servers/{name}":
    show link "← All servers" to page "Servers"
    for each site in checks where site.name is name:
        show heading site.name
        show site.url in gray
```

- On the page, the placeholder is a variable (`name`). The address is `#/servers/Mailserver` – it can be bookmarked and shared.
- Detail pages don't appear in the navigation; while one is open, its main page (`Servers`) stays highlighted.
- Get there with `show link "…" to page "Servers/{site.name}"` or the action `go to "Servers/{site.name}"`.

## 11. Loading and saving data

```
remember notes from "notes.json"

show button "Save"
when button is clicked:
    send notes to "notes.json"
```

- `remember … from` loads JSON (GET). If it fails, a notice appears at the top of the app.
- `send … to` sends a value as JSON (POST), `update … at` replaces it (PUT). Later actions in the same `when` wait
  for the answer – and are skipped if the request fails.
- **During development** (`dicto dev`), `send` writes straight into the `.json` file next to your `.dicto` file.
- **In production**, `dicto serve` stores the data in its data folder – but only for addresses that
  literally appear in a `send … to "…"` or `update … at "…"` of your app. A static host needs your own endpoint that accepts POST.

### Which files come along

`dicto build` copies, and `dicto dev` and `dicto serve` deliver, only the files your app uses:

- `icon "…"`, `show image "…"`, `remember … from "….json"` and links to your own files (`show link "Plan" to "plan.pdf"`)
- fonts and images from `url(…)` in your theme
- with a placeholder and a fixed folder, the whole folder with that ending: `show image "photos/{p.name}.webp"` takes all
  `photos/*.webp`

Everything in a folder `public/` next to the app comes along as a whole and ends up at the top level, so
`public/robots.txt` becomes `/robots.txt`. Put files there whose name is only known in the browser
(`show image p.photo`). Everything else stays private, also a `package.json` or notes in the project folder.
`dicto build` warns about images that are used but missing.

## 12. APIs

Real web APIs go through the Dicto server. Address and key stay there – the browser only ever sees the API's name.

```
api "weather" is "https://api.openweathermap.org/data/2.5/weather?q={city}&units=metric" with key from env "WEATHER_KEY" as query "appid"
api "todos" is "https://api.example.com/todos?user={user}" with key from env "TODO_KEY"
api "todo" is "https://api.example.com/todos/{id}" with key from env "TODO_KEY"

remember city as "Vienna"
remember weather from api "weather"
remember user as 1
remember todos from api "todos"
show input called new_title with hint "Title"          # reloads whenever `city` changes

for each todo in todos:
    show checkbox todo.title for todo.done
    show button "Save"
    when button is clicked:
        update todo at api "todo"              # PUT  …/todos/{todo.id}
    show button "Delete"
    when button is clicked:
        confirm "Really delete?"
        delete todo at api "todo"              # DELETE
        remove todo from todos

show button "New"
when button is clicked:
    send to api "todos" and remember answer as created:      # POST
        title is new_title
        done is false
    add created to todos
```

**Declaring** – `api "name" is "https://…"` at the top of the file:

| Part | Meaning |
|---|---|
| `{city}` | Placeholder. Only allowed after the host (`https://host/…`), so nobody can redirect the request elsewhere. |
| `with key from env "NAME"` | The server reads the key from this environment variable and sends it as `Authorization: Bearer …` |
| `… as header "X-Api-Key"` | … or in its own header |
| `… as query "appid"` | … or as a query parameter |

**Using** –

| Command | HTTP | Placeholders come from |
|---|---|---|
| `remember x from api "name"` | GET | variables of the same name; reloads when they change |
| `send value to api "name"` | POST | the sent entry's fields, otherwise variables |
| `update value at api "name"` | PUT | the sent entry's fields (e.g. `{id}` → `todo.id`), otherwise variables |
| `delete value at api "name"` | DELETE | the entry's fields, otherwise variables |
| `… and remember answer as x` | | stores the API's answer in `x` (JSON, otherwise text) |

`send`, `update` and `delete` also work with a block of fields (`send to api "todos":` + `title is …`) and with plain
addresses (`update note at "notes.json"`). Addresses in `remember … from "…"` may contain placeholders too:
`remember weather from "data/{city}.json"`.

**If something goes wrong** (no connection, the API answers with an error), a notice appears at the top of the app and
the remaining actions of that click are **not** carried out – so `remove todo from todos` only happens once the API
confirms the delete. While a placeholder is empty, nothing is loaded.

**Security** – the server

- only forwards the methods your app actually uses (a `remember` allows GET, an `update` allows PUT, …) – everything else gets `405`,
- encodes every placeholder value, never follows redirects and only passes JSON or plain text back (max. 5 MB, 10 s timeout),
- never logs or returns keys; a missing key is reported at startup,
- counts API calls in `dicto serve`: at most 120 per minute and visitor; the login (`DICTO_AUTH`) protects them too.

APIs need `dicto dev` or `dicto serve`; in a static build and in the playground they report that a server is missing.

## 13. Timers

```
every 30 seconds:
    reload servers

every minute:
    increase uptime
```

Units: `seconds`, `minutes`, `hours` (singular works too). At most once per second.

## 14. Dashboards

```
show grid:
    show stat "Online" with "{number of checks where online} / {number of checks}"
    show stat "Open tasks" with number of todos where not done
    show stat "Done" with number of todos where done in green

show badge "beta" in purple
show progress done of total in green          # without `of`: out of 100
show table servers with name, host as "Address", ms as "Response (ms)"
```

| Command | Result |
|---|---|
| `show grid:` | Puts its content in columns that adapt to the screen width |
| `show stat "Label" with value` | Key figure tile |
| `show badge "text"` | Small colored label |
| `show progress value of max` | Progress bar with percentage |
| `show table list with field, field as "Label"` | Table; without `as`, the field name becomes the heading |

Pages can have icons: `screen "Server" with icon "🖥":`. Together with `navigation left` they make a sidebar
that turns into a compact top bar on phones.

### Charts

```
remember history as empty list

every 5 seconds:
    reload checks
    add all checks to history, keeping the last 300      # keep the most recent 300 entries

show chart history where online with ms by name over checked
show bar chart projects with hours by title
```

| Part | Meaning |
|---|---|
| `show chart list with field` | Line chart of a number field, in list order |
| `… by name` | One line per value of `name`, with a legend showing the latest value |
| `… over checked` | Horizontal axis from a field – times (milliseconds since 1970, like `checked`) are shown as clock times |
| `… where online` / `where not done` / `where name is server` | Only these entries |
| `show bar chart list with field by label` | Bar chart, labelled by a field |
| `… in green` | Color (otherwise the accent color and a palette) |

`add all xs to list` adds every entry of `xs` one by one; `…, keeping the last 300` drops the oldest entries
so the list doesn't grow forever. Charts are drawn as SVG at their real width, so the text stays readable in small cards.

## 15. Server checks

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

The **server** (`dicto dev` or `dicto serve`) requests these addresses and reports back. Every `check` creates an
entry in the list `checks` with the fields `name`, `url`, `online`, `status` (HTTP code), `ms` (response time) and
`problem` (e.g. *Timeout*, *Connection refused*, *Server error 500* – in the app's language).

- Only addresses written in the program are checked – never addresses sent by a visitor.
- Results are cached for 3 seconds, so many open dashboards don't flood your servers – no matter how many people
  are watching, each address is requested at most once every 3 seconds. `every 5 seconds: reload checks` gives you a
  live view; refreshing from a timer happens quietly in the background, without the loading bar.
- An address counts as online if it answers with a status below 500.
- Servers without a website (game servers, databases, SSH …) are checked with `check "tcp://host:port" as "Name"`:
  online means a connection could be opened. `status` stays empty, `ms` is the connection time.
- A static build (`dicto build`) has no server, so checks don't work there.

## 16. Reserved words

These words have a meaning in Dicto and can't be used as names:

`page` `language` `accent` `navigation` `theme` `icon` `check` `use` `remember` `keep` `make` `every` `screen` `show` `when` `for` `if` `otherwise`
`api` `add` `remove` `clear` `set` `increase` `decrease` `toggle` `sort` `reverse` `shuffle` `reload` `send` `update` `delete` `go` `notify` `confirm`
`is` `are` `not` `and` `or` `than` `greater` `bigger` `larger` `more` `less` `smaller` `fewer`
`above` `over` `below` `under` `at` `empty` `true` `false` `yes` `no` `nothing` `the`
`in` `to` `from` `by` `as` `of` `called` `named` `with` `where` `sorted` `ordered` `descending` `reversed`
`contains` `includes` `current`
