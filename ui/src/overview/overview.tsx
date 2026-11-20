// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The track overview, like the track panel at the bottom of Guitar Pro: every track in a row,
// with a grid of the song's bars coloured where the track plays, the sections above it, the
// cursor's bar and the bar that plays marked. Each row has a little mixer: mute, solo and a
// volume slider. A click on a bar puts the cursor there.

import "./overview.css";
import { createEffect, createSignal, For, Index, on, onCleanup, onMount, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { whenIdle } from "../inspector/edit-sections";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { dbText, Icon, instrumentType } from "../tracks";
import type { Overview } from "../transport";

/** The width of a bar in the grid, in CSS px. */
const CELL = 16;
const MIN_DB = -60;
const MAX_DB = 6;

function rgb(color: [number, number, number], alpha = 1): string {
  return `rgb(${color[0]} ${color[1]} ${color[2]} / ${alpha})`;
}

function TrackHead(props: { app: AppStore; track: number; color: [number, number, number] }) {
  const app = props.app;
  const info = () => app.state.song.tracks[props.track];
  const mix = () => app.state.mixer.tracks[props.track];
  const name = () => info()?.name || m.trackUnnamed({ number: props.track + 1 });
  const volume = () => mix()?.volume ?? 0;
  const set = (change: Parameters<typeof app.actions.setMix>[1]) => app.actions.setMix(props.track, change);
  return (
    <div
      class="ov-head"
      classList={{ selected: app.state.selection.track === props.track }}
      style={{ "--track-color": rgb(props.color) }}
      role="group"
      aria-label={name()}
    >
      <button type="button" class="ov-name" title={m.overviewSelectTrack()} onClick={() => app.actions.selectTrack(props.track)}>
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
        min={MIN_DB}
        max={MAX_DB}
        step={0.5}
        value={volume()}
        aria-label={m.mixFader()}
        aria-valuetext={dbText(volume())}
        title={`${m.mixFader()}: ${dbText(volume())} (${m.overviewVolumeReset()})`}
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
    </div>
  );
}

function OverviewPanel(props: PanelProps) {
  const app = props.app;
  const [data, setData] = createSignal<Overview | null>(null);
  const [cursor, setCursor] = createSignal<{ track: number; bar: number } | null>(null);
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
    const offChange = api.onChange(later);
    const offTarget = api.onTargetChange(() => setCursor(api.cursorAt()));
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

  function click(event: MouseEvent, track: number): void {
    const cells = event.currentTarget as HTMLElement;
    const zoom = Number(getComputedStyle(cells.ownerDocument.documentElement).getPropertyValue("--ui-zoom")) || 1;
    const x = (event.clientX - cells.getBoundingClientRect().left) / zoom;
    const bar = Math.floor(x / CELL);
    if (bar < 0 || bar >= (data()?.bars ?? 0)) return;
    app.actions.selectTrack(track);
    if (editorApi().goTo(track, bar)) app.actions.focusScore();
    else app.actions.showMessage(m.overviewHiddenTrack({ track: app.state.song.tracks[track]?.name ?? "" }));
  }

  return (
    <div
      class="overview"
      onKeyDown={(event) => {
        if (event.key === "Escape" && (event.target as Element).tagName !== "INPUT") {
          event.preventDefault();
          app.actions.focusScore();
        }
      }}
    >
      <Show when={data()} fallback={<p class="ov-empty">{m.overviewLoading()}</p>}>
        {(overview) => (
          <div class="ov-table" style={{ "--cell": `${CELL}px`, "--bars": overview().bars }}>
            <div class="ov-row ov-sections">
              <div class="ov-head ov-corner" />
              <div class="ov-cells" aria-label={m.overviewSections()}>
                <For each={overview().sections}>
                  {(section) => (
                    <span
                      class="ov-section"
                      style={{ left: `${section.firstBar * CELL}px`, width: `${section.bars * CELL}px` }}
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
                <div class="ov-row ov-track" data-track={index}>
                  <TrackHead app={app} track={index} color={track().color} />
                  <div
                    class="ov-cells"
                    role="img"
                    aria-label={m.overviewTrackBars({
                      track: track().name,
                      count: [...track().filled].filter((c) => c === "1").length,
                      bars: overview().bars,
                    })}
                    style={{ "--track-color": rgb(track().color, 0.85) }}
                    onClick={(event) => click(event, index)}
                  >
                    <Index each={[...track().filled]}>
                      {(on, bar) => (
                        <span
                          class="ov-cell"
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
            <Show when={cursor()}>
              {(at) => <div class="ov-marker ov-cursor" style={{ left: `calc(var(--head) + ${at().bar * CELL}px)` }} />}
            </Show>
            <Show when={playingBar() !== null}>
              <div class="ov-marker ov-playing" style={{ left: `calc(var(--head) + ${(playingBar() ?? 0) * CELL}px)` }} />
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
  // Tabbed after the mixer.
  order: 15,
  defaultSize: 300,
  minimumSize: 120,
  defaultVisible: true,
  shortcut: "F9",
  component: OverviewPanel,
};
