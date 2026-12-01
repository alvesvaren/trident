import { useSyncExternalStore } from "react";
import type { Diagnostic, Range, WorkspaceEdit } from "vscode-languageserver-protocol";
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

export const DOC_URI = "trident:///doc-1.trd";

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

/** The document's text. The Monaco model is its only copy, and its undo stack. */
export const model = monaco.editor.createModel(loadText(), LANGUAGE_ID, monaco.Uri.parse(DOC_URI));
model.setEOL(monaco.editor.EndOfLineSequence.LF);

lsp.didOpen(DOC_URI, model.getValue(), model.getVersionId());

let saveTimer: ReturnType<typeof setTimeout> | undefined;
model.onDidChangeContent(() => {
  lsp.didChange(DOC_URI, model.getValue(), model.getVersionId());
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => save(model.getValue()), SAVE_DELAY_MS);
});

const SEVERITY: Record<number, monaco.MarkerSeverity> = {
  1: monaco.MarkerSeverity.Error,
  2: monaco.MarkerSeverity.Warning,
  3: monaco.MarkerSeverity.Info,
  4: monaco.MarkerSeverity.Hint,
};

const toMonacoRange = (r: Range) => new monaco.Range(r.start.line + 1, r.start.character + 1, r.end.line + 1, r.end.character + 1);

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
  if (uri === DOC_URI) monaco.editor.setModelMarkers(model, "trident", diagnostics.map(toMarker));
});

const subscribe = (onChange: () => void) => {
  const listener = model.onDidChangeContent(onChange);
  return () => listener.dispose();
};

/** Re-renders when the text changes. Returns the model's version id. */
export function useSourceVersion(): number {
  return useSyncExternalStore(subscribe, () => model.getVersionId());
}

/** Applies a server edit as one undo step. */
export function applyWorkspaceEdit(edit: WorkspaceEdit) {
  const edits = edit.changes?.[DOC_URI] ?? [];
  if (edits.length === 0) return;
  model.pushStackElement();
  model.pushEditOperations([], edits.map(e => ({ range: toMonacoRange(e.range), text: e.newText })), () => null);
  model.pushStackElement();
}

let activeEditor: monaco.editor.IStandaloneCodeEditor | undefined;

export function setActiveEditor(editor: monaco.editor.IStandaloneCodeEditor | undefined) {
  activeEditor = editor;
}

/** Undo or redo from outside the editor, such as from the canvas. */
export function runEditorCommand(command: "undo" | "redo") {
  activeEditor?.trigger("canvas", command, null);
}
