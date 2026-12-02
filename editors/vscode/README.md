# Trident for VS Code

Language support for [Trident](https://github.com/alvesvaren/trident) diagrams (`.trd`): highlighting, diagnostics with quick fixes, completion, hover docs, rename, go to definition, outline, folding and formatting.

Everything except the highlighting comes from the language server in the `trd` command line, which must be installed:

```sh
cargo install --path crates/cli   # from the Trident repository
```

If `trd` is not on `PATH`, set `trident.server.path`.
