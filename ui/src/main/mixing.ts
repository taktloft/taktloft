// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer, the metronome's volume and the plugin inserts of the song in front.

import { VOLUME_MIN as MIN_DB, VOLUME_MAX as MAX_DB } from "../levels";
import { reconcile } from "solid-js/store";
import { onSetting, settingValue } from "../app/settings";
import type { AppStore } from "../app/store";
import type { MixChange, Transport } from "../bridge/transport";
import { m } from "../i18n";
import type { createInsertsController } from "../inserts";
import type { ShowMessage } from "../messagestackview";
import type { Recorder } from "../mixsteps";
import { createLevelSteps, type Level } from "./levelsteps";
import type { Origin } from "./replayplace";

export function installMixing(
  transport: Transport,
  app: AppStore,
  inserts: ReturnType<typeof createInsertsController>,
  showMessage: ShowMessage,
  /** The undo steps of volume and pan (#863): the control in hand, what to do before the song
   * changes in another way, and a step that was made. */
  history: {
    inHand(): Origin | null;
    queued<T>(work: () => Promise<T>): Promise<T>;
    made(step: number, origin: Origin | null): void;
  },
) {
  /** The changes on their way to the engine. */
  const sending = new Set<Promise<void>>();
  const levelSteps = createLevelSteps<Origin | null>(
    async ({ track, field, key, before, origin }) => {
      await Promise.all(sending);
      const routing = field === "routing" && key !== undefined;
      const step = await (routing ? inserts.routingRested(key) : transport.mixerStep(track, { [field]: before }));
      if (step !== null) history.made(step, origin);
    },
    // Through the queue of the edits, which records it first.
    () => void history.queued(() => Promise.resolve()),
  );
  const recorder: Recorder = {
    async run(work, slow = false) {
      const origin = history.inHand();
      const answer = await (slow ? levelSteps.commit().then(work) : history.queued(work));
      if (answer.step !== undefined) history.made(answer.step, origin);
      return answer;
    },
    noted: (step) => history.made(step, null),
    moves: (key) => levelSteps.moves({ track: null, field: "routing", key }, 0, history.inHand),
  };
  const pointer = (event: PointerEvent) => levelSteps.pointer(event.type === "pointerdown");

  /** A change from the strips: shown at once, sent to the engine as it comes. */
  function changeMix(track: number | null, change: MixChange): void {
    const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));
    const moves = (field: Level["field"], before: number) => levelSteps.moves({ track, field }, before, history.inHand);
    if (track === null) {
      if (change.master !== undefined) moves("master", app.state.mixer.master);
      if (change.master !== undefined) app.set("mixer", "master", clamp(change.master, MIN_DB, MAX_DB));
    } else {
      const current = app.state.mixer.tracks[track];
      if (!current) return;
      if (change.volume !== undefined) moves("volume", current.volume);
      if (change.pan !== undefined) moves("pan", current.pan);
      const next = { ...current };
      if (change.volume !== undefined) next.volume = clamp(change.volume, MIN_DB, MAX_DB);
      if (change.pan !== undefined) next.pan = clamp(change.pan, -1, 1);
      if (change.mute !== undefined) next.mute = change.mute;
      if (change.solo !== undefined) next.solo = change.solo;
      app.set("mixer", "tracks", track, next);
    }
    const sent = transport.setMixer(track, change).catch(() => undefined);
    sending.add(sent);
    void sent.then(() => sending.delete(sent));
  }

  /** Notices in this window when the pointer goes down and up: a fader held is still moving. */
  function watchPointer(win: Window): void {
    for (const type of ["pointerdown", "pointerup", "pointercancel"] as const) win.addEventListener(type, pointer, true);
  }
  watchPointer(window);

  /** Loads the mixer of the open song (it starts from the file, or what was saved for it). */
  async function refreshMixer(): Promise<void> {
    try {
      app.set("mixer", reconcile(await transport.mixer()));
      // The metronome's level is the user's, not the song's: it goes to every song.
      void transport.setMixer(null, { metronome: metronomeDb }).catch(() => undefined);
    } catch {
      // Without a mixer the strips stay at their defaults.
    }
  }

  let metronomeDb = settingValue<number>("metronomeVolume");

  onSetting<number>("metronomeVolume", (db) => {
    metronomeDb = db;
    void transport.setMixer(null, { metronome: db }).catch(() => undefined);
  });

  /** Loads the song's inserts; says which saved plugins are no longer installed. */
  async function refreshInserts(): Promise<void> {
    await inserts.refresh();
    const missing = inserts.state().missing;
    if (missing.length > 0) showMessage(m.insertsMissing({ names: missing.join(", ") }), { kind: "warn", sticky: true });
  }

  return { recorder, commitLevels: levelSteps.commit, watchPointer, changeMix, refreshMixer, refreshInserts };
}
