// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The tips at the bottom left (issue #723): which keys and mouse gestures to suggest for
// where the pointer or the focus is. Every tip names something that works there; a tip whose
// key the user has removed is left out.

import type { StatusInfo } from "../bridge/api";
import { m } from "../i18n";

/** A place that has tips of its own. */
export type TipContext =
  | "fretted"
  | "drums"
  | "pitched"
  | "endSlot"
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
  | "automationPoint"
  | "automationLane"
  | "drumTiles"
  | "songTab"
  | "panelTab"
  | "zoom"
  | "play"
  | "mixerKeys"
  | "trackListKeys"
  | "drumGridKeys"
  | "panelKeys";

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
  [".drumgrid-canvas", "drumTiles"],
  [".song-tab", "songTab"],
  [".dv-tab", "panelTab"],
  ["#zoom-in, #zoom-out, #zoom-level", "zoom"],
  ["#play, #stop", "play"],
];

/** Where the keyboard focus is, for the panels with keys of their own. */
export const FOCUS: ReadonlyArray<readonly [string, TipContext]> = [
  [".console", "mixerKeys"],
  [".overview", "trackListKeys"],
  [".drumgrid", "drumGridKeys"],
  [".inspector", "panelKeys"],
];

/** What the score offers at the cursor or for the selection. */
export function scoreContext(info: StatusInfo | null): TipContext {
  if (info?.selection) return "selection";
  if (info?.cursor && info.cursor.beat === null) return "endSlot";
  return info?.track?.kind ?? "fretted";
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
      case "endSlot":
        return [keyed(["digits"], (keys) => m.tipAddBeat({ keys })), keyed(["confirmRest"], (keys) => m.tipAddRest({ keys }))];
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
      case "automationPoint":
        return [m.tipDragPoint(), m.tipPointShape(), keyed(["deleteNote"], (keys) => m.tipRemovePoint({ keys }))];
      case "automationLane":
        return [m.tipAddPoint(), m.tipFreePoint({ keys: shift })];
      case "drumTiles":
        return [m.tipHit(), m.tipAccent({ keys: shift }), m.tipDragTiles()];
      case "songTab":
        return [m.tipCloseTab(), m.tipReorderTabs()];
      case "panelTab":
        return [m.tipMovePanel(), m.tipPanelMenu()];
      case "zoom":
        return [m.tipWheelZoom({ keys: mark("Ctrl") }), keyed(["zoomReset"], (keys) => m.tipZoomReset({ keys }))];
      case "play":
        return [keyed(["play"], (keys) => m.tipPlayPause({ keys })), keyed(["playOrStop"], (keys) => m.tipPlayStop({ keys }))];
      case "mixerKeys":
        return [keyed(["mixerFader"], (keys) => m.tipSetFader({ keys })), keyed(["mixerLeave"], (keys) => m.tipBackToScore({ keys }))];
      case "trackListKeys":
        return [
          keyed(["trackMove"], (keys) => m.tipMove({ keys })),
          keyed(["trackShow"], (keys) => m.tipShowHide({ keys })),
          keyed(["trackLeave"], (keys) => m.tipBackToScore({ keys })),
        ];
      case "drumGridKeys":
        return [
          keyed(["gridMove"], (keys) => m.tipMove({ keys })),
          keyed(["gridToggle"], (keys) => m.tipSetHit({ keys })),
          keyed(["gridTriplet"], (keys) => m.tipTriplets({ keys })),
        ];
      case "panelKeys":
        return [
          keyed(["paletteButtons"], (keys) => m.tipMove({ keys })),
          keyed(["palettePress"], (keys) => m.tipPress({ keys })),
          keyed(["paletteLeave"], (keys) => m.tipBackToScore({ keys })),
        ];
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
