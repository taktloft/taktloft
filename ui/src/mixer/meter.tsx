// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A level meter: one or two bars of segments, lined up with the fader's scale. Green up to
// -18 dBFS, yellow to -3, red above (the thresholds of the DL806 console in the vault). The
// shown level falls at 24 dB per second, the peak is held for 1.5 s, and the clip light stays
// on until it is clicked. Drawing runs only while something is above the floor, on the frames
// of the window the meter is in (a pop-out window has its own).
//
// The canvas gets its CSS width from the bars, and is drawn once when it appears (and when its
// height changes): a canvas that has not been drawn yet is 300 x 150 pixels, and with
// `width: auto` that made a silent track's meter about 160 px wide, so its fader row spilled
// over the neighbouring strips and covered their faders while the song played (issue #90).

import { createEffect, createSignal, onCleanup, onMount } from "solid-js";
import { m } from "../i18n";
import { dbToPos, posToDb } from "../widgets/fader";

const FLOOR = -60;
const FALL_DB_PER_SECOND = 24;
const HOLD_MS = 1500;
const BAR_WIDTH = 6;
const GAP = 2;
const SEGMENT = 3;

export interface MeterProps {
  /** Linear peaks since the last reading: one number, or left and right. */
  level: () => number | [number, number];
}

const toDb = (peak: number) => (peak > 0.000001 ? Math.max(FLOOR, 20 * Math.log10(peak)) : FLOOR);

export function Meter(props: MeterProps) {
  let canvas!: HTMLCanvasElement;
  const [clipped, setClipped] = createSignal(false);
  const channels = () => (Array.isArray(props.level()) ? 2 : 1);
  const cssWidth = () => channels() * BAR_WIDTH + (channels() - 1) * GAP;
  const shown = [FLOOR, FLOOR];
  const held = [FLOOR, FLOOR];
  const heldAt = [0, 0];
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
    for (let c = 0; c < count; c++) {
      const x = c * (BAR_WIDTH + GAP);
      const lit = dbToPos(shown[c]);
      const hold = dbToPos(held[c]);
      for (let k = 0; k < segments; k++) {
        const pos = (k + 0.5) / segments;
        const db = posToDb(pos);
        const y = height - (k + 1) * SEGMENT;
        const on = pos <= lit || (held[c] > FLOOR && Math.abs(pos - hold) < 0.5 / segments + 0.001);
        if (!on) {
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
    for (let c = 0; c < channels(); c++) {
      shown[c] = Math.max(FLOOR, shown[c] - FALL_DB_PER_SECOND * seconds);
      if (now - heldAt[c] > HOLD_MS) held[c] = Math.max(FLOOR, held[c] - FALL_DB_PER_SECOND * seconds);
      if (shown[c] > FLOOR || held[c] > FLOOR) active = true;
    }
    draw();
    if (active) frame = canvas.ownerDocument.defaultView?.requestAnimationFrame(tick) ?? 0;
  }

  createEffect(() => {
    const level = props.level();
    const peaks = Array.isArray(level) ? level : [level];
    const now = performance.now();
    peaks.forEach((peak, c) => {
      const db = toDb(peak);
      if (db > shown[c]) shown[c] = db;
      if (db >= held[c]) {
        held[c] = db;
        heldAt[c] = now;
      }
      if (peak >= 1) setClipped(true);
    });
    if (!frame && (shown[0] > FLOOR || shown[1] > FLOOR)) {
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
    onCleanup(() => observer.disconnect());
  });
  onCleanup(() => {
    if (frame) canvas.ownerDocument.defaultView?.cancelAnimationFrame(frame);
  });

  return (
    <div class="meter" role="img" aria-label={m.mixMeter()}>
      <button
        type="button"
        class="clip-led"
        classList={{ on: clipped() }}
        aria-label={m.mixClip()}
        title={m.mixClip()}
        disabled={!clipped()}
        onClick={() => setClipped(false)}
      />
      <canvas ref={canvas} class="meter-canvas" style={{ width: `${cssWidth()}px` }} />
    </div>
  );
}
