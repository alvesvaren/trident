import type { Run } from "../../wasm/trident";

/** Styled runs as `<tspan>`s. Place inside a `<text>`. */
export function TextRuns({ runs }: { runs: Run[] }) {
  return runs.map((run, i) => (
    <tspan
      key={i}
      fontStyle={run.italic ? "italic" : undefined}
      textDecoration={run.underline === "none" ? undefined : "underline"}
      style={run.underline === "dashed" ? { textDecorationStyle: "dashed" } : undefined}
    >
      {run.text}
    </tspan>
  ));
}
