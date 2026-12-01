import type { Head } from "../../wasm/trident";

/** The `<marker>` id for each head. `satisfies` makes a new head a compile error until drawn. */
export const MARKER_ID = {
  none: null,
  arrow: "head-arrow",
  roundedArrow: "head-rounded-arrow",
  triangle: "head-triangle",
  diamondFilled: "head-diamond-filled",
  diamondEmpty: "head-diamond-empty",
} as const satisfies Record<Head, string | null>;

export function markerUrl(head: Head): string | undefined {
  const id = MARKER_ID[head];
  return id ? `url(#${id})` : undefined;
}

/** Marker shapes, oriented along the path at either end. */
export function MarkerDefs() {
  return (
    <defs>
      <marker id={MARKER_ID.arrow} markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto-start-reverse">
        <polyline points="1 1, 7 4, 1 7" fill="var(--color-marker-fill)" stroke="var(--color-edge)" strokeWidth="1" />
        <line x1="0" y1="4" x2="7" y2="4" stroke="var(--color-edge)" strokeWidth="1" />
      </marker>
      <marker id={MARKER_ID.roundedArrow} markerWidth="8" markerHeight="8" refX="3" refY="4" orient="auto-start-reverse">
        <path d="M 1 1 Q 5 4, 1 7" fill="none" stroke="var(--color-edge)" strokeWidth="1" />
      </marker>
      <marker id={MARKER_ID.triangle} markerWidth="10" markerHeight="9" refX="9" refY="4.5" orient="auto-start-reverse">
        <polygon points="1 1, 9 4.5, 1 8" fill="var(--color-marker-fill)" stroke="var(--color-edge)" strokeWidth="1" />
      </marker>
      <marker id={MARKER_ID.diamondFilled} markerWidth="13" markerHeight="10" refX="11" refY="5" orient="auto-start-reverse">
        <polygon points="0 5, 6 1, 12 5, 6 9" fill="var(--color-edge)" />
      </marker>
      <marker id={MARKER_ID.diamondEmpty} markerWidth="13" markerHeight="10" refX="11" refY="5" orient="auto-start-reverse">
        <polygon points="0 5, 6 1, 12 5, 6 9" fill="var(--color-marker-fill)" stroke="var(--color-edge)" strokeWidth="1" />
      </marker>
    </defs>
  );
}
