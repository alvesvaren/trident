// A live picture of a `.trd` file beside its editor, like the Markdown preview.

import { basename } from "node:path";
import {
  type Disposable,
  type ExtensionContext,
  type TextDocument,
  Uri,
  ViewColumn,
  commands,
  type WebviewPanel,
  window,
  workspace,
} from "vscode";
import { describe, editorTheme, renderSvg } from "./render";

const VIEW_TYPE = "trident.preview";

class Preview {
  private readonly disposables: Disposable[] = [];
  private version = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    readonly uri: Uri,
    readonly panel: WebviewPanel,
    media: Uri,
    onDispose: () => void,
  ) {
    const webview = panel.webview;
    webview.options = { enableScripts: true, localResourceRoots: [media] };
    webview.html = html(webview.cspSource, webview.asWebviewUri(Uri.joinPath(media, "preview.css")).toString());
    this.disposables.push(
      workspace.onDidChangeTextDocument((e) => e.document.uri.toString() === uri.toString() && this.schedule(e.document)),
      window.onDidChangeActiveColorTheme(() => this.refresh()),
      workspace.onDidChangeConfiguration((e) => e.affectsConfiguration("trident.server.path") && this.refresh()),
      panel.onDidDispose(() => {
        clearTimeout(this.timer);
        for (const d of this.disposables) d.dispose();
        onDispose();
      }),
    );
    void this.refresh();
  }

  async refresh() {
    const document = await workspace.openTextDocument(this.uri);
    await this.update(document);
  }

  private schedule(document: TextDocument) {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.update(document), 80);
  }

  private async update(document: TextDocument) {
    // Renders can finish out of order; only the newest one is shown.
    const version = ++this.version;
    const message = await renderSvg(document.getText(), editorTheme()).then(
      (svg) => ({ svg }),
      (error: unknown) => ({ error: describe(error) }),
    );
    if (version === this.version) void this.panel.webview.postMessage(message);
  }
}

export function registerPreview(context: ExtensionContext) {
  const media = Uri.joinPath(context.extensionUri, "media");
  const previews = new Map<string, Preview>();

  const show = async (uri: Uri | undefined, column: ViewColumn) => {
    const target = uri ?? window.activeTextEditor?.document.uri;
    if (!target) return;
    const existing = previews.get(target.toString());
    if (existing) {
      existing.panel.reveal(column, true);
      return;
    }
    const panel = window.createWebviewPanel(VIEW_TYPE, `Preview ${basename(target.path)}`, { viewColumn: column, preserveFocus: true });
    panel.iconPath = Uri.joinPath(media, "preview.svg");
    previews.set(target.toString(), new Preview(target, panel, media, () => previews.delete(target.toString())));
  };

  context.subscriptions.push(
    commandFor("trident.showPreview", (uri) => show(uri, ViewColumn.Active)),
    commandFor("trident.showPreviewToSide", (uri) => show(uri, ViewColumn.Beside)),
  );
}

/** Menus pass the file's URI; the command palette passes nothing. */
const commandFor = (id: string, run: (uri: Uri | undefined) => Promise<void>) =>
  commands.registerCommand(id, (uri?: unknown) => run(uri instanceof Uri ? uri : undefined));

function html(cspSource: string, css: string): string {
  const nonce = Array.from({ length: 32 }, () => Math.floor(Math.random() * 36).toString(36)).join("");
  return `<!doctype html>
<html>
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${cspSource} 'unsafe-inline'; font-src ${cspSource}; script-src 'nonce-${nonce}';">
<link rel="stylesheet" href="${css}">
</head>
<body>
<main id="diagram" title="Click to switch between fit and actual size"></main>
<p id="error" hidden></p>
<script nonce="${nonce}">
  const diagram = document.getElementById("diagram");
  const error = document.getElementById("error");
  diagram.addEventListener("click", () => diagram.classList.toggle("actual"));
  window.addEventListener("message", (event) => {
    const message = event.data;
    error.hidden = !message.error;
    error.textContent = message.error ?? "";
    if (message.svg) diagram.innerHTML = message.svg;
  });
</script>
</body>
</html>`;
}
