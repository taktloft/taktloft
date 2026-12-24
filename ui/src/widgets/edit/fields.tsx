// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The fields the Edit panel's sections are made of.

import { createEffect, createRenderEffect, createSignal, For, type JSX, Show } from "solid-js";
import { m } from "../../i18n";

export function Row(props: { label: string; children: JSX.Element; onLabelTripleClick?: (label: HTMLElement) => void }) {
  return (
    <label class="edit-row">
      <span
        // A third click in a row would select the label's text.
        onMouseDown={(event) => props.onLabelTripleClick && event.detail > 1 && event.preventDefault()}
        onClick={(event) => event.detail === 3 && props.onLabelTripleClick?.(event.currentTarget)}
      >
        {props.label}
      </span>
      {props.children}
    </label>
  );
}

/**
 * Shows `value` in `input`, but leaves text the user is typing there alone until it is confirmed
 * (change) or left (blur). The Edit panel's data catches up when edits pause: after a change, its
 * new value can land while the user already types the next one, and replacing the typed text
 * lost that change (#652).
 */
export function keepTyped(input: HTMLInputElement, value: () => string | number): void {
  let typing = false;
  input.addEventListener("input", () => (typing = true));
  input.addEventListener("change", () => (typing = false));
  input.addEventListener("blur", () => (typing = false));
  createRenderEffect(() => {
    const shown = String(value());
    if (!typing) input.value = shown;
  });
}

export function TextField(props: { label: string; value: string; placeholder?: string; onCommit: (value: string) => void }) {
  return (
    <Row label={props.label}>
      <input
        type="text"
        ref={(input) => keepTyped(input, () => props.value)}
        placeholder={props.placeholder}
        onChange={(event) => props.onCommit(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
        }}
      />
    </Row>
  );
}

/**
 * A slider with a number input next to it. The slider commits when it is let go (a drag is
 * one undo step), the number when it is confirmed; both show the value while it moves.
 */
export function SliderField(props: {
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
  onLabelTripleClick?: (label: HTMLElement) => void;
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
    <Row label={props.label} onLabelTripleClick={props.onLabelTripleClick}>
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
          ref={(input) => keepTyped(input, () => Number(value().toFixed(2)))}
          disabled={props.disabled}
          onChange={(event) => commit(Number(event.currentTarget.value))}
        />
      </span>
    </Row>
  );
}

/** A checkbox that can show "mixed" (some of the selection have it). */
export function Check(props: { label: string; value: boolean | "mixed" | undefined; onCommit: (value: boolean) => void; disabled?: boolean; title?: string }) {
  return (
    <label class="edit-check" title={props.title}>
      <input
        type="checkbox"
        checked={props.value === true}
        disabled={props.disabled}
        ref={(input) => createEffect(() => (input.indeterminate = props.value === "mixed"))}
        onChange={(event) => props.onCommit(event.currentTarget.checked)}
      />
      <span>{props.label}</span>
    </label>
  );
}

export function SelectField(props: {
  label: string;
  value: string;
  options: Array<[string, string]>;
  onCommit: (value: string) => void;
}) {
  return (
    <Row label={props.label}>
      <select value={props.value} onChange={(event) => props.onCommit(event.currentTarget.value)}>
        <Show when={props.value === "mixed"}>
          <option value="mixed">{m.inspectorMixed()}</option>
        </Show>
        <For each={props.options}>
          {([value, label]) => (
            <option value={value} selected={value === props.value}>
              {label}
            </option>
          )}
        </For>
      </select>
    </Row>
  );
}

/** A row of toggle buttons under one label (a group, not a `<label>`: a click on the label
 *  text must not press the first button). */
export function Toggles(props: {
  label: string;
  /** `glyph`: the text is a sign of the music font. */
  items: Array<{ text: string; title: string; pressed: boolean; onToggle: () => void; glyph?: boolean }>;
}) {
  return (
    <div class="edit-row" role="group" aria-label={props.label}>
      <span>{props.label}</span>
      <span class="edit-buttons edit-toggles">
        <For each={props.items}>
          {(item) => (
            <button type="button" aria-pressed={item.pressed} title={item.title} aria-label={item.title} onClick={() => item.onToggle()}>
              <Show when={item.glyph} fallback={item.text}>
                <span class="edit-glyph">{item.text}</span>
              </Show>
            </button>
          )}
        </For>
      </span>
    </div>
  );
}
