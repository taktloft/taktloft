// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// How long the strums at the cursor or in the selection take, and where they lie to the beat
// (#367): two sliders in the Note tab's details.

import { createEffect, createSignal, on, onCleanup } from "solid-js";
import type { AppStore } from "../../app/store";
import type { BarJson, StrumJson } from "../../bridge/api";
import { m } from "../../i18n";
import { change, useInspection } from "./inspection";
import { milliseconds, noteValueOf, PLACES, placeOf, ticksAt } from "./strumlength";

/** How long a click on a slider waits for a second one before it sets the value. */
const DOUBLE_CLICK_MS = 400;

/** A slider over the whole width, with its value above it and what its ends mean below. The
 * value follows a drag; the change is made when it is let go (one undo step). A double-click
 * goes back to the default, also as one undo step: that is why a click waits a moment. */
function EndsSlider(props: {
  field: string;
  label: string;
  max: number;
  step: number;
  value: number;
  text: (place: number | null) => string;
  ends: [string, string];
  onCommit: (place: number) => void;
  /** Back to the default. */
  onReset: () => void;
}) {
  const data = useInspection();
  const [dragged, setDragged] = createSignal<number | null>(null);
  // The place let go stays until the panel's data has caught up. While the slider is held, data
  // that arrives belongs to an earlier change and must not take it out of the hand.
  let held = false;
  createEffect(on(data, () => held || setDragged(null), { defer: true }));

  let input!: HTMLInputElement;
  // Where the button went down, while a click may still become a drag or a double-click.
  let pressed: number | null = null;
  let waiting: { place: number; timer: ReturnType<typeof setTimeout> } | null = null;
  const forget = () => {
    if (waiting) clearTimeout(waiting.timer);
    waiting = null;
    removeEventListener("pointerdown", elsewhere, true);
    removeEventListener("keydown", flush, true);
  };
  const flush = () => {
    const place = waiting?.place;
    forget();
    if (place !== undefined) props.onCommit(place);
  };
  // Whatever is done next, the value belongs to the strums that were selected.
  const elsewhere = (event: Event) => event.target !== input && flush();
  onCleanup(forget);
  const commit = (place: number) => {
    forget();
    if (pressed === null) return props.onCommit(place);
    waiting = { place, timer: setTimeout(flush, DOUBLE_CLICK_MS) };
    addEventListener("pointerdown", elsewhere, true);
    addEventListener("keydown", flush, true);
  };
  return (
    <label class="edit-ends">
      <span class="edit-ends-title">
        <span>{props.label}</span>
        <output data-field={`${props.field}-value`}>{props.text(dragged())}</output>
      </span>
      <input
        ref={input}
        type="range"
        data-field={props.field}
        aria-label={props.label}
        aria-valuetext={props.text(dragged())}
        min={0}
        max={props.max}
        step={props.step}
        value={dragged() ?? props.value}
        onInput={(event) => setDragged(Number(event.currentTarget.value))}
        onPointerDown={(event) => {
          pressed = event.clientX;
          held = true;
        }}
        onPointerUp={() => (held = false)}
        onPointerCancel={() => {
          held = false;
          setDragged(null);
        }}
        onPointerMove={(event) => {
          if (pressed !== null && Math.abs(event.clientX - pressed) > 3) pressed = null;
        }}
        onKeyDown={() => (pressed = null)}
        onChange={(event) => commit(Number(event.currentTarget.value))}
        onDblClick={() => {
          forget();
          setDragged(null);
          props.onReset();
        }}
      />
      <span class="edit-ends-names">
        <span>{props.ends[0]}</span>
        <span>{props.ends[1]}</span>
      </span>
    </label>
  );
}

/** The most a strum begins before the beat, in thousandths of its length. */
const EARLIEST = 1000;

const quartersPerMinute = (bar: BarJson | null | undefined): number => {
  const tempo = bar?.tempo;
  return tempo ? (tempo.beatsPerMinute * 4 * tempo.beatUnit[0]) / tempo.beatUnit[1] : 120;
};

export function StrumFields(props: { app: AppStore; strum: StrumJson }) {
  const data = useInspection();
  const length = () => (props.strum.length === "mixed" ? null : props.strum.length);
  const early = () => (props.strum.early === "mixed" ? 0 : props.strum.early);
  const lengthText = (place: number | null): string => {
    if (place === null && props.strum.length === "mixed") return m.inspectorMixed();
    const ticks = place === null ? length() : ticksAt(place);
    if (ticks === null) return m.strumNatural();
    return `${noteValueOf(ticks)} · ${milliseconds(ticks, quartersPerMinute(data()?.bar))} ms`;
  };
  // Time runs to the right: the strum that begins earliest is at the left (#796).
  const earlyAt = (place: number) => EARLIEST - place;
  const earlyText = (place: number | null): string => {
    if (place === null && props.strum.early === "mixed") return m.inspectorMixed();
    const percent = Math.round((place === null ? early() : earlyAt(place)) / 10);
    return percent === 0 ? m.strumOnBeat() : m.strumBefore({ percent });
  };
  return (
    <div class="edit-strum">
      <EndsSlider
        field="strum-length"
        label={m.strumLength()}
        max={PLACES}
        step={1}
        value={Math.round(placeOf(length()))}
        text={lengthText}
        ends={[m.strumShort(), m.strumQuarter()]}
        onCommit={(place) => void change(props.app, { beatEffects: { strumLength: ticksAt(place) } })}
        onReset={() => props.strum.length !== null && void change(props.app, { beatEffects: { strumLength: null } })}
      />
      {/* Always there, so that the slider below doesn't move away from the pointer. */}
      <button
        type="button"
        data-field="strum-natural"
        disabled={props.strum.length === null}
        onClick={() => void change(props.app, { beatEffects: { strumLength: null } })}
      >
        {m.strumReset()}
      </button>
      <EndsSlider
        field="strum-early"
        label={m.strumPosition()}
        max={EARLIEST}
        step={10}
        value={earlyAt(early())}
        text={earlyText}
        ends={[m.strumEnds(), m.strumStarts()]}
        onCommit={(place) => void change(props.app, { beatEffects: { strumEarly: earlyAt(place) } })}
        onReset={() => props.strum.early !== 0 && void change(props.app, { beatEffects: { strumEarly: 0 } })}
      />
    </div>
  );
}
