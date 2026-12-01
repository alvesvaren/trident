import { expect, type Page } from "@playwright/test";
import type { AppDriver, Box } from "./index";

/** The app saves this long after the last change. Reads wait it out. */
const AUTOSAVE_MS = 400;

/**
 * Driver for the rewrite in `next/web`. It uses the app as a user would: documents through their
 * storage, the canvas through `data-key` and `data-role`, the editor through the keyboard.
 */
export class NewDriver implements AppDriver {
  constructor(private readonly page: Page) {}

  /** A fresh app with Auto-format off, so tests see exactly the edits they make. */
  async open() {
    await this.page.goto("/");
    await this.page.evaluate(() => {
      localStorage.clear();
      localStorage.setItem("trident-auto-format", "false");
    });
    await this.page.reload();
    await this.page.locator(".monaco-editor").waitFor();
  }

  /** Replaces the active document's text through storage, then reloads so the app opens it. */
  async setSource(text: string) {
    await this.page.waitForTimeout(AUTOSAVE_MS + 100);
    await this.page.evaluate(t => {
      const id = localStorage.getItem("trident-active-doc") ?? JSON.parse(localStorage.getItem("trident-docs") ?? "[]")[0]?.id;
      localStorage.setItem(`trident-doc:${id}`, t);
    }, text);
    await this.page.reload();
    await this.page.locator("[data-role]").first().waitFor();
    await this.page.waitForTimeout(300);
  }

  async typeSource(text: string) {
    await this.page.locator(".monaco-editor .view-lines").click();
    await this.page.keyboard.press("Control+End");
    for (const [i, line] of text.split("\n").entries()) {
      if (i > 0) {
        // Escape first, so Enter starts a new line instead of accepting a completion.
        await this.page.keyboard.press("Escape");
        await this.page.keyboard.press("Enter");
      }
      await this.page.keyboard.type(line);
    }
    await this.page.keyboard.press("Escape");
  }

  async source() {
    await this.page.waitForTimeout(AUTOSAVE_MS + 100);
    return this.page.evaluate(() => {
      const id = localStorage.getItem("trident-active-doc") ?? JSON.parse(localStorage.getItem("trident-docs") ?? "[]")[0]?.id;
      return localStorage.getItem(`trident-doc:${id}`) ?? "";
    });
  }

  nodeTitles() {
    return this.page.evaluate(() =>
      [...document.querySelectorAll("[data-role=node] text[data-role=title]")].map(t => t.textContent ?? ""),
    );
  }

  private async shapeBox(key: string, role: "node" | "group"): Promise<Box> {
    const shape = this.page.locator(`g[data-key="${key}"][data-role="${role}"] > :first-child`);
    const box = await shape.boundingBox();
    expect(box, `${role} "${key}" is drawn`).not.toBeNull();
    return box!;
  }

  nodeBox(title: string) {
    return this.shapeBox(title, "node");
  }

  groupBox(id: string) {
    return this.shapeBox(id, "group");
  }

  async unlock(title: string) {
    await this.page.locator(`g[data-key="${title}"] g:has(> title:text-is("Unlock"))`).click();
  }

  async unlockAll() {
    await this.page.getByRole("button", { name: /unlock all/i }).click();
  }

  /** Undo from the canvas, which routes to the editor's undo stack. */
  async undo() {
    await this.page.locator("section[aria-label=Diagram] [tabindex]").first().focus();
    await this.page.keyboard.press("Control+z");
  }

  async rename(from: string, to: string) {
    await this.page.locator(".monaco-editor .view-line span", { hasText: new RegExp(`^${from}$`) }).first().click();
    await this.page.keyboard.press("F2");
    const input = this.page.locator(".rename-box input");
    await input.waitFor();
    await input.fill(to);
    await input.press("Enter");
  }

  async exportSvg() {
    const download = this.page.waitForEvent("download");
    await this.page.getByRole("button", { name: "Export SVG" }).click();
    const file = await (await download).path();
    const { readFile } = await import("node:fs/promises");
    return readFile(file, "utf8");
  }
}
