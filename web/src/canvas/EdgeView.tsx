import type { EdgePath } from "../../wasm/trident";
import { markerUrl } from "./markers";
import { TextRuns } from "./TextRuns";

export function EdgeView({ edge }: { edge: EdgePath }) {
  const { label } = edge;
  return (
    <g data-key={edge.key}>
      <path
        d={edge.d}
        fill="none"
        stroke="var(--color-edge)"
        strokeWidth={1}
        strokeDasharray={edge.line === "dashed" ? "5 4" : undefined}
        markerStart={markerUrl(edge.start)}
        markerEnd={markerUrl(edge.end)}
      />
      {label && (
        <>
          <rect x={label.rect.x} y={label.rect.y} width={label.rect.w} height={label.rect.h} fill="var(--color-canvas)" />
          <text
            x={label.rect.x + label.rect.w / 2}
            y={label.rect.y + label.rect.h / 2}
            fontSize={label.size}
            textAnchor="middle"
            dominantBaseline="central"
            fill="var(--color-text)"
          >
            <TextRuns runs={label.runs} />
          </text>
        </>
      )}
    </g>
  );
}
