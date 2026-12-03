# Trident for VS Code

[Trident](https://github.com/alvesvaren/trident) is a small text language for class and ER diagrams. Write the diagram in a `.trd` file or a ` ```trd ` block in Markdown, and Trident lays it out and draws it.

```trd
group Shop {
    class Order {
        + id: string
        + placedAt: Date
        ---
        + total(): number
    }
    class LineItem {
        + quantity: number
    }
    interface Payable {
        + pay(): Receipt
    }
}
class Customer {
    + email: string
}
enum Status {
    Pending
    Paid
    Shipped
}

Customer --> Order : places
Order *-- LineItem
Order ..|> Payable
Order --> Status
```

![The diagram above, drawn by Trident](https://raw.githubusercontent.com/alvesvaren/trident/main/editors/vscode/images/example.png)

## Features

- **Live preview**: **Trident: Open Preview to the Side** (`Ctrl+K V`, or the button in the editor title) draws the diagram beside the code as you type, in the editor's light or dark theme. Drag a node or group to move it, which writes its `@pos`. Click to switch between fit and actual size.
- **Markdown**: ` ```trd ` code blocks are drawn in the Markdown preview.
- **Language support**: highlighting, diagnostics with quick fixes, completion, hover docs, rename, go to definition, outline, folding and formatting.

Everything comes from Trident's own language server and renderer, bundled with the extension as WASM, so nothing else needs to be installed.

## Settings

- `trident.server.path`: a `trd` binary to run the language server with (`trd lsp`) instead of the bundled one, for example a build of your own. It can only be set in user settings, not by a workspace.

The language itself is described in the [Trident README](https://github.com/alvesvaren/trident#readme).
