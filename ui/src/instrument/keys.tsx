// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The keyboard, for tracks without strings and as the other view of a guitar.

import { createMemo, createSignal, For, onMount, Show } from "solid-js";
import { m } from "../i18n";
import { BLACK_HALF, BLACK_HEIGHT, isBlack, keyAt, keyRange, noteName, placeOnStrings, roomFor, type Shown, whitesBelow } from "./model";
import { pointIn, type Size, Spot, useReveal } from "./parts";
import type { InstrumentState } from "./state";

/** The narrowest white key; below it the keyboard scrolls. */
const KEY_WIDTH = 18;
/** The lowest keyboard; below it, too. */
const KEY_HEIGHT = 60;

export function Keys(props: { state: InstrumentState; size: Size }) {
  const { state } = props;
  const range = createMemo<[number, number]>(
    () => {
      const data = state.data();
      return data ? keyRange(data, data.beats.flatMap((b) => b.notes.map((n) => n.midi))) : [21, 108];
    },
    [21, 108],
    { equals: (a, b) => a[0] === b[0] && a[1] === b[1] },
  );
  const keys = createMemo(() => Array.from({ length: range()[1] - range()[0] + 1 }, (_, i) => range()[0] + i));
  const whites = createMemo(() => keys().filter((k) => !isBlack(k)));
  const blacks = createMemo(() => keys().filter(isBlack));
  const room = createMemo(() => roomFor(props.size, { width: whites().length * KEY_WIDTH, height: KEY_HEIGHT }));
  const white = () => Math.max(room().width / whites().length, KEY_WIDTH);
  const width = () => white() * whites().length;
  const height = () => Math.max(KEY_HEIGHT, Math.min(170, room().height));
  /** The middle of a key. */
  const x = (midi: number) => (whitesBelow(range()[0], midi) + (isBlack(midi) ? 0 : 0.5)) * white();

  // The cursor's own note before another voice's on the same key.
  const byKey = createMemo(() => {
    const map = new Map<number, Shown>();
    for (const s of state.shown()) if (s.own || !map.has(s.note.midi)) map.set(s.note.midi, s);
    return map;
  });
  const kindOf = (midi: number) => {
    const s = byKey().get(midi);
    return s ? (s.own ? "own" : "other") : undefined;
  };

  const [hover, setHover] = createSignal<number | null>(null);
  const place = (event: MouseEvent) => {
    const at = pointIn(event, { width: width(), height: height() });
    return keyAt(range(), white(), height(), at.x, at.y);
  };
  function click(event: MouseEvent): void {
    const midi = place(event);
    if (midi === null || !state.canEnter()) return;
    const there = byKey().get(midi);
    const data = state.data();
    if (there && !there.beat.repeated) {
      void state.remove(there);
    } else if (data?.kind === "fretted") {
      const taken = new Set(state.shown().flatMap((s) => (s.own && s.note.string !== null ? [s.note.string] : [])));
      const at = placeOnStrings(midi, data.tuning, data.capo, taken);
      if (at) void state.enter(at.fret, at.string);
      else state.say(m.problemNoString());
    } else {
      void state.enter(midi);
    }
    state.backToScore();
  }

  let svg!: SVGSVGElement;
  useReveal(
    () => svg,
    () => [...byKey().keys()].map((midi) => x(midi) / width()),
  );
  // Without a note in view: the middle of the keyboard, not its lowest end.
  onMount(() => {
    const box = svg.parentElement;
    if (box && byKey().size === 0) box.scrollLeft = (box.scrollWidth - box.clientWidth) / 2;
  });

  const nameSize = () => Math.min(12, white() * 0.5);
  return (
    <svg
      ref={svg}
      class="instrument-keys"
      role="img"
      aria-label={props.size.label}
      width={width()}
      height={height()}
      viewBox={`0 0 ${width()} ${height()}`}
      data-enter={state.canEnter()}
      onPointerMove={(e) => e.pointerType === "mouse" && setHover(place(e))}
      onPointerLeave={() => setHover(null)}
      onClick={click}
    >
      <For each={whites()}>
        {(midi) => (
          <>
            <rect class="white" data-midi={midi} data-kind={kindOf(midi)} x={x(midi) - white() / 2 + 0.5} y="1" width={white() - 1} height={height() - 2} rx="3" />
            <Show when={midi % 12 === 0 || kindOf(midi)}>
              <text class="key-name" data-kind={kindOf(midi)} x={x(midi)} y={height() - 9} style={{ "font-size": `${nameSize()}px` }}>
                {noteName(midi, state.key())}
                {midi % 12 === 0 ? midi / 12 - 1 : ""}
              </text>
            </Show>
          </>
        )}
      </For>
      <For each={blacks()}>
        {(midi) => (
          <>
            <rect class="black" data-midi={midi} data-kind={kindOf(midi)} x={x(midi) - white() * BLACK_HALF} y="1" width={white() * BLACK_HALF * 2} height={height() * BLACK_HEIGHT} rx="2" />
            <Show when={kindOf(midi)}>
              <text class="key-name" data-kind={kindOf(midi)} x={x(midi)} y={height() * BLACK_HEIGHT - 7} style={{ "font-size": `${Math.min(10, white() * 0.42)}px` }}>
                {noteName(midi, state.key())}
              </text>
            </Show>
          </>
        )}
      </For>
      <Show when={state.canEnter() && hover() !== null && !byKey().has(hover() ?? -1) ? hover() : null}>
        {(midi) => <Spot x={x(midi())} y={height() * (isBlack(midi()) ? 0.48 : 0.78)} r={Math.min(11, white() * 0.48)} text={noteName(midi(), state.key())} kind="hover" />}
      </Show>
    </svg>
  );
}
