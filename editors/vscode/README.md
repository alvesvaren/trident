# Trident for VS Code

Language support for [Trident](https://github.com/alvesvaren/trident) diagrams (`.trd`): a live preview, diagrams in Markdown, highlighting, diagnostics with quick fixes, completion, hover docs, rename, go to definition, outline, folding and formatting.

- **Preview**: **Trident: Open Preview to the Side** (`Ctrl+K V`, or the button in the editor title) draws the diagram beside the code as you type, in the editor's light or dark theme. Click it to switch between fit and actual size.
- **Markdown**: ` ```trd ` code blocks are drawn in the Markdown preview.

Everything except the highlighting comes from the `trd` command line (`trd lsp` and `trd render`), which must be installed:

```sh
cargo install --path crates/cli   # from the Trident repository
```

If `trd` is not on `PATH`, set `trident.server.path`.
