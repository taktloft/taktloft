// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The beat's lyrics, text and chord, under the Note tab's tiles.

import { createSignal, For, Index, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import type { ChordEdit, ChordInfo, Inspection } from "../../bridge/api";
import { editorApi } from "../../editor-api";
import { m } from "../../i18n";
import { LYRIC_LINES, lyricLine, setLyricLine } from "../../lyrics";
import { Check, keepTyped, Row, SelectField, TextField } from "./fields";
import { change, useInspection } from "./inspection";
import { asError } from "../../messagestack";

// ---- The selection -----------------------------------------------------------------------------------

/**
 * The beat's lyrics: the line to work on, the syllable of the beat on it, and a text to spread
 * over the sung beats from here on. Writes go through the engine's lyric commands (the same
 * as typing in the lyrics entry), so the beat must be one that can carry a syllable.
 */
export function LyricsFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const syllable = (): string => {
    const lyrics = data()?.beats?.lyrics;
    return lyrics && lyrics !== "mixed" ? (lyrics[lyricLine()] ?? "") : "";
  };
  const sung = (): boolean => data()?.beats?.sung === true;
  const [text, setText] = createSignal("");
  const run = async (work: () => Promise<void>) => {
    try {
      await work();
    } catch (error) {
      props.app.actions.showMessage(m.error({ message: String(error) }), asError);
    }
  };
  return (
    <div class="edit-fields lyrics-fields" role="group" aria-label={m.inspectorLyrics()}>
      <SelectField
        label={m.inspectorLyricsLine()}
        value={String(lyricLine())}
        options={Array.from({ length: LYRIC_LINES }, (_, n): [string, string] => [String(n), String(n + 1)])}
        onCommit={(line) => setLyricLine(Number(line))}
      />
      <Row label={m.inspectorLyricsSyllable()}>
        <input
          type="text"
          class="lyric-syllable"
          ref={(input) => keepTyped(input, () => syllable())}
          disabled={!sung()}
          onChange={(event) => void run(() => editorApi().setLyric(lyricLine(), event.currentTarget.value.trim(), 0))}
          onKeyDown={(event) => {
            if (event.key === "Enter") event.currentTarget.blur();
          }}
        />
      </Row>
      <button type="button" class="lyrics-enter" onClick={() => editorApi().run("enterLyrics")}>
        {m.inspectorLyricsEnter()}
      </button>
      <label class="edit-row lyrics-paste-row">
        <span>{m.inspectorLyricsPaste()}</span>
        <textarea class="lyric-text" rows="3" value={text()} onInput={(event) => setText(event.currentTarget.value)} />
      </label>
      <span class="edit-buttons">
        <button
          type="button"
          class="lyrics-spread"
          disabled={text().trim() === ""}
          onClick={() =>
            void run(async () => {
              await editorApi().pasteLyrics(lyricLine(), text());
              setText("");
            })
          }
        >
          {m.inspectorLyricsSpread()}
        </button>
      </span>
    </div>
  );
}

/** The free text of the beat, or of the first of several; null: they differ. */
export function shownText(d: Inspection | null): string | null {
  const beats = d?.beats;
  // "mixed" can also be the text of a single beat.
  return beats && beats.count > 1 && beats.text === "mixed" ? null : (beats?.text ?? "");
}

/** The free text of the beat (#138), and the way to type it on the score instead. */
export function TextFields(props: { app: AppStore }) {
  const data = useInspection();
  return (
    <div class="edit-fields text-fields" role="group" aria-label={m.textTitle()}>
      <input
        type="text"
        class="beat-text"
        maxLength={200}
        aria-label={m.textLabel()}
        placeholder={shownText(data()) === null ? m.inspectorMixed() : undefined}
        ref={(input) => keepTyped(input, () => shownText(data()) ?? "")}
        onChange={(event) => void change(props.app, { beatEffects: { text: event.currentTarget.value } })}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
        }}
      />
      <button type="button" class="text-enter" onClick={() => editorApi().run("enterText")}>
        {m.textOnScore()}
      </button>
    </div>
  );
}

/** The highest fret the chord editor accepts (the engine's limit). */
const CHORD_MAX_FRET = 30;
/** The fingers a string can have: the value the engine takes, and the label (null: none). */
const FINGER_CHOICES: Array<[string, string | null]> = [["", null], ["0", "T"], ["1", "1"], ["2", "2"], ["3", "3"], ["4", "4"]];

/**
 * The beat's chord: a choice among the chords of the staff, a button that names one from the
 * beat's notes, and a small editor (name, first fret, a fret per string, the diagram's
 * visibility) for the chord the beat shows.
 */
export function ChordFields(props: { app: AppStore }) {
  const data = useInspection();
  const chords = (): ChordInfo[] => data()?.chords ?? [];
  const shown = (): string => {
    const id = data()?.beats?.chord;
    return id === "mixed" ? "mixed" : (id ?? "none");
  };
  const current = (): ChordInfo | null => chords().find((c) => c.id === shown()) ?? null;
  // Saves go one after the other, each on the chord as the engine has it then: the inputs show
  // what the last refresh saw, which may not include the box the user just left.
  let queue: Promise<void> = Promise.resolve();
  const save = (id: string, patch: (fresh: ChordInfo) => Partial<ChordEdit>) => {
    queue = queue.then(async () => {
      const fresh = (await editorApi().inspect(true))?.chords?.find((c) => c.id === id);
      if (!fresh) return;
      const setChord: ChordEdit = { id, name: fresh.name, showDiagram: fresh.showDiagram, firstFret: fresh.firstFret, frets: fresh.frets, fingers: fresh.fingers };
      await change(props.app, { setChord: { ...setChord, ...patch(fresh) } }, true);
    });
  };
  return (
    <div class="edit-fields chord-fields" role="group" aria-label={m.inspectorChord()}>
      <SelectField
        label={m.inspectorChord()}
        value={shown()}
        options={[
          ["none", m.inspectorChordNone()],
          ...chords().map((c): [string, string] => [c.id, c.name || m.inspectorChordUnnamed()]),
        ]}
        onCommit={(id) => void change(props.app, { chord: id === "none" ? null : id })}
      />
      <span class="edit-buttons chord-buttons">
        <button type="button" class="chord-from-notes" onClick={() => void change(props.app, { chordFromNotes: true }, true)}>
          {m.inspectorChordFromNotes()}
        </button>
        <button
          type="button"
          class="chord-blank"
          onClick={() => void change(props.app, { addChord: { chord: { name: "", showDiagram: false, frets: [] }, setOnBeat: true } }, true)}
        >
          {m.inspectorChordBlank()}
        </button>
      </span>
      <Show when={current()}>
        {(chord) => (
          <div class="edit-fields chord-editor" role="group" aria-label={m.inspectorChordEdit()}>
            <TextField label={m.inspectorChordName()} value={chord().name} onCommit={(name) => save(chord().id, () => ({ name }))} />
            <Row label={m.inspectorChordFirstFret()}>
              <input
                type="number"
                min="1"
                max={CHORD_MAX_FRET}
                ref={(input) => keepTyped(input, () => chord().firstFret)}
                onChange={(event) => {
                  const fret = Math.round(Number(event.currentTarget.value));
                  if (fret >= 1 && fret <= CHORD_MAX_FRET) save(chord().id, () => ({ firstFret: fret }));
                  else event.currentTarget.value = String(chord().firstFret);
                }}
              />
            </Row>
            <div class="edit-row" role="group" aria-label={m.inspectorChordFrets()}>
              <span>{m.inspectorChordFrets()}</span>
              <span class="chord-frets">
                <Index each={chord().frets}>
                  {(fret, index) => (
                    <input
                      type="text"
                      class="chord-fret"
                      inputmode="numeric"
                      maxlength="2"
                      value={fret() === null ? "x" : String(fret())}
                      aria-label={m.inspectorChordString({ n: String(chord().frets.length - index) })}
                      title={m.inspectorChordString({ n: String(chord().frets.length - index) })}
                      onChange={(event) => {
                        const text = event.currentTarget.value.trim().toLowerCase();
                        const next = text === "" || text === "x" ? null : /^\d{1,2}$/.test(text) ? Number(text) : undefined;
                        if (next === undefined || (next !== null && next > CHORD_MAX_FRET)) {
                          event.currentTarget.value = fret() === null ? "x" : String(fret());
                          return;
                        }
                        save(chord().id, (fresh) => {
                          const frets = [...fresh.frets];
                          frets[index] = next;
                          return { frets };
                        });
                      }}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") event.currentTarget.blur();
                      }}
                    />
                  )}
                </Index>
              </span>
            </div>
            <div class="edit-row" role="group" aria-label={m.inspectorChordFingers()}>
              <span>{m.inspectorChordFingers()}</span>
              <span class="chord-frets">
                <Index each={chord().frets}>
                  {(_, index) => (
                    <select
                      class="chord-finger"
                      aria-label={m.inspectorChordFinger({ n: String(chord().frets.length - index) })}
                      title={m.inspectorChordFinger({ n: String(chord().frets.length - index) })}
                      onChange={(event) => {
                        const text = event.currentTarget.value;
                        const finger = text === "" ? null : Number(text);
                        save(chord().id, (fresh) => {
                          const fingers = Array.from({ length: fresh.frets.length }, (_, string) => fresh.fingers[string] ?? null);
                          fingers[index] = finger;
                          return { fingers };
                        });
                      }}
                    >
                      <For each={FINGER_CHOICES}>
                        {([value, label]) => (
                          <option value={value} selected={value === (chord().fingers[index] === null || chord().fingers[index] === undefined ? "" : String(chord().fingers[index]))}>
                            {label ?? m.inspectorChordFingerNone()}
                          </option>
                        )}
                      </For>
                    </select>
                  )}
                </Index>
              </span>
            </div>
            <Check label={m.inspectorChordShowDiagram()} value={chord().showDiagram} onCommit={(showDiagram) => save(chord().id, () => ({ showDiagram }))} />
            <span class="edit-buttons">
              <button type="button" class="chord-delete" onClick={() => void change(props.app, { removeChord: chord().id }, true)}>
                {m.inspectorChordDelete()}
              </button>
            </span>
          </div>
        )}
      </Show>
    </div>
  );
}
