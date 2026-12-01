import type { Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { z } from "zod";
import { OldDriver } from "./old";

/** Which implementation the suite runs against. The rewrite adds "new" with its own driver. */
export const target = z.enum(["old", "new"]).parse(process.env.TRIDENT_TARGET ?? "old");

export type Box = { x: number; y: number; width: number; height: number };

/**
 * What the tests may do to the app. Each implementation gets one driver, so the tests describe
 * behaviour and only the driver knows the markup.
 */
export interface AppDriver {
  /** Opens the app with no saved state and one empty document. */
  open(): Promise<void>;
  setSource(text: string): Promise<void>;
  typeSource(text: string): Promise<void>;
  source(): Promise<string>;
  /** Titles of every node drawn on the canvas. */
  nodeTitles(): Promise<string[]>;
  /** Screen box of the node whose title is `title`. */
  nodeBox(title: string): Promise<Box>;
  /** Screen box of the named group. */
  groupBox(id: string): Promise<Box>;
  unlock(title: string): Promise<void>;
  unlockAll(): Promise<void>;
  /** Undoes the last edit, from wherever focus is after a canvas action. */
  undo(): Promise<void>;
  /** Renames the symbol at its first occurrence through the editor's rename command. */
  rename(from: string, to: string): Promise<void>;
  /** Exports SVG and returns the file's text. */
  exportSvg(): Promise<string>;
}

export function driverFor(page: Page): AppDriver {
  switch (target) {
    case "old":
      return new OldDriver(page);
    case "new":
      throw new Error("The rewrite's driver arrives with next/web.");
  }
}

const fixturesDir = fileURLToPath(new URL("../../fixtures/", import.meta.url));

export function fixture(path: string): string {
  return readFileSync(fixturesDir + path, "utf8");
}

export const center = (b: Box) => ({ x: b.x + b.width / 2, y: b.y + b.height / 2 });

export function overlap(a: Box, b: Box): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}
