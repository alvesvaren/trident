// Starts the language server for Trident files, and adds a preview and Markdown diagrams. Both
// come from the WASM build of Trident bundled with the extension, so nothing else needs to be
// installed. Highlighting comes from the TextMate grammar until the server's semantic tokens
// arrive; everything else comes from the server.

import { type ExtensionContext, type TextDocument, window, workspace } from "vscode";
import { LanguageClient, type LanguageClientOptions, type ServerOptions, TransportKind } from "vscode-languageclient/node";
import { tridentMarkdown } from "./markdown";
import { registerPreview } from "./preview";

let client: LanguageClient | undefined;

export function activate(context: ExtensionContext) {
  registerPreview(context, () => client);

  // The extension also activates for Markdown, so the server waits for a Trident file.
  const startFor = (document: TextDocument) => document.languageId === "trident" && !client && void start(context);
  workspace.textDocuments.forEach(startFor);
  context.subscriptions.push(
    workspace.onDidOpenTextDocument(startFor),
    workspace.onDidChangeConfiguration(async (event) => {
      if (event.affectsConfiguration("trident.server.path") && client) {
        await stop();
        await start(context);
      }
    }),
  );

  return { extendMarkdownIt: tridentMarkdown };
}

export function deactivate() {
  return stop();
}

/** The bundled server, or `trd lsp` from `trident.server.path` when that is set. */
function serverOptions(context: ExtensionContext): { server: ServerOptions; name: string } {
  const command = workspace.getConfiguration("trident").get<string>("server.path")?.trim();
  if (command) return { server: { command, args: ["lsp"] }, name: `\`${command} lsp\`` };
  return { server: { module: context.asAbsolutePath("dist/server.js"), transport: TransportKind.ipc }, name: "the Trident language server" };
}

async function start(context: ExtensionContext) {
  const { server, name } = serverOptions(context);
  const options: LanguageClientOptions = { documentSelector: [{ language: "trident" }] };
  client = new LanguageClient("trident", "Trident", server, options);
  try {
    await client.start();
  } catch (error) {
    client = undefined;
    void window.showErrorMessage(`Could not start ${name}: ${error instanceof Error ? error.message : String(error)}`);
  }
}

async function stop() {
  const running = client;
  client = undefined;
  await running?.stop();
}
