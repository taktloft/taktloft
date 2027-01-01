// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Edits: the queue that sends them to the engine, and typing digits.

import { nextFrame } from "../latency";
import {
  decodeUpdate,
  EditCode,
  type EditCommand,
  encodeEdit,
  type Id,
  idText,
  parseIdText,
  type PasteOptions,
  sameId,
} from "../bridge/protocol";
import type { NotePlace } from "./types";
import { ViewDraw } from "./draw";

/** Two digits typed within this time make one fret number (Guitar Pro does the same). */
export const DIGIT_WINDOW_MS = 600;

export abstract class ViewEdits extends ViewDraw {
  /** Runs before each write in the queue: what the user did before it comes first in the undo
   * history (a fader's movement, #863). */
  beforeEdit: () => Promise<void> = () => Promise.resolve();

  /** The cursor and the selection the last edit left: other ones are where the user went. */
  private left = "";

  /** The cursor and the selection as text, to tell whether they are still the same. */
  private whereabouts(): string {
    return JSON.stringify([this.cursor, this.selection]);
  }

  /** Resolves when the edits queued so far are applied. */
  settled(): Promise<void> {
    return this.edits;
  }

  /**
   * Runs `work`, a write that isn't an edit command (the inspector, the drum grid, automation),
   * in the queue of the edits: after those in flight and before those that follow, so each sees
   * what the one before left, and `settled()` waits for it too. Its result (or error) is the
   * caller's.
   */
  queued<T>(work: () => Promise<T>): Promise<T> {
    const result = this.edits.then(() => this.beforeEdit()).then(work);
    this.edits = result.then(
      () => undefined,
      () => undefined,
    );
    return result;
  }

  /**
   * Queues an edit. Edits run one after another, each on the state the previous one left,
   * so fast typing never drops or reorders keys (plan §5.1). `eventTime` is the key event's
   * timestamp, for the latency log. `after` runs once the engine's answer is applied.
   */
  enqueue(
    make: () => EditCommand | Uint8Array | null,
    eventTime: number,
    after?: () => void,
  ): Promise<void> {
    const asked = this.whereabouts();
    this.edits = this.edits.then(async () => {
      await this.beforeEdit();
      const command = make();
      if (!command) return;
      const buffer = await this.transport.edit(command instanceof Uint8Array ? command : encodeEdit(command));
      const response = performance.now();
      const update = decodeUpdate(buffer);
      const now = this.whereabouts();
      if (update.replay && now !== asked && now !== this.left) {
        // The user went on (a click) before the undo's answer came: they stay where they went.
        update.cursor = null;
        update.selection = null;
      }
      this.applyEdit(update);
      after?.();
      this.left = this.whereabouts();
      this.drawNow();
      const drawn = performance.now();
      const frame = await nextFrame();
      this.latency.add({
        response: response - eventTime,
        drawn: drawn - eventTime,
        draw: drawn - response,
        frame: Math.max(frame, drawn) - eventTime,
        engine: update.timings.total,
      });
      this.onStatus();
    }).catch((error: unknown) => {
      console.error(error);
    });
    return this.edits;
  }

  /**
   * Queues an editor command at the cursor as it is when the command runs. `selection`: the
   * command works on the selected beats if there are any.
   */
  edit(
    code: EditCode,
    eventTime: number,
    options: {
      a?: number;
      b?: number;
      c?: number;
      flags?: number;
      selection?: boolean;
      /** With `selection`: all staves of a selection of whole tracks, hidden ones too. */
      wholeTracks?: boolean;
      text?: string;
      paste?: PasteOptions;
    } = {},
  ): Promise<void> {
    // The selection is the one at the time of the call: the caller may clear it at once.
    const selection = options.selection ? this.selectionRef(options.wholeTracks) : null;
    return this.enqueue(() => {
      const cursor = this.cursorRef();
      if (!cursor) return null;
      const command: EditCommand = { code, cursor, a: options.a, b: options.b, c: options.c, flags: options.flags };
      if (selection) command.selection = selection;
      if (options.text !== undefined) command.text = options.text;
      if (options.paste) command.paste = options.paste;
      return command;
    }, eventTime);
  }

  /** A digit key: a fret on a fretted staff, a General MIDI drum number on a drum staff. Two
   * digits typed within `DIGIT_WINDOW_MS` on the same beat and string make one number. */
  type(digit: number, eventTime: number): Promise<void> {
    // With a selection the cursor is on all of its notes at once: the number goes to each of
    // them. The selection is the one at the time of the key.
    const selection = this.selectionRef();
    const selected = selection
      ? [selection.startBar, selection.startBeat, selection.endBar, selection.endBeat, ...(selection.notes ?? [])]
          .map((id) => (id ? idText(id) : "-"))
          .join("|")
      : null;
    return this.enqueue(
      () => {
        const cursor = this.cursorRef();
        const c = this.cursor;
        const model = c && this.system?.modelStaves[c.staff];
        if (!cursor || !c || !model || model.instrument === 2) return null;
        const max = model.instrument === 1 ? 127 : this.maxFret;
        const last = this.lastDigit;
        let value = digit;
        const together = selected
          ? last?.selection === selected
          : last?.beat && c.beat && sameId(last.beat, c.beat) && last.string === c.string && last.selection === null;
        if (last && together && eventTime - last.time < DIGIT_WINDOW_MS && last.value * 10 + digit <= max) {
          value = last.value * 10 + digit;
        }
        this.lastDigit = { time: eventTime, value, beat: c.beat, string: c.string, selection: selected };
        if (model.instrument === 0) this.lastFret = value;
        const command: EditCommand = { code: EditCode.SetFret, cursor, a: value };
        if (selection) command.selection = selection;
        return command;
      },
      eventTime,
      // The beat to combine with is the one after the update: at an end slot the first digit
      // makes it.
      () => {
        if (this.lastDigit && this.cursor) this.lastDigit.beat = this.cursor.beat;
      },
    );
  }

  /** Enters a note at the cursor from the instrument panel (#192): a fret on `string`, a MIDI
   * note, or a drum sound, which is added to a kit that lacks it. */
  enterNote(value: number, string?: number): Promise<void> {
    this.clearSelection();
    return this.enqueue(
      () => {
        const cursor = this.cursorRef();
        const model = this.cursor && this.system?.modelStaves[this.cursor.staff];
        if (!cursor || !model) return null;
        if (model.instrument === 0) this.lastFret = value;
        return { code: EditCode.SetFret, cursor: { ...cursor, string: string ?? cursor.string }, a: value, b: model.instrument === 1 ? 1 : 0 };
      },
      performance.now(),
      // The next typed digit starts a new number.
      () => (this.lastDigit = null),
    );
  }

  /** Removes one note or (`SetFret`) gives it another fret, pitch or drum sound, wherever it is:
   * a selection of that note alone, so the cursor stays. */
  editNote(code: EditCode.RemoveNote | EditCode.SetFret, place: NotePlace, value = 0): Promise<void> {
    this.clearSelection();
    return this.enqueue(() => {
      const cursor = this.cursorRef();
      const [staff, bar, beat, note] = [place.staff, place.bar, place.beat, place.note].map(parseIdText);
      if (!cursor || !staff || !bar || !beat || !note) return null;
      const drums = this.system?.modelStaves.some((s) => s.instrument === 1 && sameId(s.id, staff));
      const selection = { startBar: bar, startBeat: beat, endBar: bar, endBeat: beat, staves: [staff], voices: 1 << place.voice, pieces: null, notes: [note], wholeBars: false };
      return { code, cursor, a: value, b: code === EditCode.SetFret && drums ? 1 : 0, selection };
    }, performance.now());
  }

  /** Undo or redo (the toolbar buttons and keys). The cursor and the selection go to what changed;
   * `main/replay.ts` shows it. `step`: this one of the steps there are, not the next (#865). */
  history(code: EditCode.Undo | EditCode.Redo, eventTime: number, step?: number): Promise<void> {
    return this.enqueue(() => {
      const none: Id = [0, 0, 0];
      const cursor = this.cursorRef() ?? { staff: none, bar: none, voice: 0, beat: null, string: 255 };
      return { code, cursor, ...(step === undefined ? {} : { text: String(step) }) };
    }, eventTime);
  }

  /** Brings the cursor and the selection into view after an undo or redo, if they aren't: a
   * place that can be seen already doesn't move. */
  async showPlace(): Promise<void> {
    const cursor = this.cursor;
    if (!cursor) return;
    // Its bar, and the one the selection ends in.
    const ends = this.selection ? [this.selection.anchor.column, this.selection.focus.column] : [];
    for (const column of new Set([cursor.column, ...ends])) await this.ensureColumn(column);
    const canvas = this.canvas.getBoundingClientRect();
    const seen = (whole: boolean) => {
      const [all, at] = [this.placeBox(), this.placeBox(!whole)];
      return !!all && !!at && all.left >= canvas.left && all.right <= canvas.right && at.top >= canvas.top && at.bottom <= canvas.bottom;
    };
    // Up and down the cursor is enough not to move, which is on the tab where there is one: the
    // notation above it may be cut off. Once it moves, all of it comes into view.
    if (!seen(false)) {
      this.scrollToCursor();
      if (!seen(true)) this.scrollToStaff(cursor.staff);
    }
    this.fetchMissing();
    this.drawNow();
  }
}
