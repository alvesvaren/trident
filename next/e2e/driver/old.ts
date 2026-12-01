import { expect, type Page } from "@playwright/test";
import type { AppDriver, Box } from "./index";

declare global {
  interface Window {
    monaco: typeof import("monaco-editor");
  }
}

/** Driver for the current app at the repo root. It finds nodes by their rendered title text. */
export class OldDriver implements AppDriver {
  constructor(private readonly page: Page) {}

  async open() {
    await this.page.goto("/");
    await this.page.evaluate(() => localStorage.clear());
    await this.page.reload();
    await this.page.waitForFunction(() => window.monaco?.editor.getModels().length === 1);
  }

  async setSource(text: string) {
    await this.page.evaluate(t => window.monaco.editor.getModels()[0]!.setValue(t), text);
    await this.fitView();
  }

  /** The app never fits on its own, so nodes start wherever the layout put them. */
  private async fitView() {
    await this.page.waitForTimeout(100);
    await this.page.getByTitle("Fit to Screen").click();
    await this.page.waitForTimeout(400);
  }

  /** Monaco takes input through a native EditContext in Chromium, so its textarea cannot be focused. */
  private focusEditor() {
    return this.page.evaluate(() => window.monaco.editor.getEditors()[0]!.focus());
  }

  /**
   * Types one key at a time and waits for each to reach the model. This app echoes the text back
   * into Monaco through React state, and under load that echo overwrites keys typed in between.
   */
  async typeSource(text: string) {
    await this.focusEditor();
    let expected = await this.source();
    const press = async (key: string, typed: string) => {
      await this.page.keyboard.press(key);
      expected += typed;
      await this.page.waitForFunction(
        e => window.monaco.editor.getModels()[0]!.getValue().replace(/\r\n/g, "\n") === e,
        expected,
      );
    };
    for (const [i, line] of text.split("\n").entries()) {
      if (i > 0) {
        // Escape first, so Enter starts a new line instead of accepting a completion.
        await this.page.keyboard.press("Escape");
        await press("Enter", "\n");
      }
      for (const ch of line) {
        await press(ch, ch);
      }
    }
    await this.page.keyboard.press("Escape");
    await this.fitView();
  }

  source() {
    return this.page.evaluate(() => window.monaco.editor.getModels()[0]!.getValue());
  }

  nodeTitles() {
    // Class titles are bold, and shape labels are centred on the shape.
    return this.page.evaluate(() =>
      [...document.querySelectorAll("svg g[transform] > text[font-weight='bold'], svg g[transform] > text[dominant-baseline='central']")].map(
        t => t.textContent ?? "",
      ),
    );
  }

  /** The background shape of the `<g>` that draws a node or group with this text. */
  private async shapeBox(text: string, kind: "node" | "group"): Promise<Box> {
    const box = await this.page.evaluate(
      ({ text, kind }) => {
        for (const t of document.querySelectorAll("svg g[transform] > text")) {
          if (t.textContent !== text) continue;
          const g = t.parentElement!;
          const isGroup = g.querySelector(":scope > rect")?.getAttribute("rx") === "6";
          if (isGroup !== (kind === "group")) continue;
          const shape = g.querySelector(":scope > rect, :scope > ellipse, :scope > polygon, :scope > circle")!;
          const r = shape.getBoundingClientRect();
          return { x: r.x, y: r.y, width: r.width, height: r.height };
        }
        return null;
      },
      { text, kind },
    );
    expect(box, `${kind} "${text}" is drawn`).not.toBeNull();
    return box!;
  }

  nodeBox(title: string) {
    return this.shapeBox(title, "node");
  }

  groupBox(id: string) {
    return this.shapeBox(id, "group");
  }

  async unlock(title: string) {
    const box = await this.nodeBox(title);
    const lock = this.page.locator("svg g[transform] svg[width='12'][height='12']").filter({
      has: this.page.locator("rect"),
    });
    const count = await lock.count();
    for (let i = 0; i < count; i++) {
      const r = await lock.nth(i).boundingBox();
      if (r && r.x >= box.x && r.x <= box.x + box.width && r.y >= box.y && r.y <= box.y + box.height) {
        await lock.nth(i).click();
        return;
      }
    }
    throw new Error(`no lock icon on "${title}"`);
  }

  async unlockAll() {
    await this.page.getByRole("button", { name: "Remove All Locks" }).click();
  }

  /** Canvas undo only works in fullscreen here, so this undoes from the editor. */
  async undo() {
    await this.focusEditor();
    await this.page.keyboard.press("Control+z");
  }

  async rename(from: string, to: string) {
    await this.page.evaluate(word => {
      const editor = window.monaco.editor.getEditors()[0]!;
      const match = editor.getModel()!.findNextMatch(word, { lineNumber: 1, column: 1 }, false, true, null, false);
      editor.setPosition(match!.range.getStartPosition());
      editor.focus();
    }, from);
    await this.page.keyboard.press("F2");
    const input = this.page.locator(".rename-box input");
    await input.waitFor();
    await input.fill(to);
    await input.press("Enter");
    await this.page.waitForTimeout(200);
  }

  async exportSvg() {
    const download = this.page.waitForEvent("download");
    await this.page.getByTitle("Export as SVG").click();
    const file = await (await download).path();
    const { readFile } = await import("node:fs/promises");
    return readFile(file, "utf8");
  }
}
