// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edit tiles (editor core): note values, dots, tuplets, rests and ties; voices and strums;
// dynamics; techniques (and more of them behind More); pitch; the beat, bar and clipboard
// actions. Each tile runs the command its keyboard shortcut runs (keymap.json), or an engine
// edit with arguments, or a change through the inspector API. Tiles that stand for something
// a note or beat has read it from the engine's inspection, so they show what the selection
// has (issue #106): pressed, or "mixed" when only some of it has it; a click on a mixed tile
// gives it to all, a second click takes it from all. The Edit panel's Note and Bar tabs
// (inspector/note-tab.tsx) and the focus layout's edit bar (focus.tsx) show them.

import { For, type JSX } from "solid-js";
import type { Changes, DurationJson, FermataName, GolpeName, Inspection, OctaveName, Tri, VibratoName } from "../bridge/api";
import type { EditorHandle } from "../editor";
import { editorApi } from "../editor-api";
import type { IconName } from "../icon";
import { m } from "../i18n";
import { useInspection } from "./edit-sections";
import { shortcutLabel } from "../shortcuts";
import { PaletteButton } from "./palette";

let editor: EditorHandle | null = null;
/** What the shell does for the tiles (main.ts): shows a refusal. */
let hooks: { message: (error: unknown) => void } = { message: () => undefined };

/** What a tile stands for in the inspection: true (all), false (none), "mixed", or undefined
 *  (nothing to show: no notes, or not a property). */
type State = (data: Inspection) => Tri<boolean> | undefined;

export interface Item {
  label: () => string;
  /** A music character (Bravura) or a short sign. */
  glyph?: string;
  /** A short word instead ("Let ring"). */
  text?: () => string;
  icon?: IconName;
  /** Columns the tile takes (default 1). */
  span?: number;
  /** The keymap command whose key the tooltip shows, when it is not `run`. */
  shortcut?: string;
  /** A keymap command id, an engine edit with arguments, or something of the shell's. */
  run: string | { code: string; a?: number; b?: number; c?: number } | (() => void);
  /** Whether the selection has it (highlighted). */
  state?: State;
  /** The change that gives it to the selection (true) or takes it away (false); with it a
   *  click on a mixed tile gives it to all. Without it the tile runs `run`. */
  set?: (on: boolean) => Changes;
}

/** Runs what a tile runs. */
export const runItem = (run: Item["run"]) => {
  if (typeof run === "function") return run();
  if (!editor) return;
  if (typeof run === "string") editor.run(run);
  else editor.edit(run.code, run);
};

function press(item: Item, data: Inspection | null): void {
  const state = data && item.state ? item.state(data) : undefined;
  if (item.set && state !== undefined) {
    editorApi()
      .set(item.set(state !== true))
      .catch((error: unknown) => hooks.message(error));
    return;
  }
  runItem(item.run);
}

/** A row of tiles. They read the shared inspection, so they show the selection's state. */
export function PaletteButtons(props: { items: Item[] }): JSX.Element {
  const data = useInspection();
  const state = (item: Item) => {
    const d = data();
    return d && item.state ? item.state(d) : undefined;
  };
  return (
    <For each={props.items}>
      {(item) => (
        <PaletteButton
          label={item.label}
          glyph={item.glyph}
          text={item.text}
          icon={item.icon}
          span={item.span}
          shortcut={shortcutLabel(item.shortcut ?? (typeof item.run === "string" ? item.run : ""))}
          pressed={item.state ? () => state(item) === true : undefined}
          mixed={() => state(item) === "mixed"}
          onPress={() => press(item, data())}
        />
      )}
    </For>
  );
}

// ---- What the selection has -------------------------------------------------------------

/** All, none or mixed of a Tri value, by a test. */
const tri = <T,>(value: Tri<T> | undefined, test: (v: T) => boolean): Tri<boolean> | undefined =>
  value === undefined ? undefined : value === "mixed" ? "mixed" : test(value);

const beats = (d: Inspection) => d.beats ?? undefined;
const notes = (d: Inspection) => d.notes ?? undefined;
/** All, none or some of the beats' durations pass a test (issue #315): a selection of quarters
 *  and eighths shows those two values as mixed and leaves the dots and tuplets off. */
const duration = (d: Inspection, test: (v: DurationJson) => boolean): Tri<boolean> | undefined => {
  const b = beats(d);
  if (!b) return undefined;
  const all = b.durations ?? (b.duration === "mixed" ? undefined : [b.duration]);
  if (!all) return "mixed";
  const hits = all.filter(test).length;
  return hits === 0 ? false : hits === all.length ? true : "mixed";
};

const NOTE_VALUES = ["whole", "half", "quarter", "eighth", "sixteenth", "thirtySecond", "sixtyFourth"] as const;

const value = (label: () => string, glyph: string, c: number): Item => ({
  label,
  glyph,
  run: { code: "SetNoteValue", c },
  state: (d) => duration(d, (v) => v.value === NOTE_VALUES[c - 2]),
});

/** A note effect that is on or off. */
const flag = (key: "palmMute" | "letRing" | "dead" | "ghost" | "hammerPull" | "tapped" | "tied" | "staccato" | "tenuto" | "bend"): Pick<Item, "state" | "set"> => ({
  state: (d) => tri(notes(d)?.[key], (v) => v === true),
  set: (on) => ({ noteEffects: { [key]: on } }),
});

/** A tuplet tile: a tuplet inside another one shows its own ratio. */
const tuplet = (label: () => string, a: number, b: number): Item => ({
  label,
  text: () => String(a),
  run: { code: "ToggleTuplet", a, b },
  state: (d) => duration(d, (v) => v.tuplet?.[0] === a && v.tuplet[1] === b),
});

/** Whether a beat's tuplet is one that has no tile: another ratio, or one inside another. */
export const otherTuplet = (d: Inspection): Tri<boolean> | undefined =>
  duration(d, (v) => v.outerTuplet !== null || (v.tuplet !== null && !["3:2", "5:4", "6:4", "7:4"].includes(v.tuplet.join(":"))));

/** Note values (one row), then dots and tuplets (one row, with the tile for any ratio). */
const durations: Item[] = [
  value(() => m.paletteValueWhole(), "", 2),
  value(() => m.paletteValueHalf(), "", 3),
  value(() => m.paletteValueQuarter(), "", 4),
  value(() => m.paletteValueEighth(), "", 5),
  value(() => m.paletteValueSixteenth(), "", 6),
  value(() => m.paletteValueThirtySecond(), "", 7),
  value(() => m.paletteValueSixtyFourth(), "", 8),
  { label: () => m.cmdDot(), text: () => "•", run: "dot", state: (d) => duration(d, (v) => v.dots === 1) },
  { label: () => m.paletteDoubleDot(), text: () => "••", run: { code: "ToggleDoubleDot" }, state: (d) => duration(d, (v) => v.dots === 2) },
  { ...tuplet(() => m.cmdTriplet(), 3, 2), run: "triplet" },
  tuplet(() => m.paletteQuintuplet(), 5, 4),
  tuplet(() => m.tupletSextuplet(), 6, 4),
  tuplet(() => m.paletteSeptuplet(), 7, 4),
];

const restAndTie: Item[] = [
  { label: () => m.cmdRest(), span: 2, glyph: "", run: "rest", state: (d) => tri(beats(d)?.rest, (v) => v) },
  { label: () => m.cmdTie(), span: 3, text: () => "⌒", run: "tie", state: (d) => tri(notes(d)?.tied, (v) => v) },
];

/** Slash noteheads instead of the notes (#176). */
const slash: Item[] = [
  {
    label: () => m.paletteSlash(),
    span: 2,
    glyph: "\uE101",
    run: () => undefined,
    state: (d) => tri(beats(d)?.slashed, (v) => v),
    set: (on) => ({ beatEffects: { slashed: on } }),
  },
];

/** Voices 1–4: the cursor's voice (from the editor, not the inspection). */
const voices: Item[] = [1, 2, 3, 4].map(
  (n): Item => ({
    label: () => ({ 1: m.cmdVoice1(), 2: m.cmdVoice2(), 3: m.cmdVoice3(), 4: m.cmdVoice4() })[n as 1 | 2 | 3 | 4],
    text: () => String(n),
    run: `voice${n}`,
    state: () => {
      const target = editorApi().target(true);
      return target && "cursor" in target ? target.cursor.voice === n - 1 : undefined;
    },
  }),
);

/** A stroke mark (issue #140): the inspection's name for it, set and taken away as one. */
const stroke = (name: string): Pick<Item, "state" | "set"> => ({
  state: (d) => tri(beats(d)?.stroke, (v) => v === name),
  set: (on) => ({ beatEffects: { stroke: on ? name : null } }),
});

/** Pick strokes (down-bow and up-bow signs), brushes (strums) and arpeggios, down and up. */
const strums: Item[] = [
  { label: () => m.cmdStrokeDown(), glyph: "\uE610", run: "strokeDown", ...stroke("down") },
  { label: () => m.cmdStrokeUp(), glyph: "\uE612", run: "strokeUp", ...stroke("up") },
  { label: () => m.paletteBrushDown(), text: () => m.paletteShortStrokeDown(), run: () => undefined, ...stroke("brushDown") },
  { label: () => m.paletteBrushUp(), text: () => m.paletteShortStrokeUp(), run: () => undefined, ...stroke("brushUp") },
  { label: () => m.paletteArpeggioDown(), text: () => m.paletteShortArpeggioDown(), run: () => undefined, ...stroke("arpeggioDown") },
  { label: () => m.paletteArpeggioUp(), text: () => m.paletteShortArpeggioUp(), run: () => undefined, ...stroke("arpeggioUp") },
];

/** Soft to loud, in two rows of four (then the hairpins). */
const DYNAMICS = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"] as const;
/** The dynamics' SMuFL characters (Bravura), in the order above. */
const DYNAMIC_GLYPHS = ["", "", "", "", "", "", "", ""];

/** A hairpin (issue #136) over the selected beats: it leads to the dynamic of the beat after
 *  them. */
const hairpin = (name: "crescendo" | "decrescendo", label: () => string, glyph: string): Item => ({
  label,
  glyph,
  span: 2,
  run: () => undefined,
  state: (d) => tri(beats(d)?.hairpin, (v) => v === name),
  set: (on) => ({ beatEffects: { hairpin: on ? name : null } }),
});

/** Fermatas (#175) are on the bar, where the beat starts, and all tracks wait there; so there is
 *  one state, not one per beat. */
const fermata = (name: FermataName, label: () => string, glyph: string, more?: Partial<Item>): Item => ({
  label,
  glyph,
  run: () => undefined,
  state: (d) => (beats(d) ? beats(d)?.fermata === name : undefined),
  set: (on) => ({ beatEffects: { fermata: on ? name : null } }),
  ...more,
});

const fermatas: Item[] = [
  fermata("medium", () => m.cmdFermata(), "\uE4C0", { span: 2, shortcut: "fermata" }),
  fermata("short", () => m.paletteFermataShort(), "\uE4C4"),
  fermata("long", () => m.paletteFermataLong(), "\uE4C6"),
];

/** The octave signs (#178) over the selected beats. The notes stay: they are written further down
 *  (or up). */
const octave = (name: OctaveName, label: () => string, glyph: string): Item => ({
  label,
  glyph,
  run: () => undefined,
  state: (d) => tri(beats(d)?.octave, (v) => v === name),
  set: (on) => ({ beatEffects: { octave: on ? name : null } }),
});

const octaves: Item[] = [
  octave("8va", () => m.paletteOctaveUp(), "\uE511"),
  octave("8vb", () => m.paletteOctaveDown(), "\uE51C"),
  octave("15ma", () => m.paletteTwoOctavesUp(), "\uE515"),
  octave("15mb", () => m.paletteTwoOctavesDown(), "\uE51D"),
];

const dynamics: Item[] = [
  ...DYNAMICS.map(
    (name, a): Item => ({
      label: () => m.paletteDynamic({ name }),
      glyph: DYNAMIC_GLYPHS[a],
      run: { code: "SetDynamic", a },
      state: (d) => tri(beats(d)?.dynamic, (v) => v === name),
    }),
  ),
  hairpin("crescendo", () => m.paletteCrescendo(), "\uE53E"),
  hairpin("decrescendo", () => m.paletteDecrescendo(), "\uE53F"),
  ...fermatas,
  ...octaves,
];

const fx = (id: string, label: () => string, text: () => string, more?: Partial<Item>): Item => ({
  label,
  text,
  run: id,
  ...more,
});

/** Techniques, by how often a guitarist reaches for them; short words, the full name in the
 *  tooltip. */
const effects: Item[] = [
  fx("palmMute", () => m.cmdPalmMute(), () => m.paletteShortPalmMute(), flag("palmMute")),
  fx("letRing", () => m.cmdLetRing(), () => m.paletteShortLetRing(), flag("letRing")),
  // A ring break (#697) stops everything still ringing where the beat starts.
  fx("ringBreak", () => m.cmdRingBreak(), () => m.paletteShortRingBreak(), {
    state: (d) => tri(beats(d)?.ringBreak, (v) => v),
    set: (on) => ({ beatEffects: { ringBreak: on } }),
  }),
  fx("deadNote", () => m.cmdDeadNote(), () => m.paletteShortDead(), flag("dead")),
  fx("ghostNote", () => m.cmdGhostNote(), () => m.paletteShortGhost(), flag("ghost")),
  fx("hammerPull", () => m.cmdHammerPull(), () => "H / P", flag("hammerPull")),
  fx("slide", () => m.cmdSlide(), () => m.paletteShortSlide(), {
    state: (d) => tri(notes(d)?.slide, (v) => v !== "none"),
    set: (on) => ({ noteEffects: { slide: on ? "shift" : "none" } }),
  }),
  fx("bend", () => m.cmdBend(), () => m.paletteShortBend(), flag("bend")),
  fx("vibrato", () => m.cmdVibrato(), () => m.paletteShortVibrato(), {
    state: (d) => tri(notes(d)?.vibrato, (v) => v !== null),
    set: (on) => ({ noteEffects: { vibrato: on ? "slight" : null } }),
  }),
  fx("accent", () => m.cmdAccent(), () => m.paletteShortAccent(), {
    state: (d) => tri(notes(d)?.accent, (v) => v !== "none"),
    set: (on) => ({ noteEffects: { accent: on ? "accent" : "none" } }),
  }),
  fx("harmonic", () => m.cmdHarmonic(), () => m.paletteShortHarmonic(), {
    state: (d) => tri(notes(d)?.harmonic, (v) => v !== null),
    set: (on) => ({ noteEffects: { harmonic: on ? "natural" : null } }),
  }),
  fx("tremoloPicking", () => m.cmdTremoloPicking(), () => m.paletteShortTremolo(), {
    state: (d) => tri(beats(d)?.tremoloPicking, (v) => v > 0),
    set: (on) => ({ beatEffects: { tremoloPicking: on ? 1 : 0 } }),
  }),
];

/** A vibrato with the whammy bar (#185). */
const barVibrato = (name: VibratoName, label: () => string, text: () => string): Item => ({
  label,
  text,
  run: () => undefined,
  state: (d) => tri(beats(d)?.barVibrato, (v) => v === name),
  set: (on) => ({ beatEffects: { barVibrato: on ? name : null } }),
});

/** A knock on the guitar's top. */
const golpe = (name: GolpeName, label: () => string, text: () => string): Item => ({
  label,
  text,
  run: () => undefined,
  state: (d) => tri(beats(d)?.golpe, (v) => v === name),
  set: (on) => ({ beatEffects: { golpe: on ? name : null } }),
});

const pickScrape = (name: "down" | "up", label: () => string, text: () => string): Item => ({
  label,
  text,
  run: () => undefined,
  state: (d) => tri(notes(d)?.pickScrape, (v) => v === name),
  set: (on) => ({ noteEffects: { pickScrape: on ? name : null } }),
});

/** The techniques behind More (issue #106): the rarer ones, and kinds of the common ones. */
const moreEffects: Item[] = [
  { label: () => m.inspectorTapped(), text: () => m.paletteShortTapped(), run: () => undefined, ...flag("tapped") },
  { label: () => m.inspectorStaccato(), text: () => m.paletteShortStaccato(), run: () => undefined, ...flag("staccato") },
  { label: () => m.inspectorTenuto(), text: () => m.paletteShortTenuto(), run: () => undefined, ...flag("tenuto") },
  {
    label: () => m.inspectorHeavyAccent(),
    text: () => m.paletteShortHeavyAccent(),
    run: () => undefined,
    state: (d) => tri(notes(d)?.accent, (v) => v === "heavy"),
    set: (on) => ({ noteEffects: { accent: on ? "heavy" : "none" } }),
  },
  {
    label: () => m.inspectorHarmonicArtificial(),
    text: () => m.paletteShortArtificial(),
    run: () => undefined,
    state: (d) => tri(notes(d)?.harmonic, (v) => v === "artificial"),
    set: (on) => ({ noteEffects: { harmonic: on ? "artificial" : null } }),
  },
  {
    label: () => m.inspectorHarmonicPinch(),
    text: () => m.paletteShortPinch(),
    run: () => undefined,
    state: (d) => tri(notes(d)?.harmonic, (v) => v === "pinch"),
    set: (on) => ({ noteEffects: { harmonic: on ? "pinch" : null } }),
  },
  {
    label: () => m.inspectorSlideLegato(),
    text: () => m.paletteShortLegatoSlide(),
    run: () => undefined,
    state: (d) => tri(notes(d)?.slide, (v) => v === "legato"),
    set: (on) => ({ noteEffects: { slide: on ? "legato" : "none" } }),
  },
  {
    label: () => m.inspectorBendPreBend(),
    text: () => m.paletteShortPreBend(),
    run: () => undefined,
    state: (d) => tri(notes(d)?.bendPreset, (v) => v !== null && v.kind === "preBend"),
    set: (on) => ({ noteEffects: { bendPreset: on ? { kind: "preBend", amount: 100 } : null } }),
  },
  {
    label: () => m.inspectorBendRelease(),
    text: () => m.paletteShortRelease(),
    run: () => undefined,
    state: (d) => tri(notes(d)?.bendPreset, (v) => v !== null && v.kind === "release"),
    set: (on) => ({ noteEffects: { bendPreset: on ? { kind: "release", amount: 100 } : null } }),
  },
  {
    label: () => m.inspectorWhammyDive(),
    text: () => m.paletteShortWhammy(),
    run: () => undefined,
    state: (d) => tri(beats(d)?.whammy, (v) => v !== null && v.kind === "dive"),
    set: (on) => ({ beatEffects: { whammy: on ? { kind: "dive", amount: 100 } : null } }),
  },
  {
    label: () => m.inspectorWhammyDip(),
    text: () => m.paletteShortDip(),
    run: () => undefined,
    state: (d) => tri(beats(d)?.whammy, (v) => v !== null && v.kind === "dip"),
    set: (on) => ({ beatEffects: { whammy: on ? { kind: "dip", amount: 100 } : null } }),
  },
  {
    label: () => m.paletteQuarterDip(),
    text: () => m.paletteShortQuarterDip(),
    run: () => undefined,
    state: (d) => tri(beats(d)?.whammy, (v) => v !== null && v.kind === "dip" && v.amount === 25),
    set: (on) => ({ beatEffects: { whammy: on ? { kind: "dip", amount: 25 } : null } }),
  },
  {
    label: () => m.paletteVibratoWide(),
    text: () => m.paletteShortVibratoWide(),
    run: () => undefined,
    state: (d) => tri(notes(d)?.vibrato, (v) => v === "wide"),
    set: (on) => ({ noteEffects: { vibrato: on ? "wide" : null } }),
  },
  barVibrato("slight", () => m.paletteBarVibrato(), () => m.paletteShortBarVibrato()),
  barVibrato("wide", () => m.paletteBarVibratoWide(), () => m.paletteShortBarVibratoWide()),
  {
    label: () => m.paletteLegatoSlur(),
    text: () => m.paletteShortLegatoSlur(),
    run: () => undefined,
    state: (d) => tri(beats(d)?.legato, (v) => v),
    set: (on) => ({ beatEffects: { legato: on } }),
  },
  {
    label: () => m.paletteRasgueado(),
    text: () => m.paletteShortRasgueado(),
    run: () => undefined,
    state: (d) => tri(beats(d)?.rasgueado, (v) => v !== null),
    // Which fingers: the details below (inspector/note-tab.tsx).
    set: (on) => ({ beatEffects: { rasgueado: on ? "ami_1" : null } }),
  },
  golpe("finger", () => m.paletteGolpeFinger(), () => m.paletteShortGolpeFinger()),
  golpe("thumb", () => m.paletteGolpeThumb(), () => m.paletteShortGolpeThumb()),
  pickScrape("down", () => m.palettePickScrapeDown(), () => m.paletteShortPickScrapeDown()),
  pickScrape("up", () => m.palettePickScrapeUp(), () => m.paletteShortPickScrapeUp()),
];

/** Moving notes between strings and transposing them (#115), in up/down pairs. */
const pitch: Item[] = [
  { label: () => m.cmdStringUp(), text: () => m.paletteShortStringUp(), run: "stringUp" },
  { label: () => m.cmdStringDown(), text: () => m.paletteShortStringDown(), run: "stringDown" },
  { label: () => m.cmdTransposeUp(), text: () => m.paletteShortSemitoneUp(), run: "transposeUp" },
  { label: () => m.cmdTransposeDown(), text: () => m.paletteShortSemitoneDown(), run: "transposeDown" },
  { label: () => m.cmdOctaveUp(), text: () => m.paletteShortOctaveUp(), run: "octaveUp" },
  { label: () => m.cmdOctaveDown(), text: () => m.paletteShortOctaveDown(), run: "octaveDown" },
];

/** The Note tab's actions: beats and the clipboard (undo and redo are in the toolbar). */
const noteActions: Item[] = [
  { label: () => m.cmdInsertBeat(), text: () => m.paletteShortBeatInsert(), run: "insertBeat" },
  { label: () => m.cmdDeleteBeat(), text: () => m.paletteShortBeatDelete(), run: "deleteBeat" },
  { label: () => m.cmdCopy(), icon: "copy", run: "copy" },
  { label: () => m.cmdCut(), icon: "scissors", run: "cut" },
  { label: () => m.cmdPaste(), icon: "clipboard-paste", run: "paste" },
];

/** Paste with options, behind the paste tile's ▾. */
const pasteMore: Item[] = [
  { label: () => m.cmdPasteInsert(), icon: "clipboard-plus", run: "pasteInsert" },
  { label: () => m.cmdPasteMerge(), icon: "merge", run: "pasteMerge" },
  { label: () => m.cmdPasteSpecial(), icon: "clipboard-list", run: "pasteSpecial" },
];

const shorterLonger: Item[] = [
  { label: () => m.cmdDurationShorter(), text: () => "−", run: "durationShorter" },
  { label: () => m.cmdDurationLonger(), text: () => "+", run: "durationLonger" },
];

const barActions: Item[] = [
  { label: () => m.cmdInsertBar(), text: () => m.paletteShortInsert(), run: "insertBar" },
  { label: () => m.cmdDeleteBar(), text: () => m.paletteShortDelete(), run: "deleteBar" },
  { label: () => m.cmdDuplicate(), text: () => m.paletteShortDuplicate(), run: "duplicate" },
];

/** The tile groups, by name, for the Note and Bar tabs. */
export const TILES = { durations, restAndTie, slash, voices, strums, dynamics, effects, moreEffects, pitch, noteActions, pasteMore, shorterLonger, barActions };

/** The few tools the focus layout's edit bar offers (focus.tsx): the common note
 *  values, dot, triplet, rest and tie, and the techniques a guitarist types most. */
export function focusItems(): Item[][] {
  const pick = (list: Item[], ids: Array<string | number>) =>
    ids.map((id) => list.find((i) => (typeof i.run === "string" ? i.run === id : typeof i.run === "object" && i.run.c === id))!);
  return [
    pick(durations, [3, 4, 5, 6]),
    [...pick(durations, ["dot", "triplet"]), ...restAndTie.map((item) => ({ ...item, span: 1 }))],
    pick(effects, ["palmMute", "letRing", "hammerPull", "slide", "bend", "vibrato"]),
  ];
}

export type { Item as PaletteItem };

/** Gives the tiles the editor (`handle` runs the commands) and a way to show a refusal. */
export function registerEditPalette(handle: EditorHandle, shell?: { message: (error: unknown) => void }): void {
  editor = handle;
  if (shell) hooks = shell;
}
