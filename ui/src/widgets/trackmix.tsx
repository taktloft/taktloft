// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A track's little mixer: mute, solo, a volume slider, a pan knob and a level meter. The track
// overview has one in each row, the track names beside the score one under each name (#571):
// the same controls, the same clicks, the same settings as the mixer. A double-click on the
// slider sets 0 dB (on the knob: the centre); a right-click on either opens the window to type
// an exact value.

import "./trackmix.css";
import { createEffect, onCleanup } from "solid-js";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { dbText, panText } from "../tracks";
import { FallingLevel, FLOOR_DB } from "./falling";
import { Knob } from "./knob";
import { createMixEditor } from "./mixeditor";

const MIN_DB = -60;
const MAX_DB = 6;

/** The little level meter beside a track's volume: lit up to the level on −60…+6 dB, falling
 *  like the mixer's meters. */
function TrackMeter(props: { peak: () => number }) {
  let bar!: HTMLSpanElement;
  const level = new FallingLevel();
  let pending: { view: Window; frame: number } | undefined;
  const cancel = () => {
    pending?.view.cancelAnimationFrame(pending.frame);
    pending = undefined;
  };
  // This window's clock, not the frame's timestamp (issue #248).
  function show(): void {
    cancel();
    const db = level.at(performance.now());
    bar.style.setProperty("--level", `${Math.min(1, (db - FLOOR_DB) / (MAX_DB - FLOOR_DB)) * 100}%`);
    // The frames of the window the meter is in (a pop-out window has its own).
    const view = bar.ownerDocument.defaultView;
    if (db > FLOOR_DB && view) pending = { view, frame: view.requestAnimationFrame(show) };
  }
  createEffect(() => {
    level.feed(props.peak(), performance.now());
    show();
  });
  onCleanup(cancel);
  return <span ref={bar} class="track-meter" aria-hidden="true" />;
}

/** The controls of track `track`, as siblings: the parent lays them out (a flex row). */
export function TrackMix(props: { app: AppStore; track: number }) {
  const app = props.app;
  const mix = () => app.state.mixer.tracks[props.track];
  const name = () => app.state.song.tracks[props.track]?.name || m.trackUnnamed({ number: props.track + 1 });
  const volume = () => mix()?.volume ?? 0;
  const set = (change: Parameters<typeof app.actions.setMix>[1]) => app.actions.setMix(props.track, change);
  /** The window to type an exact volume or pan (a right-click on the slider or the knob). */
  const editor = createMixEditor({
    name,
    volume,
    pan: () => mix()?.pan ?? 0,
    onVolume: (volume) => set({ volume }),
    onPan: (pan) => set({ pan }),
    onLeave: app.actions.focusScore,
  });
  // A click on mute or solo leaves the keys where they were (the score): Space still plays.
  const keepFocus = (event: MouseEvent) => event.preventDefault();
  return (
    <>
      <button
        type="button"
        class="mix-toggle mute"
        aria-pressed={mix()?.mute ?? false}
        aria-label={m.mixMute()}
        title={m.mixMuteTooltip()}
        onMouseDown={keepFocus}
        onClick={() => set({ mute: !mix()?.mute })}
      >
        {m.mixMuteShort()}
      </button>
      <button
        type="button"
        class="mix-toggle solo"
        aria-pressed={mix()?.solo ?? false}
        aria-label={m.mixSolo()}
        title={m.mixSoloTooltip()}
        onMouseDown={keepFocus}
        onClick={() => set({ solo: !mix()?.solo })}
      >
        {m.mixSoloShort()}
      </button>
      <input
        type="range"
        class="track-volume"
        style={{ "--fill": `${((volume() - MIN_DB) / (MAX_DB - MIN_DB)) * 100}%` }}
        min={MIN_DB}
        max={MAX_DB}
        step={0.5}
        value={volume()}
        aria-label={m.mixFader()}
        aria-valuetext={dbText(volume())}
        title={`${m.mixFader()}: ${dbText(volume())} (${m.overviewVolumeReset()}; ${m.overviewEditValueTooltip()})`}
        onContextMenu={editor.open("volume")}
        onInput={(event) => set({ volume: Number(event.currentTarget.value) })}
        onDblClick={() => set({ volume: 0 })}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            app.actions.focusScore();
          }
        }}
      />
      <Knob
        value={mix()?.pan ?? 0}
        label={m.mixPanKnob()}
        valueText={panText(mix()?.pan ?? 0)}
        onChange={(pan) => set({ pan })}
        onLeave={app.actions.focusScore}
        onContextMenu={editor.open("pan")}
      />
      {editor.view()}
      <TrackMeter peak={() => app.state.meters?.tracks[props.track] ?? 0} />
    </>
  );
}
