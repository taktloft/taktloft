// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The tile for any tuplet (#181), after those for the usual ones: it opens a row for the ratio,
// and for whether the tuplet goes inside the one the beats are in. A component of its own, so
// that it can stand wherever the note values do.

import { createEffect, createMemo, createSignal, on, Show } from "solid-js";
import type { DurationJson } from "../../bridge/api";
import { m } from "../../i18n";
import { otherTuplet, runItem } from "../edit-tiles";
import { PaletteButton } from "../palette";
import { Check, keepTyped, Row } from "./fields";
import { useInspection } from "./inspection";

/** The most notes of a tuplet, and the most it can be in the time of. */
const MAX = 64;
/** What `c` of the edit means (`TUPLET_…` in crates/engine/src/edit/entry/notes.rs). */
const INSIDE = 1;
const SET = 2;

const [open, setOpen] = createSignal(false);

export function TupletTile() {
  const data = useInspection();
  const state = () => {
    const d = data();
    return d ? otherTuplet(d) : undefined;
  };
  return (
    <>
      <PaletteButton
        label={() => m.tupletOther()}
        text={() => m.tupletOtherShort()}
        pressed={() => state() === true}
        mixed={() => state() === "mixed"}
        expanded={open}
        onPress={() => setOpen(!open())}
      />
      <Show when={open()}>
        <TupletFields />
      </Show>
    </>
  );
}

function TupletFields() {
  const data = useInspection();
  /** The beats' durations; empty while none is there. */
  const durations = (): DurationJson[] => {
    const beats = data()?.beats;
    return beats?.durations ?? (beats && beats.duration !== "mixed" ? [beats.duration] : []);
  };
  const first = () => durations().find((d) => d.tuplet) ?? null;
  // Memos: the panel's data comes again without a change, and what is typed must outlast that.
  const shownActual = createMemo(() => first()?.tuplet?.[0] ?? 5);
  const shownNormal = createMemo(() => first()?.tuplet?.[1] ?? 3);
  const shownOuter = createMemo(() => first()?.outerTuplet?.join(":") ?? null);
  const [ticked, setTicked] = createSignal<boolean | null>(null);
  // What the beats have shows again once it changed.
  createEffect(on([shownActual, shownNormal, shownOuter], () => setTicked(null), { defer: true }));
  const inside = () => first() !== null && (ticked() ?? shownOuter() !== null);
  let actual!: HTMLInputElement;
  let normal!: HTMLInputElement;
  const edit = (a: number, b: number, c: number) => {
    runItem({ code: "ToggleTuplet", a, b, c });
  };
  const set = () => {
    // A number that can't be is shown as such, and nothing changes.
    if (!actual.reportValidity() || !normal.reportValidity()) return;
    edit(Number(actual.value), Number(normal.value), SET + (inside() ? INSIDE : 0));
  };
  const onEnter = (event: KeyboardEvent) => {
    if (event.key === "Enter") set();
  };
  return (
    <div class="edit-fields edit-tuplet" data-field="tuplet">
      <Row label={m.tupletRatio()}>
        <span class="edit-pair">
          <input type="number" required min="2" max={MAX} ref={(input) => ((actual = input), keepTyped(input, shownActual))} aria-label={m.tupletActual()} onKeyDown={onEnter} />
          <span>:</span>
          <input type="number" required min="1" max={MAX} ref={(input) => ((normal = input), keepTyped(input, shownNormal))} aria-label={m.tupletNormal()} onKeyDown={onEnter} />
        </span>
      </Row>
      <Check label={m.tupletInside()} value={inside()} disabled={first() === null} onCommit={setTicked} />
      <span class="edit-pair">
        <button type="button" onClick={set}>
          {m.tupletSet()}
        </button>
        <button type="button" disabled={first() === null} onClick={() => edit(1, 1, 0)}>
          {m.tupletNone()}
        </button>
      </span>
    </div>
  );
}
