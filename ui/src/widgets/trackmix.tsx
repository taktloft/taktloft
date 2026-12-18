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
import { SoloButton } from "./solo";
import { m } from "../i18n";
import { dbText, panText } from "../tracks";
import { FallingLevel, FLOOR_DB } from "./falling";
import { panValueText } from "./valueparse";
import { dbToPos, posToDb } from "./fader";
import { Knob } from "./knob";
import { createMixEditor } from "./mixeditor";

import { VOLUME_MIN as MIN_DB, VOLUME_MAX as MAX_DB } from "../levels";

/** The small level meter beside a track's volume, on −60…+10 dB: lit up to the RMS level, with
 *  a mark at the peak, both falling like the mixer's meters. */
export function TrackMeter(props: { app: AppStore; track: number }) {
  let bar!: HTMLSpanElement;
  const rms = new FallingLevel();
  const peak = new FallingLevel();
  let pending: { view: Window; frame: number } | undefined;
  const cancel = () => {
    pending?.view.cancelAnimationFrame(pending.frame);
    pending = undefined;
  };
  const percent = (db: number) => `${Math.min(1, (db - FLOOR_DB) / (MAX_DB - FLOOR_DB)) * 100}%`;
  // This window's clock, not the frame's timestamp (issue #248).
  function show(): void {
    cancel();
    const now = performance.now();
    const db = peak.at(now);
    bar.style.setProperty("--level", percent(rms.at(now)));
    bar.style.setProperty("--peak", percent(db));
    // The frames of the window the meter is in (a pop-out window has its own).
    const view = bar.ownerDocument.defaultView;
    if (db > FLOOR_DB && view) pending = { view, frame: view.requestAnimationFrame(show) };
  }
  const loudest = (levels?: [number, number]) => (levels ? Math.max(...levels) : 0);
  createEffect(() => {
    const now = performance.now();
    rms.feed(loudest(props.app.state.meters?.rms?.[props.track]), now);
    peak.feed(loudest(props.app.state.meters?.tracks[props.track]), now);
    show();
  });
  onCleanup(cancel);
  return <span ref={bar} class="track-meter" aria-hidden="true" />;
}

/** The controls of track `track`, as siblings: the parent lays them out (a flex row). */
export function TrackMix(props: {
  followed?: import("./automated").Followed;
  app: AppStore;
  track: number;
  header?: boolean;
}) {
  const app = props.app;
  const mix = () => app.state.mixer.tracks[props.track];
  const name = () => app.state.song.tracks[props.track]?.name || m.trackUnnamed({ number: props.track + 1 });
  const volume = () => props.followed?.volume(props.track, mix()?.volume ?? 0) ?? mix()?.volume ?? 0;
  const pan = () => props.followed?.pan(props.track) ?? mix()?.pan ?? 0;
  const position = (db: number) => (props.header ? dbToPos(db) : (db - MIN_DB) / (MAX_DB - MIN_DB));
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
      <SoloButton app={app} id={props.track} keepFocus />
      <div class="track-slider">
        <input
          type="range"
          class="track-volume"
          style={{ "--fill": `${position(volume()) * 100}%` }}
          min={props.header ? 0 : MIN_DB}
          max={props.header ? 1000 : MAX_DB}
          step={props.header ? 1 : 0.5}
          value={props.header ? Math.round(position(volume()) * 1000) : volume()}
          aria-valuemin={MIN_DB}
          aria-valuemax={MAX_DB}
          aria-valuenow={volume()}
          aria-label={m.mixFader()}
          aria-valuetext={dbText(volume())}
          title={`${m.mixFader()}: ${dbText(volume())} (${m.overviewVolumeReset()}; ${m.overviewEditValueTooltip()})`}
          onContextMenu={editor.open("volume")}
          onInput={(event) => {
            const v = event.currentTarget.valueAsNumber;
            set({ volume: props.header ? Math.round(posToDb(v / 1000) * 10) / 10 : v });
          }}
          onDblClick={() => set({ volume: 0 })}
          onKeyDown={(event) => {
            if (props.header) {
              const v = volume();
              const keys: Record<string, number> = {
                ArrowRight: v + 0.5,
                ArrowUp: v + 0.5,
                ArrowLeft: v - 0.5,
                ArrowDown: v - 0.5,
                PageUp: v + 3,
                PageDown: v - 3,
                Home: MIN_DB,
                End: MAX_DB,
              };
              if (Object.hasOwn(keys, event.key)) {
                event.preventDefault();
                event.stopPropagation();
                set({ volume: keys[event.key] });
                return;
              }
            }
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              app.actions.focusScore();
            }
          }}
        />
        <div class="track-ticks" aria-hidden="true">
          <span>−∞</span>
          <span style={{ left: `${position(0) * 100}%` }}>0</span>
          <span>+10</span>
        </div>
      </div>
      <div class="track-pan">
        <Knob
          value={pan()}
          label={m.mixPanKnob()}
          valueText={panText(pan())}
          onChange={(pan) => set({ pan })}
          onLeave={app.actions.focusScore}
          onContextMenu={editor.open("pan")}
        />
        <span>{panValueText(pan())}</span>
      </div>
      {editor.view()}
      {!props.header && <TrackMeter app={app} track={props.track} />}
    </>
  );
}
