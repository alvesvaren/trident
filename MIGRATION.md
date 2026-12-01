# Migrating to the rewrite

The `.trd` language is unchanged: files that worked before still parse and draw. These are the differences you may notice, and what to do about each.

## Your saved work

The app moves your saved diagram into a document named "Untitled" the first time it opens. It removes the old storage key only after the new document is written. Nothing is needed from you. Your theme choice carries over too.

## Diagrams look different

- **Nodes fit their text.** Class boxes used to be 220 px wide whatever they held. They now grow and shrink with their longest line, and shapes fit their labels. Nodes with `@width` or `@height` keep those sizes. If hand-placed nodes now overlap, drag them apart, or click **Unlock all** to let the layout place everything again.
- **Organic layouts are tighter, and every edge is long enough to see.** Diagrams without `@pos` will look different. Hand-placed nodes stay where they are.
- **Kind colours show.** Interfaces, enums, structs, traits and objects get their own border and title colours, which the previous app never applied.
- **The editor colours** follow the previous app's palette.

## The hierarchical layout is gone

`@layout: hierarchical` now gives a warning and falls back to the organic layout. The warning has a quick fix that changes the line to `@layout: organic`. You can also delete the line.

## Buttons that changed

| Before | Now |
|---|---|
| **Save** (downloaded `untitled.trd`) | **Download** in the document menu, named after the document |
| **Load** (replaced the current text) | **Open file…** in the document menu, which opens the file as a new document |
| **Clear** | **New** in the document menu. Delete documents you no longer need. |
| **Remove All Locks** | **Unlock all** on the canvas toolbar |

## Behaviour that changed

- **Canvas edits keep your comments.** Previously every canvas action rewrote the whole file and dropped trailing comments. Now dragging, resizing and unlocking never touch a comment. With **Auto** off they change only the lines they must, so your spacing stays as written too.
- **Auto-format is on.** Each statement is formatted when you press Enter or type `}`, and canvas edits come back formatted. To keep your own style, untick **Auto** next to **Format**.
- **One undo per action.** Undoing a drag takes one step, from the editor or the canvas (Ctrl+Z works in both).
- **Rename refuses clashes.** Renaming a node to a name that already exists, or to a keyword, shows an error instead of merging two nodes.
- **Errors no longer blank the canvas.** A line that fails to parse is marked, and everything else still draws.

## For developers

The repository layout changed: see the architecture section of the README.

| Before | Now |
|---|---|
| `pnpm dev` at the root | `pnpm dev` in `web/` |
| `trident-core/` (one crate, WASM bindings inside) | `crates/core` (pure library) and `crates/lsp` (language server and WASM worker) |
| `cargo run --example layout_preview` in `trident-core/` | the same, from the repository root |
| hand-written TS types in `src/types/` | generated from Rust into `web/wasm/trident.d.ts` |

Vercel builds through `vercel.json`, which runs `vercel-build-helper.sh` and serves `web/dist`.
