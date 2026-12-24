// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Which of the song's texts are offered while one is typed (#138).

import type { BeatText } from "./bridge/api";

/** How many are offered. */
export const MOST = 5;

/** The texts that hold what is typed, those that begin with it first; without anything typed the
 * most used. `texts` has the most used first. The typed text itself isn't one. */
export function matchingTexts(texts: readonly BeatText[], typed: string): BeatText[] {
  const wanted = typed.trim().toLowerCase();
  const found = texts.filter((t) => t.text !== typed.trim() && t.text.toLowerCase().includes(wanted));
  const begins = (t: BeatText) => t.text.toLowerCase().startsWith(wanted);
  return [...found.filter(begins), ...found.filter((t) => !begins(t))].slice(0, MOST);
}

/** `text` cut at the first place that holds what is typed: before it, it, after it. */
export function splitAtMatch(text: string, typed: string): [string, string, string] {
  const wanted = typed.trim();
  const at = wanted === "" ? -1 : text.toLowerCase().indexOf(wanted.toLowerCase());
  if (at < 0) return [text, "", ""];
  return [text.slice(0, at), text.slice(at, at + wanted.length), text.slice(at + wanted.length)];
}
