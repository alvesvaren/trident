import { useRef, useState, type PointerEvent } from "react";
import type { EditOp, Item, Pin, Pt, Rect, Scene } from "../../wasm/trident";
import { commitCanvasEdit } from "./canvasEdit";
import { resized, type Handle } from "./resize";
import { sceneStore } from "./sceneStore";

/**
 * When one layout takes longer than this, neighbours stop following the drag: everything else
 * is pinned where it is and only edges re-route until the drop.
 */
const LIVE_LAYOUT_CUTOFF_MS = 120;
/** Pointer travel, in screen pixels, below which a press is a click and edits nothing. */
const CLICK_SLOP = 3;

/** The item being dragged: its place relative to its parent, and its size once it is resized. */
export interface Drag {
  key: string;
  local: Pt;
  size?: { w: number; h: number };
}

type Mode = "move" | Handle;

interface Session {
  key: string;
  implicit: boolean;
  mode: Mode;
  pointerStart: Pt;
  /** The item's local position and size when the press began. */
  start: Rect;
  current: Drag;
  scale: number;
  /** Everything else pinned in place, used when live layout is too slow. */
  frozen: Pin[];
  /**
   * Whether neighbours still follow the drag. Once one live layout is too slow, the rest of the
   * drag stays frozen: frozen layouts are fast, and going back to live would make the
   * neighbours jump on every other frame.
   */
  live: boolean;
  moved: boolean;
}

function freeze(scene: Scene, except: string): Pin[] {
  return scene.items.filter(i => i.key !== except).map(i => ({ key: i.key, x: i.local.x, y: i.local.y }));
}

/** What the drop writes to the source. Implicit nodes have no declaration yet, so they get one. */
function commitOp(s: Session): EditOp {
  const { key, local, size } = s.current;
  if (s.implicit) return { type: "Declare", id: key, x: local.x, y: local.y };
  return { type: "SetRect", key, x: local.x, y: local.y, w: size?.w, h: size?.h };
}

/**
 * Drags items with the primary button, by their body to move them or by a handle to resize
 * them. Other buttons are left to the canvas, so a middle-button pan that starts on a group
 * pans instead of moving it.
 *
 * The session lives in a ref because pointer events can outrun renders: a quick release must
 * see the last move. Only what is drawn goes through state.
 */
export function usePointerDrag(scene: Scene | undefined, getScale: () => number) {
  const session = useRef<Session | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  const [pressing, setPressing] = useState(false);

  const begin = (item: Item, mode: Mode, e: PointerEvent<Element>) => {
    if (e.button !== 0 || !scene) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    session.current = {
      key: item.key,
      implicit: item.implicit,
      mode,
      pointerStart: { x: e.clientX, y: e.clientY },
      start: { x: item.local.x, y: item.local.y, w: item.rect.w, h: item.rect.h },
      current: { key: item.key, local: item.local },
      scale: getScale(),
      frozen: freeze(scene, item.key),
      live: true,
      moved: false,
    };
    setPressing(true);
  };

  const onItemPointerDown = (item: Item) => (e: PointerEvent<SVGGElement>) => {
    if (item.caps.movable) begin(item, "move", e);
  };

  const onHandlePointerDown = (item: Item) => (handle: Handle) => (e: PointerEvent<SVGRectElement>) => {
    if (item.caps.resizable) begin(item, handle, e);
  };

  const onPointerMove = (e: PointerEvent) => {
    const s = session.current;
    if (!s) return;
    const dx = e.clientX - s.pointerStart.x;
    const dy = e.clientY - s.pointerStart.y;
    s.moved ||= Math.hypot(dx, dy) > CLICK_SLOP;
    if (!s.moved) return;
    const [wx, wy] = [Math.round(dx / s.scale), Math.round(dy / s.scale)];

    let pin: Pin;
    if (s.mode === "move") {
      s.current = { key: s.key, local: { x: s.start.x + wx, y: s.start.y + wy } };
      pin = { key: s.key, ...s.current.local };
    } else {
      const { x, y, w, h } = resized(s.start, s.mode, wx, wy);
      s.current = { key: s.key, local: { x, y }, size: { w, h } };
      pin = { key: s.key, x, y, w, h };
    }
    setDrag(s.current);

    s.live &&= sceneStore.lastDurationMs <= LIVE_LAYOUT_CUTOFF_MS;
    sceneStore.setPins(s.live ? [pin] : [...s.frozen, pin]);
  };

  const onPointerUp = async () => {
    const s = session.current;
    session.current = null;
    setPressing(false);
    setDrag(null);
    if (!s?.moved) return;
    try {
      await commitCanvasEdit(commitOp(s));
    } finally {
      sceneStore.setPins([]);
    }
  };

  const pointerHandlers = { onPointerMove, onPointerUp, onPointerCancel: onPointerUp };
  return { drag, pressing, onItemPointerDown, onHandlePointerDown, pointerHandlers };
}
