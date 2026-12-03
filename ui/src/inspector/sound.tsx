// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The inspector's "Sound" section (M2, ADR 0006): what the chosen track plays on. Automatic
// (the player picks: the guitar engine with its amp, the Taktloft Rock Kit for drums, else the
// General MIDI sound), a built-in sound the track allows, or an instrument plugin (VST3 or
// CLAP) with its own window. The choice is saved with the song by the player.
//
// Everything is a radio button, a button or a text field, so Tab reaches it all; Enter in the
// search takes the first match and Escape closes it. Panels can live in pop-out windows, so
// nothing here touches the global `document`.

import "./sound.css";
import { createEffect, createMemo, createSignal, For, on, onCleanup, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { DownloadEntries, MissingDownload, offeredInPicker } from "../downloads";
import { m } from "../i18n";
import { watchPluginWindows } from "../pluginwindows";
import { instrumentType } from "../tracks";
import type { SoundKind, SoundState, TrackSound, Transport } from "../transport";
import { registerSection } from "../shell/registry";

const NO_SOUNDS: SoundState = { kit: { state: "missing" }, scanning: false, instruments: [], tracks: [] };

export interface SoundController {
  state: () => SoundState;
  /** The last problem (a plugin that wouldn't load, …). */
  problem: () => string | null;
  /** The name of the plugin being loaded; loading can take a moment. */
  loading: () => string | null;
  /** Reads the state; keeps asking while the kit loads or a scan runs. */
  refresh: () => Promise<void>;
  set: (track: number, kind: SoundKind, plugin?: { key: string; name: string }) => Promise<void>;
  editor: (track: number, open: boolean) => Promise<void>;
  rescan: () => Promise<void>;
  /** Loads the song's missing instrument plugins again (after a download). */
  restore: () => Promise<void>;
  dispose: () => void;
}

export function createSoundController(transport: Transport): SoundController {
  const [state, setLoaded] = createSignal<SoundState>(NO_SOUNDS);
  const [problem, setProblem] = createSignal<string | null>(null);
  const [loading, setLoading] = createSignal<string | null>(null);
  let polling: ReturnType<typeof setTimeout> | undefined;
  // A window closed by its own close button (#318) is noticed while one is open.
  const windows = watchPluginWindows(() => void refresh());
  const setState = (next: SoundState) => {
    setLoaded(next);
    windows.update(next.tracks.some((t) => t.plugin?.editorOpen === true));
  };
  const dispose = () => {
    clearTimeout(polling);
    windows.dispose();
  };

  // Several parts ask at once (the inspector, every mixer strip's switch): one request.
  let pending: Promise<void> | null = null;
  function refresh(): Promise<void> {
    pending ??= (async () => {
      clearTimeout(polling);
      try {
        const next = await transport.sounds();
        setState(next);
        if (next.kit.state === "loading" || next.scanning) polling = setTimeout(() => void refresh(), 600);
      } catch {
        // Without a player the state stays as it was.
      } finally {
        pending = null;
      }
    })();
    return pending;
  }

  async function run(work: () => Promise<SoundState>): Promise<void> {
    setProblem(null);
    try {
      setState(await work());
    } catch (error) {
      setProblem(m.soundError({ message: error instanceof Error ? error.message : String(error) }));
      void refresh();
    }
  }

  return {
    state,
    problem,
    loading,
    refresh,
    dispose,
    set: async (track, kind, plugin) => {
      setLoading(plugin?.name ?? null);
      try {
        await run(() => transport.setSound(track, kind, plugin?.key));
      } finally {
        setLoading(null);
      }
    },
    editor: (track, open) => run(() => transport.soundEditor(track, open)),
    restore: () => run(() => transport.restoreSounds()),
    rescan: async () => {
      await transport.rescanPlugins();
      await refresh();
    },
  };
}

const controllers = new WeakMap<AppStore, SoundController>();

/** The one sound controller of a window's app store: the inspector and the mixer share it. */
export function controllerFor(app: AppStore): SoundController {
  let controller = controllers.get(app);
  if (!controller) {
    controller = createSoundController(app.transport);
    controllers.set(app, controller);
  }
  return controller;
}

function ampName(amp: NonNullable<TrackSound["amp"]>): string {
  return { clean: m.soundAmpClean(), crunch: m.soundAmpCrunch(), "high-gain": m.soundAmpHighGain(), bass: m.soundAmpBass() }[amp];
}

/** What a track plays, in words (the Automatic line). */
function playsText(sound: TrackSound): string {
  switch (sound.plays) {
    case "guitar":
      return m.soundPlaysGuitar({ amp: sound.amp ? ampName(sound.amp) : "" });
    case "guitar-clean":
      return m.soundPlaysGuitarClean();
    case "kit":
      return m.soundPlaysKit();
    case "plugin":
      return m.soundPlaysPlugin({ name: sound.plugin?.name ?? "" });
    default:
      return m.soundPlaysSoundFont();
  }
}

function optionText(kind: SoundKind, sound: TrackSound): string {
  switch (kind) {
    case "auto":
      return m.soundAuto({ plays: playsText(sound) });
    case "guitar":
      return m.soundOptGuitar();
    case "guitar-clean":
      return m.soundPlaysGuitarClean();
    case "kit":
      return m.soundPlaysKit();
    case "soundfont":
      return m.soundPlaysSoundFont();
    default:
      return sound.plugin ? m.soundChosenPlugin({ name: sound.plugin.name }) : m.soundChoosePlugin();
  }
}

/**
 * The switch between the clean DI signal and Taktloft's amp simulation for a guitar or bass
 * track (the mixer strip has it at the top, the inspector's Sound section too). With DI the
 * track's inserts get the plain guitar, for an amp plugin such as Neural Amp Modeler. Nothing
 * for tracks the guitar engine can't play.
 */
export function AmpSwitch(props: { app: AppStore; track: number; compact?: boolean }) {
  const ctl = controllerFor(props.app);
  // The state is read when the switch appears and when another song or track list is open.
  createEffect(on(() => [props.app.state.song.title, props.app.state.song.tracks.length], () => void ctl.refresh()));
  const sound = (): TrackSound | undefined => ctl.state().tracks[props.track];
  const available = () => {
    const s = sound();
    return s !== undefined && s.options.includes("guitar") && s.options.includes("guitar-clean");
  };
  const name = () => props.app.state.song.tracks[props.track]?.name || m.trackUnnamed({ number: props.track + 1 });
  const set = (kind: SoundKind) => {
    if (sound()?.plays !== kind) void ctl.set(props.track, kind);
  };
  return (
    <Show when={available()} fallback={props.compact ? <div class="amp-switch-space" /> : null}>
      <div class="amp-switch" classList={{ compact: props.compact === true }} role="group" aria-label={m.soundAmpSwitchOf({ track: name() })}>
        <Show when={!props.compact}>
          <span class="amp-switch-label">{m.soundAmpSwitch()}</span>
        </Show>
        <button
          type="button"
          class="amp-switch-di"
          aria-pressed={sound()?.plays === "guitar-clean"}
          title={m.soundDiTooltip()}
          disabled={ctl.loading() !== null}
          onClick={() => set("guitar-clean")}
        >
          {m.soundDiShort()}
        </button>
        <button
          type="button"
          class="amp-switch-amp"
          aria-pressed={sound()?.plays === "guitar"}
          title={m.soundAmpTooltip({ amp: sound()?.amp ? ampName(sound()!.amp!) : "" })}
          disabled={ctl.loading() !== null}
          onClick={() => set("guitar")}
        >
          {m.soundAmpShort()}
        </button>
      </div>
    </Show>
  );
}

export function SoundSection(props: { app: AppStore }) {
  const ctl = controllerFor(props.app);
  const track = () => props.app.state.selection.track ?? 0;
  const info = () => props.app.state.song.tracks[track()];
  const sound = (): TrackSound | undefined => ctl.state().tracks[track()];
  const [picking, setPicking] = createSignal(false);
  const [query, setQuery] = createSignal("");
  // Bumped to draw the radio buttons from the state again (a click the player didn't take).
  const [redraw, setRedraw] = createSignal(0);
  let search: HTMLInputElement | undefined;
  let chooser: HTMLButtonElement | undefined;

  // The state is read when the section appears, when another song is open and after what the
  // other panels may have changed.
  createEffect(on(() => [props.app.state.song.title, props.app.state.song.tracks.length], () => void ctl.refresh()));
  onCleanup(ctl.dispose);
  // Another track: the picker is for the one it was opened on.
  createEffect(on(track, () => setPicking(false), { defer: true }));

  const isDrums = () => {
    const t = info();
    return t !== undefined && instrumentType(t) === "drums";
  };
  const matches = createMemo(() => {
    const words = query().toLowerCase().split(/\s+/).filter(Boolean);
    return ctl
      .state()
      .instruments.filter((p) => words.every((w) => `${p.name} ${p.vendor} ${p.format}`.toLowerCase().includes(w)))
      // Drum plugins first on drum tracks.
      .sort((a, b) => (isDrums() ? Number(b.drum) - Number(a.drum) : 0));
  });
  const busy = () => ctl.loading() !== null;

  function openPicker(): void {
    setPicking(true);
    setQuery("");
    void ctl.refresh();
    queueMicrotask(() => search?.focus());
  }

  function closePicker(): void {
    setPicking(false);
    setRedraw((n) => n + 1);
    queueMicrotask(() => chooser?.focus());
  }

  async function pick(plugin: { key: string; name: string }): Promise<void> {
    setPicking(false);
    await ctl.set(track(), "plugin", plugin);
    setRedraw((n) => n + 1);
    chooser?.focus();
  }

  function choose(kind: SoundKind): void {
    if (kind === "plugin") {
      // A plugin already chosen stays; the picker replaces it.
      openPicker();
      return;
    }
    setPicking(false);
    void ctl.set(track(), kind).then(() => setRedraw((n) => n + 1));
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key !== "Escape") {
      // Typing in the search must not trigger the score's shortcuts.
      if (event.target instanceof HTMLInputElement && event.target.type === "search") event.stopPropagation();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    if (picking()) closePicker();
    else props.app.actions.focusScore();
  }

  const kitProblem = () => {
    const s = sound();
    if (!s || !isDrums()) return null;
    const state = ctl.state().kit.state;
    if (s.options.includes("kit")) return null;
    return state === "loading" ? m.soundKitLoading() : m.soundKitMissing();
  };

  return (
    <Show when={sound()}>
      {(current) => (
        <fieldset class="sound" onKeyDown={keydown}>
          <legend>{m.soundGroupLabel({ track: info()?.name || m.trackUnnamed({ number: track() + 1 }) })}</legend>
          <AmpSwitch app={props.app} track={track()} />
          <Show when={current().plays === "guitar-clean"}>
            <p class="sound-note">{m.soundDiHint()}</p>
          </Show>
          <For each={current().options}>
            {(kind) => (
              <label class="sound-option">
                <input
                  type="radio"
                  name={`sound-${track()}`}
                  value={kind}
                  checked={(redraw(), current().choice === kind)}
                  disabled={busy()}
                  onChange={() => choose(kind)}
                />
                <span>{optionText(kind, current())}</span>
              </label>
            )}
          </For>

          <Show when={current().plugin}>
            {(plugin) => (
              <div class="sound-plugin">
                <span class="sound-plugin-name">
                  {plugin().name}
                  <span class="insert-format">{plugin().format}</span>
                </span>
                <button
                  type="button"
                  disabled={!plugin().editor}
                  aria-pressed={plugin().editorOpen}
                  aria-label={m.soundEditorNamed({ name: plugin().name })}
                  title={plugin().editor ? m.soundEditorTooltip() : m.soundNoEditor()}
                  onClick={() => void ctl.editor(track(), !plugin().editorOpen)}
                >
                  {m.soundEditorShow()}
                </button>
                <button type="button" ref={chooser} disabled={busy()} onClick={openPicker}>
                  {m.soundChoosePlugin()}
                </button>
              </div>
            )}
          </Show>

          <Show when={picking()}>
            <div class="sound-picker">
              <input
                type="search"
                ref={search}
                class="picker-search"
                value={query()}
                placeholder={m.soundPluginSearchPlaceholder()}
                aria-label={m.soundPluginSearch()}
                onInput={(event) => setQuery(event.currentTarget.value)}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    const first = matches()[0];
                    if (first) void pick(first);
                  } else if (event.key === "ArrowDown") {
                    event.preventDefault();
                    (event.currentTarget.parentElement?.querySelector(".picker-item") as HTMLElement | null)?.focus();
                  }
                }}
              />
              <ul class="picker-list" aria-label={m.soundPluginResults()}>
                <For each={matches()}>
                  {(plugin) => (
                    <li>
                      <button
                        type="button"
                        class="picker-item"
                        onClick={() => void pick(plugin)}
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
                        <Show when={plugin.drum}>
                          <span class="insert-format">{m.soundPluginDrumTag()}</span>
                        </Show>
                      </button>
                    </li>
                  )}
                </For>
                <DownloadEntries query={query()} onInstalled={(plugin) => void pick(plugin)} />
              </ul>
              <p class="sound-status" role="status">
                {ctl.state().scanning
                  ? m.soundScanning()
                  : matches().length === 0 && !offeredInPicker(query())
                    ? ctl.state().instruments.length === 0
                      ? m.soundPluginNone()
                      : m.soundPluginNoMatch()
                    : ""}
              </p>
              <div class="picker-buttons">
                <button type="button" disabled={ctl.state().scanning} onClick={() => void ctl.rescan()}>
                  {m.soundRescan()}
                </button>
                <button type="button" onClick={closePicker}>
                  {m.soundCancel()}
                </button>
              </div>
            </div>
          </Show>

          <Show when={ctl.loading()}>
            {(name) => (
              <p class="sound-status" role="status">
                {m.soundLoading({ name: name() })}
              </p>
            )}
          </Show>
          <Show when={ctl.problem()}>
            {(problem) => (
              <p class="sound-status problem" role="alert">
                {problem()}
              </p>
            )}
          </Show>
          <Show when={current().missing}>
            {(name) => (
              <>
                <p class="sound-status" role="status">
                  {m.soundMissing({ name: name(), plays: playsText(current()) })}
                </p>
                <MissingDownload name={name()} onInstalled={() => void ctl.restore()} />
              </>
            )}
          </Show>
          <Show when={kitProblem()}>
            {(text) => <p class="sound-status">{text()}</p>}
          </Show>
          <Show when={current().plays === "kit"}>
            <p class="sound-note">{m.soundKitCredit()}</p>
          </Show>
          <Show when={current().choice === "kit" && current().coverage !== null && (current().coverage ?? 1) < 0.995}>
            <p class="sound-note">{m.soundKitCoverage({ percent: Math.round((current().coverage ?? 0) * 100) })}</p>
          </Show>
          <Show when={current().choice === "plugin" && isDrums()}>
            <p class="sound-note">{m.soundDrumPluginHint()}</p>
          </Show>
        </fieldset>
      )}
    </Show>
  );
}

let registered = false;

/** Replaces the inspector's placeholder "track.sound" section. */
export function registerSoundSection(): void {
  if (registered) return;
  registered = true;
  registerSection({
    id: "track.sound",
    override: true,
    host: "inspector",
    group: "track",
    order: 30,
    title: () => m.inspectorSound(),
    when: (app) => app.state.song.tracks[app.state.selection.track ?? 0] !== undefined,
    component: SoundSection,
  });
}
