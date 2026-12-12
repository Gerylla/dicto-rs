// Beispiele für den Playground – jeweils auf Englisch und Deutsch.
// `files` sind virtuelle Dateien, die `remember … from` lesen und `send … to` beschreiben kann.

const servers = [
  { name: "Web", host: "example.com", role: "Nginx", status: "online" },
  { name: "Mail", host: "mail.example.com", role: "Postfix", status: "online" },
  { name: "Git", host: "git.example.com", role: "Gitea", status: "offline" },
  { name: "Shop", host: "shop.example.com", role: "Node.js", status: "online" },
];

export const EXAMPLES = [
  {
    id: "dashboard",
    title: { en: "Dashboard", de: "Dashboard" },
    code: {
      en: `page "Team dashboard"
accent indigo
navigation left

check "https://example.com" as "Website"
check "https://api.example.com" as "API"
check "https://git.example.com" as "Git"

keep todos as empty list

make status with site:
    if site is online:
        show badge "online" in green
    otherwise:
        show badge "offline" in red

screen "Overview" with icon "🏠":
    show heading "Good morning 👋"
    show "As of {current time}" in gray
    show grid:
        show stat "Services online" with "{number of checks where online} / {number of checks}"
        show stat "Open tasks" with number of todos where not done
        show stat "Done" with number of todos where done in green
    show card:
        title is "Services"
        for each site in checks sorted by site.name:
            show site.name
            show status with site

screen "Services" with icon "🖥":
    show heading "Services"
    show button "Check now"
    when button is clicked:
        reload checks
        notify "Checked ✓" in green
    show table checks with name, url as "Address", ms as "Response (ms)", problem

screen "Tasks" with icon "✅":
    show heading "Tasks"
    if todos is not empty:
        show progress number of todos where done of number of todos in green
    show input called new_todo with hint "What needs doing?"
    show button "Add"
    when button is clicked:
        add to todos:
            text is new_todo
            done is false
        clear new_todo
    show card:
        for each todo in todos sorted by todo.done:
            show checkbox todo.text for todo.done
            show button "Delete" in gray
            when button is clicked:
                confirm "Really delete this task?"
                remove todo from todos
`,
      de: `page "Team-Dashboard"\nlanguage "de"
accent indigo
navigation left

check "https://example.com" as "Website"
check "https://api.example.com" as "API"
check "https://git.example.com" as "Git"

keep todos as empty list

make status with site:
    if site is online:
        show badge "online" in green
    otherwise:
        show badge "offline" in red

screen "Übersicht" with icon "🏠":
    show heading "Guten Morgen 👋"
    show "Stand: {current time}" in gray
    show grid:
        show stat "Dienste online" with "{number of checks where online} / {number of checks}"
        show stat "Offene Aufgaben" with number of todos where not done
        show stat "Erledigt" with number of todos where done in green
    show card:
        title is "Dienste"
        for each site in checks sorted by site.name:
            show site.name
            show status with site

screen "Dienste" with icon "🖥":
    show heading "Dienste"
    show button "Jetzt prüfen"
    when button is clicked:
        reload checks
        notify "Geprüft ✓" in green
    show table checks with name, url as "Adresse", ms as "Antwortzeit (ms)", problem

screen "Aufgaben" with icon "✅":
    show heading "Aufgaben"
    if todos is not empty:
        show progress number of todos where done of number of todos in green
    show input called new_todo with hint "Was ist zu tun?"
    show button "Hinzufügen"
    when button is clicked:
        add to todos:
            text is new_todo
            done is false
        clear new_todo
    show card:
        for each todo in todos sorted by todo.done:
            show checkbox todo.text for todo.done
            show button "Löschen" in gray
            when button is clicked:
                confirm "Aufgabe wirklich löschen?"
                remove todo from todos
`,
    },
  },
  {
    id: "counter",
    title: { en: "Counter", de: "Zähler" },
    code: {
      en: `page "Counter"

remember clicks as 0

show heading "Counter"
show "You clicked {clicks} times."

show button "+1"
when button is clicked:
    increase clicks

show button "Reset" in gray
when button "Reset" is clicked:
    set clicks to 0

if clicks is greater than 4:
    show "Okay, okay – you can click. 😄" in green
`,
      de: `page "Zähler"
language "de"

remember clicks as 0

show heading "Zähler"
show "Du hast {clicks} mal geklickt."

show button "+1"
when button is clicked:
    increase clicks

show button "Zurücksetzen" in gray
when button "Zurücksetzen" is clicked:
    set clicks to 0

if clicks is greater than 4:
    show "Okay, okay – du kannst klicken. 😄" in green
`,
    },
  },
  {
    id: "todo",
    title: { en: "Todo list", de: "Todo-Liste" },
    code: {
      en: `page "My tasks"

# \`keep\` instead of \`remember\`: the list stays saved in the browser.
keep todos as empty list

show heading "My tasks"

show input called new_todo with hint "What needs doing?"
show button "Add"
when button is clicked:
    add to todos:
        text is new_todo
        done is false
    clear new_todo

if todos is empty:
    show "Nothing to do – enjoy your day! ☀️" in gray
otherwise:
    for each todo in todos sorted by todo.done:
        show checkbox todo.text for todo.done
        show button "Delete" in gray
        when button is clicked:
            remove todo from todos
`,
      de: `page "Meine Aufgaben"
language "de"

# \`keep\` statt \`remember\`: die Liste bleibt im Browser gespeichert.
keep todos as empty list

show heading "Meine Aufgaben"

show input called new_todo with hint "Was ist zu tun?"
show button "Hinzufügen"
when button is clicked:
    add to todos:
        text is new_todo
        done is false
    clear new_todo

if todos is empty:
    show "Nichts zu tun – genieß den Tag! ☀️" in gray
otherwise:
    for each todo in todos sorted by todo.done:
        show checkbox todo.text for todo.done
        show button "Löschen" in gray
        when button is clicked:
            remove todo from todos
`,
    },
  },
  {
    id: "servers",
    title: { en: "Components & data", de: "Bausteine & Daten" },
    files: { "servers.json": servers },
    code: {
      en: `page "Server status"

remember servers from "servers.json"

# Your own component – describe it once, use it everywhere.
make status with server:
    if server is online:
        show "running ✅" in green
    otherwise:
        show "unreachable ❌" in red and bold

show heading "My servers"
show checkbox "Only show problems" called only_problems

for each server in servers where server is offline or only_problems is false sorted by server.name:
    show card:
        title is server.name
        show "{server.host} · {server.role}" in gray and small
        show status with server
`,
      de: `page "Server-Status"
language "de"

remember servers from "servers.json"

# Ein eigener Baustein – einmal beschreiben, überall verwenden.
make status with server:
    if server is online:
        show "läuft ✅" in green
    otherwise:
        show "nicht erreichbar ❌" in red and bold

show heading "Meine Server"
show checkbox "Nur Probleme anzeigen" called only_problems

for each server in servers where server is offline or only_problems is false sorted by server.name:
    show card:
        title is server.name
        show "{server.host} · {server.role}" in gray and small
        show status with server
`,
    },
  },
  {
    id: "pages",
    title: { en: "Pages & saving", de: "Seiten & Speichern" },
    files: { "notes.json": [{ text: "Try Dicto" }] },
    code: {
      en: `page "Notes"

remember notes from "notes.json"

show heading "Notes"

screen "Notes":
    show input called note with hint "New note …"
    show button "Save"
    when button is clicked:
        add to notes:
            text is note
        clear note
        send notes to "notes.json"

    for each item in notes:
        show item.text
        show button "Delete" in gray
        when button is clicked:
            remove item from notes
            send notes to "notes.json"

screen "About":
    show "{number of notes} notes, saved with \`send\`."
    show button "Back to the notes"
    when button is clicked:
        go to "Notes"
`,
      de: `page "Notizen"
language "de"

remember notes from "notes.json"

show heading "Notizen"

screen "Notizen":
    show input called note with hint "Neue Notiz …"
    show button "Speichern"
    when button is clicked:
        add to notes:
            text is note
        clear note
        send notes to "notes.json"

    for each item in notes:
        show item.text
        show button "Löschen" in gray
        when button is clicked:
            remove item from notes
            send notes to "notes.json"

screen "Über":
    show "{number of notes} Notizen, gespeichert mit \`send\`."
    show button "Zurück zu den Notizen"
    when button is clicked:
        go to "Notizen"
`,
    },
  },
  {
    id: "errors",
    title: { en: "Friendly errors", de: "Freundliche Fehler" },
    code: {
      en: `page "Oops"

remember clicks as 0

# Dicto explains mistakes like a human would.
# Fix the lines below one by one:
shwo "Hello"
show "You clicked {clics} times"
show buton "Click"
print "habits from other languages are recognized"
`,
      de: `page "Hoppla"
language "de"

remember clicks as 0

# Dicto erklärt Fehler, wie es ein Mensch tun würde.
# Behebe die Zeilen unten nacheinander:
shwo "Hallo"
show "Du hast {clics} mal geklickt"
show buton "Klick"
print "Gewohnheiten aus anderen Sprachen werden erkannt"
`,
    },
  },
];
