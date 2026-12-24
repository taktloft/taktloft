// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// How the song is practised: its speed (#199) and speed trainer (#198), remembered with the
// song, and with them what a play is told (the metronome and the count-in are settings, #201).
// The practice menu (practicemenu.tsx), the keys + and − and playback.ts share this.

import { batch, createSignal } from "solid-js";
import {
  FIRST_TRAINER,
  inUnit,
  nudged,
  percentOf,
  PRACTICE_KEY,
  type SongPractice,
  type Speed,
  songPractice,
  type Trainer,
} from "../app/practice";
import { onSetting, settingValue } from "../app/settings";
import type { PlaySettings, SessionState, Transport } from "../bridge/transport";
import type { AppStore } from "../app/store";

/** A song remembers its speed once it rests for a moment, not every place of the slider. */
const REMEMBER_MS = 400;
/** For this long after a step of the trainer was asked for, the next one counts from there. */
const AIM_MS = 600;

export interface Practice {
  /** The speed the user chose, and what it is in percent. */
  speed(): Speed;
  percent(): number;
  trainer(): Trainer;
  /** The written tempo where playing starts; null: not known. */
  songBpm(): number | null;
  setSongBpm(bpm: number | null): void;
  setSpeed(speed: Speed): void;
  setUnit(unit: Speed["unit"]): void;
  setTrainer(change: Partial<Trainer>): void;
  /** One step slower or faster: the speed, or while the trainer runs, its step. */
  nudge(direction: -1 | 1): void;
  /** What to play with. `keep`: the music that plays goes on where it is. */
  playSettings(keep: boolean): Omit<PlaySettings, "loop" | "keep">;
  /** Pause: the next play goes on with the trainer's step. */
  paused(): void;
  /** Stop, or another song: the trainer starts over. */
  startOver(): void;
  /** Remembers now what waits for it. */
  flush(): Promise<void>;
  /** The song that comes to the front. */
  adopt(state: SessionState | null): void;
}

/** `changed`: something that is heard changed. */
export function installPractice(transport: Transport, app: AppStore, changed: () => void): Practice {
  const [song, setSong] = createSignal<SongPractice>({ speed: null, trainer: null });
  const [bpm, setBpm] = createSignal<number | null>(null);
  const speed = (): Speed => song().speed ?? { unit: "percent", value: settingValue<number>("speed") };
  const trainer = (): Trainer => song().trainer ?? FIRST_TRAINER;

  let timer: ReturnType<typeof setTimeout> | undefined;
  function remember(change: Partial<SongPractice>): void {
    setSong((now) => ({ ...now, ...change }));
    clearTimeout(timer);
    timer = setTimeout(() => void flush(), REMEMBER_MS);
    changed();
  }
  async function flush(): Promise<void> {
    if (timer === undefined) return;
    clearTimeout(timer);
    timer = undefined;
    await transport.setSongData(PRACTICE_KEY, song()).catch(() => undefined); // Only for next time.
  }

  /** The trainer's step (from 0) that plays now. */
  const stepNow = (): number | null => {
    const status = app.state.playback.status;
    return status.state !== "stopped" && status.trainer ? status.trainer.step - 1 : null;
  };
  /** The step to go to: asked for with − or +, or where a pause was. */
  let aim: { step: number; until: number } | null = null;
  const aimed = () => (aim && performance.now() < aim.until ? aim.step : null);
  let asked: number | null = null;
  let resume: number | null = null;

  for (const id of ["metronome", "countIn", "silentCountIn", "speed"]) onSetting(id, () => changed());

  return {
    speed,
    percent: () => percentOf(speed(), bpm()),
    trainer,
    songBpm: bpm,
    setSongBpm(next) {
      // A speed in BPM stays the share of the tempo it was when the music started.
      if (!app.state.playback.playing) setBpm(next);
    },
    setSpeed: (next) => remember({ speed: next }),
    setUnit: (unit) => remember({ speed: inUnit(speed(), unit, bpm()) }),
    setTrainer(change) {
      asked = null;
      aim = null;
      resume = null;
      remember({ trainer: { ...trainer(), ...change } });
    },
    nudge(direction) {
      if (!trainer().on) {
        remember({ speed: nudged(speed(), direction, bpm()) });
        return;
      }
      const from = aimed() ?? stepNow();
      if (from === null) return;
      const status = app.state.playback.status;
      const steps = status.state === "stopped" ? 1 : (status.trainer?.steps ?? 1);
      const step = Math.max(0, Math.min(steps - 1, from + direction));
      aim = { step, until: performance.now() + AIM_MS };
      asked = step;
      changed();
    },
    playSettings(keep) {
      const { on, from, to, step, repeats } = trainer();
      // Music that goes on keeps its step by itself.
      const at = asked ?? (keep ? null : (stepNow() ?? resume));
      asked = null;
      return {
        speed: percentOf(speed(), bpm()) / 100,
        metronome: settingValue("metronome"),
        countIn: settingValue("countIn"),
        silentCountIn: settingValue("silentCountIn"),
        trainer: on ? { from: from / 100, to: to / 100, step: step / 100, repeats, at: at ?? undefined } : undefined,
      };
    },
    paused: () => (resume = aimed() ?? stepNow()),
    flush,
    startOver: () => (resume = asked = aim = null),
    adopt(state) {
      resume = asked = aim = null;
      batch(() => {
        setSong(songPractice(state?.data ?? {}));
        setBpm(null);
      });
    },
  };
}
