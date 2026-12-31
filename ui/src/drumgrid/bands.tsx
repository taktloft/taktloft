// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The groups' bands across the timeline (with the marks of a collapsed group). What lies over
// the grid: the line where a dragged lane goes, the note that it can't, the selection box, the
// score's cursor and the playhead.

import { For, Show } from "solid-js";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { Ctx } from "./context";
import { HEAD, RULER, STEP_W, groupClass, groupLabel } from "./model";

export function Bands(args: { ctx: Ctx }) {
  const {
    layouts, geometry, visibleBars, groups, drag, marks, pinned, hoverGroup, focusGroup, cellX,
  } = args.ctx;
  return (
    <div class="drumgrid-bands" style={{ left: `${HEAD}px`, top: `${RULER}px`, width: `${geometry().width + 16}px` }}>
      <For each={groups()}>
        {(g) => (
          <div class="drumgrid-band-group" style={{ height: `${g.height}px` }}>
            <div
              class={`drumgrid-band ${groupClass(g.id)}`}
              data-group={g.id}
              classList={{
                collapsed: g.collapsed,
                hover: hoverGroup() === g.id,
                focused: focusGroup() === g.id,
                pinned: pinned() === g.id,
                dragging: drag()?.lane === false && drag()!.group === g.id,
              }}
            >
              <For each={visibleBars()}>
                {(k) => (
                  <>
                    <span class="drumgrid-band-line" style={{ left: `${(geometry().left[k] ?? 0) - 5}px` }} />
                    <Show
                      when={g.collapsed}
                      fallback={
                        <span class="drumgrid-band-name" style={{ left: `${(geometry().left[k] ?? 0) + 6}px` }}>
                          {groupLabel(g.id)}
                        </span>
                      }
                    >
                      <For each={[...(marks().get(g.id)?.get(k) ?? new Map<number, number>())]}>
                        {([stepIndex, strength]) => (
                          <span
                            class="drumgrid-mark"
                            data-bar={k}
                            data-step={stepIndex}
                            title={m.drumGridCollapsedHits({ name: groupLabel(g.id) })}
                            style={{
                              left: `${cellX(k, stepIndex) + 3}px`,
                              width: `${Math.max(2,(layouts()[k]?.cells[stepIndex]?.w ?? STEP_W) - 6)}px`,
                              "--velocity": String(strength),
                            }}
                          />
                        )}
                      </For>
                    </Show>
                  </>
                )}
              </For>
            </div>
          </div>
        )}
      </For>
    </div>
  );
}

export function Overlays(args: { ctx: Ctx }) {
  const { scrollX, cursor, laneTops, drag, dropLine, playhead, selectionBox, startRepeat, mode } = args.ctx;
  return (
    <>
      <Show when={dropLine()}>
        {(line) => (
          <div class="drumgrid-drop-line" style={{ left: `${scrollX()}px`, top: `${line().top - 1}px`, width: `${line().width}px` }} />
        )}
      </Show>
      <Show when={drag()?.blocked != null}>
        <div class="drumgrid-blocked" style={{ left: `${scrollX() + HEAD + 12}px`, top: `${RULER + (laneTops()[drag()!.blocked!] ?? 0) + 2}px` }}>
          <Icon name="ban" />
          {m.drumGridLaneStaysInGroup()}
        </div>
      </Show>
      <Show when={selectionBox()}>
        {(box) => (
          <>
            <div
              class="drumgrid-selection"
              style={{ left: `${box().left}px`, top: `${box().top}px`, width: `${box().width}px`, height: `${box().height}px` }}
            />
            <Show when={mode() !== "paint"}>
              {/* Ctrl+D does the same with the keyboard. */}
              <div
                class="drumgrid-selection-edge"
                aria-hidden="true"
                title={m.drumGridRepeatEdge()}
                style={{ left: `${box().left + box().width - Math.min(8, box().width / 3)}px`, width: `${Math.min(8, box().width / 3)}px`, top: `${box().top}px`, height: `${box().height}px` }}
                onPointerDown={startRepeat}
              />
            </Show>
          </>
        )}
      </Show>
      <Show when={cursor()}>
        {(c) => <div class="drumgrid-cursor" classList={{ elsewhere: !c().own }} style={{ left: `${HEAD + c().x}px` }} />}
      </Show>
      <Show when={playhead() !== null}>
        <div class="drumgrid-playhead" style={{ left: `${HEAD + (playhead() ?? 0)}px` }} />
      </Show>
    </>
  );
}
