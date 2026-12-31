// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track list (the first Solid component): one row per track, choosing which tracks the
// score shows. Click shows only that track, Ctrl+click adds or removes one, Shift+click adds
// a range; "Show all" brings back every track. Which tracks are shown has nothing to do with
// which are heard: that is the mixer panel (mixer/), which also shows the plugin inserts.

import { createSignal, For, type JSX } from "solid-js";
import { m } from "./i18n";
import type { TrackInfo } from "./bridge/protocol";

import { VOLUME_MIN as MIN_DB } from "./levels";

/** A level for people: "-3.5 dB", "+2.0 dB", "-∞ dB" at the bottom. */
export function dbText(db: number): string {
  if (db <= MIN_DB) return m.mixSilence();
  return m.mixDecibels({ db: `${db > 0 ? "+" : db < 0 ? "−" : ""}${Math.abs(db).toFixed(1)}` });
}

export function panText(pan: number): string {
  const amount = Math.round(Math.abs(pan) * 100);
  if (amount === 0) return m.mixPanCentre();
  return pan < 0 ? m.mixPanLeft({ amount }) : m.mixPanRight({ amount });
}

export type InstrumentType = "guitar" | "bass" | "drums" | "keys" | "voice" | "other";

/** What kind of instrument a track is, from its kind and General MIDI program. Not from its
 *  strings: every instrument but the drums has them (#553), a piano too. */
export function instrumentType(track: TrackInfo): InstrumentType {
  const program = track.program;
  if (track.instrument === 1) return "drums";
  if (program >= 32 && program <= 39) return "bass";
  if (program >= 24 && program <= 31) return "guitar";
  if (program <= 7 || (program >= 16 && program <= 23)) return "keys";
  if (program >= 52 && program <= 54) return "voice";
  return "other";
}

/** The kind of instrument in words, with the strings of a guitar or a bass ("Bass, 5 strings"). */
export function instrumentText(track: TrackInfo): string {
  const type = instrumentType(track);
  const name = typeLabel(type);
  const stringed = (type === "guitar" || type === "bass") && track.instrument === 0 && track.strings > 0;
  return stringed ? m.instrumentWithStrings({ instrument: name, strings: track.strings }) : name;
}

function typeLabel(type: InstrumentType): string {
  switch (type) {
    case "guitar":
      return m.instrumentGuitar();
    case "bass":
      return m.instrumentBass();
    case "drums":
      return m.instrumentDrums();
    case "keys":
      return m.instrumentKeys();
    case "voice":
      return m.instrumentVoice();
    case "other":
      return m.instrumentOther();
  }
}

/** Line icons on a 24-unit grid in the text colour, sharp at any pixel ratio. Functions:
 * a Solid element is one DOM node, which can only be in one place. */
const ICONS: Record<InstrumentType, () => JSX.Element> = {
  guitar: () => (
    <>
      <circle cx="8" cy="16" r="5" />
      <path d="M11.5 12.5 19 5M17.5 2.5l4 4" />
    </>
  ),
  bass: () => (
    <>
      <circle cx="7" cy="17" r="4" />
      <path d="M10 14 20.5 3.5M19 1.5l3.5 3.5" />
    </>
  ),
  drums: () => (
    <>
      <ellipse cx="12" cy="9" rx="8" ry="3" />
      <path d="M4 9v7c0 1.7 3.6 3 8 3s8-1.3 8-3V9M8 2l3 5M16 2l-3 5" />
    </>
  ),
  keys: () => (
    <>
      <rect x="3" y="5" width="18" height="14" rx="1.5" />
      <path d="M9 12v7M15 12v7M7.5 5v7h3V5M13.5 5v7h3V5" />
    </>
  ),
  voice: () => (
    <>
      <rect x="9" y="3" width="6" height="11" rx="3" />
      <path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" />
    </>
  ),
  other: () => (
    <>
      <path d="M9 18V5l11-2v13" />
      <circle cx="6" cy="18" r="3" />
      <circle cx="17" cy="16" r="3" />
    </>
  ),
};

export function Icon(props: { type: InstrumentType }) {
  return (
    <svg
      class="track-icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.7"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      {ICONS[props.type]()}
    </svg>
  );
}

export interface TrackListProps {
  tracks: () => TrackInfo[];
  /** Show only these tracks (sorted), or every track (null). */
  onShow: (tracks: number[] | null) => void | Promise<void>;
  /** A track was clicked or chosen with the keyboard (the inspector follows it). */
  onSelect?: (track: number) => void;
  /** Escape: back to the score. */
  onLeave: () => void;
}

type Choice = "only" | "toggle" | "range";

export function TrackList(props: TrackListProps) {
  const [active, setActive] = createSignal(0);
  let list: HTMLUListElement | undefined;
  /** Where a Shift range starts: the last track clicked without Shift. */
  let anchor = 0;
  const allShown = () => props.tracks().every((t) => t.shown);

  function choose(index: number, choice: Choice): void {
    const tracks = props.tracks();
    const shown = new Set(tracks.flatMap((t, i) => (t.shown ? [i] : [])));
    let next: Set<number>;
    if (choice === "only") {
      next = new Set([index]);
    } else if (choice === "toggle") {
      next = new Set(shown);
      if (next.has(index)) next.delete(index);
      else next.add(index);
      // At least one track stays.
      if (next.size === 0) return;
    } else {
      next = allShown() ? new Set() : new Set(shown);
      for (let i = Math.min(anchor, index); i <= Math.max(anchor, index); i++) next.add(i);
    }
    if (choice !== "range") anchor = index;
    setActive(index);
    const list = [...next].sort((a, b) => a - b);
    const shownThen = Promise.resolve(props.onShow(list.length === tracks.length ? null : list));
    // Once shown. A track the click hid isn't chosen: choosing it would show it again.
    if (next.has(index)) void shownThen.then(() => props.onSelect?.(index));
  }

  const choiceOf = (event: MouseEvent | KeyboardEvent): Choice =>
    event.ctrlKey || event.metaKey ? "toggle" : event.shiftKey ? "range" : "only";

  function keydown(event: KeyboardEvent): void {
    if (event.target !== event.currentTarget) {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        props.onLeave();
      }
      return;
    }
    const count = props.tracks().length;
    if (count === 0) return;
    const move = (index: number) => {
      setActive(Math.max(0, Math.min(count - 1, index)));
      list?.ownerDocument.getElementById(`track-${active()}`)?.scrollIntoView({ block: "nearest" });
    };
    switch (event.key) {
      case "ArrowDown":
        move(active() + 1);
        break;
      case "ArrowUp":
        move(active() - 1);
        break;
      case "Home":
        move(0);
        break;
      case "End":
        move(count - 1);
        break;
      case "Enter":
        choose(active(), choiceOf(event));
        break;
      case "Escape":
        props.onLeave();
        break;
      default:
        return; // Everything else (Ctrl+Z, Ctrl+O, …) works as anywhere else.
    }
    // Arrows and Enter here must not also move the score's cursor (Space plays, as anywhere).
    event.preventDefault();
    event.stopPropagation();
  }

  return (
    <>
      <div class="panel-header">
        <h2 id="tracks-heading">{m.tracks()}</h2>
        <button type="button" disabled={allShown()} onClick={() => void props.onShow(null)}>
          {m.showAll()}
        </button>
      </div>
      <ul
        ref={list}
        data-autofocus
        class="track-list"
        role="listbox"
        aria-multiselectable="true"
        aria-labelledby="tracks-heading"
        aria-activedescendant={props.tracks().length > 0 ? `track-${active()}` : undefined}
        tabindex="0"
        onKeyDown={keydown}
      >
        <For each={props.tracks()}>
          {(track, index) => {
            const type = () => instrumentType(track);
            return (
              <li class="track-item" classList={{ active: active() === index(), shown: track.shown }} role="none">
                <div
                  id={`track-${index()}`}
                  class="track"
                  role="option"
                  aria-selected={track.shown}
                  title={m.tracksHint()}
                  onClick={(event) => choose(index(), choiceOf(event))}
                >
                  <Icon type={type()} />
                  <span class="track-text">
                    <span class="track-name">{track.name || m.trackUnnamed({ number: index() + 1 })}</span>
                    <span class="track-type">{instrumentText(track)}</span>
                  </span>
                </div>
              </li>
            );
          }}
        </For>
      </ul>
      <p class="panel-hint">
        {m.tracksHint()}
      </p>
    </>
  );
}
