// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The bar's signs as tiles (#205): repeats, endings and simile signs, and the marks and jumps. As
// in edit-tiles.tsx, the most used first and the rare ones behind the group's ▾.

import type { BarJson, PartialBarJson, Inspection, JumpName, SimileName, TargetName } from "../../bridge/api";
import { JUMP_NAMES } from "../../bridge/api";
import { m } from "../../i18n";
import type { Item } from "../edit-tiles";
import type { SignName } from "../signs";
import { jumpLabel, targetLabel } from "./bar-names";

/** A property of the bar that is there or not. */
const barItem = (label: () => string, face: Pick<Item, "sign" | "text" | "name">, has: (bar: BarJson) => boolean, change: (on: boolean, bar: BarJson) => PartialBarJson): Item => ({
  label,
  ...face,
  run: () => undefined,
  state: (d: Inspection) => (d.bar ? has(d.bar) : undefined),
  set: (on, d) => (d.bar ? { bar: change(on, d.bar) } : {}),
});

const ending = (pass: number): Item =>
  barItem(
    () => m.inspectorEndingPass({ pass }),
    { text: () => `${pass}.` },
    (bar) => (bar.alternateEndings & (1 << (pass - 1))) !== 0,
    (_, bar) => ({ alternateEndings: bar.alternateEndings ^ (1 << (pass - 1)) }),
  );

/** The simile signs (#179). */
const simile = (kind: SimileName, label: () => string, sign: SignName, name: () => string): Item =>
  barItem(label, { sign, name }, (bar) => bar.simile === kind, (on) => ({ simile: on ? kind : null }));

export const repeats: Item[] = [
  barItem(() => m.inspectorRepeatStart(), { sign: "repeatStart" }, (bar) => bar.repeatStart, (repeatStart) => ({ repeatStart })),
  barItem(() => m.inspectorRepeatEnd(), { sign: "repeatEnd" }, (bar) => bar.repeatEnd !== null, (on) => ({ repeatEnd: on ? 2 : null })),
  ...[1, 2, 3].map(ending),
  simile("single", () => m.barSimileSingle(), "simile", () => m.signSimile()),
  simile("double", () => m.barSimileDouble(), "doubleSimile", () => m.signDoubleSimile()),
];

export const moreRepeats: Item[] = [4, 5, 6, 7, 8].map(ending);

const target = (kind: TargetName, sign: SignName): Item =>
  barItem(
    () => targetLabel(kind),
    { sign },
    (bar) => bar.targets.includes(kind),
    (on, bar) => ({ targets: on ? [...bar.targets, kind] : bar.targets.filter((t) => t !== kind) }),
  );

/** A bar has one jump here; others that an imported bar may have stay. */
const jump = (kind: JumpName, sign: SignName): Item =>
  barItem(
    () => jumpLabel(kind),
    { sign },
    (bar) => bar.jumps.includes(kind),
    (on, bar) => ({ jumps: on ? [kind, ...bar.jumps.slice(1).filter((j) => j !== kind)] : bar.jumps.filter((j) => j !== kind) }),
  );

export const signs: Item[] = [
  barItem(() => m.inspectorDoubleBar(), { sign: "doubleBar" }, (bar) => bar.doubleBar, (doubleBar) => ({ doubleBar })),
  target("segno", "segno"),
  target("coda", "coda"),
  jump("dalSegno", "dalSegno"),
  jump("daCapo", "daCapo"),
  target("fine", "fine"),
];

const jumpSign = (kind: JumpName): SignName =>
  kind.startsWith("dalSegnoSegno") ? "dalSegnoSegno" : kind.startsWith("dalSegno") ? "dalSegno" : kind.startsWith("daCapo") ? "daCapo" : "toCoda";

/** Going to the coda first: D.S. al Coda needs it. */
const LONGER: JumpName[] = ["daCoda", "dalSegnoAlCoda", "dalSegnoAlFine", "daCapoAlCoda", "daCapoAlFine"];

export const moreSigns: Item[] = [
  ...LONGER.map((kind) => jump(kind, jumpSign(kind))),
  target("segnoSegno", "segnoSegno"),
  target("doubleCoda", "doubleCoda"),
  ...JUMP_NAMES.filter((kind) => !LONGER.includes(kind) && kind !== "dalSegno" && kind !== "daCapo").map((kind) => jump(kind, jumpSign(kind))),
];
