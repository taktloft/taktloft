// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The inspection every section of the Edit panel reads (shared, refreshed when edits pause), and
// the change they write.

import { createRoot, createSignal, onCleanup } from "solid-js";
import type { AppStore } from "../../app/store";
import { type Changes, type Inspection, ProblemError } from "../../bridge/api";
import { problemText } from "../../editor";
import { editorApi } from "../../editor-api";
import { m } from "../../i18n";
import { asError, asWarning } from "../../messagestack";

/**
 * How long the inspector waits after the last edit or cursor move before it asks the engine
 * again. Asking after every keystroke put several requests in front of the next keystroke's
 * edit and broke the 8 ms budget (plan §5.1), so the inspector catches up when typing pauses.
 */
export const INSPECT_DELAY_MS = 120;

/** How long it then waits for the browser to be idle: in a view that is busy (playing, a large
 * song) that can be never, and the panel must not lag behind the cursor (#789). */
const IDLE_LIMIT_MS = 100;

/** Tells a single step (a click, one arrow key) from a series of them (typing, a held key). */
export function singleSteps(pause = INSPECT_DELAY_MS): (now: number) => boolean {
  let last = Number.NEGATIVE_INFINITY;
  return (now) => {
    const single = now - last >= pause;
    last = now;
    return single;
  };
}

/**
 * Runs `work` once the edits have paused for INSPECT_DELAY_MS and the browser is idle, so a
 * keystroke never waits behind it. Returns the function that cancels it.
 */
export function whenIdle(work: () => void): () => void {
  let idle: number | undefined;
  const timer = setTimeout(() => {
    idle = typeof requestIdleCallback === "function" ? requestIdleCallback(work, { timeout: IDLE_LIMIT_MS }) : undefined;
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
  /** A change is on its way to the engine: what was asked before it is old. */
  writing: () => void;
  /** It is done, or was refused: the last one that is asks again. */
  written: () => void;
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
      // The answer on its way is one to show at once.
      let urgent = false;
      const reload = async (now = false) => {
        const mine = ++generation;
        urgent = now;
        try {
          const found = await editorApi().inspect(cursorOnly);
          // Re-rendering the sections is work on the UI thread: also only when idle, unless it
          // was a single step (see below).
          const apply = () => {
            if (mine !== generation) return;
            urgent = false;
            setData(found);
          };
          if (!now && typeof requestIdleCallback === "function") requestIdleCallback(apply, { timeout: IDLE_LIMIT_MS });
          else apply();
        } catch {
          if (mine !== generation) return;
          urgent = false;
          setData(null);
        }
      };
      const single = singleSteps();
      // Changes the engine still works on. An answer from before one of them would put its
      // control back to its old state, so nothing is asked until all are done (#885).
      let writes = 0;
      // What is asked then is to be shown at once.
      let atOnce = false;
      const later = () => {
        cancel?.();
        cancel = whenIdle(() => void reload());
      };
      // What was asked before a change is old: shown after it, it put controls back to their
      // old state until the next answer (#474). Where one was to be shown at once (a cursor that
      // went to another track), it is asked for again at once.
      const changed = () => {
        single(performance.now());
        if (writes > 0) return;
        if (urgent) {
          cancel?.();
          return void reload(true);
        }
        generation++;
        later();
      };
      const api = editorApi();
      // A cursor that goes to another track (a click on a track) is no typing: the sections show
      // that track at once. Waiting for the pause left the Track tab half switched, its title
      // and sound on the new track and its name and colour on the old one (#526). Nor is a
      // single step on the same track (#789).
      let track = api.cursorAt()?.track ?? null;
      const onTarget = () => {
        const now = api.cursorAt()?.track ?? null;
        const alone = single(performance.now());
        const wait = now === null || (now === track && !alone);
        if (now !== null) track = now;
        if (writes > 0) {
          atOnce ||= !wait;
          return;
        }
        if (wait) return later();
        cancel?.();
        void reload(true);
      };
      const offTarget = api.onTargetChange(onTarget);
      const offChange = api.onChange(changed);
      void reload();
      return {
        data,
        users: 0,
        writing: () => {
          writes++;
          cancel?.();
          generation++;
          atOnce ||= urgent;
          urgent = false;
        },
        written: () => {
          if (--writes > 0) return;
          const now = atOnce;
          atOnce = false;
          if (now) void reload(true);
          else later();
        },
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

/** Makes a change; a refusal is shown as a message. Whether it was made. */
export async function change(app: AppStore, changes: Changes, cursorOnly = false): Promise<boolean> {
  const inspections = [...shared.values()];
  for (const inspection of inspections) inspection.writing();
  try {
    await editorApi().set(changes, cursorOnly);
    return true;
  } catch (error) {
    if (error instanceof ProblemError) app.actions.showMessage(problemText(error.problem, error.detail), asWarning);
    else app.actions.showMessage(m.error({ message: String(error) }), asError);
  } finally {
    for (const inspection of inspections) inspection.written();
  }
  return false;
}
