import { useRef, useState, type PointerEvent } from "react";
import type { Item, Pin, Pt, Scene } from "../../wasm/trident";
import { applyWorkspaceEdit, DOC_URI } from "../editor/document";
import { lsp } from "../lsp/client";
import { sceneStore } from "./sceneStore";

/**
 * When one layout takes longer than this, neighbours stop following the drag: everything else
 * is pinned where it is and only edges re-route until the drop.
 */
const LIVE_LAYOUT_CUTOFF_MS = 120;
/** Pointer travel, in screen pixels, below which a press is a click and edits nothing. */
const CLICK_SLOP = 3;

export interface Drag {
  key: string;
  /** Where the item sits relative to its parent, as `@pos` will record it. */
  local: Pt;
}

interface Session {
  key: string;
  pointerStart: Pt;
  localStart: Pt;
  local: Pt;
  scale: number;
  /** Everything else pinned in place, used when live layout is too slow. */
  frozen: Pin[];
  moved: boolean;
}

function freeze(scene: Scene, except: string): Pin[] {
  return scene.items.filter(i => i.key !== except).map(i => ({ key: i.key, x: i.local.x, y: i.local.y }));
}

/**
 * Drags items with the primary button. Other buttons are left to the canvas, so a middle-button
 * pan that starts on a group pans instead of moving it.
 *
 * The session lives in a ref because pointer events can outrun renders: a quick release must
 * see the last move. Only what is drawn goes through state.
 */
export function usePointerDrag(scene: Scene | undefined, getScale: () => number) {
  const session = useRef<Session | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [pressing, setPressing] = useState(false);

  const onItemPointerDown = (item: Item) => (e: PointerEvent<SVGGElement>) => {
    if (e.button !== 0 || !item.caps.movable || !scene) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    session.current = {
      key: item.key,
      pointerStart: { x: e.clientX, y: e.clientY },
      localStart: item.local,
      local: item.local,
      scale: getScale(),
      frozen: freeze(scene, item.key),
      moved: false,
    };
    setPressing(true);
  };

  const onPointerMove = (e: PointerEvent) => {
    const s = session.current;
    if (!s) return;
    const dx = e.clientX - s.pointerStart.x;
    const dy = e.clientY - s.pointerStart.y;
    s.moved ||= Math.hypot(dx, dy) > CLICK_SLOP;
    if (!s.moved) return;
    s.local = { x: s.localStart.x + Math.round(dx / s.scale), y: s.localStart.y + Math.round(dy / s.scale) };
    setDrag({ key: s.key, local: s.local });

    const pin: Pin = { key: s.key, x: s.local.x, y: s.local.y };
    const live = sceneStore.lastDurationMs <= LIVE_LAYOUT_CUTOFF_MS;
    sceneStore.setPins(live ? [pin] : [...s.frozen, pin]);
  };

  const onPointerUp = async () => {
    const s = session.current;
    session.current = null;
    setPressing(false);
    setDrag(null);
    if (!s?.moved) return;
    try {
      const edit = await lsp.canvasEdit(DOC_URI, { type: "SetRect", key: s.key, x: s.local.x, y: s.local.y });
      applyWorkspaceEdit(edit);
    } finally {
      sceneStore.setPins([]);
    }
  };

  const pointerHandlers = { onPointerMove, onPointerUp, onPointerCancel: onPointerUp };
  return { drag, pressing, onItemPointerDown, pointerHandlers };
}
