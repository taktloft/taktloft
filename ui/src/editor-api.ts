// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the edit palette, the inspector and the drum grid use to work with the score: the
// current target (cursor or selection), the engine's inspector data, writes that come back as
// updates, and a way to run keymap commands. The panels never touch the view directly.

import { ProblemError, SONG_CHANGED } from "./bridge/api";
import type { Changes, DrumGrid, DrumGridRequest, DrumGridSet, DrumGridWrite, Inspection, Target } from "./bridge/api";
import type { EditorHandle } from "./editor";
import { EditCode, idText, parseIdText } from "./bridge/protocol";
import type { AutomationSet, Transport } from "./bridge/transport";
import type { ScoreView } from "./view";
import type { NotePlace } from "./view/types";

export type { NotePlace };

/** A change worked out from the song at a revision; `bar`: a song-level one, at the bar with this ID. */
export type SongChange =
  | DrumGridSet
  | DrumGridWrite
  | { automation: AutomationSet; revision: number }
  | { set: Changes; bar?: string; revision: number };
export type SongWrite = (change: SongChange) => Promise<boolean>;

export interface EditorApi {
  /** The current cursor or selection, or null before there is a cursor. */
  /** `cursorOnly`: the cursor even when something is selected (the track's settings follow the cursor). */
  target(cursorOnly?: boolean): Target | null;
  inspect(cursorOnly?: boolean): Promise<Inspection | null>;
  /** The inspector data of track `track` in bar `bar` (both 0-based), wherever the cursor is.
   * Null if the track isn't shown. */
  inspectTrackBar(track: number, bar: number): Promise<Inspection | null>;
  /** Applies changes to the target as one undo step. Throws `ProblemError` if refused. */
  set(changes: Changes, cursorOnly?: boolean): Promise<void>;
  /** Runs a keymap command by id (what the palette's buttons do). */
  run(commandId: string): void;
  /** Selects whole bars, 1-based and inclusive, as the user counts them. */
  selectBars(first: number, last: number): void;
  /** Puts the cursor on track `track`'s first beat in bar `bar` (both 0-based) and scrolls
   * there. False if the track isn't shown. */
  goTo(track: number, bar: number, scroll?: boolean): boolean;
  /** Puts the cursor on track `track` at the beat that plays `offset` whole notes into master
   * bar `bar`, as the playhead is there (#716): for switching track while the music plays. The
   * view only scrolls up or down to show the track's staff (in the page view only if the
   * playhead is in view); nothing touches the playback. False if the track isn't shown (nothing changed). A later `goTo`,
   * `goToBeat` or `goToPlayhead` that comes in before the beat is found wins: this one then
   * does nothing and answers true (it isn't a failure to fall back from). */
  goToPlayhead(track: number, bar: number, offset: number, scroll?: boolean): Promise<boolean>;
  /** Selects whole bars `firstBar`..`lastBar` of tracks `firstTrack`..`lastTrack` (all 0-based,
   * inclusive), the same selection a drag in the score makes. False if no such track is shown. */
  selectTrackBars(firstBar: number, lastBar: number, firstTrack: number, lastTrack: number): boolean;
  /** The bars and tracks the selection covers (0-based, inclusive), or null. */
  selectedTrackBars(): { bars: [number, number]; tracks: [number, number] } | null;
  /** The track and the bar (0-based) of the cursor, or null. */
  cursorAt(): { track: number; bar: number } | null;
  /** Where the cursor is to the beat: its track, master bar (0-based), bar ID (a local bar's
   * in a meter region), voice and beat ID (null: the end slot of the voice). Null without one. */
  cursorBeat(): { track: number; column: number; bar: string; voice: number; beat: string | null } | null;
  /** Puts the cursor on beat `beat` (null: the end slot) of voice 0 of bar `bar` (an ID, a local
   * bar too) in master bar `column` of track `track`, and scrolls there. False if the track
   * isn't shown. */
  goToBeat(track: number, column: number, bar: string, beat: string | null): boolean;
  /** After every applied update (edit, undo, inspector or grid write). Returns the stop function. */
  onChange(listener: () => void): () => void;
  /** When the cursor or the selection moved. */
  onTargetChange(listener: () => void): () => void;
  /** Enters a note at the cursor as typing it does (#192): a fret on string `string` (0 is the
   * lowest), a MIDI note, or a drum's General MIDI sound, which the kit gets if it lacks it. At
   * the end slot that makes a beat. A selection goes, as with a click in the score. */
  enterNote(value: number, string?: number): Promise<void>;
  /** Removes one note, wherever it is; the cursor stays. */
  removeNote(place: NotePlace): Promise<void>;
  /** Gives one note another fret, pitch or drum sound; the cursor stays. */
  changeNote(place: NotePlace, value: number): Promise<void>;
  drumGrid(request: DrumGridRequest): Promise<DrumGrid>;
  /** Changes the song by what it has, between the edits in flight and those that follow. `work`
   * gets a function that writes a change as one undo step and answers false if the song is no
   * longer as it was when the change was worked out (#901, #904). */
  editSong(work: (write: SongWrite) => Promise<void>): Promise<void>;
  /** Writes one change to an automation lane as one undo step. Throws if the engine refuses. */
  setAutomation(request: AutomationSet): Promise<void>;
  /** Writes a syllable (text; undefined: only move) on lyric line `line` of the sung beat at the
   * cursor, then moves the cursor: 0 stays, 1 next, 2 previous sung beat. */
  setLyric(line: number, text: string | undefined, move: 0 | 1 | 2): Promise<void>;
  /** Spreads a text over the sung beats from the cursor on (one undo step). */
  pasteLyrics(line: number, text: string): Promise<void>;
  /** Writes the free text of the beat at the cursor (undefined: only move), then moves the
   * cursor: 0 stays, 1 next, 2 previous beat. */
  setText(text: string | undefined, move: 0 | 1 | 2): Promise<void>;
}

export function createEditorApi(view: ScoreView, transport: Transport, editor: EditorHandle): EditorApi {
  /** Counts the cursor placements made by go-to calls, so a slow one doesn't land after a later one. */
  let placed = 0;
  const target = (cursorOnly = false): Target | null => {
    const selection = cursorOnly ? null : view.selectionRef();
    if (selection) {
      return {
        selection: {
          startBar: idText(selection.startBar),
          startBeat: selection.startBeat && idText(selection.startBeat),
          endBar: idText(selection.endBar),
          endBeat: selection.endBeat && idText(selection.endBeat),
          staves: selection.staves.map(idText),
          voices: selection.voices,
          pieces: selection.pieces,
          notes: selection.notes?.map(idText) ?? null,
          wholeBars: selection.wholeBars,
        },
      };
    }
    const cursor = view.cursorRef();
    if (!cursor) return null;
    return {
      cursor: {
        staff: idText(cursor.staff),
        bar: idText(cursor.bar),
        voice: cursor.voice,
        beat: cursor.beat && idText(cursor.beat),
        string: cursor.string,
      },
    };
  };
  const fallback = (): Target | null => {
    const system = view.system;
    if (!system || !system.modelStaves[0] || !system.masterBars[0]) return null;
    return { cursor: { staff: idText(system.modelStaves[0].id), bar: idText(system.masterBars[0]), voice: 0, beat: null, string: 255 } };
  };
  return {
    target,
    async inspect(cursorOnly) {
      const t = target(cursorOnly);
      return t ? transport.inspect(t) : null;
    },
    async inspectTrackBar(track, bar) {
      const system = view.system;
      const staff = system?.modelStaves.find((s) => s.track === track);
      const barId = system?.masterBars[Math.min(Math.max(bar, 0), (system?.masterBars.length ?? 1) - 1)];
      if (!staff || barId === undefined) return null;
      return transport.inspect({ cursor: { staff: idText(staff.id), bar: idText(barId), voice: 0, beat: null, string: 255 } });
    },
    async set(changes, cursorOnly) {
      // Song and track changes need no cursor: any bar and staff will do.
      const t = target(cursorOnly) ?? fallback();
      if (!t) return;
      // Queued behind the edits in flight, so it sees what they left.
      await view.queued(async () => view.applyExternal(await transport.inspectSet({ target: t, set: changes })));
    },
    run: (id) => editor.run(id),
    selectBars: (first, last) => editor.selectBars(first - 1, last - 1),
    goTo(track, bar, scroll = true) {
      placed++;
      const system = view.system;
      if (!system || bar < 0 || bar >= system.masterBars.length) return false;
      const staff = system.modelStaves.findIndex((s) => s.track === track);
      if (staff < 0) return false;
      // The top string, as after a click there.
      const string = Math.max(system.modelStaves[staff].strings - 1, 0);
      const column = view.columns.get(bar);
      const first = column?.beats.find((b) => b.staff === staff && b.voice === 0);
      const cursor = column
        ? first
          ? view.cursorOn(column, first, string)
          : view.endSlot(column, staff, 0, string)
        : { staff, column: bar, bar: system.masterBars[bar], voice: 0, beat: null, string };
      if (!cursor) return false;
      view.clearSelection();
      view.setCursor(cursor);
      if (scroll) {
        view.scrollToCursor();
        view.scrollToStaff(staff);
      }
      view.fetchMissing();
      view.requestDraw();
      return true;
    },
    async goToPlayhead(track, bar, offset, scroll = true) {
      const system = view.system;
      const staff = system ? system.modelStaves.findIndex((s) => s.track === track) : -1;
      const model = system?.modelStaves[staff];
      if (!system || !model || bar < 0 || bar >= system.masterBars.length) return false;
      const mine = ++placed;
      // The beat that plays there, as Pause finds it.
      const beat = await transport.beatAt(bar, offset, model.id, 0).catch(() => null);
      await view.ensureColumn(bar);
      if (mine !== placed) return true;
      if (!view.placeCursorOnStaff(staff, bar, beat)) return false;
      // Up or down to the staff (in the horizontal view that never leaves the playhead's place);
      // in the page view the playing system, only if it is in view.
      if (scroll && (!view.isPage || view.playheadInView())) view.scrollToStaff(staff);
      view.fetchMissing();
      return true;
    },
    selectTrackBars: (firstBar, lastBar, firstTrack, lastTrack) => view.selectTrackBars(firstBar, lastBar, firstTrack, lastTrack),
    selectedTrackBars: () => view.selectedTrackBars(),
    cursorAt() {
      const cursor = view.cursor;
      const staff = cursor && view.system?.modelStaves[cursor.staff];
      return cursor && staff ? { track: staff.track, bar: cursor.column } : null;
    },
    cursorBeat() {
      const cursor = view.cursor;
      const staff = cursor && view.system?.modelStaves[cursor.staff];
      if (!cursor || !staff) return null;
      return {
        track: staff.track,
        column: cursor.column,
        bar: idText(cursor.bar),
        voice: cursor.voice,
        beat: cursor.beat && idText(cursor.beat),
      };
    },
    goToBeat(track, column, bar, beat) {
      placed++;
      const system = view.system;
      const barId = parseIdText(bar);
      const beatId = beat === null ? null : parseIdText(beat);
      if (!system || !barId || column < 0 || column >= system.masterBars.length) return false;
      const staff = system.modelStaves.findIndex((s) => s.track === track);
      if (staff < 0) return false;
      const string = Math.max(system.modelStaves[staff].strings - 1, 0);
      view.clearSelection();
      view.setCursor({ staff, column, bar: barId, voice: 0, beat: beatId, string });
      view.scrollToCursor();
      view.scrollToStaff(staff);
      view.fetchMissing();
      view.requestDraw();
      return true;
    },
    onChange(listener) {
      return view.onUpdate(listener);
    },
    onTargetChange(listener) {
      return view.onTarget(listener);
    },
    setLyric: (line, text, move) => view.edit(EditCode.SetLyric, performance.now(), { a: line, b: move, text }),
    pasteLyrics: (line, text) => view.edit(EditCode.PasteLyrics, performance.now(), { a: line, text }),
    setText: (text, move) => view.edit(EditCode.SetText, performance.now(), { b: move, text }),
    enterNote: (value, string) => view.enterNote(value, string),
    removeNote: (place) => view.editNote(EditCode.RemoveNote, place),
    changeNote: (place, value) => view.editNote(EditCode.SetFret, place, value),
    drumGrid: (request) => transport.drumGrid(request),
    async editSong(work) {
      const send = (change: SongChange) => {
        if ("automation" in change) return transport.automationSet({ ...change.automation, revision: change.revision });
        if (!("set" in change)) return "hits" in change ? transport.drumGridWrite(change) : transport.drumGridSet(change);
        const staff = change.bar === undefined ? undefined : view.system?.modelStaves[0];
        const at: Target | null = staff ? { cursor: { staff: idText(staff.id), bar: change.bar!, voice: 0, beat: null, string: 255 } } : (target(true) ?? fallback());
        return at && transport.inspectSet({ target: at, set: change.set, revision: change.revision });
      };
      const write: SongWrite = async (change) => {
        try {
          const update = await send(change);
          if (update) view.applyExternal(update);
          return true;
        } catch (error) {
          if (error instanceof ProblemError && error.problem === SONG_CHANGED) return false;
          throw error;
        }
      };
      await view.queued(() => work(write));
    },
    async setAutomation(request) {
      await view.queued(async () => view.applyExternal(await transport.automationSet(request)));
    },
  };
}

let current: EditorApi | null = null;
const changeListeners = new Set<() => void>();
const targetListeners = new Set<() => void>();

/** The editor of this window (set by main.ts once the score view exists). */
export function setEditorApi(api: EditorApi): void {
  current = api;
  api.onChange(() => changeListeners.forEach((l) => l()));
  api.onTargetChange(() => targetListeners.forEach((l) => l()));
  // Panels that were made before the editor was there ask again.
  targetListeners.forEach((l) => l());
}

/**
 * The editor of this window. Panels are made before the score view is, so this answers "no
 * target" until `setEditorApi` was called, and listeners wait for it.
 */
export function editorApi(): EditorApi {
  return {
    target: (cursorOnly) => current?.target(cursorOnly) ?? null,
    inspect: async (cursorOnly) => (current ? current.inspect(cursorOnly) : null),
    inspectTrackBar: async (track, bar) => (current ? current.inspectTrackBar(track, bar) : null),
    set: async (changes, cursorOnly) => {
      await current?.set(changes, cursorOnly);
    },
    run: (id) => current?.run(id),
    selectBars: (first, last) => current?.selectBars(first, last),
    goTo: (track, bar, scroll) => current?.goTo(track, bar, scroll) ?? false,
    goToPlayhead: async (track, bar, offset, scroll) => (await current?.goToPlayhead(track, bar, offset, scroll)) ?? false,
    selectTrackBars: (firstBar, lastBar, firstTrack, lastTrack) =>
      current?.selectTrackBars(firstBar, lastBar, firstTrack, lastTrack) ?? false,
    selectedTrackBars: () => current?.selectedTrackBars() ?? null,
    cursorAt: () => current?.cursorAt() ?? null,
    cursorBeat: () => current?.cursorBeat() ?? null,
    goToBeat: (track, column, bar, beat) => current?.goToBeat(track, column, bar, beat) ?? false,
    onChange(listener) {
      changeListeners.add(listener);
      return () => changeListeners.delete(listener);
    },
    onTargetChange(listener) {
      targetListeners.add(listener);
      return () => targetListeners.delete(listener);
    },
    enterNote: async (value, string) => {
      await current?.enterNote(value, string);
    },
    removeNote: async (place) => {
      await current?.removeNote(place);
    },
    changeNote: async (place, value) => {
      await current?.changeNote(place, value);
    },
    drumGrid: (request) => {
      if (!current) return Promise.reject(new Error("the editor is not installed yet"));
      return current.drumGrid(request);
    },
    editSong: async (work) => {
      await current?.editSong(work);
    },
    setAutomation: async (request) => {
      await current?.setAutomation(request);
    },
    setLyric: async (line, text, move) => {
      await current?.setLyric(line, text, move);
    },
    pasteLyrics: async (line, text) => {
      await current?.pasteLyrics(line, text);
    },
    setText: async (text, move) => {
      await current?.setText(text, move);
    },
  };
}

/** How often a change is worked out before it is given up: the song changes under it only when
 * something else than this window edits it. */
const TRIES = 5;

/** Changes the song by what it has, not by what a panel shows (an undo it doesn't show yet, #904):
 * `make` works the change out from what `read` answers, again if the song has changed meanwhile;
 * null: nothing to change. Answers whether something was written. */
export async function changeSong<T>(api: EditorApi, read: () => Promise<T>, make: (now: T) => SongChange | null): Promise<boolean> {
  let written = false;
  await api.editSong(async (write) => {
    for (let k = 0; k < TRIES; k++) {
      const change = make(await read());
      if (!change) return;
      written = await write(change);
      if (written) return;
    }
    throw new ProblemError(SONG_CHANGED, "");
  });
  return written;
}
