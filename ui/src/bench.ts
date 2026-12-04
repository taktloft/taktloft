// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The keystroke benchmark (plan §5.1), the IPC benchmark and the keyboard test (ADR 0004),
// which the desktop app starts with --bench-keys, --bench-ipc and --keyboard-test.

import { resolve } from "./input";
import { nextFrame } from "./latency";
import type { Transport } from "./bridge/transport";
import type { ScoreView } from "./view";

/**
 * Types `count` fret numbers into the notes in view, one after another, as key events that go
 * through the same handler as real keys, and waits for each to be on screen.
 */
export async function benchKeys(view: ScoreView, transport: Transport, count: number) {
  const targets = view.beatsWithNotes();
  if (targets.length === 0) throw new Error("no notes in view");
  view.latency.clear();
  for (let k = 0; k < count; k++) {
    const target = targets[k % targets.length];
    view.setCursor(view.cursorOn(view.columns.get(target.column)!, target.beat, target.note.string));
    const digit = (target.note.fret + 1 + (k % 9)) % 10;
    window.dispatchEvent(new KeyboardEvent("keydown", { key: String(digit), code: `Digit${digit}` }));
    await view.enqueue(() => null, 0);
    await nextFrame();
  }
  return {
    keys: count,
    transport: transport.name,
    renderer: view.renderer.info,
    userAgent: navigator.userAgent,
    devicePixelRatio: window.devicePixelRatio,
    canvas: [view.canvas.width, view.canvas.height],
    frame: view.latency.stats("frame"),
    drawn: view.latency.stats("drawn"),
    response: view.latency.stats("response"),
    draw: view.latency.stats("draw"),
    engineMicros: view.latency.stats("engine"),
  };
}

/** Round trips through the transport for messages of different sizes (columns 0..n). */
export async function benchIpc(transport: Transport, rounds = 200) {
  const result: Record<string, { bytes: number; p50: number; p90: number; p99: number }> = {};
  for (const count of [0, 1, 4, 16]) {
    const times: number[] = [];
    let bytes = 0;
    for (let k = 0; k < rounds; k++) {
      const started = performance.now();
      bytes = (await transport.columns(0, count)).byteLength;
      times.push(performance.now() - started);
    }
    times.sort((a, b) => a - b);
    const at = (q: number) => times[Math.min(times.length - 1, Math.floor(q * times.length))];
    result[`columns ${count}`] = { bytes, p50: at(0.5), p90: at(0.9), p99: at(0.99) };
  }
  return result;
}

/**
 * Keyboard test with real keys (ADR 0004): the cursor goes to the first note of a fretted
 * staff, and every key event is reported with what the layout made of it and the fret
 * afterwards. Run the desktop app with --keyboard-test and press keys on the keyboard to test.
 */
export function startKeyboardTest(view: ScoreView, transport: Transport): void {
  const first = view.beatsWithNotes()[0];
  if (!first) return;
  view.setCursor(view.cursorOn(view.columns.get(first.column)!, first.beat, first.note.string));
  view.requestDraw();
  const fret = () => {
    const found = view.cursorBeat();
    if (!found || !view.cursor) return null;
    for (let k = 0; k < found.beat.noteCount; k++) {
      const note = found.column.notes[found.beat.firstNote + k];
      if (note.string === view.cursor.string) return note.fret;
    }
    return null;
  };
  void transport.report("keyboard-ready", { fret: fret(), zoom: view.zoom });
  window.addEventListener("keydown", (event) => {
    const action = resolve(event);
    const record = {
      key: event.key,
      code: event.code,
      ctrl: event.ctrlKey,
      alt: event.altKey,
      shift: event.shiftKey,
      altGraph: event.getModifierState("AltGraph"),
      action: action?.kind ?? null,
    };
    void view.enqueue(() => null, 0).then(() => transport.report("key", { ...record, fret: fret(), zoom: view.zoom }));
  });
}
