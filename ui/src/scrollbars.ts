// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The score's scrollbars (issue #91) and the "Follow playback" button (issue #109), drawn over
// the canvas. They show the camera after every frame the view draws, so they cost nothing
// extra per keystroke: no layout is read there, the thumb is placed with CSS from two numbers.
// A scroll the user makes with them during playback that takes the view away from the
// playhead stops the view following it (issue #331).

import { m } from "./i18n";
import { setIconButton } from "./icon";
import type { ScoreView } from "./view";

type Axis = "x" | "y";
type Extent = NonNullable<ReturnType<ScoreView["scrollExtent"]>>;

/** Wires one scrollbar element (with a `.thumb` child) to an axis of the view. */
function scrollbar(view: ScoreView, element: HTMLElement, axis: Axis, label: string): () => boolean {
  const thumb = element.querySelector<HTMLElement>(".thumb")!;
  element.setAttribute("aria-label", label);
  element.setAttribute("aria-valuemin", "0");
  element.setAttribute("aria-valuemax", "100");
  let shown = "";

  const scrollAxisTo = (position: number) => {
    if (axis === "x") view.scrollTo(position, view.y);
    else view.scrollTo(view.x, position);
    view.userScrolled();
  };

  /** Places the thumb; whether the bar is shown. */
  function update(): boolean {
    const extent = view.scrollExtent(axis);
    if (!extent) {
      if (!element.hidden) element.hidden = true;
      return false;
    }
    const { start, end, size, position } = extent;
    const fraction = Math.min(1, Math.max(0, (position - start) / (end - start - size)));
    const key = `${(size / (end - start)).toFixed(4)} ${fraction.toFixed(4)}`;
    if (element.hidden) element.hidden = false;
    if (key !== shown) {
      shown = key;
      element.style.setProperty("--size", (size / (end - start)).toFixed(4));
      element.style.setProperty("--position", fraction.toFixed(4));
      element.setAttribute("aria-valuenow", String(Math.round(fraction * 100)));
    }
    return true;
  }

  // Dragging the thumb: the extent stays as it was when the drag started.
  let drag: { pointer: number; from: number; fraction: number; extent: Extent; free: number } | null = null;
  const coordinate = (event: PointerEvent) => (axis === "x" ? event.clientX : event.clientY);

  element.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    // The canvas keeps the focus (typing goes on), unless the bar has it already.
    event.preventDefault();
    const extent = view.scrollExtent(axis);
    if (!extent) return;
    const track = element.getBoundingClientRect();
    const box = thumb.getBoundingClientRect();
    const [trackStart, trackLength] = axis === "x" ? [track.left, track.width] : [track.top, track.height];
    const [thumbStart, thumbLength] = axis === "x" ? [box.left, box.width] : [box.top, box.height];
    const at = coordinate(event);
    if (at >= thumbStart && at <= thumbStart + thumbLength) {
      const { start, end, size, position } = extent;
      drag = {
        pointer: event.pointerId,
        from: at,
        fraction: (position - start) / (end - start - size),
        extent,
        free: Math.max(1, trackLength - thumbLength),
      };
      element.setPointerCapture(event.pointerId);
      element.classList.add("dragging");
      return;
    }
    // A click on the track pages towards it.
    const page = extent.size * 0.9;
    const before = at < thumbStart && at >= trackStart;
    scrollAxisTo(extent.position + (before ? -page : page));
  });
  element.addEventListener("pointermove", (event) => {
    if (!drag || event.pointerId !== drag.pointer) return;
    const { start, end, size } = drag.extent;
    const fraction = Math.min(1, Math.max(0, drag.fraction + (coordinate(event) - drag.from) / drag.free));
    scrollAxisTo(start + fraction * (end - start - size));
  });
  const endDrag = (event: PointerEvent) => {
    if (!drag || event.pointerId !== drag.pointer) return;
    drag = null;
    element.classList.remove("dragging");
  };
  element.addEventListener("pointerup", endDrag);
  element.addEventListener("pointercancel", endDrag);

  // The keys of a focused scrollbar; they don't reach the score's key map.
  element.addEventListener("keydown", (event) => {
    const extent = view.scrollExtent(axis);
    if (!extent || event.ctrlKey || event.altKey || event.metaKey) return;
    const back = axis === "x" ? "ArrowLeft" : "ArrowUp";
    const forward = axis === "x" ? "ArrowRight" : "ArrowDown";
    const steps: Record<string, number> = {
      [back]: -extent.size * 0.1,
      [forward]: extent.size * 0.1,
      PageUp: -extent.size * 0.9,
      PageDown: extent.size * 0.9,
    };
    let position: number;
    if (event.key in steps) position = extent.position + steps[event.key];
    else if (event.key === "Home") position = extent.start;
    else if (event.key === "End") position = extent.end - extent.size;
    else return;
    event.preventDefault();
    event.stopPropagation();
    scrollAxisTo(position);
  });

  return update;
}

/** Installs the scrollbars and the follow button over the score canvas. */
export function installScoreScrolling(view: ScoreView): void {
  const horizontal = document.getElementById("score-scroll-x")!;
  const vertical = document.getElementById("score-scroll-y")!;
  const follow = document.getElementById("follow-playback") as HTMLButtonElement;
  const updateX = scrollbar(view, horizontal, "x", m.scrollSideways());
  const updateY = scrollbar(view, vertical, "y", m.scrollUpDown());

  // The tooltip names the key (main.ts sets it again when the user changes the keys).
  setIconButton(follow, "locate-fixed", m.followPlayback(), m.followPlayback());
  follow.addEventListener("mousedown", (event) => event.preventDefault());
  follow.addEventListener("click", () => {
    view.followAgain();
    view.canvas.focus();
  });

  view.onCamera(() => {
    updateX();
    const both = updateY();
    if (horizontal.classList.contains("beside-vertical") !== both) horizontal.classList.toggle("beside-vertical", both);
    // Shown as soon as the user has scrolled away during playback, until it follows again.
    const away = view.playhead !== null && !view.following;
    if (follow.hidden === away) follow.hidden = !away;
  });
}
