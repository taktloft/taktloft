// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The current value of an editing section, for the one line a strip shows it as (#726).

import type { AppStore } from "../../app/store";
import { m } from "../../i18n";
import { useInspection } from "./inspection";
import { letters } from "./tunings";

const onTrack = (app: AppStore) => app.state.selection.track ?? 0;

export function SongTitleValue(props: { app: AppStore }) {
  return <>{props.app.state.song.title}</>;
}

export function TrackNameValue(props: { app: AppStore }) {
  return <>{props.app.state.song.tracks[onTrack(props.app)]?.name || m.trackUnnamed({ number: onTrack(props.app) + 1 })}</>;
}

export function NotationValue() {
  const data = useInspection(true);
  const shown = () => {
    const notation = data()?.track?.notation;
    if (!notation) return "";
    const standard = notation.standard || !notation.tab;
    return [standard ? m.inspectorNotationStandard() : "", notation.tab ? m.inspectorNotationTab() : ""].filter(Boolean).join(" + ");
  };
  return <>{shown()}</>;
}

export function TuningValue() {
  const data = useInspection(true);
  return <>{letters(data()?.track?.staves[0]?.tuning ?? [])}</>;
}

export function GrooveValue() {
  const data = useInspection();
  return <>{data()?.bar ? (data()?.bar?.groove ? m.editValueOn() : m.editValueOff()) : ""}</>;
}

export function MeterValue() {
  const data = useInspection();
  return <>{data()?.meter ? (data()?.meter?.local ? m.editMeterOwn() : m.editMeterSong()) : ""}</>;
}
