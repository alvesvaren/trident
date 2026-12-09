# Assets

`icon.svg` is the source of every Trident icon. After changing it, run

```sh
cargo run -p trident-cli --example icons
```

and commit what it writes:

| File | Used for |
|---|---|
| `editors/vscode/media/icon.png` | The VS Code extension, 256 px |
| `editors/vscode/media/trd-file.svg` | `.trd` files in VS Code: the mark without its background |
| `web/public/favicon.svg`, `favicon.ico` | The web app's tab icon (`.ico` holds 16, 32 and 48 px) |
| `web/public/apple-touch-icon.png` | Home screen icon, 180 px with square corners |
