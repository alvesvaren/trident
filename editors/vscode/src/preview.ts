// A live picture of a `.trd` file beside its editor, like the Markdown preview. Dragging a node
// or group in it writes its `@pos` to the source through the server's `trident/canvasEdit`.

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
import type { LanguageClient, WorkspaceEdit } from "vscode-languageclient/node";
import { describe, editorTheme, renderSvg } from "./render";

const VIEW_TYPE = "trident.preview";

/** A drop in the preview: where the item's `@pos` should now be. */
interface Move {
  type: "move";
  key: string;
  /** Created by a reference, so it needs a declaration to hold the position. */
  implicit: boolean;
  x: number;
  y: number;
}

/** The running language server, if it has started. */
type ClientSource = () => LanguageClient | undefined;

class Preview {
  private readonly disposables: Disposable[] = [];
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    readonly uri: Uri,
    readonly panel: WebviewPanel,
    media: Uri,
    private readonly client: ClientSource,
    onDispose: () => void,
  ) {
    const webview = panel.webview;
    webview.options = { enableScripts: true, localResourceRoots: [media] };
    const asset = (name: string) => webview.asWebviewUri(Uri.joinPath(media, name)).toString();
    webview.html = html(webview.cspSource, asset("preview.css"), asset("preview.js"));
    this.disposables.push(
      webview.onDidReceiveMessage((message: Move) => message.type === "move" && void this.move(message)),
      workspace.onDidChangeTextDocument((e) => e.document.uri.toString() === uri.toString() && this.schedule(e.document)),
      window.onDidChangeActiveColorTheme(() => this.refresh()),
      panel.onDidDispose(() => {
        clearTimeout(this.timer);
        for (const d of this.disposables) d.dispose();
        onDispose();
      }),
    );
    void this.refresh();
  }

  async refresh() {
    this.update(await workspace.openTextDocument(this.uri));
  }

  private schedule(document: TextDocument) {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.update(document), 80);
  }

  private update(document: TextDocument) {
    let message: { svg: string } | { error: string };
    try {
      message = { svg: renderSvg(document.getText(), editorTheme(), true) };
    } catch (error) {
      message = { error: describe(error) };
    }
    void this.panel.webview.postMessage(message);
  }

  /** Writes a drop to the source as one undo step. A move that does not land is drawn back. */
  private async move({ key, implicit, x, y }: Move) {
    const client = this.client();
    if (!client?.isRunning()) {
      void window.showWarningMessage("Moving items needs the Trident language server, which is not running.");
      return this.refresh();
    }
    const document = await workspace.openTextDocument(this.uri);
    const version = document.version;
    const op = implicit ? { type: "Declare", id: key, x, y } : { type: "SetRect", key, x, y };
    try {
      const textDocument = { uri: client.code2ProtocolConverter.asUri(this.uri) };
      const result = await client.sendRequest<WorkspaceEdit>("trident/canvasEdit", { textDocument, op, format: false });
      const edit = await client.protocol2CodeConverter.asWorkspaceEdit(result);
      // Text typed while the server worked would put the edit in the wrong place, so it is dropped.
      if (document.version === version && (await workspace.applyEdit(edit))) return;
    } catch (error) {
      void window.showErrorMessage(`Could not move ${key}: ${error instanceof Error ? error.message : String(error)}`);
    }
    await this.refresh();
  }
}

export function registerPreview(context: ExtensionContext, client: ClientSource) {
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
    previews.set(target.toString(), new Preview(target, panel, media, client, () => previews.delete(target.toString())));
  };

  context.subscriptions.push(
    commandFor("trident.showPreview", (uri) => show(uri, ViewColumn.Active)),
    commandFor("trident.showPreviewToSide", (uri) => show(uri, ViewColumn.Beside)),
  );
}

/** Menus pass the file's URI; the command palette passes nothing. */
const commandFor = (id: string, run: (uri: Uri | undefined) => Promise<void>) =>
  commands.registerCommand(id, (uri?: unknown) => run(uri instanceof Uri ? uri : undefined));

function html(cspSource: string, css: string, js: string): string {
  return `<!doctype html>
<html>
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${cspSource} 'unsafe-inline'; font-src ${cspSource}; script-src ${cspSource};">
<link rel="stylesheet" href="${css}">
</head>
<body>
<main id="diagram" title="Drag an item to move it. Click to switch between fit and actual size."></main>
<p id="error" hidden></p>
<script src="${js}"></script>
</body>
</html>`;
}
