import type { PointerEventHandler } from "react";
import type { Item, Outline, Tone } from "../../wasm/trident";
import { ResizeHandles } from "./ResizeHandles";
import type { Handle } from "./resize";
import { TextRuns } from "./TextRuns";

/** The theme token family for each tone. */
const TONE = {
  class: "class",
  interface: "interface",
  enum: "enum",
  struct: "struct",
  record: "struct",
  trait: "trait",
  object: "object",
  shape: "shape",
  group: "group",
} as const satisfies Record<Tone, string>;

const DOUBLE_BORDER_INSET = 4;
const GROUP_LABEL_PAD = 6;

function OutlineShape({ outline, w, h, inset = 0, fill, stroke }: { outline: Outline; w: number; h: number; inset?: number; fill: string; stroke: string }) {
  const [x0, y0, x1, y1] = [inset, inset, w - inset, h - inset];
  const paint = { fill, stroke, strokeWidth: 1 };
  switch (outline.type) {
    case "rect":
      return <rect x={x0} y={y0} width={x1 - x0} height={y1 - y0} rx={outline.radius} {...paint} />;
    case "ellipse":
      return <ellipse cx={w / 2} cy={h / 2} rx={(x1 - x0) / 2} ry={(y1 - y0) / 2} {...paint} />;
    case "diamond":
      return <polygon points={`${w / 2},${y0} ${x1},${h / 2} ${w / 2},${y1} ${x0},${h / 2}`} {...paint} />;
    case "triangle":
      return <polygon points={`${w / 2},${y0} ${x1},${y1} ${x0},${y1}`} {...paint} />;
  }
}

/** Click to drop the item's `@pos`. Its press must not reach the item, which would drag. */
function LockIcon({ x, y, onUnlock }: { x: number; y: number; onUnlock: () => void }) {
  return (
    <g
      transform={`translate(${x}, ${y})`}
      stroke="var(--color-text-muted)"
      fill="none"
      strokeWidth={1.5}
      strokeLinecap="round"
      className="cursor-pointer"
      onPointerDown={e => e.stopPropagation()}
      onClick={onUnlock}
    >
      <title>Unlock</title>
      <rect x={-2} y={0} width={16} height={16} fill="transparent" stroke="none" />
      <rect x={1.5} y={5} width={9} height={6} rx={1} />
      <path d="M3.5 5V3.5a2.5 2.5 0 0 1 5 0V5" />
    </g>
  );
}

interface ItemViewProps {
  item: Item;
  interactive: boolean;
  onPointerDown?: PointerEventHandler<SVGGElement>;
  onHandlePointerDown?: (handle: Handle) => PointerEventHandler<SVGRectElement>;
  onUnlock?: () => void;
}

export function ItemView({ item, interactive, onPointerDown, onHandlePointerDown, onUnlock }: ItemViewProps) {
  const { w, h } = item.rect;
  const tone = TONE[item.tone];
  const isGroup = item.role === "group";
  const fill = isGroup ? "var(--color-group-bg)" : "var(--color-node-bg)";
  const stroke = `var(--color-${tone}-border)`;
  const draggable = interactive && item.caps.movable;
  const groupLabel = isGroup ? item.lines[0] : undefined;
  const labelWidth = groupLabel ? groupLabel.runs.map(r => r.text).join("").length * groupLabel.size * 0.6 + 2 * GROUP_LABEL_PAD : 0;

  return (
    <g
      transform={`translate(${item.rect.x}, ${item.rect.y})`}
      onPointerDown={onPointerDown}
      className={draggable ? "group/item cursor-grab" : undefined}
      data-key={item.key}
      data-role={item.role}
      data-movable={draggable || undefined}
    >
      <OutlineShape outline={item.outline} w={w} h={h} fill={fill} stroke={stroke} />
      {item.border === "double" && <OutlineShape outline={item.outline} w={w} h={h} inset={DOUBLE_BORDER_INSET} fill="none" stroke={stroke} />}
      {item.rules.map(y => (
        <line key={y} x1={0} x2={w} y1={y} y2={y} stroke="var(--color-node-rule)" strokeWidth={1} />
      ))}
      {groupLabel && <rect x={groupLabel.x - GROUP_LABEL_PAD} y={-10} width={labelWidth} height={20} fill="var(--color-canvas)" />}
      {item.lines.map((line, i) => (
        <text
          key={i}
          x={line.x}
          y={line.y}
          fontSize={line.size}
          fontWeight={line.bold ? "bold" : undefined}
          textAnchor={line.anchor === "middle" ? "middle" : "start"}
          fill={line.role === "title" ? `var(--color-${tone}-title)` : "var(--color-text)"}
          data-role={line.role}
        >
          <TextRuns runs={line.runs} />
        </text>
      ))}
      {interactive && item.locked && !isGroup && onUnlock && <LockIcon x={w - 20} y={6} onUnlock={onUnlock} />}
      {interactive && item.caps.resizable && onHandlePointerDown && <ResizeHandles w={w} h={h} onPointerDown={onHandlePointerDown} />}
    </g>
  );
}
