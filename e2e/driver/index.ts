import type { Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { AppDriver } from "./app";

export type Box = { x: number; y: number; width: number; height: number };

export { AppDriver };

export function driverFor(page: Page): AppDriver {
  return new AppDriver(page);
}

const fixturesDir = fileURLToPath(new URL("../../fixtures/", import.meta.url));

export function fixture(path: string): string {
  return readFileSync(fixturesDir + path, "utf8");
}

export const center = (b: Box) => ({ x: b.x + b.width / 2, y: b.y + b.height / 2 });

export function overlap(a: Box, b: Box): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}
