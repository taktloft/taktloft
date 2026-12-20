// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { createClosedSongs, reopenPath } from "./closed";

describe("createClosedSongs", () => {
  it("gives the songs back newest first, then nothing", () => {
    const closed = createClosedSongs();
    closed.remember("/a.tkl", 0);
    closed.remember("/b.tkl", 1);
    closed.remember("/c.tkl", 2);
    expect(closed.take()).toEqual({ path: "/c.tkl", index: 2 });
    expect(closed.take()).toEqual({ path: "/b.tkl", index: 1 });
    expect(closed.take()).toEqual({ path: "/a.tkl", index: 0 });
    expect(closed.take()).toBeUndefined();
  });

  it("forgets the oldest beyond the limit", () => {
    const closed = createClosedSongs(2);
    closed.remember("/a", 0);
    closed.remember("/b", 0);
    closed.remember("/c", 0);
    expect(closed.size).toBe(2);
    expect(closed.take()?.path).toBe("/c");
    expect(closed.take()?.path).toBe("/b");
    expect(closed.take()).toBeUndefined();
  });

  it("keeps a file once, at its latest close", () => {
    const closed = createClosedSongs();
    closed.remember("/a", 0);
    closed.remember("/b", 1);
    closed.remember("/a", 3);
    expect(closed.size).toBe(2);
    expect(closed.take()).toEqual({ path: "/a", index: 3 });
    expect(closed.take()?.path).toBe("/b");
  });
});

describe("reopenPath", () => {
  it("prefers the Taktloft file, then the import, else none", () => {
    expect(reopenPath({ file: "/a.tkl", imported: "/a.gp" })).toBe("/a.tkl");
    expect(reopenPath({ file: null, imported: "/a.gp" })).toBe("/a.gp");
    expect(reopenPath({ file: null, imported: null })).toBeNull();
  });
});
