// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The fretboard: all frets of the staff's strings, the lowest string at the bottom as in the tab.

import { createMemo, createSignal, For, Index, Show } from "solid-js";
import { fretX, FRETS, neckFret, neckPlace, type NeckShape, noteName, OPEN, roomFor, stringGap, stringY, wireX } from "./model";
import { pointIn, type Size, Spot, useReveal } from "./parts";
import type { InstrumentState } from "./state";

const SINGLE_DOTS = [3, 5, 7, 9, 15, 17, 19, 21, 27, 29];
const DOUBLE_DOTS = [12, 24];
/** The average width of a fret, below which the neck scrolls instead of getting narrower. */
const FRET_WIDTH = 36;

export function Neck(props: { state: InstrumentState; size: Size; left: boolean; numbers: boolean }) {
  const { state } = props;
  const tuning = createMemo(() => state.data()?.tuning ?? [], [], { equals: (a, b) => a.join() === b.join() });
  const capo = createMemo(() => state.data()?.capo ?? 0);
  // 24, or up to the highest note there is.
  const frets = createMemo(() => {
    const used = (state.data()?.beats ?? []).flatMap((b) => b.notes).map((n) => neckFret({ capo: capo() }, n.fret ?? 0));
    return used.reduce((a, b) => Math.max(a, b), FRETS);
  });
  const neck = createMemo<NeckShape>(() => {
    const least = { width: frets() * FRET_WIDTH, height: 42 + (tuning().length - 1) * 10 };
    const room = roomFor(props.size, least);
    return {
      width: Math.max(room.width, least.width),
      height: Math.max(Math.min(room.height, 200), least.height),
      strings: tuning().length,
      frets: frets(),
      capo: capo(),
      left: props.left,
    };
  });
  const spotAt = (string: number, fret: number) => {
    const n = neck();
    const x = fretX(n, neckFret(n, fret));
    // An open string sounds from the capo, but is shown beside the nut like the tab's 0.
    return { x: fret === 0 ? fretX(n, 0) : x, y: stringY(n, string) };
  };
  const radius = () => {
    const n = neck();
    return Math.min(11, stringGap(n) * 0.47, Math.abs(wireX(n, n.frets) - wireX(n, n.frets - 1)) / 2);
  };
  const label = (string: number, fret: number) => (props.numbers ? String(fret) : noteName((tuning()[string] ?? 0) + capo() + fret, state.key()));

  const placed = createMemo(() => state.shown().filter((s) => s.note.string !== null && s.note.string < tuning().length));
  const find = (at: { string: number; fret: number } | null) => placed().find((s) => s.note.string === at?.string && s.note.fret === at?.fret);

  const [hover, setHover] = createSignal<{ string: number; fret: number } | null>(null, { equals: (a, b) => a?.string === b?.string && a?.fret === b?.fret });
  const place = (event: MouseEvent) => {
    const { x, y } = pointIn(event, neck());
    return neckPlace(neck(), x, y);
  };
  function click(event: MouseEvent): void {
    const at = place(event);
    if (!at || !state.canEnter()) return;
    const there = find(at);
    // What a simile sign repeats isn't written here: the click writes it.
    void (there && !there.beat.repeated ? state.remove(there) : state.enter(at.fret, at.string));
    state.backToScore();
  }

  let svg!: SVGSVGElement;
  useReveal(
    () => svg,
    () => placed().map((s) => spotAt(s.note.string ?? 0, s.note.fret ?? 0).x / neck().width),
  );

  const dots = createMemo(() => {
    const n = neck();
    const gap = stringGap(n);
    const middle = (stringY(n, 0) + stringY(n, n.strings - 1)) / 2;
    const r = Math.min(6, gap / 3);
    const one = SINGLE_DOTS.filter((f) => f <= n.frets).map((f) => ({ x: fretX(n, f), y: middle, r }));
    const two = DOUBLE_DOTS.filter((f) => f <= n.frets).flatMap((f) => [-1, 1].map((side) => ({ x: fretX(n, f), y: middle + side * gap, r })));
    return [...one, ...two];
  });
  const wires = createMemo(() => Array.from({ length: neck().frets + 1 }, (_, fret) => fret));
  const top = () => stringY(neck(), neck().strings - 1) - 5;
  const bottom = () => stringY(neck(), 0) + 5;
  /** The part of the neck behind the capo, which can't be played. */
  const behind = () => {
    const [a, b] = [wireX(neck(), 0), wireX(neck(), neck().capo) ];
    return { x: Math.min(a, b), width: Math.abs(b - a) };
  };
  const capoX = () => fretX(neck(), neck().capo);
  const openTaken = (string: number) => placed().some((s) => s.note.string === string && s.note.fret === 0) || (hover()?.string === string && hover()?.fret === 0);

  return (
    <svg
      ref={svg}
      class="instrument-neck"
      role="img"
      aria-label={props.size.label}
      width={neck().width}
      height={neck().height}
      viewBox={`0 0 ${neck().width} ${neck().height}`}
      data-enter={state.canEnter() && hover() !== null}
      onPointerMove={(e) => e.pointerType === "mouse" && setHover(place(e))}
      onPointerLeave={() => setHover(null)}
      onClick={click}
    >
      <rect class="wood" x={props.left ? 6 : OPEN} y={top()} width={neck().width - OPEN - 6} height={bottom() - top()} rx="3" />
      <For each={dots()}>{(dot) => <circle class="dot" cx={dot.x} cy={dot.y} r={dot.r} />}</For>
      <For each={wires()}>
        {(fret) => <line class={fret === 0 ? "nut" : "wire"} x1={wireX(neck(), fret)} x2={wireX(neck(), fret)} y1={top()} y2={bottom()} />}
      </For>
      <Index each={tuning()}>
        {(open, string) => (
          <>
            <line class="string" x1={wireX(neck(), 0)} x2={wireX(neck(), neck().frets)} y1={stringY(neck(), string)} y2={stringY(neck(), string)} stroke-width={0.8 + (tuning().length - 1 - string) * 0.32} />
            <Show when={!openTaken(string)}>
              <text class="open" x={fretX(neck(), 0)} y={stringY(neck(), string) + 4} style={{ "font-size": `${Math.min(11, stringGap(neck()) * 0.9)}px` }}>
                {noteName(open() + capo(), state.key())}
              </text>
            </Show>
          </>
        )}
      </Index>
      <Show when={capo() > 0}>
        <rect class="behind" x={behind().x} y={top()} width={behind().width} height={bottom() - top()} />
        <rect class="capo" x={capoX() - 5} y={top() - 3} width="10" height={bottom() - top() + 6} rx="4" />
      </Show>
      <For each={wires().slice(1)}>
        {(fret) => (
          <Show when={fret > capo()}>
            <text class="number" x={fretX(neck(), fret)} y={neck().height - 3}>
              {fret - capo()}
            </text>
          </Show>
        )}
      </For>
      <For each={placed()}>
        {(s) => (
          <Spot
            {...spotAt(s.note.string ?? 0, s.note.fret ?? 0)}
            r={radius()}
            text={s.note.dead ? "×" : label(s.note.string ?? 0, s.note.fret ?? 0)}
            kind={s.own ? "own" : "other"}
          />
        )}
      </For>
      <Show when={state.canEnter() && !find(hover()) && hover()}>{(at) => <Spot {...spotAt(at().string, at().fret)} r={radius()} text={label(at().string, at().fret)} kind="hover" />}</Show>
    </svg>
  );
}
