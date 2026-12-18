// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Updating Taktloft from inside the app (#252). The host does the work (apps/desktop/src/
// updates.rs): it looks for a newer release of the user's channel, downloads its installer,
// checks the signature, installs it and starts the new version. This side keeps the
// state (`createUpdateController`), looks by itself once a while if the setting says so
// ("Check for updates automatically", on by default), and shows it in two places: a button in
// the title bar, which appears when an update is on offer and opens a small panel, and the
// settings' Updates section. Both show the same `UpdatePanel`.
//
// Two steps, each started by a click (#661): "Download update" downloads in the background
// with a progress bar and a Cancel and then waits; the user restarts when it suits them. The
// panel then lists the open songs and which have unsaved changes, and says they all come back:
// the host closes the songs so that their autosave journals stay, and the new version opens
// them again by itself, so nothing is asked and nothing is lost ("Save changes first" is there
// for people who want the files written). The pre-release channel is a setting too ("Also offer
// pre-releases"): releases whose tag has a hyphen, `v1.2.0-rc.1` (host: releases.rs).
// Where the host can't update (a browser, a build from source) nothing of this shows.

import "./updates.css";
import { createSignal, For, type JSX, onCleanup, Show } from "solid-js";
import { onSetting, settingValue } from "./app/settings";
import { type Transport, type UpdateState, NO_UPDATES } from "./bridge/transport";
import { openHandbook } from "./help";
import { Icon } from "./icon";
import { m } from "./i18n";
import { menuPosition } from "./menuposition";

/** What the update panel needs from the songs of the window. */
export interface UpdateHooks {
  /** The open songs in tab order, with whether each has unsaved changes. */
  openSongs(): Promise<OpenSong[]>;
  /** Saves every song with unsaved changes; false if one wasn't saved. */
  saveAll(): Promise<boolean>;
}

export interface OpenSong {
  name: string;
  dirty: boolean;
}

export interface UpdateController {
  state: () => UpdateState;
  /** The open songs, for the panel to say what comes back after the restart. */
  songs: () => OpenSong[];
  refreshSongs: () => Promise<void>;
  /** Saves the songs with unsaved changes (the restart doesn't need it). */
  saveFirst: () => Promise<void>;
  /** Whether a look for updates is running. */
  checking: () => boolean;
  /** Why the last install failed (the state's own `error` says why a look or download did). */
  problem: () => string | null;
  /** Looks for an update now. */
  check: () => Promise<void>;
  /** Downloads the update on offer, then waits for the user to restart. */
  update: () => Promise<void>;
  /** Installs a downloaded update and restarts into it; the songs and their unsaved changes
   *  come back. */
  restart: () => Promise<void>;
  cancel: () => Promise<void>;
}

const POLL_MS = 400;
/** While an update is downloaded, the list of songs is read again this often. */
const SONGS_MS = 2000;
/** A long-running window looks again after this long. */
const RECHECK_MS = 12 * 60 * 60 * 1000;
/** The first look waits, so it doesn't compete with opening the window. */
const FIRST_CHECK_MS = 5000;

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

export function createUpdateController(transport: Transport, hooks: UpdateHooks): UpdateController {
  const [state, setState] = createSignal<UpdateState>(NO_UPDATES);
  const [songs, setSongs] = createSignal<OpenSong[]>([]);
  const [checking, setChecking] = createSignal(false);
  const [problem, setProblem] = createSignal<string | null>(null);

  async function refresh(): Promise<UpdateState> {
    const next = await transport.updateState().catch(() => NO_UPDATES);
    setState(next);
    return next;
  }

  const wantsPrereleases = () => settingValue<boolean>("prereleases");

  async function check(): Promise<void> {
    if (state().unsupported || checking()) return;
    setChecking(true);
    try {
      setState(await transport.updateCheck(wantsPrereleases()));
    } catch (error) {
      setState({ ...state(), error: error instanceof Error ? error.message : String(error) });
    } finally {
      setChecking(false);
    }
  }

  /** Follows a running download until it is ready or stopped. */
  async function follow(): Promise<UpdateState> {
    for (;;) {
      const now = await refresh();
      if (now.phase !== "downloading") return now;
      await sleep(POLL_MS);
    }
  }

  async function refreshSongs(): Promise<void> {
    setSongs(await hooks.openSongs().catch(() => songs()));
  }

  async function saveFirst(): Promise<void> {
    await hooks.saveAll().catch(() => false);
    await refreshSongs();
  }

  async function restart(): Promise<void> {
    setProblem(null);
    // Nothing is asked: the unsaved changes stay in their journals and come back (#661).
    setState({ ...state(), phase: "installing" });
    try {
      await transport.updateInstall();
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
      await refresh();
    }
  }

  async function update(): Promise<void> {
    setProblem(null);
    setState(await transport.updateDownload());
    if (state().phase === "downloading") await follow();
    if (state().phase === "ready") await refreshSongs();
  }

  async function cancel(): Promise<void> {
    setState(await transport.updateCancel());
  }

  // At start: whether this build updates, and what a download that began before a reload does.
  void refresh().then((now) => {
    if (now.unsupported) return;
    if (now.phase === "downloading") void follow().then((after) => (after.phase === "ready" ? refreshSongs() : undefined));
    if (now.phase === "ready") void refreshSongs();
    if (settingValue<boolean>("checkUpdates")) setTimeout(() => void check(), FIRST_CHECK_MS);
  });
  const again = setInterval(() => {
    if (settingValue<boolean>("checkUpdates")) void check();
  }, RECHECK_MS);
  // Changing the channel looks at once, so the answer is what the user chose.
  onSetting<boolean>("prereleases", () => void check());
  onSetting<boolean>("checkUpdates", (on) => {
    if (on) void check();
  });
  void again;
  // A downloaded update waits for the user: the songs it will bring back stay current.
  setInterval(() => {
    if (state().phase === "ready") void refreshSongs();
  }, SONGS_MS);

  return { state, songs, refreshSongs, saveFirst, checking, problem, check, update, restart, cancel };
}

let controller: UpdateController | null = null;

/** The window's update controller (main.ts makes it with the window's transport). */
export function initUpdates(transport: Transport, hooks: UpdateHooks): UpdateController {
  controller ??= createUpdateController(transport, hooks);
  return controller;
}

export function updateController(): UpdateController | null {
  return controller;
}

/** Whether the settings show an Updates section: only where the host updates. */
export function hasUpdates(): boolean {
  return controller !== null && controller.state().unsupported === null;
}

const mb = (bytes: number) => Math.round(bytes / 1_000_000);

function versionText(state: UpdateState): string {
  return state.prerelease ? m.updatePrereleaseVersion({ version: state.version ?? "" }) : (state.version ?? "");
}

/** What the update is doing, in words and controls. */
export function UpdatePanel(): JSX.Element {
  const updates = controller!;
  const state = updates.state;
  const percent = () => (state().total > 0 ? Math.floor((state().done * 100) / state().total) : 0);
  const error = () => updates.problem() ?? state().error;
  const restartLabel = () => {
    const count = updates.songs().length;
    return count === 0 ? m.updateRestartNow() : count === 1 ? m.updateRestartReopenOne() : m.updateRestartReopenMany({ count });
  };
  const whatsNew = () => (
    <button type="button" class="update-link" onClick={() => openHandbook("whats-new", state().version ?? undefined)}>
      {m.updateWhatsNew()}
    </button>
  );
  return (
    <div class="update-panel" data-phase={state().phase} role="group" aria-label={m.settingsUpdates()}>
      <Show
        when={state().phase === "available" || state().phase === "downloading" || state().phase === "ready" || state().phase === "installing"}
        fallback={
          <>
            <p class="update-text" role="status">
              {updates.checking() ? m.updateChecking() : state().phase === "upToDate" ? m.updateUpToDate({ version: state().current }) : m.updateRunning({ version: state().current })}
            </p>
            <div class="update-row">
              <button type="button" id="update-check" disabled={updates.checking()} onClick={() => void updates.check()}>
                {m.updateCheckNow()}
              </button>
            </div>
          </>
        }
      >
        <p class="update-text" role="status">
          <Show when={state().phase === "available"}>{m.updateAvailable({ version: versionText(state()) })}</Show>
          <Show when={state().phase === "downloading"}>
            {state().total > 0
              ? m.updateDownloading({ version: versionText(state()), percent: percent(), done: mb(state().done), total: mb(state().total) })
              : m.updateDownloadingUnknown({ version: versionText(state()) })}
          </Show>
          <Show when={state().phase === "ready"}>
            {updates.songs().length > 0 ? m.updateReadyWithSongs({ version: versionText(state()) }) : m.updateReady({ version: versionText(state()) })}
          </Show>
          <Show when={state().phase === "installing"}>{m.updateInstalling({ version: versionText(state()) })}</Show>
        </p>
        <Show when={state().phase === "downloading"}>
          {/* Two bars: one without `value` is indeterminate, and setting `value` or `max` to
              `undefined` throws, which stops the whole UI from reacting (#607). */}
          <Show when={state().total > 0} fallback={<progress aria-label={m.updateProgressLabel()} />}>
            <progress max={100} value={percent()} aria-label={m.updateProgressLabel()} />
          </Show>
        </Show>
        <Show when={state().phase === "ready" && updates.songs().length > 0}>
          <ul class="update-songs" aria-label={m.updateSongsLabel()}>
            <For each={updates.songs()}>
              {(song) => (
                <li data-dirty={song.dirty}>
                  <span class="update-song-name">{song.name}</span>
                  <span class="update-song-state">{song.dirty ? m.updateSongKept() : m.updateSongClean()}</span>
                </li>
              )}
            </For>
          </ul>
        </Show>
        <div class="update-row">
          <Show when={state().phase === "available"}>
            <button type="button" id="update-install" class="update-primary" onClick={() => void updates.update()}>
              {m.updateInstall()}
            </button>
            {whatsNew()}
          </Show>
          <Show when={state().phase === "downloading"}>
            <button type="button" id="update-cancel" onClick={() => void updates.cancel()}>
              {m.downloadCancel()}
            </button>
          </Show>
          <Show when={state().phase === "ready"}>
            <button type="button" id="update-restart" class="update-primary" onClick={() => void updates.restart()}>
              {restartLabel()}
            </button>
          </Show>
        </div>
        <Show when={state().phase === "ready"}>
          <div class="update-row">
            <Show when={updates.songs().some((song) => song.dirty)}>
              <button type="button" id="update-save" onClick={() => void updates.saveFirst()}>
                {m.updateSaveFirst()}
              </button>
            </Show>
            {whatsNew()}
          </div>
        </Show>
      </Show>
      <Show when={error()}>{(text) => <p class="update-text update-problem" role="alert">{m.updateFailed({ message: text() })}</p>}</Show>
    </div>
  );
}

/** The title bar's button: only while there is something to do (an update on offer, being
 *  downloaded or ready); it opens the update panel under itself. */
export function UpdateButton(): JSX.Element {
  const updates = controller!;
  const [open, setOpen] = createSignal(false);
  const [position, setPosition] = createSignal({ right: 0, top: 0, maxHeight: 0 });
  let button!: HTMLButtonElement;
  let panel: HTMLDivElement | undefined;
  const visible = () => !updates.state().unsupported && ["available", "downloading", "ready", "installing"].includes(updates.state().phase);

  function toggle(): void {
    if (open()) {
      setOpen(false);
      return;
    }
    // Fixed under the button: the toolbar clips what overflows it, and it is zoomed.
    const zoom = Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
    // The button is at the window's right edge: the panel ends where the button ends.
    const rect = button.getBoundingClientRect();
    const { top, maxHeight } = menuPosition(rect, zoom);
    setPosition({ right: Math.max(0, window.innerWidth - rect.right) / zoom, top, maxHeight });
    setOpen(true);
    if (updates.state().phase === "ready") void updates.refreshSongs();
  }
  const outside = (event: MouseEvent) => {
    if (open() && !panel?.contains(event.target as Node) && !button.contains(event.target as Node)) setOpen(false);
  };
  const escape = (event: KeyboardEvent) => {
    if (open() && event.key === "Escape") {
      setOpen(false);
      button.focus();
    }
  };
  document.addEventListener("mousedown", outside);
  document.addEventListener("keydown", escape);
  onCleanup(() => {
    document.removeEventListener("mousedown", outside);
    document.removeEventListener("keydown", escape);
  });

  const label = () => {
    const state = updates.state();
    if (state.phase === "downloading" && state.total > 0) return `${Math.floor((state.done * 100) / state.total)} %`;
    return state.phase === "ready" || state.phase === "installing" ? m.updateButtonRestart() : m.updateButton();
  };
  return (
    <Show when={visible()}>
      <button
        type="button"
        id="update-button"
        ref={button}
        title={m.updateButtonTooltip({ version: updates.state().version ?? "" })}
        aria-expanded={open()}
        aria-haspopup="true"
        onClick={toggle}
      >
        <Icon name="download" />
        <span>{label()}</span>
      </button>
      <Show when={open()}>
        <div
          id="update-popover"
          ref={panel}
          style={{ right: `${position().right}px`, top: `${position().top}px`, "max-height": `${position().maxHeight}px` }}
        >
          <UpdatePanel />
        </div>
      </Show>
    </Show>
  );
}
