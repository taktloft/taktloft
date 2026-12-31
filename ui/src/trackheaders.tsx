// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track headers (issue #95, option 1): a column at the left edge of the score with one
// cell per shown track (its instrument icon, name and kind, a stripe in the track's colour, and
// under the name the track's little mixer: mute, solo, volume, pan and a level meter, the same
// as in the track overview, #571), and a hairline in that colour across the score where a track
// begins. The column doesn't scroll sideways, and a cell's name and controls stick to the top of
// the visible part of its track until the next track pushes them away, so you can always tell
// which staves belong to which track. In the continuous scroll every system has its cells; pages have none. The wheel
// over the column scrolls the score as over the score itself. The focus layout shows the same
// column. The "Track names" setting (View menu, settings) hides it all.
//
// The geometry comes from the engine's system (`System.staves`, each with its model staff and
// so its track); it is placed again after every frame the view draws, from numbers only: no
// layout is read, so a keystroke costs nothing extra. A track too short for its name and
// controls gets room below it: the column tells the view how tall a track must be
// (`setTrackRoom`), and the engine lays the staves out with that room.

import "./trackheaders.css";
import { createScoreAutomation } from "./widgets/scoreautomation";
import { createFollowed } from "./widgets/automated";
import { marker, startMove, endMove, dropMove, overMove } from "./widgets/channelorder";
import { channelColor, stripStyle } from "./channelcolors";
import {
  createEffect,
  createMemo,
  createRenderEffect,
  createRoot,
  createSignal,
  For,
  type JSX,
  on,
  onCleanup,
  Show,
} from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { render } from "solid-js/web";
import type { AppStore } from "./app/store";
import { Icon, type IconName } from "./icon";
import { m } from "./i18n";
import type { TrackInfo } from "./bridge/protocol";
import { layoutKind } from "./bridge/viewmodes";
import { onSetting, settingValue } from "./app/settings";
import { instrumentText, instrumentType } from "./tracks";
import { trackBands } from "./view/bands";
import { copyWheelClass, wheelFromNames } from "./wheel";
import { TrackMix, TrackMeter } from "./widgets/trackmix";
import type { ScoreView } from "./view";

/** Width of the column in CSS px (trackheaders.css has it too). */
export const HEADER_WIDTH = 156;
/** The colours tracks take in turn (CSS tokens --track-0 … in trackheaders.css). */
export const TRACK_COLORS = 6;
/** Height of a cell's sticky block (name and controls; trackheaders.css has it too), and its
 * distance from the band's edges (CSS px). */
const LABEL_HEIGHT = 66;
const INSET = 6;
/** The height a track needs beside the score for its block. */
const TRACK_ROOM = LABEL_HEIGHT + 2 * INSET;

/** Where a sticky label sits in a band shown from `top` to `bottom` (CSS px of the view):
 *  `INSET` below the visible top, but never past the band's end. */
export function stickyTop(top: number, bottom: number, height = LABEL_HEIGHT): number {
  return Math.max(top, Math.min(Math.max(top, 0) + INSET, bottom - height - INSET));
}

function iconOf(track: TrackInfo): IconName {
  const type = instrumentType(track);
  return type === "drums" ? "drum" : type === "guitar" || type === "bass" ? "guitar" : "music";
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
  if (!system || view.paper) return [];
  const scale = view.scale;
  const height = view.canvas.clientHeight || 1e6;
  const out: Cell[] = [];
  const [first, last] = view.isPage ? view.visibleSystems(0) : [0, 0];
  for (let k = first; k <= last; k++) {
    const origin = view.systemTop(k);
    const bands = trackBands(system, view.stavesOf(k), view.systemHeight(k));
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
  /** A click on a track's cell, or beside the music in its row: chooses that track. With
   * `scroll` false the view stays where it is. */
  onSelect: (track: number, options?: { scroll?: boolean }) => void;
}

function TrackHeaders(props: {
  view: ScoreView;
  app: AppStore;
  options: TrackHeaderOptions;
  /** Whether the names show (the setting, and not on pages). */
  shown: () => boolean;
}): JSX.Element {
  const view = props.view;
  const app = props.app;
  const auto = createScoreAutomation(app, view);
  const follow = createFollowed(app);
  const routes = createMemo(
    () =>
      JSON.parse(app.inserts.state().routing || '{"buses":[],"sends":[]}') as {
        buses: { id: number; port?: unknown; name: string; fx?: boolean }[];
        sends: { from: number; to: number; group: boolean }[];
      },
  );
  const folders = createMemo(() => routes().buses.filter((b) => !b.port && !b.fx));
  const sources = (id: number): number[] =>
    routes()
      .sends.filter((s) => s.group && s.to === id)
      .flatMap((s) => (s.from < 1e6 ? [s.from] : sources(s.from)));
  const [collapsed, fold] = createSignal<number[]>([]);
  let initial: number[] | undefined;
  async function folder(id: number) {
    const ts = app.state.song.tracks;
    if (!initial) initial = ts.flatMap((t, i) => (t.shown ? [i] : []));
    const next = collapsed().includes(id) ? collapsed().filter((v) => v !== id) : [...collapsed(), id];
    const hidden = new Set(next.flatMap(sources));
    const shown = initial.filter((i) => !hidden.has(i));
    fold(next);
    await app.actions.showTracks(shown.length === ts.length ? null : shown.length ? shown : initial.slice(0, 1));
    if (!next.length) initial = undefined;
  }
  createEffect(() => {
    app.state.song.fileName;
    app.state.song.title;
    initial = undefined;
    fold([]);
  });
  createEffect(() => {
    document.body.classList.toggle("score-folders", folders().length > 0);
    requestAnimationFrame(() => view.resize());
  });
  // Cells keep their element while they move (a key per system and track): a slider being
  // dragged, or the window to type a value, stays while the score scrolls.
  const [state, setState] = createStore<{ cells: Cell[] }>({ cells: [] });
  const [tracks, setTracks] = createSignal<TrackInfo[]>([]);
  let last = "";
  const update = () => {
    const next = cellsInView(view);
    if (view.system && view.system.tracks !== tracks()) setTracks(view.system.tracks);
    const key = next.map((c) => `${c.key}@${c.top.toFixed(1)}/${c.height.toFixed(1)}`).join(" ");
    if (key === last) return;
    last = key;
    setState("cells", reconcile(next, { key: "key" }));
  };
  /** A click beside the music (no cursor or selection came of it) picks that row's track. */
  function pickRow(e: MouseEvent) {
    if (e.button !== 0 || e.detail !== 1 || view.selection) return;
    const rect = view.canvas.getBoundingClientRect();
    const y = ((e.clientY - rect.top) * view.canvas.clientHeight) / rect.height;
    const cell = state.cells.find((c) => y >= c.top && y < c.top + c.height);
    const cursor = view.cursor && view.system?.modelStaves[view.cursor.staff]?.track;
    // The view stays: the click was in the score.
    if (cell && cursor !== cell.track) props.options.onSelect(cell.track, { scroll: false });
  }
  view.canvas.addEventListener("click", pickRow);
  /** Where the pointer went down in a cell: a slider dragged and let go beside it is no click
   * on the cell. */
  let pressed: EventTarget | null = null;
  /** A click anywhere in a cell chooses its track, but for the mixer (mute, solo, volume, pan
   * and what they open), which only does its own job. */
  function pickCell(e: MouseEvent & { currentTarget: HTMLElement }, track: number) {
    const inMixer = (target: EventTarget | null) =>
      target instanceof Element && (!e.currentTarget.contains(target) || target.closest(".track-header-mix") !== null);
    const from = pressed;
    pressed = null;
    if (!inMixer(from) && !inMixer(e.target)) props.options.onSelect(track);
  }
  onCleanup(() => view.canvas.removeEventListener("click", pickRow));
  const stop = view.onCamera(update);
  onCleanup(stop);
  update();
  const track = (index: number): TrackInfo | undefined => tracks()[index];
  const name = (index: number) => track(index)?.name || m.trackUnnamed({ number: index + 1 });
  /** The wheel over the column goes to the score, marked as coming from the names: they scroll
   * up and down where the score scrolls sideways, and Shift inverts it (#604). */
  const wheel = (event: WheelEvent) => {
    event.preventDefault();
    const forwarded = new WheelEvent("wheel", event);
    wheelFromNames.add(forwarded);
    copyWheelClass(event, forwarded);
    view.canvas.dispatchEvent(forwarded);
  };
  return (
    <>
      <auto.Overlay cells={state.cells} />
      <Show when={folders().length}>
        <nav class="score-folders" aria-label={m.auBus()}>
          <For each={folders()}>
            {(b) => (
              <button
                style={{ "--family": channelColor(app, b.id) }}
                onClick={() => void folder(b.id)}
                title={sources(b.id).map(name).join(", ")}
              >
                {collapsed().includes(b.id) ? "▸" : "▾"} {b.name} ({sources(b.id).length})
              </button>
            )}
          </For>
        </nav>
      </Show>
      <Show when={props.shown() || auto.active()}>
        <div class="track-headers" role="list" aria-label={m.trackHeaders()} onWheel={wheel}>
          <For each={state.cells}>
            {(cell) => (
              <div
                role="listitem"
                class="track-header"
                classList={{ chosen: app.state.selection.track === cell.track }}
                onPointerDown={(e) => (pressed = e.target)}
                onClick={(e) => pickCell(e, cell.track)}
                onDragOver={(e) => overMove(e, cell.track, true)}
                onDrop={(e) => void dropMove(e, app)}
                data-place={marker()?.at === cell.track ? (marker()?.after ? "after" : "before") : undefined}
                data-track={cell.track}
                style={{
                  top: `${cell.top}px`,
                  height: `${cell.height}px`,
                  "--track-color": channelColor(
                    app,
                    cell.track,
                    channelColor(app, cell.track, `var(--track-${cell.track % TRACK_COLORS})`),
                  ),
                }}
              >
                <TrackMeter app={app} track={cell.track} />
                <div class="track-header-label" style={{ top: `${cell.labelTop}px` }}>
                  <button
                    type="button"
                    class="track-header-select"
                    draggable={true}
                    onDragStart={(e) => startMove(e, cell.track)}
                    onDragEnd={endMove}
                    tabindex="-1"
                    title={m.trackHeaderTooltip({ track: name(cell.track) })}
                    aria-label={m.trackHeaderTooltip({ track: name(cell.track) })}
                  >
                    <Icon name={track(cell.track) ? iconOf(track(cell.track)!) : "music"} />
                    <span class="track-header-text">
                      <span class="track-header-name">{name(cell.track)}</span>
                      <span class="track-header-kind">
                        {track(cell.track) ? instrumentText(track(cell.track)!) : ""}
                      </span>
                    </span>
                  </button>
                  <div class="track-header-mix track-mix" role="group" aria-label={name(cell.track)}>
                    <Show
                      when={auto.active()}
                      fallback={<TrackMix header app={app} track={cell.track} followed={follow} />}
                    >
                      <auto.Selector track={cell.track} />
                    </Show>
                  </div>
                </div>
              </div>
            )}
          </For>
        </div>
      </Show>
      <div class="track-lines" aria-hidden="true">
        <For each={state.cells}>
          {(cell) => (
            <Show when={stripStyle(app, cell.track)?.notes}>
              <div
                class="track-ink"
                style={{ top: `${cell.top}px`, height: `${cell.height}px`, background: channelColor(app, cell.track) }}
              />
            </Show>
          )}
        </For>
        <For each={state.cells.filter((c) => c.line && props.shown())}>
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
 * step with the "trackHeaders" setting. The state goes on `<body>`, not on the panel, so it
 * survives a rebuilt panel. `resize` is called when the column appears or goes (the canvas's
 * width changes with it).
 */
export function installTrackHeaders(
  view: ScoreView,
  app: AppStore,
  options: TrackHeaderOptions & { resize: () => void },
): void {
  const host = document.getElementById("track-headers-host")!;
  // On pages the names are on the paper (Page and style), not beside it.
  const onPaper = () => layoutKind(app.state.ui.viewMode) === "paper";
  const isOn = () => settingValue<boolean>("trackHeaders") && !onPaper();
  const apply = () => {
    const visible = isOn();
    document.body.dataset.trackHeaders = visible ? "on" : "off";
    // Without the names the host still holds the automation drawn over the score.
    host.hidden = onPaper();
    // Every track gets the height its name and controls need (#571).
    view.setTrackRoom(visible ? TRACK_ROOM : 0);
    requestAnimationFrame(options.resize);
  };
  render(
    () => <TrackHeaders view={view} app={app} options={{ onSelect: options.onSelect }} shown={isOn} />,
    host,
  );
  onSetting("trackHeaders", apply);
  createRoot(() => createRenderEffect(on([isOn, onPaper], apply)));
}
