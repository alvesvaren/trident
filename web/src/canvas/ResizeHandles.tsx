import type { PointerEventHandler } from "react";
import { HANDLES, type Handle } from "./resize";

const HANDLE_SIZE = 8;

interface ResizeHandlesProps {
  w: number;
  h: number;
  onPointerDown: (handle: Handle) => PointerEventHandler<SVGRectElement>;
}

/** Eight grips on the border of an item. They show while the item is hovered. */
export function ResizeHandles({ w, h, onPointerDown }: ResizeHandlesProps) {
  return (
    <g className="opacity-0 group-hover/item:opacity-100">
      {(Object.keys(HANDLES) as Handle[]).map(handle => {
        const { fx, fy, cursor } = HANDLES[handle];
        return (
          <rect
            key={handle}
            x={fx * w - HANDLE_SIZE / 2}
            y={fy * h - HANDLE_SIZE / 2}
            width={HANDLE_SIZE}
            height={HANDLE_SIZE}
            fill="var(--color-canvas)"
            stroke="var(--color-accent)"
            strokeWidth={1}
            style={{ cursor }}
            onPointerDown={onPointerDown(handle)}
          />
        );
      })}
    </g>
  );
}
