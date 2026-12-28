// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// One channel as the mixer shows it, whatever it is: a track, a bus, an FX channel, a drum or a
// separate output of an instrument, or the master. The strip and the column are drawn from this.

import { createMemo, createSignal, onCleanup } from "solid-js";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import type { IconName } from "../icon";
import { type InstrumentType, instrumentText, instrumentType } from "../tracks";
import type { Followed } from "../widgets/automated";
import { BUS, type Bus, DRUM_PAIR, MAIN } from "./routes";
import { routing } from "./routing";

export interface Channel {
  id: number;
  /** The inserts' owner: the track or bus, null for the master. */
  owner: number | null;
  readonly kind: "track" | "drums" | "bus" | "fx" | "drum" | "output" | "master";
  name: () => string;
  /** What it is, for the column's second line. */
  about: () => string;
  icon: () => { track: InstrumentType } | { icon: IconName };
  /** What the user set, in decibels, and what an automation lane makes of it (null without). */
  volume: () => number;
  shownVolume: () => number | null;
  setVolume: (db: number) => void;
  pan: () => number;
  shownPan: () => number | null;
  /** Absent on the master, which has no pan, mute and solo. */
  setPan?: (pan: number) => void;
  mute: () => boolean;
  setMute: (on: boolean) => void;
  /** Absent: the solo button sets the track's solo by itself. */
  setSolo?: (on: boolean) => void;
  peak: () => number | [number, number];
  rms: () => number | [number, number];
}

/** Left and right, or one level for a channel whose sound is mono. */
function levels(app: AppStore, id: number, pair: [number, number] = [0, 0]): number | [number, number] {
  return app.inserts.state().mono?.includes(id) ? Math.max(...pair) : pair;
}

function trackChannel(app: AppStore, followed: Followed, id: number): Channel {
  const c = routing();
  const info = () => app.state.song.tracks[id];
  const mix = () => app.state.mixer.tracks[id];
  const set = (change: Parameters<typeof app.actions.setMix>[1]) => app.actions.setMix(id, change);
  return {
    id,
    owner: id,
    get kind() {
      return c.drums(id) ? "drums" : "track";
    },
    name: () => info()?.name || m.trackUnnamed({ number: id + 1 }),
    about: () => {
      const track = info();
      return c.instrument(id)?.name ?? (track ? instrumentText(track) : "");
    },
    icon: () => {
      const track = info();
      return { track: track ? instrumentType(track) : "other" };
    },
    volume: () => mix()?.volume ?? 0,
    // Memos, so a value that does not change (most frames) updates nothing.
    shownVolume: createMemo(() => followed.volume(id, mix()?.volume ?? 0)),
    setVolume: (volume) => set({ volume }),
    pan: () => mix()?.pan ?? 0,
    shownPan: createMemo(() => followed.pan(id)),
    setPan: (pan) => set({ pan }),
    mute: () => mix()?.mute ?? false,
    setMute: (mute) => set({ mute }),
    peak: () => levels(app, id, app.state.meters?.tracks[id]),
    rms: () => levels(app, id, app.state.meters?.rms?.[id]),
  };
}

function masterChannel(app: AppStore, followed: Followed): Channel {
  return {
    id: MAIN,
    owner: null,
    kind: "master",
    name: () => m.mixMasterStrip(),
    about: () => m.mixMasterAbout(),
    icon: () => ({ icon: "volume-2" }),
    volume: () => app.state.mixer.master,
    shownVolume: createMemo(() => followed.volume(null, app.state.mixer.master)),
    setVolume: (master) => app.actions.setMix(null, { master }),
    pan: () => 0,
    shownPan: () => null,
    mute: () => false,
    setMute: () => undefined,
    peak: () => app.state.meters?.master ?? [0, 0],
    rms: () => app.state.meters?.master_rms ?? [0, 0],
  };
}

const GONE: Bus = { id: -1, name: "", db: 0, pan: 0, mute: false };

function busChannel(app: AppStore, followed: Followed, id: number): Channel {
  const c = routing();
  const bus = () => c.data().buses.find((b) => b.id === id) ?? GONE;
  // Shown at once, sent when the hand rests: a drag is one change of the song.
  const [draft, setDraft] = createSignal<{ db?: number; pan?: number }>({});
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));
  function update(patch: { db?: number; pan?: number }): void {
    const next = { ...draft(), ...patch };
    setDraft(next);
    clearTimeout(timer);
    timer = setTimeout(() => {
      void c.changeBus(id, next).then(() => {
        if (draft() === next) setDraft({});
      });
    }, 80);
  }
  const { port, fx } = bus();
  const kind = !port ? (fx ? "fx" : "bus") : port.pair >= DRUM_PAIR ? "drum" : "output";
  const volume = () => draft().db ?? bus().db;
  return {
    id,
    owner: id,
    kind,
    name: () => bus().name,
    about: () =>
      port
        ? m.mixOutputAbout({ output: bus().port?.label ?? "", track: c.name(port.track) })
        : fx
          ? m.mixFxAbout()
          : m.mixBusAbout(),
    icon: () => (port ? { track: kind === "drum" ? "drums" : "other" } : { icon: fx ? "audio-lines" : "bus" }),
    volume,
    shownVolume: createMemo(() =>
      kind === "drum" && port ? followed.volume(port.track, volume(), port.pair - DRUM_PAIR) : null,
    ),
    setVolume: (db) => update({ db }),
    pan: () => draft().pan ?? bus().pan,
    shownPan: createMemo(() => followed.busPan(id)),
    setPan: (pan) => update({ pan }),
    mute: () => bus().mute,
    setMute: (mute) => void c.changeBus(id, { mute }),
    setSolo: (solo) => void c.changeBus(id, { solo }),
    peak: () => levels(app, id, app.state.meters?.buses?.[id - BUS]),
    rms: () => levels(app, id, app.state.meters?.bus_rms?.[id - BUS]),
  };
}

export function createChannel(app: AppStore, followed: Followed, id: number): Channel {
  if (id === MAIN) return masterChannel(app, followed);
  return id < MAIN ? trackChannel(app, followed, id) : busChannel(app, followed, id);
}
