/// <reference lib="webworker" />
import init, { WorkerServer } from "../../wasm/trident.js";

declare const self: DedicatedWorkerGlobalScope;

// Messages that arrive while the module loads wait for it, and keep their order.
const server = init().then(() => new WorkerServer());

self.onmessage = async (event: MessageEvent<unknown>) => {
  const outgoing: unknown[] = JSON.parse((await server).handle(JSON.stringify(event.data)));
  for (const message of outgoing) self.postMessage(message);
};
