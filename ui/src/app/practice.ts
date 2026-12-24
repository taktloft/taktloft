// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The numbers of practising: the speed in percent or BPM (#199) and the speed trainer (#198),
// as Taktloft remembers them with a song, and what the practice menu computes from them.

/** The speeds there are, in percent (`player::SPEEDS`). */
export const SLOWEST = 10;
export const FASTEST = 300;
/** How much the − and + buttons and keys change, in percent or BPM. */
const NUDGE = 5;

/** The key of what is remembered with a song. */
export const PRACTICE_KEY = "practice";

/** The speed the user chose: a share of the written tempo, or the tempo where playing starts. */
export interface Speed {
  unit: "percent" | "bpm";
  value: number;
}

/** The speed trainer; the speeds are in percent. */
export interface Trainer {
  on: boolean;
  from: number;
  to: number;
  step: number;
  /** How often the loop plays at each speed. */
  repeats: number;
}

export const FIRST_TRAINER: Trainer = { on: false, from: 60, to: 100, step: 5, repeats: 2 };

/** What a song remembers; null: the user never changed it for this song. */
export interface SongPractice {
  speed: Speed | null;
  trainer: Trainer | null;
}

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));
export const clampPercent = (percent: number) => clamp(percent, SLOWEST, FASTEST);

/** The limits of the trainer's numbers. */
export const TRAINER_LIMITS = {
  from: [SLOWEST, FASTEST],
  to: [SLOWEST, FASTEST],
  step: [1, 100],
  repeats: [1, 99],
} as const;

/** What `data` remembers; anything another version may have written is left out or put in range. */
export function songPractice(data: Readonly<Record<string, unknown>>): SongPractice {
  const kept = (data[PRACTICE_KEY] ?? {}) as { speed?: unknown; trainer?: unknown };
  return { speed: asSpeed(kept.speed), trainer: asTrainer(kept.trainer) };
}

function asSpeed(kept: unknown): Speed | null {
  if (typeof kept !== "object" || kept === null) return null;
  const { unit, value } = kept as Record<string, unknown>;
  if (typeof value !== "number" || !Number.isFinite(value) || value <= 0) return null;
  if (unit === "bpm") return { unit, value };
  return unit === "percent" ? { unit, value: clampPercent(value) } : null;
}

function asTrainer(kept: unknown): Trainer | null {
  if (typeof kept !== "object" || kept === null) return null;
  const given = kept as Record<string, unknown>;
  const number = (key: keyof typeof TRAINER_LIMITS) => {
    const value = given[key];
    const [low, high] = TRAINER_LIMITS[key];
    return typeof value === "number" && Number.isFinite(value) ? clamp(Math.round(value), low, high) : FIRST_TRAINER[key];
  };
  return { on: given.on === true, from: number("from"), to: number("to"), step: number("step"), repeats: number("repeats") };
}

/** The speed in percent. `songBpm`: the written tempo where playing starts, if known. */
export function percentOf(speed: Speed, songBpm: number | null): number {
  if (speed.unit === "percent") return clampPercent(speed.value);
  return songBpm ? clampPercent((speed.value / songBpm) * 100) : 100;
}

/** The slowest and fastest value of a speed in its unit. */
export function speedRange(unit: Speed["unit"], songBpm: number | null): [number, number] {
  if (unit === "percent" || !songBpm) return [SLOWEST, FASTEST];
  return [Math.ceil((songBpm * SLOWEST) / 100), Math.floor((songBpm * FASTEST) / 100)];
}

/** The same speed in another unit, as a whole number; without a tempo there is only percent. */
export function inUnit(speed: Speed, unit: Speed["unit"], songBpm: number | null): Speed {
  if (unit === speed.unit || (unit === "bpm" && !songBpm)) return speed;
  const percent = percentOf(speed, songBpm);
  return { unit, value: Math.round(unit === "percent" ? percent : (percent / 100) * songBpm!) };
}

/** One step slower (-1) or faster (1): to the next multiple of 5. */
export function nudged(speed: Speed, direction: -1 | 1, songBpm: number | null): Speed {
  const steps = speed.value / NUDGE;
  const next = direction > 0 ? Math.floor(steps + 1e-6) + 1 : Math.ceil(steps - 1e-6) - 1;
  const [low, high] = speedRange(speed.unit, songBpm);
  return { ...speed, value: clamp(next * NUDGE, low, high) };
}

/** The trainer's speeds in percent, first to last (`player::Trainer::speed`). */
export function trainerSpeeds({ from, to, step }: Trainer): number[] {
  const steps = Math.ceil(Math.abs(to - from) / step) + 1;
  return Array.from({ length: steps }, (_, k) => (k === steps - 1 ? to : from + Math.sign(to - from) * k * step));
}

/** How often the trainer plays the passage until its last speed is done, and how many seconds
 *  that takes if one pass lasts `seconds` at 100 %. */
export function trainerLength(trainer: Trainer, seconds: number): { times: number; seconds: number } {
  const speeds = trainerSpeeds(trainer);
  return {
    times: speeds.length * trainer.repeats,
    seconds: speeds.reduce((sum, percent) => sum + (seconds * trainer.repeats * 100) / percent, 0),
  };
}

/** A length of time for "about …": seconds in tens below a minute and a quarter, else minutes in
 *  halves, whole ones from ten. */
export function aboutTime(seconds: number): { seconds: number } | { minutes: number } {
  if (seconds < 75) return { seconds: Math.max(10, Math.round(seconds / 10) * 10) };
  const minutes = seconds / 60;
  return { minutes: minutes < 10 ? Math.round(minutes * 2) / 2 : Math.round(minutes) };
}

/** Which of `count` stairs get their speed written below, so that at most `room` do: always the
 *  first and the last. */
export function labelled(index: number, count: number, room: number): boolean {
  if (index === 0 || index === count - 1) return true;
  const every = Math.ceil((count - 1) / Math.max(1, room - 1));
  return index % every === 0 && count - 1 - index >= every;
}
