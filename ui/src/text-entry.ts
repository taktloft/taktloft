// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The free text of a beat, typed where it stands on the score (#138): a field over the beat, with
// the texts the song has already below it. Enter keeps the text, Tab keeps it and goes to the
// next beat (Shift+Tab to the one before), Escape leaves it as it was, an empty field removes it.
// ↓ and ↑ choose one of the offered texts. Leaving the field any other way keeps what was typed.

import type { BeatText } from "./bridge/api";
import { editorApi } from "./editor-api";
import { m } from "./i18n";
import { asError, asWarning } from "./messagestack";
import type { ShowMessage } from "./messagestackview";
import { matchingTexts, splitAtMatch } from "./textmatch";
import type { ScoreView } from "./view";
import "./text-entry.css";

/** The size of the texts in the score, in staff spaces (crates/layout/src/column/text.rs). */
const TEXT_SIZE = 1.4;
/** The field's text is as big as the score's, within what can be read and typed in. */
const SMALLEST = 13;
const LARGEST = 28;
/** Kept free at the edges of the window. */
const EDGE = 4;

export interface TextEntry {
  /** Opens the field at the cursor's beat. */
  open(): void;
  readonly isOpen: boolean;
}

export function installTextEntry(view: ScoreView, showMessage: ShowMessage): TextEntry {
  const { canvas } = view;
  const panel = document.createElement("div");
  panel.className = "text-entry";
  panel.setAttribute("role", "group");
  panel.hidden = true;
  const input = document.createElement("input");
  input.type = "text";
  input.id = "text-entry-input";
  input.maxLength = 200;
  input.autocomplete = "off";
  input.spellcheck = false;
  input.setAttribute("role", "combobox");
  input.setAttribute("aria-controls", "text-entry-list");
  input.setAttribute("aria-autocomplete", "list");
  const below = document.createElement("div");
  below.className = "text-entry-below";
  const list = document.createElement("div");
  list.id = "text-entry-list";
  list.setAttribute("role", "listbox");
  const hint = document.createElement("p");
  below.append(list, hint);
  panel.append(input, below);
  document.body.append(panel);

  let known: BeatText[] = [];
  let offered: BeatText[] = [];
  let chosen = -1;
  /** What was typed before a text was chosen with the arrow keys. */
  let typed = "";
  /** What the beat had when the field came to it. */
  let before = "";
  /** The step being made: the field is left only after it. */
  let busy = false;
  let place: { x: number; y: number; space: number } | null = null;

  /** Puts the field where the beat's text is, inside the window. */
  function position(): void {
    if (panel.hidden) return;
    place = view.textPlace() ?? place;
    if (!place) return;
    const box = canvas.getBoundingClientRect();
    const size = Math.min(LARGEST, Math.max(SMALLEST, TEXT_SIZE * place.space));
    input.style.fontSize = `${size}px`;
    // Wide enough for its text, and for the hint under it.
    input.style.width = `${Math.max(9, Math.min(36, input.value.length + 2))}ch`;
    const wide = input.getBoundingClientRect().width;
    const width = Math.max(wide, below.getBoundingClientRect().width);
    const within = (at: number, length: number, end: number) => Math.max(EDGE, Math.min(at, end - length - EDGE));
    // The field stays at its beat, also where what is below it has to go to the left.
    const field = within(Math.max(box.left, box.left + place.x - 9), wide, window.innerWidth);
    const left = within(field, width, window.innerWidth);
    const top = Math.max(box.top, box.top + place.y - size * 0.96 - 3);
    input.style.marginLeft = `${field - left}px`;
    panel.style.left = `${left}px`;
    panel.style.top = `${within(top, panel.offsetHeight, window.innerHeight)}px`;
  }

  function offer(): void {
    offered = matchingTexts(known, typed);
    list.replaceChildren(
      ...offered.map((text, k) => {
        const row = document.createElement("div");
        row.id = `text-entry-${k}`;
        row.setAttribute("role", "option");
        const words = document.createElement("span");
        const [start, match, end] = splitAtMatch(text.text, typed);
        const strong = document.createElement("strong");
        strong.textContent = match;
        words.append(start, strong, end);
        const used = document.createElement("small");
        used.textContent = m.textUsed({ count: text.count });
        row.append(words, used);
        // Pressing the mouse would take the focus from the field, which keeps what was typed.
        row.addEventListener("mousedown", (event) => event.preventDefault());
        row.addEventListener("click", () => void keep(text.text, 0));
        return row;
      }),
    );
    list.hidden = offered.length === 0;
    input.setAttribute("aria-expanded", String(offered.length > 0));
    choose(-1);
  }

  /** Marks an offered text and puts it into the field; -1: what was typed. */
  function choose(k: number): void {
    chosen = k;
    [...list.children].forEach((row, n) => row.setAttribute("aria-selected", String(n === k)));
    if (k < 0) input.removeAttribute("aria-activedescendant");
    else input.setAttribute("aria-activedescendant", `text-entry-${k}`);
    const text = offered[k]?.text ?? typed;
    if (input.value !== text) input.value = text;
    position();
  }

  /** Shows the text of the cursor's beat. */
  async function load(): Promise<void> {
    const [info, texts] = await Promise.all([editorApi().inspect(true), view.transport.texts()]);
    known = texts;
    before = info?.beats?.text ?? "";
    typed = before;
    input.value = before;
    offer();
    input.select();
  }

  /** Writes `text` on the beat and goes on (1 next, 2 previous beat) or leaves the field (0). */
  async function keep(text: string, move: 0 | 1 | 2): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      if (move !== 0 || text.trim() !== before) await editorApi().setText(text, move);
      if (move === 0) close();
      else await load();
    } catch (error) {
      close();
      showMessage(m.error({ message: String(error) }), asError);
    } finally {
      busy = false;
    }
  }

  function close(focus = true): void {
    if (panel.hidden) return;
    panel.hidden = true;
    place = null;
    if (focus) canvas.focus();
  }

  input.addEventListener("input", () => {
    typed = input.value;
    offer();
  });
  input.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    const { key } = event;
    if (key === "Escape") close();
    else if (key === "Enter") void keep(input.value, 0);
    else if (key === "Tab") void keep(input.value, event.shiftKey ? 2 : 1);
    else if (key === "ArrowDown" && offered.length > 0) choose(chosen + 1 < offered.length ? chosen + 1 : -1);
    else if (key === "ArrowUp" && offered.length > 0) choose(chosen < 0 ? offered.length - 1 : chosen - 1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  });
  // A click elsewhere keeps the text, on the beat it was typed for: `set` takes the cursor as it
  // is now, before the click moves it, and leaves it alone.
  input.addEventListener("blur", () => {
    if (panel.hidden || busy) return;
    const text = input.value;
    close(false);
    if (text.trim() === before) return;
    editorApi()
      .set({ beatEffects: { text } }, true)
      .catch((error) => showMessage(m.error({ message: String(error) }), asError));
  });
  view.onCamera(position);
  view.onUpdate(() => requestAnimationFrame(position));
  window.addEventListener("resize", position);

  return {
    open() {
      if (!view.cursorBeat()) {
        showMessage(m.problemNoBeat(), asWarning);
        return;
      }
      input.setAttribute("aria-label", m.textLabel());
      panel.setAttribute("aria-label", m.textLabel());
      list.setAttribute("aria-label", m.textUsedBefore());
      hint.textContent = m.textHint();
      known = [];
      typed = "";
      input.value = "";
      panel.hidden = false;
      offer();
      input.focus();
      busy = true;
      load()
        .catch((error) => {
          close();
          showMessage(m.error({ message: String(error) }), asError);
        })
        .finally(() => (busy = false));
    },
    get isOpen() {
      return !panel.hidden;
    },
  };
}
