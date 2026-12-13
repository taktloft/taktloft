// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track overview, like the track panel at the bottom of Guitar Pro: every track in a row,
// with a grid of the song's bars coloured where the track plays, the sections above it, the
// cursor's bar and the bar that plays marked. Each row has a little mixer: mute, solo, a
// volume slider, a pan knob and an eye that shows or hides the track in the score. The column
// of these heads (left of the grid) is as wide as the user drags it (#529). A click on a bar puts
// the cursor there, on that track (the score scrolls to it); dragging, or a Shift+click, selects
// bars across tracks: the same selection the score uses. A bar says its number when the pointer
// rests on it. The button in the corner above the heads adds a track, and a right-click on a
// track's name opens a menu of what can be done to the track (#575).
//
// Drawn as in the Studio mockup (docs/design/ui-redesign): the grid fills the panel's width
// (every bar CELL wide, so a long song scrolls and a short one leaves room), each bar a rounded tile in the track's own colour, empty
// bars as quiet tiles, a level meter beside each track's volume while the song plays.

import "./overview.css";
import { createEffect, createSignal, For, Index, on, onCleanup, onMount, Show } from "solid-js";
import { showEditTab } from "../app/edit-tab";
import { goToTrack } from "../app/go-to-track";
import type { AppStore } from "../app/store";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { whenIdle } from "../widgets/edit-sections";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { Icon as Glyph } from "../icon";
import { dbText, Icon, instrumentType, panText } from "../tracks";
import { openAddTrack } from "../widgets/edit/addtrack";
import { runTrackAction, type TrackAction } from "../widgets/edit/trackactions";
import { Knob } from "../widgets/knob";
import { createMixEditor } from "../widgets/mixeditor";
import type { Overview } from "../bridge/transport";
import { HEAD_DEFAULT, HEAD_MAX, HEAD_MIN, headWidth, setHeadWidth } from "./headwidth";
import { TrackMenu } from "./trackmenu";

/** The width of a bar in the grid, in CSS px: the same for every song and panel width (#529). */
const CELL = 20;
const MIN_DB = -60;
const MAX_DB = 6;

function rgb(color: [number, number, number], alpha = 1): string {
  return `rgb(${color[0]} ${color[1]} ${color[2]} / ${alpha})`;
}

/** Shows or hides a track in the score, like the track list in the inspector; one stays. */
function toggleShown(app: AppStore, track: number): void {
  const tracks = app.state.song.tracks;
  const shown = new Set(tracks.flatMap((t, i) => (t.shown ? [i] : [])));
  if (shown.has(track)) shown.delete(track);
  else shown.add(track);
  if (shown.size === 0) return;
  void app.actions.showTracks(shown.size === tracks.length ? null : [...shown].sort((a, b) => a - b));
}

function TrackHead(props: { app: AppStore; track: number; color: [number, number, number] }) {
  const app = props.app;
  /** Where the context menu of the track's name is open (px of the window), if it is. */
  const [menuAt, setMenuAt] = createSignal<{ x: number; y: number; doc: Document } | null>(null);
  const info = () => app.state.song.tracks[props.track];
  const mix = () => app.state.mixer.tracks[props.track];
  const name = () => info()?.name || m.trackUnnamed({ number: props.track + 1 });
  const volume = () => mix()?.volume ?? 0;
  const shown = () => info()?.shown ?? true;
  const onlyShown = () => app.state.song.tracks.filter((t) => t.shown).length <= 1;
  /** The level meter: the peak since the last poll, as a fraction of the meter's −60…+6 dB. */
  const level = () => {
    const peak = app.state.meters?.tracks[props.track] ?? 0;
    if (peak <= 0) return 0;
    const db = 20 * Math.log10(peak);
    return Math.max(0, Math.min(1, (db - MIN_DB) / (MAX_DB - MIN_DB)));
  };
  const set = (change: Parameters<typeof app.actions.setMix>[1]) => app.actions.setMix(props.track, change);
  /** The window to type an exact volume or pan (a right-click on the slider or the knob). */
  const editor = createMixEditor({
    name,
    volume,
    pan: () => mix()?.pan ?? 0,
    onVolume: (volume) => set({ volume }),
    onPan: (pan) => set({ pan }),
    onLeave: app.actions.focusScore,
  });
  return (
    <div
      class="ov-head"
      classList={{ selected: app.state.selection.track === props.track }}
      style={{ "--track-color": rgb(props.color) }}
      role="group"
      aria-label={name()}
    >
      <button
        type="button"
        class="ov-eye"
        aria-pressed={shown()}
        aria-label={m.overviewVisible()}
        title={shown() ? m.overviewHideTrack() : m.overviewShowTrack()}
        disabled={shown() && onlyShown()}
        onClick={() => toggleShown(app, props.track)}
      >
        <Glyph name={shown() ? "eye" : "eye-off"} />
      </button>
      <button
        type="button"
        class="ov-name"
        title={`${name()}: ${m.overviewSelectTrack()}`}
        onContextMenu={(event) => {
          event.preventDefault();
          const box = event.currentTarget.getBoundingClientRect();
          // From the keyboard (the menu key, Shift+F10) the event has no pointer: the menu opens
          // under the name.
          const keyboard = !event.clientX && !event.clientY;
          setMenuAt({
            x: keyboard ? box.left : event.clientX,
            y: keyboard ? box.bottom : event.clientY,
            doc: event.currentTarget.ownerDocument,
          });
        }}
        onClick={() => {
          // As a click on a track name beside the score: the cursor goes to the track and the
          // Edit panel shows its Track tab (#526).
          void goToTrack(app, props.track).then(() => {
            showEditTab("track");
            app.actions.focusScore();
          });
        }}
      >
        <Show when={info()}>{(track) => <Icon type={instrumentType(track())} />}</Show>
        <span>{name()}</span>
      </button>
      <button
        type="button"
        class="mix-toggle mute"
        aria-pressed={mix()?.mute ?? false}
        aria-label={m.mixMute()}
        title={m.mixMuteTooltip()}
        onClick={() => set({ mute: !mix()?.mute })}
      >
        {m.mixMuteShort()}
      </button>
      <button
        type="button"
        class="mix-toggle solo"
        aria-pressed={mix()?.solo ?? false}
        aria-label={m.mixSolo()}
        title={m.mixSoloTooltip()}
        onClick={() => set({ solo: !mix()?.solo })}
      >
        {m.mixSoloShort()}
      </button>
      <input
        type="range"
        class="ov-volume"
        style={{ "--fill": `${((volume() - MIN_DB) / (MAX_DB - MIN_DB)) * 100}%` }}
        min={MIN_DB}
        max={MAX_DB}
        step={0.5}
        value={volume()}
        aria-label={m.mixFader()}
        aria-valuetext={dbText(volume())}
        title={`${m.mixFader()}: ${dbText(volume())} (${m.overviewVolumeReset()}; ${m.overviewEditValueTooltip()})`}
        onContextMenu={editor.open("volume")}
        onInput={(event) => set({ volume: Number(event.currentTarget.value) })}
        onDblClick={() => set({ volume: 0 })}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            app.actions.focusScore();
          }
        }}
      />
      <Knob
        value={mix()?.pan ?? 0}
        label={m.mixPanKnob()}
        valueText={panText(mix()?.pan ?? 0)}
        onChange={(pan) => set({ pan })}
        onLeave={app.actions.focusScore}
        onContextMenu={editor.open("pan")}
      />
      {editor.view()}
      <Show when={menuAt()} keyed>
        {(at) => (
          <TrackMenu
            doc={at.doc}
            at={at}
            track={props.track}
            count={app.state.song.tracks.length}
            name={name()}
            onClose={() => setMenuAt(null)}
            onPick={(action: TrackAction) => {
              setMenuAt(null);
              // The actions work on the track at the cursor: put it there first.
              void goToTrack(app, props.track).then(() => runTrackAction(app, action));
            }}
          />
        )}
      </Show>
      <span class="ov-meter" aria-hidden="true" style={{ "--level": `${level() * 100}%` }} />
    </div>
  );
}

/** The handle at the head column's right edge: drag it, or focus it and use the arrow keys. A
 * double-click brings back the default width. */
function HeadResizer(props: { app: AppStore }) {
  const step = (event: KeyboardEvent) => (event.shiftKey ? 4 : 16);
  function press(event: PointerEvent): void {
    if (event.button !== 0) return;
    event.preventDefault();
    const handle = event.currentTarget as HTMLElement;
    const head = handle.parentElement as HTMLElement;
    handle.focus();
    handle.setPointerCapture(event.pointerId);
    // The width is in CSS px, the pointer in screen px: the interface zoom lies between.
    const zoom = head.offsetWidth > 0 ? head.getBoundingClientRect().width / head.offsetWidth : 1;
    const startX = event.clientX;
    const start = headWidth();
    const move = (e: PointerEvent) => setHeadWidth(start + (e.clientX - startX) / (zoom || 1));
    const end = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", end);
      handle.removeEventListener("pointercancel", end);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", end);
    handle.addEventListener("pointercancel", end);
  }
  return (
    <div
      class="ov-resize"
      role="separator"
      aria-orientation="vertical"
      aria-label={m.overviewResizeHead()}
      aria-valuemin={HEAD_MIN}
      aria-valuemax={HEAD_MAX}
      aria-valuenow={headWidth()}
      title={m.overviewResizeHeadTooltip()}
      tabindex="0"
      onPointerDown={press}
      onDblClick={() => setHeadWidth(HEAD_DEFAULT)}
      onKeyDown={(event) => {
        switch (event.key) {
          case "ArrowLeft":
            setHeadWidth(headWidth() - step(event));
            break;
          case "ArrowRight":
            setHeadWidth(headWidth() + step(event));
            break;
          case "Home":
            setHeadWidth(HEAD_MIN);
            break;
          case "End":
            setHeadWidth(HEAD_MAX);
            break;
          case "Delete":
            setHeadWidth(HEAD_DEFAULT);
            break;
          case "Escape":
            props.app.actions.focusScore();
            break;
          default:
            return;
        }
        event.preventDefault();
        event.stopPropagation();
      }}
    />
  );
}

function OverviewPanel(props: PanelProps) {
  const app = props.app;
  const [data, setData] = createSignal<Overview | null>(null);
  const [cursor, setCursor] = createSignal<{ track: number; bar: number } | null>(null);
  const [range, setRange] = createSignal<{ bars: [number, number]; tracks: [number, number] } | null>(null);
  let table: HTMLDivElement | undefined;
  let cancel: (() => void) | undefined;
  let generation = 0;

  async function reload(): Promise<void> {
    const mine = ++generation;
    try {
      const next = await app.transport.overview();
      if (mine === generation) setData(next);
    } catch {
      // The grid stays as it was.
    }
  }
  const later = () => {
    cancel?.();
    cancel = whenIdle(() => void reload());
  };

  onMount(() => {
    void reload();
    const api = editorApi();
    setCursor(api.cursorAt());
    setRange(api.selectedTrackBars());
    const offChange = api.onChange(later);
    const offTarget = api.onTargetChange(() => {
      setCursor(api.cursorAt());
      setRange(api.selectedTrackBars());
    });
    onCleanup(() => {
      cancel?.();
      offChange();
      offTarget();
    });
  });
  // Another song, tracks added or removed, a title typed: read it again.
  createEffect(on(() => [app.state.song.title, app.state.song.fileName, app.state.song.tracks.length], later, { defer: true }));

  const playingBar = () => {
    const status = app.state.playback.status;
    return status.state === "playing" ? status.bar : null;
  };

  /** The track row and the bar under a point of the screen, clamped to the grid. */
  function cellAt(x: number, y: number): { track: number; bar: number } | null {
    const rows = [...(table?.querySelectorAll<HTMLElement>(".ov-track") ?? [])];
    const bars = data()?.bars ?? 0;
    const cells = rows[0]?.querySelectorAll(".ov-cell");
    if (!cells || cells.length === 0 || bars === 0) return null;
    const found = rows.findIndex((row) => y < row.getBoundingClientRect().bottom);
    const track = found < 0 ? rows.length - 1 : found;
    // The bars share the grid's width (both in screen pixels, so the interface zoom cancels).
    const left = cells[0].getBoundingClientRect().left;
    const right = cells[cells.length - 1].getBoundingClientRect().right;
    const bar = Math.max(0, Math.min(bars - 1, Math.floor(((x - left) / (right - left)) * bars)));
    return { track, bar };
  }

  let stopDrag: (() => void) | undefined;
  onCleanup(() => stopDrag?.());
  /** The cursor move the last press started: a double-click selects once it has landed. */
  let placing: Promise<boolean> = Promise.resolve(false);

  /** The cursor's cell, unless there is no cursor or its track is hidden in the score. */
  const cursorCell = () => {
    const at = cursor();
    return at && app.state.song.tracks[at.track]?.shown ? at : null;
  };

  /** A double-click on a bar: that bar on that track is selected (what a drag over the one
   * cell gives), after the clicks have put the cursor there. */
  function pick(event: MouseEvent): void {
    if (event.button !== 0 || event.shiftKey || event.ctrlKey || event.metaKey) return;
    const at = cellAt(event.clientX, event.clientY);
    if (!at) return;
    event.preventDefault();
    void placing.then(() => {
      if (editorApi().selectTrackBars(at.bar, at.bar, at.track, at.track)) app.actions.focusScore();
    });
  }

  /** A press on a bar: the cursor goes there; dragging selects the bars and tracks between
   * there and the pointer; with Shift, from the cursor to the bar. */
  function press(event: PointerEvent): void {
    if (event.button !== 0) return;
    const from = cellAt(event.clientX, event.clientY);
    if (!from) return;
    event.preventDefault();
    const api = editorApi();
    const cursorAt = api.cursorAt();
    if (event.shiftKey && cursorAt) {
      if (api.selectTrackBars(cursorAt.bar, from.bar, cursorAt.track, from.track)) app.actions.focusScore();
      else void goToTrack(app, from.track, from.bar).then(() => app.actions.focusScore());
      return;
    }
    const going = goToTrack(app, from.track, from.bar);
    placing = going;
    let dragged = false;
    const move = (e: PointerEvent) => {
      const at = cellAt(e.clientX, e.clientY);
      if (at && (at.track !== from.track || at.bar !== from.bar)) {
        dragged = true;
        api.selectTrackBars(from.bar, at.bar, from.track, at.track);
      }
    };
    const end = () => {
      stopDrag?.();
      app.actions.focusScore();
      // A click on a bar while playing: the music goes on from there (issue #304).
      if (!dragged) void going.then((placed) => (placed ? app.actions.playFromCursor() : undefined));
    };
    stopDrag = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      stopDrag = undefined;
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  }

  return (
    <div
      class="overview"
      style={{ "--head": `${headWidth()}px` }}
      onKeyDown={(event) => {
        if (event.key === "Escape" && (event.target as Element).tagName !== "INPUT") {
          event.preventDefault();
          app.actions.focusScore();
        }
      }}
    >
      <Show when={data()} fallback={<p class="ov-empty">{m.overviewLoading()}</p>}>
        {(overview) => (
          <div
            ref={table}
            class="ov-table"
            style={{ "--cell": `${CELL}px`, "--bars": overview().bars, "--tracks": overview().tracks.length }}
          >
            <div class="ov-row ov-sections">
              <div class="ov-head ov-corner">
                <button type="button" class="ov-add-track" title={m.overviewAddTrackTooltip()} onClick={() => openAddTrack(app)}>
                  {m.overviewAddTrack()}
                </button>
                <HeadResizer app={app} />
              </div>
              <div class="ov-cells" aria-label={m.overviewSections()}>
                <For each={overview().sections}>
                  {(section) => (
                    <span
                      class="ov-section"
                      style={{
                        left: `${(section.firstBar / overview().bars) * 100}%`,
                        width: `${(section.bars / overview().bars) * 100}%`,
                      }}
                      title={`${section.letter} ${section.name}`.trim()}
                    >
                      <b>{section.letter}</b> {section.name}
                    </span>
                  )}
                </For>
              </div>
            </div>
            <div class="ov-row ov-numbers" aria-hidden="true">
              <div class="ov-head ov-corner" />
              <div class="ov-cells">
                <Index each={Array.from({ length: overview().bars })}>
                  {(_, bar) => <span class="ov-number">{bar === 0 || (bar + 1) % 4 === 1 ? bar + 1 : ""}</span>}
                </Index>
              </div>
            </div>
            <Index each={overview().tracks}>
              {(track, index) => (
                <div class="ov-row ov-track" classList={{ "ov-hidden": !app.state.song.tracks[index]?.shown }} data-track={index}>
                  <TrackHead app={app} track={index} color={track().color} />
                  <div
                    class="ov-cells"
                    role="img"
                    aria-label={m.overviewTrackBars({
                      track: track().name,
                      count: [...track().filled].filter((c) => c === "1").length,
                      bars: overview().bars,
                    })}
                    style={{ "--track-color": rgb(track().color) }}
                    onPointerDown={press}
                    onDblClick={pick}
                  >
                    <Index each={[...track().filled]}>
                      {(on, bar) => (
                        <span
                          class="ov-cell"
                          title={m.overviewBarTooltip({ n: bar + 1 })}
                          classList={{
                            filled: on() === "1",
                            "section-start": overview().sections.some((s) => s.firstBar === bar),
                          }}
                        />
                      )}
                    </Index>
                  </div>
                </div>
              )}
            </Index>
            <Show when={range()}>
              {(at) => (
                <div
                  class="ov-marker ov-selection"
                  style={{
                    "--at": at().bars[0],
                    "--span": at().bars[1] - at().bars[0] + 1,
                    "--first": at().tracks[0],
                    "--rows": at().tracks[1] - at().tracks[0] + 1,
                  }}
                />
              )}
            </Show>
            <Show when={cursorCell()}>
              {(at) => <div class="ov-marker ov-cursor" style={{ "--at": at().bar, "--first": at().track }} />}
            </Show>
            <Show when={playingBar() !== null}>
              <div class="ov-marker ov-playing" style={{ "--at": playingBar() ?? 0 }} />
            </Show>
          </div>
        )}
      </Show>
    </div>
  );
}

export const overviewPanel: PanelDefinition = {
  id: "overview",
  title: () => m.panelOverview(),
  defaultEdge: "bottom",
  // The first tab at the bottom; the mixer is tabbed after it (#350).
  order: 10,
  defaultSize: 300,
  minimumSize: 120,
  defaultVisible: true,
  shortcut: "panelOverview",
  component: OverviewPanel,
};
