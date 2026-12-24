// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The controls of Page and style, one per kind (app/stylesheet.ts says which setting has which).

import { createSignal, For, type JSX, Match, Show, Switch } from "solid-js";
import type { AppStore } from "../app/store";
import { PAGE_FIELDS, type StyleControl, type StyleKey, type StyleSetting } from "../app/stylesheet";
import type { StylesheetChange, StylesheetJson } from "../bridge/api";
import { m } from "../i18n";
import { keepTyped } from "../widgets/edit/fields";

export interface StyleControlProps {
  app: AppStore;
  setting: StyleSetting;
  style: StylesheetJson;
  set: (changes: StylesheetChange) => void;
}

/** One value: the settings' types differ by key, the engine checks them. */
const one = (key: StyleKey, value: unknown): StylesheetChange => ({ [key]: value }) as StylesheetChange;

type Kind<K extends StyleControl["kind"]> = Extract<StyleControl, { kind: K }>;

export function Control(props: StyleControlProps): JSX.Element {
  const of = <K extends StyleControl["kind"]>(kind: K): Kind<K> | false =>
    props.setting.control.kind === kind ? (props.setting.control as Kind<K>) : false;
  const key = () => props.setting.key;
  const value = () => props.style[key()];
  return (
    <Switch>
      <Match when={of("switch")}>
        {(control) => (
          <input
            type="checkbox"
            role="switch"
            class="style-switch"
            aria-label={props.setting.label()}
            checked={control().inverted ? !value() : Boolean(value())}
            onChange={(event) => props.set(one(key(), control().inverted ? !event.currentTarget.checked : event.currentTarget.checked))}
          />
        )}
      </Match>
      <Match when={of("select")}>
        {(control) => <Choice label={props.setting.label()} value={String(value())} options={control().options} onChoose={(v) => props.set(one(key(), v))} />}
      </Match>
      <Match when={of("buttons")}>
        {(control) => (
          <Buttons label={props.setting.label()} value={String(value())} options={control().options} long={control().long} onChoose={(v) => props.set(one(key(), v))} />
        )}
      </Match>
      <Match when={of("slider")}>{(control) => <Slider {...props} control={control()} />}</Match>
      <Match when={of("text")}>
        {(control) => <PageText {...props} side={control().side} />}
      </Match>
      <Match when={of("paper")}>
        <Paper {...props} />
      </Match>
      <Match when={of("orientation")}>
        <Buttons
          label={props.setting.label()}
          value={props.style.landscape ? "landscape" : "portrait"}
          options={[
            ["portrait", () => m.stylePortrait()],
            ["landscape", () => m.styleLandscape()],
          ]}
          onChoose={(v) => props.set({ landscape: v === "landscape" })}
        />
      </Match>
      <Match when={of("margins")}>
        <Margins {...props} />
      </Match>
      <Match when={of("barNumbers")}>
        <Choice
          label={props.setting.label()}
          value={props.style.barNumbers ? props.style.barNumbering : "none"}
          options={[
            ["every", () => m.styleBarNumbersEvery()],
            ["system", () => m.styleBarNumbersSystem()],
            ["five", () => m.styleBarNumbersFive()],
            ["none", () => m.styleBarNumbersNone()],
          ]}
          onChoose={(v) => props.set(v === "none" ? { barNumbers: false } : ({ barNumbers: true, barNumbering: v } as StylesheetChange))}
        />
      </Match>
      <Match when={of("chordPlace")}>
        <ChordPlace {...props} />
      </Match>
    </Switch>
  );
}

function Choice(props: { label: string; value: string; options: Array<[string, () => string]>; onChoose: (value: string) => void }): JSX.Element {
  return (
    <select aria-label={props.label} value={props.value} onChange={(event) => props.onChoose(event.currentTarget.value)}>
      <For each={props.options}>
        {([value, label]) => (
          <option value={value} selected={value === props.value}>
            {label()}
          </option>
        )}
      </For>
    </select>
  );
}

/** A few choices beside each other; the arrow keys move between them. */
function Buttons(props: {
  label: string;
  value: string;
  options: Array<[string, () => string]>;
  long?: Array<[string, () => string]>;
  onChoose: (value: string) => void;
}): JSX.Element {
  const name = (value: string) => props.long?.find(([v]) => v === value)?.[1]();
  return (
    <span class="style-buttons" role="radiogroup" aria-label={props.label} onKeyDown={radioKeys}>
      <For each={props.options}>
        {([value, label]) => (
          <button
            type="button"
            role="radio"
            aria-checked={value === props.value}
            aria-label={name(value)}
            title={name(value)}
            tabindex={value === props.value ? 0 : -1}
            onClick={() => value !== props.value && props.onChoose(value)}
          >
            {label()}
          </button>
        )}
      </For>
    </span>
  );
}

/** The arrow keys in a group of radio buttons: the next or previous one is chosen. */
function radioKeys(event: KeyboardEvent & { currentTarget: HTMLElement }): void {
  const step = event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
  if (step === 0) return;
  const list = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]')];
  const at = list.indexOf(event.target as HTMLElement);
  if (at < 0) return;
  event.preventDefault();
  event.stopPropagation();
  const next = list[(at + step + list.length) % list.length];
  next?.focus();
  next?.click();
}

/** A slider that applies when it is let go (one undo step) and shows the value while it moves. */
function Slider(props: StyleControlProps & { control: Kind<"slider"> }): JSX.Element {
  const [moving, setMoving] = createSignal<number | null>(null);
  const value = () => moving() ?? Number(props.style[props.setting.key]);
  const text = () => {
    if (props.control.unit === "percent") return `${Math.round(value())} %`;
    // A staff is four staff spaces high.
    const mm = props.control.unit === "mm" ? value() : (value() * props.style.staffSize) / 4;
    return `${mm.toLocaleString(undefined, { maximumFractionDigits: 1 })} mm`;
  };
  const drawn = () => (props.setting.key === "staffSize" ? props.app.state.ui.staffMm : null);
  return (
    <>
      <span class="style-slider">
        <input
          type="range"
          aria-label={props.setting.label()}
          aria-valuetext={text()}
          min={props.control.min}
          max={props.control.max}
          step={props.control.step}
          value={value()}
          onInput={(event) => setMoving(event.currentTarget.valueAsNumber)}
          onChange={(event) => {
            const chosen = event.currentTarget.valueAsNumber;
            setMoving(null);
            props.set(one(props.setting.key, chosen));
          }}
        />
        <output>{text()}</output>
      </span>
      <Show when={drawn() !== null && drawn()! < value() - 0.05 && moving() === null}>
        <p class="style-hint">{m.styleShrunk({ size: drawn()!.toLocaleString(undefined, { maximumFractionDigits: 1 }) })}</p>
      </Show>
    </>
  );
}

/** A number of millimetres; what is out of range is brought into it. */
function Millimetres(props: { label: string; value: number; min: number; max: number; onCommit: (value: number) => void }): JSX.Element {
  return (
    <input
      type="number"
      class="style-number"
      aria-label={props.label}
      title={props.label}
      min={props.min}
      max={props.max}
      step="1"
      ref={(input) => keepTyped(input, () => props.value)}
      onChange={(event) => {
        const typed = event.currentTarget.valueAsNumber;
        const value = Number.isFinite(typed) ? Math.min(props.max, Math.max(props.min, typed)) : props.value;
        event.currentTarget.value = String(value);
        if (value !== props.value) props.onCommit(value);
      }}
    />
  );
}

function Paper(props: StyleControlProps): JSX.Element {
  return (
    <>
      <Choice
        label={props.setting.label()}
        value={props.style.paper}
        options={[
          ["a4", () => "A4"],
          ["letter", () => m.stylePaperLetter()],
          ["a3", () => "A3"],
          ["a5", () => "A5"],
          ["legal", () => m.stylePaperLegal()],
          ["tabloid", () => m.stylePaperTabloid()],
          ["custom", () => m.stylePaperCustom()],
        ]}
        onChoose={(v) => props.set(one("paper", v))}
      />
      <Show when={props.style.paper === "custom"}>
        <span class="style-own-paper">
          <label>
            {m.stylePaperWidth()}
            <Millimetres label={m.stylePaperWidth()} value={props.style.paperWidth} min={80} max={600} onCommit={(v) => props.set({ paperWidth: v })} />
          </label>
          <label>
            {m.stylePaperHeight()}
            <Millimetres label={m.stylePaperHeight()} value={props.style.paperHeight} min={80} max={600} onCommit={(v) => props.set({ paperHeight: v })} />
          </label>
          mm
        </span>
      </Show>
    </>
  );
}

function Margins(props: StyleControlProps): JSX.Element {
  const margin = (key: "marginTop" | "marginBottom" | "marginLeft" | "marginRight", label: string) => (
    <Millimetres label={label} value={props.style[key]} min={0} max={100} onCommit={(v) => props.set(one(key, v))} />
  );
  return (
    <div class="style-margins" data-landscape={props.style.landscape}>
      {margin("marginTop", m.styleMarginTop())}
      {margin("marginLeft", m.styleMarginLeft())}
      <span class="style-sheet" aria-hidden="true" />
      {margin("marginRight", m.styleMarginRight())}
      {margin("marginBottom", m.styleMarginBottom())}
    </div>
  );
}

/** The header or footer text the fields go into: the one edited last. */
let lastText: HTMLInputElement | null = null;

export const sideName = (side: "left" | "center" | "right"): string => ({ left: m.styleLeft(), center: m.styleCenter(), right: m.styleRight() })[side];

function PageText(props: StyleControlProps & { side: "left" | "center" | "right" }): JSX.Element {
  const text = () => String(props.style[props.setting.key]);
  const commit = (input: HTMLInputElement) => {
    if (input.value !== text()) props.set(one(props.setting.key, input.value));
  };
  return (
    <input
      type="text"
      ref={(input) => keepTyped(input, text)}
      style={{ "text-align": props.side }}
      aria-label={props.setting.label()}
      title={text() || props.setting.label()}
      onFocus={(event) => (lastText = event.currentTarget)}
      onChange={(event) => commit(event.currentTarget)}
      onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
    />
  );
}

/** What the texts can say about the song: a click puts it into the text edited last. */
export function PageFields(): JSX.Element {
  let root!: HTMLElement;
  const insert = (field: string) => {
    const inPanel = root.closest(".page-style");
    const input = lastText?.isConnected ? lastText : inPanel?.querySelector<HTMLInputElement>('[data-control="text"] input');
    if (!input) return;
    input.setRangeText(field, input.selectionStart ?? input.value.length, input.selectionEnd ?? input.value.length, "end");
    input.focus();
    // As if typed and confirmed.
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  };
  return (
    <section ref={root}>
      <h3>{m.styleInsert()}</h3>
      <span class="style-fields">
        <For each={PAGE_FIELDS}>
          {([field, label]) => (
            <button type="button" title={field} onMouseDown={(event) => event.preventDefault()} onClick={() => insert(field)}>
              {label()}
            </button>
          )}
        </For>
      </span>
    </section>
  );
}

const DIAGRAM = (x: number, y: number, s: number) =>
  `<g transform="translate(${x} ${y}) scale(${s})"><path d="M0 0h12M0 5h12M0 10h12M0 15h12M0 0v15M4 0v15M8 0v15M12 0v15"/><circle cx="4" cy="7" r="1.6" fill="currentColor"/><circle cx="8" cy="12" r="1.6" fill="currentColor"/></g>`;
const STAFF = (y: number) => `<path d="M4 ${y}h64M4 ${y + 3}h64M4 ${y + 6}h64M4 ${y + 9}h64" stroke-width=".7"/>`;
const row = (y: number, s: number) => [4, 21, 38, 55].map((x) => DIAGRAM(x, y, s)).join("");
const PICTURES: Record<string, string> = {
  above: DIAGRAM(10, 4, 1.1) + DIAGRAM(42, 4, 1.1) + STAFF(34),
  list: row(2, 0.9) + STAFF(26) + STAFF(42),
  both: row(1, 0.7) + DIAGRAM(10, 20, 0.9) + DIAGRAM(42, 20, 0.9) + STAFF(40),
};

/** Where the chord diagrams stand, as pictures. */
function ChordPlace(props: StyleControlProps): JSX.Element {
  const options: Array<[StylesheetJson["chordPlace"], () => string]> = [
    ["above", () => m.styleChordAbove()],
    ["list", () => m.styleChordList()],
    ["both", () => m.styleChordBoth()],
  ];
  return (
    <span class="style-pictures" role="radiogroup" aria-label={props.setting.label()} onKeyDown={radioKeys}>
      <For each={options}>
        {([value, label]) => (
          <button
            type="button"
            role="radio"
            data-value={value}
            aria-checked={props.style.chordPlace === value}
            tabindex={props.style.chordPlace === value ? 0 : -1}
            onClick={() => props.style.chordPlace !== value && props.set({ chordPlace: value })}
          >
            {/* Drawn by us, no user text in it. */}
            <svg viewBox="0 0 72 56" fill="none" stroke="currentColor" stroke-width=".6" aria-hidden="true" innerHTML={PICTURES[value]} />
            {label()}
          </button>
        )}
      </For>
    </span>
  );
}
