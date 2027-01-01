// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The icon rail at the left edge of the Desk layout: one button per panel. A button is on
// while its panel is shown; a click shows the panel (or brings its tab to the front) and
// focuses it, a click on a button that is on hides the panel. Wherever the panel is docked,
// floating or in its own window, the rail finds it.

import { createSignal, For, onCleanup } from "solid-js";
import type { AppStore } from "../app/store";
import { Icon, type IconName } from "../icon";
import type { Dock } from "./dock";
import { shortcutLabels } from "../shortcuts";
import { panelDefinitions } from "./registry";

const ICONS: Record<string, IconName> = {
  overview: "list-music",
  mixer: "sliders-vertical",
  drumgrid: "drum",
  instrument: "instrument",
  inspector: "pen-line",
  tuner: "tuning-fork",
};

/** The rail's order, as in the Studio mockup: edit, tracks, mixer, then the rest. Panels
 *  without a place here follow in the registry's order. */
const ORDER = ["inspector", "overview", "mixer", "instrument", "drumgrid", "tuner"];
const rank = (id: string) => {
  const at = ORDER.indexOf(id);
  return at < 0 ? ORDER.length : at;
};

export function Rail(props: { dock: Dock; app: AppStore }) {
  const [tick, setTick] = createSignal(0);
  onCleanup(props.dock.onChange(() => setTick((t) => t + 1)));
  // Tabs coming to the front don't change the layout: follow them too.
  const active = props.dock.api.onDidActivePanelChange(() => setTick((t) => t + 1));
  onCleanup(() => active.dispose());

  const shown = (id: string) => {
    tick();
    return !props.dock.isFocusLayout() && props.dock.isVisible(id);
  };

  return (
    <For each={panelDefinitions().filter((d) => d.rail !== false).sort((a, b) => rank(a.id) - rank(b.id))}>
      {(def) => (
        <button
          type="button"
          data-panel={def.id}
          aria-pressed={shown(def.id)}
          aria-label={def.title()}
          title={def.shortcut && shortcutLabels(def.shortcut).length > 0 ? `${def.title()} (${shortcutLabels(def.shortcut).join(", ")})` : def.title()}
          onClick={() => {
            if (shown(def.id)) {
              props.dock.hide(def.id);
              props.app.actions.focusScore();
            } else {
              props.dock.show(def.id, true);
            }
          }}
        >
          <Icon name={ICONS[def.id] ?? "layout-grid"} />
          <span class="rail-label">{(def.shortTitle ?? def.title)()}</span>
        </button>
      )}
    </For>
  );
}
