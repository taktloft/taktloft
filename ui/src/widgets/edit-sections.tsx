// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's editing fields (editor core): the song's information, the track's name,
// colour, tuning and capo, the bar's time and key signature, tempo, section and repeats, and
// the fields the Note tab (note-tab.tsx) shows under its tiles: the kinds of techniques, bend
// and whammy bar, chord and lyrics. They read the engine's JSON (`Inspection`) and write through `EditorApi.set`, one
// undo step per change. Mixed values of a selection show as "mixed".

import "./edit-sections.css";
import { createEffect, createRoot, createSignal, For, Index, type JSX, onCleanup, Show } from "solid-js";
import {
  type BarJson,
  type Changes,
  type ChordEdit,
  type ChordInfo,
  type CurvePreset,
  GROOVE_TEMPLATES,
  type GrooveJson,
  type GrooveTemplateName,
  type Inspection,
  type MeterChange,
  type MeterInfo,
  JUMP_NAMES,
  type JumpName,
  MAX_REPEAT,
  ProblemError,
  TARGET_NAMES,
  type TargetName,
  type TrackPreset,
  type TripletFeel,
} from "../bridge/api";
import type { AppStore } from "../app/store";
import { type CurveKind, openCurveEditor } from "./bendeditor";
import { problemText } from "../editor";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { LYRIC_LINES, lyricLine, setLyricLine } from "../lyrics";
import { registerSection } from "../shell/registry";

/**
 * How long the inspector waits after the last edit or cursor move before it asks the engine
 * again. Asking after every keystroke put several requests in front of the next keystroke's
 * edit and broke the 8 ms budget (plan §5.1), so the inspector catches up when typing pauses.
 */
export const INSPECT_DELAY_MS = 120;

/**
 * Runs `work` once the edits have paused for INSPECT_DELAY_MS and the browser is idle, so a
 * keystroke never waits behind it. Returns the function that cancels it.
 */
export function whenIdle(work: () => void): () => void {
  let idle: number | undefined;
  const timer = setTimeout(() => {
    idle = typeof requestIdleCallback === "function" ? requestIdleCallback(work, { timeout: 500 }) : undefined;
    if (idle === undefined) work();
  }, INSPECT_DELAY_MS);
  return () => {
    clearTimeout(timer);
    if (idle !== undefined) cancelIdleCallback(idle);
  };
}

interface SharedInspection {
  data: () => Inspection | null;
  users: number;
  stop: () => void;
}

/** One inspection per kind (cursor or cursor-and-selection), shared by every section. */
const shared = new Map<boolean, SharedInspection>();

/** The inspection of the current target, kept up to date (shared, refreshed when edits pause). */
export function useInspection(cursorOnly = false): () => Inspection | null {
  let entry = shared.get(cursorOnly);
  if (!entry) {
    const created = createRoot((dispose) => {
      const [data, setData] = createSignal<Inspection | null>(null);
      let cancel: (() => void) | undefined;
      let generation = 0;
      const reload = async () => {
        const mine = ++generation;
        try {
          const found = await editorApi().inspect(cursorOnly);
          // Re-rendering the sections is work on the UI thread: also only when idle.
          const apply = () => mine === generation && setData(found);
          if (typeof requestIdleCallback === "function") requestIdleCallback(apply, { timeout: 500 });
          else apply();
        } catch {
          if (mine === generation) setData(null);
        }
      };
      const later = () => {
        cancel?.();
        cancel = whenIdle(() => void reload());
      };
      const api = editorApi();
      const offTarget = api.onTargetChange(later);
      const offChange = api.onChange(later);
      void reload();
      return {
        data,
        users: 0,
        stop: () => {
          cancel?.();
          offTarget();
          offChange();
          dispose();
        },
      };
    });
    entry = created;
    shared.set(cursorOnly, entry);
  }
  const mine = entry;
  mine.users += 1;
  onCleanup(() => {
    mine.users -= 1;
    if (mine.users === 0) {
      mine.stop();
      shared.delete(cursorOnly);
    }
  });
  return mine.data;
}

/** Makes a change; a refusal is shown as a message. */
export async function change(app: AppStore, changes: Changes, cursorOnly = false): Promise<void> {
  try {
    await editorApi().set(changes, cursorOnly);
  } catch (error) {
    if (error instanceof ProblemError) app.actions.showMessage(problemText(error.problem, error.detail));
    else app.actions.showMessage(m.error({ message: String(error) }));
  }
}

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

// ---- Song and track --------------------------------------------------------------------------

function SongFields(props: { app: AppStore }) {
  const data = useInspection();
  const field = (key: "title" | "subtitle" | "artist" | "album" | "copyright" | "tabber", label: () => string) => (
    <TextField label={label()} value={data()?.song[key] ?? ""} onCommit={(v) => void change(props.app, { song: { [key]: v } })} />
  );
  return (
    <div class="edit-fields">
      {field("title", () => m.inspectorSongTitle())}
      {field("subtitle", () => m.inspectorSongSubtitle())}
      {field("artist", () => m.inspectorSongArtist())}
      {field("album", () => m.inspectorSongAlbum())}
      {field("copyright", () => m.inspectorSongCopyright())}
      {field("tabber", () => m.inspectorSongTabber())}
    </div>
  );
}

function AddTrack(props: { app: AppStore }) {
  const [preset, setPreset] = createSignal<TrackPreset>("electricGuitar");
  const names: Array<[TrackPreset, string]> = [
    ["electricGuitar", m.trackPresetElectricGuitar()],
    ["acousticGuitar", m.trackPresetAcousticGuitar()],
    ["bass", m.trackPresetBass()],
    ["drums", m.trackPresetDrums()],
    ["piano", m.trackPresetPiano()],
  ];
  return (
    <div class="edit-fields">
      <SelectField label={m.inspectorAddTrackKind()} value={preset()} options={names} onCommit={(v) => setPreset(v as TrackPreset)} />
      <button
        type="button"
        onClick={() => {
          void change(props.app, {
            addTrack: { preset: preset(), name: names.find(([id]) => id === preset())?.[1] ?? "" },
          }, true);
        }}
      >
        {m.inspectorAddTrack()}
      </button>
    </div>
  );
}

function TrackFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const track = () => data()?.track ?? null;
  return (
    <Show when={track()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(t) => (
        <div class="edit-fields">
          <TextField label={m.inspectorTrackName()} value={t().name} onCommit={(name) => void change(props.app, { track: { name } }, true)} />
          <TextField
            label={m.inspectorTrackShortName()}
            value={t().shortName}
            onCommit={(shortName) => void change(props.app, { track: { shortName } }, true)}
          />
          <Row label={m.inspectorTrackColor()}>
            <input type="color" value={t().color} onChange={(event) => void change(props.app, { track: { color: event.currentTarget.value } }, true)} />
          </Row>
          <button
            type="button"
            onClick={() => void change(props.app, { removeTrack: t().id }, true)}
            title={m.inspectorRemoveTrackTooltip()}
          >
            {m.inspectorRemoveTrack()}
          </button>
        </div>
      )}
    </Show>
  );
}

/** The track's notation and staves (issue #141): standard notation and tab for fretted
 *  tracks, single or grand staff for the others. */
function NotationFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const track = () => data()?.track ?? null;
  return (
    <Show when={track()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(t) => {
        const fretted = () => t().instrument.kind === "fretted" && (t().staves[0]?.tuning.length ?? 0) > 0;
        const setNotation = (standard: boolean, tab: boolean) => {
          if (standard || tab) void change(props.app, { track: { track: t().id, notation: { standard, tab } } }, true);
        };
        // Neither ticked shows standard notation; the last one ticked can't be cleared.
        const standard = () => t().notation.standard || !t().notation.tab;
        return (
          <div class="edit-fields">
            <Show when={fretted()}>
              <Check
                label={m.inspectorNotationStandard()}
                value={standard()}
                disabled={!t().notation.tab}
                title={!t().notation.tab ? m.inspectorNotationOneNeeded() : undefined}
                onCommit={(on) => setNotation(on, t().notation.tab)}
              />
              <Check
                label={m.inspectorNotationTab()}
                value={t().notation.tab}
                disabled={t().notation.tab && !standard()}
                title={t().notation.tab && !standard() ? m.inspectorNotationOneNeeded() : undefined}
                onCommit={(on) => setNotation(standard(), on)}
              />
            </Show>
            <Show when={t().instrument.kind === "pitched" || t().staves.length > 1}>
              <SelectField
                label={m.inspectorStaves()}
                value={t().staves.length > 1 ? "grand" : "single"}
                options={[
                  ["single", m.inspectorStavesSingle()],
                  ["grand", m.inspectorStavesGrand()],
                ]}
                onCommit={(v) => void change(props.app, { track: { track: t().id, grandStaff: v === "grand" } }, true)}
              />
              <p class="pending">{m.inspectorStavesHint()}</p>
            </Show>
          </div>
        );
      }}
    </Show>
  );
}

const NOTE_NAMES = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
const noteName = (midi: number): string => `${NOTE_NAMES[midi % 12]}${Math.floor(midi / 12) - 1}`;

function TuningFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const [keep, setKeep] = createSignal<"frets" | "pitches">("pitches");
  const staff = () => data()?.track?.staves[0] ?? null;
  const setString = (strings: number[]) => {
    const s = staff();
    if (s) void change(props.app, { tuning: { staff: s.id, strings, keep: keep() } }, true);
  };
  return (
    <Show when={staff()}>
      {(s) => (
        <div class="edit-fields">
          <For each={s().tuning.map((midi, k) => ({ midi, k })).reverse()}>
            {({ midi, k }) => (
              <Row label={m.inspectorString({ n: k + 1, note: noteName(midi) })}>
                <span class="edit-stepper">
                  <button type="button" aria-label={m.inspectorLower()} onClick={() => setString(s().tuning.map((v, j) => (j === k ? Math.max(0, v - 1) : v)))}>
                    −
                  </button>
                  <output>{midi}</output>
                  <button type="button" aria-label={m.inspectorRaise()} onClick={() => setString(s().tuning.map((v, j) => (j === k ? Math.min(127, v + 1) : v)))}>
                    +
                  </button>
                </span>
              </Row>
            )}
          </For>
          <div class="edit-buttons">
            <button type="button" onClick={() => setString([...s().tuning, Math.max(0, s().tuning[s().tuning.length - 1] + 5)])} disabled={s().tuning.length >= 12}>
              {m.inspectorAddString()}
            </button>
            <button type="button" onClick={() => setString(s().tuning.slice(0, -1))} disabled={s().tuning.length <= 1}>
              {m.inspectorRemoveString()}
            </button>
          </div>
          <SelectField
            label={m.inspectorKeep()}
            value={keep()}
            options={[
              ["pitches", m.inspectorKeepPitches()],
              ["frets", m.inspectorKeepFrets()],
            ]}
            onCommit={(v) => setKeep(v as "frets" | "pitches")}
          />
          <Row label={m.inspectorCapo()}>
            <input
              type="number"
              min="0"
              max="30"
              value={s().capo}
              onChange={(event) =>
                void change(props.app, { capo: { staff: s().id, fret: Number(event.currentTarget.value), keep: keep() } }, true)
              }
            />
          </Row>
        </div>
      )}
    </Show>
  );
}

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
      props.app.actions.showMessage(m.error({ message: String(error) }));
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
          value={syllable()}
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
                value={chord().firstFret}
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

export function bendKindLabel(kind: string): string {
  switch (kind) {
    case "bend":
      return m.inspectorBendBend();
    case "bendRelease":
      return m.inspectorBendBendRelease();
    case "preBend":
      return m.inspectorBendPreBend();
    case "preBendRelease":
      return m.inspectorBendPreBendRelease();
    default:
      return m.inspectorBendRelease();
  }
}

export function whammyKindLabel(kind: string): string {
  switch (kind) {
    case "dive":
      return m.inspectorWhammyDive();
    case "dip":
      return m.inspectorWhammyDip();
    case "hold":
      return m.inspectorWhammyHold();
    default:
      return m.inspectorWhammyRelease();
  }
}

/** Tones as a fraction: 25 → ¼, 50 → ½, 100 → 1, 150 → 1½ (hundredths of a whole tone). */
function tonesLabel(amount: number): string {
  const whole = Math.floor(amount / 100);
  const fraction = ({ 25: "¼", 50: "½", 75: "¾" } as Record<number, string>)[amount % 100] ?? "";
  return whole === 0 ? fraction : `${whole}${fraction}`;
}

/** A curve's preset and size as two selects: the type, and the size in tones. `mixed` stands
 *  for a selection whose notes differ; a curve that matches no preset reads "custom". */
export function CurveFields(props: {
  id: string;
  label: string;
  amountLabel: string;
  value: CurvePreset | null | "mixed";
  kinds: ReadonlyArray<string>;
  kindLabel: (kind: string) => string;
  amounts: ReadonlyArray<number>;
  defaultAmount: number;
  onCommit: (preset: { kind: string; amount: number } | null) => void;
}) {
  const current = () => (props.value && props.value !== "mixed" ? props.value : null);
  const preset = () => {
    const c = current();
    return c && c.kind !== "custom" && "amount" in c ? c : null;
  };
  const kind = () => (props.value === "mixed" ? "mixed" : props.value === null ? "none" : props.value.kind);
  const amount = () => preset()?.amount ?? props.defaultAmount;
  return (
    <>
      <Row label={props.label}>
        <select
          data-field={props.id}
          value={kind()}
          onChange={(event) => {
            const value = event.currentTarget.value;
            if (value === "none") props.onCommit(null);
            else if (value !== "custom" && value !== "mixed") props.onCommit({ kind: value, amount: amount() });
          }}
        >
          <Show when={kind() === "mixed"}>
            <option value="mixed">{m.inspectorMixed()}</option>
          </Show>
          <option value="none">{m.inspectorNone()}</option>
          <For each={props.kinds}>{(k) => <option value={k}>{props.kindLabel(k)}</option>}</For>
          <Show when={kind() === "custom"}>
            <option value="custom">{m.inspectorCustom()}</option>
          </Show>
        </select>
      </Row>
      <Show when={preset()}>
        <Row label={props.amountLabel}>
          <select
            data-field={`${props.id}-amount`}
            value={String(amount())}
            onChange={(event) => props.onCommit({ kind: preset()!.kind, amount: Number(event.currentTarget.value) })}
          >
            <For each={props.amounts}>{(a) => <option value={String(a)}>{tonesLabel(a)}</option>}</For>
          </select>
        </Row>
      </Show>
    </>
  );
}

/** Opens the bend editor (or the whammy bar's) beside the inspector. */
export function EditCurveButton(props: { app: AppStore; kind: CurveKind }) {
  const label = () => (props.kind === "bend" ? m.inspectorEditBend() : m.inspectorEditWhammy());
  return (
    <div class="edit-row">
      <span />
      <button
        type="button"
        data-action={props.kind === "bend" ? "edit-bend" : "edit-whammy"}
        title={props.kind === "bend" ? `${label()} (Shift+B)` : label()}
        onClick={(event) =>
          void openCurveEditor({
            kind: props.kind,
            anchor: event.currentTarget,
            showMessage: (text) => props.app.actions.showMessage(text),
          })
        }
      >
        {label()}
      </button>
    </div>
  );
}

const KEYS: Array<[string, string]> = Array.from({ length: 15 }, (_, k): [string, string] => {
  const accidentals = k - 7;
  const names = ["C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯"];
  return [String(accidentals), `${names[k]} (${accidentals > 0 ? `${accidentals}♯` : accidentals < 0 ? `${-accidentals}♭` : "0"})`];
});

/** The time signatures offered as presets beside the fields. */
const SIGNATURES: Array<[number, number]> = [
  [2, 4],
  [3, 4],
  [4, 4],
  [5, 4],
  [6, 4],
  [3, 8],
  [6, 8],
  [7, 8],
  [9, 8],
  [12, 8],
];

const FEELS: TripletFeel[] = ["none", "triplet8th", "triplet16th", "dotted8th", "dotted16th", "scottish8th", "scottish16th"];

/** "7/4" for a length in whole notes given as [numerator, denominator]. */
const lengthText = (length: [number, number] | undefined): string => (length ? `${length[0]}/${length[1]}` : "");

/**
 * Polymeter (plan §9): the track's own meter. Shows whether the cursor is in a region, makes
 * one over the selected bars, changes its local time signatures, takes it back, and mends
 * totals that stopped matching.
 */
export function MeterFields(props: { app: AppStore; meter: MeterInfo; scope: "bar" | "untilNextChange" }) {
  const [numerator, setNumerator] = createSignal(7);
  const [denominator, setDenominator] = createSignal(8);
  const region = () => props.meter.region;
  const local = () => (props.meter.local ? region() : null);
  const createProblem = () => props.meter.create.problem;
  const signature = (): [number, number] => [numerator(), denominator()];
  // The bars under the selection are replaced, so the selection goes with them.
  const meterChange = async (meter: MeterChange): Promise<void> => {
    try {
      await editorApi().set({ meter });
      editorApi().run("clearSelection");
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail));
      else props.app.actions.showMessage(m.error({ message: String(error) }));
    }
  };
  const problemMessage = (p: NonNullable<MeterInfo["region"]>["problem"]): string => {
    if (!p) return "";
    if (p.kind === "lengthMismatch") return m.inspectorMeterMismatch({ local: lengthText(p.local), master: lengthText(p.master) });
    if (p.kind === "crossesSection") return m.inspectorMeterCrosses();
    return m.inspectorMeterBroken();
  };
  return (
    <div class="edit-meter" data-field="meter" role="group" aria-label={m.inspectorMeterTitle()}>
      <p class="edit-bar-title">{m.inspectorMeterTitle()}</p>
      <Show
        when={local()}
        fallback={
          <>
            <p class="pending edit-hint" data-field="meter-shared">
              {m.inspectorMeterShared()}
            </p>
            <Row label={m.inspectorMeterNewSignature()}>
              <span class="edit-pair">
                <input
                  type="number"
                  min="1"
                  max="255"
                  data-field="meter-numerator"
                  value={numerator()}
                  aria-label={m.inspectorBeatsPerBar()}
                  onChange={(event) => setNumerator(Math.min(255, Math.max(1, Math.round(Number(event.currentTarget.value)) || 1)))}
                />
                <span>/</span>
                <select
                  data-field="meter-denominator"
                  value={String(denominator())}
                  aria-label={m.inspectorBeatUnit()}
                  onChange={(event) => setDenominator(Number(event.currentTarget.value))}
                >
                  <For each={[1, 2, 4, 8, 16, 32, 64]}>{(d) => <option value={String(d)}>{d}</option>}</For>
                </select>
              </span>
            </Row>
            <button
              type="button"
              class="edit-wide"
              data-field="meter-create"
              disabled={createProblem() !== null}
              title={createProblem() !== null ? problemText(createProblem()!, "") : undefined}
              onClick={() => void meterChange({ op: "create", timeSignature: signature() })}
            >
              {props.meter.create.firstBar === null
                ? m.inspectorMeterCreate()
                : m.inspectorMeterCreateBars({ first: props.meter.create.firstBar + 1, last: (props.meter.create.lastBar ?? 0) + 1 })}
            </button>
            <Show when={createProblem() !== null}>
              <p class="pending edit-hint" data-field="meter-why">
                {problemText(createProblem()!, "")}
              </p>
            </Show>
          </>
        }
      >
        {(r) => (
          <>
            <p class="pending edit-hint" data-field="meter-own">
              {m.inspectorMeterOwn({ first: r().firstBar + 1, last: r().lastBar + 1, n: r().index + 1, count: r().signatures.length })}
            </p>
            <Row label={m.inspectorMeterSignature()}>
              <span class="edit-pair">
                <input
                  type="number"
                  min="1"
                  max="255"
                  data-field="meter-local-numerator"
                  value={r().signatures[r().index][0]}
                  aria-label={m.inspectorBeatsPerBar()}
                  onChange={(event) =>
                    void meterChange({
                      op: "setSignature",
                      timeSignature: [Math.min(255, Math.max(1, Math.round(Number(event.currentTarget.value)) || 1)), r().signatures[r().index][1]],
                      scope: props.scope,
                    })
                  }
                />
                <span>/</span>
                <select
                  data-field="meter-local-denominator"
                  value={String(r().signatures[r().index][1])}
                  aria-label={m.inspectorBeatUnit()}
                  onChange={(event) =>
                    void meterChange({
                      op: "setSignature",
                      timeSignature: [r().signatures[r().index][0], Number(event.currentTarget.value)],
                      scope: props.scope,
                    })
                  }
                >
                  <For each={[1, 2, 4, 8, 16, 32, 64]}>{(d) => <option value={String(d)}>{d}</option>}</For>
                </select>
              </span>
            </Row>
            <button type="button" class="edit-wide" data-field="meter-remove" onClick={() => void meterChange({ op: "remove" })}>
              {m.inspectorMeterRemove()}
            </button>
            <Show when={r().problem}>
              {(problem) => (
                <>
                  <p class="edit-problem" role="alert" data-field="meter-problem" data-kind={problem().kind}>
                    {problemMessage(problem())}
                  </p>
                  <Show when={r().fixable}>
                    <button type="button" class="edit-wide" data-field="meter-fix" onClick={() => void meterChange({ op: "fix" })}>
                      {m.inspectorMeterFix()}
                    </button>
                  </Show>
                </>
              )}
            </Show>
            <p class="pending edit-hint">{m.inspectorMeterLocalBarNote()}</p>
          </>
        )}
      </Show>
    </div>
  );
}

/** The track's own meter (polymeter) as a section of its own (folded in the Bar tab). */
export function MeterSection(props: { app: AppStore }) {
  const data = useInspection();
  return (
    <Show when={data()?.meter} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(meter) => <MeterFields app={props.app} meter={meter()} scope="untilNextChange" />}
    </Show>
  );
}

export function BarFields(props: { app: AppStore }) {
  const data = useInspection();
  const bar = (): BarJson | null => data()?.bar ?? null;
  const [scope, setScope] = createSignal<"bar" | "untilNextChange">("untilNextChange");
  return (
    <Show when={bar()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(b) => (
        <div class="edit-fields">
          <p class="edit-bar-title">{m.inspectorBarNumber({ n: b().index + 1 })}</p>
          <Row label={m.inspectorTimeSignature()}>
            <span class="edit-pair">
              <input
                type="number"
                min="1"
                max="32"
                value={b().timeSignature[0]}
                aria-label={m.inspectorBeatsPerBar()}
                onChange={(event) =>
                  void change(props.app, { timeSignature: { value: [Number(event.currentTarget.value), b().timeSignature[1]], scope: scope() } })
                }
              />
              <span>/</span>
              <select
                value={String(b().timeSignature[1])}
                aria-label={m.inspectorBeatUnit()}
                onChange={(event) =>
                  void change(props.app, { timeSignature: { value: [b().timeSignature[0], Number(event.currentTarget.value)], scope: scope() } })
                }
              >
                <For each={[1, 2, 4, 8, 16, 32]}>{(d) => <option value={String(d)}>{d}</option>}</For>
              </select>
              <select
                class="edit-presets"
                data-field="time-presets"
                aria-label={m.inspectorTimePresets()}
                title={m.inspectorTimePresets()}
                value=""
                onChange={(event) => {
                  const [numerator, denominator] = event.currentTarget.value.split("/").map(Number);
                  event.currentTarget.value = "";
                  if (numerator) void change(props.app, { timeSignature: { value: [numerator, denominator], scope: scope() } });
                }}
              >
                <option value="">{m.inspectorTimePresets()}</option>
                <For each={SIGNATURES}>{([n, d]) => <option value={`${n}/${d}`}>{`${n}/${d}`}</option>}</For>
              </select>
            </span>
          </Row>
          <SelectField
            label={m.inspectorKeySignature()}
            value={String(b().keySignature.accidentals)}
            options={KEYS}
            onCommit={(v) =>
              void change(props.app, { keySignature: { value: { accidentals: Number(v), minor: b().keySignature.minor }, scope: scope() } })
            }
          />
          <Check
            label={m.inspectorMinor()}
            value={b().keySignature.minor}
            onCommit={(minor) =>
              void change(props.app, { keySignature: { value: { accidentals: b().keySignature.accidentals, minor }, scope: scope() } })
            }
          />
          <SelectField
            label={m.inspectorScope()}
            value={scope()}
            options={[
              ["untilNextChange", m.inspectorScopeUntil()],
              ["bar", m.inspectorScopeBar()],
            ]}
            onCommit={(v) => setScope(v as "bar" | "untilNextChange")}
          />
          <Row label={m.inspectorTempo()}>
            <span class="edit-pair">
              <input
                type="number"
                min="20"
                max="400"
                value={b().tempo?.beatsPerMinute ?? 120}
                onChange={(event) =>
                  void change(props.app, {
                    tempo: {
                      beatsPerMinute: Number(event.currentTarget.value),
                      beatUnit: b().tempo?.beatUnit ?? [1, 4],
                      ramp: b().tempo?.ramp ?? false,
                    },
                  })
                }
              />
              <button
                type="button"
                disabled={b().tempoChangeHere === null}
                title={m.inspectorTempoRemove()}
                aria-label={m.inspectorTempoRemove()}
                onClick={() => void change(props.app, { tempo: null })}
              >
                ×
              </button>
            </span>
          </Row>
          <TextField
            label={m.inspectorTempoText()}
            placeholder={m.inspectorTempoTextHint()}
            value={b().tempoChangeHere !== null ? (b().tempo?.text ?? "") : ""}
            onCommit={(text) => {
              // A text at a bar without a tempo change starts one there, at the tempo in force.
              if (text.trim() === "" && b().tempoChangeHere === null) return;
              void change(props.app, {
                tempo: {
                  beatsPerMinute: b().tempo?.beatsPerMinute ?? 120,
                  beatUnit: b().tempo?.beatUnit ?? [1, 4],
                  ramp: b().tempo?.ramp ?? false,
                  text,
                },
              });
            }}
          />
          <TextField
            label={m.inspectorSection()}
            value={b().section?.name ?? ""}
            onCommit={(name) =>
              void change(props.app, { section: name === "" && !b().section?.letter ? null : { letter: b().section?.letter ?? "", name } })
            }
          />
          <TextField
            label={m.inspectorSectionLetter()}
            value={b().section?.letter ?? ""}
            onCommit={(letter) =>
              void change(props.app, { section: letter === "" && !b().section?.name ? null : { letter, name: b().section?.name ?? "" } })
            }
          />
          <Check label={m.inspectorRepeatStart()} value={b().repeatStart} onCommit={(repeatStart) => void change(props.app, { bar: { repeatStart } })} />
          <Check
            label={m.inspectorRepeatEnd()}
            value={b().repeatEnd !== null}
            onCommit={(on) => void change(props.app, { bar: { repeatEnd: on ? 2 : null } })}
          />
          <Show when={b().repeatEnd !== null}>
            <Row label={m.inspectorRepeatCount()}>
              <input
                type="number"
                min="2"
                max={MAX_REPEAT}
                value={b().repeatEnd ?? 2}
                onChange={(event) => {
                  const times = Math.round(Number(event.currentTarget.value));
                  const clamped = Number.isFinite(times) ? Math.min(MAX_REPEAT, Math.max(2, times)) : 2;
                  event.currentTarget.value = String(clamped);
                  void change(props.app, { bar: { repeatEnd: clamped } });
                }}
              />
            </Row>
          </Show>
          <Toggles
            label={m.inspectorEndings()}
            items={[1, 2, 3, 4, 5, 6, 7, 8].map((pass) => ({
              text: String(pass),
              title: m.inspectorEndingPass({ pass }),
              pressed: (b().alternateEndings & (1 << (pass - 1))) !== 0,
              onToggle: () => void change(props.app, { bar: { alternateEndings: b().alternateEndings ^ (1 << (pass - 1)) } }),
            }))}
          />
          <Toggles
            label={m.inspectorMarks()}
            items={TARGET_NAMES.map((name) => ({
              text: targetLabel(name),
              title: targetLabel(name),
              pressed: b().targets.includes(name),
              onToggle: () => {
                const now = b().targets;
                void change(props.app, { bar: { targets: now.includes(name) ? now.filter((t) => t !== name) : [...now, name] } });
              },
            }))}
          />
          <SelectField
            label={m.inspectorJump()}
            value={b().jumps[0] ?? "none"}
            options={[["none", m.inspectorNone()], ...JUMP_NAMES.map((j): [string, string] => [j, jumpLabel(j)])]}
            onCommit={(value) => {
              // The first jump is the one shown; others an imported bar may have stay.
              const rest = b().jumps.slice(1).filter((j) => j !== value);
              void change(props.app, { bar: { jumps: value === "none" ? rest : [value as JumpName, ...rest] } });
            }}
          />
          <Check label={m.inspectorDoubleBar()} value={b().doubleBar} onCommit={(doubleBar) => void change(props.app, { bar: { doubleBar } })} />
          <SelectField
            label={m.inspectorTripletFeel()}
            value={b().tripletFeel}
            options={FEELS.map((f): [string, string] => [f, feelLabel(f)])}
            onCommit={(f) => void change(props.app, { bar: { tripletFeel: f as TripletFeel } })}
          />
          <Show when={b().groove !== null && b().tripletFeel !== "none"}>
            <p class="pending edit-hint" data-field="groove-overrides">
              {m.inspectorGrooveOverrides({ feel: feelLabel(b().tripletFeel) })}
            </p>
          </Show>
        </div>
      )}
    </Show>
  );
}

const DEFAULT_GROOVE: GrooveJson = { grid: "eighth", swingPermille: 667, template: null, amount: 100 };

const templateLabel = (name: GrooveTemplateName): string =>
  ({
    laidBack: m.grooveTemplateLaidBack(),
    pushed: m.grooveTemplatePushed(),
    funk16ths: m.grooveTemplateFunk16ths(),
    hipHop: m.grooveTemplateHipHop(),
    shuffle: m.grooveTemplateShuffle(),
    bossaNova: m.grooveTemplateBossaNova(),
    reggaeOneDrop: m.grooveTemplateReggaeOneDrop(),
    backbeat: m.grooveTemplateBackbeat(),
  })[name];

/**
 * A slider with a number input next to it. The slider commits when it is let go (a drag is
 * one undo step), the number when it is confirmed; both show the value while it moves.
 */
function SliderField(props: {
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
    <Row label={props.label}>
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
          value={Number(value().toFixed(2))}
          disabled={props.disabled}
          onChange={(event) => commit(Number(event.currentTarget.value))}
        />
      </span>
    </Row>
  );
}

/** The groove of the section the cursor's bar belongs to (plan §5.5, complaint 12). */
export function GrooveFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const bar = (): BarJson | null => data()?.bar ?? null;
  const set = (groove: GrooveJson | null) => void change(props.app, { groove }, true);
  return (
    <Show when={bar()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(b) => (
        <Show when={b().grooveSection} fallback={<p class="pending">{m.inspectorGrooveNoSection()}</p>}>
          {(section) => (
            <div class="edit-fields" data-field="groove">
              <p class="pending">{m.inspectorGrooveOf({ n: section().firstBar + 1 })}</p>
              <Check label={m.inspectorGrooveOn()} value={b().groove !== null} onCommit={(on) => set(on ? DEFAULT_GROOVE : null)} />
              <Show when={b().groove}>
                {(g) => (
                  <>
                    <SelectField
                      label={m.inspectorGrooveGrid()}
                      value={g().grid}
                      options={[
                        ["eighth", m.inspectorGridEighth()],
                        ["sixteenth", m.inspectorGridSixteenth()],
                      ]}
                      onCommit={(grid) => set({ ...g(), grid: grid as GrooveJson["grid"] })}
                    />
                    <SliderField
                      field="groove-swing"
                      label={m.inspectorGrooveSwing()}
                      sliderLabel={m.inspectorGrooveSwingSlider()}
                      min={50}
                      max={75}
                      step={0.1}
                      value={g().swingPermille / 10}
                      onCommit={(percent) => set({ ...g(), swingPermille: Math.round(percent * 10) })}
                    />
                    <p class="pending">{m.inspectorGrooveSwingHint()}</p>
                    <SelectField
                      label={m.inspectorGrooveTemplate()}
                      value={g().template ?? "none"}
                      options={[
                        ["none", m.inspectorNone()],
                        ...GROOVE_TEMPLATES.map((name): [string, string] => [name, templateLabel(name)]),
                      ]}
                      onCommit={(name) => set({ ...g(), template: name === "none" ? null : (name as GrooveTemplateName) })}
                    />
                    <SliderField
                      field="groove-amount"
                      label={m.inspectorGrooveAmount()}
                      sliderLabel={m.inspectorGrooveAmountSlider()}
                      min={0}
                      max={100}
                      step={1}
                      value={g().amount}
                      disabled={g().template === null}
                      onCommit={(amount) => set({ ...g(), amount })}
                    />
                  </>
                )}
              </Show>
            </div>
          )}
        </Show>
      )}
    </Show>
  );
}

const targetLabel = (t: TargetName): string =>
  ({
    segno: m.markSegno(),
    segnoSegno: m.markSegnoSegno(),
    coda: m.markCoda(),
    doubleCoda: m.markDoubleCoda(),
    fine: m.markFine(),
  })[t];

const jumpLabel = (j: JumpName): string =>
  ({
    daCapo: m.jumpDaCapo(),
    daCapoAlFine: m.jumpDaCapoAlFine(),
    daCapoAlCoda: m.jumpDaCapoAlCoda(),
    daCapoAlDoubleCoda: m.jumpDaCapoAlDoubleCoda(),
    dalSegno: m.jumpDalSegno(),
    dalSegnoAlFine: m.jumpDalSegnoAlFine(),
    dalSegnoAlCoda: m.jumpDalSegnoAlCoda(),
    dalSegnoAlDoubleCoda: m.jumpDalSegnoAlDoubleCoda(),
    dalSegnoSegno: m.jumpDalSegnoSegno(),
    dalSegnoSegnoAlFine: m.jumpDalSegnoSegnoAlFine(),
    dalSegnoSegnoAlCoda: m.jumpDalSegnoSegnoAlCoda(),
    dalSegnoSegnoAlDoubleCoda: m.jumpDalSegnoSegnoAlDoubleCoda(),
    daCoda: m.jumpDaCoda(),
    daDoubleCoda: m.jumpDaDoubleCoda(),
  })[j];

const feelLabel = (f: TripletFeel): string =>
  ({
    none: m.inspectorNone(),
    triplet8th: m.inspectorFeelTriplet8th(),
    triplet16th: m.inspectorFeelTriplet16th(),
    dotted8th: m.inspectorFeelDotted8th(),
    dotted16th: m.inspectorFeelDotted16th(),
    scottish8th: m.inspectorFeelScottish8th(),
    scottish16th: m.inspectorFeelScottish16th(),
  })[f];

let registered = false;

/** Registers the editing sections into the inspector (replacing the shell's read-only ones). */
export function registerEditInspector(): void {
  if (registered) return;
  registered = true;
  const hasTrack = (app: AppStore) => app.state.song.tracks.length > 0;
  registerSection({
    id: "song.info",
    host: "inspector",
    group: "song",
    order: 10,
    title: () => m.inspectorSongInfo(),
    component: (p) => <SongFields app={p.app} />,
    override: true,
  });
  registerSection({
    id: "song.addTrack",
    host: "inspector",
    group: "song",
    order: 25,
    title: () => m.inspectorAddTrack(),
    component: (p) => <AddTrack app={p.app} />,
  });
  registerSection({
    id: "track.info",
    host: "inspector",
    group: "track",
    order: 10,
    title: () => m.inspectorTrackInfo(),
    when: hasTrack,
    component: (p) => <TrackFields app={p.app} />,
    override: true,
  });
  registerSection({
    id: "track.notation",
    host: "inspector",
    group: "track",
    order: 45,
    title: () => m.inspectorNotation(),
    // Drum tracks have neither tab nor a grand staff.
    when: (app) => hasTrack(app) && app.state.song.tracks[app.state.selection.track ?? 0]?.instrument !== 1,
    component: (p) => <NotationFields app={p.app} />,
  });
  registerSection({
    id: "track.tuning",
    host: "inspector",
    group: "track",
    order: 50,
    title: () => m.inspectorTuning(),
    when: (app) => hasTrack(app) && app.state.song.tracks[app.state.selection.track ?? 0]?.strings > 0,
    component: (p) => <TuningFields app={p.app} />,
    override: true,
  });
  // The Bar tab (issue #99): its actions, the bar's fields, then folded: the groove of its
  // section and the track's own meter.
  registerSection({
    id: "bar.fields",
    host: "inspector",
    group: "bar",
    order: 20,
    title: () => m.inspectorBar(),
    plain: true,
    component: (p) => <BarFields app={p.app} />,
  });
  registerSection({
    id: "bar.groove",
    host: "inspector",
    group: "bar",
    order: 30,
    title: () => m.inspectorGroove(),
    folded: true,
    component: (p) => <GrooveFields app={p.app} />,
  });
  registerSection({
    id: "bar.meter",
    host: "inspector",
    group: "bar",
    order: 40,
    title: () => m.inspectorMeterTitle(),
    folded: true,
    component: (p) => <MeterSection app={p.app} />,
  });
}
