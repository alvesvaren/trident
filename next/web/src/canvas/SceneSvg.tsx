import type { PointerEventHandler } from "react";
import type { Item, Rect, Scene } from "../../wasm/trident";
import { EdgeView } from "./EdgeView";
import { ItemView } from "./ItemView";
import { MarkerDefs } from "./markers";
import type { Handle } from "./resize";

/** Room around the diagram, so borders and markers at the edge are not clipped. */
export const SCENE_MARGIN = 40;

export function viewport(bounds: Rect): Rect {
  return { x: bounds.x - SCENE_MARGIN, y: bounds.y - SCENE_MARGIN, w: bounds.w + 2 * SCENE_MARGIN, h: bounds.h + 2 * SCENE_MARGIN };
}

interface SceneSvgProps {
  scene: Scene;
  /** Draws editing affordances such as lock icons. Off for export. */
  interactive: boolean;
  onItemPointerDown?: (item: Item) => PointerEventHandler<SVGGElement>;
  onHandlePointerDown?: (item: Item) => (handle: Handle) => PointerEventHandler<SVGRectElement>;
  onUnlock?: (item: Item) => void;
}

/** The whole diagram. One SVG unit is one world pixel. */
export function SceneSvg({ scene, interactive, onItemPointerDown, onHandlePointerDown, onUnlock }: SceneSvgProps) {
  const view = viewport(scene.bounds);
  const groups = scene.items.filter(i => i.role === "group");
  const nodes = scene.items.filter(i => i.role === "node");
  const item = (i: Item) => (
    <ItemView
      key={i.key}
      item={i}
      interactive={interactive}
      onPointerDown={onItemPointerDown?.(i)}
      onHandlePointerDown={onHandlePointerDown?.(i)}
      onUnlock={onUnlock && (() => onUnlock(i))}
    />
  );

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width={view.w}
      height={view.h}
      viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`}
      fontFamily="'Fira Code VF', ui-monospace, monospace"
      className="overflow-visible"
    >
      <MarkerDefs />
      {groups.map(item)}
      {scene.edges.map(edge => (
        <EdgeView key={edge.key} edge={edge} />
      ))}
      {nodes.map(item)}
    </svg>
  );
}
