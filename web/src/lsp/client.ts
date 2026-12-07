import type {
  InitializeResult,
  PublishDiagnosticsParams,
  ServerCapabilities,
  WorkspaceEdit,
} from "vscode-languageserver-protocol";
import type { EditOp, Pin, Scene } from "../../wasm/trident";

export interface SceneResult {
  /** The document version the scene was drawn from. */
  version: number;
  scene: Scene;
}

type Pending = { resolve: (result: unknown) => void; reject: (error: Error) => void };

type Incoming =
  | { id: number; result?: unknown; error?: { code: number; message: string } }
  | { method: string; params: unknown };

function isIncoming(message: unknown): message is Incoming {
  return typeof message === "object" && message !== null && ("id" in message || "method" in message);
}

/**
 * Waits before each restart of a failed worker. A worker script that 404s, such as one a newer
 * deploy removed, fails at once, so restarting without a wait fetches it in a tight loop.
 * After the last wait the client stops restarting.
 */
const RESTART_DELAYS_MS = [1_000, 2_000, 4_000, 8_000, 16_000];

/**
 * JSON-RPC over `postMessage` to the language server in a Web Worker. If the server crashes,
 * every pending request fails, a fresh worker starts after a wait, and restart listeners
 * re-open documents.
 */
export class LspClient {
  /** Undefined while the client waits to restart, or after it gave up. */
  private worker: Worker | undefined;
  private restarts = 0;
  private nextId = 1;
  private readonly pending = new Map<number, Pending>();
  private readonly diagnosticsListeners = new Set<(params: PublishDiagnosticsParams) => void>();
  private readonly restartListeners = new Set<() => void>();

  /** What the server can do, known once it has answered `initialize`. */
  readonly capabilities: Promise<ServerCapabilities>;

  constructor() {
    this.capabilities = this.start();
  }

  private start(): Promise<ServerCapabilities> {
    const worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    worker.onmessage = event => this.receive(event.data);
    worker.onerror = () => this.restart("the language server stopped");
    this.worker = worker;
    const capabilities = this.request<InitializeResult>("initialize", {
      processId: null,
      rootUri: null,
      capabilities: {},
    }).then(result => result.capabilities);
    this.notify("initialized", {});
    return capabilities;
  }

  private restart(reason: string) {
    this.worker?.terminate();
    this.worker = undefined;
    for (const pending of this.pending.values()) pending.reject(new Error(reason));
    this.pending.clear();
    const delay = RESTART_DELAYS_MS[this.restarts++];
    if (delay === undefined) {
      console.error(`The language server stopped and will not restart (${reason}). Reload the page.`);
      return;
    }
    setTimeout(() => {
      // A failed start reports itself through `onerror`, which calls `restart` again.
      this.start().catch(() => {});
      for (const listener of this.restartListeners) listener();
    }, delay);
  }

  /** Calls `listener` after a crashed server was replaced, so open documents can be sent again. */
  onRestart(listener: () => void): () => void {
    this.restartListeners.add(listener);
    return () => this.restartListeners.delete(listener);
  }

  private receive(message: unknown) {
    if (!isIncoming(message)) return;
    if ("method" in message && message.method === "trident/crashed") {
      console.error("The language server crashed and was restarted.", message.params);
      this.restart("the language server crashed");
      return;
    }
    if ("id" in message) {
      const pending = this.pending.get(message.id);
      this.pending.delete(message.id);
      if (message.error) pending?.reject(new Error(message.error.message));
      else pending?.resolve(message.result);
      return;
    }
    if (message.method === "textDocument/publishDiagnostics") {
      for (const listener of this.diagnosticsListeners) listener(message.params as PublishDiagnosticsParams);
    }
  }

  /** Sends a request and resolves with its result, or rejects with the server's error. */
  request<T>(method: string, params: unknown): Promise<T> {
    if (!this.worker) return Promise.reject(new Error("the language server is not running"));
    const id = this.nextId++;
    this.worker.postMessage({ jsonrpc: "2.0", id, method, params });
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve: result => resolve(result as T), reject });
    });
  }

  /** Dropped while no worker runs. Restart listeners send the open documents again. */
  notify(method: string, params: unknown) {
    this.worker?.postMessage({ jsonrpc: "2.0", method, params });
  }

  didOpen(uri: string, text: string, version: number) {
    this.notify("textDocument/didOpen", { textDocument: { uri, languageId: "trident", version, text } });
  }

  didClose(uri: string) {
    this.notify("textDocument/didClose", { textDocument: { uri } });
  }

  didChange(uri: string, text: string, version: number) {
    this.notify("textDocument/didChange", { textDocument: { uri, version }, contentChanges: [{ text }] });
  }

  scene(uri: string, pins: Pin[]): Promise<SceneResult> {
    return this.request("trident/scene", { textDocument: { uri }, pins });
  }

  /** With `format`, the edit also formats the document. */
  canvasEdit(uri: string, op: EditOp, format: boolean): Promise<WorkspaceEdit> {
    return this.request("trident/canvasEdit", { textDocument: { uri }, op, format });
  }

  /** Calls `listener` for every diagnostics notification. Returns an unsubscribe function. */
  onDiagnostics(listener: (params: PublishDiagnosticsParams) => void): () => void {
    this.diagnosticsListeners.add(listener);
    return () => this.diagnosticsListeners.delete(listener);
  }
}

export const lsp = new LspClient();
