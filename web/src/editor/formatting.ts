import type { TextEdit } from "vscode-languageserver-protocol";
import { lsp } from "../lsp/client";
import { activeDocument, applyIfUnchanged, toMonacoRange } from "./document";
import { LANGUAGE_ID, monaco } from "./monaco";

const OPTIONS = { tabSize: 4, insertSpaces: true };

const toMonacoEdits = (edits: TextEdit[]) => edits.map(e => ({ range: toMonacoRange(e.range), text: e.newText }));

monaco.languages.registerDocumentFormattingEditProvider(LANGUAGE_ID, {
  async provideDocumentFormattingEdits(model) {
    const edits = await lsp.request<TextEdit[]>("textDocument/formatting", {
      textDocument: { uri: model.uri.toString() },
      options: OPTIONS,
    });
    return toMonacoEdits(edits);
  },
});

monaco.languages.registerOnTypeFormattingEditProvider(LANGUAGE_ID, {
  autoFormatTriggerCharacters: ["}", "\n"],
  async provideOnTypeFormattingEdits(model, position, ch) {
    const edits = await lsp.request<TextEdit[]>("textDocument/onTypeFormatting", {
      textDocument: { uri: model.uri.toString() },
      position: { line: position.lineNumber - 1, character: position.column - 1 },
      ch,
      options: OPTIONS,
    });
    return toMonacoEdits(edits);
  },
});

/** Formats the whole active document as one undo step, unless the text changed meanwhile. */
export async function formatActiveDocument() {
  const doc = activeDocument();
  const version = doc.model.getVersionId();
  const edits = await lsp.request<TextEdit[]>("textDocument/formatting", { textDocument: { uri: doc.uri }, options: OPTIONS });
  applyIfUnchanged(doc, version, { changes: { [doc.uri]: edits } });
}
