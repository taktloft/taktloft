// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The lyrics entry (M3): a small panel over the score where the syllables are typed one by one.
// The engine puts each syllable on the sung beat at the cursor and moves the cursor to the next
// one (crates/engine/src/edit/lyrics.rs), so the score view follows. Space or Tab commit and
// move on, "-" commits with a hyphen, Shift+Tab or Backspace on an empty field go back,
// Enter commits and leaves, Escape leaves. The inspector has the same line choice.

import { createSignal } from "solid-js";
import { editorApi } from "./editor-api";
import { m } from "./i18n";
import { asError } from "./messagestack";
import type { ShowMessage } from "./messagestackview";

export const LYRIC_LINES = 5;

const [line, setLine] = createSignal(0);
/** The lyric line (0–4) that typing and pasting write to; shared by the entry and the inspector. */
export const lyricLine = line;
export const setLyricLine = (value: number): void => {
  setLine(Math.max(0, Math.min(LYRIC_LINES - 1, value)));
};

export interface LyricsEntry {
  open(): void;
  close(): void;
  readonly isOpen: boolean;
}

/** Makes the entry panel (hidden until opened). `canvas` gets the focus back when it closes. */
export function installLyricsEntry(canvas: HTMLCanvasElement, showMessage: ShowMessage): LyricsEntry {
  const panel = document.createElement("div");
  panel.className = "lyrics-entry";
  panel.setAttribute("role", "group");
  panel.hidden = true;
  const title = document.createElement("strong");
  const lineLabel = document.createElement("label");
  const select = document.createElement("select");
  select.id = "lyrics-line";
  for (let n = 0; n < LYRIC_LINES; n++) select.add(new Option(String(n + 1), String(n)));
  const input = document.createElement("input");
  input.type = "text";
  input.id = "lyrics-input";
  input.autocomplete = "off";
  input.spellcheck = false;
  const hint = document.createElement("span");
  hint.className = "lyrics-hint";
  const status = document.createElement("span");
  status.className = "lyrics-status";
  status.setAttribute("aria-live", "polite");
  const pasteToggle = document.createElement("button");
  pasteToggle.type = "button";
  pasteToggle.id = "lyrics-paste-toggle";
  const done = document.createElement("button");
  done.type = "button";
  done.id = "lyrics-done";
  const paste = document.createElement("div");
  paste.className = "lyrics-paste";
  paste.hidden = true;
  const area = document.createElement("textarea");
  area.id = "lyrics-paste-text";
  area.rows = 4;
  const spread = document.createElement("button");
  spread.type = "button";
  spread.id = "lyrics-spread";
  paste.append(area, spread);
  const row = document.createElement("div");
  row.className = "lyrics-row";
  lineLabel.append(document.createElement("span"), select);
  row.append(title, lineLabel, input, pasteToggle, done);
  panel.append(row, hint, status, paste);
  document.body.append(panel);

  function words(): void {
    title.textContent = m.lyricsTitle();
    (lineLabel.firstChild as HTMLElement).textContent = m.lyricsLine();
    input.setAttribute("aria-label", m.lyricsSyllable());
    hint.textContent = m.lyricsHint();
    pasteToggle.textContent = m.lyricsPasteToggle();
    done.textContent = m.lyricsDone();
    area.placeholder = m.lyricsPastePlaceholder();
    area.setAttribute("aria-label", m.lyricsPastePlaceholder());
    spread.textContent = m.lyricsSpread();
    panel.setAttribute("aria-label", m.lyricsTitle());
  }

  /** Shows the syllable the beat at the cursor already has on the current line. */
  async function refresh(): Promise<void> {
    const info = await editorApi().inspect(true);
    const beats = info?.beats;
    const syllables = beats && beats.lyrics !== "mixed" ? beats.lyrics : null;
    input.value = syllables?.[line()] ?? "";
    status.textContent = beats && beats.sung === false ? m.lyricsNotSung() : "";
    input.select();
  }

  async function step(text: string | undefined, move: 0 | 1 | 2): Promise<void> {
    // The field is free for the next syllable at once; `refresh` fills in what that beat has.
    if (move !== 0) input.value = "";
    try {
      await editorApi().setLyric(line(), text, move);
    } catch (error) {
      showMessage(m.error({ message: String(error) }), asError);
    }
    if (move !== 0) await refresh();
  }

  function close(): void {
    if (panel.hidden) return;
    panel.hidden = true;
    paste.hidden = true;
    canvas.focus();
  }

  input.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    const text = input.value.trim();
    if (event.key === "Escape") {
      event.preventDefault();
      close();
    } else if (event.key === "Enter") {
      event.preventDefault();
      void step(text, 0).then(close);
    } else if (event.key === "Tab" && event.shiftKey) {
      event.preventDefault();
      void step(text, 2);
    } else if (event.key === " " || event.key === "Tab") {
      event.preventDefault();
      void step(text, 1);
    } else if (event.key === "-" && text !== "" && !text.endsWith("-")) {
      // The word goes on in the next syllable.
      event.preventDefault();
      void step(`${text}-`, 1);
    } else if (event.key === "Backspace" && input.value === "") {
      event.preventDefault();
      void step(undefined, 2);
    }
  });
  select.addEventListener("change", () => {
    setLyricLine(Number(select.value));
    void refresh();
    input.focus();
  });
  pasteToggle.addEventListener("click", () => {
    paste.hidden = !paste.hidden;
    if (!paste.hidden) area.focus();
  });
  spread.addEventListener("click", () => {
    const text = area.value;
    if (text.trim() === "") return;
    void editorApi()
      .pasteLyrics(line(), text)
      .then(() => {
        area.value = "";
        paste.hidden = true;
        return refresh();
      })
      .catch((error) => showMessage(m.error({ message: String(error) }), asError));
  });
  done.addEventListener("click", close);
  panel.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && event.target !== input) {
      event.preventDefault();
      close();
    }
  });

  return {
    open() {
      words();
      select.value = String(line());
      const rect = canvas.getBoundingClientRect();
      panel.style.left = `${Math.max(8, rect.left + 12)}px`;
      panel.style.bottom = `${Math.max(8, window.innerHeight - rect.bottom + 12)}px`;
      panel.hidden = false;
      input.focus();
      void refresh();
    },
    close,
    get isOpen() {
      return !panel.hidden;
    },
  };
}
