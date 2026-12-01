import { describe, expect, it } from "vitest";
import { inlineColorVariables } from "./export";

describe("inlineColorVariables", () => {
  it("replaces every color variable with its resolved value", () => {
    const svg = '<path stroke="var(--color-edge)"/><text fill="var(--color-class-title)"/><rect fill="var(--color-edge)"/>';
    const values: Record<string, string> = { "--color-edge": "#111", "--color-class-title": "#222" };
    expect(inlineColorVariables(svg, name => values[name] ?? "")).toBe('<path stroke="#111"/><text fill="#222"/><rect fill="#111"/>');
  });
});
