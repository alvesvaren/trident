import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from "react";
import { TransformComponent, TransformWrapper, useControls, type ReactZoomPanPinchRef } from "react-zoom-pan-pinch";
import { Download, Image, LockOpen, Maximize, Maximize2, Minimize2, Minus, Moon, Plus, Sun } from "lucide-react";
import type { Rect, Scene } from "../../wasm/trident";
import { runEditorCommand, useActiveDocument } from "../editor/document";
import { Button } from "../ui/Button";
import { useDismiss } from "../ui/useDismiss";
import { commitCanvasEdit } from "./canvasEdit";
import { exportPng, exportSvg, PNG_SCALES } from "./export";
import { SceneSvg, viewport } from "./SceneSvg";
import { useScene } from "./sceneStore";
import { usePointerDrag, type Drag } from "./usePointerDrag";

const MIN_SCALE = 0.2;
const MAX_SCALE = 4;

/** Moves the dragged item to where the pointer holds it, until the next scene catches up. */
function withDrag(scene: Scene, drag: Drag | null): Scene {
  if (!drag) return scene;
  const items = scene.items.map(item => {
    if (item.key !== drag.key) return item;
    const moveBy = { x: drag.local.x - item.local.x, y: drag.local.y - item.local.y };
    const rect = { ...item.rect, x: item.rect.x + moveBy.x, y: item.rect.y + moveBy.y, ...drag.size };
    return { ...item, local: drag.local, rect };
  });
  return { ...scene, items };
}

/** Scale and offset that fit `bounds` inside the container, never zooming in past 100%. */
function fitTransform(container: HTMLElement, bounds: Rect) {
  const view = viewport(bounds);
  const scale = Math.min(container.clientWidth / view.w, container.clientHeight / view.h, 1);
  return {
    x: (container.clientWidth - view.w * scale) / 2 - view.x * scale,
    y: (container.clientHeight - view.h * scale) / 2 - view.y * scale,
    scale,
  };
}

/**
 * The pan library starts on native `mousedown` at its wrapper, before React handlers run. A
 * primary press on a movable item must drag the item, so it never reaches the wrapper. Other
 * buttons pass through, so a middle-button pan works anywhere.
 */
function useKeepPanForBackground() {
  return (element: HTMLDivElement | null) => {
    if (!element) return;
    const stop = (e: MouseEvent) => {
      if (e.button === 0 && e.target instanceof Element && e.target.closest("[data-movable]")) e.stopPropagation();
    };
    element.addEventListener("mousedown", stop);
    return () => element.removeEventListener("mousedown", stop);
  };
}

/**
 * Fits each document's first scene into view once the canvas has a size. A canvas that starts
 * hidden or still opening has none yet, so fitting waits for its first real size.
 */
function useFitFirstScene(documentUri: string, scene: Scene | undefined, fit: () => boolean, container: RefObject<HTMLDivElement | null>) {
  const fittedFor = useRef<string | null>(null);
  useEffect(() => {
    const element = container.current;
    if (!scene || fittedFor.current === documentUri || !element) return;
    if (fit()) {
      fittedFor.current = documentUri;
      return;
    }
    const observer = new ResizeObserver(() => {
      if (!fit()) return;
      fittedFor.current = documentUri;
      observer.disconnect();
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [documentUri, scene, fit, container]);
}

/** Tracks and toggles browser fullscreen for `container`. */
function useFullscreen(container: RefObject<HTMLDivElement | null>) {
  const [isFullscreen, setIsFullscreen] = useState(false);

  useEffect(() => {
    const sync = () => setIsFullscreen(document.fullscreenElement === container.current);
    document.addEventListener("fullscreenchange", sync);
    return () => document.removeEventListener("fullscreenchange", sync);
  }, [container]);

  const toggle = () => {
    if (document.fullscreenElement) {
      void document.exitFullscreen().catch(() => {});
    } else {
      void container.current?.requestFullscreen().catch(() => {});
    }
  };

  return { isFullscreen, toggle };
}

function PngExport({ scene }: { scene: Scene | undefined }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  useDismiss(root, open, () => setOpen(false));
  return (
    <div ref={root} className="relative">
      <Button title="Export PNG" aria-haspopup="true" aria-expanded={open} disabled={!scene} onClick={() => setOpen(!open)}>
        <Image size={16} /> PNG
      </Button>
      {open && (
        <div className="absolute right-0 mt-1 flex min-w-full flex-col rounded border border-control-border bg-control p-1 shadow-lg">
          {PNG_SCALES.map(scale => (
            <Button
              key={scale}
              variant="item"
              title={`Export PNG at ${scale}x`}
              disabled={!scene}
              onClick={() => {
                if (scene) void exportPng(scene, scale);
                setOpen(false);
              }}
            >
              {scale}x
            </Button>
          ))}
        </div>
      )}
    </div>
  );
}

interface ToolbarProps {
  scene: Scene | undefined;
  onFit: () => void;
  isFullscreen: boolean;
  onToggleFullscreen: () => void;
  theme: "light" | "dark";
  onToggleTheme: () => void;
}

function Toolbar({ scene, onFit, isFullscreen, onToggleFullscreen, theme, onToggleTheme }: ToolbarProps) {
  const { zoomIn, zoomOut } = useControls();
  return (
    <div className="absolute top-3 right-3 z-10 flex max-w-[calc(100%-1.5rem)] flex-wrap justify-end gap-1">
      <Button title="Unlock all" disabled={!scene?.items.some(i => i.locked)} onClick={() => void commitCanvasEdit({ type: "UnpinAll" })}>
        <LockOpen size={16} /> Unlock all
      </Button>
      <Button title="Export SVG" disabled={!scene} onClick={() => scene && exportSvg(scene)}>
        <Download size={16} /> SVG
      </Button>
      <PngExport scene={scene} />
      <Button variant="icon" title="Fit to screen" onClick={onFit}>
        <Maximize size={16} />
      </Button>
      <Button variant="icon" title="Zoom in" onClick={() => zoomIn()}>
        <Plus size={16} />
      </Button>
      <Button variant="icon" title="Zoom out" onClick={() => zoomOut()}>
        <Minus size={16} />
      </Button>
      <Button variant="icon" title={isFullscreen ? "Exit fullscreen" : "Fullscreen"} onClick={onToggleFullscreen}>
        {isFullscreen ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
      </Button>
      <Button variant="icon" title={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"} onClick={onToggleTheme}>
        {theme === "dark" ? <Sun size={16} /> : <Moon size={16} />}
      </Button>
    </div>
  );
}

export function Canvas({ theme, onToggleTheme }: { theme: "light" | "dark"; onToggleTheme: () => void }) {
  const result = useScene();
  const container = useRef<HTMLDivElement>(null);
  const transform = useRef<ReactZoomPanPinchRef>(null);
  const scene = result?.scene;
  const { isFullscreen, toggle: toggleFullscreen } = useFullscreen(container);
  const { drag, pressing, onItemPointerDown, onHandlePointerDown, pointerHandlers } = usePointerDrag(scene, () => transform.current?.instance.transformState.scale ?? 1);

  /** Returns false when there is nothing to fit or no room to fit it in. */
  const fit = () => {
    const element = container.current;
    if (!element || !scene || element.clientWidth === 0 || element.clientHeight === 0) return false;
    const { x, y, scale } = fitTransform(element, scene.bounds);
    transform.current?.setTransform(x, y, scale, 0);
    return true;
  };

  const { uri } = useActiveDocument();
  useFitFirstScene(uri, scene, fit, container);

  const onKeyDown = (e: KeyboardEvent) => {
    if (!(e.ctrlKey || e.metaKey)) return;
    const key = e.key.toLowerCase();
    if (key === "z") runEditorCommand(e.shiftKey ? "redo" : "undo");
    else if (key === "y") runEditorCommand("redo");
    else return;
    e.preventDefault();
  };

  const shown = scene ? withDrag(scene, drag) : undefined;
  const view = scene ? viewport(scene.bounds) : undefined;
  const diagram = useKeepPanForBackground();

  return (
    <div ref={container} className="relative h-full overflow-hidden bg-canvas outline-none" tabIndex={0} onKeyDown={onKeyDown} {...pointerHandlers}>
      <TransformWrapper
        ref={transform}
        minScale={MIN_SCALE}
        maxScale={MAX_SCALE}
        limitToBounds={false}
        panning={{ disabled: pressing }}
        wheel={{ step: 0.1 }}
        doubleClick={{ disabled: true }}
      >
        <Toolbar
          scene={scene}
          onFit={fit}
          isFullscreen={isFullscreen}
          onToggleFullscreen={toggleFullscreen}
          theme={theme}
          onToggleTheme={onToggleTheme}
        />
        <TransformComponent wrapperClass="!h-full !w-full" contentClass="relative">
          {shown && view && (
            <div ref={diagram} className="absolute" style={{ left: view.x, top: view.y }}>
              <SceneSvg
                scene={shown}
                interactive
                onItemPointerDown={onItemPointerDown}
                onHandlePointerDown={onHandlePointerDown}
                onUnlock={item => void commitCanvasEdit({ type: "Unpin", key: item.key })}
              />
            </div>
          )}
        </TransformComponent>
      </TransformWrapper>
    </div>
  );
}
