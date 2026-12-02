// The language server as a Node process: the WASM build of `trident-lsp`, fed over the IPC
// channel the client opens. It runs apart from VS Code, so a slow layout never stalls the editor,
// and a panic only ends this process, which the client starts again.

import { WorkerServer } from "../wasm/trident";

const server = new WorkerServer();
let shutDown = false;

process.on("message", (message: { method?: string }) => {
  // The protocol asks for exit code 1 when the client skipped `shutdown`.
  if (message.method === "exit") process.exit(shutDown ? 0 : 1);
  if (message.method === "shutdown") shutDown = true;
  for (const outgoing of JSON.parse(server.handle(JSON.stringify(message))) as unknown[]) process.send?.(outgoing);
});
