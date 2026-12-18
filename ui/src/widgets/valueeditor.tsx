// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A small window next to a control (a slider, a knob) in which an exact value is typed: opened
// by a right-click on the control (or the context-menu key). Enter applies it, Escape or a click
// elsewhere closes it unchanged, and a text that can't be read is flagged and keeps the window
// open. It is placed in the document of the window its anchor is in, so it also works in a
// pop-out window, above the anchor when that is in the lower half of the window.

import "./valueeditor.css";
import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { m } from "../i18n";

export interface ValueEditorProps {
  /** The control the window belongs to. */
  anchor: Element;
  /** Switches offer only these two values instead of a text field. */
  binary?: { value: number; off: string; on: string };
  /** What is edited, for people: "Volume of Guitar 1". */
  title: string;
  /** The value as it is written in the field to begin with. */
  text: string;
  /** What may be typed ("dB, −∞ to +10"). */
  hint: string;
  /** The value of a text, or null when it can't be read. */
  parse: (text: string) => number | null;
  /** The value was applied: the window closes after it. */
  onCommit: (value: number) => void;
  /** The window closes (after applying too); `keyed` when Enter or Escape did it, not a click elsewhere. */
  onClose: (keyed?: boolean) => void;
}

export function ValueEditor(props: ValueEditorProps) {
  const doc = props.anchor.ownerDocument;
  const view = doc.defaultView ?? window;
  const zoom = Number(getComputedStyle(doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const rect = props.anchor.getBoundingClientRect();
  const width = 220 * zoom;
  const left = Math.max(4, Math.min(rect.left + rect.width / 2 - width / 2, view.innerWidth - width - 4)) / zoom;
  const above = rect.bottom > view.innerHeight / 2;
  const style = above
    ? { left: `${left}px`, bottom: `${(view.innerHeight - rect.top + 4) / zoom}px` }
    : { left: `${left}px`, top: `${(rect.bottom + 4) / zoom}px` };
  const [invalid, setInvalid] = createSignal(false);
  let element!: HTMLDivElement;
  let input!: HTMLInputElement;

  const outside = (event: MouseEvent) => {
    if (!element.contains(event.target as Node)) props.onClose();
  };
  onMount(() => {
    doc.addEventListener("mousedown", outside, true);
    if (props.binary) element.querySelector<HTMLButtonElement>('button[aria-pressed="true"]')?.focus();
    else {
      input.focus();
      input.select();
    }
  });
  onCleanup(() => doc.removeEventListener("mousedown", outside, true));

  function switchTo(value: number) {
    props.onCommit(value);
    props.onClose(true);
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === "Enter") {
      const value = props.parse(input.value);
      if (value === null) setInvalid(true);
      else {
        props.onCommit(value);
        props.onClose(true);
      }
    } else if (event.key === "Escape") {
      props.onClose(true);
    } else {
      // Typing is not a shortcut of the score (the keys "M", "S", Space, …).
      event.stopPropagation();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  return (
    <Portal mount={doc.body}>
      <div ref={element} class="value-editor" style={style} role="dialog" aria-label={props.title}>
        <Show
          when={props.binary}
          fallback={
            <>
              <label for="value-editor-input">{props.title}</label>
              <input
                ref={input}
                id="value-editor-input"
                type="text"
                inputmode="decimal"
                autocomplete="off"
                spellcheck={false}
                value={props.text}
                aria-invalid={invalid()}
                onInput={() => setInvalid(false)}
                onKeyDown={keydown}
              />
              <span class="value-hint">{invalid() ? m.valueEditorInvalid() : props.hint}</span>
            </>
          }
        >
          {(state) => (
            <>
              <b>{props.title}</b>
              <div
                class="value-switch"
                onKeyDown={(e) => {
                  e.stopPropagation();
                  if (e.key === "Escape") props.onClose(true);
                  if (e.key === "0" || e.key === "1") switchTo(Number(e.key));
                }}
              >
                <button aria-pressed={state().value === 0} onClick={() => switchTo(0)}>
                  {state().off}
                </button>
                <button aria-pressed={state().value === 1} onClick={() => switchTo(1)}>
                  {state().on}
                </button>
              </div>
            </>
          )}
        </Show>
      </div>
    </Portal>
  );
}
