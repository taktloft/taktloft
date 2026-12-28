// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the fretboard, the keyboard and the drum kit share.

import { createEffect, on } from "solid-js";

/** The room a drawing has with no scrollbar, how thick one is, and what it says to a screen reader. */
export interface Size {
  width: number;
  height: number;
  bar: number;
  label: string;
}

/** Where the mouse is in a drawing, in its own units: right at every interface size. */
export function pointIn(event: MouseEvent, size: { width: number; height: number }): { x: number; y: number } {
  const box = (event.currentTarget as Element).getBoundingClientRect();
  return { x: ((event.clientX - box.left) / box.width) * size.width, y: ((event.clientY - box.top) / box.height) * size.height };
}

/** A note: filled in the cursor's beat, lighter in another voice, dashed under the mouse. */
export function Spot(props: { x: number; y: number; r: number; text: string; kind: "own" | "other" | "hover" }) {
  return (
    <g class="spot" data-kind={props.kind}>
      <circle cx={props.x} cy={props.y} r={props.r} />
      <text x={props.x} y={props.y + props.r * 0.36} style={{ "font-size": `${props.r * (props.text.length > 2 ? 0.8 : 1)}px` }}>
        {props.text}
      </text>
    </g>
  );
}

/** Scrolls a drawing that is wider than the panel so that the notes are in view. `places`: where
 * they are, as shares of its width. It moves only when one is out of view. */
export function useReveal(drawing: () => SVGSVGElement, places: () => number[]): void {
  createEffect(
    on(places, (all) => {
      const box = drawing().parentElement;
      if (!box || all.length === 0 || box.scrollWidth <= box.clientWidth) return;
      const [low, high] = [Math.min(...all) * box.scrollWidth, Math.max(...all) * box.scrollWidth];
      if (low - 12 >= box.scrollLeft && high + 12 <= box.scrollLeft + box.clientWidth) return;
      box.scrollLeft = (low + high) / 2 - box.clientWidth / 2;
    }),
  );
}
