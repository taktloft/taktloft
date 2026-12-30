// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A level meter: one or two thin bars, lined up with the fader's scale: the energy (RMS) as the
// bar, green up to -18 dBFS, yellow to -3, red above (the thresholds of the DL806 console in the
// vault), and lines at the peak and at the peak held for 1.5 s. The shown level falls at 24 dB
// per second. Above the bars the highest sample as a number and a clip light per side, which
// stay on until a click. Drawing runs only while something is above the floor, on the frames of
// the window the meter is in (a pop-out window has its own).
//
// The canvas gets its CSS width from the bars, and is drawn once when it appears (and when its
// height changes): a canvas that has not been drawn yet is 300 x 150 pixels, and with
// `width: auto` that made a silent track's meter about 160 px wide, so its fader row spilled
// over the neighbouring strips and covered their faders while the song played (issue #90).

import { For, createEffect, createSignal, onCleanup, onMount } from "solid-js";
import { m } from "../i18n";
import { dbToPos, MAX_DB, MIN_DB } from "../widgets/fader";
import { FALL_DB_PER_SECOND } from "../widgets/falling";

const FLOOR = MIN_DB;
const HOLD_MS = 1500;
const BAR_WIDTH = 8;
/** The bars are lit in segments of this height with a dark line between two, as on a desk. */
const SEGMENT = 4;
const GAP = 2;

/** The bar's colours from the bottom, each up to this level. */
const ZONES: Array<[number, string]> = [
  [-18, "--meter-green"],
  [-3, "--meter-yellow"],
  [MAX_DB, "--meter-red"],
];

export interface MeterProps {
  /** Linear peaks since the last reading: one number, or left and right. */
  level: () => number | [number, number];
  rms: () => number | [number, number];
}

const toDb = (peak: number) => (peak > 0.000001 ? Math.max(FLOOR, 20 * Math.log10(peak)) : FLOOR);

/** The highest sample of one side in the last 1.5 s, in dBFS. */
function createPeak() {
  // Keep the actual highest sample over the last hold window, not a value
  // interpolated by the meter animation. Only falling peaks need queuing.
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
    while ((recent.at(-1)?.value ?? Infinity) <= value) recent.pop();
    recent.push({ value, until: now + HOLD_MS });
    if (recent.length === 1) {
      setPeakDb(20 * Math.log10(value));
      expiry ??= setTimeout(refreshPeak, HOLD_MS);
    }
  }
  onCleanup(() => clearTimeout(expiry));
  return { peakDb, recordPeak };
}

function reading(db: number): string {
  if (db === -Infinity) return "−∞";
  if (db < -99.9) return "<−99";
  if (db > 99.9) return ">99";
  return (db > 0 ? "+" : "") + db.toFixed(1).replace("-", "−");
}

/** The louder side's peak as a number (its tooltip has both sides), and the clip lights. */
function PeakReadout(props: { level: () => number | [number, number] }) {
  const [clipped, setClipped] = createSignal([false, false]);
  const left = createPeak();
  const right = createPeak();
  const peakDb = () => Math.max(left.peakDb(), right.peakDb());
  const sides = () => {
    const level = props.level();
    return Array.isArray(level) ? level : [level];
  };
  createEffect(() => {
    const levels = sides();
    const now = performance.now();
    left.recordPeak(levels[0] ?? 0, now);
    right.recordPeak(levels[1] ?? 0, now);
    const over = [0, 1].map((side) => (levels[side] ?? 0) >= 1);
    if (over.some(Boolean)) setClipped((was) => was.map((on, side) => on || !!over[side]));
  });
  const name = () =>
    sides().length === 2
      ? m.mixPeakSides({ left: reading(left.peakDb()), right: reading(right.peakDb()) })
      : m.mixPeak({ level: reading(peakDb()) });
  return (
    <>
      <span
        class="meter-peak"
        classList={{ hot: peakDb() >= 0, quiet: peakDb() === -Infinity }}
        title={name()}
        aria-label={name()}
      >
        {reading(peakDb())}
      </span>
      <button
        type="button"
        class="clip-led"
        classList={{ on: clipped().some(Boolean) }}
        aria-label={m.mixClip()}
        title={m.mixClip()}
        disabled={!clipped().some(Boolean)}
        onClick={() => setClipped([false, false])}
      >
        <For each={sides()}>{(_, side) => <i classList={{ on: clipped()[side()] }} />}</For>
      </button>
    </>
  );
}

export function Meter(props: MeterProps) {
  let canvas!: HTMLCanvasElement;
  const channels = () => (Array.isArray(props.level()) ? 2 : 1);
  const cssWidth = () => channels() * (BAR_WIDTH + GAP) - GAP;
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
    const y = (db: number) => height * (1 - dbToPos(db));
    for (const [c, { rms, shown, held }] of bars.slice(0, count).entries()) {
      const x = c * (BAR_WIDTH + GAP);
      context.fillStyle = color("--meter-well");
      context.fillRect(x, 0, BAR_WIDTH, height);
      let from = height;
      for (const [top, name] of ZONES) {
        const to = Math.max(y(top), y(rms));
        if (from > to) {
          context.fillStyle = color(name);
          context.fillRect(x, to, BAR_WIDTH, from - to);
        }
        from = Math.min(from, y(top));
      }
      context.fillStyle = color("--meter-well");
      for (let line = height - SEGMENT; line > y(rms); line -= SEGMENT) context.fillRect(x, line, BAR_WIDTH, 1);
      for (const db of [held, shown]) {
        if (db <= FLOOR) continue;
        context.fillStyle = color(db >= 0 ? "--meter-red" : "--meter-marker");
        context.fillRect(x, Math.min(height - 1.5, Math.max(0, y(db) - 0.75)), BAR_WIDTH, 1.5);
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
      <PeakReadout level={props.level} />
      <canvas ref={canvas} class="meter-canvas" title={m.mixRms()} />
    </div>
  );
}
