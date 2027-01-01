// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Tests of scripts/prose.mjs: node --test scripts/*.test.mjs

import assert from "node:assert/strict";
import test from "node:test";

import { blocks, check, plain, sentences } from "./prose.mjs";

const rules = (source, lang = "en") => check(source, lang).map((f) => f.rule.replace(/ of .*/, ""));
const long = (n) => `Word${" word".repeat(n - 1)}.`;

test("only prose counts: no front matter, code, tables or headings", () => {
  const page = `---\ntitle: ${long(40)}\n---\n\n## ${long(40)}\n\n| ${long(40)} |\n\n\`\`\`sh\n${long(40)}\n\`\`\`\n\nShort.\n`;
  assert.deepEqual(blocks(page).map((b) => [b.line, b.text]), [[13, "Short."]]);
});

test("a list item is its own block, with its wrapped lines", () => {
  const found = blocks("Intro:\n\n1. First\n   goes on.\n2. Second.\n");
  assert.deepEqual(found.map((b) => [b.item, plain(b.text)]), [[false, "Intro:"], [true, "First goes on."], [true, "Second."]]);
});

test("sentences end at a full stop, not at an abbreviation", () => {
  assert.equal(sentences("Use a key, e.g. Enter. Then stop.").length, 2);
  assert.equal(sentences("Nimm z. B. Enter. Dann halt an.").length, 2);
});

test("limits: the longest allowed passes, one more word fails", () => {
  assert.deepEqual(rules(long(25)), []);
  assert.deepEqual(rules(long(26)), ["sentence"]);
  assert.deepEqual(rules(long(20), "de"), []);
  assert.deepEqual(rules(long(21), "de"), ["sentence"]);
  assert.deepEqual(rules(Array(4).fill("One two.").join(" ")), []);
  assert.deepEqual(rules(Array(5).fill("One two.").join(" ")), ["paragraph"]);
  assert.deepEqual(rules(`- ${long(20)} ${long(20)}`), []);
  assert.deepEqual(rules(`- ${long(20)} ${long(21)}`), ["list item"]);
});

test("a link counts by its text", () => {
  assert.deepEqual(rules(`[Play a song](/getting-started/play/) ${long(20)}`), []);
});

test("words to avoid, per language", () => {
  assert.deepEqual(rules("Simply press it."), ["filler"]);
  assert.deepEqual(rules("Simply press it.", "de"), []);
  assert.deepEqual(rules("Das lässt sich ändern.", "de"), ["nicht aktiv"]);
  assert.deepEqual(rules("Dort können Sie wählen.", "de"), ["Sie"]);
  assert.deepEqual(rules("Sie klingen lauter.", "de"), []);
  assert.deepEqual(rules("See [more](/x/)."), ["link text"]);
  assert.deepEqual(rules("One; two."), ["semicolon"]);
});
