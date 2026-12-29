// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The tuner's panel (#202, mock-up A): one row per string of the cursor's track, the highest at
// the top as in the tablature, with how many cents each is off: of the one string that is played, or
// (#827) of all at once after a strum.

import "./tuner.css";
import { createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { inputName, inputOptions, NO_INPUT, parseInput } from "../app/audioinput";
import { focusSetting, setSetting } from "../app/settings";
import type { TunerString } from "../bridge/transport";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { presetName } from "../widgets/edit/tuning";
import { letters, matchPreset } from "../widgets/edit/tunings";
import { MenuButton, type MenuEntry } from "../widgets/popupmenu";
import { deviation, levelPercent, nameParts } from "./model";
import { createTunerState } from "./state";

/** Lower than this and no wider than that, there is only room for the strings. */
const LOW = 230;
const NARROW = 520;
/** Narrower than this, words and the space between go. */
const TIGHT = 230;

function TunerPanel(props: PanelProps) {
  const state = createTunerState(props);

  let root!: HTMLDivElement;
  const [low, setLow] = createSignal(false);
  const [narrow, setNarrow] = createSignal(false);
  const [tight, setTight] = createSignal(false);
  function measure(): void {
    // Behind another tab, and before it is placed, it has no size: it keeps its layout.
    const placed = root.clientWidth > 0 && root.clientHeight > 0;
    state.setVisible(placed);
    if (!placed) return;
    setLow(root.clientHeight < LOW);
    setNarrow(root.clientWidth < NARROW);
    setTight(root.clientWidth < TIGHT);
  }
  const observer = new ResizeObserver(measure);
  onMount(() => {
    observer.observe(root);
    measure();
  });
  onCleanup(() => observer.disconnect());
  const tiny = () => low() && narrow();

  const tuningName = () => {
    const preset = matchPreset(state.strings().tuning);
    return preset ? presetName(preset) : letters(state.strings().tuning);
  };
  /** Highest string first, with what is heard of it. */
  const rows = () => state.strings().tuning.map((midi, i) => ({ midi, heard: () => state.status()?.strings[i] ?? null })).reverse();

  /** Why nothing is heard, if there is a reason. */
  const problem = (): string | null => {
    if (state.input() === NO_INPUT) return m.tunerNoInput();
    const chosen = parseInput(state.input());
    const device = chosen ? inputName(chosen) : (state.inputs()?.default ?? m.audioDefault());
    switch (state.status()?.problem) {
      case "missing":
        return chosen || state.inputs()?.default ? m.tunerMissing({ device }) : m.tunerNoDevice();
      case "denied":
        return m.tunerDenied();
      case "busy":
        return m.tunerBusy({ device });
      case "other":
        return m.tunerProblem({ device });
      default:
        return null;
    }
  };

  const toggleOne = () => setSetting("tunerOneString", !state.one());
  const options = () => inputOptions(state.inputs(), state.input());
  const entries = (): MenuEntry[] => [
    ...options().map((o) => ({ id: o.value, label: o.label(), checked: o.value === state.input(), run: () => setSetting("inputDevice", o.value) })),
    "separator" as const,
    { id: "one", label: m.tunerOne(), checked: state.one(), run: toggleOne },
    { id: "reference", label: m.tunerReferenceShown({ hz: state.reference() }), run: () => focusSetting("tunerReference") },
  ];
  const level = () => (
    <span class="tuner-level" role="img" aria-label={m.tunerLevel()} title={m.tunerLevel()}>
      <span style={{ width: `${levelPercent(state.status()?.level ?? 0)}%` }} />
    </span>
  );

  return (
    <div ref={root} class="tuner" data-low={low()} data-narrow={narrow()} data-tight={tight()}>
      <Show when={!tiny()}>
        <div class="tuner-head">
          <div class="tuner-top">
            <p class="tuner-title">
              <Show when={state.strings().track}>
                <b>{state.strings().track}</b>
              </Show>
              <span>{tuningName()}</span>
            </p>
            <button type="button" id="tuner-one" aria-pressed={state.one()} title={m.tunerOneTooltip()} onClick={toggleOne}>
              {m.tunerOne()}
            </button>
          </div>
          <div class="tuner-input">
            <Icon name="mic" />
            <select id="tuner-input" aria-label={m.tunerInput()} title={m.tunerInput()} onChange={(e) => setSetting("inputDevice", e.currentTarget.value)}>
              <For each={options()}>
                {(o) => (
                  <option value={o.value} selected={o.value === state.input()}>
                    {o.label()}
                  </option>
                )}
              </For>
            </select>
            {level()}
          </div>
        </div>
      </Show>
      <div class="tuner-main">
        <ul class="tuner-strings" aria-label={m.tunerStrings()}>
          <For each={rows()}>{(row) => <StringRow midi={row.midi} heard={row.heard()} words={!tiny() && !tight()} />}</For>
        </ul>
        <Show when={tiny()}>
          <div class="tuner-corner">
            {level()}
            <MenuButton id="tuner-options" class="tuner-options" title={m.tunerInput()} label={m.tunerInput()} entries={entries} overlay>
              <Icon name="ellipsis" />
            </MenuButton>
          </div>
        </Show>
      </div>
      <p class="tuner-problem" role="status">
        {problem() ?? ""}
      </p>
      <Show when={!tiny() && !problem()}>
        <p class="tuner-foot">
          <Show when={state.heard()} fallback={m.tunerNothing()}>
            {state.one() ? m.tunerHowOne() : m.tunerHow()} {state.strings().capo > 0 ? m.tunerCapo() : ""} {m.tunerReferenceShown({ hz: state.reference() })}{" "}
            <button type="button" id="tuner-reference" onClick={() => focusSetting("tunerReference")}>
              {m.tunerChange()}
            </button>
          </Show>
        </p>
      </Show>
    </div>
  );
}

function StringRow(props: { midi: number; heard: TunerString | null; words: boolean }) {
  const parts = () => nameParts(props.midi);
  const off = () => (props.heard ? deviation(props.heard.cents) : null);
  const label = () => {
    const now = off();
    const string = `${parts().name}${parts().octave}`;
    if (!now) return m.tunerStringSilent({ string });
    if (now.turn === "ok") return m.tunerStringInTune({ string, cents: now.text });
    return now.turn === "up" ? m.tunerStringLow({ string, cents: now.text }) : m.tunerStringHigh({ string, cents: now.text });
  };
  return (
    <li class="tuner-string" data-turn={off()?.turn ?? "none"} data-sounding={props.heard?.sounding ?? false} aria-label={label()}>
      <span class="tuner-name" aria-hidden="true">
        {parts().name}
        <small>{parts().octave}</small>
      </span>
      <span class="tuner-bar" aria-hidden="true">
        <Show when={off()}>{(now) => <span class="tuner-mark" style={{ left: `${now().place}%` }} />}</Show>
      </span>
      <span class="tuner-value num" aria-hidden="true">
        <Show when={off()}>
          {(now) => (
            <>
              {now().text} {now().turn === "ok" ? "✓" : now().turn === "up" ? "↑" : "↓"}
              <Show when={props.words && now().turn !== "ok"}>
                <span class="tuner-word"> {now().turn === "up" ? m.tunerUp() : m.tunerDown()}</span>
              </Show>
            </>
          )}
        </Show>
      </span>
    </li>
  );
}

export const tunerPanel: PanelDefinition = {
  id: "tuner",
  title: () => m.panelTuner(),
  defaultEdge: "right",
  order: 30,
  defaultSize: 320,
  minimumSize: 150,
  defaultVisible: false,
  shortcut: "panelTuner",
  component: TunerPanel,
};
