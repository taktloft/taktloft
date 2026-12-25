// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The tile for any tuplet (#181), after those for the usual ones: it opens a box for the ratio,
// and for whether the tuplet goes inside the one the beats are in.

import { createEffect, createMemo, createSignal, on, onCleanup, Show } from "solid-js";
import type { DurationJson } from "../../bridge/api";
import { m } from "../../i18n";
import { type Item, itemState, otherTuplet, runItem } from "../edit-tiles";
import { PaletteButton } from "../palette";
import { Popover } from "../popover";
import { Check, keepTyped, Row } from "./fields";
import { useInspection } from "./inspection";

/** The most notes of a tuplet, and the most it can be in the time of. */
const MAX = 64;
/** What `c` of the edit means (`TUPLET_…` in crates/engine/src/edit/entry/notes.rs). */
const INSIDE = 1;
const SET = 2;

/** Which ratio the box is open for: any, or that of a tuplet inside the one the beats are in. */
const [open, setOpen] = createSignal<"any" | "inside" | null>(null);

/** The tile as a sign with its name, behind the note values' ▾. */
export const anyTuplet: Item = {
  label: () => m.tupletOther(),
  name: () => m.signAnyTuplet(),
  sign: "anyTuplet",
  run: () => setOpen("any"),
  state: otherTuplet,
};

export const nestedTuplet: Item = {
  label: () => m.tupletNested(),
  name: () => m.signNestedTuplet(),
  sign: "nestedTuplet",
  run: () => setOpen("inside"),
};

export function TupletTile() {
  const data = useInspection();
  const state = () => itemState(anyTuplet, data());
  let button!: HTMLButtonElement;
  onCleanup(() => setOpen(null));
  return (
    <>
      <PaletteButton
        ref={(element) => (button = element)}
        label={anyTuplet.label}
        sign={anyTuplet.sign}
        pressed={() => state() === true}
        mixed={() => state() === "mixed"}
        expanded={() => open() !== null}
        onPress={() => setOpen(open() === null ? "any" : null)}
      />
      <Show when={open()}>
        <Popover
          anchor={button}
          label={m.tupletTitle()}
          width={280}
          place="beside"
          onClose={(refocus) => {
            setOpen(null);
            if (refocus) button.focus({ preventScroll: true });
          }}
        >
          <TupletFields
            inside={open() === "inside"}
            onDone={() => {
              setOpen(null);
              button.focus({ preventScroll: true });
            }}
          />
        </Popover>
      </Show>
    </>
  );
}

function TupletFields(props: { inside: boolean; onDone: () => void }) {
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
  const [ticked, setTicked] = createSignal<boolean | null>(props.inside ? true : null);
  // What the beats have shows again once it changed.
  createEffect(on([shownActual, shownNormal, shownOuter], () => setTicked(null), { defer: true }));
  const inside = () => first() !== null && (ticked() ?? shownOuter() !== null);
  let actual!: HTMLInputElement;
  let normal!: HTMLInputElement;
  const edit = (a: number, b: number, c: number) => {
    runItem({ code: "ToggleTuplet", a, b, c });
    props.onDone();
  };
  const set = () => {
    // A number that can't be is shown as such, and nothing changes.
    if (!actual.reportValidity() || !normal.reportValidity()) return;
    edit(Number(actual.value), Number(normal.value), SET + (inside() ? INSIDE : 0));
  };
  const onEnter = (event: KeyboardEvent) => {
    if (event.key !== "Enter") return;
    // Else it also presses the tile, which gets the focus, and opens the box again.
    event.preventDefault();
    set();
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
