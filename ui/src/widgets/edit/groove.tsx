// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The groove of the bar's section, in the Bar tab.

import { createEffect, createSignal, on, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import { type BarJson, GROOVE_TEMPLATES, type GrooveJson, type GrooveTemplateName } from "../../bridge/api";
import { m } from "../../i18n";
import { Check, SelectField, SliderField } from "./fields";
import { change, useInspection } from "./inspection";
import { barNumber } from "../../barnumbers";

const DEFAULT_GROOVE: GrooveJson = { grid: "eighth", swingPermille: 667, template: null, amount: 100 };

const templateLabel = (name: GrooveTemplateName): string =>
  ({
    laidBack: m.grooveTemplateLaidBack(),
    pushed: m.grooveTemplatePushed(),
    funk16ths: m.grooveTemplateFunk16ths(),
    hipHop: m.grooveTemplateHipHop(),
    shuffle: m.grooveTemplateShuffle(),
    bossaNova: m.grooveTemplateBossaNova(),
    reggaeOneDrop: m.grooveTemplateReggaeOneDrop(),
    backbeat: m.grooveTemplateBackbeat(),
  })[name];

/** The groove of the section the cursor's bar belongs to (plan §5.5, complaint 12). */
export function GrooveFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const bar = (): BarJson | null => data()?.bar ?? null;
  // Each control writes the whole groove: built on the one it last wrote until the inspection
  // (refreshed when edits pause) shows it, so a second change made before that doesn't undo
  // the first (#652).
  const [written, setWritten] = createSignal<GrooveJson | null | undefined>(undefined);
  createEffect(on(data, () => setWritten(undefined), { defer: true }));
  const set = (groove: GrooveJson | null) => {
    setWritten(groove);
    void change(props.app, { groove }, true);
  };
  const latest = (shown: GrooveJson): GrooveJson => written() ?? shown;
  return (
    <Show when={bar()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(b) => (
        <Show when={b().grooveSection} fallback={<p class="pending">{m.inspectorGrooveNoSection()}</p>}>
          {(section) => (
            <div class="edit-fields" data-field="groove">
              <p class="pending">{m.inspectorGrooveOf({ n: barNumber(section().firstBar) })}</p>
              <Check label={m.inspectorGrooveOn()} value={b().groove !== null} onCommit={(on) => set(on ? DEFAULT_GROOVE : null)} />
              <Show when={b().groove}>
                {(g) => (
                  <>
                    <SelectField
                      label={m.inspectorGrooveGrid()}
                      value={g().grid}
                      options={[
                        ["eighth", m.inspectorGridEighth()],
                        ["sixteenth", m.inspectorGridSixteenth()],
                      ]}
                      onCommit={(grid) => set({ ...latest(g()), grid: grid as GrooveJson["grid"] })}
                    />
                    <SliderField
                      field="groove-swing"
                      label={m.inspectorGrooveSwing()}
                      sliderLabel={m.inspectorGrooveSwingSlider()}
                      min={50}
                      max={75}
                      step={0.1}
                      value={g().swingPermille / 10}
                      onCommit={(percent) => set({ ...latest(g()), swingPermille: Math.round(percent * 10) })}
                    />
                    <p class="pending">{m.inspectorGrooveSwingHint()}</p>
                    <SelectField
                      label={m.inspectorGrooveTemplate()}
                      value={g().template ?? "none"}
                      options={[
                        ["none", m.inspectorNone()],
                        ...GROOVE_TEMPLATES.map((name): [string, string] => [name, templateLabel(name)]),
                      ]}
                      onCommit={(name) => set({ ...latest(g()), template: name === "none" ? null : (name as GrooveTemplateName) })}
                    />
                    <SliderField
                      field="groove-amount"
                      label={m.inspectorGrooveAmount()}
                      sliderLabel={m.inspectorGrooveAmountSlider()}
                      min={0}
                      max={100}
                      step={1}
                      value={g().amount}
                      disabled={g().template === null}
                      onCommit={(amount) => set({ ...latest(g()), amount })}
                    />
                  </>
                )}
              </Show>
            </div>
          )}
        </Show>
      )}
    </Show>
  );
}
