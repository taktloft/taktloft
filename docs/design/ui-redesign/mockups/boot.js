// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Applies the palette from the query (?primary=blue|#rrggbb&mode=dark|light), points every
// <img data-score="strip|page|narrow"> at the matching render of the demo song, and marks
// the page ready for the screenshot script.
import { PRESETS, palette, apply, toOklch } from "./palette.js";

const q = new URLSearchParams(location.search);
const name = q.get("primary") ?? document.body.dataset.primary ?? "blue";
const mode = q.get("mode") ?? document.body.dataset.mode ?? "dark";
const primary = PRESETS[name] ?? toOklch(name);
const tokens = palette(primary, mode);
apply(tokens);
document.documentElement.dataset.mode = mode;
document.documentElement.style.colorScheme = mode;
window.tokens = tokens;

const scoreName = PRESETS[name] ? name : "blue";
const waits = [document.fonts.ready];
for (const img of document.querySelectorAll("img[data-score]")) {
  const scoreMode = img.dataset.scoreMode ?? mode;
  img.src = `score/${scoreName}-${scoreMode}-${img.dataset.score}.png`;
  waits.push(img.decode().catch(() => {}));
}
for (const el of document.querySelectorAll("[data-swatch]")) {
  const p = PRESETS[el.dataset.swatch];
  el.style.background = palette(p, mode).primary;
  if (el.dataset.swatch === name) el.classList.add("on");
}
Promise.all(waits).then(() => (document.body.dataset.ready = "1"));
