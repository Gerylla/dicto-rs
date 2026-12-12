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
