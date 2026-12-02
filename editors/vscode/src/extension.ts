// Starts `trd lsp` for Trident files, and adds a preview and Markdown diagrams that draw with
// `trd render`. Highlighting comes from the TextMate grammar until the server's semantic tokens
// arrive; everything else comes from the server.

import { type ExtensionContext, type TextDocument, window, workspace } from "vscode";
import { LanguageClient, type LanguageClientOptions, type ServerOptions } from "vscode-languageclient/node";
import { tridentMarkdown } from "./markdown";
import { registerPreview } from "./preview";
import { serverPath } from "./render";

let client: LanguageClient | undefined;

export function activate(context: ExtensionContext) {
  registerPreview(context);

  // The extension also activates for Markdown, so the server waits for a Trident file.
  const startFor = (document: TextDocument) => document.languageId === "trident" && !client && void start();
  workspace.textDocuments.forEach(startFor);
  context.subscriptions.push(
    workspace.onDidOpenTextDocument(startFor),
    workspace.onDidChangeConfiguration(async (event) => {
      if (event.affectsConfiguration("trident.server.path") && client) {
        await stop();
        await start();
      }
    }),
  );

  return { extendMarkdownIt: tridentMarkdown };
}

export function deactivate() {
  return stop();
}

async function start() {
  const command = serverPath();
  const server: ServerOptions = { command, args: ["lsp"] };
  const options: LanguageClientOptions = { documentSelector: [{ language: "trident" }] };
  client = new LanguageClient("trident", "Trident", server, options);
  try {
    await client.start();
  } catch (error) {
    client = undefined;
    void window.showErrorMessage(
      `Could not start \`${command} lsp\`: ${error instanceof Error ? error.message : String(error)}. ` +
        "Install trd with `cargo install --path crates/cli` from the Trident repository, or set `trident.server.path`.",
    );
  }
}

async function stop() {
  const running = client;
  client = undefined;
  await running?.stop();
}
