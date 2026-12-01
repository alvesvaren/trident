import { useSyncExternalStore } from "react";
import type { Diagnostic, Position, Range, WorkspaceEdit } from "vscode-languageserver-protocol";
import { lsp } from "../lsp/client";
import { LANGUAGE_ID, monaco } from "./monaco";

/** The key the previous app saved under, so existing work opens here too. */
const STORAGE_KEY = "trident-editor-code";
const SAVE_DELAY_MS = 400;

const SAMPLE = `abstract class *Shape* {
    + area(): number
}
class Circle {
    + radius: number
}
interface Drawable
Circle --|> Shape
Shape ..|> Drawable
`;

/** An open document: its URI and the Monaco model that holds its text and undo stack. */
export interface OpenDocument {
  uri: string;
  model: monaco.editor.ITextModel;
}

function loadText(): string {
  try {
    return localStorage.getItem(STORAGE_KEY) ?? SAMPLE;
  } catch {
    return SAMPLE;
  }
}

function save(text: string) {
  try {
    localStorage.setItem(STORAGE_KEY, text);
  } catch {
    // Storage can be full or blocked. The document stays in the editor.
  }
}

/** Opens a model for `uri`, keeps the language server in sync with it, and saves it on change. */
function open(uri: string, text: string, onSave: (text: string) => void): OpenDocument {
  const model = monaco.editor.createModel(text, LANGUAGE_ID, monaco.Uri.parse(uri));
  model.setEOL(monaco.editor.EndOfLineSequence.LF);
  lsp.didOpen(uri, model.getValue(), model.getVersionId());
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  model.onDidChangeContent(() => {
    lsp.didChange(uri, model.getValue(), model.getVersionId());
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => onSave(model.getValue()), SAVE_DELAY_MS);
  });
  return { uri, model };
}

let active: OpenDocument = open("trident:///doc-1.trd", loadText(), save);
const activeListeners = new Set<() => void>();

/** The document shown in the editor and on the canvas. */
export function activeDocument(): OpenDocument {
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

/** Applies a server edit to the documents it names, each as one undo step. */
export function applyWorkspaceEdit(edit: WorkspaceEdit) {
  for (const [uri, edits] of Object.entries(edit.changes ?? {})) {
    const model = monaco.editor.getModel(monaco.Uri.parse(uri));
    if (!model || edits.length === 0) continue;
    model.pushStackElement();
    model.pushEditOperations([], edits.map(e => ({ range: toMonacoRange(e.range), text: e.newText })), () => null);
    model.pushStackElement();
  }
}

let activeEditor: monaco.editor.IStandaloneCodeEditor | undefined;

export function setActiveEditor(editor: monaco.editor.IStandaloneCodeEditor | undefined) {
  activeEditor = editor;
}

/** Undo or redo from outside the editor, such as from the canvas. */
export function runEditorCommand(command: "undo" | "redo") {
  activeEditor?.trigger("canvas", command, null);
}
