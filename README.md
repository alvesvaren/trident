# Trident

## What is this?

Trident is a domain specific language for creating diagrams. It is similar to mermaid but focused on UML diagrams for now, and is a bit simpler overall.

Diagrams render and update in a few milliseconds, even when they are large. Nodes can also be positioned by hand, which mermaid's class diagrams don't allow.

Demo: https://trd.svaren.dev/

## Features

### Language

#### Node types
- **Class types**: `class`, `interface`, `enum`, `struct`, `record`, `trait`, `object`
- **Shape nodes**: `node`, `rectangle`, `circle`, `diamond`, `triangle`
- Nodes can have optional display labels: `class MyClass "Display Name"`
- Nodes can have bodies with fields and methods. A line of dashes draws a separator.
  ```trd
  class Example {
      + publicField: string
      - privateField: number
      ---
      + publicMethod(): ReturnType
  }
  ```
- Nodes size themselves to fit their text. `@width` and `@height` override that.

#### Modifiers
- **Class modifiers**: `abstract`, `static`, `sealed`, `final`
- **Visibility markers** (for class members): `+` public, `-` private, `#` protected
- **ER modifiers**: `weak` and `identifying` draw the node with a double border (for example `weak rectangle Branch`, `identifying diamond At`)

#### Text styling
Node names, labels and class members support markdown-style markup:
- `*text*` or `_text_`: italic (for example UML abstract)
- `__text__`: underline (for example UML static)
- `___text___` or `__*text*__`: both
- `~~text~~`: dashed underline (for example ER partial keys)
- `\*`, `\_`, `\~`: a literal `*`, `_` or `~`

Underscores inside words (`snake_case`) are left alone, and unmatched delimiters render as written.

```trd
class *Shape* {
    + __count__: int
    + *area*(): number
}
class __Config__ "Global __config__"
```

The markup around a node name is not part of its identifier, so relations still use `Shape --> Config`.

#### Groups
- **Named groups**: `group Model { ... }` draws a labelled container.
- **Anonymous groups**: `group { ... }` keeps nodes together without a label.
- Groups can be nested and positioned by hand.

#### Directives
- **`@pos: (x, y)`**: positions a node or group, relative to its parent.
- **`@layout: organic`** or **`@layout: grid`**: chooses the layout for the whole file.
- **`@width: value`** and **`@height: value`**: set a node's size.

#### Relations
- **`-->`**: association (solid arrow)
- **`--)`**: short association (rounded arrow)
- **`--|>`**: inheritance (hollow triangle)
- **`..|>`**: realization (dashed, hollow triangle)
- **`..>`**: dependency (dashed arrow)
- **`*--`**: composition (filled diamond at the source)
- **`o--`**: aggregation (hollow diamond at the source)
- **`---`**: plain line
- **`..`**: dashed line

Every directional arrow has a reversed form, such as `<--`, `<|--` or `--*`. Relations can have labels (`A --> B : label`) and can be written with or without spaces (`A-->B`).

#### Comments
`%% This is a comment`, on its own line or after code.

#### Layouts
- **Organic** (default): keeps connected nodes close, avoids crossings and edges through nodes, and fans leaf nodes (such as ER attributes) out around their owner. Every edge keeps a visible length. The result is deterministic. Locked (`@pos`) nodes stay put, and while you drag one its neighbours follow.
- **Grid**: rows and columns in declaration order.

### Editor

- **Hover docs** for every keyword, arrow and directive, and for each node: you do not need to know Trident to read or write it.
- **Completion** that fits the context, with docs and snippets.
- **Diagnostics** with quick fixes, for example "did you mean `class`?" or "declare this node". A mistake never hides the rest of the diagram.
- **Rename** (F2), go to definition, find references, outline and folding.
- **Format**, plus an **Auto** checkbox that formats each statement as you finish it and formats canvas edits. Formatting never touches comments.
- **Documents**: switch, rename, create, open `.trd` files and download them from the menu in the corner. Everything saves automatically.

### Canvas

- Drag nodes and groups to pin them, drag the handles to resize, and click the lock to unpin. **Unlock all** removes every `@pos`. Each action is one undo step and never touches a comment. With **Auto** off, it changes only the lines it must. With **Auto** on, the file comes back formatted.
- Zoom, pan (middle button anywhere, or left button on the background), fit, and light or dark theme.
- Export SVG, or PNG at 1x, 2x or 5x.

### Command line

`trd` works on diagrams without the editor:

```sh
cargo install --path crates/cli
trd render diagram.trd                    # writes diagram.png
trd render diagram.trd -o out.svg --theme dark --background
trd render diagram.trd --watch            # renders again on every save
cat diagram.trd | trd render - --scale 4 > out.png
trd check docs/                           # fails if any .trd file has errors
trd fmt docs/                             # formats every .trd file in place
trd fmt --check docs/                     # fails if any file is not formatted
trd lsp                                   # the language server, over stdio
trd completions zsh                       # a tab-completion script for your shell
```

**`render`**: the output defaults to the input with the format's extension, or stdout when reading stdin. The format follows the `-o` path's extension, `--format` overrides it, and PNG is the fallback. `--scale` sets pixels per diagram unit (default 2). The background is transparent unless `--background` fills it with the theme's canvas colour. `--editable` marks each node and group in an SVG with its key and `@pos` (`data-key`, `data-x`, `data-y`, `data-parent`, `data-implicit`), as the VS Code preview draws it to move them. `--watch` keeps rendering whenever the file changes, replacing the image in one step so a viewer never reads half of it. Like the canvas, lines that fail to parse are left out and the rest still renders. The PNG uses an embedded Fira Code, so it looks the same on every machine.

**`check`** and **`fmt`** take files, directories (searched for `.trd` files, skipping hidden ones) or `-` for stdin. `check` exits 1 on errors, and on warnings too with `--deny-warnings`. `fmt` is the editor's Format: it rewrites only files that change, and `fmt -` writes to stdout. Every command prints diagnostics to stderr as `file:line:column: severity[code]: message`.

**`lsp`** is the same server the web editor runs, with completion, hover, diagnostics, quick fixes, rename and formatting, for any editor that speaks LSP.

**`completions`** prints a tab-completion script for `bash`, `zsh`, `fish`, `elvish` or `powershell`. It completes subcommands, flags and `--theme`/`--format` values, and only suggests `.trd` files (and directories) where a diagram goes. The script asks `trd` on every tab, so source it on shell startup instead of saving it to a file, and it stays in step with the installed `trd`:

```sh
source <(trd completions bash)            # ~/.bashrc
source <(trd completions zsh)             # ~/.zshrc, after compinit
trd completions fish | source             # ~/.config/fish/config.fish
```

### Editors

The Zed and Neovim setups start `trd lsp` for `.trd` files, so `trd` must be installed and on `PATH` (see above). The VS Code extension bundles Trident as WASM and needs nothing else.

- **VS Code**: build and install the extension from `editors/vscode`. Building needs `wasm-pack`, like the web app:
  ```sh
  cd editors/vscode && pnpm install && pnpm package
  code --install-extension trident.vsix
  ```
  **Trident: Open Preview to the Side** (`Ctrl+K V`, or the button in the editor title) shows the diagram live beside the code, in the editor's light or dark theme; drag a node or group to move it (this writes its `@pos`), and click to switch between fit and actual size. ` ```trd ` blocks in Markdown files are drawn in VS Code's Markdown preview. `trident.server.path` runs the language server from a `trd` of your own instead of the bundled one.
- **Zed**: run **zed: install dev extension** and choose `editors/zed`. Zed extensions cannot add views, so the preview is a task: **task: spawn** → **trd: preview** runs `trd render --watch` on the open file, and the PNG beside it opens in Zed's image viewer. `lsp.trd.binary.path` in the settings points at another `trd`.
- **Neovim** (0.11 or later):
  ```lua
  vim.filetype.add({ extension = { trd = "trident" } })
  vim.lsp.config("trident", { cmd = { "trd", "lsp" }, filetypes = { "trident" } })
  vim.lsp.enable("trident")
  ```

Highlighting comes from a TextMate grammar in VS Code and a Tree-sitter grammar (`editors/tree-sitter-trident`) in Zed, until the server's semantic tokens take over where the editor supports them. Both grammars take their node kinds, modifiers and arrows from `crates/core/src/diagrams/class/vocab.rs`: `cargo test` rewrites those lists when they are out of date and fails, so add a word to `vocab.rs` and run the tests. Zed fetches the grammar from GitHub at the commit named by `rev` in `editors/zed/extension.toml`, so after changing `grammar.js`, run `tree-sitter generate`, commit, and move `rev` to that commit.

## Developing

You need Rust (the version in `rust-toolchain.toml`), `wasm-pack`, Node 24 and pnpm.

```sh
cd web
pnpm install --ignore-workspace
pnpm dev
```

`pnpm dev` builds the language server to WASM once, then starts Vite on port 5174. After changing Rust code, run `pnpm wasm` in `web/` and reload the page.

Checks:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
cd editors/tree-sitter-trident && tree-sitter generate && tree-sitter test
cd web && pnpm lint && pnpm test && pnpm build
cd e2e && pnpm install --ignore-workspace && pnpm exec playwright test
```

To compare layouts outside the browser, run `cargo run --release --example layout_preview -- --unlock` from the repository root. It prints crossings, overlaps, edge gaps and timings for every fixture. Add `--svg DIR` to write previews.

Every icon is rendered from `assets/icon.svg`; see `assets/README.md`.

To release the VS Code extension, bump `version` in `editors/vscode/package.json` and push a tag `vscode-v<version>`. The release workflow publishes it to the Visual Studio Marketplace and Open VSX (with the `VSCE_PAT` and `OVSX_PAT` secrets) and attaches the `.vsix` to a GitHub release.

## Architecture

```
crates/core   trident-core   the language as pure functions: source text in, data out
crates/lsp    trident-lsp    a language server: documents by URI, LSP plus trident/scene and trident/canvasEdit
crates/cli    trident-cli    the `trd` command line: render, check, format, the language server over stdio, and shell completions
assets/                      the icon every other icon is rendered from
editors/                     a Tree-sitter grammar, a VS Code extension with trident-lsp as WASM, and a Zed extension that starts `trd lsp`
web/                         React app: an LSP client with a canvas
fixtures/                    acceptance corpus (see fixtures/README.md)
e2e/                         Playwright tests of the app
```

Dependencies run one way: `web` and the VS Code extension talk to `trident-lsp`, which calls `trident-core`. `trident-cli` calls `trident-core` directly, and runs `trident-lsp` for `trd lsp`. The core knows nothing about LSP or WASM.

- **`trident-core`** (`crates/core/src`)
  - `lib.rs`: `analyze`, `scene`, `edit`, `format`, and the editor queries (hover, completion, rename and so on).
  - `syntax/`: shared by every diagram kind. Lines and tokens, markup, positions (`LineIndex` converts to editor positions), diagnostics, line diffs.
  - `diagrams/class/`: class content. `vocab.rs` is every keyword, arrow and layout with its docs. `parse.rs` builds a lossless tree (`cst.rs`). `build.rs` resolves it into `model.rs` and a symbol table. `measure.rs`, `layout/` and `route.rs` produce the scene. `edit.rs` and `format.rs` return minimal text edits. `ide/` answers the editor.
  - `scene.rs`: the generic drawing the canvas renders. `svg/` draws a scene as a standalone SVG like the canvas's export, with the colours in `svg/theme.rs` copied from `web/src/index.css`. `api.rs`: the public inputs and outputs.
- **`trident-lsp`** (`crates/lsp/src`): `server.rs` turns JSON-RPC messages into core calls, with no transport. `language.rs` holds the editor requests. `worker.rs` runs it as WASM, in the web app's Web Worker and in the VS Code extension's server process, and `svg.rs` gives that WASM build `renderSvg` for the VS Code preview and Markdown. `trd lsp` runs it over stdio.
- **`trident-cli`** (`crates/cli/src`): `main.rs` lists the subcommands, one module each (`render.rs`, `check.rs`, `fmt.rs`, `lsp.rs`, `completions.rs`), with `files.rs` for what they share. `png.rs` rasterizes the core's SVG with resvg and the fonts in `crates/cli/fonts`.
- **`web/src`**: `lsp/` (worker and client), `editor/` (Monaco models are the only copy of each document's text, plus providers and formatting), `canvas/` (scene store, SVG views, drag and resize, export), `documents/` (the document list and its menu), `ui/` (shared components and theme).

TypeScript types for everything that crosses the worker boundary are generated from Rust by tsify into `web/wasm/trident.d.ts`.

### Where a new variant goes

| To add | Change |
|---|---|
| An arrow (existing head) | one entry in `diagrams/class/vocab.rs` |
| An arrow head | `scene.rs` `Head`, its length in `layout/organic/mod.rs`, a marker in `web/src/canvas/markers.tsx` |
| A shape keyword | `vocab.rs` (`NodeKind`, outline, docs), its outline in `geometry.rs`, and sizing in `measure.rs` |
| A layout algorithm | a file in `diagrams/class/layout/` and one `Algorithm` variant in `vocab.rs` |
| A text markup style | `syntax/markup.rs`, `Run` in `scene.rs`, `web/src/canvas/TextRuns.tsx` |
| A diagram kind, such as `sequence Name { … }` | a module in `diagrams/<kind>/`. Class content is the whole file today, so the first block kind also adds keyword dispatch to `parse.rs` and `lib.rs`. After that, each kind is a module plus one dispatch entry. No frontend change while it fits `Scene`. |
| An editor feature | a function in `diagrams/class/ide/`, a handler in `crates/lsp/src/language.rs`, a provider in `web/src/editor/language.ts` |

Exhaustive `match` in Rust and `satisfies Record<…>` in TypeScript make the compilers point at every place a new variant must be handled.

## Examples

### Simple diagram
```trd
A --> B

circle C
C --* D

C --- B
```

### A larger diagram

```trd
%% Manually positioned class
class ThisIsAClass {
    @pos: (50, 50)
}

%% Named group with multiple elements
group Model {
    %% Class with display label and body
    class E "Example" {
        + someField: string
        - someOtherField: number
        # protectedField: boolean
        + someMethod(): Color
        - privateMethod(): void
    }

    %% Enum with values
    enum Color {
        Red
        Green
        Blue
    }

    class A
    class B
    abstract class BaseClass
    interface IExample

    %% Relations with different arrow types
    E .. A
    E --> B
    E --|> BaseClass
    E ..|> IExample
    E ..> Color
    E *-- Component
    E o-- Container
}
node Component
node Container
```

### Grid layout
```trd
@layout: grid

class A
class B
class C

A --> B
B --> C
```

### Shape nodes
```trd
rectangle Start
circle Process
diamond Decision
node End

Start --> Process
Process --> Decision
Decision --> End
```

### Nested groups
```trd
group Outer {
    group Inner {
        class Nested
    }
    class OuterClass

    OuterClass --> Nested
}
```

## License

MIT, see [LICENSE](LICENSE). Fira Code, which the renderer embeds, is under the SIL Open Font License (`web/public/FiraCode-OFL.txt`).
