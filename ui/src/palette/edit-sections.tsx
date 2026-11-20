// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edit palette's buttons (editor core): note values, dots, tuplets, rests and ties; voices
// and dynamics; effects; bars. Each button runs the command its keyboard shortcut runs
// (keymap.json), or an engine edit code with arguments. The sections are registered into the
// palette (registry.ts); the bar group's time signature, key signature and sections come with
// the inspector API (bar-sections.tsx).

import { For, type JSX } from "solid-js";
import type { EditorHandle } from "../editor";
import { m } from "../i18n";
import { registerSection } from "../shell/registry";
import { PaletteButton } from "./palette";

let editor: EditorHandle | null = null;

interface Item {
  label: () => string;
  glyph: string;
  shortcut?: string;
  /** A keymap command id, or an engine edit with arguments. */
  run: string | { code: string; a?: number; b?: number; c?: number };
}

const press = (item: Item) => () => {
  if (!editor) return;
  if (typeof item.run === "string") editor.run(item.run);
  else editor.edit(item.run.code, item.run);
};

function Buttons(props: { items: Item[] }): JSX.Element {
  return (
    <For each={props.items}>
      {(item) => <PaletteButton label={item.label} glyph={item.glyph} shortcut={item.shortcut} onPress={press(item)} />}
    </For>
  );
}

const value = (label: () => string, glyph: string, c: number): Item => ({
  label,
  glyph,
  run: { code: "SetNoteValue", c },
});

const durations: Item[] = [
  value(() => m.paletteValueWhole(), "1", 2),
  value(() => m.paletteValueHalf(), "1/2", 3),
  value(() => m.paletteValueQuarter(), "1/4", 4),
  value(() => m.paletteValueEighth(), "1/8", 5),
  value(() => m.paletteValueSixteenth(), "1/16", 6),
  value(() => m.paletteValueThirtySecond(), "1/32", 7),
  value(() => m.paletteValueSixtyFourth(), "1/64", 8),
  { label: () => m.cmdDurationLonger(), glyph: "+", shortcut: "+", run: "durationLonger" },
  { label: () => m.cmdDurationShorter(), glyph: "−", shortcut: "-", run: "durationShorter" },
  { label: () => m.cmdDot(), glyph: "•", shortcut: ".", run: "dot" },
  { label: () => m.paletteDoubleDot(), glyph: "••", run: { code: "ToggleDoubleDot" } },
  { label: () => m.cmdTriplet(), glyph: "3", shortcut: "Shift+T", run: "triplet" },
  { label: () => m.paletteQuintuplet(), glyph: "5", run: { code: "ToggleTuplet", a: 5, b: 4 } },
  { label: () => m.paletteSeptuplet(), glyph: "7", run: { code: "ToggleTuplet", a: 7, b: 4 } },
  { label: () => m.cmdRest(), glyph: "𝄽", shortcut: "R", run: "rest" },
  { label: () => m.cmdTie(), glyph: "‿", shortcut: "T", run: "tie" },
  { label: () => m.cmdInsertBeat(), glyph: "+𝄽", shortcut: "Insert", run: "insertBeat" },
  { label: () => m.cmdDeleteBeat(), glyph: "×", shortcut: "Shift+Delete", run: "deleteBeat" },
];

const DYNAMICS = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"];

const notes: Item[] = [
  ...[1, 2, 3, 4].map(
    (n): Item => ({
      label: () => ({ 1: m.cmdVoice1(), 2: m.cmdVoice2(), 3: m.cmdVoice3(), 4: m.cmdVoice4() })[n as 1 | 2 | 3 | 4],
      glyph: `V${n}`,
      shortcut: `Ctrl+${n}`,
      run: `voice${n}`,
    }),
  ),
  ...DYNAMICS.map(
    (name, a): Item => ({
      label: () => m.paletteDynamic({ name }),
      glyph: name,
      run: { code: "SetDynamic", a },
    }),
  ),
];

const fx = (id: string, label: () => string, glyph: string, shortcut: string): Item => ({ label, glyph, shortcut, run: id });

const effects: Item[] = [
  fx("palmMute", () => m.cmdPalmMute(), "PM", "P"),
  fx("letRing", () => m.cmdLetRing(), "LR", "I"),
  fx("deadNote", () => m.cmdDeadNote(), "x", "X"),
  fx("ghostNote", () => m.cmdGhostNote(), "( )", "G"),
  fx("vibrato", () => m.cmdVibrato(), "~", "W"),
  fx("hammerPull", () => m.cmdHammerPull(), "H/P", "H"),
  fx("slide", () => m.cmdSlide(), "/", "S"),
  fx("bend", () => m.cmdBend(), "↗", "B"),
  fx("accent", () => m.cmdAccent(), ">", "A"),
  fx("harmonic", () => m.cmdHarmonic(), "◇", "O"),
  fx("tremoloPicking", () => m.cmdTremoloPicking(), "≡", "K"),
  fx("strokeDown", () => m.cmdStrokeDown(), "⊓", "D"),
  fx("strokeUp", () => m.cmdStrokeUp(), "∨", "U"),
];

const bars: Item[] = [
  { label: () => m.cmdInsertBar(), glyph: "+|", shortcut: "Ctrl+Insert", run: "insertBar" },
  { label: () => m.cmdDeleteBar(), glyph: "×|", shortcut: "Ctrl+Delete", run: "deleteBar" },
  { label: () => m.cmdDuplicate(), glyph: "⧉", shortcut: "Ctrl+D", run: "duplicate" },
];

const other: Item[] = [
  { label: () => m.cmdCopy(), glyph: "⎘", shortcut: "Ctrl+C", run: "copy" },
  { label: () => m.cmdCut(), glyph: "✂", shortcut: "Ctrl+X", run: "cut" },
  { label: () => m.cmdPaste(), glyph: "⎗", shortcut: "Ctrl+V", run: "paste" },
  { label: () => m.cmdPasteInsert(), glyph: "⎗+", shortcut: "Ctrl+Shift+V", run: "pasteInsert" },
  { label: () => m.cmdPasteMerge(), glyph: "⎗∪", shortcut: "Ctrl+M", run: "pasteMerge" },
  { label: () => m.cmdUndo(), glyph: "↶", shortcut: "Ctrl+Z", run: "undo" },
  { label: () => m.cmdRedo(), glyph: "↷", shortcut: "Ctrl+Y", run: "redo" },
];

let registered = false;

/** Registers the palette's sections; `handle` runs what the buttons ask for. */
export function registerEditPalette(handle: EditorHandle): void {
  editor = handle;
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
  add("edit.notes", "note", 10, notes);
  add("edit.effects", "effects", 10, effects);
  add("edit.bars", "bar", 10, bars);
  add("edit.other", "other", 10, other);
}
