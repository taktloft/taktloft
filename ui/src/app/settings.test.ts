// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { afterEach, describe, expect, it, vi } from "vitest";
import { m } from "../i18n";
import { shortcutCommands } from "../shortcuts";
import metadata from "./settings.json";
import { lastCountIn, searchSettings, SETTING_GROUPS, SETTINGS, setSetting, showGroupWhen } from "./settings";
import { CURSOR_FIELDS, SELECTION_FIELDS } from "./statusbar";

describe("settings.json", () => {
  it("names messages, topics, groups and commands that exist", () => {
    const texts = [
      ...metadata.topics.map((t) => t.title),
      ...metadata.groups.map((g) => g.title),
      ...metadata.settings.flatMap((s) => [s.label, (s as { hint?: string }).hint, (s as { shown?: string }).shown].filter((t) => t !== undefined)),
    ];
    expect(texts.filter((key) => typeof (m as unknown as Record<string, unknown>)[key] !== "function")).toEqual([]);
    const topics = metadata.topics.map((t) => t.id);
    expect(metadata.groups.filter((g) => !topics.includes(g.topic))).toEqual([]);
    const groups = metadata.groups.map((g) => g.id);
    expect(metadata.settings.filter((s) => !groups.includes(s.group))).toEqual([]);
    const commands = shortcutCommands().map((c) => c.id);
    expect(metadata.settings.filter((s) => "key" in s && !commands.includes((s as { key: string }).key))).toEqual([]);
    expect(new Set(metadata.settings.map((s) => s.id)).size).toBe(metadata.settings.length);
  });

  it("gives every setting the default it starts with", () => {
    for (const s of SETTINGS) expect([s.id, s.load()]).toEqual([s.id, s.default]);
  });

  it("has a setting for every field of the status bar", () => {
    const ids = SETTINGS.map((s) => s.id);
    expect([...CURSOR_FIELDS, ...SELECTION_FIELDS].filter((f) => !ids.includes(f.setting))).toEqual([]);
  });
});

describe("searchSettings", () => {
  const ids = (query: string) => [...searchSettings(query)].map(([group, found]) => [group, found === "all" ? "all" : found.map((s) => s.id)]);

  it("finds settings by every word of their names and hints", () => {
    expect(ids("large numbers")).toEqual([["countIn", ["countdown"]]]);
    expect(ids("ACCENT")).toEqual([["interface", ["accent"]]]);
    expect(ids("nothing like it")).toEqual([]);
    expect(ids("  ")).toEqual([]);
  });

  it("shows all of a group found by its name or its topic", () => {
    expect(ids("metronome")).toEqual([["metronome", "all"]]);
    expect(ids("playback").filter(([, found]) => found === "all")).toEqual([["editing", "all"], ["metronome", "all"], ["countIn", "all"], ["speed", "all"]]);
  });

  it("leaves out what the host doesn't have", () => {
    expect(ids("pre-releases")).toEqual([["updates", ["prereleases"]]]);
    showGroupWhen("updates", () => false);
    expect(ids("pre-releases")).toEqual([]);
    showGroupWhen("updates", () => true);
    expect(SETTING_GROUPS.map((g) => g.id)).toContain("updates");
  });
});

describe("the count-in's button (#826)", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("switches on again with the bars it had", () => {
    const kept = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => void kept.set(key, value),
      removeItem: (key: string) => void kept.delete(key),
    });
    expect(lastCountIn()).toBe(1);
    setSetting("countIn", 3);
    setSetting("countIn", 0);
    expect(lastCountIn()).toBe(3);
    setSetting("countIn", 0);
    expect(lastCountIn()).toBe(3);
    kept.set("countInBars", "0");
    expect(lastCountIn()).toBe(1);
  });
});
