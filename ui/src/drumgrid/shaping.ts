// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the selection's bar does and where it stands (issue #888): below or above the selection
// where there is room, else as a row under the grid, and in the lowest panel in place of the toolbar.

import { createEffect, createMemo, createSignal, on } from "solid-js";
import type { DynamicName } from "../bridge/api";
import { m } from "../i18n";
import { type Shape, shapeChanges } from "./shapes";
import { GROUP_ROW, RULER } from "./model";
import type { StatePart } from "./state";
import type { WritingPart } from "./writing";
import type { SelectionPart } from "./selection";
import type { MovingPart } from "./moving";
import type { PointerPart } from "./pointer";

/** The bar's height and its distance from the selection, in px. */
const BAR = 34;
const GAP = 6;
/** Lower than this, the panel has no room for the toolbar and the bar. */
const LOW = 240;

/** Where the bar stands: over the grid at `top` (px in the view), or as a row. */
type Place = { kind: "float"; top: number } | { kind: "row" } | { kind: "top" };

export function createShaping(ctx: StatePart & WritingPart & SelectionPart & MovingPart & PointerPart) {
  const { dom, say, grid, scrollY, viewWidth, viewHeight, panelHeight, selected, selectionBox, hitsIn, areaOf, hitsOf, send, nudge, dragging } = ctx;

  const place = createMemo((before: Place | null): Place | null => {
    // During a drag the grid doesn't move under the pointer.
    if (dragging()) return before;
    const box = selectionBox();
    if (!box) return null;
    if (panelHeight() < LOW) return { kind: "top" };
    if (viewWidth() < 1000) return { kind: "row" };
    const fits = (top: number) => top >= RULER && top + BAR <= viewHeight();
    const top = [box.top + box.height + GAP, box.top - GAP - BAR].map((t) => t - scrollY()).find(fits);
    return top === undefined ? { kind: "row" } : { kind: "float", top };
  }, null);
  // A row takes height from the grid: what was just selected comes back into view.
  createEffect(
    on(() => place()?.kind, (kind, before) => {
      if (kind !== "row" || before === "row") return;
      requestAnimationFrame(() => {
        const box = selectionBox();
        const view = dom.scroller;
        if (!box) return;
        const under = box.top + box.height - view.scrollTop - view.clientHeight;
        const room = box.top - view.scrollTop - RULER - GROUP_ROW;
        view.scrollTop += Math.max(0, Math.min(under, room));
      });
    }),
  );

  const selectedHits = createMemo(() => {
    const box = selected();
    return box ? hitsIn(box) : [];
  });
  /** The level all selected hits have, or null. */
  const commonLevel = (): DynamicName | null => {
    const first = selectedHits()[0]?.dynamic;
    return first && selectedHits().every((h) => h.dynamic === first) ? first : null;
  };

  function shape(which: Shape): void {
    const box = selected();
    if (!box) return;
    const area = areaOf(box);
    let level = false;
    const plan = () => {
      const hits = hitsOf(area);
      // A ramp needs hits at two times.
      level = (which === "up" || which === "down") && hits.every((h) => h.ticks === hits[0]?.ticks);
      return level ? [] : shapeChanges(which, hits, (bar) => grid()!.bars[bar]!.timeSignature, Math.random);
    };
    void send(plan).then(() => level && say(m.drumGridRampNeeds()));
  }

  /** The menu of the bar that is open; F and D open them too. */
  const [barMenu, setBarMenu] = createSignal<"fill" | "shape" | null>(null);
  const openMenu = (which: "fill" | "shape") => {
    if (which === "fill" || selectedHits().length > 0) setBarMenu(which);
  };
  createEffect(() => {
    if (!selected()) setBarMenu(null);
  });

  return { place, selectedHits, commonLevel, shape, louderSelected: (by: number) => nudge(areaOf(selected()!), by), barMenu, setBarMenu, openMenu };
}

export type ShapingPart = ReturnType<typeof createShaping>;
