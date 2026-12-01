import type { Rect } from "../../wasm/trident";

export const MIN_SIZE = 40;

type Fraction = 0 | 0.5 | 1;

/**
 * Where each handle sits on the item, as a fraction of its width and height. A fraction of 0
 * or 1 means the handle moves that edge, 0.5 means it leaves that axis alone.
 */
export const HANDLES = {
  nw: { fx: 0, fy: 0, cursor: "nwse-resize" },
  n: { fx: 0.5, fy: 0, cursor: "ns-resize" },
  ne: { fx: 1, fy: 0, cursor: "nesw-resize" },
  e: { fx: 1, fy: 0.5, cursor: "ew-resize" },
  se: { fx: 1, fy: 1, cursor: "nwse-resize" },
  s: { fx: 0.5, fy: 1, cursor: "ns-resize" },
  sw: { fx: 0, fy: 1, cursor: "nesw-resize" },
  w: { fx: 0, fy: 0.5, cursor: "ew-resize" },
} as const satisfies Record<string, { fx: Fraction; fy: Fraction; cursor: string }>;

export type Handle = keyof typeof HANDLES;

/** One axis of a resize: the opposite edge stays put, and the size never drops below the minimum. */
function resizeAxis(pos: number, size: number, delta: number, fraction: Fraction): [number, number] {
  if (fraction === 0.5) return [pos, size];
  if (fraction === 1) return [pos, Math.max(MIN_SIZE, size + delta)];
  const next = Math.max(MIN_SIZE, size - delta);
  return [pos + size - next, next];
}

/** The rectangle after dragging `handle` by `(dx, dy)`. */
export function resized(start: Rect, handle: Handle, dx: number, dy: number): Rect {
  const { fx, fy } = HANDLES[handle];
  const [x, w] = resizeAxis(start.x, start.w, dx, fx);
  const [y, h] = resizeAxis(start.y, start.h, dy, fy);
  return { x, y, w, h };
}
