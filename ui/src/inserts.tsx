// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Inserts of a track or the master: plugins (VST3 and CLAP effects) and Taktloft's own amp,
// the list that the mixer strip's "⋯" opens. Each insert can be bypassed, moved up and down,
// removed and (if the plugin has one) shown in its own window, the amp in its settings panel;
// "Add plugin…" opens a search over the installed plugins, the amp first. Everything is a button or a text field: Tab reaches it all,
// Enter in the search adds the first match, Escape closes the search, then the list.
//
// The inserts belong to the open song and are heard at once, also while it plays. They are
// remembered with the song (per file, in the app's settings folder) and come back when it is
// opened again.

import "./inserts.css";
import { createMemo, createSignal, For, onCleanup, Show } from "solid-js";
import { m } from "./i18n";
import { watchPluginWindows } from "./pluginwindows";
import type { AmpPreset, InsertAction, InsertInfo, InsertState, PluginList, Transport } from "./bridge/transport";

const NO_INSERTS: InsertState = { max: 8, missing: [], master: [], tracks: [] };
const NO_PLUGINS: PluginList = { scanning: false, failed: 0, plugins: [] };

export interface InsertsController {
  state: () => InsertState;
  plugins: () => PluginList;
  /** The last problem (a plugin that wouldn't load, …), for the status line of the panel. */
  problem: () => string | null;
  /** The name of the plugin being loaded; loading can take a moment. */
  loading: () => string | null;
  /** The inserts of one track, or of the master (`null`). */
  of: (track: number | null) => InsertInfo[];
  refresh: () => Promise<void>;
  /** Loads the plugin list (and keeps asking while a scan runs). */
  loadPlugins: () => Promise<void>;
  rescan: () => Promise<void>;
  /** `preset`: the built-in amp starts with it (else with the one its track calls for). */
  add: (track: number | null, key: string, name: string, preset?: AmpPreset) => Promise<void>;
  change: (id: number, change: InsertAction) => Promise<void>;
}

export function createInsertsController(transport: Transport): InsertsController {
  const [state, setLoaded] = createSignal<InsertState>(NO_INSERTS);
  // A window closed by its own close button (#318) is noticed while one is open.
  const windows = watchPluginWindows(() => void refresh());
  onCleanup(() => windows.dispose());
  const setState = (next: InsertState) => {
    setLoaded(next);
    windows.update([next.master, ...next.tracks].some((list) => list.some((insert) => insert.editorOpen)));
  };
  const [plugins, setPlugins] = createSignal<PluginList>(NO_PLUGINS);
  const [problem, setProblem] = createSignal<string | null>(null);
  const [loading, setLoading] = createSignal<string | null>(null);
  let polling: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(polling));

  async function refresh(): Promise<void> {
    try {
      setState(await transport.inserts());
    } catch {
      // Without a player the lists stay empty.
    }
  }

  async function loadPlugins(): Promise<void> {
    clearTimeout(polling);
    try {
      const list = await transport.plugins();
      setPlugins(list);
      if (list.scanning) polling = setTimeout(() => void loadPlugins(), 600);
    } catch (error) {
      setProblem(m.insertError({ message: String(error) }));
    }
  }

  async function run(work: () => Promise<InsertState>): Promise<void> {
    setProblem(null);
    try {
      setState(await work());
    } catch (error) {
      setProblem(m.insertError({ message: error instanceof Error ? error.message : String(error) }));
      void refresh();
    }
  }

  return {
    state,
    plugins,
    problem,
    loading,
    of: (track) => (track === null ? state().master : (state().tracks[track] ?? [])),
    refresh,
    loadPlugins,
    rescan: async () => {
      await transport.rescanPlugins();
      await loadPlugins();
    },
    add: async (track, key, name, preset) => {
      setLoading(name);
      try {
        await run(() => transport.addInsert(track, key, preset));
      } finally {
        setLoading(null);
      }
    },
    change: (id, change) => run(() => transport.changeInsert(id, change)),
  };
}

export interface InsertPanelProps {
  ctl: InsertsController;
  /** The track (0-based), or `null` for the master. */
  track: number | null;
  /** Names the panel for screen readers: "Inserts: Lead guitar". */
  label: string;
  /** Opens with the plugin search (the mixer's "+"). */
  pick?: boolean;
  /** Closes the panel; focus goes back to its FX button. */
  onClose: () => void;
  /** Shows the settings of the built-in amp `id` (its "window"). */
  onAmp?: (id: number) => void;
}

export function InsertPanel(props: InsertPanelProps) {
  const [picking, setPicking] = createSignal(false);
  const [query, setQuery] = createSignal("");
  let search: HTMLInputElement | undefined;
  let addButton: HTMLButtonElement | undefined;

  const inserts = () => props.ctl.of(props.track);
  const full = () => inserts().length >= props.ctl.state().max;
  const matches = createMemo(() => {
    const words = query().toLowerCase().split(/\s+/).filter(Boolean);
    return props.ctl
      .plugins()
      .plugins.filter((p) => words.every((w) => `${p.name} ${p.vendor} ${p.format}`.toLowerCase().includes(w)));
  });

  function openPicker(): void {
    setPicking(true);
    setQuery("");
    void props.ctl.loadPlugins();
    queueMicrotask(() => search?.focus());
  }

  function closePicker(): void {
    if (props.pick) {
      props.onClose();
      return;
    }
    setPicking(false);
    queueMicrotask(() => addButton?.focus());
  }

  if (props.pick) queueMicrotask(openPicker);

  async function pick(key: string, name: string): Promise<void> {
    setPicking(false);
    await props.ctl.add(props.track, key, name);
    // From the mixer's "+": done once the plugin is in.
    if (props.pick) {
      props.onClose();
      return;
    }
    // The button is disabled while the plugin loads.
    addButton?.focus();
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key !== "Escape") {
      // Typing in the search must not trigger the track list's or the score's shortcuts.
      if (event.target instanceof HTMLInputElement) event.stopPropagation();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    if (picking()) closePicker();
    else props.onClose();
  }

  return (
    <div class="inserts" role="group" aria-label={props.label} onKeyDown={keydown}>
      <Show when={inserts().length === 0 && !props.ctl.loading()}>
        <p class="inserts-empty">{m.insertsEmpty()}</p>
      </Show>
      <ul class="insert-list">
        <For each={inserts()}>
          {(insert, index) => (
            <li class="insert" classList={{ bypassed: insert.bypass }}>
              <span class="insert-name" title={insert.latency > 0 ? m.insertLatency({ frames: insert.latency }) : undefined}>
                {insert.name}
                <span class="insert-format">{insert.format}</span>
              </span>
              <span class="insert-buttons">
                <button
                  type="button"
                  class="insert-toggle"
                  aria-pressed={insert.bypass}
                  aria-label={m.insertBypassNamed({ name: insert.name })}
                  title={m.insertBypassTooltip()}
                  onClick={() => void props.ctl.change(insert.id, { action: "bypass", on: !insert.bypass })}
                >
                  {m.insertBypassShort()}
                </button>
                <button
                  type="button"
                  disabled={!insert.editor && !(insert.amp && props.onAmp)}
                  aria-pressed={insert.editorOpen}
                  aria-label={m.insertEditorNamed({ name: insert.name })}
                  title={insert.amp ? m.ampOpenTooltip() : insert.editor ? m.insertEditorTooltip() : m.insertNoEditor()}
                  onClick={() => {
                    if (insert.amp) props.onAmp?.(insert.id);
                    else void props.ctl.change(insert.id, { action: "editor", on: !insert.editorOpen });
                  }}
                >
                  {m.insertEditorShort()}
                </button>
                <button
                  type="button"
                  disabled={index() === 0}
                  aria-label={m.insertUpNamed({ name: insert.name })}
                  title={m.insertUp()}
                  onClick={() => void props.ctl.change(insert.id, { action: "move", to: index() - 1 })}
                >
                  ↑
                </button>
                <button
                  type="button"
                  disabled={index() === inserts().length - 1}
                  aria-label={m.insertDownNamed({ name: insert.name })}
                  title={m.insertDown()}
                  onClick={() => void props.ctl.change(insert.id, { action: "move", to: index() + 1 })}
                >
                  ↓
                </button>
                <button
                  type="button"
                  aria-label={m.insertRemoveNamed({ name: insert.name })}
                  title={m.insertRemove()}
                  onClick={() => void props.ctl.change(insert.id, { action: "remove" })}
                >
                  ×
                </button>
              </span>
            </li>
          )}
        </For>
      </ul>
      <Show when={props.ctl.loading()}>
        {(name) => (
          <p class="inserts-status" role="status">
            {m.insertLoading({ name: name() })}
          </p>
        )}
      </Show>
      <Show when={props.ctl.problem()}>
        {(problem) => (
          <p class="inserts-status problem" role="alert">
            {problem()}
          </p>
        )}
      </Show>
      <Show
        when={picking()}
        fallback={
          <button
            type="button"
            class="insert-add"
            ref={addButton}
            disabled={full() || props.ctl.loading() !== null}
            title={full() ? m.insertFull({ max: props.ctl.state().max }) : undefined}
            onClick={openPicker}
          >
            {m.insertAdd()}
          </button>
        }
      >
        <div class="picker">
          <input
            type="search"
            ref={search}
            class="picker-search"
            value={query()}
            placeholder={m.insertSearchPlaceholder()}
            aria-label={m.insertSearch()}
            onInput={(event) => setQuery(event.currentTarget.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                const first = matches()[0];
                if (first) void pick(first.key, first.name);
              } else if (event.key === "ArrowDown") {
                event.preventDefault();
                (event.currentTarget.parentElement?.querySelector(".picker-item") as HTMLElement | null)?.focus();
              }
            }}
          />
          <ul class="picker-list" aria-label={m.insertSearchResults()}>
            <For each={matches()}>
              {(plugin) => (
                <li>
                  <button
                    type="button"
                    class="picker-item"
                    onClick={() => void pick(plugin.key, plugin.name)}
                    onKeyDown={(event) => {
                      const move = (next: Element | null) => {
                        event.preventDefault();
                        (next as HTMLElement | null)?.focus();
                      };
                      const item = event.currentTarget.parentElement;
                      if (event.key === "ArrowDown") move(item?.nextElementSibling?.firstElementChild ?? null);
                      else if (event.key === "ArrowUp") move(item?.previousElementSibling?.firstElementChild ?? search ?? null);
                    }}
                  >
                    <span class="picker-name">{plugin.name}</span>
                    <span class="picker-vendor">{plugin.vendor}</span>
                    <span class="insert-format">{plugin.format}</span>
                  </button>
                </li>
              )}
            </For>
          </ul>
          <p class="inserts-status" role="status">
            {props.ctl.plugins().scanning
              ? m.insertScanning()
              : matches().length === 0
                ? props.ctl.plugins().plugins.length === 0
                  ? m.insertNoPlugins()
                  : m.insertNoMatch()
                : ""}
            <Show when={!props.ctl.plugins().scanning && props.ctl.plugins().failed > 0}>
              {" "}
              {m.insertFailed({ count: props.ctl.plugins().failed })}
            </Show>
          </p>
          <div class="picker-buttons">
            <button type="button" disabled={props.ctl.plugins().scanning} onClick={() => void props.ctl.rescan()}>
              {m.insertRescan()}
            </button>
            <button type="button" onClick={closePicker}>
              {m.insertCancel()}
            </button>
          </div>
        </div>
      </Show>
      <p class="inserts-hint">{m.insertHint()}</p>
    </div>
  );
}
