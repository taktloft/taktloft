// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Editing the score with keyboard and mouse (plan M2 editor core, step 3): the keys of
// keymap.json, mouse clicks, drags and double clicks, the clipboard. The engine applies the
// Guitar Pro rules (crates/engine/src/edit); this file only says what was asked, at the cursor
// or on the selection.

import { SONG_CHANGED } from "./bridge/api";
import { type Action, commandById, digitOf, type Resolved, resolve } from "./input";
import { m } from "./i18n";
import { installPasteSpecial } from "./pastespecial";
import { EDIT_AFTER, EDIT_KEEP_FRET, EditCode, encodeSelection, type PasteOptions, sameId, StaffKind } from "./bridge/protocol";
import { popoutCaptureHandlers, popoutKeyHandlers } from "./popoutkeys";
import type { CopyResult, Transport } from "./bridge/transport";
import { DIGIT_WINDOW_MS, type Pos, type ScoreView, type SelectedNote } from "./view";
import { isTouchpadWheel, wheelDeltaY, wheelFromNames, wheelPixels, wheelScroll } from "./wheel";
import { writeNotes } from "./bridge/clipboard";
import { asDone, asWarning } from "./messagestack";
import type { ShowMessage } from "./messagestackview";

/** The commands that open the window "Print and export", and the format each opens it at. */
const EXPORT_COMMANDS: Readonly<Record<string, string>> = { print: "print", exportPdf: "pdf", exportMusicXml: "musicxml", exportGp: "gp", exportMidi: "midi", exportAudio: "audio" };

export interface EditorHooks {
  /** Space: plays from the cursor, or pauses (the cursor stays where the music was). */
  togglePlay(): void;
  /** Ctrl+Space: plays from the start of the song, or stops (back to where the play started). */
  playOrStop(): void;
  /** A click, or Ctrl+←/→, put the cursor on a place of the score: while playing, the music
   * goes on from there. */
  clickedPlace(): void;
  toggleLoop(): void;
  /** The keys of the note value (+ and −) while the music plays: faster (1) or slower (-1).
   * False when nothing plays: then they are the note value's. */
  changeSpeed(direction: -1 | 1): boolean;
  toggleView(): void;
  /** The commands of the views and page zooms; false if `id` is another one. */
  viewCommand(id: string): boolean;
  chooseSong(): void;
  save(asNew: boolean): void;
  /** A new song in a new tab. */
  newSong(): void;
  /** Closes the song in front (asks about unsaved changes). */
  closeSong(): void;
  /** Reopens the song tab closed last (Ctrl+Shift+T); each press goes one further back. */
  reopenSong(): void;
  /** Brings the next (1) or previous (-1) tab to the front. */
  switchSong(step: number): void;
  /** Zooms the score by a factor, or back to the default size (null). */
  zoom(factor: number | null): void;
  showMessage: ShowMessage;
  /** Shows the drum grid and focuses it. */
  drumGrid(): void;
  /** Names a chord from the notes at the cursor and puts it on the beat. */
  chordFromNotes(): void;
  /** Opens the lyrics entry at the cursor. */
  enterLyrics(): void;
  /** Opens the field for the free text of the beat at the cursor. */
  enterText(): void;
  /** Opens the bend editor for the note at the cursor (or the selected notes). */
  editBend(): void;
  /** Opens the window "Print and export" at a format. */
  openExport(format: string): void;
  /** Does an action to the track at the cursor: add a track above or below it, move it, remove
   * it (#575); `id` is the keymap command (`TRACK_COMMANDS`). */
  trackCommand(id: string): void;
  /** Whether the start page is shown (no song open, or asked for, #556): only the keys for a
   * new song and the open dialog do something then. */
  startShown?(): boolean;
}

/** What the palette and the inspector can do with the editor. */
export interface EditorHandle {
  /** Runs a score command of keymap.json by its id (what its key would do). */
  run(commandId: string): void;
  /** Runs an engine edit code by name with arguments (palette buttons without a key). */
  edit(code: string, options: { a?: number; b?: number; c?: number }): void;
  /** Selects whole bars, 0-based and inclusive. */
  selectBars(first: number, last: number): void;
}

const CODES: Record<string, EditCode> = {
  SetFret: EditCode.SetFret,
  RemoveNote: EditCode.RemoveNote,
  Undo: EditCode.Undo,
  Redo: EditCode.Redo,
  SetNoteValue: EditCode.SetNoteValue,
  Longer: EditCode.Longer,
  Shorter: EditCode.Shorter,
  ToggleDot: EditCode.ToggleDot,
  ToggleDoubleDot: EditCode.ToggleDoubleDot,
  ToggleTuplet: EditCode.ToggleTuplet,
  ToggleRest: EditCode.ToggleRest,
  ToggleTie: EditCode.ToggleTie,
  InsertBeat: EditCode.InsertBeat,
  DeleteBeat: EditCode.DeleteBeat,
  ToggleNoteEffect: EditCode.ToggleNoteEffect,
  ToggleBeatEffect: EditCode.ToggleBeatEffect,
  SetDynamic: EditCode.SetDynamic,
  InsertBars: EditCode.InsertBars,
  DeleteBars: EditCode.DeleteBars,
  AddStaffPosition: EditCode.AddStaffPosition,
  MoveNote: EditCode.MoveNote,
  Paste: EditCode.Paste,
  ClearSelection: EditCode.ClearSelection,
  Duplicate: EditCode.Duplicate,
  ShiftString: EditCode.ShiftString,
  Transpose: EditCode.Transpose,
  MoveToStaff: EditCode.MoveToStaff,
};

/** The commands that work on the selected beats when there is a selection. */
const ON_SELECTION = new Set<EditCode>([
  EditCode.RemoveNote,
  EditCode.SetNoteValue,
  EditCode.Longer,
  EditCode.Shorter,
  EditCode.ToggleDot,
  EditCode.ToggleDoubleDot,
  EditCode.ToggleTuplet,
  EditCode.ToggleRest,
  EditCode.ToggleTie,
  EditCode.DeleteBeat,
  EditCode.ToggleNoteEffect,
  EditCode.ToggleBeatEffect,
  EditCode.SetDynamic,
  EditCode.DeleteBars,
  EditCode.ClearSelection,
  EditCode.ShiftString,
  EditCode.Transpose,
  EditCode.MoveToStaff,
]);

/** What the user is told when a command did nothing (code of the engine's `Problem`). */
export function problemText(code: number, detail: string): string {
  switch (code) {
    case 1:
      return m.problemNoteOutOfRange({ detail });
    case 2:
      return m.problemNotInKit({ detail });
    case 3:
      return m.problemOccupied();
    case 4:
      return m.problemClipboardEmpty();
    case 5:
      return m.problemNothingSelected();
    case 6:
      return m.problemLastBar();
    case 7:
      return m.problemIncompatible();
    case 8:
      return m.problemLayered();
    case 9:
      return m.problemNoString();
    case 10:
      return m.problemRegionCrossesSection();
    case 11:
      return m.problemTooManyNotes();
    case 12:
      return m.problemCannotSplit();
    case 13:
      return m.problemLastTrack();
    case 14:
      return m.problemNotesRemoved({ detail });
    case 15:
      return m.problemNoNotes();
    case 16:
      return m.problemNotSung();
    case 17:
      return m.problemNoLyrics();
    case 18:
      return m.problemLyricsCut({ detail });
    case 19:
      return m.problemRegionExists();
    case 20:
      return m.problemRegionSection();
    case 21:
      return m.problemNoRegion();
    case 22:
      return m.problemRegionRemainder();
    case 23:
      return m.problemRegionInside();
    case 24:
      return m.problemNotesDropped({ detail });
    case 25:
      return m.problemNotesShifted({ detail });
    case 26:
      return m.problemNoStringThere();
    case 27:
      return m.problemNoPitch();
    case 28:
      return m.problemHitsCollide();
    case 29:
      return detail ? m.problemCannotMerge({ detail }) : m.problemCannotMergeMeter();
    case 30:
      return m.problemNoOtherStaff();
    case 31:
      return detail ? m.problemStaffHasNoRoom({ detail }) : m.problemStaffHasNoRoomMeter();
    case 32:
      return m.problemDrumsLocked();
    case 33:
      return m.problemNoBeat();
    case 34:
      return m.problemDrumsDropped({ detail });
    case 35:
      return m.problemSimileFirst();
    case 36:
      return m.problemSimileLast();
    case 37:
      return m.problemSimileRegion();
    case 38:
      return m.problemKeyboardOnly();
    case SONG_CHANGED:
      return m.problemSongChanged();
    default:
      return m.problemUnknown({ code: String(code) });
  }
}

/** A drag of less than this many pixels is a click. */
const DRAG_PIXELS = 4;

/** Alt held, and not as part of AltGr (which Windows sends as Ctrl+Alt): Alt+drag selects
 * single notes (issue #104). */
function altHeld(event: MouseEvent): boolean {
  return event.altKey && !event.ctrlKey && !event.getModifierState("AltGraph");
}

/** Ctrl (Cmd on a Mac) held without Alt: Ctrl+drag on a note moves it. */
function moveHeld(event: MouseEvent): boolean {
  return (event.ctrlKey || event.metaKey) && !event.altKey;
}

export function installEditor(view: ScoreView, transport: Transport, hooks: EditorHooks): EditorHandle {
  const canvas = view.canvas;

  view.onProblem = (code, detail) => hooks.showMessage(problemText(code, detail), asWarning);
  void transport
    .editorInfo()
    .then((info) => {
      view.maxFret = info.maxFret;
      view.ghostGlyphs = info.ghostRest;
    })
    .catch(() => undefined);

  // ---- Clipboard -------------------------------------------------------------------------

  /** The copy in progress: a paste typed right after it waits for it. */
  let copying: Promise<unknown> = Promise.resolve();
  /** What the last copy in this window said about its clip (the paste dialog's lists). */
  let lastCopy: CopyResult | null = null;

  function copy(allTracks = false): Promise<boolean> {
    const done = copyNow(allTracks);
    copying = done;
    return done;
  }

  async function copyNow(allTracks: boolean): Promise<boolean> {
    const ref = allTracks ? view.allTracksRef() : view.selectionRef(true);
    if (!ref) {
      hooks.showMessage(m.problemNothingSelected());
      return false;
    }
    try {
      const result = await transport.copy(encodeSelection(ref));
      lastCopy = result;
      try {
        await writeNotes(result);
      } catch {
        // The engine keeps the clip; pasting in this window works without the system clipboard.
        hooks.showMessage(m.editClipboardDenied(), asWarning);
      }
      hooks.showMessage(m.editCopied({ bars: result.bars }), asDone);
      return true;
    } catch {
      hooks.showMessage(m.problemNothingSelected());
      return false;
    }
  }

  async function paste(mode: number, time: number, options?: PasteOptions): Promise<void> {
    await copying;
    // Without access to the system clipboard, the engine pastes its own clip.
    const text = await transport.readClipboard(lastCopy?.text);
    await view.edit(EditCode.Paste, time, { a: mode, text, paste: options });
  }

  const pasteSpecial = installPasteSpecial({
    view,
    transport,
    clip: () => lastCopy,
    paste: (mode, options) => paste(mode, performance.now(), options),
  });

  // ---- Drums: the first digit waits for a second one -----------------------------------------

  /** A General MIDI drum number has two digits (27 to 87): the first digit waits for a second. */
  let drumDigit: { value: number; timer: ReturnType<typeof setTimeout>; time: number } | null = null;

  function flushDrumDigit(): void {
    if (!drumDigit) return;
    clearTimeout(drumDigit.timer);
    const { value, time } = drumDigit;
    drumDigit = null;
    void view.edit(EditCode.SetFret, time, { a: value, selection: true });
  }

  function typeDigit(digit: number, time: number): void {
    const model = view.cursor && view.system?.modelStaves[view.cursor.staff];
    if (model?.instrument !== 1) {
      void view.type(digit, time);
      return;
    }
    if (drumDigit && drumDigit.value * 10 + digit <= 127) {
      const value = drumDigit.value * 10 + digit;
      clearTimeout(drumDigit.timer);
      drumDigit = null;
      void view.edit(EditCode.SetFret, time, { a: value, selection: true });
      return;
    }
    flushDrumDigit();
    drumDigit = { value: digit, time, timer: setTimeout(flushDrumDigit, DIGIT_WINDOW_MS) };
  }

  // ---- Commands --------------------------------------------------------------------------------

  function sendEdit(action: Extract<Action, { kind: "edit" }>, time: number): void {
    const code = CODES[action.code];
    if (code === undefined) return;
    const options: Parameters<ScoreView["edit"]>[2] = {
      a: action.a,
      b: action.b,
      c: action.c,
      flags: action.flags,
      selection: ON_SELECTION.has(code),
    };
    if (code === EditCode.InsertBars) options.a = 1;
    void view.edit(code, time, options);
    // The beats and bars a selection covered are gone.
    if (code === EditCode.DeleteBeat || code === EditCode.DeleteBars) view.clearSelection();
  }

  function duplicate(time: number): void {
    const cursor = view.cursor;
    if (!view.selection && cursor) view.selectBars(cursor.column, cursor.column);
    const bars = view.selectedBars();
    if (!bars) return;
    // Duplicating works on whole bars: the selection grows to them.
    view.selectBars(bars[0], bars[1]);
    void view.edit(EditCode.Duplicate, time, { selection: true });
  }

  /** `repeat`: the key is held down (an auto-repeated key event). */
  function perform(action: Resolved, time: number, repeat = false): void {
    switch (action.kind) {
      case "digit":
        // Set by the key event: `digitOf` needs it.
        break;
      case "delete":
        void view.edit(EditCode.RemoveNote, time, { selection: true });
        break;
      case "undo":
        void view.history(EditCode.Undo, time);
        break;
      case "redo":
        void view.history(EditCode.Redo, time);
        break;
      case "move": {
        flushDrumDigit();
        const anchor = view.anchorInfo();
        const before = view.cursor;
        const pastEnd = view.move(action.dx, action.dy, action.bar, action.extend);
        if (action.extend && anchor) view.extendSelection(anchor);
        else view.clearSelection();
        // → or Ctrl+→ past the end of the song appends a bar; the engine puts the cursor at its
        // end slot (#467). Not from a held key: that would add bars as long as it is held.
        if (pastEnd && !repeat) {
          void view.edit(EditCode.InsertBars, time, { a: 1, flags: EDIT_AFTER }).then(() => {
            if (action.bar) hooks.clickedPlace();
          });
          break;
        }
        // Ctrl+←/→ while playing: the music goes on from the bar the cursor went to, as after
        // a click there.
        const now = view.cursor;
        const moved = now && (!before || now.column !== before.column || !(now.beat && before.beat ? sameId(now.beat, before.beat) : now.beat === before.beat));
        if (action.bar && !action.extend && moved) hooks.clickedPlace();
        break;
      }
      case "track":
        // Ctrl+↑/↓: the previous or next track. During playback the music goes on where it is.
        flushDrumDigit();
        if (view.moveByTrack(action.step)) view.clearSelection();
        break;
      case "home":
      case "end":
        flushDrumDigit();
        view.moveToEdge(action.kind === "end", action.song);
        view.clearSelection();
        break;
      case "voice":
        view.setVoice(action.voice);
        break;
      case "edit":
        flushDrumDigit();
        sendEdit(action, time);
        break;
      case "copy":
        void copy(action.allTracks);
        break;
      case "cut":
        void copy().then((ok) => {
          if (ok) void view.edit(EditCode.ClearSelection, time, { selection: true, wholeTracks: true });
        });
        break;
      case "paste":
        void paste(action.mode, time);
        break;
      case "selectAll":
        view.selectAll();
        break;
      case "confirmRest": {
        // Enter at the end slot adds the ghost rest drawn there (issue #333): the same as R
        // there, so the cursor goes on to the next end slot. Elsewhere Enter does nothing.
        flushDrumDigit();
        const cursor = view.cursor;
        if (cursor && cursor.beat === null && !view.selection) void view.edit(EditCode.ToggleRest, time, {});
        break;
      }
      case "duplicate":
        duplicate(time);
        break;
      case "loop":
        hooks.toggleLoop();
        break;
      case "toggleView":
        hooks.toggleView();
        break;
      case "followPlayback":
        // Scrolls back to the playhead and follows it again (issue #331); stopped, it does nothing.
        view.followAgain();
        break;
      case "clearSelection":
        view.clearSelection();
        break;
      case "zoom":
        hooks.zoom(action.factor);
        break;
      case "zoomReset":
        hooks.zoom(null);
        break;
      case "play":
        hooks.togglePlay();
        break;
      case "playOrStop":
        hooks.playOrStop();
        break;
      case "open":
        hooks.chooseSong();
        break;
      case "save":
        hooks.save(false);
        break;
      case "saveAs":
        hooks.save(true);
        break;
      case "newSong":
        hooks.newSong();
        break;
      case "closeSong":
        hooks.closeSong();
        break;
      case "reopenSong":
        hooks.reopenSong();
        break;
      case "switchSong":
        hooks.switchSong(action.step);
        break;
      case "command":
        if (action.id === "drumGrid") hooks.drumGrid();
        else if (action.id === "chordFromNotes") hooks.chordFromNotes();
        else if (action.id === "enterLyrics") hooks.enterLyrics();
        else if (action.id === "enterText") hooks.enterText();
        else if (action.id === "editBend") hooks.editBend();
        else if (action.id === "pasteSpecial") void copying.then(() => pasteSpecial.open());
        else if (action.id in EXPORT_COMMANDS) hooks.openExport(EXPORT_COMMANDS[action.id]!);
        else if (!hooks.viewCommand(action.id)) hooks.trackCommand(action.id);
        break;
    }
  }

  /** The keys of the score and the song, for the main window and every pop-out window. */
  function handleKey(event: KeyboardEvent): void {
    // `tagName`, not instanceof: the target may belong to a pop-out window (another realm).
    const tag = (event.target as Element | null)?.tagName;
    if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
    // A dialog (paste special) has its own keys; so has a message the user clicked into (Ctrl+C
    // copies its words, not bars).
    if ((event.target as Element | null)?.closest?.("dialog, .message-stack")) return;
    // Enter on a focused button presses that button, nothing else (Space plays: playbackKey).
    if (tag === "BUTTON" && event.key === "Enter") return;
    const action = resolve(event);
    if (!action) return;
    if (hooks.startShown?.() && action.kind !== "newSong" && action.kind !== "reopenSong" && action.kind !== "open") return;
    event.preventDefault();
    if (action.kind === "edit" && (action.code === "Shorter" || action.code === "Longer") && hooks.changeSpeed(action.code === "Shorter" ? 1 : -1)) return;
    if (action.kind === "digit") typeDigit(digitOf(event), event.timeStamp);
    else perform(action, event.timeStamp, event.repeat);
  }
  window.addEventListener("keydown", handleKey);
  popoutKeyHandlers.push(handleKey);

  /** Space and Ctrl+Space always play, pause and stop (#112), whatever has the focus: they
   * are taken before a focused button, checkbox, slider or panel sees them (in the capture
   * phase), so a button clicked with the mouse doesn't press again on the next Space. Enter
   * still presses the focused button. Not while typing text, in an open menu or a dialog. */
  let spaceTaken = false;
  function playbackKey(event: KeyboardEvent): void {
    if (event.key !== " ") return;
    const target = event.target as HTMLElement | null;
    if (typesText(target) || target?.closest?.('[role="menu"], dialog, .message-stack')) return;
    if (event.type === "keyup") {
      // The keyup of a Space taken on keydown must not press a focused button either.
      if (spaceTaken) {
        spaceTaken = false;
        event.preventDefault();
        event.stopPropagation();
      }
      return;
    }
    const action = resolve(event);
    if (action?.kind !== "play" && action?.kind !== "playOrStop") return;
    event.preventDefault();
    event.stopPropagation();
    spaceTaken = true;
    if (!event.repeat) perform(action, event.timeStamp);
  }
  window.addEventListener("keydown", playbackKey, true);
  window.addEventListener("keyup", playbackKey, true);
  popoutCaptureHandlers.push(playbackKey);

  // ---- Mouse ---------------------------------------------------------------------------------

  type HitResult = NonNullable<ReturnType<ScoreView["hit"]>>;
  /** `x`, `y`: where the drag started, in CSS pixels of the canvas; `wx`, `wy`: the same place
   * in the world (staff spaces), so the band stays anchored there while the view scrolls;
   * `px`, `py`: where the pointer is now, in CSS pixels of the canvas. */
  interface DragStart {
    x: number;
    y: number;
    wx: number;
    wy: number;
    px: number;
    py: number;
    dragging: boolean;
  }
  type Gesture =
    | (DragStart & { kind: "note"; hit: HitResult })
    /** `free`: Alt, only the notes in the rectangle; `add`: Shift+Alt, to the notes selected. */
    | (DragStart & { kind: "band"; free: boolean; add: boolean; hit: HitResult | null; text: boolean })
    /** A handle at the start or end of the selection (#196); `fixed`: the end that stays. */
    | (DragStart & { kind: "edge"; fixed: Pos });
  let gesture: Gesture | null = null;

  const point = (event: MouseEvent): [number, number] => {
    const rect = canvas.getBoundingClientRect();
    return [event.clientX - rect.left, event.clientY - rect.top];
  };

  /** The note of a hit as a note of a selection. */
  const selectedNote = (hit: HitResult): SelectedNote | null =>
    hit.note
      ? { id: hit.note.id, pos: { column: hit.cursor.column, bar: hit.cursor.bar, beat: hit.cursor.beat }, staff: hit.cursor.staff }
      : null;

  canvas.addEventListener("mousedown", (event) => {
    if (event.button !== 0) return;
    flushDrumDigit();
    const [x, y] = point(event);
    canvas.focus();
    const hit = view.hit(x, y);
    const free = altHeld(event);
    if (free) event.preventDefault();
    if (event.shiftKey && !free) {
      // Shift+click: the selection grows from where the cursor (or the selection) started.
      const anchor = view.anchorInfo();
      if (hit) view.setCursor(hit.cursor);
      if (anchor) view.extendSelection(anchor);
      return;
    }
    if (event.detail >= 3 && !free && hit) {
      // Triple-click: the whole track (the double-click before it selected the bar).
      view.setCursor(hit.cursor);
      const track = view.system?.modelStaves[view.system.staves[hit.drawn].model].track;
      if (track !== undefined) view.selectTrackBars(0, (view.system?.masterBars.length ?? 1) - 1, track, track);
      return;
    }
    const start: DragStart = { x, y, wx: view.x + x / view.scale, wy: view.y + y / view.scale, px: x, py: y, dragging: false };
    // A handle at an edge of the selection: a drag moves the edge, the selection stays.
    const edge = free ? null : view.edgeAt(x, y);
    const fixed = edge && view.edgeFixedEnd(edge);
    if (fixed) {
      gesture = { ...start, kind: "edge", fixed };
      canvas.style.cursor = EDGE_CURSOR;
      return;
    }
    const add = free && event.shiftKey;
    // A click on a text above a staff does nothing (a double-click opens it), a drag selects.
    const text = !free && !moveHeld(event) && view.textAt(x, y) !== null;
    if (!text) {
      if (hit) view.setCursor(hit.cursor);
      if (!add) view.clearSelection();
    }
    view.requestDraw();
    // A drag selects, wherever it starts (also on a note); Ctrl+drag on a note moves it.
    gesture = hit?.note && moveHeld(event) ? { ...start, kind: "note", hit } : { ...start, kind: "band", free, add, hit, text };
  });

  /** Where the drag started, in CSS pixels of the canvas as the view is scrolled now. */
  const dragAnchor = (drag: DragStart): [number, number] => [(drag.wx - view.x) * view.scale, (drag.wy - view.y) * view.scale];

  /** Shows the band or the ghost for where the pointer is now. */
  function showDrag(drag: Gesture): void {
    if (drag.kind === "note") {
      view.ghost = { x: drag.px, y: drag.py };
    } else if (drag.kind === "edge") {
      view.dragEdge(drag.fixed, drag.px, drag.py);
    } else {
      const [x0, y0] = dragAnchor(drag);
      view.band = { x0, y0, x1: drag.px, y1: drag.py, free: drag.free };
    }
    view.requestDraw();
  }

  window.addEventListener("mousemove", (event) => {
    if (!gesture) {
      // The pointer over a handle of the selection shows it can be dragged.
      if (event.target === canvas) {
        const [px, py] = point(event);
        canvas.style.cursor = view.edgeAt(px, py) ? EDGE_CURSOR : view.textAt(px, py) ? "text" : "";
      }
      return;
    }
    const [x, y] = point(event);
    gesture.px = x;
    gesture.py = y;
    if (!gesture.dragging && Math.hypot(x - gesture.x, y - gesture.y) < DRAG_PIXELS) return;
    gesture.dragging = true;
    showDrag(gesture);
    startEdgeScroll();
  });

  // A drag near or beyond an edge of the view scrolls it that way (#327), faster the further
  // out the pointer is, and goes on while the pointer is held still there.
  let edgeScrollFrame = 0;
  let edgeScrollTime = 0;
  function startEdgeScroll(): void {
    if (edgeScrollFrame) return;
    edgeScrollTime = performance.now();
    edgeScrollFrame = requestAnimationFrame(edgeScrollStep);
  }
  function stopEdgeScroll(): void {
    if (edgeScrollFrame) cancelAnimationFrame(edgeScrollFrame);
    edgeScrollFrame = 0;
  }
  function edgeScrollStep(now: number): void {
    edgeScrollFrame = 0;
    const drag = gesture;
    if (!drag?.dragging) return;
    const seconds = Math.min(0.1, Math.max(0, now - edgeScrollTime) / 1000);
    edgeScrollTime = now;
    // Only towards an edge the pointer moved to: a drag that starts near an edge doesn't
    // scroll away from it.
    const towards = (speed: number, from: number, to: number): number => (Math.sign(speed) === Math.sign(to - from) ? speed : 0);
    const dx = towards(edgeSpeed(drag.px, canvas.clientWidth), drag.x, drag.px) * seconds;
    const dy = towards(edgeSpeed(drag.py, canvas.clientHeight), drag.y, drag.py) * seconds;
    if (dx !== 0 || dy !== 0) {
      const [x, y] = [view.x, view.y];
      view.scrollBy(dx / view.scale, dy / view.scale);
      if (view.x !== x || view.y !== y) {
        view.userScrolled();
        showDrag(drag);
      }
    }
    edgeScrollFrame = requestAnimationFrame(edgeScrollStep);
  }

  window.addEventListener("mouseup", (event) => {
    stopEdgeScroll();
    const current = gesture;
    gesture = null;
    view.ghost = null;
    view.band = null;
    if (current?.kind === "edge") {
      if (current.dragging) {
        const [x, y] = point(event);
        view.dragEdge(current.fixed, x, y);
      }
      canvas.style.cursor = "";
      view.requestDraw();
      return;
    }
    if (!current?.dragging) {
      if (current?.kind === "band" && current.text) {
        view.requestDraw();
        return;
      }
      // Alt+click on a note selects it; Shift+Alt+click adds it or takes it out.
      const note = current?.kind === "band" && current.free && current.hit ? selectedNote(current.hit) : null;
      if (note && current?.kind === "band") view.selectNotes([note], current.add, current.add);
      view.requestDraw();
      // A plain click (or Ctrl+click) that put the cursor on a place: playback follows it.
      if (current?.hit && !(current.kind === "band" && current.free)) hooks.clickedPlace();
      return;
    }
    const [x, y] = point(event);
    if (current.kind === "note") moveNote(current.hit, x, y, event.shiftKey);
    else {
      const [x0, y0] = dragAnchor(current);
      // A band let go beyond an edge ends at the edge: it selects what can be seen, not the
      // bar just past it (#652).
      const x1 = Math.min(Math.max(x, 0), canvas.clientWidth);
      const y1 = Math.min(Math.max(y, 0), canvas.clientHeight);
      rubberBand({ x0, y0, x1, y1, free: current.free }, current.add);
    }
    view.requestDraw();
  });

  /** Drops a dragged note on a place: another string of its beat, or another beat. */
  function moveNote(from: HitResult, x: number, y: number, keepFret: boolean): void {
    const target = view.hit(x, y);
    const note = from.note;
    if (!target || !note || target.cursor.staff !== from.cursor.staff) return;
    const sourceCursor = view.cursorRef();
    const staff = view.system?.modelStaves[from.cursor.staff];
    if (!sourceCursor || !staff) return;
    const source = { ...sourceCursor, staff: staff.id, bar: from.cursor.bar, voice: from.cursor.voice, beat: from.cursor.beat, string: from.cursor.string };
    const sameSpot = sameId(target.cursor.bar, from.cursor.bar) && target.cursor.beat !== null && from.cursor.beat !== null && sameId(target.cursor.beat, from.cursor.beat) && target.cursor.string === from.cursor.string;
    if (sameSpot) return;
    void view.enqueue(
      () => ({
        code: EditCode.MoveNote,
        cursor: source,
        flags: keepFret ? EDIT_KEEP_FRET : 0,
        target: {
          bar: target.cursor.bar,
          beat: target.cursor.beat,
          voice: target.cursor.voice,
          string: target.cursor.string,
          fret: note.fret,
        },
      }),
      performance.now(),
    );
  }

  /** Selects what a dragged rectangle covers: the beats from the first in it to the last, on
   * every staff it touches, or (free, Alt) only the notes inside it. */
  function rubberBand(band: { x0: number; y0: number; x1: number; y1: number; free: boolean }, add: boolean): void {
    const area = view.bandArea(band);
    if (!area) return;
    if (band.free) {
      view.selectNotes(view.bandNotes(area), add);
      return;
    }
    const beats = view.bandBeats(area);
    if (!beats || !area.staves) return;
    view.selectRange(beats[0], beats[1], area.staves);
  }

  canvas.addEventListener("dblclick", (event) => {
    const [x, y] = point(event);
    const text = event.altKey || moveHeld(event) ? null : view.textAt(x, y);
    if (text) {
      view.setCursor(text);
      view.clearSelection();
      view.requestDraw();
      hooks.enterText();
      return;
    }
    const hit = view.hit(x, y);
    const system = view.system;
    if (!hit || !system) return;
    const staff = system.staves[hit.drawn];
    if (!staff) return;
    view.setCursor(hit.cursor);
    // On a beat: its bar, on its track, is selected (the same as a double-click in the track
    // overview). Where there is no beat (the end slot of a bar), it still adds a note (#471).
    if (hit.cursor.beat) {
      const track = view.system!.modelStaves[staff.model].track;
      view.selectTrackBars(hit.cursor.column, hit.cursor.column, track, track);
      return;
    }
    const cursor = view.cursorRef();
    if (!cursor) return;
    const time = event.timeStamp;
    // Slashes don't say which note it would be.
    if (staff.kind === StaffKind.Slash) return;
    if (staff.kind === StaffKind.Tab) {
      // A tab line: the note of the last fret typed.
      void view.edit(EditCode.SetFret, time, { a: view.lastFret });
    } else {
      void view.edit(EditCode.AddStaffPosition, time, { a: Math.max(0, Math.min(255, hit.halfSpace + 64)) });
    }
  });

  canvas.addEventListener(
    "wheel",
    (event) => {
      event.preventDefault();
      if (event.ctrlKey) {
        const pixels = wheelPixels(event, canvas.clientWidth);
        const rect = canvas.getBoundingClientRect();
        view.setZoom(view.zoom * Math.exp(-event.deltaY * pixels * 0.002), event.clientX - rect.left, event.clientY - rect.top);
        return;
      }
      // Over the score the wheel scrolls sideways, over the track names up and down; Shift
      // inverts it. Continuous scroll only goes up and down (#604). Pages below each other and
      // in a grid go up and down, Shift sideways; pages side by side are like the line.
      const { dx, dy } =
        view.mode === "page"
          ? { dx: 0, dy: (isTouchpadWheel(event) ? event.deltaY : wheelDeltaY(event)) * wheelPixels(event, canvas.clientWidth) }
          : wheelScroll(event, view.mode === "pages" || view.mode === "grid" || wheelFromNames.has(event), canvas.clientWidth);
      view.scrollBy(dx / view.scale, dy / view.scale);
      view.userScrolled();
    },
    { passive: false },
  );

  return {
    run(commandId: string): void {
      const command = commandById(commandId);
      if (!command) return;
      if (command.kind === "digit") return;
      perform(command, performance.now());
    },
    edit(code: string, options: { a?: number; b?: number; c?: number }): void {
      flushDrumDigit();
      sendEdit({ kind: "edit", code, ...options }, performance.now());
    },
    selectBars(first: number, last: number): void {
      view.selectBars(first, last);
    },
  };
}

/** The mouse pointer over a handle of the selection (#196). */
const EDGE_CURSOR = "ew-resize";

/** Within this many CSS pixels of an edge of the view, a drag scrolls it. */
const EDGE_PIXELS = 32;
/** How fast a drag at an edge scrolls, in CSS pixels per second for each pixel the pointer is
 * inside the edge zone or beyond the edge; never faster than `EDGE_MAX_SPEED`. */
const EDGE_SPEED = 30;
const EDGE_MAX_SPEED = 3000;

/** The scroll speed (CSS pixels per second, negative towards the start) for a pointer at
 * `at` on an axis of the view `size` pixels long: none away from the edges. */
export function edgeSpeed(at: number, size: number): number {
  const zone = Math.min(EDGE_PIXELS, size / 4);
  const depth = at < zone ? at - zone : at > size - zone ? at - (size - zone) : 0;
  return Math.max(-EDGE_MAX_SPEED, Math.min(EDGE_MAX_SPEED, depth * EDGE_SPEED));
}

/** Whether keys typed at `target` are text: a text field (not a button, checkbox, radio or
 * slider), a text area or editable content. `tagName`, not instanceof: the target may belong
 * to a pop-out window (another realm). */
export function typesText(target: HTMLElement | null): boolean {
  if (!target?.tagName) return false;
  if (target.isContentEditable || target.tagName === "TEXTAREA") return true;
  if (target.tagName !== "INPUT") return false;
  const type = (target as HTMLInputElement).type;
  return !["button", "checkbox", "radio", "range", "color", "submit", "reset", "image", "file"].includes(type);
}
