// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The inspector's "Sound" section (M2, ADR 0006): what the chosen track plays on. Guitars and
// basses offer Taktloft Guitar or Taktloft Bass (an electric's amp is an insert), drums the
// Taktloft Rock Kit, every track the SoundFont and an instrument plugin (VST3 or CLAP) with its own window. A track nobody chose a
// sound for shows its default as the choice (#482): there is no "Automatic". The choice is
// saved with the song by the player. Where the SoundFont plays, a dropdown chooses its preset
// (#487): a variation of the track's program from the SoundFont's other banks, or on a drum
// track its kit. That is part of the song (the track's bank), an edit like any other.
//
// Everything is a radio button, a button or a text field, so Tab reaches it all; Enter in the
// search takes the first match and Escape closes it. Panels can live in pop-out windows, so
// nothing here touches the global `document`.

import "./sound.css";
import { createEffect, createMemo, createSignal, For, on, onCleanup, Show, onMount } from "solid-js";
import type { Recorder } from "../mixsteps";
import type { AppStore } from "../app/store";
import { DownloadEntries, MissingDownload, offeredInPicker } from "../downloads";
import { openHandbook } from "../help";
import { m } from "../i18n";
import { watchPluginWindows } from "../pluginwindows";
import { instrumentType } from "../tracks";
import type { SoundKind, SoundState, TrackSound, Transport } from "../bridge/transport";
import { registerSection } from "../shell/registry";
import { idText } from "../bridge/protocol";
import { editorApi } from "../editor-api";
import { change } from "./edit/inspection";
import { createHoverInfo } from "./hoverinfo";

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

export function createSoundController(
  transport: Transport,
  recorder: Pick<Recorder, "run" | "noted">,
  refreshOutputs?: () => Promise<void>,
): SoundController {
  const [state, setLoaded] = createSignal<SoundState>(NO_SOUNDS, {
    equals: (a, b) => JSON.stringify(a) === JSON.stringify(b),
  });
  const [problem, setProblem] = createSignal<string | null>(null);
  const [loading, setLoading] = createSignal<string | null>(null);
  let polling: ReturnType<typeof setTimeout> | undefined;
  // A window closed by its own close button (#318) is noticed while one is open.
  const windows = watchPluginWindows(() => void refresh());
  const setState = (next: SoundState) => {
    // The number of the undo step belongs to the answer, not to what is shown.
    const { step: _, ...shown } = next;
    setLoaded(shown);
    windows.update(
      next.tracks.some((t) => t.plugin?.editorOpen === true),
      next.tracks.some((t) => t.plugin?.crashed === false),
    );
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
        if (next.step !== undefined) recorder.noted(next.step);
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
        await run(() => recorder.run(() => transport.setSound(track, kind, plugin?.key), true));
        await refreshOutputs?.();
      } finally {
        setLoading(null);
      }
    },
    editor: (track, open) => run(() => transport.soundEditor(track, open)),
    restore: async () => {
      await run(() => transport.restoreSounds());
      await refreshOutputs?.();
    },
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
    controller = createSoundController(app.transport, { run: app.actions.recorded, noted: app.actions.noted }, () => app.inserts.refresh());
    controllers.set(app, controller);
  }
  return controller;
}

/** What a track plays, in words (while its choice can't be carried out). */
function playsText(sound: TrackSound): string {
  switch (sound.plays) {
    case "guitar":
      return sound.model === "bass" ? m.soundPlaysBass() : m.soundPlaysGuitar();
    case "kit":
      return m.soundPlaysKit();
    case "plugin":
      return m.soundPlaysPlugin({ name: sound.plugin?.name ?? "" });
    default:
      return m.soundPlaysSoundFont();
  }
}

/** What Taktloft's own guitar sound is for this track: a modelled electric guitar or bass that
 *  plays a DI into the amp, or an acoustic guitar with a wooden body and no amp (#344). */
function modelText(sound: TrackSound): string {
  switch (sound.model) {
    case "bass":
      return m.soundBassAmpHint();
    case "steel":
      return m.soundSteelHint();
    case "nylon":
      return m.soundNylonHint();
    default:
      return m.soundGuitarAmpHint();
  }
}

function optionText(kind: SoundKind, sound: TrackSound): string {
  switch (kind) {
    case "guitar":
      return sound.model === "bass" ? m.soundOptBass() : m.soundOptGuitar();
    case "kit":
      return m.soundOptKit();
    case "soundfont":
      return m.soundOptSoundFont();
    default:
      return sound.plugin?.crashed
        ? m.pluginStopped({ name: sound.plugin.name })
        : sound.plugin
          ? m.soundChosenPlugin({ name: sound.plugin.name })
          : m.soundChoosePlugin();
  }
}

/** What the chosen track plays, for a strip's one line (#726). */
function SoundValue(props: { app: AppStore }) {
  const ctl = controllerFor(props.app);
  onMount(() => void ctl.refresh());
  const sound = () => ctl.state().tracks[props.app.state.selection.track ?? 0];
  const chosen = () => {
    const s = sound();
    return s ? optionText(s.plays, s) : "";
  };
  return <>{chosen()}</>;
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
  createEffect(
    on(
      // Also when the tracks change places: each keeps its sound with it (#579); and when a
      // track changes its instrument, which changes what it can play and how the guitar sound
      // is named and explained (#344).
      () => [
        props.app.state.song.title,
        props.app.state.song.tracks.map((t) => `${t.staves[0] ? idText(t.staves[0]) : ""}:${t.instrument}:${t.program}:${t.bank}`).join(","),
      ],
      () => void ctl.refresh(),
    ),
  );
  onCleanup(ctl.dispose);
  // Another track: the picker is for the one it was opened on.
  createEffect(on(track, () => setPicking(false), { defer: true }));

  const isDrums = () => {
    const t = info();
    return t !== undefined && instrumentType(t) === "drums";
  };
  const matches = createMemo(() => {
    const words = query().toLowerCase().split(/\s+/).filter(Boolean);
    return (
      ctl
        .state()
        .instruments.filter((p) => words.every((w) => `${p.name} ${p.vendor} ${p.format}`.toLowerCase().includes(w)))
        // Drum plugins first on drum tracks.
        .sort((a, b) => (isDrums() ? Number(b.drum) - Number(a.drum) : 0))
    );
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

  // The SoundFont preset that plays: the track's bank, or on drums its kit. The song's track
  // list follows undo and redo; the sounds' copy is there before the first update.
  const presetValue = () => info()?.bank ?? sound()?.bank ?? 0;
  async function choosePreset(value: number): Promise<void> {
    const index = track();
    // The change names its track by ID, as the other track settings do.
    const found = await editorApi().inspectTrackBar(index, 0);
    const id = found?.track?.id;
    await change(props.app, { track: { ...(id === undefined ? {} : { track: id }), bank: value } }, true);
    void ctl.refresh();
  }

  // The kit is chosen but isn't there (yet): the SoundFont plays meanwhile.
  const kitProblem = () => {
    const s = sound();
    if (!s || s.choice !== "kit" || s.plays === "kit") return null;
    return ctl.state().kit.state === "loading" ? m.soundKitLoading() : m.soundKitMissing();
  };

  return (
    <Show when={sound()}>
      {(current) => (
        <fieldset class="sound" onKeyDown={keydown}>
          <legend>{m.soundGroupLabel({ track: info()?.name || m.trackUnnamed({ number: track() + 1 }) })}</legend>
          <For each={current().options}>
            {(kind) => {
              // The current model’s explanation shows next to the pointer over the option.
              const info = kind === "guitar" ? createHoverInfo(() => modelText(current())) : undefined;
              return (
              <div class="sound-choice">
                <label class="sound-option" {...info?.handlers} aria-description={info?.text()}>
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
                {/* What more there is to say about an option stands directly under it, and only
                    while it is the chosen one (#572). */}
                <div class="sound-details">
                  <Show when={kind === "kit" && current().choice === "kit"}>
                    <Show when={kitProblem()}>{(text) => <p class="sound-status">{text()}</p>}</Show>
                    <Show when={current().plays === "kit"}>
                      <p class="sound-note">{m.soundKitCredit()}</p>
                    </Show>
                    <Show when={current().coverage !== null && (current().coverage ?? 1) < 0.995}>
                      <p class="sound-note">
                        {m.soundKitCoverage({ percent: Math.round((current().coverage ?? 0) * 100) })}
                      </p>
                    </Show>
                  </Show>
                  <Show when={kind === "soundfont" && current().choice === "soundfont" && current().presets.length > 0}>
                    <label class="sound-preset">
                      <span>{isDrums() ? m.soundPresetKit() : m.soundPresetVariation()}</span>
                      <select
                        value={String(presetValue())}
                        disabled={busy()}
                        title={m.soundPresetHint()}
                        onChange={(event) => void choosePreset(Number(event.currentTarget.value))}
                      >
                        <For each={current().presets}>
                          {(preset) => (
                            <option
                              value={String(isDrums() ? preset.program : preset.bank)}
                              selected={(isDrums() ? preset.program : preset.bank) === presetValue()}
                            >
                              {preset.name}
                            </option>
                          )}
                        </For>
                      </select>
                    </label>
                  </Show>
                  <Show when={kind === "plugin"}>
                    <Show when={current().plugin}>
                      {(plugin) => (
                        <div class="sound-plugin">
                          <span class="sound-plugin-name">
                            {plugin().crashed ? m.pluginStopped({ name: plugin().name }) : plugin().name}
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
                              (
                                event.currentTarget.parentElement?.querySelector(".picker-item") as HTMLElement | null
                              )?.focus();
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
                                    if (event.key === "ArrowDown")
                                      move(item?.nextElementSibling?.firstElementChild ?? null);
                                    else if (event.key === "ArrowUp")
                                      move(item?.previousElementSibling?.firstElementChild ?? search ?? null);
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
                          <Show
                            when={
                              !ctl.state().scanning &&
                              matches().length === 0 &&
                              !offeredInPicker(query()) &&
                              ctl.state().instruments.length === 0
                            }
                          >
                            {" "}
                            <button
                              type="button"
                              class="help-link"
                              onClick={() => openHandbook("how-to/install-free-instruments")}
                            >
                              {m.soundPluginHelp()}
                            </button>
                          </Show>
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
                    <Show when={current().choice === "plugin" && isDrums()}>
                      <p class="sound-note">{m.soundDrumPluginHint()}</p>
                    </Show>
                  </Show>
                </div>
              </div>
              );
            }}
          </For>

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
    value: SoundValue,
    when: (app) => app.state.song.tracks[app.state.selection.track ?? 0] !== undefined,
    component: SoundSection,
  });
}
