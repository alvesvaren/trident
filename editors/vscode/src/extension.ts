// Starts `trd lsp` for Trident files. Highlighting comes from the TextMate grammar until the
// server's semantic tokens arrive; everything else comes from the server.

import { type ExtensionContext, window, workspace } from "vscode";
import { LanguageClient, type LanguageClientOptions, type ServerOptions } from "vscode-languageclient/node";

let client: LanguageClient | undefined;

export async function activate(context: ExtensionContext) {
  await start();
  context.subscriptions.push(
    workspace.onDidChangeConfiguration(async (event) => {
      if (event.affectsConfiguration("trident.server.path")) {
        await stop();
        await start();
      }
    }),
  );
}

export function deactivate() {
  return stop();
}

async function start() {
  const command = workspace.getConfiguration("trident").get<string>("server.path") || "trd";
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
  await client?.stop();
  client = undefined;
}
