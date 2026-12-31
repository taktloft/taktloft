// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The toolbar's modes (what the mouse does on the tiles) and the level of new hits (issue #866).

import { For } from "solid-js";
import { DYNAMIC_NAMES, type DynamicName } from "../bridge/api";
import { m } from "../i18n";
import { Icon, type IconName } from "../icon";
import type { Ctx } from "./context";
import type { Mode } from "./hits";

const MODES: Array<{ id: Mode; icon: IconName; key: string; label: () => string; title: () => string }> = [
  { id: "select", icon: "mouse-pointer-2", key: "V", label: () => m.drumGridSelectMode(), title: () => m.drumGridSelectModeHint() },
  { id: "single", icon: "pen-line", key: "N", label: () => m.drumGridSingleMode(), title: () => m.drumGridSingleModeHint() },
  { id: "paint", icon: "paintbrush", key: "P", label: () => m.drumGridPaintMode(), title: () => m.drumGridPaintModeHint() },
];

/** A press on these buttons leaves the focus on the tile, so the keys go on from there. */
const keepFocus = (event: PointerEvent | MouseEvent) => event.preventDefault();

export function Modes(args: { ctx: Ctx }) {
  const { mode, setMode, level, chooseLevel } = args.ctx;
  return (
    <>
      <div class="drumgrid-segments drumgrid-modes" role="group" aria-label={m.drumGridMode()} onMouseDown={keepFocus}>
        <For each={MODES}>
          {(x) => (
            <button
              type="button"
              data-mode={x.id}
              aria-pressed={mode() === x.id}
              aria-label={x.label()}
              title={`${x.title()} (${x.key})`}
              onClick={() => setMode(x.id)}
            >
              <Icon name={x.icon} />
              <span class="drumgrid-mode-name">{x.label()}</span>
              <kbd>{x.key}</kbd>
            </button>
          )}
        </For>
      </div>
      <div class="drumgrid-segments drumgrid-levels" role="group" aria-label={m.drumGridLevel()} onMouseDown={keepFocus}>
        <For each={DYNAMIC_NAMES}>
          {(d, k) => (
            <button type="button" data-level={d} aria-pressed={level() === d} title={`${m.drumGridLevelHint({ level: d })} (${k() + 1})`} onClick={() => chooseLevel(d)}>
              {d}
            </button>
          )}
        </For>
      </div>
      <select
        class="drumgrid-level"
        aria-label={m.drumGridLevel()}
        title={m.drumGridLevel()}
        value={level()}
        onChange={(event) => chooseLevel(event.currentTarget.value as DynamicName)}
      >
        <For each={DYNAMIC_NAMES}>{(d) => <option value={d}>{d}</option>}</For>
      </select>
    </>
  );
}
