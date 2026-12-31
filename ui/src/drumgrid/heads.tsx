// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The column of group headers and lane names on the left of the grid.

import { For, Show } from "solid-js";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { Ctx } from "./context";
import { groupClass, groupLabel } from "./model";

export function Heads(args: { ctx: Ctx }) {
  const {
    groups, allLanes, removeLane, toggleGroup, drag, startDrag, onGroupKey, onLaneNameKey, pinned,
    hoverGroup, letters, setHoverGroup, setFocusGroup, headerDragged,
  } = args.ctx;
  return (
    <div class="drumgrid-heads">
      <div class="drumgrid-corner" />
      <For each={groups().map((x) => x.id)}>
        {(id) => {
          // Keyed by the group (and below by the lane), so the header and the names
          // keep the focus while the grid answers.
          const g = () => groups().find((x) => x.id === id) ?? { id, lanes: [], collapsed: false, top: 0, height: 0 };
          return (
          <div class={`drumgrid-group ${groupClass(g().id)}`} data-group={g().id} style={{ height: `${g().height}px` }}>
            <div
              class="drumgrid-group-head"
              classList={{
                collapsed: g().collapsed,
                hover: hoverGroup() === g().id,
                pinned: pinned() === g().id,
                dragging: drag()?.lane === false && drag()!.group === g().id,
              }}
              title={`${m.drumGridGroupLanes({ name: groupLabel(g().id), n: g().lanes.length })}\n${m.drumGridGroupHint()}`}
              onPointerEnter={() => setHoverGroup(g().id)}
              onPointerLeave={() => setHoverGroup(null)}
              onPointerDown={(event) => startDrag(event, g().id, g().id, false)}
            >
              <button
                type="button"
                class="drumgrid-group-toggle"
                aria-expanded={!g().collapsed}
                aria-label={`${m.drumGridGroupLanes({ name: groupLabel(g().id), n: g().lanes.length })}. ${m.drumGridGroupHint()}`}
                onClick={() => {
                  if (!headerDragged()) toggleGroup(g().id);
                }}
                onKeyDown={(event) => onGroupKey(event, g())}
                onFocus={() => setFocusGroup(g().id)}
                onBlur={() => setFocusGroup(null)}
              >
                <Icon name={g().collapsed ? "chevron-right" : "chevron-down"} />
                <span class="drumgrid-group-name">{groupLabel(g().id)}</span>
                <Show when={g().collapsed}>
                  <span class="drumgrid-group-count">{g().lanes.length}</span>
                </Show>
              </button>
            </div>
            <Show when={!g().collapsed}>
              <For each={g().lanes.map((l) => l.key)}>
                {(key) => {
                  const lane = () => allLanes().find((l) => l.key === key) ?? g().lanes[0];
                  return (
                  <div
                    class="drumgrid-head"
                    data-lane={lane().key}
                    classList={{
                      "drumgrid-new": lane().piece === null,
                      dragging: drag()?.lane === true && drag()!.key === lane().key,
                    }}
                    title={`${lane().title}\n${m.drumGridMoveLaneInGroup()}`}
                    onPointerDown={(event) => {
                      if (!(event.target as Element).closest(".drumgrid-hide")) startDrag(event, lane().key, g().id, true);
                    }}
                  >
                    <button
                      type="button"
                      class="drumgrid-lane-name"
                      aria-label={`${lane().label} ${lane().midi}. ${m.drumGridMoveLaneInGroup()}`}
                      onKeyDown={(event) => onLaneNameKey(event, lane())}
                    >
                      {lane().label}
                    </button>
                    <Show when={letters().get(key)}>
                      {(letter) => (
                        <kbd class="drumgrid-letter" title={m.drumGridLetter({ letter: letter() })}>
                          {letter()}
                        </kbd>
                      )}
                    </Show>
                    <span class="drumgrid-lane-midi" title={m.drumGridMidiNumbers()}>
                      {lane().midi}
                    </span>
                    <Show when={lane().removable}>
                      <button
                        type="button"
                        class="drumgrid-hide"
                        aria-label={m.drumGridHideLane({ name: lane().label })}
                        title={m.drumGridHideLane({ name: lane().label })}
                        onClick={() => removeLane(lane().key)}
                      >
                        <Icon name="x" />
                      </button>
                    </Show>
                  </div>
                  );
                }}
              </For>
            </Show>
          </div>
          );
        }}
      </For>
    </div>
  );
}
