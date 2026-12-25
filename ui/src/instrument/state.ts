// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the instrument panel follows: the cursor's staff and beat, the notes of the bars around
// it, and the playback. The engine is asked for WINDOW bars at once, so moving the cursor and
// following the music only look into what is here: no request and no work in the score per
// frame. A panel that is closed doesn't exist, and one behind another tab has no size: it asks
// for nothing.

import { batch, createEffect, createMemo, createSignal, on, onCleanup } from "solid-js";
import type { InstrumentNotes } from "../bridge/api";
import { editorApi, type NotePlace } from "../editor-api";
import type { PanelProps } from "../shell/registry";
import { whenIdle } from "../widgets/edit-sections";
import { type CursorPlace, notesAtCursor, notesPlaying, sameShown, type Shown } from "./model";

const WINDOW = 32;
/** The music is this many bars before the end of what is here: the next bars are asked for. */
const AHEAD = 4;

interface Loaded {
  staff: string;
  track: number;
  first: number;
  notes: InstrumentNotes;
}

interface Place extends CursorPlace {
  staff: string;
  track: number;
}

export function createInstrumentState(props: PanelProps) {
  const api = editorApi();
  const [visible, setVisible] = createSignal(false);
  const [place, setPlace] = createSignal<Place | null>(null);
  const [loaded, setLoaded] = createSignal<Loaded | null>(null);

  // ---- The cursor -----------------------------------------------------------------------------

  function follow(): void {
    const target = api.target(true);
    const at = api.cursorBeat();
    if (!target || !("cursor" in target) || !target.cursor || !at) return void setPlace(null);
    setPlace({ staff: target.cursor.staff, track: at.track, column: at.column, bar: at.bar, voice: at.voice, beat: at.beat });
  }

  // ---- The notes ------------------------------------------------------------------------------

  let generation = 0;
  /** What is on its way: `staff|first bar`. */
  let asked = "";
  async function load(column: number): Promise<void> {
    const at = place();
    if (!at || !visible()) return;
    const mine = ++generation;
    const first = Math.max(0, column - AHEAD);
    asked = `${at.staff}|${first}`;
    try {
      const notes = await props.app.transport.instrumentNotes({ staff: at.staff, firstBar: first, bars: WINDOW });
      if (mine === generation) setLoaded({ staff: at.staff, track: at.track, first, notes });
    } catch {
      // The staff is gone: the cursor goes to another one.
      if (mine === generation) setLoaded(null);
    } finally {
      if (mine === generation) asked = "";
    }
  }
  /** Asks for the bars around `column` unless they are here or on their way. */
  function need(column: number, ahead = 0): void {
    const at = place();
    const have = loaded();
    if (!at) return;
    const count = have?.notes.bars.length ?? 0;
    const atEnd = count < WINDOW;
    if (have?.staff === at.staff && column >= have.first && (column < have.first + count - ahead || (atEnd && column < have.first + count))) return;
    if (asked !== `${at.staff}|${Math.max(0, column - AHEAD)}`) void load(column);
  }
  const reload = () => load(playingBar() ?? place()?.column ?? 0);

  const status = () => props.app.state.playback.status;
  const playingBar = createMemo(() => {
    const now = visible() ? status() : null;
    return now?.state === "playing" ? now.bar : null;
  });

  // The cursor moves with every key: once per frame is enough. Edits: when they pause.
  let frame = 0;
  let cancel: (() => void) | undefined;
  const later = () => {
    if (!visible()) return;
    cancel?.();
    cancel = whenIdle(() => void reload());
  };
  const offTarget = api.onTargetChange(() => {
    if (!visible() || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      follow();
    });
  });
  const offChange = api.onChange(later);
  onCleanup(() => {
    offTarget();
    offChange();
    cancel?.();
    cancelAnimationFrame(frame);
  });
  createEffect(
    on(visible, (shown) => {
      if (!shown) return;
      follow();
      void reload();
    }),
  );
  createEffect(
    on([place, playingBar], ([at, bar]) => {
      if (bar !== null) need(bar, AHEAD);
      else if (at) need(at.column);
    }),
  );

  // ---- What is shown --------------------------------------------------------------------------

  /** The notes and the kind of the cursor's staff, once they are here. */
  const data = () => {
    const have = loaded();
    return have && have.staff === place()?.staff ? have.notes : null;
  };
  const shown = createMemo<Shown[]>(
    () => {
      const have = data();
      const at = place();
      if (!have || !at || !visible()) return [];
      const now = status();
      if (now.state === "playing") return notesPlaying(have, now.bar, now.offset);
      return notesAtCursor(have, at.staff, at);
    },
    [],
    { equals: sameShown },
  );
  /** The key signature where the notes are: how they are named. */
  const key = createMemo(() => {
    const column = playingBar() ?? place()?.column;
    return data()?.bars.find((bar) => bar.index === column)?.key ?? 0;
  });

  // ---- Entering notes -------------------------------------------------------------------------

  /** While the music plays the panel shows it, not the cursor: a click would write a note where
   * the user isn't looking. */
  const canEnter = () => place() !== null && !props.app.state.playback.playing;

  async function write(edit: Promise<void>): Promise<void> {
    await edit;
    cancel?.();
    batch(follow);
    await reload();
  }
  const placeOf = ({ note, beat }: Shown): NotePlace => ({ staff: beat.staff, bar: beat.bar, voice: beat.voice, beat: beat.id, note: note.id });
  /** Enters a fret, a pitch or a drum at the cursor, as typing it does. */
  const enter = (value: number, string?: number) => write(api.enterNote(value, string));
  const remove = (shown: Shown) => write(api.removeNote(placeOf(shown)));
  const change = (shown: Shown, value: number) => write(api.changeNote(placeOf(shown), value));

  /** After a click the keys go to the score again: → goes to the next beat. Not from a window of
   * its own, which would lose the focus to the main one. */
  function backToScore(): void {
    if (props.panel.window() === window) props.app.actions.focusScore();
  }

  const say = (text: string) => void props.app.actions.showMessage(text, { page: props.panel.window().document });

  return { say, visible, setVisible, place, data, shown, key, canEnter, enter, remove, change, backToScore };
}

export type InstrumentState = ReturnType<typeof createInstrumentState>;
