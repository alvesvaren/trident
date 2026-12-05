# Trident for VS Code

Language support for [Trident](https://github.com/alvesvaren/trident) diagrams (`.trd`): a live preview, diagrams in Markdown, highlighting, diagnostics with quick fixes, completion, hover docs, rename, go to definition, outline, folding and formatting.

- **Preview**: **Trident: Open Preview to the Side** (`Ctrl+K V`, or the button in the editor title) draws the diagram beside the code as you type, in the editor's light or dark theme. Drag a node or group to move it, which writes its `@pos`. Click to switch between fit and actual size.
- **Markdown**: ` ```trd ` code blocks are drawn in the Markdown preview.

Everything except the highlighting comes from Trident's own language server and renderer, bundled with the extension as WASM, so nothing else needs to be installed. To run the language server from a `trd` of your own instead (`trd lsp`), set `trident.server.path`.
