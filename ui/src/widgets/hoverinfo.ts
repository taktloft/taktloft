// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A short explanation that shows in a small box next to the mouse pointer while it is over a
// control, instead of a paragraph that always takes room in the panel (the Humanize slider,
// Taktloft DI). It follows the pointer, stays inside the window and goes when the pointer
// leaves. Screen readers get the same text as the control's description.
//
//   const info = createHoverInfo(() => m.someHint());
//   <span {...info.handlers} aria-description={info.text()}>…</span>

import { onCleanup } from "solid-js";

/** How long the pointer rests on the control before the box shows, in milliseconds. */
const DELAY = 250;
/** The box's corner from the pointer, and the window's edge from the box, in pixels. */
const OFFSET_X = 14;
const OFFSET_Y = 18;
const MARGIN = 8;

/** The pointer handlers that show `text` next to the pointer, for the element they are put
 *  on. Call it while a component is made: the box goes with the component. */
export function createHoverInfo(text: () => string) {
  let box: HTMLDivElement | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pointer = { x: 0, y: 0 };
  let doc: Document = document;

  /** The box goes under the pointer's lower right, or to its left and above it where the
   *  window ends. It is zoomed with the interface size, so its fixed coordinates are in
   *  zoomed pixels. */
  function place(): void {
    if (!box) return;
    const win = doc.defaultView ?? window;
    const zoom = Number(win.getComputedStyle(doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
    const size = box.getBoundingClientRect();
    let x = pointer.x + OFFSET_X;
    let y = pointer.y + OFFSET_Y;
    if (x + size.width > win.innerWidth - MARGIN) x = Math.max(MARGIN, pointer.x - OFFSET_X - size.width);
    if (y + size.height > win.innerHeight - MARGIN) y = Math.max(MARGIN, pointer.y - OFFSET_Y / 2 - size.height);
    box.style.left = `${x / zoom}px`;
    box.style.top = `${y / zoom}px`;
  }

  function show(): void {
    hide();
    box = doc.createElement("div");
    box.className = "hover-info";
    box.setAttribute("role", "tooltip");
    box.textContent = text();
    doc.body.append(box);
    place();
  }

  function hide(): void {
    clearTimeout(timer);
    box?.remove();
    box = null;
  }
  onCleanup(hide);

  const handlers = {
    onPointerEnter: (event: PointerEvent) => {
      pointer = { x: event.clientX, y: event.clientY };
      doc = (event.currentTarget as Element).ownerDocument;
      clearTimeout(timer);
      timer = setTimeout(show, DELAY);
    },
    onPointerMove: (event: PointerEvent) => {
      pointer = { x: event.clientX, y: event.clientY };
      place();
    },
    onPointerLeave: hide,
  };
  return { handlers, text };
}
