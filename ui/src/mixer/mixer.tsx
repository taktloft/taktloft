// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer panel: a console of channel strips, one per track, with the master strip pinned
// on the right. Like a real desk, a taller panel gives longer faders. The level meters appear
// once the engine reports levels (`app.state.meters`). Controls whose lane has points show the
// lane's value (`automated.ts`) with an "A" marker; the control itself sets the trim.

import "./mixer.css";
import { Index } from "solid-js";
import { m } from "../i18n";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { createFollowed } from "./automated";
import { ChannelStrip, MasterStrip } from "./strip";

function MixerPanel(props: PanelProps) {
  const app = props.app;
  const followed = createFollowed(app);
  // Every insert rack is as tall as the one with the most inserts, so that the knobs, buttons
  // and faders of all strips stay in line (#561).
  const rackRows = () =>
    Math.max(app.inserts.of(null).length, ...app.state.mixer.tracks.map((_, track) => app.inserts.of(track).length));
  return (
    <div
      class="console"
      style={{ "--rack-rows": rackRows() }}
      onKeyDown={(event) => {
        // Escape from a button or knob leaves the panel; the fields handle their own.
        if (event.key === "Escape" && (event.target as Element).tagName !== "INPUT") {
          event.preventDefault();
          app.actions.focusScore();
        }
      }}
    >
      <div class="strips" role="group" aria-label={m.panelMixer()}>
        <Index each={app.state.mixer.tracks}>{(_, index) => <ChannelStrip track={index} app={app} followed={followed} />}</Index>
      </div>
      <MasterStrip app={app} followed={followed} />
    </div>
  );
}

export const mixerPanel: PanelDefinition = {
  id: "mixer",
  title: () => m.panelMixer(),
  defaultEdge: "bottom",
  // The second tab after the track overview (#350).
  order: 15,
  defaultSize: 300,
  minimumSize: 180,
  defaultVisible: true,
  shortcut: "panelMixer",
  component: MixerPanel,
};
