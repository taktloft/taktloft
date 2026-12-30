// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A channel fader like a mixing desk's: a long vertical slider whose travel follows a fader
// law (most of the length is spent between -20 and +10 dB, as on a console), with a printed
// scale. It is a `slider` for screen readers (value in decibels, as text "−6.0 dB"); the keys
// and the mouse are ours. Not an `<input type="range">`: WebKitGTK (the Linux app) doesn't
// handle a range made vertical with `writing-mode` (#319).

import { createSignal, For, onCleanup } from "solid-js";
import { dbText } from "../tracks";

import { VOLUME_MIN as MIN_DB, VOLUME_MAX as MAX_DB } from "../levels";
export { MIN_DB, MAX_DB };

/** Fader position (0 at the bottom, 1 at the top) against decibels. */
export const FADER_LAW: Array<[number, number]> = [
  [0, MIN_DB],
  [0.06, -60],
  [0.1, -50],
  [0.16, -40],
  [0.28, -30],
  [0.42, -20],
  [0.58, -10],
  [0.665, -5],
  [0.75, 0],
  [0.875, 5],
  [1, MAX_DB],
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

/** The printed scale: decibels, with the end stop shown as "-inf". */
const MARKS: Array<[number, string]> = [
  [MAX_DB, "+10"],
  [5, "+5"],
  [0, "0"],
  [-5, "−5"],
  [-10, "−10"],
  [-20, "−20"],
  [-30, "−30"],
  [-40, "−40"],
  [-60, "−60"],
  [MIN_DB, "−∞"],
];

export interface FaderProps {
  /** Decibels. */
  value: number;
  onChange: (db: number) => void;
  label: string;
  /** Escape: back to the score. */
  onLeave?: () => void;
  /** A right-click (or the context-menu key) on the fader. */
  onContextMenu?: (event: MouseEvent) => void;
  /** What an automation lane makes the fader show now (decibels); `value` is what the user
   *  sets (the trim). While the fader is held or being keyed, it shows `value`. */
  display?: number | null;
}

const round = (db: number) => (db <= MIN_DB ? MIN_DB : Math.round(db * 10) / 10);

export function Fader(props: FaderProps) {
  let thumb!: HTMLDivElement;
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
  const set = (db: number) => props.onChange(Math.max(MIN_DB, Math.min(MAX_DB, round(db))));

  function keydown(event: KeyboardEvent): void {
    if (event.key.startsWith("Arrow") || event.key.startsWith("Page") || event.key === "Home" || event.key === "End")
      hold(1500);
    const fine = event.shiftKey ? 0.1 : 0.5;
    switch (event.key) {
      case "ArrowUp":
      case "ArrowRight":
        set(props.value + fine);
        break;
      case "ArrowDown":
      case "ArrowLeft":
        set(props.value - fine);
        break;
      case "PageUp":
        set(props.value + 3);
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

  /** Pressing the thumb drags it; pressing the slot elsewhere moves the thumb there first.
   *  With Shift or Ctrl, the fader moves at a quarter of the speed from where it is. */
  function pointerdown(event: PointerEvent): void {
    if (event.button !== 0) return;
    event.preventDefault();
    const element = event.currentTarget as HTMLElement;
    element.focus();
    element.setPointerCapture(event.pointerId);
    hold();
    const rect = element.getBoundingClientRect();
    const cap = thumb.getBoundingClientRect().height;
    const travel = Math.max(1, rect.height - cap);
    /** The fader position whose thumb centre is at `y`. */
    const at = (y: number) => (rect.bottom - cap / 2 - y) / travel;
    const start = dbToPos(props.value);
    const fine = event.shiftKey || event.ctrlKey;
    let offset = 0;
    if (!fine) {
      offset = at(event.clientY) - start;
      if (Math.abs(offset * travel) > cap / 2 + 1) {
        offset = 0;
        set(posToDb(at(event.clientY)));
      }
    }
    const startY = event.clientY;
    const move = (e: PointerEvent) =>
      set(posToDb(fine ? start - (e.clientY - startY) / travel / 4 : at(e.clientY) - offset));
    const up = () => {
      hold(400);
      element.removeEventListener("pointermove", move);
      element.removeEventListener("pointerup", up);
      element.removeEventListener("pointercancel", up);
    };
    element.addEventListener("pointermove", move);
    element.addEventListener("pointerup", up);
    element.addEventListener("pointercancel", up);
  }

  return (
    <div class="fader" classList={{ automated: props.display != null }} style={{ "--unity": String(dbToPos(0)) }}>
      <div class="fader-scale" aria-hidden="true">
        <For each={MARKS}>
          {([db, text]) => (
            <span
              class="fader-mark"
              classList={{
                unity: db === 0,
                minor: db === -5 || db === -60,
                "compact-hide": [5, -5, -30, -60].includes(db),
                "short-hide": db === -10 || db === -40,
                "tiny-hide": db === MAX_DB || db === -20,
              }}
              style={{ "--p": String(dbToPos(db)) }}
            >
              {text}
            </span>
          )}
        </For>
      </div>
      <div
        class="fader-input"
        role="slider"
        tabindex="0"
        aria-orientation="vertical"
        aria-label={props.label}
        aria-valuemin={MIN_DB}
        aria-valuemax={MAX_DB}
        aria-valuenow={round(shown())}
        aria-valuetext={dbText(shown())}
        title={`${props.label}: ${dbText(shown())}`}
        style={{ "--p": String(dbToPos(shown())) }}
        onKeyDown={keydown}
        onPointerDown={pointerdown}
        onContextMenu={(event) => props.onContextMenu?.(event)}
        onDblClick={() => set(0)}
      >
        <div class="fader-slot" />
        <div ref={thumb} class="fader-thumb" aria-hidden="true">
          <div class="fader-grip" />
        </div>
      </div>
    </div>
  );
}
