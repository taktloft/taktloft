// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edit palette's buttons (editor core): note values, dots, tuplets, rests and ties; voices;
// dynamics; techniques; beats; bars; the clipboard. Each button runs the command its keyboard shortcut runs
// (keymap.json), or an engine edit code with arguments. The sections are registered into the
// palette (registry.ts); the bar group's time signature, key signature and sections come with
// the inspector API (bar-sections.tsx).

import { For, type JSX } from "solid-js";
import type { EditorHandle } from "../editor";
import type { IconName } from "../icon";
import { m } from "../i18n";
import { registerSection } from "../shell/registry";
import { shortcutLabel } from "../shortcuts";
import { PaletteButton } from "./palette";

let editor: EditorHandle | null = null;
/** What the shell does for the palette (main.ts). */
let hooks: { more: () => void } = { more: () => undefined };

interface Item {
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
}

const press = (item: Item) => () => {
  if (typeof item.run === "function") return item.run();
  if (!editor) return;
  if (typeof item.run === "string") editor.run(item.run);
  else editor.edit(item.run.code, item.run);
};

function Buttons(props: { items: Item[] }): JSX.Element {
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
          onPress={press(item)}
        />
      )}
    </For>
  );
}

const value = (label: () => string, glyph: string, c: number): Item => ({
  label,
  glyph,
  run: { code: "SetNoteValue", c },
});

/** Note values (one row), then what changes them: dots, tuplets, rest, tie (one row). */
const durations: Item[] = [
  value(() => m.paletteValueWhole(), "\uE1D2", 2),
  value(() => m.paletteValueHalf(), "\uE1D3", 3),
  value(() => m.paletteValueQuarter(), "\uE1D5", 4),
  value(() => m.paletteValueEighth(), "\uE1D7", 5),
  value(() => m.paletteValueSixteenth(), "\uE1D9", 6),
  value(() => m.paletteValueThirtySecond(), "\uE1DB", 7),
  value(() => m.paletteValueSixtyFourth(), "\uE1DD", 8),
  { label: () => m.cmdDot(), text: () => "•", run: "dot" },
  { label: () => m.paletteDoubleDot(), text: () => "••", run: { code: "ToggleDoubleDot" } },
  { label: () => m.cmdTriplet(), text: () => "3", run: "triplet" },
  { label: () => m.paletteQuintuplet(), text: () => "5", run: { code: "ToggleTuplet", a: 5, b: 4 } },
  { label: () => m.paletteSeptuplet(), text: () => "7", run: { code: "ToggleTuplet", a: 7, b: 4 } },
  { label: () => m.cmdRest(), glyph: "\uE4E5", run: "rest" },
  // The tie as a sign: no word for it fits a seventh of the palette in every language.
  { label: () => m.cmdTie(), text: () => "⌒", run: "tie" },
];

const voices: Item[] = [1, 2, 3, 4].map(
  (n): Item => ({
    label: () => ({ 1: m.cmdVoice1(), 2: m.cmdVoice2(), 3: m.cmdVoice3(), 4: m.cmdVoice4() })[n as 1 | 2 | 3 | 4],
    text: () => String(n),
    run: `voice${n}`,
  }),
);

/** Soft to loud, in two rows of four. */
const DYNAMICS = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"];
/** The dynamics' SMuFL characters (Bravura), in the order above. */
const DYNAMIC_GLYPHS = ["\uE52A", "\uE52B", "\uE520", "\uE52C", "\uE52D", "\uE522", "\uE52F", "\uE530"];

const dynamics: Item[] = DYNAMICS.map(
  (name, a): Item => ({
    label: () => m.paletteDynamic({ name }),
    glyph: DYNAMIC_GLYPHS[a],
    run: { code: "SetDynamic", a },
  }),
);

const fx = (id: string, label: () => string, text: () => string): Item => ({
  label,
  text,
  run: id,
});

/** Techniques, by how often a guitarist reaches for them; short words, the full name in the
 *  tooltip. */
const effects: Item[] = [
  fx("palmMute", () => m.cmdPalmMute(), () => m.paletteShortPalmMute()),
  fx("letRing", () => m.cmdLetRing(), () => m.paletteShortLetRing()),
  fx("deadNote", () => m.cmdDeadNote(), () => m.paletteShortDead()),
  fx("ghostNote", () => m.cmdGhostNote(), () => m.paletteShortGhost()),
  fx("hammerPull", () => m.cmdHammerPull(), () => "H / P"),
  fx("slide", () => m.cmdSlide(), () => m.paletteShortSlide()),
  fx("bend", () => m.cmdBend(), () => m.paletteShortBend()),
  fx("vibrato", () => m.cmdVibrato(), () => m.paletteShortVibrato()),
  fx("accent", () => m.cmdAccent(), () => m.paletteShortAccent()),
  fx("harmonic", () => m.cmdHarmonic(), () => m.paletteShortHarmonic()),
  fx("tremoloPicking", () => m.cmdTremoloPicking(), () => m.paletteShortTremolo()),
  // Every note effect, with its kinds (slide in or out, harmonic types, ...), is in the
  // inspector's selection group.
  { label: () => m.paletteMoreEffects(), text: () => m.paletteShortMore(), shortcut: "panelInspector", run: () => hooks.more() },
  { ...fx("strokeDown", () => m.cmdStrokeDown(), () => m.paletteShortStrokeDown()), span: 2 },
  { ...fx("strokeUp", () => m.cmdStrokeUp(), () => m.paletteShortStrokeUp()), span: 2 },
];

const beats: Item[] = [
  { label: () => m.cmdDurationShorter(), text: () => m.paletteShortShorter(), run: "durationShorter" },
  { label: () => m.cmdDurationLonger(), text: () => m.paletteShortLonger(), run: "durationLonger" },
  { label: () => m.cmdInsertBeat(), text: () => m.paletteShortInsert(), run: "insertBeat" },
  { label: () => m.cmdDeleteBeat(), text: () => m.paletteShortDelete(), run: "deleteBeat" },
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

const bars: Item[] = [
  { label: () => m.cmdInsertBar(), text: () => m.paletteShortInsert(), run: "insertBar" },
  { label: () => m.cmdDeleteBar(), text: () => m.paletteShortDelete(), run: "deleteBar" },
  { label: () => m.cmdDuplicate(), text: () => m.paletteShortDuplicate(), run: "duplicate" },
];

const other: Item[] = [
  { label: () => m.cmdCopy(), icon: "copy", run: "copy" },
  { label: () => m.cmdCut(), icon: "scissors", run: "cut" },
  { label: () => m.cmdPaste(), icon: "clipboard-paste", run: "paste" },
  { label: () => m.cmdPasteInsert(), icon: "clipboard-plus", run: "pasteInsert" },
  { label: () => m.cmdPasteMerge(), icon: "merge", run: "pasteMerge" },
  { label: () => m.cmdPasteSpecial(), icon: "clipboard-list", run: "pasteSpecial" },
  { label: () => m.cmdUndo(), icon: "undo-2", run: "undo" },
  { label: () => m.cmdRedo(), icon: "redo-2", run: "redo" },
];

/** The few tools the focus layout's edit bar offers (shell/focus.tsx): the common note
 *  values, dot, triplet, rest and tie, and the techniques a guitarist types most. */
export function focusItems(): Item[][] {
  const pick = (list: Item[], ids: Array<string | number>) =>
    ids.map((id) => list.find((i) => (typeof i.run === "string" ? i.run === id : typeof i.run === "object" && i.run.c === id))!);
  return [
    pick(durations, [3, 4, 5, 6]),
    pick(durations, ["dot", "triplet", "rest", "tie"]),
    pick(effects, ["palmMute", "letRing", "hammerPull", "slide", "bend", "vibrato"]),
  ];
}

export { Buttons as PaletteButtons, type Item as PaletteItem };

let registered = false;

/** Registers the palette's sections; `handle` runs what the buttons ask for, `shell.more`
 *  shows every note effect (the inspector). */
export function registerEditPalette(handle: EditorHandle, shell?: { more: () => void }): void {
  editor = handle;
  if (shell) hooks = shell;
  if (registered) return;
  registered = true;
  const add = (id: string, group: string, order: number, items: Item[]) =>
    registerSection({
      id,
      host: "palette",
      group,
      order,
      title: () => id,
      component: () => <Buttons items={items} />,
    });
  add("edit.durations", "durations", 10, durations);
  add("edit.voices", "voice", 10, voices);
  add("edit.dynamics", "dynamics", 10, dynamics);
  add("edit.effects", "effects", 10, effects);
  add("edit.beats", "beat", 10, beats);
  add("edit.pitch", "pitch", 10, pitch);
  add("edit.bars", "bar", 10, bars);
  add("edit.other", "other", 10, other);
}
