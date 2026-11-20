// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The transport's display, like a desk's time display: the bar (the one that plays, else the
// cursor's), and the tempo, time signature and key there. It reads the inspection of the
// cursor (inspector/edit-sections.tsx), so it costs nothing while typing.

import { Show } from "solid-js";
import type { AppStore } from "./app/store";
import { m } from "./i18n";
import { useInspection } from "./inspector/edit-sections";

const MAJOR = ["C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯"];
const MINOR = ["A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯", "G♯", "D♯", "A♯"];

/** "E minor" from the key signature's accidentals (−7 … 7) and mode. */
export function keyName(accidentals: number, minor: boolean): string {
  const at = Math.max(-7, Math.min(7, accidentals)) + 7;
  return minor ? m.keyMinor({ note: MINOR[at] }) : m.keyMajor({ note: MAJOR[at] });
}

export function Lcd(props: { app: AppStore }) {
  const inspection = useInspection(true);
  const bar = () => inspection()?.bar ?? null;
  const status = () => props.app.state.playback.status;
  const barNumber = () => {
    const s = status();
    if (s.state === "playing") return String(s.bar + 1);
    if (s.state === "countIn") return `${s.beat}/${s.beats}`;
    const b = bar();
    return b ? String(b.index + 1) : "–";
  };
  return (
    <div class="lcd num" role="group" aria-label={m.lcdLabel()} data-playing={String(status().state !== "stopped")}>
      <div class="lcd-bar">
        <small>{status().state === "countIn" ? m.lcdCountIn() : m.lcdBar()}</small>
        <b>{barNumber()}</b>
      </div>
      <div class="lcd-tempo">
        <small>{m.lcdTempo()}</small>
        <b>{bar()?.tempo ? Math.round(bar()!.tempo!.beatsPerMinute) : "–"}</b>
      </div>
      <div class="lcd-meter">
        <small>{m.lcdMeter()}</small>
        <b>{bar() ? `${bar()!.timeSignature[0]}/${bar()!.timeSignature[1]}` : "–"}</b>
      </div>
      <div class="lcd-key">
        <small>{m.lcdKey()}</small>
        <Show when={bar()} fallback={<b>–</b>}>
          {(b) => <b>{keyName(b().keySignature.accidentals, b().keySignature.minor)}</b>}
        </Show>
      </div>
    </div>
  );
}
