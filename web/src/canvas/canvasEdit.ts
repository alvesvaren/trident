import type { EditOp } from "../../wasm/trident";
import { activeDocument, applyIfUnchanged } from "../editor/document";
import { getAutoFormat } from "../editor/settings";
import { lsp } from "../lsp/client";

/**
 * Turns a canvas action into a source edit on the active document, as one undo step. If the text
 * changed while the server worked, for example by typing, the action is dropped.
 */
export async function commitCanvasEdit(op: EditOp) {
  const doc = activeDocument();
  const version = doc.model.getVersionId();
  const edit = await lsp.canvasEdit(doc.uri, op, getAutoFormat());
  applyIfUnchanged(doc, version, edit);
}
