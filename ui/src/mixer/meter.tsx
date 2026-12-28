// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A level meter: one or two bars of segments, lined up with the fader's scale. Green up to
// -18 dBFS, yellow to -3, red above (the thresholds of the DL806 console in the vault). The
// shown level falls at 24 dB per second, the peak is held for 1.5 s, and each clip light stays
// on until it is clicked. Drawing runs only while something is above the floor, on the frames
// of the window the meter is in (a pop-out window has its own).
//
// The canvas gets its CSS width from the bars, and is drawn once when it appears (and when its
// height changes): a canvas that has not been drawn yet is 300 x 150 pixels, and with
// `width: auto` that made a silent track's meter about 160 px wide, so its fader row spilled
// over the neighbouring strips and covered their faders while the song played (issue #90).

import { Show, createEffect, createSignal, onCleanup, onMount } from "solid-js";
import { m } from "../i18n";
import { MIN_DB, dbToPos, posToDb } from "../widgets/fader";
import { FALL_DB_PER_SECOND } from "../widgets/falling";

const FLOOR = MIN_DB;
const HOLD_MS = 1500;
const BAR_WIDTH = 13;
// The two bar centres line up with the peak readouts and clip buttons.
const COLUMN_WIDTH = 27;
const SEGMENT = 3;

export interface MeterProps {
  /** Linear peaks since the last reading: one number, or left and right. */
  level: () => number | [number, number];
  rms: () => number | [number, number];
}

const toDb = (peak: number) => (peak > 0.000001 ? Math.max(FLOOR, 20 * Math.log10(peak)) : FLOOR);

function PeakReadout(props: { level: () => number; side: string }) {
  // Keep the actual highest sample over the last hold window, not a value
  // interpolated by the meter animation. Only falling peaks need queuing.
  const [clipped, setClipped] = createSignal(false);
  const [peakDb, setPeakDb] = createSignal(-Infinity);
  const recent: { value: number; until: number }[] = [];
  let expiry: ReturnType<typeof setTimeout> | undefined;
  function refreshPeak() {
    expiry = undefined;
    const now = performance.now();
    let first = recent[0];
    for (; first && first.until <= now; first = recent[0]) recent.shift();
    setPeakDb(first ? 20 * Math.log10(first.value) : -Infinity);
    if (first) expiry = setTimeout(refreshPeak, Math.ceil(first.until - now));
  }
  function recordPeak(value: number, now: number) {
    if (!(value > 0) || !Number.isFinite(value)) return;
    if (value >= 1) setClipped(true);
    while ((recent.at(-1)?.value ?? Infinity) <= value) recent.pop();
    recent.push({ value, until: now + HOLD_MS });
    if (recent.length === 1) {
      setPeakDb(20 * Math.log10(value));
      expiry ??= setTimeout(refreshPeak, HOLD_MS);
    }
  }
  const reading = () => {
    const db = peakDb();
    if (db === -Infinity) return "−∞";
    if (db < -99.9) return "<−99";
    if (db > 99.9) return ">99";
    return (db > 0 ? "+" : "") + db.toFixed(1).replace("-", "−");
  };
  createEffect(() => recordPeak(props.level(), performance.now()));
  onCleanup(() => clearTimeout(expiry));
  return (
    <div class="meter-channel">
      <span
        class="meter-peak"
        data-side={props.side}
        classList={{ hot: peakDb() >= 0, quiet: peakDb() === -Infinity }}
        title={`${props.side} Peak ${reading()} dBFS`}
        aria-label={`${props.side} Peak ${reading()} dBFS`}
      >
        {reading()}
      </span>
      <button
        type="button"
        class="clip-led"
        data-side={props.side}
        classList={{ on: clipped() }}
        aria-label={`${props.side} ${m.mixClip()}`.trim()}
        title={`${props.side} ${m.mixClip()}`.trim()}
        disabled={!clipped()}
        onClick={() => setClipped(false)}
      >
        {props.side}
      </button>
    </div>
  );
}

export function Meter(props: MeterProps) {
  let canvas!: HTMLCanvasElement;
  const channels = () => (Array.isArray(props.level()) ? 2 : 1);
  const cssWidth = () => channels() * COLUMN_WIDTH;
  /** Left and right, in dBFS: the energy, the falling peak and the held one (and since when). */
  const bars = [0, 1].map(() => ({ rms: FLOOR, shown: FLOOR, held: FLOOR, heldAt: 0 }));
  let previousCount = 0;
  let frame = 0;
  let last = 0;

  function draw(): void {
    const dpr = canvas.ownerDocument.defaultView?.devicePixelRatio ?? 1;
    const count = channels();
    const width = cssWidth();
    const height = canvas.clientHeight;
    if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(height * dpr)) {
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
    }
    const context = canvas.getContext("2d");
    if (!context || height <= 0) return;
    const style = getComputedStyle(canvas);
    const color = (name: string) => style.getPropertyValue(name).trim() || "#888";
    context.setTransform(dpr, 0, 0, dpr, 0, 0);
    context.clearRect(0, 0, width, height);
    const segments = Math.max(1, Math.floor(height / SEGMENT));
    for (const [c, { rms, shown, held }] of bars.slice(0, count).entries()) {
      const x = c * COLUMN_WIDTH + (COLUMN_WIDTH - BAR_WIDTH) / 2;
      context.fillStyle = color("--meter-well");
      context.fillRect(x - 2, 0, BAR_WIDTH + 4, height);
      const lit = dbToPos(rms);
      const peak = dbToPos(shown);
      const hold = dbToPos(held);
      for (let k = 0; k < segments; k++) {
        const pos = (k + 0.5) / segments;
        const db = posToDb(pos);
        const y = height - (k + 1) * SEGMENT;
        const marker = (value: number) => k === Math.min(segments - 1, Math.floor(value * segments));
        const on = pos <= lit;
        if (shown > FLOOR && marker(peak)) {
          context.fillStyle = color(shown >= 0 ? "--meter-red" : "--meter-marker");
        } else if (held > FLOOR && marker(hold)) {
          context.fillStyle = color(held >= 0 ? "--meter-red" : "--unity");
        } else if (!on) {
          context.fillStyle = color("--meter-off");
        } else {
          context.fillStyle = color(db > -3 ? "--meter-red" : db > -18 ? "--meter-yellow" : "--meter-green");
        }
        context.fillRect(x, y, BAR_WIDTH, SEGMENT - 1);
      }
    }
  }

  // One clock for everything: this window's `performance.now()`, not the frame's timestamp. A
  // meter in a pop-out window gets its frames from that window, whose clock started when it
  // opened; mixed with this one, the time since the last frame came out tens of seconds
  // negative, and the "fall" lifted every meter to the top and kept it there (issue #248).
  function tick(): void {
    const now = performance.now();
    frame = 0;
    const seconds = Math.min(0.1, Math.max(0, (now - last) / 1000));
    last = now;
    let active = false;
    const fallen = (db: number) => Math.max(FLOOR, db - FALL_DB_PER_SECOND * seconds);
    for (const bar of bars.slice(0, channels())) {
      bar.rms = fallen(bar.rms);
      bar.shown = fallen(bar.shown);
      if (now - bar.heldAt > HOLD_MS) bar.held = fallen(bar.held);
      if (bar.shown > FLOOR || bar.held > FLOOR) active = true;
    }
    draw();
    if (active) frame = canvas.ownerDocument.defaultView?.requestAnimationFrame(tick) ?? 0;
  }

  createEffect(() => {
    const level = props.level();
    const energy = props.rms();
    const values = Array.isArray(energy) ? energy : [energy];
    const peaks = Array.isArray(level) ? level : [level];
    const now = performance.now();
    if (peaks.length !== previousCount) {
      for (const bar of bars) Object.assign(bar, { rms: FLOOR, shown: FLOOR, held: FLOOR });
      previousCount = peaks.length;
    }
    for (const [c, bar] of bars.slice(0, peaks.length).entries()) {
      const db = toDb(peaks[c] ?? 0);
      bar.rms = Math.max(bar.rms, toDb(values[c] ?? 0));
      bar.shown = Math.max(bar.shown, db);
      if (db >= bar.held) Object.assign(bar, { held: db, heldAt: now });
    }
    if (!frame && bars.some((bar) => bar.shown > FLOOR)) {
      last = now;
      frame = canvas.ownerDocument.defaultView?.requestAnimationFrame(tick) ?? 0;
    }
  });
  onMount(() => {
    draw();
    // A taller or shorter panel: the segments are drawn again (silent meters too).
    const observer = new ResizeObserver(() => {
      if (!frame) draw();
    });
    observer.observe(canvas);
    const theme = new MutationObserver(() => {
      if (!frame) draw();
    });
    theme.observe(canvas.ownerDocument.documentElement, { attributes: true, attributeFilter: ["data-theme", "style"] });
    onCleanup(() => theme.disconnect());
    onCleanup(() => observer.disconnect());
  });
  onCleanup(() => {
    if (frame) canvas.ownerDocument.defaultView?.cancelAnimationFrame(frame);
  });

  return (
    <div
      class="meter"
      classList={{ stereo: channels() === 2 }}
      style={{ width: `${cssWidth()}px` }}
      role="group"
      aria-label={m.mixMeter()}
    >
      <div class="meter-readings">
        <Show when={channels() === 2} fallback={<PeakReadout side="" level={() => props.level() as number} />}>
          <PeakReadout side="L" level={() => (props.level() as [number, number])[0]} />
          <PeakReadout side="R" level={() => (props.level() as [number, number])[1]} />
        </Show>
      </div>
      <canvas ref={canvas} class="meter-canvas" title={m.mixRms()} />
    </div>
  );
}
