// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The rack owns the plugin slots. Its + opens the search and its ⋯ opens
// the same load/save actions as the inspector. Escape returns to the rack.

import "./inserts.css";
import { batch, createMemo, createSignal, For, onCleanup, Show } from "solid-js";
import { m } from "./i18n";
import { createRoutingWriter, type Recorder } from "./mixsteps";
import { watchPluginWindows } from "./pluginwindows";
import type { AmpPreset, InsertAction, InsertInfo, InsertState, PluginList, Transport } from "./bridge/transport";

const NO_INSERTS: InsertState = { max: 8, routing: "", buses: [], missing: [], master: [], tracks: [] };
const NO_PLUGINS: PluginList = { scanning: false, failed: 0, skipped: [], plugins: [] };

export interface InsertsController {
  state: () => InsertState;
  plugins: () => PluginList;
  /** The last problem (a plugin that wouldn't load, …), for the status line of the panel. */
  problem: () => string | null;
  dismiss: () => void;
  /** The name of the plugin being loaded; loading can take a moment. */
  loading: (track?: number | null) => string | null;
  /** The inserts of one track, or of the master (`null`). */
  of: (track: number | null) => InsertInfo[];
  soloOnly: (track: number, applied: () => void) => Promise<void>;
  editRouting: <T extends object>(update: (routing: T) => void) => Promise<void>;
  /** A fader or knob of the routing moves (`key` names it); one undo step once it rests. */
  moveRouting: <T extends object>(key: string, update: (routing: T) => void) => Promise<void>;
  /** The fader or knob `key` rests: the number of its undo step. */
  routingRested: (key: string) => Promise<number | null>;
  refresh: () => Promise<void>;
  /** Loads the plugin list (and keeps asking while a scan runs). */
  loadPlugins: () => Promise<void>;
  rescan: () => Promise<void>;
  /** `preset`: the built-in amp starts with it (else with the one its track calls for). */
  add: (track: number | null, key: string, name: string, preset?: AmpPreset) => Promise<void>;
  chain: (track: number | null, file?: File) => Promise<void>;
  change: (id: number, change: InsertAction) => Promise<void>;
}

export function createInsertsController(transport: Transport, recorder: Recorder): InsertsController {
  const [state, setLoaded] = createSignal<InsertState>(NO_INSERTS, {
    equals: (a, b) => JSON.stringify(a) === JSON.stringify(b),
  });
  // A window closed by its own close button (#318) is noticed while one is open.
  const windows = watchPluginWindows(() => void refresh());
  onCleanup(() => windows.dispose());
  const setState = (next: InsertState) => {
    // The number of the undo step belongs to the answer, not to what is shown.
    const { step: _, ...shown } = next;
    setLoaded(shown);
    const all = [next.master, ...next.tracks, ...next.buses].flat();
    windows.update(
      all.some((i) => i.editorOpen),
      all.some((i) => i.format !== "built-in" && !i.crashed),
    );
  };
  const [plugins, setPlugins] = createSignal<PluginList>(NO_PLUGINS);
  const [problem, setProblem] = createSignal<string | null>(null);
  const [busy, setLoading] = createSignal<{ track: number | null; name: string } | null>(null);
  const loading = (track?: number | null) =>
    track === undefined || busy()?.track === track ? (busy()?.name ?? null) : null;
  let polling: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(polling));

  async function refresh(): Promise<void> {
    try {
      const next = await transport.inserts();
      setState(next);
      if (next.step !== undefined) recorder.noted(next.step);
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

  async function run(work: () => Promise<InsertState>, applied?: () => void): Promise<void> {
    setProblem(null);
    try {
      const next = await work();
      batch(() => {
        setState(next);
        applied?.();
      });
    } catch (error) {
      setProblem(m.insertError({ message: error instanceof Error ? error.message : String(error) }));
      void refresh();
    }
  }

  const routing = createRoutingWriter(transport, recorder, run);
  return {
    editRouting: (update) => routing.edit(update as (routing: object) => void),
    moveRouting: (key, update) => routing.move(key, update as (routing: object) => void),
    routingRested: routing.rested,
    // After the edits of the routing, so that an older one can't restore a solo.
    soloOnly: (track, applied) =>
      run(() => routing.alone(() => transport.changeInsert(0, { action: "soloOnly", track })), applied),
    state,
    plugins,
    problem,
    dismiss: () => setProblem(null),
    loading,
    of: (track) =>
      track === null
        ? state().master
        : track >= 1_000_000
          ? (state().buses[track - 1_000_000] ?? [])
          : (state().tracks[track] ?? []),
    refresh,
    loadPlugins,
    rescan: async () => {
      await transport.rescanPlugins();
      await loadPlugins();
    },
    add: async (track, key, name, preset) => {
      if (busy()) return;
      setLoading({ track, name });
      try {
        await run(() => recorder.run(() => transport.addInsert(track, key, preset), true));
      } finally {
        setLoading(null);
      }
    },
    chain: async (track, file) => {
      if (loading() !== null) return;
      setProblem(null);
      setLoading({ track, name: file?.name ?? m.mixSaveChain() });
      try {
        if (file) {
          if (file.size > 64 * 1024 * 1024) throw new Error(m.mixChainSize());
          const chain = await file.text();
          setState(await recorder.run(() => transport.loadChain(track, chain), true));
        } else await transport.saveChain(track);
      } catch (error) {
        setProblem(m.insertError({ message: error instanceof Error ? error.message : String(error) }));
        void refresh();
      } finally {
        setLoading(null);
      }
    },
    change: async (id, change) => {
      const plain = change.action === "editor" || (change.action === "amp" && !change.commit);
      if (plain) return run(() => transport.changeInsert(id, change));
      if (change.action !== "copy") return run(() => recorder.run(() => transport.changeInsert(id, change)));
      if (busy()) return;
      const s = state();
      const entry = [...s.master, ...s.tracks.flat(), ...s.buses.flat()].find((e) => e.id === id);
      if (!entry) return;
      setLoading({ track: change.track, name: entry.name });
      try {
        await run(() => recorder.run(() => transport.changeInsert(id, change), true));
      } finally {
        setLoading(null);
      }
    },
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
}

export function InsertPanel(props: InsertPanelProps) {
  const [query, setQuery] = createSignal("");
  let search: HTMLInputElement | undefined;
  let chainFile!: HTMLInputElement;

  const inserts = () => props.ctl.of(props.track);
  const full = () => inserts().length >= props.ctl.state().max;
  const [section, setSection] = createSignal<"all" | "main" | "simple">("all");
  const suite = createMemo(() =>
    props.ctl.plugins().plugins.filter((p) => p.vendor === "Taktloft" && p.format === "VST3"),
  );
  const main = createMemo(() => suite().filter((p) => !p.name.endsWith(" Simple")));
  const simple = createMemo(() => suite().filter((p) => p.name.endsWith(" Simple")));
  const matches = createMemo(() => {
    const words = query().toLowerCase().split(/\s+/).filter(Boolean);
    const items = section() === "all" ? props.ctl.plugins().plugins : section() === "main" ? main() : simple();
    return items.filter((p) => words.every((w) => `${p.name} ${p.vendor} ${p.format}`.toLowerCase().includes(w)));
  });

  if (props.pick) {
    void props.ctl.loadPlugins();
    queueMicrotask(() => search?.focus());
  }

  async function pick(key: string, name: string): Promise<void> {
    if (full() || props.ctl.loading()) return;
    await props.ctl.add(props.track, key, name);
    props.onClose();
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key !== "Escape") {
      // Typing in the search must not trigger the track list's or the score's shortcuts.
      if (event.target instanceof HTMLInputElement) event.stopPropagation();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    props.onClose();
  }

  return (
    <div class="inserts" role="group" aria-label={props.label} onKeyDown={keydown}>
      <Show when={!props.pick}>
        <div class="chain-actions">
          <input
            type="file"
            ref={chainFile}
            hidden
            accept=".tlchain"
            aria-label={m.mixLoadChain()}
            onChange={(e) => {
              const file = e.currentTarget.files?.[0];
              e.currentTarget.value = "";
              if (file) {
                void props.ctl.chain(props.track, file);
                props.onClose();
              }
            }}
          />
          <button
            type="button"
            class="chain-load"
            disabled={full() || !!props.ctl.loading()}
            title={m.mixAppendChain()}
            onClick={() => chainFile.click()}
          >
            {m.mixLoadChain()}
          </button>
          <button
            type="button"
            class="chain-save"
            disabled={!inserts().length || !!props.ctl.loading()}
            onClick={() => void props.ctl.chain(props.track)}
          >
            {m.mixSaveChain()}
          </button>
        </div>
      </Show>
      <Show when={props.ctl.loading(props.track)}>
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
      <Show when={props.pick}>
        <div class="picker">
          <Show when={suite().length}>
            <div class="suite-sections" role="group" aria-label="Taktloft Suite">
              <button type="button" aria-pressed={section() === "all"} onClick={() => setSection("all")}>
                {m.suiteAll()}
              </button>
              <button type="button" aria-pressed={section() === "main"} onClick={() => setSection("main")}>
                Taktloft <b>{main().length}</b>
              </button>
              <button type="button" aria-pressed={section() === "simple"} onClick={() => setSection("simple")}>
                Simple <b>{simple().length}</b>
              </button>
            </div>
          </Show>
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
                      else if (event.key === "ArrowUp")
                        move(item?.previousElementSibling?.firstElementChild ?? search ?? null);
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
              {m.insertFailed({ count: props.ctl.plugins().failed })} {props.ctl.plugins().skipped.join(", ")}
            </Show>
          </p>
          <div class="picker-buttons">
            <button type="button" disabled={props.ctl.plugins().scanning} onClick={() => void props.ctl.rescan()}>
              {m.insertRescan()}
            </button>
            <button type="button" onClick={props.onClose}>
              {m.insertCancel()}
            </button>
          </div>
        </div>
      </Show>
    </div>
  );
}
