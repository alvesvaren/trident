import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/**
 * Workers started inside a test fail like one whose hashed script a later deploy removed. The
 * module's own `lsp` client starts on import, before any test, and its worker stays idle.
 */
const { started, setup } = vi.hoisted(() => {
  const started: object[] = [];
  const setup = { missingScript: false };
  class FakeWorker {
    onerror: (() => void) | null = null;
    onmessage: ((event: MessageEvent) => void) | null = null;
    constructor() {
      if (!setup.missingScript) return;
      started.push(this);
      setTimeout(() => this.onerror?.(), 10);
    }
    postMessage() {}
    terminate() {}
  }
  globalThis.Worker = FakeWorker as unknown as typeof Worker;
  return { started, setup };
});

import { LspClient } from "./client";

beforeEach(() => {
  setup.missingScript = true;
  started.length = 0;
  vi.useFakeTimers();
  vi.spyOn(console, "error").mockImplementation(() => {});
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function startClient() {
  const client = new LspClient();
  client.capabilities.catch(() => {});
  return client;
}

describe("LspClient", () => {
  it("gives up on a worker that never loads instead of fetching it forever", () => {
    startClient();
    vi.advanceTimersByTime(10 * 60_000);
    expect(started).toHaveLength(6);
  });

  it("waits longer before each restart", () => {
    startClient();
    const startTimes: number[] = [];
    for (let ms = 0; ms < 60_000; ms += 10) {
      const before = started.length;
      vi.advanceTimersByTime(10);
      if (started.length > before) startTimes.push(ms + 10);
    }
    expect(startTimes).toEqual([1_010, 3_020, 7_030, 15_040, 31_050]);
  });

  it("rejects requests while no worker is running", async () => {
    const client = startClient();
    vi.advanceTimersByTime(10);
    await expect(client.request("trident/scene", {})).rejects.toThrow("the language server is not running");
  });
});
