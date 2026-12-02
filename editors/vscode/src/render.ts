// Renders Trident source to SVG with `trd render`, the same renderer as the command line.

import { execFileSync, spawn } from "node:child_process";
import { ColorThemeKind, window, workspace } from "vscode";

export type Theme = "light" | "dark";

export function serverPath(): string {
  return workspace.getConfiguration("trident").get<string>("server.path") || "trd";
}

/** The diagram theme that suits the editor's colour theme. */
export function editorTheme(): Theme {
  const kind = window.activeColorTheme.kind;
  return kind === ColorThemeKind.Light || kind === ColorThemeKind.HighContrastLight ? "light" : "dark";
}

const args = (theme: Theme) => ["render", "-", "--format", "svg", "--theme", theme];

let renders = 0;

/**
 * Gives every `id` in the SVG a prefix of its own. Markers and masks are found by id, so two
 * diagrams on one page would otherwise draw with each other's.
 */
function scopeIds(svg: string): string {
  const prefix = `trd${++renders}-`;
  return svg.replace(/\bid="([^"]+)"/g, `id="${prefix}$1"`).replace(/url\(#([^)]+)\)/g, `url(#${prefix}$1)`);
}

/** Why the renderer could not run, in words for the user. */
export function describe(error: unknown): string {
  const command = serverPath();
  if (error && typeof error === "object" && "code" in error && error.code === "ENOENT") {
    return `\`${command}\` was not found. Install it with \`cargo install --path crates/cli\` from the Trident repository, or set \`trident.server.path\`.`;
  }
  return `\`${command} render\` failed: ${error instanceof Error ? error.message : String(error)}`;
}

export function renderSvg(source: string, theme: Theme): Promise<string> {
  return new Promise((resolve, reject) => {
    const child = spawn(serverPath(), args(theme), { stdio: ["pipe", "pipe", "pipe"] });
    let out = "";
    let err = "";
    child.stdout.setEncoding("utf8").on("data", (chunk: string) => (out += chunk));
    child.stderr.setEncoding("utf8").on("data", (chunk: string) => (err += chunk));
    child.on("error", reject);
    child.on("close", (code) => (code === 0 ? resolve(scopeIds(out)) : reject(new Error(err.trim() || `exit code ${code}`))));
    child.stdin.end(source);
  });
}

/** For Markdown, whose renderer is synchronous. */
export function renderSvgSync(source: string, theme: Theme): string {
  const svg = execFileSync(serverPath(), args(theme), { input: source, encoding: "utf8", timeout: 10_000, stdio: ["pipe", "pipe", "pipe"] });
  return scopeIds(svg);
}
