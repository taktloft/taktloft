// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The bars: each one's ruler and its cells, lane by lane.

import { For, Show } from "solid-js";
import { m } from "../i18n";
import type { Ctx } from "./context";
import { GROUP_ROW, HEAD, ROW, STRENGTH, TICKS, tickOf, groupClass } from "./model";
import { barNumber } from "../barnumbers";

export function Bars(args: { ctx: Ctx }) {
  const {
    grid,
    setActive,
    layouts,
    geometry,
    visibleBars,
    tileAt,
    hitAt,
    countAt,
    rows,
    press,
    isTabStop,
    selectBeat,
    rulerBeats,
  } = args.ctx;
  return (
    <For each={visibleBars()}>
      {(k) => {
        const bar = () => grid()!.bars[k];
        const layout = () => layouts()[k];
        const cellCount = () => layout()?.cells.length ?? 0;
        return (
          <div
            class="drumgrid-bar"
            style={{ left: `${HEAD + (geometry().left[k] ?? 0)}px`, width: `${layout()?.width ?? 0}px` }}
          >
            <div
              class="drumgrid-ruler"
              data-bar={k}
              title={m.drumGridRuler({ bar: barNumber(bar().index) })}
              onClick={(event) => {
                const rect = event.currentTarget.getBoundingClientRect();
                // Screen pixels and grid pixels differ by the interface zoom.
                const ticks = ((event.clientX - rect.left) / rect.width) * (layout()?.ticks ?? 0);
                selectBeat(k, ticks, event.shiftKey);
              }}
            >
              <span class="drumgrid-bar-number">{barNumber(bar().index)}</span>
              <For each={rulerBeats(k)}>
                {(b) => (
                  <>
                    <span
                      class="drumgrid-beat-number"
                      classList={{ tri: b.division > 0, sel: b.sel }}
                      data-beat={b.beat}
                      style={{ left: `${b.x}px`, width: `${b.w}px` }}
                    >
                      {b.w >= 44 && b.label && !b.division ? bar().index + 1 + "." + b.label : b.label}
                    </span>
                    <Show when={b.division > 0}>
                      <span
                        class="drumgrid-tri-bracket"
                        classList={{ session: b.session }}
                        data-beat={b.beat}
                        title={b.session ? m.drumGridSessionTriplet() : undefined}
                        style={{ left: `${b.x + 4}px`, width: `${b.w - 8}px` }}
                      >
                        <span>{b.division}</span>
                      </span>
                    </Show>
                  </>
                )}
              </For>
            </div>
            <div
              class="drumgrid-cells"
              style={{
                "grid-template-columns": (layout()?.cells ?? []).map((c) => `${c.w}px`).join(" "),
                "grid-template-rows": rows()
                  .map((r) => `${r.lane ? ROW : GROUP_ROW}px`)
                  .join(" "),
              }}
            >
              <For each={rows()}>
                {({ lane, group }) =>
                  lane === null ? (
                    // The group's band row: drawn by the band over the timeline.
                    <div class="drumgrid-band-row" />
                  ) : (
                    <For each={Array.from({ length: cellCount() }, (_, s) => s)}>
                      {(stepIndex) => {
                        const cell = () => layout()!.cells[stepIndex]!;
                        // The hit on the tile's start, else the first note under it.
                        const hit = () => hitAt(lane, k, stepIndex) ?? tileAt(lane, k, stepIndex)?.[0];
                        const count = () => countAt(lane, k, stepIndex);
                        const under = () => (count() > 0 ? `, ${m.drumGridNotesUnder({ n: count() })}` : "");
                        return (
                          <button
                            type="button"
                            class={`drumgrid-cell ${groupClass(group.id)}`}
                            data-lane={lane.key}
                            data-bar={k}
                            data-step={stepIndex}
                            data-beat={cell().start % (TICKS / bar().timeSignature[1]) === 0}
                            data-offbeat={cell().beat % 2 === 1}
                            data-triplet={cell().division > 0}
                            data-count={count()}
                            data-accent={hit()?.accent ?? false}
                            tabIndex={isTabStop(lane.key, k, stepIndex) ? 0 : -1}
                            style={hit() ? { "--velocity": String(STRENGTH[hit()!.dynamic]) } : undefined}
                            aria-pressed={hit() !== undefined}
                            aria-label={`${lane.label}, ${barNumber(bar().index)}.${stepIndex + 1}${hit() ? `, ${hit()!.dynamic}` : ""}${under()}`}
                            title={
                              hit()
                                ? `${lane.label}: ${hit()!.dynamic}${hit()!.accent ? " >" : ""}${under()}`
                                : undefined
                            }
                            onFocus={() => setActive({ lane: lane.key, bar: k, step: stepIndex })}
                            onClick={(event) => press(event, lane, k, stepIndex)}
                          >
                            <For each={tileAt(lane, k, stepIndex)}>
                              {(h) => (
                                <i
                                  aria-hidden="true"
                                  class="drum-diamond"
                                  style={{
                                    left: ((tickOf(h) - cell().start) / cell().length) * 100 + "%",
                                    "--velocity": String(STRENGTH[h.dynamic]),
                                  }}
                                />
                              )}
                            </For>
                          </button>
                        );
                      }}
                    </For>
                  )
                }
              </For>
            </div>
          </div>
        );
      }}
    </For>
  );
}
