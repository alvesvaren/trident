import { useRef, useState, type PointerEvent, type ReactNode } from "react";

const MIN_FRACTION = 0.2;
const MAX_FRACTION = 0.8;

/** Two panes side by side with a draggable divider. The start pane keeps 20% to 80% of the width. */
export function SplitPane({ start, end }: { start: ReactNode; end: ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  const [fraction, setFraction] = useState(0.5);
  const [dragging, setDragging] = useState(false);

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging || !root.current) return;
    const box = root.current.getBoundingClientRect();
    const next = (e.clientX - box.left) / box.width;
    setFraction(Math.min(MAX_FRACTION, Math.max(MIN_FRACTION, next)));
  };

  const stop = () => setDragging(false);

  return (
    <div ref={root} className="flex h-full">
      <div className="min-w-0" style={{ width: `${fraction * 100}%` }}>
        {start}
      </div>
      <div
        role="separator"
        aria-orientation="vertical"
        className={`w-1 shrink-0 cursor-col-resize touch-none transition-colors hover:bg-accent ${dragging ? "bg-accent" : "bg-control-border"}`}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={stop}
        onPointerCancel={stop}
      />
      <div className="min-w-0 flex-1">{end}</div>
    </div>
  );
}
