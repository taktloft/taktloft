// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";
import type { StatusInfo } from "../bridge/api";
import keymap from "../keymap.json";
import { FOCUS, HOVER, scoreContext, type TipContext, tipKey, tipParts, tipText } from "./statustips";

const keys: Record<string, string> = { digits: "0 … 9", rest: "R", extendRight: "Shift+→", copy: "Ctrl+C", deleteNote: "Del", loop: "L" };
const key = (id: string) => keys[id] ?? "";
const plain = (text: string) => tipParts(text).map((p) => p.text).join("");

describe("the tips", () => {
  it("name the keys as the user has them", () => {
    expect(plain(tipText("fretted", key))).toBe("0 … 9 type a fret · R rest · drag or Shift+→ to select · double-click a beat to select its bar");
    expect(tipParts(tipText("fretted", key)).filter((p) => p.key).map((p) => p.text)).toEqual(["0 … 9", "R", "Shift+→"]);
  });

  it("leave out a tip whose key was removed", () => {
    expect(plain(tipText("selection", (id) => (id === "copy" ? "" : key(id))))).toBe("Del delete the notes · L loop it · drag an edge to resize");
  });

  it("name every arrow of a command, else its first key", () => {
    expect(tipKey(["↑", "↓"])).toBe("↑ ↓");
    expect(tipKey(["↑", "↓", "Home", "End"])).toBe("↑ ↓");
    expect(tipKey(["Delete", "Backspace"])).toBe("Delete");
    expect(tipKey([])).toBe("");
  });

  it("follow the selection, the end of a bar and the kind of track", () => {
    const info = (over: Partial<StatusInfo>) => ({ track: { index: 0, name: "", kind: "drums" }, cursor: null, selection: null, ...over }) as StatusInfo;
    expect(scoreContext(null)).toBe("fretted");
    expect(scoreContext(info({}))).toBe("drums");
    const atEnd = { beat: null } as StatusInfo["cursor"];
    expect(scoreContext(info({ cursor: atEnd }))).toBe("endSlotDrums");
    expect(scoreContext(info({ cursor: atEnd, track: { index: 0, name: "", kind: "fretted" } }))).toBe("endSlot");
    const onGrace = { beat: 1, grace: "before" } as StatusInfo["cursor"];
    expect(scoreContext(info({ cursor: onGrace }))).toBe("graceDrums");
    expect(scoreContext(info({ cursor: onGrace, track: { index: 0, name: "", kind: "fretted" } }))).toBe("grace");
    expect(scoreContext(info({ cursor: onGrace, track: { index: 0, name: "", kind: "pitched" } }))).toBe("gracePitched");
    expect(scoreContext(info({ selection: {} as StatusInfo["selection"] }))).toBe("selection");
  });

  it("name only commands that exist, four at most, and say something everywhere", () => {
    const commands = new Set(keymap.commands.map((c) => c.id));
    const score: TipContext[] = ["fretted", "drums", "pitched", "grace", "graceDrums", "gracePitched", "endSlot", "endSlotDrums", "endSlotPitched", "selection"];
    for (const context of [...score, ...HOVER.map((h) => h[1]), ...FOCUS.map((f) => f[1])]) {
      const asked: string[] = [];
      const text = tipText(context, (id) => {
        asked.push(id);
        return id;
      });
      if (context === "field") expect(text).toBe("");
      else expect(text, context).not.toBe("");
      expect(text.split(" · ").length, context).toBeLessThanOrEqual(4);
      expect(asked.filter((id) => !commands.has(id)), context).toEqual([]);
    }
  });
});
