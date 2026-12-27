// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's editing fields (editor core): the song's information, the track's name,
// colour, tuning and capo, the bar's time and key signature, tempo, section and repeats, and
// the fields the Note tab (note-tab.tsx) shows under its tiles: the kinds of techniques, bend
// and whammy bar, chord and lyrics. They read the engine's JSON (`Inspection`) and write through `EditorApi.set`, one
// undo step per change. Mixed values of a selection show as "mixed".
//
// This file is what other files import; the parts are in edit/, one per topic. It registers the
// sections into the inspector.

import "./edit-sections.css";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { registerSection } from "../shell/registry";
import { BarFields, BarTextFields } from "./edit/bar";
import { GrooveFields } from "./edit/groove";
import { MeterSection } from "./edit/meter";
import { AddTrack, NotationFields, SongFields, TrackFields } from "./edit/song-track";
import { TuningFields } from "./edit/tuning";
import { BarTextValue, GrooveValue, MeterValue, NotationValue, SongTitleValue, TrackNameValue, TuningValue } from "./edit/values";

export { BarFields, GrooveFields, MeterSection };
export { bendKindLabel, CurveFields, EditCurveButton, whammyKindLabel } from "./edit/curve";
export { Check, Row, SelectField, TextField } from "./edit/fields";
export { change, INSPECT_DELAY_MS, useInspection, whenIdle } from "./edit/inspection";
export { ChordFields, LyricsFields, shownText, TextFields } from "./edit/lyrics-chord";
export { StrumFields, strumSummary } from "./edit/strum";
export { MeterFields } from "./edit/meter";

let registered = false;

/** Registers the editing sections into the inspector (replacing the shell's read-only ones). */
export function registerEditInspector(): void {
  if (registered) return;
  registered = true;
  const hasTrack = (app: AppStore) => app.state.song.tracks.length > 0;
  registerSection({
    id: "song.info",
    host: "inspector",
    group: "song",
    order: 10,
    title: () => m.inspectorSongInfo(),
    component: (p) => <SongFields app={p.app} />,
    value: SongTitleValue,
    override: true,
  });
  registerSection({
    id: "song.addTrack",
    host: "inspector",
    group: "song",
    order: 25,
    title: () => m.inspectorAddTrack(),
    component: (p) => <AddTrack app={p.app} />,
  });
  registerSection({
    id: "track.info",
    host: "inspector",
    group: "track",
    order: 10,
    title: () => m.inspectorTrackInfo(),
    when: hasTrack,
    component: (p) => <TrackFields app={p.app} />,
    value: TrackNameValue,
    override: true,
  });
  registerSection({
    id: "track.notation",
    host: "inspector",
    group: "track",
    order: 45,
    title: () => m.inspectorNotation(),
    when: hasTrack,
    component: (p) => <NotationFields app={p.app} />,
    value: NotationValue,
  });
  registerSection({
    id: "track.tuning",
    host: "inspector",
    group: "track",
    order: 50,
    title: () => m.inspectorTuning(),
    when: (app) => hasTrack(app) && app.state.song.tracks[app.state.selection.track ?? 0]?.strings > 0,
    component: (p) => <TuningFields app={p.app} />,
    value: TuningValue,
    override: true,
  });
  // The Bar tab (issue #99): its actions, the bar's fields, then folded: the text on its first
  // beat, the groove of its section and the track's own meter.
  registerSection({
    id: "bar.fields",
    host: "inspector",
    group: "bar",
    order: 20,
    title: () => m.inspectorBar(),
    plain: true,
    component: (p) => <BarFields app={p.app} />,
  });
  registerSection({
    id: "bar.text",
    host: "inspector",
    group: "bar",
    order: 25,
    title: () => m.barText(),
    folded: true,
    component: (p) => <BarTextFields app={p.app} />,
    value: BarTextValue,
  });
  registerSection({
    id: "bar.groove",
    host: "inspector",
    group: "bar",
    order: 30,
    title: () => m.inspectorGroove(),
    folded: true,
    component: (p) => <GrooveFields app={p.app} />,
    value: GrooveValue,
  });
  registerSection({
    id: "bar.meter",
    host: "inspector",
    group: "bar",
    order: 40,
    title: () => m.inspectorMeterTitle(),
    folded: true,
    component: (p) => <MeterSection app={p.app} />,
    value: MeterValue,
  });
}
