// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { MessageStack, readingMs, STACK_LIMIT } from "./messagestack";

function stack() {
  let changes = 0;
  const s = new MessageStack(() => (changes += 1));
  return { s, changes: () => changes, texts: () => s.messages.map((m) => m.text) };
}

describe("readingMs", () => {
  it("gives a short text 4 s and a long one 6 to 12 s by its length", () => {
    expect(readingMs("4 bars copied")).toBe(4000);
    expect(readingMs("x".repeat(40))).toBe(4000);
    expect(readingMs("x".repeat(41))).toBe(6000);
    expect(readingMs("x".repeat(71))).toBe(6170);
    expect(readingMs("x".repeat(400))).toBe(12000);
  });
});

describe("show", () => {
  it("puts the newest message on top and reports the change", () => {
    const { s, texts, changes } = stack();
    s.show("one");
    s.show("two");
    expect(texts()).toEqual(["two", "one"]);
    expect(changes()).toBe(2);
  });

  it("counts the same message up, moves it on top and restarts its timer", () => {
    const { s, texts } = stack();
    s.show("Select something first.");
    s.show("other");
    s.tick(3000);
    s.show("Select something first.");
    expect(texts()).toEqual(["Select something first.", "other"]);
    expect(s.messages[0]?.count).toBe(2);
    expect(s.messages[0]?.left).toBe(4000);
  });

  it("doesn't join messages of another kind or work in progress", () => {
    const { s } = stack();
    s.show("Saving", { busy: true });
    s.show("Saving", { busy: true });
    s.show("Same", { kind: "ok" });
    s.show("Same", { kind: "warn" });
    expect(s.messages).toHaveLength(STACK_LIMIT);
    expect(s.messages.every((m) => m.count === 1)).toBe(true);
  });

  it("keeps errors and messages with an action until they are closed", () => {
    const { s } = stack();
    s.show("Can't save", { kind: "error" });
    s.show("Missing", { kind: "warn", action: { label: "Download", run: () => undefined } });
    s.show("Plain");
    expect(s.messages.map((m) => m.sticky)).toEqual([false, true, true]);
    s.tick(60_000);
    expect(s.messages.map((m) => m.text)).toEqual(["Missing", "Can't save"]);
  });

  it("holds at most three: the oldest one that may go, goes", () => {
    const { s, texts } = stack();
    s.show("a");
    s.show("b");
    s.show("c");
    s.show("d");
    expect(texts()).toEqual(["d", "c", "b"]);
  });

  it("spares messages that stay or are being read when it makes room", () => {
    const { s, texts } = stack();
    s.show("error", { kind: "error" });
    s.show("b");
    s.show("c");
    s.show("d");
    expect(texts()).toEqual(["d", "c", "error"]);
    const c = s.messages[1];
    if (c) s.stop(c.id);
    s.show("e");
    expect(texts()).toEqual(["e", "c", "error"]);
  });

  it("drops the oldest when every one is held", () => {
    const { s, texts } = stack();
    s.show("e1", { kind: "error" });
    s.show("e2", { kind: "error" });
    s.show("e3", { kind: "error" });
    s.show("e4", { kind: "error" });
    expect(texts()).toEqual(["e4", "e3", "e2"]);
  });
});

describe("the timer", () => {
  it("runs out and the message goes", () => {
    const { s, texts } = stack();
    s.show("4 bars copied");
    s.tick(3900);
    expect(texts()).toEqual(["4 bars copied"]);
    expect(s.messages[0]?.left).toBe(100);
    s.tick(100);
    expect(texts()).toEqual([]);
  });

  it("waits while the pointer is on the message and goes on after", () => {
    const { s } = stack();
    const id = s.show("4 bars copied");
    s.hover(id, true);
    s.tick(10_000);
    expect(s.messages[0]?.left).toBe(4000);
    s.hover(id, false);
    s.tick(1000);
    expect(s.messages[0]?.left).toBe(3000);
  });

  it("is off for good once the user stopped it", () => {
    const { s } = stack();
    const id = s.show("4 bars copied");
    s.stop(id);
    s.hover(id, true);
    s.hover(id, false);
    s.tick(60_000);
    expect(s.messages).toHaveLength(1);
    expect(s.running(s.messages[0]!)).toBe(false);
  });

  it("doesn't run for work in progress, which starts when it is told how it ended", () => {
    const { s, texts } = stack();
    const id = s.show("Saving Demo…", { busy: true });
    s.tick(60_000);
    expect(texts()).toEqual(["Saving Demo…"]);
    s.update(id, "Saved Demo", { kind: "ok" });
    expect(s.messages).toHaveLength(1);
    expect(s.messages[0]).toMatchObject({ text: "Saved Demo", kind: "ok", busy: false, left: 4000 });
    s.tick(4000);
    expect(texts()).toEqual([]);
  });

  it("brings back a message the user closed while the work ran", () => {
    const { s, texts } = stack();
    const id = s.show("Saving Demo…", { busy: true });
    s.close(id);
    s.update(id, "Saved Demo", { kind: "ok" });
    expect(texts()).toEqual(["Saved Demo"]);
  });

  it("turns a running message into a sticky one for an error", () => {
    const { s } = stack();
    const id = s.show("Saving Demo…", { busy: true });
    s.update(id, "Can't save Demo", { kind: "error" });
    s.tick(60_000);
    expect(s.messages).toHaveLength(1);
  });
});

describe("a message that comes again after work in progress", () => {
  it("counts up with the equal message instead of standing twice", () => {
    const { s, texts } = stack();
    const first = s.show("Saving Demo…", { busy: true });
    s.update(first, "Saved Demo", { kind: "ok" });
    const second = s.show("Saving Demo…", { busy: true });
    s.update(second, "Saved Demo", { kind: "ok" });
    expect(texts()).toEqual(["Saved Demo"]);
    expect(s.messages[0]?.count).toBe(2);
  });

  it("does the same for an error that stays", () => {
    const { s, texts } = stack();
    for (let i = 0; i < 3; i++) s.update(s.show("Saving Demo…", { busy: true }), "Can't save Demo", { kind: "error" });
    expect(texts()).toEqual(["Can't save Demo"]);
    expect(s.messages[0]?.count).toBe(3);
  });
});

describe("pointing at a message while others come", () => {
  it("spares it when the stack is full", () => {
    const { s, texts } = stack();
    const a = s.show("a");
    s.show("b");
    s.show("c");
    s.hover(a, true);
    s.show("d");
    expect(texts()).toEqual(["d", "c", "a"]);
  });
});

describe("close and clear", () => {
  it("clear that keeps what stays closes the timed messages only", () => {
    const { s, texts } = stack();
    s.show("error", { kind: "error" });
    s.show("timed");
    const reading = s.show("read");
    s.stop(reading);
    s.show("busy", { busy: true });
    s.clear(true);
    expect(texts()).toEqual(["busy", "read", "error"]);
    s.clear();
    expect(texts()).toEqual([]);
  });

  it("close removes one message; an unknown one changes nothing", () => {
    const { s, texts, changes } = stack();
    const a = s.show("a");
    s.show("b");
    const before = changes();
    s.close(999);
    expect(changes()).toBe(before);
    s.close(a);
    expect(texts()).toEqual(["b"]);
  });

  it("clear removes all, once", () => {
    const { s, changes } = stack();
    s.show("a");
    s.show("b", { kind: "error" });
    s.clear();
    const after = changes();
    s.clear();
    expect(s.messages).toHaveLength(0);
    expect(changes()).toBe(after);
  });

  it("remembers that the text was copied", () => {
    const { s } = stack();
    const id = s.show("a");
    s.copied(id);
    expect(s.messages[0]?.copied).toBe(true);
  });
});
