// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's "Level and pan": the track with everything the mixer shows for it (input,
// inserts, volume and pan with the fader and the meters, sends, output), as the mixer's own
// channel column (column.tsx), so both look and work the same. The mixer registers it in place
// of the inspector's small "track.mix" section (panels don't import each other; main.ts calls
// this).

import "./inspectorstrip.css";
import { For } from "solid-js";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { registerSection } from "../shell/registry";
import { dbText } from "../tracks";
import { createFollowed } from "../widgets/automated";
import { ChannelColumn } from "./column";
import { createRouting, RoutingContext } from "./routing";
import { RoutingMenu } from "./routingmenu";

/** The track the inspector shows: the chosen one, else the first (as inspector/sections.tsx). */
const current = (app: AppStore) => app.state.selection.track ?? 0;

function InspectorStrip(props: { app: AppStore }) {
  const app = props.app;
  const routes = createRouting(app);
  const followed = createFollowed(app);
  return (
    <RoutingContext.Provider value={routes}>
      <div
        class="console track-mix inspector-strip"
        onKeyDown={(event) => {
          // Escape from a button or knob goes back to the score; the fields handle their own.
          if (event.key === "Escape" && (event.target as Element).tagName !== "INPUT") {
            event.preventDefault();
            app.actions.focusScore();
          }
        }}
      >
        <For each={[current(app)]}>{(track) => <ChannelColumn id={track} app={app} followed={followed} fader />}</For>
        <RoutingMenu />
      </div>
    </RoutingContext.Provider>
  );
}

/** Puts the channel strip into the inspector's "Level and pan" (after the built-in sections). */
export function registerStripSection(): void {
  registerSection({
    id: "track.mix",
    host: "inspector",
    group: "track",
    order: 20,
    title: () => m.inspectorTrackMix(),
    // Shown while the section is one line (in a strip too short for the column).
    value: (props) => <>{dbText(props.app.state.mixer.tracks[current(props.app)]?.volume ?? 0)}</>,
    when: (app) => app.state.song.tracks[current(app)] !== undefined,
    component: InspectorStrip,
  });
}
