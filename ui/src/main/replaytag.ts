// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What is drawn at the place an undo or redo went to (#863): a ring that fades, and, unless it is
// switched off in the settings, a small tag beside it that says what was undone and offers the
// way back.

import "./replaytag.css";
import type { ReplayInfo, StepKind } from "../bridge/api";
import { m } from "../i18n";
import { iconSvg } from "../icon";
import { shortcutLabel } from "../shortcuts";
import { dbText, panText } from "../tracks";
import { besidePlace, type Box } from "./replayplace";

/** How long the tag stays by itself. */
const TAG_MS = 6000;
/** The ring's animation (replaytag.css). */
const RING_MS = 2000;

const WHAT: Record<StepKind, () => string> = {
  beatProperties: m.replayWhatBeatProperties,
  duration: m.replayWhatDuration,
  insertBeats: m.replayWhatInsertBeats,
  noteEffects: m.replayWhatNoteEffects,
  tie: m.replayWhatTie,
  pitch: m.replayWhatPitch,
  moveNote: m.replayWhatMoveNote,
  removeNotes: m.replayWhatRemoveNotes,
  deleteBeats: m.replayWhatDeleteBeats,
  addNotes: m.replayWhatAddNotes,
  chord: m.replayWhatChord,
  simile: m.replayWhatSimile,
  clef: m.replayWhatClef,
  tempo: m.replayWhatTempo,
  automation: m.replayWhatAutomation,
  pan: m.replayWhatPan,
  volume: m.replayWhatVolume,
  strip: m.replayWhatStrip,
  inputGain: m.replayWhatInputGain,
  polarity: m.replayWhatPolarity,
  send: m.replayWhatSend,
  output: m.replayWhatOutput,
  bypass: m.replayWhatBypass,
  amp: m.replayWhatAmp,
  knobs: m.replayWhatKnobs,
  moveInsert: m.replayWhatMoveInsert,
  inserts: m.replayWhatInserts,
  bus: m.replayWhatBus,
  sound: m.replayWhatSound,
  songInfo: m.replayWhatSongInfo,
  style: m.replayWhatStyle,
  groove: m.replayWhatGroove,
  section: m.replayWhatSection,
  barProperties: m.replayWhatBarProperties,
  timeSignature: m.replayWhatTimeSignature,
  meter: m.replayWhatMeter,
  moveBars: m.replayWhatMoveBars,
  insertBars: m.replayWhatInsertBars,
  deleteBars: m.replayWhatDeleteBars,
  capo: m.replayWhatCapo,
  tuning: m.replayWhatTuning,
  drumLanes: m.replayWhatDrumLanes,
  trackProperty: m.replayWhatTrackProperty,
  staves: m.replayWhatStaves,
  instrument: m.replayWhatInstrument,
  moveTrack: m.replayWhatMoveTrack,
  addTrack: m.replayWhatAddTrack,
  removeTrack: m.replayWhatRemoveTrack,
};

/** What a step changed and where: "new notes, Guitar". */
export function stepText({ kind, knobs }: { kind: StepKind; knobs: string[] }, track: string | null): string {
  const what = knobs.length === 1 && knobs[0] ? m.replayWhatKnob({ name: knobs[0] }) : WHAT[kind]();
  return track === null ? what : m.replayOnTrack({ what, track });
}

/** The values of a replay for people, or null if it isn't one value. */
function values(replay: ReplayInfo): [string, string] | null {
  if (!replay.values) return null;
  const text = ["volume", "inputGain", "send"].includes(replay.kind) ? dbText : replay.kind === "pan" ? panText : String;
  return [text(replay.values[0]), text(replay.values[1])];
}

export interface ReplayMark {
  /** The document the place is in (a pop-out window has its own). */
  doc: Document;
  box: Box;
  /** What the tag stays off besides the place (the rest of the staff). */
  around?: Box | null;
  ring: boolean;
  /** The tag, or null for the ring alone. */
  tag: { replay: ReplayInfo; track: string | null; onBack: () => void } | null;
}

export function createReplayMarks() {
  let hide: () => void = () => undefined;

  function ringAt(doc: Document, box: Box): HTMLElement {
    const ring = doc.createElement("div");
    ring.className = "replay-ring";
    ring.setAttribute("aria-hidden", "true");
    ring.style.left = `${box.left - 5}px`;
    ring.style.top = `${box.top - 5}px`;
    ring.style.width = `${box.right - box.left + 10}px`;
    ring.style.height = `${box.bottom - box.top + 10}px`;
    return ring;
  }

  function tagOf(doc: Document, { replay, track, onBack }: NonNullable<ReplayMark["tag"]>): HTMLElement {
    const tag = doc.createElement("div");
    tag.className = "replay-tag";
    tag.setAttribute("role", "status");
    const icon = doc.createElement("span");
    icon.className = "replay-icon";
    icon.innerHTML = iconSvg(replay.undone ? "undo-2" : "redo-2");
    const text = doc.createElement("span");
    text.className = "replay-text";
    const done = doc.createElement("b");
    done.textContent = replay.undone ? m.replayUndone() : m.replayRedone();
    text.append(done, ` ${stepText(replay, track)}`);
    if (replay.also > 0) text.append(` ${replay.also === 1 ? m.replayAndOne() : m.replayAndMore({ count: replay.also })}`);
    tag.append(icon, text);
    const both = values(replay);
    if (both) {
      const change = doc.createElement("span");
      change.className = "replay-values";
      const from = doc.createElement("s");
      from.textContent = both[0];
      const to = doc.createElement("b");
      to.textContent = both[1];
      change.append(from, " → ", to);
      tag.append(change);
    }
    const back = doc.createElement("button");
    back.type = "button";
    back.className = "replay-back";
    // Not in the tab order: the key it names does the same from everywhere.
    back.tabIndex = -1;
    const key = doc.createElement("kbd");
    key.textContent = shortcutLabel(replay.undone ? "redo" : "undo");
    back.append(replay.undone ? m.redo() : m.undo(), " ", key);
    // The focus stays on the place.
    back.addEventListener("mousedown", (event) => event.preventDefault());
    back.addEventListener("click", onBack);
    tag.append(back);
    return tag;
  }

  /** Puts the tag beside the place and keeps it in the window. */
  function placeTag(tag: HTMLElement, box: Box, around: Box): void {
    const view = tag.ownerDocument.defaultView ?? window;
    const zoom = Number(getComputedStyle(tag.ownerDocument.documentElement).getPropertyValue("--ui-zoom")) || 1;
    const { width, height } = tag.getBoundingClientRect();
    const at = besidePlace(box, width, height, { width: view.innerWidth, height: view.innerHeight }, around);
    tag.style.left = `${at.left / zoom}px`;
    tag.style.top = `${at.top / zoom}px`;
  }

  return {
    /** Takes away what is shown. */
    clear: () => hide(),
    show({ doc, box, around, ring, tag }: ReplayMark): void {
      hide();
      const timers: ReturnType<typeof setTimeout>[] = [];
      const shown: HTMLElement[] = [];
      const add = (element: HTMLElement) => {
        shown.push(element);
        doc.body.append(element);
      };
      const watched = [...new Set([document, doc])];
      const dismiss = (event: Event) => {
        if (event instanceof KeyboardEvent || event.type === "keydown") {
          // Holding Ctrl for the next Ctrl+Z leaves it there.
          if (["Control", "Shift", "Alt", "Meta", "AltGraph"].includes((event as KeyboardEvent).key)) return;
        } else if ((event.target as Element | null)?.closest?.(".replay-back")) return;
        hide();
      };
      hide = () => {
        hide = () => undefined;
        timers.forEach(clearTimeout);
        for (const element of shown) element.remove();
        for (const d of watched) for (const type of ["keydown", "pointerdown", "wheel"]) d.removeEventListener(type, dismiss, true);
      };
      if (ring) {
        const element = ringAt(doc, box);
        add(element);
        timers.push(setTimeout(() => element.remove(), RING_MS));
      }
      if (tag) {
        const element = tagOf(doc, tag);
        add(element);
        placeTag(element, box, around ?? box);
        let timer = setTimeout(() => hide(), TAG_MS);
        const here = hide;
        // It stays while the pointer is on the button.
        const back = element.querySelector(".replay-back");
        back?.addEventListener("pointerenter", () => clearTimeout(timer));
        back?.addEventListener("pointerleave", () => {
          timer = setTimeout(() => hide === here && hide(), TAG_MS / 2);
        });
        timers.push(timer);
      }
      for (const d of watched) for (const type of ["keydown", "pointerdown", "wheel"]) d.addEventListener(type, dismiss, { capture: true, passive: true });
    },
  };
}
