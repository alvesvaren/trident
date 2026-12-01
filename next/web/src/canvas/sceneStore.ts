import { useSyncExternalStore } from "react";
import type { Pin } from "../../wasm/trident";
import { activeDocument, onActiveDocumentChange } from "../editor/document";
import { lsp, type SceneResult } from "../lsp/client";

/**
 * The latest scene of the document. At most one request is in flight. Changes that arrive
 * meanwhile collapse into one follow-up request with the newest text and pins, so a slow
 * layout drops intermediate frames instead of queueing them.
 */
class SceneStore {
  private result: SceneResult | null = null;
  private pins: Pin[] = [];
  private inFlight = false;
  private dirty = false;
  private readonly listeners = new Set<() => void>();
  /** How long the last scene took, round trip included. */
  lastDurationMs = 0;

  private stopWatching: () => void = () => {};

  constructor() {
    this.watchActive();
    onActiveDocumentChange(() => {
      this.result = null;
      this.pins = [];
      this.watchActive();
    });
  }

  /** Redraws whenever the active document's text changes. */
  private watchActive() {
    this.stopWatching();
    const listener = activeDocument().model.onDidChangeContent(() => this.invalidate());
    this.stopWatching = () => listener.dispose();
    this.invalidate();
  }

  setPins(pins: Pin[]) {
    this.pins = pins;
    this.invalidate();
  }

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  readonly getSnapshot = () => this.result;

  private invalidate() {
    this.dirty = true;
    void this.pump();
  }

  private async pump() {
    if (this.inFlight || !this.dirty) return;
    this.dirty = false;
    this.inFlight = true;
    const started = performance.now();
    try {
      this.result = await lsp.scene(activeDocument().uri, this.pins);
      this.lastDurationMs = performance.now() - started;
      for (const listener of this.listeners) listener();
    } finally {
      this.inFlight = false;
      void this.pump();
    }
  }
}

export const sceneStore = new SceneStore();

export function useScene(): SceneResult | null {
  return useSyncExternalStore(sceneStore.subscribe, sceneStore.getSnapshot);
}
