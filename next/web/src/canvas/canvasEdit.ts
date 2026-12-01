import type { EditOp } from "../../wasm/trident";
import { activeDocument, applyWorkspaceEdit } from "../editor/document";
import { getAutoFormat } from "../editor/settings";
import { lsp } from "../lsp/client";

/** Turns a canvas action into a source edit on the active document, as one undo step. */
export async function commitCanvasEdit(op: EditOp) {
  const edit = await lsp.canvasEdit(activeDocument().uri, op, getAutoFormat());
  applyWorkspaceEdit(edit);
}
