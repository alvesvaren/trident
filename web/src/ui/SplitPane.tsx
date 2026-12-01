import { useRef, useState, useSyncExternalStore, type PointerEvent, type ReactNode } from "react";

const MIN_FRACTION = 0.2;
const MAX_FRACTION = 0.8;
const STACKED_QUERY = "(max-width: 767px)";

function subscribeStacked(listener: () => void) {
  const media = window.matchMedia(STACKED_QUERY);
  media.addEventListener("change", listener);
  return () => media.removeEventListener("change", listener);
}

const isStacked = () => window.matchMedia(STACKED_QUERY).matches;

/**
 * Two panes with a draggable divider, keeping 20% to 80% for the leading pane.
 * Side by side (`start` then `end`) on wide viewports; stacked (`end` on top, `start` below) on mobile.
 */
export function SplitPane({ start, end }: { start: ReactNode; end: ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  const stacked = useSyncExternalStore(subscribeStacked, isStacked, () => false);
  const [fraction, setFraction] = useState(0.5);
  const [dragging, setDragging] = useState(false);

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!dragging || !root.current) return;
    const box = root.current.getBoundingClientRect();
    const raw = stacked ? (e.clientY - box.top) / box.height : (e.clientX - box.left) / box.width;
    setFraction(Math.min(MAX_FRACTION, Math.max(MIN_FRACTION, raw)));
  };

  const stop = () => setDragging(false);

  // `flex-col-reverse` puts `end` (preview) on top on mobile without remounting either pane on resize.
  const handleClass = stacked
    ? "h-1.5 shrink-0 cursor-row-resize touch-none transition-colors hover:bg-accent"
    : "w-1 shrink-0 cursor-col-resize touch-none transition-colors hover:bg-accent";

  return (
    <div ref={root} className={stacked ? "flex h-full flex-col-reverse" : "flex h-full"}>
      <div className={stacked ? "min-h-0 flex-1" : "min-w-0"} style={stacked ? undefined : { width: `${fraction * 100}%` }}>
        {start}
      </div>
      <div
        role="separator"
        aria-orientation={stacked ? "horizontal" : "vertical"}
        className={`${handleClass} ${dragging ? "bg-accent" : "bg-control-border"}`}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={stop}
        onPointerCancel={stop}
      />
      <div className={stacked ? "min-h-0" : "min-w-0 flex-1"} style={stacked ? { height: `${fraction * 100}%` } : undefined}>
        {end}
      </div>
    </div>
  );
}
