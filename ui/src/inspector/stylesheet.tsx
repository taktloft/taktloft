// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The stylesheet (issue #145): a folded section of the Edit panel's Song tab. It shows the
// song's stylesheet from the engine's inspection and writes each change as one undo step
// (`set.stylesheet`). The user's own default is kept in localStorage like the other
// preferences: "Save as my default" stores the song's stylesheet there, new songs start with
// it, and "Use my default" writes it into the song in front.
//
// A notation switch is one entry of STYLE_SWITCHES (and its key in api.ts and the engine's
// `model::Switch`).

import { createSignal, For, Show } from "solid-js";
import { PAPER_NAMES, type PaperName, type StylesheetChange, type StylesheetJson } from "../bridge/api";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { editorApi } from "../editor-api";
import { registerSection } from "../shell/registry";
import { change, Check, Row, SelectField, TextField, useInspection } from "../widgets/edit-sections";
import { asDone } from "../messagestack";

type SwitchKey = "hideTabRhythm" | "hideChordDiagrams" | "hideDynamics" | "hideTempo" | "barNumbers";

/** The notation switches, in the order they are listed. */
export const STYLE_SWITCHES: Array<{ key: SwitchKey; label: () => string }> = [
  { key: "hideTabRhythm", label: () => m.stylesheetHideTabRhythm() },
  { key: "hideChordDiagrams", label: () => m.stylesheetHideChordDiagrams() },
  { key: "hideDynamics", label: () => m.stylesheetHideDynamics() },
  { key: "hideTempo", label: () => m.stylesheetHideTempo() },
  { key: "barNumbers", label: () => m.stylesheetBarNumbers() },
];

const DEFAULT_KEY = "stylesheetDefault";

/** The user's default stylesheet as JSON, or undefined if they never saved one. */
export function defaultStylesheetJson(): string | undefined {
  try {
    return localStorage.getItem(DEFAULT_KEY) ?? undefined;
  } catch {
    return undefined;
  }
}

function saveDefault(style: StylesheetJson): void {
  try {
    localStorage.setItem(DEFAULT_KEY, JSON.stringify(style));
  } catch {
    // Only a preference.
  }
}

const PAPER_LABELS = (): Record<PaperName, string> => ({
  a4: "A4",
  a3: "A3",
  a5: "A5",
  letter: m.stylesheetPaperLetter(),
  legal: m.stylesheetPaperLegal(),
  tabloid: m.stylesheetPaperTabloid(),
});

function NumberField(props: { label: string; value: number; min: number; max: number; onCommit: (value: number) => void }) {
  return (
    <Row label={props.label}>
      <input
        type="number"
        min={props.min}
        max={props.max}
        step="0.5"
        value={props.value}
        onChange={(event) => {
          const value = event.currentTarget.valueAsNumber;
          if (Number.isFinite(value) && value >= props.min && value <= props.max) props.onCommit(value);
          else event.currentTarget.value = String(props.value);
        }}
      />
    </Row>
  );
}

/** The paper, for a strip's one line (#726). */
function PaperValue() {
  const data = useInspection();
  const paper = () => data()?.stylesheet?.paper;
  return <>{paper() ? PAPER_LABELS()[paper() as PaperName] : ""}</>;
}

function StylesheetFields(props: { app: AppStore }) {
  const data = useInspection();
  const style = () => data()?.stylesheet ?? null;
  const set = (changes: StylesheetChange) => void change(props.app, { stylesheet: changes });
  const [saved, setSaved] = createSignal(defaultStylesheetJson() !== undefined);
  return (
    <Show when={style()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(s) => (
        <div class="edit-fields stylesheet">
          <h4>{m.stylesheetPage()}</h4>
          <SelectField
            label={m.stylesheetPaper()}
            value={s().paper}
            options={PAPER_NAMES.map((p) => [p, PAPER_LABELS()[p]])}
            onCommit={(paper) => set({ paper: paper as PaperName })}
          />
          <Check label={m.stylesheetLandscape()} value={s().landscape} onCommit={(landscape) => set({ landscape })} />
          <NumberField label={m.stylesheetMarginTop()} value={s().marginTop} min={0} max={100} onCommit={(v) => set({ marginTop: v })} />
          <NumberField label={m.stylesheetMarginBottom()} value={s().marginBottom} min={0} max={100} onCommit={(v) => set({ marginBottom: v })} />
          <NumberField label={m.stylesheetMarginLeft()} value={s().marginLeft} min={0} max={100} onCommit={(v) => set({ marginLeft: v })} />
          <NumberField label={m.stylesheetMarginRight()} value={s().marginRight} min={0} max={100} onCommit={(v) => set({ marginRight: v })} />
          <NumberField label={m.stylesheetStaffSize()} value={s().staffSize} min={3} max={12} onCommit={(v) => set({ staffSize: v })} />

          <h4>{m.stylesheetHeaderFooter()}</h4>
          <TextField label={m.stylesheetHeaderLeft()} value={s().headerLeft} onCommit={(v) => set({ headerLeft: v })} />
          <TextField label={m.stylesheetHeaderCenter()} value={s().headerCenter} onCommit={(v) => set({ headerCenter: v })} />
          <TextField label={m.stylesheetHeaderRight()} value={s().headerRight} onCommit={(v) => set({ headerRight: v })} />
          <TextField label={m.stylesheetFooterLeft()} value={s().footerLeft} onCommit={(v) => set({ footerLeft: v })} />
          <TextField label={m.stylesheetFooterCenter()} value={s().footerCenter} onCommit={(v) => set({ footerCenter: v })} />
          <TextField label={m.stylesheetFooterRight()} value={s().footerRight} onCommit={(v) => set({ footerRight: v })} />
          <p class="hint">{m.stylesheetFieldsHint()}</p>

          <h4>{m.stylesheetNotation()}</h4>
          <For each={STYLE_SWITCHES}>{(sw) => <Check label={sw.label()} value={s()[sw.key]} onCommit={(on) => set({ [sw.key]: on } as StylesheetChange)} />}</For>

          <div class="edit-buttons">
            <button
              type="button"
              id="stylesheet-save-default"
              onClick={() =>
                void (async () => {
                  // Asked afresh: the section catches up with edits only when typing pauses.
                  const current = (await editorApi().inspect())?.stylesheet ?? s();
                  saveDefault(current);
                  setSaved(true);
                  props.app.actions.showMessage(m.stylesheetDefaultSaved(), asDone);
                })()
              }
            >
              {m.stylesheetSaveDefault()}
            </button>
            <button
              type="button"
              id="stylesheet-use-default"
              disabled={!saved()}
              onClick={() => {
                const text = defaultStylesheetJson();
                if (!text) return;
                // Only the settings this version knows (a later one may have saved more).
                const mine = JSON.parse(text) as Record<string, unknown>;
                set(Object.fromEntries(Object.keys(s()).filter((key) => key in mine).map((key) => [key, mine[key]])) as StylesheetChange);
              }}
            >
              {m.stylesheetUseDefault()}
            </button>
            <button
              type="button"
              id="stylesheet-reset"
              onClick={() => set(Object.fromEntries(Object.keys(s()).map((key) => [key, null])) as StylesheetChange)}
            >
              {m.stylesheetReset()}
            </button>
          </div>
        </div>
      )}
    </Show>
  );
}

let registered = false;

export function registerStylesheetSection(): void {
  if (registered) return;
  registered = true;
  registerSection({
    id: "song.stylesheet",
    host: "inspector",
    group: "song",
    order: 15,
    title: () => m.stylesheetTitle(),
    value: PaperValue,
    folded: true,
    component: (p) => <StylesheetFields app={p.app} />,
  });
}
