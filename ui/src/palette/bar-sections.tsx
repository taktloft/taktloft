// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The palette's bar group, second part: the time signature, the key signature and sections of
// the bar the cursor is in, through the inspector API (the first part, bars and duplicates, is
// in edit-sections.tsx). A change reaches the bars up to the next change of that signature.

import { For } from "solid-js";
import type { AppStore } from "../app/store";
import { change, useInspection } from "../inspector/edit-sections";
import { m } from "../i18n";
import { registerSection } from "../shell/registry";
import { PaletteButton } from "./palette";

const SIGNATURES: Array<[number, number]> = [
  [2, 4],
  [3, 4],
  [4, 4],
  [5, 4],
  [6, 4],
  [3, 8],
  [6, 8],
  [7, 8],
  [9, 8],
  [12, 8],
];

const KEY_NAMES = ["C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯"];

function BarControls(props: { app: AppStore }) {
  const data = useInspection();
  const bar = () => data()?.bar ?? null;
  return (
    <>
      <PaletteButton
        label={() => (bar()?.section ? m.paletteSectionRemove() : m.paletteSectionNew())}
        text={() => m.paletteShortSection()}
        pressed={() => bar()?.section != null}
        disabled={() => !bar()}
        onPress={() =>
          void change(props.app, { section: bar()?.section ? null : { letter: "", name: m.paletteSectionDefaultName() } })
        }
      />
      <select
        class="palette-select"
        aria-label={m.inspectorTimeSignature()}
        title={m.inspectorTimeSignature()}
        disabled={!bar()}
        value={bar() ? bar()!.timeSignature.join("/") : ""}
        onChange={(event) => {
          const [numerator, denominator] = event.currentTarget.value.split("/").map(Number);
          void change(props.app, { timeSignature: { value: [numerator, denominator], scope: "untilNextChange" } });
        }}
      >
        {bar() && !SIGNATURES.some(([n, d]) => `${n}/${d}` === bar()!.timeSignature.join("/")) ? (
          <option value={bar()!.timeSignature.join("/")}>{bar()!.timeSignature.join("/")}</option>
        ) : null}
        <For each={SIGNATURES}>{([n, d]) => <option value={`${n}/${d}`}>{`${n}/${d}`}</option>}</For>
      </select>
      <select
        class="palette-select"
        aria-label={m.inspectorKeySignature()}
        title={m.inspectorKeySignature()}
        disabled={!bar()}
        value={bar() ? String(bar()!.keySignature.accidentals) : ""}
        onChange={(event) =>
          void change(props.app, {
            keySignature: {
              value: { accidentals: Number(event.currentTarget.value), minor: bar()?.keySignature.minor ?? false },
              scope: "untilNextChange",
            },
          })
        }
      >
        <For each={KEY_NAMES}>{(name, k) => <option value={String(k() - 7)}>{name}</option>}</For>
      </select>

    </>
  );
}

let registered = false;

export function registerBarPalette(): void {
  if (registered) return;
  registered = true;
  registerSection({
    id: "edit.barSymbols",
    host: "palette",
    group: "bar",
    order: 20,
    title: () => m.paletteBar(),
    component: (p) => <BarControls app={p.app} />,
  });
}
