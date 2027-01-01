// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Volume and pan are heard and written while a fader moves; the undo history gets one step per
// movement (#863). A movement starts with its first change, whose value before is kept, and ends
// when the hand rests: a moment after the pointer is let go or the last key, when another
// control moves, or when anything else is about to change the song (`commit`).

/** The channel (null: the master) and what of it moves; `routing`: a setting of a bus or an
 * input, which `key` names. */
export interface Level {
  track: number | null;
  field: "volume" | "pan" | "master" | "routing";
  key?: string;
}

/** A movement that is over: `before` is the value it started from. */
export interface LevelStep<Origin> extends Level {
  before: number;
  origin: Origin;
}

/** How long the hand rests before the movement is one step. */
export const REST_MS = 500;

export function createLevelSteps<Origin>(record: (step: LevelStep<Origin>) => Promise<void>, ended: () => void) {
  let moving: LevelStep<Origin> | null = null;
  let held = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** The steps being recorded, one after another. */
  let recorded: Promise<void> = Promise.resolve();

  function rest(): void {
    clearTimeout(timer);
    if (moving && !held) timer = setTimeout(ended, REST_MS);
  }

  /** The movement so far becomes a step. Resolves when all of them are recorded. */
  function commit(): Promise<void> {
    clearTimeout(timer);
    const step = moving;
    moving = null;
    if (step) recorded = recorded.then(() => record(step)).catch(() => undefined);
    return recorded;
  }

  return {
    commit,
    /** A level is about to change from `before`; `origin` is asked for when a movement starts. */
    moves(level: Level, before: number, origin: () => Origin): void {
      if (moving && (moving.track !== level.track || moving.field !== level.field || moving.key !== level.key)) void commit();
      moving ??= { ...level, before, origin: origin() };
      rest();
    },
    /** The pointer went down or up: a fader held still is still moving. */
    pointer(down: boolean): void {
      held = down;
      rest();
    },
  };
}
