// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The names of what a bar can have: keys, clefs, navigation marks, jumps and feels.

import type { ClefJson, ClefName, JumpName, KeyJson, TargetName, TripletFeel } from "../../bridge/api";
import { m } from "../../i18n";

const MAJOR = ["C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯"];
const MINOR = ["A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯", "G♯", "D♯", "A♯"];

/** "E minor". */
export const keyName = ({ accidentals, minor }: KeyJson): string => {
  const at = Math.max(-7, Math.min(7, accidentals)) + 7;
  return minor ? m.keyMinor({ note: MINOR[at] ?? "" }) : m.keyMajor({ note: MAJOR[at] ?? "" });
};

/** Every key signature, from seven flats to seven sharps, with its major or minor key. */
export const keyOptions = (minor: boolean): Array<[string, string]> =>
  MAJOR.map((_, k): [string, string] => {
    const n = k - 7;
    return [String(n), `${keyName({ accidentals: n, minor })} (${n > 0 ? `${n}♯` : n < 0 ? `${-n}♭` : "0"})`];
  });

/** The clefs offered (#177); a bar with another one (say, an alto clef with an 8 below) shows that
 *  one too. */
const CLEFS: ClefJson[] = [
  ...[0, -1, 1, -2, 2].map((octaves): ClefJson => ({ name: "treble", octaves })),
  ...[0, -1, 1, -2, 2].map((octaves): ClefJson => ({ name: "bass", octaves })),
  { name: "alto", octaves: 0 },
  { name: "tenor", octaves: 0 },
];

export const clefKey = (clef: ClefJson): string => `${clef.name} ${clef.octaves}`;

export const clefOptions = (now: ClefJson): ClefJson[] => (CLEFS.some((c) => clefKey(c) === clefKey(now)) ? CLEFS : [now, ...CLEFS]);

export const clefLabel = ({ name, octaves }: ClefJson): string => {
  const names: Record<ClefName, () => string> = {
    treble: m.clefTreble,
    bass: m.clefBass,
    alto: m.clefAlto,
    tenor: m.clefTenor,
    neutral: m.clefNeutral,
  };
  const clef = names[name]();
  // Beyond two octaves the 15 is still what is drawn.
  const sign = Math.abs(octaves) === 1 ? 8 : 15;
  if (octaves === 0) return clef;
  return octaves < 0 ? m.clefSignBelow({ clef, sign }) : m.clefSignAbove({ clef, sign });
};

export const targetLabel = (t: TargetName): string =>
  ({
    segno: m.markSegno(),
    segnoSegno: m.markSegnoSegno(),
    coda: m.markCoda(),
    doubleCoda: m.markDoubleCoda(),
    fine: m.markFine(),
  })[t];

export const jumpLabel = (j: JumpName): string =>
  ({
    daCapo: m.jumpDaCapo(),
    daCapoAlFine: m.jumpDaCapoAlFine(),
    daCapoAlCoda: m.jumpDaCapoAlCoda(),
    daCapoAlDoubleCoda: m.jumpDaCapoAlDoubleCoda(),
    dalSegno: m.jumpDalSegno(),
    dalSegnoAlFine: m.jumpDalSegnoAlFine(),
    dalSegnoAlCoda: m.jumpDalSegnoAlCoda(),
    dalSegnoAlDoubleCoda: m.jumpDalSegnoAlDoubleCoda(),
    dalSegnoSegno: m.jumpDalSegnoSegno(),
    dalSegnoSegnoAlFine: m.jumpDalSegnoSegnoAlFine(),
    dalSegnoSegnoAlCoda: m.jumpDalSegnoSegnoAlCoda(),
    dalSegnoSegnoAlDoubleCoda: m.jumpDalSegnoSegnoAlDoubleCoda(),
    daCoda: m.jumpDaCoda(),
    daDoubleCoda: m.jumpDaDoubleCoda(),
  })[j];

export const feelLabel = (f: TripletFeel): string =>
  ({
    none: m.inspectorNone(),
    triplet8th: m.inspectorFeelTriplet8th(),
    triplet16th: m.inspectorFeelTriplet16th(),
    dotted8th: m.inspectorFeelDotted8th(),
    dotted16th: m.inspectorFeelDotted16th(),
    scottish8th: m.inspectorFeelScottish8th(),
    scottish16th: m.inspectorFeelScottish16th(),
  })[f];

export const FEELS: TripletFeel[] = ["none", "triplet8th", "triplet16th", "dotted8th", "dotted16th", "scottish8th", "scottish16th"];
