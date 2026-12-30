// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A rotary knob (the pan control): drag up or down, or use the arrow keys. It is a `slider`
// for screen readers, with its value as text ("30 left").

import { createSignal, onCleanup } from "solid-js";
import { panText } from "../tracks";

export interface KnobProps {
  /** -1 (full left) to 1 (full right). */
  value: number;
  onChange: (value: number) => void;
  label: string;
  /** The value for people: "centre", "30 left". */
  valueText: string;
  onLeave?: () => void;
  /** A right-click (or the context-menu key) on the knob. */
  onContextMenu?: (event: MouseEvent) => void;
  /** What an automation lane makes the knob show now; `value` is what the user sets. While
   *  the knob is held or being keyed, it shows `value`. */
  display?: number | null;
  /** For a knob in decibels: how many the full turn to either side is. It then moves in tenths
   *  of a decibel, with the arrow keys by a half (Shift: a tenth) like a fader. */
  decibels?: number;
}

const SWEEP = 135; // degrees either side of the top

export function Knob(props: KnobProps) {
  const grid = () => (props.decibels ? props.decibels * 10 : 100);
  const clamp = (v: number) => Math.max(-1, Math.min(1, Math.round(v * grid()) / grid()));
  const [held, setHeld] = createSignal(false);
  let release: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(release));
  function hold(until?: number): void {
    setHeld(true);
    clearTimeout(release);
    if (until) release = setTimeout(() => setHeld(false), until);
  }
  const shown = () => (props.display == null || held() ? props.value : props.display);
  const text = () => (shown() === props.value ? props.valueText : panText(shown()));
  const angle = () => shown() * SWEEP;

  function point(deg: number, radius: number): [number, number] {
    const rad = ((deg - 90) * Math.PI) / 180;
    return [18 + radius * Math.cos(rad), 18 + radius * Math.sin(rad)];
  }
  /** The arc from the centre (top) to the value. */
  const arc = () => {
    const to = angle();
    if (Math.abs(to) < 0.5) return "";
    const [x0, y0] = point(0, 15);
    const [x1, y1] = point(to, 15);
    return `M${x0} ${y0} A15 15 0 0 ${to > 0 ? 1 : 0} ${x1} ${y1}`;
  };

  function keydown(event: KeyboardEvent): void {
    if (event.key.startsWith("Arrow") || event.key === "Home" || event.key === "End" || event.key === "Delete") hold(1500);
    const step = (event.shiftKey ? 1 : 5) / grid();
    switch (event.key) {
      case "ArrowUp":
      case "ArrowRight":
        props.onChange(clamp(props.value + step));
        break;
      case "ArrowDown":
      case "ArrowLeft":
        props.onChange(clamp(props.value - step));
        break;
      case "Home":
        props.onChange(-1);
        break;
      case "End":
        props.onChange(1);
        break;
      case "Delete":
        props.onChange(0);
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

  function pointerdown(event: PointerEvent): void {
    // Only the main button turns the knob (a right-click opens what `onContextMenu` shows).
    if (event.button !== 0) return;
    event.preventDefault();
    hold();
    const element = event.currentTarget as HTMLElement;
    element.focus();
    element.setPointerCapture(event.pointerId);
    const startY = event.clientY;
    const start = props.value;
    const move = (e: PointerEvent) => {
      // 200 px of travel for the whole range; Shift is ten times finer.
      const speed = e.shiftKey || e.ctrlKey ? 0.1 : 1;
      props.onChange(clamp(start + ((startY - e.clientY) / 100) * speed));
    };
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
    <div
      class="knob"
      classList={{ automated: props.display != null }}
      role="slider"
      tabindex="0"
      aria-label={props.label}
      aria-valuemin="-100"
      aria-valuemax="100"
      aria-valuenow={Math.round(shown() * 100)}
      aria-valuetext={text()}
      title={`${props.label}: ${text()}`}
      onKeyDown={keydown}
      onPointerDown={pointerdown}
      onContextMenu={(event) => props.onContextMenu?.(event)}
      onDblClick={() => props.onChange(0)}
    >
      <svg viewBox="0 0 36 36" aria-hidden="true">
        <circle class="knob-track" cx="18" cy="18" r="15" />
        <path class="knob-arc" d={arc()} />
        <circle class="knob-body" cx="18" cy="18" r="11" />
        <line
          class="knob-pointer"
          x1="18"
          y1="18"
          x2="18"
          y2="9"
          transform={`rotate(${angle()} 18 18)`}
        />
      </svg>
    </div>
  );
}
