import { describe, expect, it } from "vitest";
import { resized } from "./resize";

const start = { x: 100, y: 100, w: 200, h: 100 };

describe("resized", () => {
  it("grows from the bottom right without moving", () => {
    expect(resized(start, "se", 30, 20)).toEqual({ x: 100, y: 100, w: 230, h: 120 });
  });

  it("moves the origin when a top or left handle shrinks the item", () => {
    expect(resized(start, "nw", 50, 10)).toEqual({ x: 150, y: 110, w: 150, h: 90 });
  });

  it("leaves the other axis alone for edge handles", () => {
    expect(resized(start, "e", 10, 99)).toEqual({ x: 100, y: 100, w: 210, h: 100 });
  });

  it("stops at the minimum size with the opposite edge fixed", () => {
    expect(resized(start, "w", 500, 0)).toEqual({ x: 260, y: 100, w: 40, h: 100 });
  });
});
