/// <reference lib="webworker" />
import init, { WorkerServer } from "../../wasm/trident.js";

declare const self: DedicatedWorkerGlobalScope;

// Messages that arrive while the module loads wait for it, and keep their order.
const server = init().then(() => new WorkerServer());

/** A panic leaves the WASM instance unusable, so after one the worker only reports it. */
let crashed = false;

self.onmessage = async (event: MessageEvent<unknown>) => {
  if (crashed) return;
  try {
    const outgoing: unknown[] = JSON.parse((await server).handle(JSON.stringify(event.data)));
    for (const message of outgoing) self.postMessage(message);
  } catch (error) {
    crashed = true;
    const message = error instanceof Error ? error.message : String(error);
    const id = typeof event.data === "object" && event.data !== null && "id" in event.data ? event.data.id : undefined;
    if (id !== undefined) self.postMessage({ jsonrpc: "2.0", id, error: { code: -32603, message } });
    self.postMessage({ jsonrpc: "2.0", method: "trident/crashed", params: { message } });
  }
};
