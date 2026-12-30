// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edit tiles (editor core): note values, dots, tuplets, rests and ties; techniques; strums;
// marks; dynamics; voices; pitch; the beat, bar and clipboard actions (the bar's signs are in
// edit/bar-tiles.ts). In each group the most used signs come first, by what guitar tabs need; the
// rare ones ("more…") are behind the group's ▾ (sign-menu.tsx), where every sign has its name
// (#205). Each tile runs the command its keyboard shortcut runs (keymap.json), or an engine
// edit with arguments, or a change through the inspector API. Tiles that stand for something
// a note or beat has read it from the engine's inspection, so they show what the selection
// has (issue #106): pressed, or "mixed" when only some of it has it; a click on a mixed tile
// gives it to all, a second click takes it from all. The Edit panel's Note and Bar tabs
// (inspector/note-tab.tsx) and the focus layout's edit bar (focus.tsx) show them.

import { For, type JSX } from "solid-js";
import type { BendKind, Changes, CurvePreset, DurationJson, FermataName, Inspection, PedalName, Tri, WhammyKind } from "../bridge/api";
import type { EditorHandle } from "../editor";
import { editorApi } from "../editor-api";
import type { IconName } from "../icon";
import { m } from "../i18n";
import { useInspection } from "./edit/inspection";
import { shortcutLabel } from "../shortcuts";
import { PaletteButton } from "./palette";
import type { SignName } from "./signs";

let editor: EditorHandle | null = null;
/** What the shell does for the tiles (main.ts): shows a refusal. */
let hooks: { message: (error: unknown) => void } = { message: () => undefined };

/** What a tile stands for in the inspection: true (all), false (none), "mixed", or undefined
 *  (nothing to show: no notes, or not a property). */
type State = (data: Inspection) => Tri<boolean> | undefined;

export interface Item {
  /** What it does, for the tooltip and screen readers. */
  label: () => string;
  /** Its name beside the sign behind ▾, if the label is too long for that. */
  name?: () => string;
  sign?: SignName;
  /** A short word instead ("+ Beat"). */
  text?: () => string;
  icon?: IconName;
  /** The keymap command whose key the tooltip shows, when it is not `run`. */
  shortcut?: string;
  /** A keymap command id, an engine edit with arguments, or something of the shell's. */
  run: string | { code: string; a?: number; b?: number; c?: number } | (() => void);
  /** Whether the selection has it (highlighted). */
  state?: State;
  /** The change that gives it to the selection (true) or takes it away (false); with it a
   *  click on a mixed tile gives it to all. Without it the tile runs `run`. */
  set?: (on: boolean, data: Inspection) => Changes;
}

/** Runs what a tile runs. */
export const runItem = (run: Item["run"]) => {
  if (typeof run === "function") return run();
  if (!editor) return;
  if (typeof run === "string") editor.run(run);
  else editor.edit(run.code, run);
};

/** What a tile shows of the selection. */
export const itemState = (item: Item, data: Inspection | null): Tri<boolean> | undefined => (data && item.state ? item.state(data) : undefined);

export const itemShortcut = (item: Item): string => shortcutLabel(item.shortcut ?? (typeof item.run === "string" ? item.run : ""));

export function pressItem(item: Item, data: Inspection | null): void {
  const state = itemState(item, data);
  if (data && item.set && state !== undefined) {
    editorApi()
      .set(item.set(state !== true, data))
      .catch((error: unknown) => hooks.message(error));
    return;
  }
  runItem(item.run);
}

/** A row of tiles. They read the shared inspection, so they show the selection's state. */
export function PaletteButtons(props: { items: Item[] }): JSX.Element {
  const data = useInspection();
  const state = (item: Item) => itemState(item, data());
  return (
    <For each={props.items}>
      {(item) => (
        <PaletteButton
          label={item.label}
          sign={item.sign}
          text={item.text}
          icon={item.icon}
          shortcut={itemShortcut(item)}
          pressed={item.state ? () => state(item) === true : undefined}
          mixed={() => state(item) === "mixed"}
          onPress={() => pressItem(item, data())}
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

const value = (label: () => string, sign: (typeof NOTE_VALUES)[number]): Item => ({
  label,
  sign,
  run: { code: "SetNoteValue", c: NOTE_VALUES.indexOf(sign) + 2 },
  state: (d) => duration(d, (v) => v.value === sign),
});

/** A tuplet tile: a tuplet inside another one shows its own ratio. */
const tuplet = (label: () => string, name: () => string, sign: SignName, a: number, b: number): Item => ({
  label,
  name,
  sign,
  run: { code: "ToggleTuplet", a, b },
  state: (d) => duration(d, (v) => v.tuplet?.[0] === a && v.tuplet[1] === b),
});

/** Whether a beat's tuplet is one that has no tile: another ratio, or one inside another. */
export const otherTuplet = (d: Inspection): Tri<boolean> | undefined =>
  duration(d, (v) => v.outerTuplet !== null || (v.tuplet !== null && !["3:2", "5:4", "6:4", "7:4"].includes(v.tuplet.join(":"))));

/** Note values from long to short, then what changes them. The tile for any ratio
 *  (edit/tuplet.tsx) and the slash follow. */
const durations: Item[] = [
  value(() => m.paletteValueWhole(), "whole"),
  value(() => m.paletteValueHalf(), "half"),
  value(() => m.paletteValueQuarter(), "quarter"),
  value(() => m.paletteValueEighth(), "eighth"),
  value(() => m.paletteValueSixteenth(), "sixteenth"),
  { ...value(() => m.paletteValueThirtySecond(), "thirtySecond"), name: () => m.sign32nd() },
  { label: () => m.cmdRest(), name: () => m.signRest(), sign: "rest", run: "rest", state: (d) => tri(beats(d)?.rest, (v) => v) },
  { label: () => m.cmdDot(), name: () => m.signDot(), sign: "dot", run: "dot", state: (d) => duration(d, (v) => v.dots === 1) },
  { label: () => m.cmdTie(), name: () => m.signTie(), sign: "tie", run: "tie", state: (d) => tri(notes(d)?.tied, (v) => v) },
  { ...tuplet(() => m.cmdTriplet(), () => m.signTriplet(), "triplet", 3, 2), run: "triplet" },
  tuplet(() => m.tupletSextuplet(), () => m.signSextuplet(), "sextuplet", 6, 4),
  tuplet(() => m.paletteQuintuplet(), () => m.signQuintuplet(), "quintuplet", 5, 4),
  { label: () => m.paletteDoubleDot(), sign: "doubleDot", run: { code: "ToggleDoubleDot" }, state: (d) => duration(d, (v) => v.dots === 2) },
];

/** Slash noteheads instead of the notes (#176). */
const slash: Item[] = [
  {
    label: () => m.paletteSlash(),
    name: () => m.signSlash(),
    sign: "slash",
    run: () => undefined,
    state: (d) => tri(beats(d)?.slashed, (v) => v),
    set: (on) => ({ beatEffects: { slashed: on } }),
  },
];

const moreDurations: Item[] = [
  { ...value(() => m.paletteValueSixtyFourth(), "sixtyFourth"), name: () => m.sign64th() },
  tuplet(() => m.paletteSeptuplet(), () => m.signSeptuplet(), "septuplet", 7, 4),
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

/** A sign whose tile gives a value to the selected notes or beats, or takes it away. */
type Mark = Pick<Item, "state" | "set">;

/** A note effect that is on or off. */
const flag = (key: "palmMute" | "letRing" | "dead" | "ghost" | "hammerPull" | "tapped" | "staccato" | "tenuto"): Mark => ({
  state: (d) => tri(notes(d)?.[key], (v) => v === true),
  set: (on) => ({ noteEffects: { [key]: on } }),
});

/** One of several kinds of a note effect: another kind has a tile of its own. */
const kind = (key: "vibrato" | "slide" | "accent" | "harmonic" | "pickScrape", name: string, none: "none" | null): Mark => ({
  state: (d) => tri<string | null>(notes(d)?.[key], (v) => v === name),
  set: (on) => ({ noteEffects: { [key]: on ? name : none } }),
});

/** One of several kinds of a beat effect. */
const beatKind = (key: "stroke" | "hairpin" | "fade" | "octave" | "barVibrato" | "golpe", name: string): Mark => ({
  state: (d) => tri<string | null>(beats(d)?.[key], (v) => v === name),
  set: (on) => ({ beatEffects: { [key]: on ? name : null } }),
});

/** Fermatas (#175) are on the bar, where the beat starts, and all tracks wait there; so there is
 *  one state, not one per beat. */
const fermata = (name: FermataName): Mark => ({
  state: (d) => (beats(d) ? beats(d)?.fermata === name : undefined),
  set: (on) => ({ beatEffects: { fermata: on ? name : null } }),
});

/** A bend with one of the presets; `test` says which bends the tile stands for. */
const bend = (preset: BendKind, test: (kind: string) => boolean): Mark => ({
  state: (d) => tri(notes(d)?.bendPreset, (v) => v !== null && test(v.kind)),
  set: (on) => ({ noteEffects: { bendPreset: on ? { kind: preset, amount: 100 } : null } }),
});

const whammy = (preset: WhammyKind, amount: number, test: (curve: CurvePreset) => boolean): Mark => ({
  state: (d) => tri(beats(d)?.whammy, (v) => v !== null && test(v)),
  set: (on) => ({ beatEffects: { whammy: on ? { kind: preset, amount } : null } }),
});

const isDip = (v: CurvePreset) => v.kind === "dip";
const isQuarterDip = (v: CurvePreset) => v.kind === "dip" && v.amount === 25;

/** A tile that changes the selection, or runs a command if there is one for its key. */
const sign = (sign: SignName, label: () => string, mark: Mark, more?: Partial<Item>): Item => ({
  sign,
  label,
  run: () => undefined,
  ...mark,
  ...more,
});

const effects: Item[] = [
  sign("palmMute", () => m.cmdPalmMute(), flag("palmMute"), { run: "palmMute" }),
  sign("hammerPull", () => m.cmdHammerPull(), flag("hammerPull"), { run: "hammerPull", name: () => m.signHammerPull() }),
  sign("slide", () => m.cmdSlide(), kind("slide", "shift", "none"), { run: "slide", name: () => m.signSlide() }),
  sign("bend", () => m.cmdBend(), bend("bend", (k) => k !== "preBend" && k !== "release"), { run: "bend", name: () => m.inspectorBend() }),
  sign("vibrato", () => m.cmdVibrato(), kind("vibrato", "slight", null), { run: "vibrato" }),
  sign("letRing", () => m.cmdLetRing(), flag("letRing"), { run: "letRing" }),
  sign("dead", () => m.cmdDeadNote(), flag("dead"), { run: "deadNote", name: () => m.signDead() }),
  sign("ghost", () => m.cmdGhostNote(), flag("ghost"), { run: "ghostNote" }),
  sign(
    "grace",
    () => m.cmdGraceNote(),
    { state: (d) => tri(beats(d)?.grace, (v) => v !== null), set: (on) => ({ beatEffects: { grace: on ? "before" : null } }) },
    { run: "graceNote" },
  ),
  sign("harmonic", () => m.cmdHarmonic(), kind("harmonic", "natural", null), { run: "harmonic", name: () => m.signHarmonic() }),
  sign("pinchHarmonic", () => m.signPinchHarmonic(), kind("harmonic", "pinch", null)),
  sign("tap", () => m.signTapping(), flag("tapped")),
  sign(
    "tremolo",
    () => m.cmdTremoloPicking(),
    { state: (d) => tri(beats(d)?.tremoloPicking, (v) => v > 0), set: (on) => ({ beatEffects: { tremoloPicking: on ? 1 : 0 } }) },
    { run: "tremoloPicking", name: () => m.signTremolo() },
  ),
  sign("fadeIn", () => m.paletteFadeIn(), beatKind("fade", "in"), { name: () => m.signFadeIn() }),
  sign("fadeOut", () => m.paletteFadeOut(), beatKind("fade", "out"), { name: () => m.signFadeOut() }),
  sign("volumeSwell", () => m.paletteVolumeSwell(), beatKind("fade", "swell"), { name: () => m.signVolumeSwell() }),
];

const moreEffects: Item[] = [
  sign("legatoSlide", () => m.inspectorSlideLegato(), kind("slide", "legato", "none")),
  sign("release", () => m.signRelease(), bend("release", (k) => k === "release")),
  sign("preBend", () => m.inspectorBendPreBend(), bend("preBend", (k) => k === "preBend")),
  sign("wideVibrato", () => m.paletteVibratoWide(), kind("vibrato", "wide", null)),
  sign("artificialHarmonic", () => m.signArtificialHarmonic(), kind("harmonic", "artificial", null)),
  sign(
    "legatoSlur",
    () => m.paletteLegatoSlur(),
    { state: (d) => tri(beats(d)?.legato, (v) => v), set: (on) => ({ beatEffects: { legato: on } }) },
    { name: () => m.signLegatoSlur() },
  ),
  // A ring break (#697) stops everything still ringing where the beat starts.
  sign("ringBreak", () => m.cmdRingBreak(), { state: (d) => tri(beats(d)?.ringBreak, (v) => v), set: (on) => ({ beatEffects: { ringBreak: on } }) }, { run: "ringBreak" }),
  sign("whammy", () => m.signWhammy(), whammy("dive", 100, (v) => !isDip(v)), { name: () => m.inspectorWhammy() }),
  sign("whammyDip", () => m.signWhammyDip(), whammy("dip", 100, (v) => isDip(v) && !isQuarterDip(v))),
  sign("whammyQuarter", () => m.paletteQuarterDip(), whammy("dip", 25, isQuarterDip), { name: () => m.signWhammyQuarter() }),
  sign("barVibrato", () => m.paletteBarVibrato(), beatKind("barVibrato", "slight"), { name: () => m.signBarVibrato() }),
  sign("barVibratoWide", () => m.paletteBarVibratoWide(), beatKind("barVibrato", "wide"), { name: () => m.signBarVibratoWide() }),
  sign("scrapeDown", () => m.palettePickScrapeDown(), kind("pickScrape", "down", null), { name: () => m.signPickScrapeDown() }),
  sign("scrapeUp", () => m.palettePickScrapeUp(), kind("pickScrape", "up", null), { name: () => m.signPickScrapeUp() }),
  sign("golpeFinger", () => m.paletteGolpeFinger(), beatKind("golpe", "finger"), { name: () => m.signGolpeFinger() }),
  sign("golpeThumb", () => m.paletteGolpeThumb(), beatKind("golpe", "thumb"), { name: () => m.signGolpeThumb() }),
];

/** What the sustain pedal does where the beat starts (#238). */
const pedalMark = (name: PedalName): Mark => ({
  state: (d) => (beats(d) ? beats(d)?.pedal === name : undefined),
  set: (on) => ({ beatEffects: { pedal: on ? name : null } }),
});

/** The first one is the key: on a selection it holds the pedal down, renewed at every bar. */
const pedal: Item[] = [
  { label: () => m.cmdPedal(), sign: "pedal", run: "pedal" },
  sign("pedalDown", () => m.palettePedalDown(), pedalMark("down")),
  sign("pedalChange", () => m.palettePedalChange(), pedalMark("change")),
  sign("pedalUp", () => m.palettePedalUp(), pedalMark("up")),
];

/** The fingers of a keyboard, from the thumb. In a chord the tiles go from the lowest note up. */
const FINGERS = [
  [1, "finger1", () => m.cmdFinger1()],
  [2, "finger2", () => m.cmdFinger2()],
  [3, "finger3", () => m.cmdFinger3()],
  [4, "finger4", () => m.cmdFinger4()],
  [5, "finger5", () => m.cmdFinger5()],
] as const;

const fingers: Item[] = FINGERS.map(([finger, id, label]) => ({
  label,
  sign: id,
  run: id,
  state: (d) => tri(notes(d)?.finger, (v) => v === finger),
}));

/** Pick strokes (down-bow and up-bow signs), brushes (strums) and arpeggios, down and up. */
const strums: Item[] = [
  sign("strokeDown", () => m.cmdStrokeDown(), beatKind("stroke", "down"), { run: "strokeDown" }),
  sign("strokeUp", () => m.cmdStrokeUp(), beatKind("stroke", "up"), { run: "strokeUp" }),
  sign("brushDown", () => m.paletteBrushDown(), beatKind("stroke", "brushDown")),
  sign("brushUp", () => m.paletteBrushUp(), beatKind("stroke", "brushUp")),
  sign("arpeggioDown", () => m.paletteArpeggioDown(), beatKind("stroke", "arpeggioDown")),
  sign("arpeggioUp", () => m.paletteArpeggioUp(), beatKind("stroke", "arpeggioUp")),
];

const moreStrums: Item[] = [
  sign(
    "rasgueado",
    () => m.paletteRasgueado(),
    {
      state: (d) => tri(beats(d)?.rasgueado, (v) => v !== null),
      // Which fingers: below the tiles (inspector/note-tab.tsx).
      set: (on) => ({ beatEffects: { rasgueado: on ? "ami_1" : null } }),
    },
    { name: () => m.signRasgueado() },
  ),
];

/** On the note, over the beats (hairpins, #136, lead to the dynamic of the beat after them; octave
 *  signs, #178, leave the notes as they are) and on the bar (fermatas). */
const marks: Item[] = [
  sign("accent", () => m.cmdAccent(), kind("accent", "accent", "none"), { run: "accent", name: () => m.inspectorAccent() }),
  sign("staccato", () => m.inspectorStaccato(), flag("staccato")),
  sign("crescendo", () => m.paletteCrescendo(), beatKind("hairpin", "crescendo"), { name: () => m.signCrescendo() }),
  sign("decrescendo", () => m.paletteDecrescendo(), beatKind("hairpin", "decrescendo"), { name: () => m.signDecrescendo() }),
  sign("fermata", () => m.cmdFermata(), fermata("medium"), { shortcut: "fermata", name: () => m.signFermata() }),
  sign("octaveUp", () => m.paletteOctaveUp(), beatKind("octave", "8va"), { name: () => m.signOctaveUp() }),
  {
    label: () => m.paletteTrill(),
    name: () => m.signTrill(),
    sign: "trill",
    // Each note's own trill: two frets up.
    run: { code: "ToggleNoteEffect", a: 18 },
    state: (d) => tri(notes(d)?.trill, (v) => v !== null),
  },
];

const moreMarks: Item[] = [
  sign("heavyAccent", () => m.inspectorHeavyAccent(), kind("accent", "heavy", "none")),
  sign("tenuto", () => m.inspectorTenuto(), flag("tenuto")),
  sign("fermataShort", () => m.paletteFermataShort(), fermata("short")),
  sign("fermataLong", () => m.paletteFermataLong(), fermata("long")),
  sign("octaveDown", () => m.paletteOctaveDown(), beatKind("octave", "8vb"), { name: () => m.signOctaveDown() }),
  sign("twoOctavesUp", () => m.paletteTwoOctavesUp(), beatKind("octave", "15ma"), { name: () => m.signTwoOctavesUp() }),
  sign("twoOctavesDown", () => m.paletteTwoOctavesDown(), beatKind("octave", "15mb"), { name: () => m.signTwoOctavesDown() }),
];

/** Soft to loud. */
const dynamics: Item[] = (["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"] as const).map(
  (name, a): Item => ({
    label: () => m.paletteDynamic({ name }),
    sign: name,
    run: { code: "SetDynamic", a },
    state: (d) => tri(beats(d)?.dynamic, (v) => v === name),
  }),
);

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
  { label: () => m.cmdPasteInsert(), name: () => m.signPasteInsert(), icon: "clipboard-plus", run: "pasteInsert" },
  { label: () => m.cmdPasteMerge(), name: () => m.signPasteMerge(), icon: "merge", run: "pasteMerge" },
  { label: () => m.cmdPasteSpecial(), name: () => m.signPasteSpecial(), icon: "clipboard-list", run: "pasteSpecial" },
];

const barActions: Item[] = [
  { label: () => m.cmdInsertBar(), text: () => m.paletteShortInsert(), run: "insertBar" },
  { label: () => m.cmdDeleteBar(), text: () => m.paletteShortDelete(), run: "deleteBar" },
  { label: () => m.cmdDuplicate(), text: () => m.paletteShortDuplicate(), run: "duplicate" },
];

/** The tile groups, by name, for the Note and Bar tabs. */
export const TILES = {
  noteActions,
  pasteMore,
  durations,
  slash,
  moreDurations,
  effects,
  moreEffects,
  pedal,
  fingers,
  strums,
  moreStrums,
  marks,
  moreMarks,
  dynamics,
  voices,
  pitch,
  barActions,
};

/** The few tools the focus layout's edit bar offers (focus.tsx): the common note
 *  values, dot, triplet, rest and tie, and the techniques a guitarist types most. */
export function focusItems(): Item[][] {
  const all = [...durations, ...effects];
  const pick = (...signs: SignName[]) => signs.flatMap((name) => all.filter((item) => item.sign === name));
  return [
    pick("half", "quarter", "eighth", "sixteenth"),
    pick("dot", "triplet", "rest", "tie"),
    pick("palmMute", "letRing", "hammerPull", "slide", "bend", "vibrato"),
  ];
}

export type { Item as PaletteItem };

/** Gives the tiles the editor (`handle` runs the commands) and a way to show a refusal. */
export function registerEditPalette(handle: EditorHandle, shell?: { message: (error: unknown) => void }): void {
  editor = handle;
  if (shell) hooks = shell;
}
