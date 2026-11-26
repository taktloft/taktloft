// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Resizing in two directions at once (#98). Where a vertical and a horizontal splitter of the
// dock meet (a T or a cross), a small handle with the four-way cursor sits on the junction;
// dragging it moves both (or all) splitters that meet there.
//
// dockview has no such handle: its splitters ("sashes") are separate elements, each driven by
// its own splitview. The handles are found from the sashes on screen and rebuilt whenever the
// layout changes, so they follow every split, move, hide and pop-out. A drag hands the
// pointer-down to each sash at the junction; dockview's own code then follows the pointer for
// each of them (it listens on the document), so sizes, minimums and saving stay its own.
//
// One catch: a splitview lays out its views by the proportions it saved when its own drag
// started, whenever its parent lays it out. With two sashes dragged at once, the outer one lays
// out the inner one on every move and at its release, before the inner drag has saved its new
// proportions, so the inner split jumped back (#98, comment of 2026-11-26). So the outer sash
// moves first, and every splitview at the junction saves its proportions after each move and
// before the release is handled.

import type { DockviewApi } from "dockview-core";

/** How close (CSS px) two splitters must come to count as meeting. */
const TOUCH = 6;
/** The handle's size in CSS px (the splitters are 4 px wide). */
const HANDLE = 12;

interface Line {
  sash: HTMLElement;
  /** true: a vertical line (it moves left and right). */
  vertical: boolean;
  rect: DOMRect;
}

interface Junction {
  x: number;
  y: number;
  sashes: HTMLElement[];
}

const attached = new WeakSet<HTMLElement>();

/**
 * dockview's splitview, as far as the handles use it. Not public API: reached through the
 * grid's nodes (dockview-core 8.9.1, pinned in package.json); if it changes, the handles still
 * work, only the inner split may jump back on release, and `npm run test:docking` says so.
 */
interface Splitview {
  sashes?: { container: HTMLElement }[];
  saveProportions?: () => void;
}
interface GridNode {
  splitview?: Splitview;
  children?: GridNode[];
}
interface Grid {
  root?: GridNode;
}
interface DockInternals {
  gridview?: Grid;
  _popoutWindowService?: { entries?: { gridview?: Grid }[] };
}

/** The splitviews (main window and pop-outs) that `sashes` belong to. */
function splitviewsOf(api: DockviewApi, sashes: HTMLElement[]): Splitview[] {
  const found = new Set<Splitview>();
  const walk = (node: GridNode | undefined): void => {
    if (!node) return;
    const view = node.splitview;
    if (view?.sashes?.some((s) => sashes.includes(s.container))) found.add(view);
    node.children?.forEach(walk);
  };
  try {
    const dock = (api as unknown as { component?: DockInternals }).component;
    walk(dock?.gridview?.root);
    for (const popout of dock?._popoutWindowService?.entries ?? []) walk(popout.gridview?.root);
  } catch {
    // dockview changed inside: see Splitview above.
  }
  return [...found];
}

/** How many splitviews contain `sash` (1: a sash of the outermost split). */
function depth(sash: HTMLElement): number {
  let n = 0;
  for (let e = sash.parentElement; e; e = e.parentElement) if (e.classList.contains("dv-split-view-container")) n++;
  return n;
}

function linesIn(root: HTMLElement): Line[] {
  const lines: Line[] = [];
  for (const sash of root.querySelectorAll<HTMLElement>(".dv-split-view-container > .dv-sash-container > .dv-sash")) {
    if (sash.classList.contains("dv-disabled")) continue;
    const view = sash.parentElement?.parentElement;
    if (!view || view.classList.contains("dv-splitview-disabled")) continue;
    const rect = sash.getBoundingClientRect();
    if (rect.width === 0 || rect.height === 0) continue;
    // Inside a floating group: those float above the grid, their corners are their own.
    if (sash.closest(".dv-resize-container")) continue;
    lines.push({ sash, vertical: view.classList.contains("dv-horizontal"), rect });
  }
  return lines;
}

/** The points where a vertical and a horizontal splitter touch or cross. */
export function junctions(root: HTMLElement): Junction[] {
  const lines = linesIn(root);
  const found: Junction[] = [];
  for (const v of lines) {
    if (!v.vertical) continue;
    const x = v.rect.left + v.rect.width / 2;
    for (const h of lines) {
      if (h.vertical) continue;
      const y = h.rect.top + h.rect.height / 2;
      const touches =
        y >= v.rect.top - TOUCH && y <= v.rect.bottom + TOUCH && x >= h.rect.left - TOUCH && x <= h.rect.right + TOUCH;
      if (!touches) continue;
      const near = found.find((j) => Math.abs(j.x - x) <= TOUCH && Math.abs(j.y - y) <= TOUCH);
      if (near) {
        for (const sash of [v.sash, h.sash]) if (!near.sashes.includes(sash)) near.sashes.push(sash);
      } else {
        found.push({ x, y, sashes: [v.sash, h.sash] });
      }
    }
  }
  return found;
}

/** Adds the corner handles to the dock in `root` (the main window's dock or a pop-out's body). */
export function attachCorners(api: DockviewApi, root: HTMLElement): void {
  if (attached.has(root)) return;
  attached.add(root);
  const doc = root.ownerDocument;
  const win = doc.defaultView ?? window;
  const layer = doc.createElement("div");
  layer.className = "tl-corner-layer";
  layer.style.position = root === doc.body ? "fixed" : "absolute";
  root.append(layer);
  let dragging = false;
  let frame = 0;
  const sashesOf = new WeakMap<HTMLElement, HTMLElement[]>();

  function build(): void {
    frame = 0;
    // Not while a corner is dragged: the handle under the pointer must stay.
    if (!layer.isConnected || dragging) return;
    const origin = layer.getBoundingClientRect();
    const found = junctions(root);
    const handles = [...layer.children] as HTMLElement[];
    found.forEach((junction, k) => {
      let handle = handles[k];
      if (!handle) {
        handle = doc.createElement("div");
        handle.className = "tl-corner";
        handle.addEventListener("pointerdown", (event) => grab(event, handle));
        layer.append(handle);
      }
      handle.style.left = `${junction.x - origin.left - HANDLE / 2}px`;
      handle.style.top = `${junction.y - origin.top - HANDLE / 2}px`;
      sashesOf.set(handle, junction.sashes);
    });
    for (const extra of handles.slice(found.length)) extra.remove();
  }

  function schedule(): void {
    if (!frame) frame = win.requestAnimationFrame(build);
  }

  function grab(event: PointerEvent, handle: HTMLElement): void {
    if (event.button !== 0) return;
    // Outer sashes first: their moves lay out the inner splits, then the inner sashes move.
    const sashes = [...(sashesOf.get(handle) ?? [])].filter((s) => s.isConnected).sort((a, b) => depth(a) - depth(b));
    if (sashes.length === 0) return;
    const views = splitviewsOf(api, sashes);
    const save = () => {
      for (const view of views) view.saveProportions?.();
    };
    event.preventDefault();
    event.stopPropagation();
    dragging = true;
    handle.classList.add("active");
    doc.body.classList.add("tl-corner-dragging");
    try {
      handle.setPointerCapture(event.pointerId);
    } catch {
      // Synthetic events have no pointer to capture; the document still gets the moves.
    }
    // Each sash starts its own drag from here; dockview follows the pointer on the document.
    for (const sash of sashes) {
      sash.dispatchEvent(
        new PointerEvent("pointerdown", {
          bubbles: true,
          cancelable: true,
          clientX: event.clientX,
          clientY: event.clientY,
          screenX: event.screenX,
          screenY: event.screenY,
          pointerId: event.pointerId,
          pointerType: event.pointerType,
          button: 0,
          buttons: 1,
          isPrimary: true,
        }),
      );
    }
    // After the sashes' own moves (registered above, so this one runs after them), and before
    // their releases (capture phase): keep the proportions current.
    doc.addEventListener("pointermove", save);
    doc.addEventListener("pointerup", save, true);
    doc.addEventListener("pointercancel", save, true);
    const end = () => {
      doc.removeEventListener("pointermove", save);
      doc.removeEventListener("pointerup", save, true);
      doc.removeEventListener("pointercancel", save, true);
      doc.removeEventListener("pointerup", end);
      doc.removeEventListener("pointercancel", end);
      dragging = false;
      handle.classList.remove("active");
      doc.body.classList.remove("tl-corner-dragging");
      schedule();
    };
    doc.addEventListener("pointerup", end);
    doc.addEventListener("pointercancel", end);
  }

  // Rebuilt whenever the layout changes; hidden while a single splitter is dragged (the
  // handles would lag behind) and rebuilt when it is let go.
  api.onDidLayoutChange(schedule);
  new (win as typeof window).ResizeObserver(schedule).observe(root);
  doc.addEventListener(
    "pointerdown",
    (event) => {
      if ((event.target as Element | null)?.classList?.contains("dv-sash") && event.isTrusted) {
        layer.hidden = true;
        const show = () => {
          doc.removeEventListener("pointerup", show);
          layer.hidden = false;
          schedule();
        };
        doc.addEventListener("pointerup", show);
      }
    },
    true,
  );
  win.addEventListener("resize", schedule);
  schedule();
}
