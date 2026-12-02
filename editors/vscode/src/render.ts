// Renders Trident source to SVG with the bundled WASM build, the same drawing as
// `trd render --format svg`.

import { ColorThemeKind, window } from "vscode";
import { renderSvg as render } from "../wasm/trident";

export type Theme = "light" | "dark";

/** The diagram theme that suits the editor's colour theme. */
export function editorTheme(): Theme {
  const kind = window.activeColorTheme.kind;
  return kind === ColorThemeKind.Light || kind === ColorThemeKind.HighContrastLight ? "light" : "dark";
}

let renders = 0;

/**
 * Gives every `id` in the SVG a prefix of its own. Markers and masks are found by id, so two
 * diagrams on one page would otherwise draw with each other's.
 */
function scopeIds(svg: string): string {
  const prefix = `trd${++renders}-`;
  return svg.replace(/\bid="([^"]+)"/g, `id="${prefix}$1"`).replace(/url\(#([^)]+)\)/g, `url(#${prefix}$1)`);
}

/** Why a render failed, in words for the user. */
export function describe(error: unknown): string {
  return `Trident could not draw this diagram: ${error instanceof Error ? error.message : String(error)}`;
}

/** `editable` marks nodes and groups with their keys and `@pos`, so the preview can move them. */
export function renderSvg(source: string, theme: Theme, editable = false): string {
  return scopeIds(render(source, theme, editable));
}
