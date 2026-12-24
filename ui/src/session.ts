// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Saving, the unsaved-changes mark and prompt, and what lets the app come back after a crash
// or a restart (ADR 0007): the engine journals every change on its own; this keeps the view
// (mode, zoom, scroll, cursor, shown tracks) and the dirty state in step with the host.

import { m } from "./i18n";
import type { ScoreView } from "./view";
import { PLACE_KEY, type SongPlace, type Transport } from "./bridge/transport";
import { asDone, asError } from "./messagestack";
import type { ShowMessage } from "./messagestackview";

export interface SessionHooks {
  /** The song's name for the title changed or it became (un)modified: show it again. */
  refreshTitle(): void;
  /** The file name the title falls back to, after a save under another name. */
  setFileName(name: string): void;
  showMessage: ShowMessage;
  /** Before the window closes: asks about the unsaved changes of every song (the one in
   * front is asked about by `confirmUnsaved`). True if the window may close. */
  confirmAll(): Promise<boolean>;
  /** Whether any song of the window has unsaved changes. */
  anyDirty(): boolean;
  /** The song goes to the back or away: what waits to be remembered with it is sent now. */
  leaving(): Promise<void>;
  /** The name the song in front has on its tab (its file name once saved). */
  tabName(): string;
}

export type Decision = "saved" | "discard" | "cancel";

export interface SessionHandle {
  /** Saves the song (`asNew`: asks for a name even if it has a file). True if it was saved. */
  save(asNew: boolean): Promise<boolean>;
  /** Asks the host whether the song has unsaved changes (the view's flag is only as new as
   * the last update). */
  refreshDirty(): Promise<boolean>;
  /** If the song has unsaved changes, asks what to do with them: save, discard or cancel. */
  confirmUnsaved(): Promise<Decision>;
  /** Sends the view to the host now (it does so once a second on its own). */
  sendView(): Promise<void>;
  /** The song goes to the back or away: sends its view and remembers its place now. */
  leave(): Promise<void>;
  /** While another song comes to the front, the view isn't sent (it would go to the wrong
   * song) and the dirty mark isn't asked for. */
  hold(on: boolean): void;
}

const SYNC_MS = 1000;
/** How long the view rests before the song's place is remembered. */
const PLACE_MS = 2000;

export function installSession(view: ScoreView, transport: Transport, hooks: SessionHooks): SessionHandle {
  let lastView = "";
  let saving = false;
  let held = false;

  async function refreshDirty(): Promise<boolean> {
    if (held) return view.dirty;
    try {
      const info = await transport.songInfo();
      if (info.dirty !== view.dirty) {
        view.dirty = info.dirty;
        hooks.refreshTitle();
      }
      return info.dirty;
    } catch {
      return view.dirty;
    }
  }

  async function sendView(): Promise<void> {
    if (held) return;
    const state = view.viewState();
    const text = JSON.stringify(state);
    if (text === lastView) return;
    lastView = text;
    const { x, y, cursor, tracks } = state;
    place = { x, y, cursor, tracks };
    clearTimeout(placeTimer);
    placeTimer = setTimeout(() => void keepPlace(), PLACE_MS);
    try {
      await transport.setViewState(state);
    } catch {
      lastView = "";
    }
  }

  /** The song's place is remembered with its file once the view rests for a moment, not with
   * every step of a scroll. */
  let placeTimer: ReturnType<typeof setTimeout> | undefined;
  let place: SongPlace | null = null;
  async function keepPlace(): Promise<void> {
    clearTimeout(placeTimer);
    const value = place;
    place = null;
    if (value) await transport.setSongData(PLACE_KEY, value).catch(() => undefined); // Only for next time.
  }

  async function save(asNew: boolean): Promise<boolean> {
    if (saving) return false;
    saving = true;
    // Says "Saving …" while it runs and how it ended after.
    const progress = hooks.showMessage(m.saving({ name: view.system?.title || "…" }), { busy: true });
    try {
      const result = await transport.save(asNew);
      if (result.status === "cancelled") {
        progress.close();
        return false;
      }
      // Edits made while the file was written stay marked: the host knows.
      await refreshDirty();
      hooks.setFileName(result.name);
      hooks.refreshTitle();
      progress.update(m.saved({ name: result.name }), asDone);
      return true;
    } catch (error) {
      progress.update(m.saveFailed({ name: view.system?.title || "", detail: error instanceof Error ? error.message : String(error) }), asError);
      return false;
    } finally {
      saving = false;
    }
  }

  /** The prompt: a modal dialog with three buttons. */
  function ask(song: string): Promise<"save" | "discard" | "cancel"> {
    return new Promise((resolve) => {
      const dialog = document.createElement("dialog");
      dialog.id = "unsaved";
      const text = document.createElement("p");
      text.textContent = m.unsavedChanges({ song: song || m.unsavedSong() });
      const row = document.createElement("div");
      row.className = "dialog-buttons";
      const make = (choice: "save" | "discard" | "cancel", label: string) => {
        const button = document.createElement("button");
        button.textContent = label;
        button.dataset.choice = choice;
        button.addEventListener("click", () => {
          dialog.close();
          resolve(choice);
        });
        return button;
      };
      row.append(make("save", m.saveAndContinue()), make("discard", m.discardChanges()), make("cancel", m.cancel()));
      dialog.append(text, row);
      dialog.addEventListener("cancel", () => resolve("cancel"));
      dialog.addEventListener("close", () => dialog.remove());
      document.body.append(dialog);
      dialog.showModal();
      (row.firstChild as HTMLElement).focus();
    });
  }

  async function confirmUnsaved(): Promise<Decision> {
    if (!(await refreshDirty())) return "discard";
    // The name its tab shows: two songs can have the same title.
    const choice = await ask(hooks.tabName() || view.system?.title || "");
    if (choice === "save") return (await save(false)) ? "saved" : "cancel";
    return choice;
  }

  // The host and the browser tell the user before the window goes.
  transport.onCloseRequested(() => {
    void hooks.confirmAll().then((ok) => {
      if (ok) void transport.quit();
    });
  });
  window.addEventListener("beforeunload", (event) => {
    if (view.dirty || hooks.anyDirty()) {
      event.preventDefault();
      event.returnValue = "";
    }
  });

  // Once a second: the view for the next session, and whether the song is modified (the
  // mixer and the inserts change it without an update).
  setInterval(() => {
    void sendView();
    void refreshDirty();
  }, SYNC_MS);

  async function leave(): Promise<void> {
    await sendView();
    await keepPlace();
    await hooks.leaving();
  }

  function hold(on: boolean): void {
    held = on;
    // The next view is sent whatever the last one was: it is another song's.
    if (!on) lastView = "";
  }

  return { save, refreshDirty, confirmUnsaved, sendView, leave, hold };
}
