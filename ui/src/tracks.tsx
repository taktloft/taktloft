// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track list (the first Solid component): one row per track, choosing which tracks the
// score shows. Click shows only that track, Ctrl+click adds or removes one, Shift+click adds
// a range; "Show all" brings back every track. Which tracks are shown has nothing to do with
// which are heard: that is the mixer strips (below).
//
// Below each track's name sits its mixer strip: mute (M) and solo (S), a volume slider in
// decibels and a pan slider; the master volume is at the bottom of the panel. Double-click a
// slider to reset it. With the list focused, M and S mute and solo the active track. Mute and
// solo change what is heard, never which tracks the score shows.
//
// The strip's "FX" button opens the track's plugin inserts (inserts.tsx) below it; the master
// has one too.

import { createSignal, For, type JSX, Show } from "solid-js";
import { m } from "./i18n";
import { type InsertsController, InsertPanel } from "./inserts";
import type { TrackInfo } from "./protocol";
import type { MixState, TrackMix } from "./transport";

const MIN_DB = -60;
const MAX_DB = 6;
const NO_MIX: TrackMix = { volume: 0, pan: 0, mute: false, solo: false };

/** A level for people: "-3.5 dB", "+2.0 dB", "-∞ dB" at the bottom. */
export function dbText(db: number): string {
  if (db <= MIN_DB) return m.mixSilence();
  return m.mixDecibels({ db: `${db > 0 ? "+" : db < 0 ? "−" : ""}${Math.abs(db).toFixed(1)}` });
}

function panText(pan: number): string {
  const amount = Math.round(Math.abs(pan) * 100);
  if (amount === 0) return m.mixPanCentre();
  return pan < 0 ? m.mixPanLeft({ amount }) : m.mixPanRight({ amount });
}

export type InstrumentType = "guitar" | "bass" | "drums" | "keys" | "voice" | "other";

/** What kind of instrument a track is, from its kind and General MIDI program. */
export function instrumentType(track: TrackInfo): InstrumentType {
  const program = track.program;
  if (track.instrument === 1) return "drums";
  if (program >= 32 && program <= 39) return "bass";
  if (track.instrument === 0 || (program >= 24 && program <= 31)) return "guitar";
  if (program <= 7 || (program >= 16 && program <= 23)) return "keys";
  if (program >= 52 && program <= 54) return "voice";
  return "other";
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

function Icon(props: { type: InstrumentType }) {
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
  /** The mixer of the open song. */
  mix: () => MixState;
  /** Changes one track's mixer settings, or the master volume (track null, `master`). */
  onMix: (track: number | null, change: Partial<TrackMix> & { master?: number }) => void;
  /** The plugin inserts of the open song. */
  inserts: InsertsController;
  /** Show only these tracks (sorted), or every track (null). */
  onShow: (tracks: number[] | null) => void;
  /** Escape: back to the score. */
  onLeave: () => void;
}

type Choice = "only" | "toggle" | "range";

export function TrackList(props: TrackListProps) {
  const [active, setActive] = createSignal(0);
  /** Whose inserts are open: a track number, "master", or none. */
  const [fx, setFx] = createSignal<number | "master" | null>(null);
  const toggleFx = (which: number | "master") => setFx(fx() === which ? null : which);
  let list: HTMLUListElement | undefined;
  // `ownerDocument`: the panel may be in a pop-out window, which has its own document.
  const closeFx = (id: string) => {
    setFx(null);
    list?.ownerDocument.getElementById(id)?.focus();
  };
  const fxText = (track: number | null) => {
    const count = props.inserts.of(track).length;
    return count > 0 ? m.fxWithCount({ count }) : m.fx();
  };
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
    props.onShow(list.length === tracks.length ? null : list);
  }

  const choiceOf = (event: MouseEvent | KeyboardEvent): Choice =>
    event.ctrlKey || event.metaKey ? "toggle" : event.shiftKey ? "range" : "only";

  const mixOf = (index: number): TrackMix => props.mix().tracks[index] ?? NO_MIX;

  function keydown(event: KeyboardEvent): void {
    // The mixer's buttons and sliders handle their own keys; Escape still leaves the panel.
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
      case " ":
        choose(active(), choiceOf(event));
        break;
      case "Escape":
        props.onLeave();
        break;
      case "m":
      case "M":
      case "s":
      case "S": {
        if (event.ctrlKey || event.metaKey || event.altKey) return;
        const track = mixOf(active());
        if (event.key.toLowerCase() === "m") props.onMix(active(), { mute: !track.mute });
        else props.onMix(active(), { solo: !track.solo });
        break;
      }
      default:
        return; // Everything else (Ctrl+Z, Ctrl+O, …) works as anywhere else.
    }
    // Arrows and Space here must not also move the score's cursor or start playback.
    event.preventDefault();
    event.stopPropagation();
  }

  return (
    <>
      <div class="panel-header">
        <h2 id="tracks-heading">{m.tracks()}</h2>
        <button type="button" disabled={allShown()} onClick={() => props.onShow(null)}>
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
                    <span class="track-type">
                      {track.instrument === 0 && track.strings > 0
                        ? m.instrumentWithStrings({ instrument: typeLabel(type()), strings: track.strings })
                        : typeLabel(type())}
                    </span>
                  </span>
                </div>
                <div
                  class="strip"
                  role="group"
                  aria-label={m.mixOf({ track: track.name || m.trackUnnamed({ number: index() + 1 }) })}
                >
                  <button
                    type="button"
                    class="mix-toggle mute"
                    aria-pressed={mixOf(index()).mute}
                    aria-label={m.mixMute()}
                    title={m.mixMuteTooltip()}
                    onClick={() => props.onMix(index(), { mute: !mixOf(index()).mute })}
                  >
                    {m.mixMuteShort()}
                  </button>
                  <button
                    type="button"
                    class="mix-toggle solo"
                    aria-pressed={mixOf(index()).solo}
                    aria-label={m.mixSolo()}
                    title={m.mixSoloTooltip()}
                    onClick={() => props.onMix(index(), { solo: !mixOf(index()).solo })}
                  >
                    {m.mixSoloShort()}
                  </button>
                  <button
                    type="button"
                    id={`fx-${index()}`}
                    class="fx-button"
                    classList={{ "has-inserts": props.inserts.of(index()).length > 0 }}
                    aria-expanded={fx() === index()}
                    aria-label={m.fxLabel({ count: props.inserts.of(index()).length })}
                    title={m.fxTooltip()}
                    onClick={() => {
                      toggleFx(index());
                      if (fx() === index()) void props.inserts.refresh();
                    }}
                  >
                    {fxText(index())}
                  </button>
                  <input
                    type="range"
                    class="mix-slider volume"
                    min={MIN_DB}
                    max={MAX_DB}
                    step="0.5"
                    value={mixOf(index()).volume}
                    aria-label={m.mixVolume()}
                    aria-valuetext={dbText(mixOf(index()).volume)}
                    title={`${m.mixVolume()}: ${dbText(mixOf(index()).volume)}`}
                    onInput={(event) => props.onMix(index(), { volume: Number(event.currentTarget.value) })}
                    onDblClick={() => props.onMix(index(), { volume: 0 })}
                  />
                  <input
                    type="range"
                    class="mix-slider pan"
                    min="-100"
                    max="100"
                    step="1"
                    value={Math.round(mixOf(index()).pan * 100)}
                    aria-label={m.mixPan()}
                    aria-valuetext={panText(mixOf(index()).pan)}
                    title={`${m.mixPan()}: ${panText(mixOf(index()).pan)}`}
                    onInput={(event) => props.onMix(index(), { pan: Number(event.currentTarget.value) / 100 })}
                    onDblClick={() => props.onMix(index(), { pan: 0 })}
                  />
                </div>
                <Show when={fx() === index()}>
                  <InsertPanel
                    ctl={props.inserts}
                    track={index()}
                    label={m.insertsOf({ track: track.name || m.trackUnnamed({ number: index() + 1 }) })}
                    onClose={() => closeFx(`fx-${index()}`)}
                  />
                </Show>
              </li>
            );
          }}
        </For>
      </ul>
      <div class="master-block">
      <div class="master" role="group" aria-label={m.mixMaster()}>
        <button
          type="button"
          id="fx-master"
          class="fx-button"
          classList={{ "has-inserts": props.inserts.of(null).length > 0 }}
          aria-expanded={fx() === "master"}
          aria-label={m.fxLabelMaster({ count: props.inserts.of(null).length })}
          title={m.fxTooltipMaster()}
          onClick={() => {
            toggleFx("master");
            if (fx() === "master") void props.inserts.refresh();
          }}
        >
          {fxText(null)}
        </button>
        <input
          type="range"
          class="mix-slider volume"
          min={MIN_DB}
          max={MAX_DB}
          step="0.5"
          value={props.mix().master}
          aria-label={m.mixMaster()}
          aria-valuetext={dbText(props.mix().master)}
          title={`${m.mixMaster()}: ${dbText(props.mix().master)}`}
          onInput={(event) => props.onMix(null, { master: Number(event.currentTarget.value) })}
          onDblClick={() => props.onMix(null, { master: 0 })}
          onKeyDown={(event) => {
            if (event.key === "Escape") props.onLeave();
          }}
        />
      </div>
      <Show when={fx() === "master"}>
        <InsertPanel
          ctl={props.inserts}
          track={null}
          label={m.insertsOf({ track: m.insertsMaster() })}
          onClose={() => closeFx("fx-master")}
        />
      </Show>
      </div>
      <p class="panel-hint">
        {m.tracksHint()} {m.mixHint()}
      </p>
    </>
  );
}
