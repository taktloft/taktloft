// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A level or a pan as a number: a click makes it a field to type in.

import { createSignal, Show } from "solid-js";
import { m } from "../i18n";
import { dbText } from "../tracks";
import { panValueText, parsePan, parseVolume, volumeText } from "../widgets/valueparse";

export function MixField(props: {
  pan?: boolean;
  value: number;
  display?: number | null;
  onChange: (value: number) => void;
}) {
  const label = () => (props.pan ? m.mixPanKnob() : m.mixTypeValue());
  const text = () => (props.pan ? panValueText : dbText)(props.display ?? props.value);
  const [editing, setEditing] = createSignal(false);
  let button: HTMLButtonElement | undefined;

  function apply(input: HTMLInputElement): void {
    const typed = (props.pan ? parsePan : parseVolume)(input.value);
    if (typed === null) {
      input.setAttribute("aria-invalid", "true");
      input.select();
      return;
    }
    props.onChange(typed);
    finish();
  }
  function finish(): void {
    setEditing(false);
    queueMicrotask(() => button?.focus());
  }

  return (
    <Show
      when={editing()}
      fallback={
        <button
          type="button"
          ref={button}
          class={props.pan ? "pan-readout" : "db-readout"}
          title={label()}
          aria-label={`${label()}: ${text()}`}
          onClick={() => setEditing(true)}
        >
          {text()}
        </button>
      }
    >
      <input
        type="text"
        class={props.pan ? "pan-input" : "db-input"}
        aria-label={label()}
        onInput={(event) => event.currentTarget.removeAttribute("aria-invalid")}
        value={(props.pan ? panValueText : volumeText)(props.value)}
        ref={(input) => queueMicrotask(() => (input.focus(), input.select()))}
        onKeyDown={(event) => {
          // Typing must not reach the score's shortcuts.
          event.stopPropagation();
          if (event.key === "Enter") {
            event.preventDefault();
            apply(event.currentTarget);
          } else if (event.key === "Escape") {
            event.preventDefault();
            finish();
          }
        }}
        onBlur={() => setEditing(false)}
      />
    </Show>
  );
}
