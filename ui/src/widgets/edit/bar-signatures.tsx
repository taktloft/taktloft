// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The bar's time signature, key and clef as they stand on the staff (#205). A click on one opens
// its choices, and how far a change reaches, in a box beside it.

import { createSignal, For, type JSX, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import type { BarJson, ClefJson } from "../../bridge/api";
import { m } from "../../i18n";
import { Toolbar } from "../palette";
import { Popover } from "../popover";
import { ClefSign, KeySign, TimeSign } from "../signs";
import { clefKey, clefLabel, clefOptions, keyName, keyOptions } from "./bar-names";
import { Check, keepTyped, SelectField } from "./fields";
import { change } from "./inspection";

/** The time signatures one click away. */
const PRESETS: Array<[number, number]> = [
  [4, 4],
  [3, 4],
  [2, 4],
  [6, 8],
  [12, 8],
  [5, 4],
  [6, 4],
  [7, 8],
  [3, 8],
  [9, 8],
];

/** How far a change reaches: the same for all three, and kept while the panel is open. */
const [scope, setScope] = createSignal<"bar" | "untilNextChange">("untilNextChange");

function Reaches(): JSX.Element {
  return (
    <SelectField
      label={m.inspectorScope()}
      value={scope()}
      options={[
        ["untilNextChange", m.inspectorScopeUntil()],
        ["bar", m.inspectorScopeBar()],
      ]}
      onCommit={(v) => setScope(v as "bar" | "untilNextChange")}
    />
  );
}

/** A tile with music on a staff, and the box it opens. */
function StaffTile(props: { id: string; label: string; value: string; width?: number; face: JSX.Element; children: (close: () => void) => JSX.Element }): JSX.Element {
  const [open, setOpen] = createSignal(false);
  let button!: HTMLButtonElement;
  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) button.focus({ preventScroll: true });
  };
  const name = () => m.barSignature({ kind: props.label, value: props.value });
  return (
    <>
      <button
        ref={button}
        type="button"
        class="palette-button staff-tile"
        tabindex="-1"
        data-field={props.id}
        aria-haspopup="dialog"
        aria-expanded={open()}
        aria-label={name()}
        title={name()}
        onClick={() => setOpen(!open())}
      >
        {props.face}
      </button>
      <Show when={open()}>
        <Popover anchor={button} label={props.label} width={props.width ?? 330} place="beside" onClose={close}>
          <div class="edit-fields">{props.children(() => close(true))}</div>
        </Popover>
      </Show>
    </>
  );
}

function TimeFields(props: { app: AppStore; bar: BarJson; onDone: () => void }): JSX.Element {
  const set = (value: [number, number]) => void change(props.app, { timeSignature: { value, scope: scope() } });
  return (
    <>
      <span class="edit-pair edit-time">
        <input
          type="number"
          min="1"
          max="32"
          ref={(input) => keepTyped(input, () => props.bar.timeSignature[0])}
          aria-label={m.inspectorBeatsPerBar()}
          onChange={(event) => set([Number(event.currentTarget.value), props.bar.timeSignature[1]])}
        />
        <span>/</span>
        <select
          value={String(props.bar.timeSignature[1])}
          aria-label={m.inspectorBeatUnit()}
          onChange={(event) => set([props.bar.timeSignature[0], Number(event.currentTarget.value)])}
        >
          <For each={[1, 2, 4, 8, 16, 32]}>{(d) => <option value={String(d)}>{d}</option>}</For>
        </select>
      </span>
      <div class="edit-chips" role="group" aria-label={m.inspectorTimePresets()} data-field="time-presets">
        <For each={PRESETS}>
          {(preset) => (
            <button
              type="button"
              aria-pressed={preset.join() === props.bar.timeSignature.join()}
              onClick={() => {
                set(preset);
                props.onDone();
              }}
            >
              {preset.join("/")}
            </button>
          )}
        </For>
      </div>
      <Check label={m.barFreeTime()} value={props.bar.freeTime} onCommit={(freeTime) => void change(props.app, { bar: { freeTime } })} />
      <Reaches />
    </>
  );
}

function KeyFields(props: { app: AppStore; bar: BarJson }): JSX.Element {
  const key = () => props.bar.keySignature;
  const set = (accidentals: number, minor: boolean) => void change(props.app, { keySignature: { value: { accidentals, minor }, scope: scope() } });
  return (
    <>
      <SelectField
        label={m.inspectorKeySignature()}
        value={String(key().accidentals)}
        options={keyOptions(key().minor)}
        onCommit={(accidentals) => set(Number(accidentals), key().minor)}
      />
      <Check label={m.inspectorMinor()} value={key().minor} onCommit={(minor) => set(key().accidentals, minor)} />
      <Reaches />
    </>
  );
}

function ClefFields(props: { app: AppStore; clef: ClefJson; onDone: () => void }): JSX.Element {
  return (
    <>
      <div class="sign-names clef-names">
        <Toolbar label={m.barClef()}>
          <For each={clefOptions(props.clef)}>
            {(clef) => (
              <button
                type="button"
                class="sign-named"
                tabindex="-1"
                aria-pressed={clefKey(clef) === clefKey(props.clef)}
                onClick={() => {
                  void change(props.app, { clef: { value: clef, scope: scope() } });
                  props.onDone();
                }}
              >
                <span class="palette-sign" aria-hidden="true">
                  <ClefSign clef={clef} listed />
                </span>
                <span>{clefLabel(clef)}</span>
              </button>
            )}
          </For>
        </Toolbar>
      </div>
      <Reaches />
    </>
  );
}

export function SignatureTiles(props: { app: AppStore; bar: BarJson }): JSX.Element {
  return (
    <section class="palette-group" data-group="signatures">
      <h2>{props.bar.clef ? m.barSignatures() : m.barSignaturesNoClef()}</h2>
      <Toolbar label={m.barSignatures()} columns={props.bar.clef ? 3 : 2}>
        <StaffTile id="time" label={m.inspectorTimeSignature()} value={props.bar.timeSignature.join("/")} face={<TimeSign time={props.bar.timeSignature} />}>
          {(done) => <TimeFields app={props.app} bar={props.bar} onDone={done} />}
        </StaffTile>
        <StaffTile id="key" label={m.inspectorKeySignature()} value={keyName(props.bar.keySignature)} face={<KeySign accidentals={props.bar.keySignature.accidentals} />}>
          {() => <KeyFields app={props.app} bar={props.bar} />}
        </StaffTile>
        <Show when={props.bar.clef}>
          {(clef) => (
            <StaffTile id="clef" label={m.barClef()} value={clefLabel(clef())} width={400} face={<ClefSign clef={clef()} />}>
              {(done) => <ClefFields app={props.app} clef={clef()} onDone={done} />}
            </StaffTile>
          )}
        </Show>
      </Toolbar>
      <Show when={props.bar.index === 0}>
        <Check
          label={m.barPickup()}
          title={m.barPickupHint()}
          value={props.bar.pickup}
          onCommit={(pickup) => void change(props.app, { bar: { pickup } })}
        />
      </Show>
    </section>
  );
}

