// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Where a change was made (#863): the control the user had in hand, remembered so that it is found
// again after its panel was closed, drawn anew or scrolled; which panel an undone change belongs
// to; and where the tag beside it goes.

import { type EditTab, editTab } from "../app/edit-tab";
import type { ReplayInfo, StepKind } from "../bridge/api";

/** The place that isn't a panel of its own: the track names beside the score. */
export const HEADERS = "headers";
export const SCORE = "score";

/** A control, and how to find it (or the one drawn in its place) again. */
export interface Origin {
  /** The panel's id, `HEADERS`, or `SCORE`. */
  panel: string;
  element: WeakRef<HTMLElement>;
  /** The section of the Edit panel it is in. */
  section: string | null;
  /** The track of the row or strip it is in, if that is marked with one. */
  track: string | null;
  signature: string;
  /** Which one of those with this signature, in the panel or the track's row. */
  index: number;
  /** The Edit panel's tab. */
  tab: EditTab | null;
}

const CONTROL = "button, input, select, textarea, summary, a[href], [role], [contenteditable], [tabindex]";

function signature(element: Element): string {
  const attribute = (name: string) => element.getAttribute(name) ?? "";
  const section = element.closest("[data-section]")?.getAttribute("data-section") ?? "";
  const setting = element.closest("[data-setting]")?.getAttribute("data-setting") ?? "";
  // What stands for an object of the song (a point of an automation lane) is that object, whose
  // name says where it is now.
  const name = attribute("data-id") || attribute("aria-label") || attribute("name") || element.classList[0] || "";
  return [element.tagName, attribute("role"), name, section, setting].join("|");
}

/** The controls in `root` with this signature, in the order of the page. */
const alike = (root: Element, wanted: string): HTMLElement[] =>
  [...root.querySelectorAll<HTMLElement>(CONTROL)].filter((e) => signature(e) === wanted);

export const inDialog = (target: Element | null): boolean => !!target?.closest?.('dialog, [role="dialog"]');

/** The origin a press or key on `target` stands for: null outside every panel, undefined in what
 * only belongs to a control elsewhere (a dialog, a menu), which stays the origin. */
export function originOf(target: Element | null): Origin | null | undefined {
  if (!target?.closest) return undefined;
  if (target.closest('dialog, [role="dialog"], [role="menu"], [role="listbox"], [popover], .message-stack, .replay-tag')) return undefined;
  const root = target.closest<HTMLElement>(".track-headers, .tl-panel");
  if (!root) return null;
  const headers = root.classList.contains("track-headers");
  const control = target.closest<HTMLElement>(CONTROL);
  const element = control && root.contains(control) ? control : root;
  const row = element.closest<HTMLElement>("[data-track]");
  const wanted = signature(element);
  const panel = headers ? HEADERS : (root.dataset.panel ?? "");
  return {
    panel,
    element: new WeakRef(element),
    section: element.closest<HTMLElement>("[data-section]")?.dataset.section ?? null,
    track: row && root.contains(row) ? (row.dataset.track ?? null) : null,
    signature: wanted,
    index: Math.max(0, alike(row && root.contains(row) ? row : root, wanted).indexOf(element)),
    tab: panel === "inspector" ? editTab() : null,
  };
}

const drawn = (element: HTMLElement): boolean => element.isConnected && element.getClientRects().length > 0;

/** The origin's control as it is drawn now in `root`, or null. */
export function findOrigin(origin: Origin, root: Element): HTMLElement | null {
  const element = origin.element.deref();
  if (element && drawn(element) && root.contains(element)) return element;
  // The headers have a cell per system: the first that is drawn.
  const rows = origin.track === null ? [root] : [...root.querySelectorAll(`[data-track="${CSS.escape(origin.track)}"]`)];
  for (const row of rows) {
    const found = alike(row, origin.signature)[origin.index];
    if (found && drawn(found)) return found;
  }
  return null;
}

/** The sections of the Edit panel that hold a setting, and the controls of the mixer. */
const CONTROLS: Partial<Record<StepKind, string>> = {
  volume: '.fader-block [role="slider"]:not(.knob), [role="slider"]:not(.knob), input[type="range"]',
  pan: ".fader-block .knob, .knob",
  inputGain: ".input-stage .knob",
  polarity: ".input-stage .phase",
  send: ".send-open, .send-wide input",
  output: '[data-flow="output"] button, [data-flow="output"] select',
  bypass: ".rack-power, .insert-rack",
  amp: ".rack-name, .insert-rack",
  knobs: ".rack-instrument .rack-name, .rack-name, .insert-rack",
  moveInsert: ".rack-name, .insert-rack",
  inserts: ".rack-add, .rack-more",
  bus: ".scribble",
  strip: ".scribble",
  songInfo: '[data-section="song.info"] input',
  capo: '[data-section="track.tuning"]',
  tuning: '[data-section="track.tuning"]',
  trackProperty: '[data-section="track.info"]',
  instrument: '[data-section="track.info"]',
};

/** What is changed on a channel of the mixer, in a strip or a row with its number. */
export const IN_MIXER: ReadonlySet<StepKind> = new Set([
  "volume",
  "pan",
  "strip",
  "inputGain",
  "polarity",
  "send",
  "output",
  "bypass",
  "amp",
  "knobs",
  "moveInsert",
  "inserts",
  "bus",
]);

/** The control in `panel` that stands for what a replay changed, if there is one. */
export function homeControl(panel: Element, replay: Pick<ReplayInfo, "kind" | "track" | "master" | "bus">): HTMLElement | null {
  const selector = CONTROLS[replay.kind];
  if (!selector) return null;
  const channel = IN_MIXER.has(replay.kind) ? (replay.bus ?? replay.track) : null;
  const row = channel === null ? null : panel.querySelector(`[data-track="${channel}"]`);
  // A bus that is gone again has no strip; the Edit panel has one channel, without its number.
  const home = replay.master ? panel.querySelector(".master-strip") : (row ?? (replay.bus === null ? panel : null));
  if (!home) return null;
  // The first that is drawn of those meant: what stands for it in a narrow strip comes last.
  for (const wanted of [...selector.split(", "), ".scribble"]) {
    const found = [...home.querySelectorAll<HTMLElement>(wanted)].find(drawn);
    if (found) return found;
    if (!IN_MIXER.has(replay.kind)) break;
  }
  return null;
}

/** What stands for the insert a replay changed, in the rack on its strip. */
export function insertControl(panel: Element, replay: Pick<ReplayInfo, "kind" | "insert">): HTMLElement | null {
  if (replay.insert === null || !IN_MIXER.has(replay.kind)) return null;
  const control = replay.kind === "bypass" ? ".rack-power" : ".rack-name";
  const found = [...panel.querySelectorAll<HTMLElement>(`[data-insert="${replay.insert}"] ${control}`)].find(drawn);
  return found ?? null;
}

/** Where changes that can't be seen in the score are made, if it isn't known where one was: a
 * panel, and the tab of the Edit panel. */
const HOME: Partial<Record<StepKind, { panel: string; tab?: EditTab }>> = {
  volume: { panel: "mixer" },
  pan: { panel: "mixer" },
  strip: { panel: "mixer" },
  inputGain: { panel: "mixer" },
  polarity: { panel: "mixer" },
  send: { panel: "mixer" },
  output: { panel: "mixer" },
  bypass: { panel: "mixer" },
  amp: { panel: "mixer" },
  knobs: { panel: "mixer" },
  moveInsert: { panel: "mixer" },
  inserts: { panel: "mixer" },
  bus: { panel: "mixer" },
  sound: { panel: "inspector", tab: "track" },
  songInfo: { panel: "inspector", tab: "song" },
  style: { panel: "pagestyle" },
  automation: { panel: "automation" },
  capo: { panel: "inspector", tab: "track" },
  tuning: { panel: "inspector", tab: "track" },
  drumLanes: { panel: "drumgrid" },
  trackProperty: { panel: "inspector", tab: "track" },
  staves: { panel: "inspector", tab: "track" },
  instrument: { panel: "inspector", tab: "track" },
};

/** Where an undone change is shown: null for the score, else a panel (and the control in it). */
export function destination(
  replay: Pick<ReplayInfo, "kind">,
  origin: Origin | null,
): { panel: string; tab: EditTab | null; origin: Origin | null } | null {
  // A tempo stands in the score too: it is shown where it was changed.
  const tempo = replay.kind === "tempo" && origin?.panel === "automation";
  const home = tempo ? { panel: "automation" } : HOME[replay.kind];
  if (!home) return null;
  // Turned in the plugin's own window, whatever was in hand in Taktloft's.
  if (replay.kind === "knobs") origin = null;
  if (origin && origin.panel !== SCORE && origin.panel !== "") return { panel: origin.panel, tab: origin.tab, origin };
  return { panel: home.panel, tab: home.tab ?? null, origin: null };
}

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** The gap between the tag and the place, and to the window's edges. */
const GAP = 12;
const EDGE = 4;

/** Where a tag of `width` × `height` goes beside `place`, in a window of `room`: below it, else
 * above, right or left of it, always inside the window; where nothing is free, where it covers
 * the least of the place, and then of `around`, what it had better stay off as well. */
export function besidePlace(place: Box, width: number, height: number, room: { width: number; height: number }, around: Box = place): { left: number; top: number } {
  const inside = (left: number, top: number) => ({
    left: Math.max(EDGE, Math.min(left, room.width - width - EDGE)),
    top: Math.max(EDGE, Math.min(top, room.height - height - EDGE)),
  });
  const spots = [
    inside(place.left, around.bottom + GAP),
    inside(place.left, around.top - GAP - height),
    inside(place.right + GAP, place.top),
    inside(place.left - GAP - width, place.top),
    // Next to the place itself, where above and below the rest around it is no room.
    inside(place.left, place.bottom + GAP),
    inside(place.left, place.top - GAP - height),
  ];
  const covered = ({ left, top }: { left: number; top: number }, box: Box) =>
    Math.max(0, Math.min(left + width, box.right) - Math.max(left, box.left)) *
    Math.max(0, Math.min(top + height, box.bottom) - Math.max(top, box.top));
  const worse = (a: { left: number; top: number }, b: { left: number; top: number }) =>
    covered(a, place) - covered(b, place) || covered(a, around) - covered(b, around);
  return spots.reduce((best, spot) => (worse(spot, best) < 0 ? spot : best));
}
