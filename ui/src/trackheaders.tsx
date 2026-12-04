// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track headers (issue #95, option 1): a column at the left edge of the score with one
// cell per shown track (its instrument icon, name and kind, a stripe in the track's colour),
// and a hairline in that colour across the score where a track begins. The column doesn't
// scroll sideways, and a cell's label sticks to the top of the visible part of its track until
// the next track pushes it away, so you can always tell which staves belong to which track.
// In the page view every system has its cells. The focus layout narrows the column to the
// icons. The "Track names" setting (View menu, settings) hides it all.
//
// The geometry comes from the engine's system (`System.staves`, each with its model staff and
// so its track); it is placed again after every frame the view draws, from numbers only: no
// layout is read, so a keystroke costs nothing extra.

import "./trackheaders.css";
import { createSignal, For, type JSX, onCleanup, Show } from "solid-js";
import { render } from "solid-js/web";
import { Icon, type IconName } from "./icon";
import { m } from "./i18n";
import type { System, TrackInfo } from "./bridge/protocol";
import { onSetting, settingValue } from "./app/settings";
import { instrumentType } from "./tracks";
import type { ScoreView } from "./view";

/** Width of the column in CSS px (Studio layout, focus layout). */
export const HEADER_WIDTH = 132;
export const HEADER_WIDTH_NARROW = 44;
/** The colours tracks take in turn (CSS tokens --track-0 … in trackheaders.css). */
export const TRACK_COLORS = 6;
/** Height of a cell's sticky label, and its distance from the band's edges (CSS px). */
const LABEL_HEIGHT = 44;
const INSET = 6;

/** A track's vertical extent in a system, in staff spaces from the system's top. */
export interface TrackBand {
  track: number;
  /** Top and bottom of the band: halfway into the gaps to the neighbouring tracks. */
  top: number;
  bottom: number;
}

/** The shown tracks of a system, top to bottom, with their bands. */
export function trackBands(system: System): TrackBand[] {
  const ink = new Map<number, { top: number; bottom: number }>();
  for (const staff of system.staves) {
    const track = system.modelStaves[staff.model]?.track;
    if (track === undefined) continue;
    const top = staff.top;
    const bottom = staff.top + Math.max(0, staff.lines - 1) * staff.lineSpacing;
    const now = ink.get(track);
    if (now) {
      now.top = Math.min(now.top, top);
      now.bottom = Math.max(now.bottom, bottom);
    } else ink.set(track, { top, bottom });
  }
  const list = [...ink.entries()].map(([track, e]) => ({ track, ...e })).sort((a, b) => a.top - b.top);
  return list.map((t, k) => ({
    track: t.track,
    top: k === 0 ? 0 : (list[k - 1].bottom + t.top) / 2,
    bottom: k === list.length - 1 ? system.height : (t.bottom + list[k + 1].top) / 2,
  }));
}

/** Where a sticky label sits in a band shown from `top` to `bottom` (CSS px of the view):
 *  `INSET` below the visible top, but never past the band's end. */
export function stickyTop(top: number, bottom: number, height = LABEL_HEIGHT): number {
  return Math.max(top, Math.min(Math.max(top, 0) + INSET, bottom - height - INSET));
}

function iconOf(track: TrackInfo): IconName {
  return instrumentType(track) === "drums" ? "drum" : track.instrument === 2 ? "music" : "guitar";
}

function kindOf(track: TrackInfo): string {
  const type = instrumentType(track);
  const name = {
    guitar: m.instrumentGuitar(),
    bass: m.instrumentBass(),
    drums: m.instrumentDrums(),
    keys: m.instrumentKeys(),
    voice: m.instrumentVoice(),
    other: m.instrumentOther(),
  }[type];
  return track.instrument === 0 && track.strings > 0 ? m.instrumentWithStrings({ instrument: name, strings: track.strings }) : name;
}

interface Cell {
  key: string;
  track: number;
  /** CSS px from the top of the score. */
  top: number;
  height: number;
  labelTop: number;
  /** A hairline at the top (every band but a system's first). */
  line: boolean;
}

/** The cells in view, from the view's camera. */
function cellsInView(view: ScoreView): Cell[] {
  const system = view.system;
  if (!system) return [];
  const bands = trackBands(system);
  const scale = view.scale;
  const height = view.canvas.clientHeight || 1e6;
  const out: Cell[] = [];
  const [first, last] = view.isPage ? view.visibleSystems(0) : [0, 0];
  for (let k = first; k <= last; k++) {
    const origin = view.systemTop(k);
    bands.forEach((band, index) => {
      const top = (origin + band.top - view.y) * scale;
      const bottom = (origin + band.bottom - view.y) * scale;
      if (bottom < 0 || top > height) return;
      out.push({
        key: `${k}:${band.track}`,
        track: band.track,
        top,
        height: bottom - top,
        labelTop: stickyTop(top, bottom) - top,
        line: index > 0,
      });
    });
  }
  return out;
}

export interface TrackHeaderOptions {
  /** A click on a cell: chooses that track. */
  onSelect: (track: number) => void;
  /** Whether the focus layout is on (the column shows the icons only). */
  narrow: () => boolean;
}

function TrackHeaders(props: { view: ScoreView; options: TrackHeaderOptions }): JSX.Element {
  const view = props.view;
  const [cells, setCells] = createSignal<Cell[]>([]);
  const [tracks, setTracks] = createSignal<TrackInfo[]>([]);
  let last = "";
  const update = () => {
    const next = cellsInView(view);
    const key = next.map((c) => `${c.key}@${c.top.toFixed(1)}/${c.height.toFixed(1)}`).join(" ");
    if (view.system && view.system.tracks !== tracks()) setTracks(view.system.tracks);
    if (key === last) return;
    last = key;
    setCells(next);
  };
  const stop = view.onCamera(update);
  onCleanup(stop);
  update();
  const track = (index: number) => tracks()[index];
  const name = (index: number) => track(index)?.name || m.trackUnnamed({ number: index + 1 });
  return (
    <>
      <div class="track-headers" role="list" aria-label={m.trackHeaders()}>
        <For each={cells()}>
          {(cell) => (
            <div
              role="listitem"
              class="track-header"
              data-track={cell.track}
              style={{
                top: `${cell.top}px`,
                height: `${cell.height}px`,
                "--track-color": `var(--track-${cell.track % TRACK_COLORS})`,
              }}
            >
              <button
                type="button"
                class="track-header-label"
                tabindex="-1"
                style={{ top: `${cell.labelTop}px` }}
                title={m.trackHeaderTooltip({ track: name(cell.track) })}
                aria-label={m.trackHeaderTooltip({ track: name(cell.track) })}
                // The score keeps the focus (and the keys).
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => props.options.onSelect(cell.track)}
              >
                <Icon name={track(cell.track) ? iconOf(track(cell.track)!) : "music"} />
                <Show when={!props.options.narrow()}>
                  <span class="track-header-text">
                    <span class="track-header-name">{name(cell.track)}</span>
                    <span class="track-header-kind">{track(cell.track) ? kindOf(track(cell.track)!) : ""}</span>
                  </span>
                </Show>
              </button>
            </div>
          )}
        </For>
      </div>
      <div class="track-lines" aria-hidden="true">
        <For each={cells().filter((c) => c.line)}>
          {(cell) => (
            <div
              class="track-line"
              style={{ top: `${cell.top}px`, "--track-color": `var(--track-${cell.track % TRACK_COLORS})` }}
            />
          )}
        </For>
      </div>
    </>
  );
}

/**
 * Fills the track headers' host (`#track-headers-host`; the dock puts it into the score panel,
 * again each time the layout is rebuilt and the panel is made anew) and keeps the headers in
 * step with the "trackHeaders" setting and the layout. The state goes on `<body>`, not on the
 * panel, so it survives a rebuilt panel. `resize` is called when the column appears, goes or
 * changes width (the canvas's width changes with it).
 */
export function installTrackHeaders(view: ScoreView, options: TrackHeaderOptions & { resize: () => void }): void {
  const host = document.getElementById("track-headers-host")!;
  const [narrow, setNarrow] = createSignal(options.narrow());
  const apply = () => {
    const on = settingValue<boolean>("trackHeaders");
    setNarrow(options.narrow());
    document.body.dataset.trackHeaders = on ? (narrow() ? "narrow" : "on") : "off";
    host.hidden = !on;
    requestAnimationFrame(options.resize);
  };
  render(
    () => (
      <Show when={settingValue<boolean>("trackHeaders")}>
        <TrackHeaders view={view} options={{ onSelect: options.onSelect, narrow }} />
      </Show>
    ),
    host,
  );
  onSetting("trackHeaders", apply);
  apply();
  // The focus layout narrows the column.
  new MutationObserver(apply).observe(document.body, { attributes: true, attributeFilter: ["data-layout"] });
}
