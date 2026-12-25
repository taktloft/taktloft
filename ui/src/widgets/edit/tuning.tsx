// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's Tuning section (#655, #197): a preset menu, one row per string, a dashed row
// at each end that adds a string, and a field for a typed or pasted tuning. A string added or
// removed at an end leaves every note on its own string (the engine's `shift`); "keep" says what
// happens to the notes when a string's pitch changes. Strings are numbered from the highest.

import { createEffect, createSignal, For, Index, on, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import { m } from "../../i18n";
import { Row, SelectField } from "./fields";
import { change, useInspection } from "./inspection";
import {
  alignShift,
  familyOf,
  matchPreset,
  noteName,
  parseTuning,
  type Preset,
  presetKey,
  presetLetters,
  presetsFor,
  tuningText,
} from "./tunings";

const MAX_STRINGS = 12;
/** A new string is a fourth from the end it is added at (a low B under a guitar's E). */
const FOURTH = 5;

const PRESET_NAMES: Record<string, () => string> = {
  standard: () => m.tuningStandard(),
  halfStepDown: () => m.tuningHalfStepDown(),
  wholeStepDown: () => m.tuningWholeStepDown(),
  dropD: () => m.tuningDropD(),
  dropC: () => m.tuningDropC(),
  dropB: () => m.tuningDropB(),
  dropA: () => m.tuningDropA(),
  dadgad: () => m.tuningDadgad(),
  openG: () => m.tuningOpenG(),
  openD: () => m.tuningOpenD(),
};

export const presetName = (p: Preset): string => PRESET_NAMES[p.id]();
const presetLabel = (p: Preset): string => `${presetName(p)} (${presetLetters(p)})`;

/** How long a change waits for the inspection to show it before the fields go by the inspection
 *  again. */
const GIVE_UP_MS = 3000;

const sameTuning = (a: readonly number[], b: readonly number[]): boolean => a.length === b.length && a.every((v, i) => v === b[i]);

export function TuningFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const [keep, setKeep] = createSignal<"frets" | "pitches">("pitches");
  const [typing, setTyping] = createSignal(false);
  const [typedWrong, setTypedWrong] = createSignal(false);
  // What was asked for, until the inspection catches up (it waits for the edits to pause), so
  // that a second click works on the first click's result.
  const [pending, setPending] = createSignal<number[] | null>(null);
  const staff = () => data()?.track?.staves[0] ?? null;
  // Only an inspection that shows what was asked for ends the wait: one that was started before
  // the click can arrive after it, and with the old tuning the next click would build on that
  // and lose a string (#664). If it never shows it (the song changed some other way), the
  // wait ends by itself.
  createEffect(
    on(
      () => staff()?.tuning,
      (now) => {
        const asked = pending();
        if (asked && (!now || sameTuning(now, asked))) setPending(null);
      },
      { defer: true },
    ),
  );
  const strings = (): number[] => pending() ?? staff()?.tuning ?? [];

  const apply = async (next: number[], shift: number) => {
    const s = staff();
    if (!s) return;
    setPending(next);
    const made = await change(props.app, { tuning: { staff: s.id, strings: next, keep: keep(), shift } }, true);
    if (!made) setPending(null);
    else setTimeout(() => pending() === next && setPending(null), GIVE_UP_MS);
  };
  const setPitch = (k: number, midi: number) => {
    if (midi < 0 || midi > 127) return;
    void apply(
      strings().map((v, j) => (j === k ? midi : v)),
      0,
    );
  };
  const low = () => strings()[0];
  const high = () => strings()[strings().length - 1];
  const canAddBelow = () => strings().length < MAX_STRINGS && low() - FOURTH >= 0;
  const canAddAbove = () => strings().length < MAX_STRINGS && high() + FOURTH <= 127;
  const addBelow = () => void apply([low() - FOURTH, ...strings()], 1);
  const addAbove = () => void apply([...strings(), high() + FOURTH], 0);
  const removeLowest = () => void apply(strings().slice(1), -1);
  const removeHighest = () => void apply(strings().slice(0, -1), 0);

  const family = () => (strings().length > 0 ? familyOf(strings()) : null);
  const preset = () => (strings().length > 0 ? matchPreset(strings()) : null);
  const selected = () => (!typing() && preset() ? presetKey(preset()!) : "custom");
  const showField = () => typing() || !preset();
  const choose = (key: string) => {
    if (key === "custom") {
      setTyping(true);
      return;
    }
    const chosen = presetsFor(family() ?? "guitar").find((p) => presetKey(p) === key);
    if (!chosen) return;
    setTyping(false);
    setTypedWrong(false);
    void apply([...chosen.strings], alignShift(strings(), chosen.strings));
  };
  const commitTyped = (text: string) => {
    const next = parseTuning(text, strings()[0] ?? 40);
    setTypedWrong(next === null);
    if (!next) return;
    setTyping(false);
    if (next.join() !== strings().join()) void apply(next, alignShift(strings(), next));
  };
  const counts = () => [...new Set(presetsFor(family() ?? "guitar").map((p) => p.strings.length))];

  return (
    <Show when={staff()}>
      {(s) => (
        <div class="edit-fields tuning">
          <Show when={family()}>
            {(f) => (
              <Row label={m.tuningPreset()}>
                <select value={selected()} onChange={(event) => choose(event.currentTarget.value)}>
                  <For each={counts()}>
                    {(count) => (
                      <optgroup label={m.tuningStrings({ count })}>
                        <For each={presetsFor(f()).filter((p) => p.strings.length === count)}>
                          {(p) => (
                            <option value={presetKey(p)} selected={selected() === presetKey(p)}>
                              {presetLabel(p)}
                            </option>
                          )}
                        </For>
                      </optgroup>
                    )}
                  </For>
                  <option value="custom" selected={selected() === "custom"}>
                    {m.tuningCustom()}
                  </option>
                </select>
              </Row>
            )}
          </Show>
          <Show when={showField()}>
            <label class="tuning-typed">
              <span>{m.tuningTyped()}</span>
              <input
                type="text"
                spellcheck={false}
                value={tuningText(strings())}
                aria-invalid={typedWrong()}
                onInput={() => setTypedWrong(false)}
                onChange={(event) => commitTyped(event.currentTarget.value)}
              />
            </label>
            <Show when={typedWrong()}>
              <p class="edit-problem" role="alert">
                {m.tuningTypedError()}
              </p>
            </Show>
          </Show>
          <button type="button" class="tuning-ghost" onClick={addAbove} disabled={!canAddAbove()}>
            {m.tuningAddAbove({ note: noteName(Math.min(127, high() + FOURTH)) })}
          </button>
          <Index each={[...strings()].reverse()}>
            {(midi, i) => {
              // Row `i` counts from the highest string: string number i + 1.
              const k = () => strings().length - 1 - i;
              return (
                <div class="tuning-row">
                  <span>{i + 1}</span>
                  <input
                    type="text"
                    spellcheck={false}
                    aria-label={m.tuningStringPitch({ n: i + 1 })}
                    value={noteName(midi())}
                    onChange={(event) => {
                      const typed = parseTuning(event.currentTarget.value, midi());
                      if (typed && typed.length === 1 && typed[0] !== midi()) setPitch(k(), typed[0]);
                      else event.currentTarget.value = noteName(midi());
                    }}
                  />
                  <span class="edit-stepper">
                    <button type="button" aria-label={m.inspectorLower()} disabled={midi() <= 0} onClick={() => setPitch(k(), midi() - 1)}>
                      −
                    </button>
                    <button type="button" aria-label={m.inspectorRaise()} disabled={midi() >= 127} onClick={() => setPitch(k(), midi() + 1)}>
                      +
                    </button>
                  </span>
                  {/* Only the lowest and the highest string can go: the notes stay on their strings. */}
                  <Show when={strings().length > 1 && (i === 0 || i === strings().length - 1)} fallback={<span />}>
                    <button
                      type="button"
                      class="tuning-remove"
                      aria-label={m.tuningRemoveString({ n: i + 1 })}
                      onClick={() => (i === 0 ? removeHighest() : removeLowest())}
                    >
                      ×
                    </button>
                  </Show>
                </div>
              );
            }}
          </Index>
          <button type="button" class="tuning-ghost" onClick={addBelow} disabled={!canAddBelow()}>
            {m.tuningAddBelow({ note: noteName(Math.max(0, low() - FOURTH)) })}
          </button>
          <p class="pending">{m.tuningStayHint()}</p>
          <SelectField
            label={m.inspectorKeep()}
            value={keep()}
            options={[
              ["pitches", m.inspectorKeepPitches()],
              ["frets", m.inspectorKeepFrets()],
            ]}
            onCommit={(v) => setKeep(v as "frets" | "pitches")}
          />
          <Row label={m.inspectorCapo()}>
            <input
              type="number"
              min="0"
              max="30"
              value={s().capo}
              onChange={(event) => void change(props.app, { capo: { staff: s().id, fret: Number(event.currentTarget.value), keep: keep() } }, true)}
            />
          </Row>
        </div>
      )}
    </Show>
  );
}
