// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The velocity lane under the grid (issue #889): a bar for each hit of the selection's lanes, else
// of the focused lane, and a drag that draws their levels. With a selection only its hits change.

import { Index, createEffect, createMemo, createSignal, on, onCleanup, onMount } from "solid-js";
import type { DynamicName } from "../bridge/api";
import { m } from "../i18n";
import type { Ctx } from "./context";
import type { DrumGrid as Grid } from "../bridge/api";
import { type GridHit, onHit } from "./hits";
import { HEAD, QUARTER, groupClass, tickOf } from "./model";
import { hitId } from "./moves";
import { type Point, heightOf, levelAt, passed, pressed } from "./velocity";

export function VelocityLane(args: { ctx: Ctx }) {
  const {
    dom, shown, panelHeight, scrollX, geometry, quarterW, visibleBars, lanes, stepStarts, selected, inSelection, hitsIn, areaOf, hitsOf, grid, tabStop,
    follow, dragging, preview, focusBack, onWheel,
  } = args.ctx;
  let area!: HTMLDivElement;
  /** The level under the pointer. */
  const [under, setUnder] = createSignal<DynamicName | null>(null);

  /** The lane whose name has the focus, until a tile gets it. */
  const [named, setNamed] = createSignal<string | null>(null);
  createEffect(on(createMemo(shown), () => setNamed(null), { defer: true }));
  /** The rows shown: the selection's, else the focused name's or tile's. */
  const rows = createMemo((): [number, number] | null => {
    const box = selected();
    if (box) return [box.r0, box.r1];
    const rowOf = (key: string | null | undefined) => lanes().findIndex((l) => l.key === key);
    const row = rowOf(named()) >= 0 ? rowOf(named()) : rowOf(tabStop()?.lane);
    return row < 0 ? null : [row, row];
  });
  const name = () => {
    const r = rows();
    if (!r) return "";
    return r[0] === r[1] ? (lanes()[r[0]]?.label ?? "") : m.drumGridVelocityLanes({ n: r[1] - r[0] + 1 });
  };
  const wholeRows = (r: [number, number]) => ({ r0: r[0], r1: r[1], a0: 0, a1: stepStarts().total - 1 });
  /** Where a hit is along the timeline. */
  const xOf = (h: GridHit) => (geometry().left[h.bar] ?? 0) + (tickOf(h) / QUARTER) * quarterW();
  /** Their hits, with where they are along the timeline. */
  const hits = createMemo(() => {
    const r = rows();
    if (!r) return [];
    return hitsIn(wholeRows(r)).map((h) => ({ ...h, x: xOf(h) }));
  });
  const inView = createMemo(() => {
    const bars = new Set(visibleBars());
    return hits().filter((h) => bars.has(h.bar));
  });
  const chosen = (h: { row: number; tile: number }) => inSelection({ row: h.row, at: h.tile });

  /** Where the pointer is, held at the lane's edges: what is out of view stays as it is. */
  function pointOf(event: PointerEvent): Point {
    const box = area.getBoundingClientRect();
    const zoom = box.width / area.offsetWidth || 1;
    const x = Math.max(0, Math.min(area.offsetWidth, (event.clientX - box.left) / zoom));
    return { x: x + dom.scroller.scrollLeft, up: (box.bottom - event.clientY) / box.height };
  }
  /** A press sets the hit there, a drag every hit it passes, to the level under the pointer. */
  function draw(event: PointerEvent): void {
    if (event.button !== 0 || dragging()) return;
    const r = rows();
    if (!r) return;
    const taken = areaOf(selected() ?? wholeRows(r));
    const path = [pointOf(event)];
    let inside = true;
    const done = () => !inside && setUnder(null);
    const view = preview();
    // What the stroke did so far to the hits of one grid: only its new part is worked out.
    let on: Grid | null = null;
    let all: Array<GridHit & { x: number }> = [];
    let drawn = 0;
    const levels = new Map<string, DynamicName>();
    const plan = () => {
      if (grid() !== on) {
        on = grid();
        all = hitsOf(taken).map((h) => ({ ...h, x: xOf(h) }));
        drawn = 0;
        levels.clear();
      }
      for (; drawn < path.length; drawn++) {
        const to = path[drawn]!;
        for (const [h, level] of drawn === 0 ? pressed(all, to) : passed(all, path[drawn - 1]!, to)) levels.set(hitId(h), level);
      }
      return all.flatMap((h) => {
        const level = levels.get(hitId(h));
        return level && level !== h.dynamic ? [onHit(h, { dynamic: level })] : [];
      });
    };
    setUnder(levelAt(path[0]!.up));
    view.show(plan);
    follow({
      move(e) {
        const box = area.getBoundingClientRect();
        // Past the ends the view scrolls along.
        if (e.clientX > box.right) dom.scroller.scrollLeft += 18;
        else if (e.clientX < box.left) dom.scroller.scrollLeft -= 18;
        inside = e.clientX >= box.left && e.clientX <= box.right && e.clientY >= box.top && e.clientY <= box.bottom;
        const to = pointOf(e);
        setUnder(levelAt(to.up));
        path.push(to);
        view.show(plan);
      },
      end() {
        done();
        void view.commit();
      },
      cancel() {
        done();
        view.cancel();
      },
    });
  }
  onMount(() => {
    // Not during a stroke: a zoom would move the hits under it.
    const wheel = (event: WheelEvent) => (dragging() ? event.preventDefault() : onWheel(event));
    area.addEventListener("wheel", wheel, { passive: false });
    const onFocus = (event: FocusEvent) => {
      const target = event.target as Element;
      const head = target.closest<HTMLElement>(".drumgrid-head");
      if (head) setNamed(head.dataset.lane ?? null);
      else if (target.closest(".drumgrid-cell")) setNamed(null);
    };
    dom.root.addEventListener("focusin", onFocus);
    onCleanup(() => {
      area.removeEventListener("wheel", wheel);
      dom.root.removeEventListener("focusin", onFocus);
    });
  });

  return (
    <div class="drumgrid-velocity" role="group" aria-label={m.drumGridVelocityLane()} style={{ height: `${Math.max(28, Math.min(76, panelHeight() * 0.24))}px` }}>
      <div class="drumgrid-velocity-head" style={{ width: `${HEAD}px` }}>
        <span title={name()}>{name()}</span>
        <b>{under()}</b>
      </div>
      <div
        ref={area}
        class="drumgrid-velocity-area"
        title={m.drumGridVelocityLaneHint()}
        onPointerDown={draw}
        onPointerMove={(event) => !dragging() && setUnder(levelAt(pointOf(event).up))}
        onPointerLeave={() => !dragging() && setUnder(null)}
        // The focus stays on the tile, so Esc and the keys go on from there. From elsewhere it comes
        // back to the grid without a change of the lane that is shown.
        onMouseDown={(event) => {
          event.preventDefault();
          if (!dom.root.contains(dom.root.ownerDocument.activeElement)) {
            if (named()) dom.scroller.focus({ preventScroll: true });
            else focusBack();
          }
        }}
      >
        <div aria-hidden="true" style={{ transform: `translateX(${-scrollX()}px)` }}>
          <Index each={inView()}>
            {(h) => (
              <i
                class={`drumgrid-velocity-bar ${groupClass(lanes()[h().row]?.group ?? "percussion")}`}
                data-lane={lanes()[h().row]?.key}
                data-bar={h().bar}
                data-tile={h().tile}
                data-dynamic={h().dynamic}
                data-dim={selected() !== null && !chosen(h())}
                style={{ left: `${h().x}px`, height: `${heightOf(h().dynamic) * 100}%` }}
              />
            )}
          </Index>
        </div>
      </div>
    </div>
  );
}
