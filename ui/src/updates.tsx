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
// One click on "Update and restart" does it all: it downloads in the background with a
// progress bar and a Cancel, then asks about unsaved changes as closing the window does
// (`confirmAll`), then installs. If the user says "cancel" there, the update stays downloaded
// and the panel offers "Restart now". The pre-release channel is a setting too ("Also offer
// pre-releases"): releases whose tag has a hyphen, `v1.2.0-rc.1` (host: releases.rs).
// Where the host can't update (a browser, a build from source) nothing of this shows.

import "./updates.css";
import { createSignal, type JSX, onCleanup, Show } from "solid-js";
import { onSetting, settingValue } from "./app/settings";
import { type Transport, type UpdateState, NO_UPDATES } from "./bridge/transport";
import { openHandbook } from "./help";
import { Icon } from "./icon";
import { m } from "./i18n";
import { menuPosition } from "./menuposition";

export interface UpdateController {
  state: () => UpdateState;
  /** Whether a look for updates is running. */
  checking: () => boolean;
  /** Why the last install failed (the state's own `error` says why a look or download did). */
  problem: () => string | null;
  /** Looks for an update now. */
  check: () => Promise<void>;
  /** Downloads the update on offer, then restarts into it. */
  update: () => Promise<void>;
  /** Installs a downloaded update (after asking about unsaved changes). */
  restart: () => Promise<void>;
  cancel: () => Promise<void>;
}

const POLL_MS = 400;
/** A long-running window looks again after this long. */
const RECHECK_MS = 12 * 60 * 60 * 1000;
/** The first look waits, so it doesn't compete with opening the window. */
const FIRST_CHECK_MS = 5000;

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

export function createUpdateController(transport: Transport, confirmAll: () => Promise<boolean>): UpdateController {
  const [state, setState] = createSignal<UpdateState>(NO_UPDATES);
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

  async function restart(): Promise<void> {
    setProblem(null);
    // The same question as closing the window: save, discard, or stay (then it stays ready).
    if (!(await confirmAll())) return;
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
    const now = state().phase === "downloading" ? await follow() : state();
    if (now.phase === "ready") await restart();
  }

  async function cancel(): Promise<void> {
    setState(await transport.updateCancel());
  }

  // At start: whether this build updates, and what a download that began before a reload does.
  void refresh().then((now) => {
    if (now.unsupported) return;
    if (now.phase === "downloading") void follow();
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

  return { state, checking, problem, check, update, restart, cancel };
}

let controller: UpdateController | null = null;

/** The window's update controller (main.ts makes it with the window's transport). */
export function initUpdates(transport: Transport, confirmAll: () => Promise<boolean>): UpdateController {
  controller ??= createUpdateController(transport, confirmAll);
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
          <Show when={state().phase === "ready"}>{m.updateReady({ version: versionText(state()) })}</Show>
          <Show when={state().phase === "installing"}>{m.updateInstalling({ version: versionText(state()) })}</Show>
        </p>
        <Show when={state().phase === "downloading"}>
          {/* Two bars: one without `value` is indeterminate, and setting `value` or `max` to
              `undefined` throws, which stops the whole UI from reacting (#607). */}
          <Show when={state().total > 0} fallback={<progress aria-label={m.updateProgressLabel()} />}>
            <progress max={100} value={percent()} aria-label={m.updateProgressLabel()} />
          </Show>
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
              {m.updateRestartNow()}
            </button>
            {whatsNew()}
          </Show>
        </div>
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
