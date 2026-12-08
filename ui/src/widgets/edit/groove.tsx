// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The groove of the bar's section, in the Bar tab.

import { createSignal, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import { type BarJson, GROOVE_TEMPLATES, type GrooveJson, type GrooveTemplateName } from "../../bridge/api";
import { m } from "../../i18n";
import { Check, Row, SelectField } from "./fields";
import { change, useInspection } from "./inspection";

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

/**
 * A slider with a number input next to it. The slider commits when it is let go (a drag is
 * one undo step), the number when it is confirmed; both show the value while it moves.
 */
function SliderField(props: {
  field: string;
  label: string;
  sliderLabel: string;
  min: number;
  max: number;
  /** The slider's and the number's step, in the displayed unit. */
  step: number;
  value: number;
  disabled?: boolean;
  onCommit: (value: number) => void;
}) {
  const [shown, setShown] = createSignal<number | null>(null);
  const value = () => shown() ?? props.value;
  const commit = (raw: number) => {
    setShown(null);
    if (!Number.isFinite(raw)) return;
    const clamped = Math.min(props.max, Math.max(props.min, raw));
    props.onCommit(Math.round(clamped / props.step) * props.step);
  };
  return (
    <Row label={props.label}>
      <span class="edit-pair">
        <input
          type="range"
          data-field={`${props.field}-slider`}
          aria-label={props.sliderLabel}
          min={props.min}
          max={props.max}
          step={props.step}
          value={value()}
          disabled={props.disabled}
          onInput={(event) => setShown(Number(event.currentTarget.value))}
          onChange={(event) => commit(Number(event.currentTarget.value))}
        />
        <input
          type="number"
          data-field={props.field}
          min={props.min}
          max={props.max}
          step={props.step}
          value={Number(value().toFixed(2))}
          disabled={props.disabled}
          onChange={(event) => commit(Number(event.currentTarget.value))}
        />
      </span>
    </Row>
  );
}

/** The groove of the section the cursor's bar belongs to (plan §5.5, complaint 12). */
export function GrooveFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const bar = (): BarJson | null => data()?.bar ?? null;
  const set = (groove: GrooveJson | null) => void change(props.app, { groove }, true);
  return (
    <Show when={bar()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(b) => (
        <Show when={b().grooveSection} fallback={<p class="pending">{m.inspectorGrooveNoSection()}</p>}>
          {(section) => (
            <div class="edit-fields" data-field="groove">
              <p class="pending">{m.inspectorGrooveOf({ n: section().firstBar + 1 })}</p>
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
                      onCommit={(grid) => set({ ...g(), grid: grid as GrooveJson["grid"] })}
                    />
                    <SliderField
                      field="groove-swing"
                      label={m.inspectorGrooveSwing()}
                      sliderLabel={m.inspectorGrooveSwingSlider()}
                      min={50}
                      max={75}
                      step={0.1}
                      value={g().swingPermille / 10}
                      onCommit={(percent) => set({ ...g(), swingPermille: Math.round(percent * 10) })}
                    />
                    <p class="pending">{m.inspectorGrooveSwingHint()}</p>
                    <SelectField
                      label={m.inspectorGrooveTemplate()}
                      value={g().template ?? "none"}
                      options={[
                        ["none", m.inspectorNone()],
                        ...GROOVE_TEMPLATES.map((name): [string, string] => [name, templateLabel(name)]),
                      ]}
                      onCommit={(name) => set({ ...g(), template: name === "none" ? null : (name as GrooveTemplateName) })}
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
                      onCommit={(amount) => set({ ...g(), amount })}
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
