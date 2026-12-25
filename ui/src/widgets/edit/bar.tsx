// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The bar's fields (#205): its signatures on the staff, repeats, section, tempo and feel, and the
// marks and jumps.

import { type JSX, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import { type BarJson, MAX_REPEAT, type TripletFeel } from "../../bridge/api";
import { m } from "../../i18n";
import { PaletteButtons } from "../edit-tiles";
import { TileGroup } from "../palette";
import { MoreTile } from "../sign-menu";
import { feelLabel, FEELS } from "./bar-names";
import { SignatureTiles } from "./bar-signatures";
import { moreRepeats, moreSigns, repeats, signs } from "./bar-tiles";
import { FeelMark } from "./feelmark";
import { keepTyped, Row, SelectField, TextField } from "./fields";
import { change, useInspection } from "./inspection";

export function BarFields(props: { app: AppStore }) {
  const data = useInspection();
  return (
    <Show when={data()?.bar} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(b) => (
        <div class="bar-tab">
          <SignatureTiles app={props.app} bar={b()} />
          <TileGroup id="repeats" title={m.barRepeats()} columns={8} below={<RepeatCount app={props.app} bar={b()} />}>
            <PaletteButtons items={repeats} />
            <MoreTile group={m.barRepeats()} used={repeats} rare={moreRepeats} />
          </TileGroup>
          <SectionTempoFeel app={props.app} bar={b()} />
          <TileGroup id="signs" title={m.barSigns()} columns={7}>
            <PaletteButtons items={signs} />
            <MoreTile group={m.barSigns()} used={signs} rare={moreSigns} />
          </TileGroup>
        </div>
      )}
    </Show>
  );
}

/** How often a repeat is played, at its end. */
function RepeatCount(props: { app: AppStore; bar: BarJson }): JSX.Element {
  return (
    <Show when={props.bar.repeatEnd !== null}>
      <Row label={m.inspectorRepeatCount()}>
        <input
          type="number"
          min="2"
          max={MAX_REPEAT}
          ref={(input) => keepTyped(input, () => props.bar.repeatEnd ?? 2)}
          onChange={(event) => {
            const times = Math.round(Number(event.currentTarget.value));
            const clamped = Number.isFinite(times) ? Math.min(MAX_REPEAT, Math.max(2, times)) : 2;
            event.currentTarget.value = String(clamped);
            void change(props.app, { bar: { repeatEnd: clamped } });
          }}
        />
      </Row>
    </Show>
  );
}

/** A label with a short and a long field after it. */
function TwoFields(props: { id: string; label: string; short: JSX.Element; children: JSX.Element }): JSX.Element {
  return (
    <div class="edit-row edit-two" role="group" aria-label={props.label} data-field={props.id}>
      <span>{props.label}</span>
      <span class="edit-pair">
        {props.short}
        {props.children}
      </span>
    </div>
  );
}

const leaveOnEnter = (event: KeyboardEvent & { currentTarget: HTMLInputElement }) => {
  if (event.key === "Enter") event.currentTarget.blur();
};

function SectionTempoFeel(props: { app: AppStore; bar: BarJson }): JSX.Element {
  const bar = () => props.bar;
  const setSection = (letter: string, name: string) => void change(props.app, { section: letter === "" && name === "" ? null : { letter, name } });
  const setTempo = (beatsPerMinute: number, text?: string) =>
    void change(props.app, {
      tempo: { beatsPerMinute, beatUnit: bar().tempo?.beatUnit ?? [1, 4], ramp: bar().tempo?.ramp ?? false, ...(text === undefined ? {} : { text }) },
    });
  const changesHere = () => bar().tempoChangeHere !== null;
  return (
    <section class="palette-group" data-group="section">
      <h2>{m.barSectionTempoFeel()}</h2>
      <div class="edit-fields">
        <TwoFields
          id="section"
          label={m.barSection()}
          short={
            <input
              type="text"
              aria-label={m.inspectorSectionLetter()}
              title={m.inspectorSectionLetter()}
              ref={(input) => keepTyped(input, () => bar().section?.letter ?? "")}
              onChange={(event) => setSection(event.currentTarget.value, bar().section?.name ?? "")}
              onKeyDown={leaveOnEnter}
            />
          }
        >
          <input
            type="text"
            aria-label={m.inspectorSection()}
            title={m.inspectorSection()}
            ref={(input) => keepTyped(input, () => bar().section?.name ?? "")}
            onChange={(event) => setSection(bar().section?.letter ?? "", event.currentTarget.value)}
            onKeyDown={leaveOnEnter}
          />
        </TwoFields>
        <TwoFields
          id="tempo"
          label={m.barTempo()}
          short={
            <input
              type="number"
              min="20"
              max="400"
              aria-label={m.inspectorTempo()}
              title={m.inspectorTempo()}
              ref={(input) => keepTyped(input, () => bar().tempo?.beatsPerMinute ?? 120)}
              onChange={(event) => setTempo(Number(event.currentTarget.value))}
            />
          }
        >
          <input
            type="text"
            aria-label={m.inspectorTempoText()}
            title={m.inspectorTempoText()}
            placeholder={m.inspectorTempoTextHint()}
            ref={(input) => keepTyped(input, () => (changesHere() ? (bar().tempo?.text ?? "") : ""))}
            onChange={(event) => {
              // A text at a bar without a tempo change starts one there, at the tempo in force.
              const text = event.currentTarget.value;
              if (text.trim() !== "" || changesHere()) setTempo(bar().tempo?.beatsPerMinute ?? 120, text);
            }}
            onKeyDown={leaveOnEnter}
          />
          <Show when={changesHere()}>
            <button type="button" title={m.inspectorTempoRemove()} aria-label={m.inspectorTempoRemove()} onClick={() => void change(props.app, { tempo: null })}>
              ×
            </button>
          </Show>
        </TwoFields>
        <SelectField
          label={m.inspectorTripletFeel()}
          value={bar().tripletFeel}
          options={FEELS.map((f): [string, string] => [f, feelLabel(f)])}
          onCommit={(f) => void change(props.app, { bar: { tripletFeel: f as TripletFeel } })}
        />
        <Show when={bar().tripletFeel !== "none" && (bar().tripletFeel as Exclude<TripletFeel, "none">)} keyed>
          {(feel) => <FeelMark feel={feel} />}
        </Show>
        <Show when={bar().groove !== null && bar().tripletFeel !== "none"}>
          <p class="pending edit-hint" data-field="groove-overrides">
            {m.inspectorGrooveOverrides({ feel: feelLabel(bar().tripletFeel) })}
          </p>
        </Show>
      </div>
    </section>
  );
}

/** The text above the bar's first beat, folded in the Bar tab. */
export function BarTextFields(props: { app: AppStore }) {
  const data = useInspection();
  const text = () => data()?.bar?.text ?? null;
  return (
    <Show when={text() !== null} fallback={<p class="pending">{m.problemNoBeat()}</p>}>
      <TextField label={m.barText()} value={text() ?? ""} onCommit={(value) => void change(props.app, { bar: { text: value } })} />
    </Show>
  );
}
