# Contributing to Dicto

Thanks for your interest! Bug reports, ideas for the language and pull requests are all welcome.

## Ground rules for the language

Dicto should read like a description. Before adding something, ask:

1. **Could a beginner guess what it does** just by reading it?
2. **Is there exactly one way to write it?** Synonyms are fine *in error messages* (“`print` is called `show` here”),
   not in the language itself.
3. **Does every mistake get a helpful message?** A new command isn't done until its error messages are.

## Getting started

```bash
git clone https://github.com/Gerylla/dicto-rs
cd dicto-rs
cargo test
cargo run -- dev examples/todo.dicto
```

Before opening a pull request:

```bash
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

## How changes get in

`main` is protected: nobody pushes to it directly, every change goes through a pull request.

1. **Fork** the repository (or create a branch if you have write access).
2. **Branch** from `main` with a short name: `feature/number-input`, `fix/chart-axis`, `docs/lists`.
3. **Commit** in small steps with messages that say what changed: "Add `sort … by` for lists".
4. **Open a pull request** against `main` and fill in the template. CI runs formatting, Clippy,
   the tests on Linux, macOS and Windows, and checks every example.
5. **Review**: the maintainer looks at it, asks questions or suggests changes.
6. **Merge**: once CI is green and the review is done, the pull request is squashed into one commit on `main`.

Bigger changes to the language itself, like a new command or new syntax, start as an issue
(use the "Idea" template), so we can agree on the wording before anyone writes code.

Releases are tags on `main` (`v0.9.0`, …). A tag builds the binaries and the VS Code extension automatically.

## Where things live

| You want to … | Look at |
|---|---|
| add a command or change syntax | `src/parser.rs`, `src/ast.rs` |
| check names or types | `src/resolve.rs` |
| change what the app does in the browser | `runtime/dicto.js`, `runtime/dicto.css` |
| improve an error message | the `tr!("Deutsch", "English")` calls – please keep both languages in sync |
| work on the playground | `playground/`, `src/wasm.rs` |

Every new feature needs tests in `src/lib.rs` – for the happy path *and* for its error messages.

## Translations

Messages are written as `tr!("Deutsch …", "English …")`. If you add a message, add both.
Another language? Open an issue first – we'd need to extend `src/i18n.rs`.
