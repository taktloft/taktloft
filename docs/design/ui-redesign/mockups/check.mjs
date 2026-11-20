// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Contrast report: the four presets and some awkward custom picks.
import { PRESETS, palette, checks, toOklch } from "./palette.js";
const cases = { ...PRESETS, yellowPick: toOklch("#ffe14d"), greyPick: toOklch("#808080"), cyanPick: toOklch("#00e5ff") };
for (const [name, p] of Object.entries(cases)) for (const mode of ["dark", "light"]) {
  const t = palette(p, mode);
  const bad = checks(t).filter(([, v, min]) => v < min).map(([n, v]) => `${n} ${v.toFixed(2)}`);
  console.log(name.padEnd(11), mode.padEnd(5), t.primary, t.primaryText, t.primarySoft, bad.length ? "FAIL " + bad.join(", ") : "all pass", "min", Math.min(...checks(t).map(c=>c[1]/c[2])).toFixed(2));
}
