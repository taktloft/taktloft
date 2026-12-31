// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The tips at the bottom left (issue #723): which keys and mouse gestures to suggest for
// where the pointer or the focus is, at most four at a time. A tip names something that works
// on that very control; one whose key the user has removed is left out.

import type { StatusInfo } from "../bridge/api";
import { m } from "../i18n";

/** A place that has tips of its own. */
export type TipContext =
  | "fretted"
  | "drums"
  | "pitched"
  | "grace"
  | "graceDrums"
  | "gracePitched"
  | "endSlot"
  | "endSlotDrums"
  | "endSlotPitched"
  | "selection"
  | "knob"
  | "ampKnob"
  | "fader"
  | "trackVolume"
  | "metronomeVolume"
  | "settingRange"
  | "overviewName"
  | "overviewCells"
  | "overviewResize"
  | "instrument"
  | "automationPoint"
  | "automationLane"
  | "drumTiles"
  | "drumSelection"
  | "drumTilesSelect"
  | "drumTilesPaint"
  | "songTab"
  | "panelTab"
  | "zoom"
  | "play"
  | "faderKeys"
  | "panKeys"
  | "overviewNameKeys"
  | "overviewEyeKeys"
  | "trackListKeys"
  | "drumGridKeys"
  | "paletteKeys"
  | "field"
  | "panel";

/** What the pointer rests on, most particular first. The score itself is not listed: over it
 * the tips follow the cursor and the selection. */
export const HOVER: ReadonlyArray<readonly [string, TipContext]> = [
  [".amp-knob .knob", "ampKnob"],
  [".knob", "knob"],
  [".fader-input", "fader"],
  [".track-volume", "trackVolume"],
  ["#metronome-volume", "metronomeVolume"],
  [".setting-range input", "settingRange"],
  [".ov-resize", "overviewResize"],
  [".ov-name", "overviewName"],
  [".ov-track .ov-cells", "overviewCells"],
  [".au-point", "automationPoint"],
  [".au-svg", "automationLane"],
  [".drumgrid-canvas[data-grab]", "drumSelection"],
  ['.drumgrid[data-mode="select"] .drumgrid-canvas', "drumTilesSelect"],
  ['.drumgrid[data-mode="paint"] .drumgrid-canvas', "drumTilesPaint"],
  [".drumgrid-canvas", "drumTiles"],
  [".instrument-main svg", "instrument"],
  [".song-tab", "songTab"],
  [".dv-tab", "panelTab"],
  ["#zoom-in, #zoom-out, #zoom-level", "zoom"],
  ["#play, #stop", "play"],
];

/** Where the keyboard focus is, most particular first: what the keys do depends on the
 * control, not only on the panel. The score is not listed. */
export const FOCUS: ReadonlyArray<readonly [string, TipContext]> = [
  [".console .fader-input", "faderKeys"],
  [".console .knob", "panKeys"],
  [".overview .ov-name", "overviewNameKeys"],
  [".overview .ov-eye", "overviewEyeKeys"],
  [".track-list", "trackListKeys"],
  // Keys typed here go into the field, so there is nothing to suggest.
  ["input, select, textarea, [contenteditable='true']", "field"],
  [".drumgrid", "drumGridKeys"],
  ['.inspector [role="toolbar"]', "paletteKeys"],
  [".console, .overview, .inspector, .settings, .auto, .instrument, .tuner", "panel"],
];

/** What the score offers at the cursor or for the selection. */
export function scoreContext(info: StatusInfo | null): TipContext {
  if (info?.selection) return "selection";
  const kind = info?.track?.kind ?? "fretted";
  if (info?.cursor && info.cursor.beat === null) return kind === "drums" ? "endSlotDrums" : kind === "pitched" ? "endSlotPitched" : "endSlot";
  if (info?.cursor?.grace) return kind === "drums" ? "graceDrums" : kind === "pitched" ? "gracePitched" : "grace";
  return kind;
}

/** A command's key as a tip names it: all its arrows ("← →"), both page keys, else its first key. */
export function tipKey(labels: readonly string[]): string {
  const arrows = labels.filter((label) => /^[←↑→↓]$/.test(label));
  if (arrows.length > 1) return arrows.join(" ");
  // "Page up", "Page down"; "Bild ↑", "Bild ↓".
  const pages = labels.filter((label) => /^(Page|Bild) /.test(label));
  return pages.length > 1 ? pages.join(" / ") : (labels[0] ?? "");
}

// A key's name is marked in the text, so the bar can draw it as a key.
const OPEN = "\u0001";
const CLOSE = "\u0002";

/** `key(id)` is the command's key as the user has it, "" without one. */
export function tipText(context: TipContext, key: (id: string) => string): string {
  const mark = (label: string) => `${OPEN}${label}${CLOSE}`;
  /** A clause that names keys; null if one of its commands has none. */
  const keyed = (ids: string[], text: (keys: string) => string): string | null => {
    const labels = ids.map(key);
    return labels.every((l) => l !== "") ? text(labels.map(mark).join(" ")) : null;
  };
  const shift = mark("Shift");
  const grace = () => [
    keyed(["durationShorter", "durationLonger"], (keys) => m.tipNoteValue({ keys })),
    keyed(["graceNote"], (keys) => m.tipNormalNote({ keys })),
  ];
  const velocity = () => keyed(["gridVelocity"], (keys) => m.tipVelocity({ keys }));
  const back = () => keyed(["paletteLeave"], (keys) => m.tipBackToScore({ keys }));
  const clauses: Array<string | null> = (() => {
    switch (context) {
      case "fretted":
        return [
          keyed(["digits"], (keys) => m.tipFret({ keys })),
          keyed(["rest"], (keys) => m.tipRest({ keys })),
          keyed(["extendRight"], (keys) => m.tipSelect({ keys })),
          m.tipSelectBar(),
        ];
      case "drums":
        return [
          keyed(["digits"], (keys) => m.tipDrumNumber({ keys })),
          keyed(["drumGrid"], (keys) => m.tipDrumGrid({ keys })),
          keyed(["extendRight"], (keys) => m.tipSelect({ keys })),
        ];
      case "pitched":
        return [
          m.tipStaffDoubleClick(),
          keyed(["rest"], (keys) => m.tipRest({ keys })),
          keyed(["extendRight"], (keys) => m.tipSelect({ keys })),
        ];
      case "grace":
        return [keyed(["digits"], (keys) => m.tipFret({ keys })), ...grace()];
      case "graceDrums":
        return [keyed(["digits"], (keys) => m.tipDrumNumber({ keys })), ...grace()];
      case "gracePitched":
        return grace();
      case "endSlot":
        return [keyed(["digits"], (keys) => m.tipAddBeat({ keys })), keyed(["confirmRest"], (keys) => m.tipAddRest({ keys }))];
      case "endSlotDrums":
        return [keyed(["digits"], (keys) => m.tipAddDrumBeat({ keys })), keyed(["confirmRest"], (keys) => m.tipAddRest({ keys }))];
      case "endSlotPitched":
        return [m.tipStaffDoubleClick(), keyed(["confirmRest"], (keys) => m.tipAddRest({ keys }))];
      case "selection":
        return [
          keyed(["copy"], (keys) => m.tipCopy({ keys })),
          keyed(["deleteNote"], (keys) => m.tipDelete({ keys })),
          keyed(["loop"], (keys) => m.tipLoop({ keys })),
          m.tipDragEdge(),
        ];
      case "knob":
        return [m.tipTypeValue(), m.tipCentre(), m.tipFineDrag({ keys: shift })];
      case "ampKnob":
        return [m.tipDragUpDown(), m.tipPresetValue()];
      case "fader":
        return [m.tipTypeValue(), m.tipZeroDb(), m.tipFineDrag({ keys: shift })];
      case "trackVolume":
        return [m.tipTypeValue(), m.tipZeroDb()];
      case "metronomeVolume":
        return [m.tipZeroDb()];
      case "settingRange":
        return [m.tipReset()];
      case "overviewName":
        return [m.tipGoToTrack(), m.tipTrackMenu()];
      case "overviewCells":
        return [m.tipDragBars(), m.tipDoubleClickBar()];
      case "overviewResize":
        return [m.tipDragNames(), m.tipReset()];
      case "instrument":
        return [m.tipInstrument()];
      case "automationPoint":
        return [
          m.tipDragPoint(),
          m.tipPointShape(),
          keyed(["deleteNote"], (keys) => m.tipRemovePoint({ keys })),
        ];
      case "automationLane":
        return [m.tipAddPoint(), m.tipFreePoint({ keys: shift })];
      case "drumTiles":
        return [m.tipAccent({ keys: shift }), m.tipGhost({ keys: mark("Alt") }), velocity(), m.tipDragTiles()];
      case "drumSelection":
        return [m.tipMoveSelection(), m.tipCopySelection({ keys: mark("Ctrl") }), m.tipRepeatSelection(), velocity()];
      case "drumTilesSelect":
        return [m.tipDragTiles(), m.tipSelectTo({ keys: shift }), velocity(), keyed(["gridSingleMode"], (keys) => m.tipEnterHits({ keys }))];
      case "drumTilesPaint":
        return [m.tipPaint(), m.tipAccent({ keys: shift }), m.tipGhost({ keys: mark("Alt") }), velocity()];
      case "songTab":
        return [m.tipCloseTab(), m.tipReorderTabs()];
      case "panelTab":
        return [m.tipMovePanel(), m.tipPanelMenu()];
      case "zoom":
        return [m.tipWheelZoom({ keys: mark("Ctrl") }), keyed(["zoomReset"], (keys) => m.tipZoomReset({ keys }))];
      case "play":
        return [keyed(["play"], (keys) => m.tipPlayPause({ keys })), keyed(["playOrStop"], (keys) => m.tipPlayStop({ keys }))];
      case "faderKeys":
        return [keyed(["mixerFader"], (keys) => m.tipSetFader({ keys })), keyed(["mixerLeave"], (keys) => m.tipBackToScore({ keys }))];
      case "panKeys":
        return [keyed(["mixerPan"], (keys) => m.tipSetPan({ keys })), keyed(["mixerLeave"], (keys) => m.tipBackToScore({ keys }))];
      case "overviewNameKeys":
        return [keyed(["palettePress"], (keys) => m.tipGoToTrackKey({ keys })), back()];
      case "overviewEyeKeys":
        return [keyed(["palettePress"], (keys) => m.tipShowHide({ keys })), back()];
      case "trackListKeys":
        return [
          keyed(["trackMove"], (keys) => m.tipMove({ keys })),
          keyed(["trackShow"], (keys) => m.tipShowOnly({ keys })),
          keyed(["trackLeave"], (keys) => m.tipBackToScore({ keys })),
        ];
      case "drumGridKeys":
        return [
          keyed(["gridToggle"], (keys) => m.tipSetHit({ keys })),
          m.tipDrumLetters({ keys: mark("K S H …") }),
          velocity(),
          m.tipMoveHits({ keys: mark("Alt") }),
        ];
      case "paletteKeys":
        return [
          keyed(["paletteButtons"], (keys) => m.tipMove({ keys })),
          keyed(["palettePress"], (keys) => m.tipPress({ keys })),
          back(),
        ];
      case "panel":
        return [back()];
      case "field":
        return [];
    }
  })();
  return clauses.filter((c): c is string => c !== null).join(" · ");
}

/** The text in pieces: plain words and keys. */
export function tipParts(text: string): Array<{ text: string; key: boolean }> {
  return text
    .split(new RegExp(`(${OPEN}[^${CLOSE}]*${CLOSE})`))
    .filter((piece) => piece !== "")
    .map((piece) => (piece.startsWith(OPEN) ? { text: piece.slice(1, -1), key: true } : { text: piece, key: false }));
}
