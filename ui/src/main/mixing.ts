// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer, the metronome's volume and the plugin inserts of the song in front.

import { reconcile } from "solid-js/store";
import { onSetting, settingValue } from "../app/settings";
import type { AppStore } from "../app/store";
import type { MixChange, Transport } from "../bridge/transport";
import { m } from "../i18n";
import type { createInsertsController } from "../inserts";
import type { ShowMessage } from "../messagestackview";

export function installMixing(
  transport: Transport,
  app: AppStore,
  inserts: ReturnType<typeof createInsertsController>,
  showMessage: ShowMessage,
) {
  /** The mixer's limits, as in `player::mix` (decibels). */
  const MIN_DB = -60;
  const MAX_DB = 6;

  /** A change from the strips: shown at once, sent to the engine as it comes. */
  function changeMix(track: number | null, change: MixChange): void {
    const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));
    if (track === null) {
      if (change.master !== undefined) app.set("mixer", "master", clamp(change.master, MIN_DB, MAX_DB));
    } else {
      const current = app.state.mixer.tracks[track];
      if (!current) return;
      const next = { ...current };
      if (change.volume !== undefined) next.volume = clamp(change.volume, MIN_DB, MAX_DB);
      if (change.pan !== undefined) next.pan = clamp(change.pan, -1, 1);
      if (change.mute !== undefined) next.mute = change.mute;
      if (change.solo !== undefined) next.solo = change.solo;
      app.set("mixer", "tracks", track, next);
    }
    void transport.setMixer(track, change).catch(() => undefined);
  }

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

  return { changeMix, refreshMixer, refreshInserts };
}
