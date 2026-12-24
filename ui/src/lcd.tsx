// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The transport's display, like a desk's time display: the bar (the one that plays, else the
// cursor's), the time in the song and how long the song plays (#645), and the tempo, time
// signature and key there. It reads the inspection of the cursor (widgets/edit-sections.tsx),
// so it costs nothing while typing.

import { createMemo, Show } from "solid-js";
import type { AppStore } from "./app/store";
import { m } from "./i18n";
import { useInspection } from "./widgets/edit-sections";
import { barNumber } from "./barnumbers";

const MAJOR = ["C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯"];
const MINOR = ["A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯", "G♯", "D♯", "A♯"];

/** "E minor" from the key signature's accidentals (−7 … 7) and mode. */
export function keyName(accidentals: number, minor: boolean): string {
  const at = Math.max(-7, Math.min(7, accidentals)) + 7;
  return minor ? m.keyMinor({ note: MINOR[at] }) : m.keyMajor({ note: MAJOR[at] });
}

/** "1:09", or "1:02:03" from one hour: whole seconds, rounded down for a position (so it never
 * reads past the end) and to the nearest second for a length. */
export function clock(seconds: number, how: "floor" | "round" = "floor"): string {
  const whole = Math.max(0, how === "round" ? Math.round(seconds) : Math.floor(seconds));
  const h = Math.floor(whole / 3600);
  const rest = whole % 3600;
  const ss = String(rest % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(Math.floor(rest / 60)).padStart(2, "0")}:${ss}` : `${Math.floor(rest / 60)}:${ss}`;
}

export function Lcd(props: { app: AppStore }) {
  const inspection = useInspection(true);
  const bar = () => inspection()?.bar ?? null;
  const status = () => props.app.state.playback.status;
  const shownBar = () => {
    const s = status();
    if (s.state === "playing") return String(barNumber(s.bar));
    if (s.state === "countIn") return `${s.beat}/${s.beats}`;
    const b = bar();
    return b ? String(barNumber(b.index)) : "–";
  };
  // Where in the song: the playhead while it plays, else the cursor's beat (the song's own time,
  // not the clock time: the speed does not change it).
  const total = () => inspection()?.timing.songSeconds ?? null;
  const here = () => {
    const s = status();
    return s.state === "playing" ? s.seconds : (inspection()?.timing.cursorSeconds ?? null);
  };
  const elapsed = createMemo(() => {
    const t = total();
    const h = here();
    if (h === null) return "–";
    return clock(t === null ? h : Math.min(h, Math.max(0, Math.round(t))));
  });
  const length = createMemo(() => {
    const t = total();
    return t === null ? "–" : clock(t, "round");
  });
  return (
    <div class="lcd num" role="group" aria-label={m.lcdLabel()} data-playing={String(status().state !== "stopped")}>
      <div class="lcd-bar">
        <small>{status().state === "countIn" ? m.lcdCountIn() : m.lcdBar()}</small>
        <b>{shownBar()}</b>
      </div>
      <div class="lcd-time" title={m.lcdTimeHint()}>
        <small>{m.lcdTime()}</small>
        <b>
          {elapsed()}
          <span class="lcd-of"> / {length()}</span>
        </b>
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
