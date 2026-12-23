// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { importMessage } from "./imported";

describe("importMessage", () => {
  it("says nothing when everything came over", () => {
    expect(importMessage({ left_out: [], guessed: [] }, "en")).toBeNull();
  });

  it("lists what is missing, then what was guessed", () => {
    const message = importMessage({ left_out: ["texts", "slurs", "wah"], guessed: ["drumSounds"] }, "en");
    expect(message).toBe(
      "Not in the song, because Taktloft can't take it over: texts above the bars, slurs, and wah marks. " +
        "Please check, because it had to be guessed: drum sounds.",
    );
  });

  it("has only the part it needs", () => {
    const message = importMessage({ left_out: [], guessed: ["rhythm", "tempo"] }, "en");
    expect(message).toBe("Please check, because it had to be guessed: rhythms and tempo changes.");
  });
});
