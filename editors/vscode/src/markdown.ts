// Draws ```trd code blocks in VS Code's Markdown preview.

import type MarkdownIt from "markdown-it";
import { describe, renderSvgSync, type Theme } from "./render";

const LANGUAGES = new Set(["trd", "trident"]);
const cache = new Map<string, string>();

/** Renders are cached by source, since the preview re-renders the whole page on every edit. */
function cached(source: string, theme: Theme): string {
  const key = `${theme}\n${source}`;
  let svg = cache.get(key);
  if (svg === undefined) {
    svg = renderSvgSync(source, theme);
    if (cache.size > 200) cache.clear();
    cache.set(key, svg);
  }
  return svg;
}

export function tridentMarkdown(md: MarkdownIt): MarkdownIt {
  const fallback = md.renderer.rules.fence;
  md.renderer.rules.fence = (tokens, index, options, env, self) => {
    const token = tokens[index];
    const language = token.info.trim().split(/\s+/)[0];
    if (!fallback || !LANGUAGES.has(language)) {
      return fallback ? fallback(tokens, index, options, env, self) : self.renderToken(tokens, index, options);
    }
    try {
      // Both themes are drawn and the preview's own theme class shows one, so a theme change
      // needs no re-render.
      return `<div class="trident-diagram"><div class="trident-light">${cached(token.content, "light")}</div><div class="trident-dark">${cached(token.content, "dark")}</div></div>`;
    } catch (error) {
      return `<p class="trident-error">${md.utils.escapeHtml(describe(error))}</p>${fallback(tokens, index, options, env, self)}`;
    }
  };
  return md;
}
