// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Changes of the mixer's routing (buses, sends, inputs, strips), which the UI reads, changes and
// writes as a whole (#867). One that undo can take back is a step at once; a fader or knob that
// moves is written as it comes and is one step when the hand rests.

import type { InsertState, Transport } from "./bridge/transport";

/** How a change of the mixer gets into the undo history. */
export interface Recorder {
  /** Runs a change whose answer names its undo step, if it was one, after the edits that are on
   * their way. `slow` (it loads a plugin): the edits that follow don't wait for it. */
  run<T extends { step?: number }>(work: () => Promise<T>, slow?: boolean): Promise<T>;
  /** The player's answer names a step that was made elsewhere: in a plugin's own window (#923). */
  noted(step: number): void;
  /** The setting `key` of the routing is about to move. */
  moves(key: string): void;
}

type Update = (routing: object) => void;

/** How often a fader that moves is written. */
export const HOLD_MS = 35;

/** `took`: the host's answer to a change, or null with the error. */
export function createRoutingWriter(
  transport: Pick<Transport, "inserts" | "changeInsert" | "mixerStep">,
  recorder: Recorder,
  took: (work: () => Promise<InsertState>) => Promise<void>,
) {
  /** Read, change and write is one thing: two at once would undo each other. */
  let writing: Promise<unknown> = Promise.resolve();
  function alone<T>(work: () => Promise<T>): Promise<T> {
    const result = writing.then(work);
    writing = result.catch(() => undefined);
    return result;
  }

  async function write(update: Update, hold?: boolean): Promise<InsertState> {
    // What the song has now: an undo can have changed it a moment ago.
    const now = await transport.inserts();
    const routing = JSON.parse(now.routing || '{"buses":[],"sends":[]}') as object;
    const before = JSON.stringify(routing);
    update(routing);
    const after = JSON.stringify(routing);
    return after === before ? now : transport.changeInsert(0, { action: "route", routing: after, hold });
  }

  const held = new Map<string, { update: Update; done: (() => void)[] }>();
  let timer: ReturnType<typeof setTimeout> | undefined;

  /** Writes what has moved since the last time: all of it, or only the setting `only`. */
  async function writeHeld(only?: string): Promise<void> {
    const ready = [...held].filter(([key]) => only === undefined || key === only);
    if (ready.length === 0) return;
    for (const [key] of ready) held.delete(key);
    await took(() => write((routing) => ready.forEach(([, { update }]) => update(routing)), true));
    for (const [, { done }] of ready) done.forEach((resolve) => resolve());
  }

  return {
    alone,
    /** A change at once; resolves when it is written. */
    edit: (update: Update): Promise<void> => took(() => recorder.run(() => alone(() => write(update)))),
    /** A fader or knob moves: `update` sets where it is now. Resolves when that is written. */
    move(key: string, update: Update): Promise<void> {
      recorder.moves(key);
      return new Promise((resolve) => {
        const done = held.get(key)?.done ?? [];
        done.push(resolve);
        held.set(key, { update, done });
        timer ??= setTimeout(() => {
          timer = undefined;
          void alone(() => writeHeld());
        }, HOLD_MS);
      });
    },
    /** The movement of `key` is over: the number of its undo step. */
    rested: (key: string): Promise<number | null> =>
      alone(async () => {
        await writeHeld(key);
        return transport.mixerStep(null, {}, true);
      }),
  };
}
