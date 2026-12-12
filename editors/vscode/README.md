# Dicto for VS Code

Support for [Dicto](https://github.com/Gerylla/dicto-rs) – write web apps the way you'd describe them.

- **Errors while you type** – red squiggles with the same friendly messages as `dicto check`, across files joined with `use`
- **Formatting** – *Format Document* (`Shift+Alt+F`) or `editor.formatOnSave` tidies indentation and blank lines
- **Hover** – point at a variable, list, loop variable, input or component to see where it comes from and what's in it:
  the entries of a fixed list, the fields new entries get, and for `remember … from "notes.json"` what the file holds right now
- Highlighting for commands, texts and `{placeholders}`, `#` comments (`Ctrl+/`), auto-indent after `:`, folding

Errors, formatting and hover come from `dicto lsp`, so Dicto itself needs to be installed. If `dicto` isn't on your `PATH`,
set **dicto.path** (e.g. `~/.cargo/bin/dicto`).

## Install

Search for **Dicto** in the Extensions view, or install it from the
[VS Code Marketplace](https://marketplace.visualstudio.com/items?itemName=Geha-Projects.dicto-lang).

Every [release](https://github.com/Gerylla/dicto-rs/releases) also has `dicto-lang.vsix` for Extensions → `…` →
**Install from VSIX…**

## Other editors

`dicto lsp` is a standard language server, so it works in any editor that speaks LSP. Neovim, for example:

```lua
vim.filetype.add({ extension = { dicto = "dicto" } })
vim.api.nvim_create_autocmd("FileType", {
  pattern = "dicto",
  callback = function() vim.lsp.start({ name = "dicto", cmd = { "dicto", "lsp" } }) end,
})
```
