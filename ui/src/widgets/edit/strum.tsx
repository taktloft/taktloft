// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The Note tab's details of a strum (#806): its kind, how long the strums at the cursor or in the
// selection take and where they lie to the beat (two sliders, #367), and a rasgueado's fingers.

import { createEffect, createSignal, on, onCleanup } from "solid-js";
import type { AppStore } from "../../app/store";
import { type BarJson, type BeatsJson, type Inspection, RASGUEADO_NAMES, type RasgueadoName, type StrumJson } from "../../bridge/api";
import { m } from "../../i18n";
import { SelectField } from "./fields";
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
  disabled: boolean;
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
    <label class="edit-ends" classList={{ "edit-ends-off": props.disabled }}>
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
        disabled={props.disabled}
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

const KINDS: ReadonlyArray<[string, () => string]> = [
  ["brushDown", () => m.paletteBrushDown()],
  ["brushUp", () => m.paletteBrushUp()],
  ["arpeggioDown", () => m.paletteArpeggioDown()],
  ["arpeggioUp", () => m.paletteArpeggioUp()],
];

/** The kind of strum: one of `KINDS`, "mixed" or "none" (a pick stroke is no strum). */
function kindOf(beats: BeatsJson): string {
  const stroke = beats.stroke;
  return stroke === "mixed" || KINDS.some(([kind]) => kind === stroke) ? stroke! : "none";
}

/** "None", or what the beats have of a strum and a rasgueado. */
export function strumSummary(data: Inspection | null): string {
  const beats = data?.beats;
  if (!beats) return "";
  const kind = kindOf(beats);
  if (kind === "mixed" || beats.rasgueado === "mixed") return m.inspectorMixed();
  const parts = [KINDS.find(([name]) => name === kind)?.[1](), beats.rasgueado && m.signRasgueado()].filter(Boolean);
  return parts.length > 0 ? parts.join(" · ") : m.inspectorNone();
}

/** "ami, triplet": the fingers of a rasgueado, and which rhythm where there are two. */
function rasgueadoLabel(name: RasgueadoName): string {
  const [fingers = name, rhythm] = name.split("_");
  if (!RASGUEADO_NAMES.some((n) => n === `${fingers}_2`)) return fingers;
  return rhythm === "2" ? m.editRasgueadoShortLong({ fingers }) : m.editRasgueadoTriplet({ fingers });
}

export function StrumFields(props: { app: AppStore; beats: BeatsJson }) {
  return (
    <div class="edit-fields">
      <SelectField
        label={m.strumKind()}
        value={kindOf(props.beats)}
        options={[["none", m.inspectorNone()], ...KINDS.map(([kind, label]): [string, string] => [kind, label()])]}
        onCommit={(kind) => void change(props.app, { beatEffects: { stroke: kind === "none" ? null : kind } })}
      />
      <StrumSliders app={props.app} strum={props.beats.strum} />
      <SelectField
        label={m.editRasgueado()}
        value={props.beats.rasgueado ?? "none"}
        options={[["none", m.inspectorNone()], ...RASGUEADO_NAMES.map((name): [string, string] => [name, rasgueadoLabel(name)])]}
        onCommit={(name) => void change(props.app, { beatEffects: { rasgueado: name === "none" ? null : (name as RasgueadoName) } })}
      />
    </div>
  );
}

/** A value, or `mixed` where the strums differ. */
function plain<T>(value: T | "mixed", mixed: T): T {
  return value === "mixed" ? mixed : (value as T);
}

/** What the sliders show while there is no strum: the values a new one gets. */
const NEW_STRUM: StrumJson = { length: null, early: 0 };

/** Greyed out without a strum; an arpeggio always has its own length. */
function StrumSliders(props: { app: AppStore; strum: StrumJson | null }) {
  const data = useInspection();
  const off = () => props.strum === null;
  const strum = () => props.strum ?? NEW_STRUM;
  const length = () => plain(strum().length, null);
  const early = () => plain(strum().early, 0);
  const lengthText = (place: number | null): string => {
    if (place === null && strum().length === "mixed") return m.inspectorMixed();
    const ticks = place === null ? length() : ticksAt(place);
    if (ticks === null) return m.strumNatural();
    return `${noteValueOf(ticks)} · ${milliseconds(ticks, quartersPerMinute(data()?.bar))} ms`;
  };
  // Time runs to the right: the strum that begins earliest is at the left (#796).
  const earlyAt = (place: number) => EARLIEST - place;
  const earlyText = (place: number | null): string => {
    if (place === null && strum().early === "mixed") return m.inspectorMixed();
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
        disabled={off()}
        value={Math.round(placeOf(length()))}
        text={lengthText}
        ends={[m.strumShort(), m.strumQuarter()]}
        onCommit={(place) => void change(props.app, { beatEffects: { strumLength: ticksAt(place) } })}
        onReset={() => strum().length !== null && void change(props.app, { beatEffects: { strumLength: null } })}
      />
      {/* Always there, so that the slider below doesn't move away from the pointer. */}
      <button
        type="button"
        data-field="strum-natural"
        disabled={strum().length === null}
        onClick={() => void change(props.app, { beatEffects: { strumLength: null } })}
      >
        {m.strumReset()}
      </button>
      <EndsSlider
        field="strum-early"
        label={m.strumPosition()}
        max={EARLIEST}
        step={10}
        disabled={off()}
        value={earlyAt(early())}
        text={earlyText}
        ends={[m.strumEnds(), m.strumStarts()]}
        onCommit={(place) => void change(props.app, { beatEffects: { strumEarly: earlyAt(place) } })}
        onReset={() => strum().early !== 0 && void change(props.app, { beatEffects: { strumEarly: 0 } })}
      />
    </div>
  );
}
