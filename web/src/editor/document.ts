import { useSyncExternalStore } from "react";
import type { Diagnostic, Position, Range, WorkspaceEdit } from "vscode-languageserver-protocol";
import { lsp } from "../lsp/client";
import { LANGUAGE_ID, monaco } from "./monaco";

const SAVE_DELAY_MS = 400;

/** Saves still waiting for their delay. They run at once when the page goes away. */
const pendingSaves = new Map<string, () => void>();
window.addEventListener("pagehide", () => {
  for (const save of pendingSaves.values()) save();
  pendingSaves.clear();
});

/** An open document: its URI and the Monaco model that holds its text and undo stack. */
export interface OpenDocument {
  uri: string;
  model: monaco.editor.ITextModel;
}

/** Opens a model for `uri`, keeps the language server in sync with it, and reports its text shortly after each change. */
export function open(requestedUri: string, text: string, onSave: (text: string) => void): OpenDocument {
  const model = monaco.editor.createModel(text, LANGUAGE_ID, monaco.Uri.parse(requestedUri));
  // Monaco normalises URIs (`trident:///x.trd` becomes `trident:/x.trd`), and its providers report
  // the normalised form. The server must know the document by that same string.
  const uri = model.uri.toString();
  model.setEOL(monaco.editor.EndOfLineSequence.LF);
  lsp.didOpen(uri, model.getValue(), model.getVersionId());
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  const save = () => {
    clearTimeout(saveTimer);
    pendingSaves.delete(uri);
    if (!model.isDisposed()) onSave(model.getValue());
  };
  model.onDidChangeContent(() => {
    lsp.didChange(uri, model.getValue(), model.getVersionId());
    clearTimeout(saveTimer);
    saveTimer = setTimeout(save, SAVE_DELAY_MS);
    pendingSaves.set(uri, save);
  });
  return { uri, model };
}

/** Disposes the document's model and tells the language server it is gone. */
export function close(doc: OpenDocument) {
  pendingSaves.delete(doc.uri);
  lsp.didClose(doc.uri);
  doc.model.dispose();
}

let active: OpenDocument | undefined;
const activeListeners = new Set<() => void>();

/** The document shown in the editor and on the canvas. `documents/documents.ts` sets it and must load first. */
export function activeDocument(): OpenDocument {
  if (!active) throw new Error("No document is active yet");
  return active;
}

export function setActiveDocument(doc: OpenDocument) {
  active = doc;
  for (const listener of activeListeners) listener();
}

/** Calls `listener` whenever another document becomes active. Returns an unsubscribe function. */
export function onActiveDocumentChange(listener: () => void): () => void {
  activeListeners.add(listener);
  return () => activeListeners.delete(listener);
}

export function useActiveDocument(): OpenDocument {
  return useSyncExternalStore(onActiveDocumentChange, activeDocument);
}

const SEVERITY: Record<number, monaco.MarkerSeverity> = {
  1: monaco.MarkerSeverity.Error,
  2: monaco.MarkerSeverity.Warning,
  3: monaco.MarkerSeverity.Info,
  4: monaco.MarkerSeverity.Hint,
};

export const toMonacoRange = (r: Range) => new monaco.Range(r.start.line + 1, r.start.character + 1, r.end.line + 1, r.end.character + 1);

export const toLspPosition = (p: monaco.IPosition): Position => ({ line: p.lineNumber - 1, character: p.column - 1 });

export const toLspRange = (r: monaco.IRange): Range => ({
  start: toLspPosition({ lineNumber: r.startLineNumber, column: r.startColumn }),
  end: toLspPosition({ lineNumber: r.endLineNumber, column: r.endColumn }),
});

/** A server edit in the shape Monaco's rename and code action providers return. */
export function toMonacoWorkspaceEdit(edit: WorkspaceEdit): monaco.languages.WorkspaceEdit {
  const edits = Object.entries(edit.changes ?? {}).flatMap(([uri, textEdits]) =>
    textEdits.map(e => ({
      resource: monaco.Uri.parse(uri),
      textEdit: { range: toMonacoRange(e.range), text: e.newText },
      versionId: undefined,
    })),
  );
  return { edits };
}

function toMarker(d: Diagnostic): monaco.editor.IMarkerData {
  const range = toMonacoRange(d.range);
  return {
    ...range,
    // Zero-width ranges are invisible, so they cover one character instead.
    endColumn: range.isEmpty() ? range.endColumn + 1 : range.endColumn,
    severity: SEVERITY[d.severity ?? 1] ?? monaco.MarkerSeverity.Error,
    message: typeof d.message === "string" ? d.message : d.message.value,
    code: typeof d.code === "string" ? d.code : undefined,
    source: d.source,
  };
}

lsp.onDiagnostics(({ uri, diagnostics }) => {
  const model = monaco.editor.getModel(monaco.Uri.parse(uri));
  if (model) monaco.editor.setModelMarkers(model, "trident", diagnostics.map(toMarker));
});

// A crashed server comes back empty, so every open document is sent to it again.
lsp.onRestart(() => {
  for (const model of monaco.editor.getModels().filter(m => m.getLanguageId() === LANGUAGE_ID)) {
    lsp.didOpen(model.uri.toString(), model.getValue(), model.getVersionId());
  }
});

/**
 * Applies a server edit to `doc` as one undo step, if the text is still at `version`, the
 * version the server computed it from. Ranges from an older text would land in the wrong place,
 * so a stale edit is dropped and this returns false.
 */
export function applyIfUnchanged(doc: OpenDocument, version: number, edit: WorkspaceEdit): boolean {
  const { model } = doc;
  if (model.isDisposed() || model.getVersionId() !== version) return false;
  const edits = edit.changes?.[doc.uri] ?? [];
  if (edits.length === 0) return true;
  model.pushStackElement();
  model.pushEditOperations([], edits.map(e => ({ range: toMonacoRange(e.range), text: e.newText })), () => null);
  model.pushStackElement();
  return true;
}

let activeEditor: monaco.editor.IStandaloneCodeEditor | undefined;

export function setActiveEditor(editor: monaco.editor.IStandaloneCodeEditor | undefined) {
  activeEditor = editor;
}

/** Undo or redo from outside the editor, such as from the canvas. */
export function runEditorCommand(command: "undo" | "redo") {
  activeEditor?.trigger("canvas", command, null);
}
