// The preview page: shows each render, and moves nodes and groups by dragging them. A drop is
// sent to the extension, which writes `@pos` to the source; the render that follows shows it.

const vscode = acquireVsCodeApi();
const diagram = document.getElementById("diagram");
const error = document.getElementById("error");

/** Pointer travel, in screen pixels, below which a press is a click and moves nothing. */
const CLICK_SLOP = 3;

/** The press in progress, if any. */
let drag = null;
/** A render that arrived during a drag, shown once it ends. */
let pending = null;
/** Set by a drag, so the click that ends it does not also switch the zoom. */
let dragged = false;

window.addEventListener("message", (event) => {
  const message = event.data;
  error.hidden = !message.error;
  error.textContent = message.error ?? "";
  if (!message.svg) return;
  if (drag) pending = message.svg;
  else diagram.innerHTML = message.svg;
});

diagram.addEventListener("click", () => {
  if (!dragged) diagram.classList.toggle("actual");
  dragged = false;
});

diagram.addEventListener("pointerdown", (e) => {
  const target = e.button === 0 && e.target instanceof Element && e.target.closest("g[data-key]");
  const svg = diagram.querySelector("svg");
  if (!target || !svg) return;
  // A group carries what is inside it, which is drawn as separate elements.
  const items = [...svg.querySelectorAll("g[data-key]")];
  const byKey = new Map(items.map((g) => [g.dataset.key, g]));
  const inside = (g) => {
    for (let at = g; at; at = byKey.get(at.dataset.parent)) if (at === target) return true;
    return false;
  };
  drag = {
    key: target.dataset.key,
    implicit: "implicit" in target.dataset,
    x: Number(target.dataset.x),
    y: Number(target.dataset.y),
    pointer: { x: e.clientX, y: e.clientY },
    scale: svg.getBoundingClientRect().width / svg.viewBox.baseVal.width,
    moving: items.filter(inside).map((g) => ({ g, transform: g.getAttribute("transform") ?? "" })),
    offset: { x: 0, y: 0 },
    moved: false,
  };
  diagram.setPointerCapture(e.pointerId);
});

diagram.addEventListener("pointermove", (e) => {
  if (!drag) return;
  const dx = e.clientX - drag.pointer.x;
  const dy = e.clientY - drag.pointer.y;
  drag.moved ||= Math.hypot(dx, dy) > CLICK_SLOP;
  if (!drag.moved) return;
  diagram.classList.add("dragging");
  drag.offset = { x: Math.round(dx / drag.scale), y: Math.round(dy / drag.scale) };
  for (const { g, transform } of drag.moving) g.setAttribute("transform", `translate(${drag.offset.x}, ${drag.offset.y}) ${transform}`);
});

const end = (drop) => () => {
  const d = drag;
  drag = null;
  diagram.classList.remove("dragging");
  if (d?.moved && drop) {
    dragged = true;
    const { key, implicit } = d;
    vscode.postMessage({ type: "move", key, implicit, x: d.x + d.offset.x, y: d.y + d.offset.y });
    // The extension renders again whether or not the move lands, so an older render waiting
    // here would only make the item jump back first.
    pending = null;
    return;
  }
  if (d?.moved) for (const { g, transform } of d.moving) g.setAttribute("transform", transform);
  if (pending) diagram.innerHTML = pending;
  pending = null;
};
diagram.addEventListener("pointerup", end(true));
diagram.addEventListener("pointercancel", end(false));
