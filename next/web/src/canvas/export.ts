import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import type { Scene } from "../../wasm/trident";
import { SceneSvg, viewport } from "./SceneSvg";

export const PNG_SCALES = [1, 2, 5] as const;
export type PngScale = (typeof PNG_SCALES)[number];

/** Replaces every `var(--color-...)` with the value `resolve` gives, so the file stands alone. */
export function inlineColorVariables(svg: string, resolve: (name: string) => string): string {
  return svg.replace(/var\((--color-[\w-]+)\)/g, (_, name: string) => resolve(name));
}

function themeValue(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

/** The diagram as a standalone SVG document with a transparent background. */
function standaloneSvg(scene: Scene): string {
  const markup = renderToStaticMarkup(createElement(SceneSvg, { scene, interactive: false }));
  return inlineColorVariables(markup, themeValue);
}

function download(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

export function exportSvg(scene: Scene) {
  download(new Blob([standaloneSvg(scene)], { type: "image/svg+xml" }), "diagram.svg");
}

export async function exportPng(scene: Scene, scale: PngScale) {
  const view = viewport(scene.bounds);
  const image = new Image();
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(standaloneSvg(scene))}`;
  await image.decode();

  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(view.w * scale);
  canvas.height = Math.ceil(view.h * scale);
  canvas.getContext("2d")?.drawImage(image, 0, 0, canvas.width, canvas.height);
  const blob = await new Promise<Blob | null>(done => canvas.toBlob(done, "image/png"));
  if (blob) download(blob, `diagram-${scale}x.png`);
}
