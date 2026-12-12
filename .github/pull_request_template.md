## What does this change?

<!-- One or two sentences. Link the issue if there is one: "Closes #12" -->

## How does it look in Dicto?

<!-- For language changes: a short .dicto example of the new or changed syntax. -->

```
show …
```

## Checklist

- [ ] `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass
- [ ] Tests in `src/lib.rs` cover the new behaviour and its error messages
- [ ] Every new message exists in German and English (`tr!("…", "…")`)
- [ ] `docs/language.md` and `docs/sprache.md` are updated if the language changed
- [ ] `CHANGELOG.md` has a line under the next version
