// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import { syncDrumBuses } from "./drumbuses";
import { BUS, DRUM_PAIR, type Routes } from "./routes";

const row = (label: string, key: number) => ({ label, pair: DRUM_PAIR + key });
const KICK = row("Kick", 36);
const SNARE = row("Snare", 38);
const COWBELL = row("Cowbell", 56);
const none = new Set<number>();
const empty = (): Routes => ({ buses: [], sends: [] });
const names = (r: Routes) => r.buses.map((b) => b.name);
const named = (r: Routes, name: string) => {
  const bus = r.buses.find((b) => b.name === name);
  if (!bus) throw new Error(name);
  return bus;
};

describe("syncDrumBuses", () => {
  it("gives every lane a strip that goes into the kit's track", () => {
    const r = empty();
    syncDrumBuses(r, 3, [SNARE, KICK], none);
    expect(names(r)).toEqual(["Snare", "Kick"]);
    expect(r.buses.map((b) => b.port)).toEqual([SNARE, KICK].map((l) => ({ track: 3, ...l })));
    expect(r.sends).toEqual(r.buses.map((b) => ({ from: b.id, to: 3, key: null, db: 0, group: true })));
    const before = structuredClone(r);
    syncDrumBuses(r, 3, [SNARE, KICK], none);
    expect(r).toEqual(before);
  });

  it("takes the strip of a deleted lane away, with what belongs to it", () => {
    const r = empty();
    syncDrumBuses(r, 3, [SNARE, COWBELL, KICK], none);
    const { id } = named(r, "Cowbell");
    r.styles = [{ id, color: "#123456" }];
    r.inputs = [{ id, db: 3, invert: false }];
    syncDrumBuses(r, 3, [SNARE, KICK], none);
    expect(names(r)).toEqual(["Snare", "Kick"]);
    expect(r.sends.length).toBe(2);
    expect(r.styles).toEqual([]);
    expect(r.inputs).toEqual([]);
  });

  it("keeps settings for a lane that comes back, but no solo that nobody sees", () => {
    const r = empty();
    syncDrumBuses(r, 3, [SNARE, COWBELL], none);
    Object.assign(named(r, "Cowbell"), { db: -6, solo: true });
    syncDrumBuses(r, 3, [SNARE], none);
    expect(named(r, "Cowbell")).toMatchObject({ db: -6, solo: false });
    const withInsert = empty();
    syncDrumBuses(withInsert, 3, [COWBELL], none);
    syncDrumBuses(withInsert, 3, [SNARE], new Set([named(withInsert, "Cowbell").id]));
    expect(names(withInsert)).toEqual(["Cowbell", "Snare"]);
  });

  it("follows a lane's new name, unless the user named the strip", () => {
    const r = empty();
    syncDrumBuses(r, 3, [SNARE, KICK], none);
    named(r, "Kick").name = "Boom";
    syncDrumBuses(r, 3, [row("Snare 2", 38), row("Bass drum", 36)], none);
    expect(names(r)).toEqual(["Snare 2", "Boom"]);
  });

  it("leaves other tracks, buses and plugin outputs alone, and takes over old drum faders", () => {
    const r = empty();
    syncDrumBuses(r, 5, [KICK], none);
    r.buses.push({ id: BUS, name: "Bus 1", db: 0, pan: 0, mute: false });
    const out = { track: 3, pair: 0, label: "Out 2" };
    r.buses.push({ id: BUS + 40, name: "Out 2", db: 0, pan: 0, mute: false, port: out });
    r.drums = [{ track: 3, key: 38, db: -9, mute: true, solo: false }];
    syncDrumBuses(r, 3, [SNARE], none);
    expect(names(r)).toEqual(["Kick", "Bus 1", "Out 2", "Snare"]);
    expect(named(r, "Snare")).toMatchObject({ db: -9, mute: true });
    expect(r.drums[0]).toMatchObject({ db: 0, mute: false });
    expect(new Set(r.buses.map((b) => b.id)).size).toBe(4);
  });
});
