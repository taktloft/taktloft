// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The fields the Edit panel's sections are made of.

import { createEffect, For, type JSX, Show } from "solid-js";
import { m } from "../../i18n";

export function Row(props: { label: string; children: JSX.Element }) {
  return (
    <label class="edit-row">
      <span>{props.label}</span>
      {props.children}
    </label>
  );
}

export function TextField(props: { label: string; value: string; placeholder?: string; onCommit: (value: string) => void }) {
  return (
    <Row label={props.label}>
      <input
        type="text"
        value={props.value}
        placeholder={props.placeholder}
        onChange={(event) => props.onCommit(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
        }}
      />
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
  items: Array<{ text: string; title: string; pressed: boolean; onToggle: () => void }>;
}) {
  return (
    <div class="edit-row" role="group" aria-label={props.label}>
      <span>{props.label}</span>
      <span class="edit-buttons edit-toggles">
        <For each={props.items}>
          {(item) => (
            <button type="button" aria-pressed={item.pressed} title={item.title} aria-label={item.title} onClick={() => item.onToggle()}>
              {item.text}
            </button>
          )}
        </For>
      </span>
    </div>
  );
}
