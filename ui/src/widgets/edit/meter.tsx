// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track's own meter (polymeter), in the Bar tab.

import { createSignal, For, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import { type MeterChange, type MeterInfo, ProblemError } from "../../bridge/api";
import { problemText } from "../../editor";
import { editorApi } from "../../editor-api";
import { m } from "../../i18n";
import { Row } from "./fields";
import { useInspection } from "./inspection";
import { asError, asWarning } from "../../messagestack";
import { barNumber } from "../../barnumbers";

/** "7/4" for a length in whole notes given as [numerator, denominator]. */
const lengthText = (length: [number, number] | undefined): string => (length ? `${length[0]}/${length[1]}` : "");

/**
 * Polymeter (plan §9): the track's own meter. Shows whether the cursor is in a region, makes
 * one over the selected bars, changes its local time signatures, takes it back, and mends
 * totals that stopped matching.
 */
export function MeterFields(props: { app: AppStore; meter: MeterInfo; scope: "bar" | "untilNextChange" }) {
  const [numerator, setNumerator] = createSignal(7);
  const [denominator, setDenominator] = createSignal(8);
  const region = () => props.meter.region;
  const local = () => (props.meter.local ? region() : null);
  const createProblem = () => props.meter.create.problem;
  const signature = (): [number, number] => [numerator(), denominator()];
  // The bars under the selection are replaced, so the selection goes with them.
  const meterChange = async (meter: MeterChange): Promise<void> => {
    try {
      await editorApi().set({ meter });
      editorApi().run("clearSelection");
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail), asWarning);
      else props.app.actions.showMessage(m.error({ message: String(error) }), asError);
    }
  };
  const problemMessage = (p: NonNullable<MeterInfo["region"]>["problem"]): string => {
    if (!p) return "";
    if (p.kind === "lengthMismatch") return m.inspectorMeterMismatch({ local: lengthText(p.local), master: lengthText(p.master) });
    if (p.kind === "crossesSection") return m.inspectorMeterCrosses();
    return m.inspectorMeterBroken();
  };
  return (
    <div class="edit-meter" data-field="meter" role="group" aria-label={m.inspectorMeterTitle()}>
      <p class="edit-bar-title">{m.inspectorMeterTitle()}</p>
      <Show
        when={local()}
        fallback={
          <>
            <p class="pending edit-hint" data-field="meter-shared">
              {m.inspectorMeterShared()}
            </p>
            <Row label={m.inspectorMeterNewSignature()}>
              <span class="edit-pair">
                <input
                  type="number"
                  min="1"
                  max="255"
                  data-field="meter-numerator"
                  value={numerator()}
                  aria-label={m.inspectorBeatsPerBar()}
                  onChange={(event) => setNumerator(Math.min(255, Math.max(1, Math.round(Number(event.currentTarget.value)) || 1)))}
                />
                <span>/</span>
                <select
                  data-field="meter-denominator"
                  value={String(denominator())}
                  aria-label={m.inspectorBeatUnit()}
                  onChange={(event) => setDenominator(Number(event.currentTarget.value))}
                >
                  <For each={[1, 2, 4, 8, 16, 32, 64]}>{(d) => <option value={String(d)}>{d}</option>}</For>
                </select>
              </span>
            </Row>
            <button
              type="button"
              class="edit-wide"
              data-field="meter-create"
              disabled={createProblem() !== null}
              title={createProblem() !== null ? problemText(createProblem()!, "") : undefined}
              onClick={() => void meterChange({ op: "create", timeSignature: signature() })}
            >
              {props.meter.create.firstBar === null
                ? m.inspectorMeterCreate()
                : m.inspectorMeterCreateBars({ first: barNumber(props.meter.create.firstBar), last: barNumber(props.meter.create.lastBar ?? 0) })}
            </button>
            <Show when={createProblem() !== null}>
              <p class="pending edit-hint" data-field="meter-why">
                {problemText(createProblem()!, "")}
              </p>
            </Show>
          </>
        }
      >
        {(r) => (
          <>
            <p class="pending edit-hint" data-field="meter-own">
              {m.inspectorMeterOwn({ first: barNumber(r().firstBar), last: barNumber(r().lastBar), n: r().index + 1, count: r().signatures.length })}
            </p>
            <Row label={m.inspectorMeterSignature()}>
              <span class="edit-pair">
                <input
                  type="number"
                  min="1"
                  max="255"
                  data-field="meter-local-numerator"
                  value={r().signatures[r().index][0]}
                  aria-label={m.inspectorBeatsPerBar()}
                  onChange={(event) =>
                    void meterChange({
                      op: "setSignature",
                      timeSignature: [Math.min(255, Math.max(1, Math.round(Number(event.currentTarget.value)) || 1)), r().signatures[r().index][1]],
                      scope: props.scope,
                    })
                  }
                />
                <span>/</span>
                <select
                  data-field="meter-local-denominator"
                  value={String(r().signatures[r().index][1])}
                  aria-label={m.inspectorBeatUnit()}
                  onChange={(event) =>
                    void meterChange({
                      op: "setSignature",
                      timeSignature: [r().signatures[r().index][0], Number(event.currentTarget.value)],
                      scope: props.scope,
                    })
                  }
                >
                  <For each={[1, 2, 4, 8, 16, 32, 64]}>{(d) => <option value={String(d)}>{d}</option>}</For>
                </select>
              </span>
            </Row>
            <button type="button" class="edit-wide" data-field="meter-remove" onClick={() => void meterChange({ op: "remove" })}>
              {m.inspectorMeterRemove()}
            </button>
            <Show when={r().problem}>
              {(problem) => (
                <>
                  <p class="edit-problem" role="alert" data-field="meter-problem" data-kind={problem().kind}>
                    {problemMessage(problem())}
                  </p>
                  <Show when={r().fixable}>
                    <button type="button" class="edit-wide" data-field="meter-fix" onClick={() => void meterChange({ op: "fix" })}>
                      {m.inspectorMeterFix()}
                    </button>
                  </Show>
                </>
              )}
            </Show>
            <p class="pending edit-hint">{m.inspectorMeterLocalBarNote()}</p>
          </>
        )}
      </Show>
    </div>
  );
}

/** The track's own meter (polymeter) as a section of its own (folded in the Bar tab). */
export function MeterSection(props: { app: AppStore }) {
  const data = useInspection();
  return (
    <Show when={data()?.meter} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(meter) => <MeterFields app={props.app} meter={meter()} scope="untilNextChange" />}
    </Show>
  );
}
