// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's "Level and pan" with everything the mixer's channel strip has: input trim
// and phase, inserts, sends, the output, pan, mute and solo, the fader with its scale and the
// level meters, the level as a number, the name and the colour. It is the mixer's own strip
// (`ChannelStrip`), so both show the same settings, and what is added to the mixer's strip
// shows here too. The mixer registers it in place of the inspector's small "track.mix"
// section (panels don't import each other; main.ts calls this).

import "./inspectorstrip.css";
import { For } from "solid-js";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { registerSection } from "../shell/registry";
import { createFollowed } from "../widgets/automated";
import { createRouting, RoutingContext, RoutingMenu } from "./routing";
import { ChannelStrip } from "./strip";

/** The track the inspector shows: the chosen one, else the first (as inspector/sections.tsx). */
const current = (app: AppStore) => app.state.selection.track ?? 0;

function InspectorStrip(props: { app: AppStore }) {
  const app = props.app;
  const routes = createRouting(app);
  const followed = createFollowed(app);
  // As in the mixer: room for the track's inserts (and its instrument's row) and its sends.
  const rackRows = () =>
    Math.max(2, Math.min(app.inserts.state().max, app.inserts.of(current(app)).length + 1 + Number(!!routes.instrument(current(app)))));
  const sendRows = () => Math.max(1, routes.links(current(app)).filter((link) => !link.group).length);
  return (
    <RoutingContext.Provider value={routes}>
      <div
        class="console compact-mix inspector-strip"
        style={{ "--rack-rows": rackRows(), "--send-rows": sendRows() }}
        onKeyDown={(event) => {
          // Escape from a button or knob goes back to the score; the fields handle their own.
          if (event.key === "Escape" && (event.target as Element).tagName !== "INPUT") {
            event.preventDefault();
            app.actions.focusScore();
          }
        }}
      >
        <For each={[current(app)]}>{(track) => <ChannelStrip track={track} app={app} followed={followed} />}</For>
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
    when: (app) => app.state.song.tracks[current(app)] !== undefined,
    component: InspectorStrip,
    override: true,
  });
}
