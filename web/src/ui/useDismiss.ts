import { useEffect, type RefObject } from "react";

/** Calls `onDismiss` on a press outside `ref` or on Escape, while `enabled`. */
export function useDismiss(ref: RefObject<HTMLElement | null>, enabled: boolean, onDismiss: () => void) {
  useEffect(() => {
    if (!enabled) return;
    const onPointerDown = (event: PointerEvent) => {
      if (event.target instanceof Node && !ref.current?.contains(event.target)) onDismiss();
    };
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") onDismiss();
    };
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [ref, enabled, onDismiss]);
}
