// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A channel fader like a mixing desk's: a long vertical slider whose travel follows a fader
// law (most of the length is spent between -20 and +6 dB, as on a console), with a printed
// scale. It is a native `<input type="range">` underneath, so it keeps its role, its value
// and the screen reader's behaviour; the keys are ours (decibel steps, not position steps).

import { createMemo, createSignal, For, onCleanup } from "solid-js";
import { dbText } from "../tracks";

/** The mixer's limits, as in `player::mix`: -60 dB is "-infinity". */
export const MIN_DB = -60;
export const MAX_DB = 6;

/** Fader position (0 at the bottom, 1 at the top) against decibels. */
export const FADER_LAW: Array<[number, number]> = [
  [0, -60],
  [0.06, -50],
  [0.16, -40],
  [0.28, -30],
  [0.42, -20],
  [0.58, -10],
  [0.665, -5],
  [0.75, 0],
  [0.86, 3],
  [1, 6],
];

export function posToDb(pos: number): number {
  const p = Math.max(0, Math.min(1, pos));
  for (let i = 1; i < FADER_LAW.length; i++) {
    const [p1, d1] = FADER_LAW[i];
    if (p <= p1) {
      const [p0, d0] = FADER_LAW[i - 1];
      return d0 + ((p - p0) / (p1 - p0)) * (d1 - d0);
    }
  }
  return MAX_DB;
}

export function dbToPos(db: number): number {
  const d = Math.max(MIN_DB, Math.min(MAX_DB, db));
  for (let i = 1; i < FADER_LAW.length; i++) {
    const [p1, d1] = FADER_LAW[i];
    if (d <= d1) {
      const [p0, d0] = FADER_LAW[i - 1];
      return p0 + ((d - d0) / (d1 - d0)) * (p1 - p0);
    }
  }
  return 1;
}

/** The printed scale: decibels, with -60 shown as "-inf". */
const MARKS: Array<[number, string]> = [
  [6, "+6"],
  [3, "+3"],
  [0, "0"],
  [-10, "−10"],
  [-20, "−20"],
  [-30, "−30"],
  [-40, "−40"],
  [-60, "−∞"],
];

const THUMB = 14;

export interface FaderProps {
  /** Decibels. */
  value: number;
  onChange: (db: number) => void;
  label: string;
  /** Escape: back to the score. */
  onLeave?: () => void;
  /** What an automation lane makes the fader show now (decibels); `value` is what the user
   *  sets (the trim). While the fader is held or being keyed, it shows `value`. */
  display?: number | null;
}

const round = (db: number) => (db <= MIN_DB ? MIN_DB : Math.round(db * 10) / 10);

export function Fader(props: FaderProps) {
  let input!: HTMLInputElement;
  const [held, setHeld] = createSignal(false);
  let release: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(release));
  /** Held while dragged, or for a moment after a key. */
  function hold(until?: number): void {
    setHeld(true);
    clearTimeout(release);
    if (until) release = setTimeout(() => setHeld(false), until);
  }
  const shown = () => (props.display == null || held() ? props.value : props.display);
  const position = createMemo(() => Math.round(dbToPos(shown()) * 1000));
  const set = (db: number) => props.onChange(Math.max(MIN_DB, Math.min(MAX_DB, round(db))));

  function keydown(event: KeyboardEvent): void {
    if (event.key.startsWith("Arrow") || event.key.startsWith("Page") || event.key === "Home" || event.key === "End") hold(1500);
    const fine = event.shiftKey ? 0.1 : 0.5;
    switch (event.key) {
      case "ArrowUp":
      case "ArrowRight":
        set(props.value <= MIN_DB ? -50 : props.value + fine);
        break;
      case "ArrowDown":
      case "ArrowLeft":
        set(props.value - fine <= -59.9 ? MIN_DB : props.value - fine);
        break;
      case "PageUp":
        set(props.value <= MIN_DB ? -50 : props.value + 3);
        break;
      case "PageDown":
        set(props.value - 3);
        break;
      case "Home":
        set(MAX_DB);
        break;
      case "End":
        set(MIN_DB);
        break;
      case "Escape":
        props.onLeave?.();
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  /** Dragging with Shift or Ctrl moves the fader at a quarter of the speed. */
  function pointerdown(event: PointerEvent): void {
    hold();
    const letGo = () => {
      window.removeEventListener("pointerup", letGo);
      window.removeEventListener("pointercancel", letGo);
      hold(400);
    };
    window.addEventListener("pointerup", letGo);
    window.addEventListener("pointercancel", letGo);
    if (!event.shiftKey && !event.ctrlKey) return;
    event.preventDefault();
    input.focus();
    const rect = input.getBoundingClientRect();
    const travel = Math.max(1, rect.height - THUMB);
    const startY = event.clientY;
    const startPos = dbToPos(props.value);
    input.setPointerCapture(event.pointerId);
    const move = (e: PointerEvent) => set(posToDb(startPos - (e.clientY - startY) / travel / 4));
    const up = () => {
      input.removeEventListener("pointermove", move);
      input.removeEventListener("pointerup", up);
      input.removeEventListener("pointercancel", up);
    };
    input.addEventListener("pointermove", move);
    input.addEventListener("pointerup", up);
    input.addEventListener("pointercancel", up);
  }

  return (
    <div class="fader" classList={{ automated: props.display != null }}>
      <div class="fader-scale" aria-hidden="true">
        <For each={MARKS}>
          {([db, text]) => (
            <span class="fader-mark" style={{ "--p": String(dbToPos(db)) }}>
              {text}
            </span>
          )}
        </For>
      </div>
      <input
        ref={input}
        type="range"
        class="fader-input"
        min="0"
        max="1000"
        step="1"
        value={position()}
        aria-label={props.label}
        aria-valuetext={dbText(shown())}
        title={`${props.label}: ${dbText(shown())}`}
        onInput={(event) => {
          const pos = Number(event.currentTarget.value) / 1000;
          set(pos <= 0 ? MIN_DB : posToDb(pos));
        }}
        onKeyDown={keydown}
        onPointerDown={pointerdown}
        onDblClick={() => set(0)}
      />
    </div>
  );
}
