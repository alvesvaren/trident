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

/** JSON-RPC over `postMessage` to the language server in a Web Worker. */
class LspClient {
  private readonly worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  private nextId = 1;
  private readonly pending = new Map<number, Pending>();
  private readonly diagnosticsListeners = new Set<(params: PublishDiagnosticsParams) => void>();

  /** What the server can do, known once it has answered `initialize`. */
  readonly capabilities: Promise<ServerCapabilities>;

  constructor() {
    this.worker.onmessage = event => this.receive(event.data);
    this.capabilities = this.request<InitializeResult>("initialize", {
      processId: null,
      rootUri: null,
      capabilities: {},
    }).then(result => result.capabilities);
    this.notify("initialized", {});
  }

  private receive(message: unknown) {
    if (!isIncoming(message)) return;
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
    const id = this.nextId++;
    this.worker.postMessage({ jsonrpc: "2.0", id, method, params });
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, { resolve: result => resolve(result as T), reject });
    });
  }

  notify(method: string, params: unknown) {
    this.worker.postMessage({ jsonrpc: "2.0", method, params });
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
