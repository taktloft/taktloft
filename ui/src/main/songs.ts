// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The songs of the window: their tabs and the title, the layout each was left in, the start
// page, and opening, creating, switching, closing and restoring them.

import { createComponent, createSignal } from "solid-js";
import { render } from "solid-js/web";
import { saveScoreSize, setSetting, settingValue } from "../app/settings";
import type { AppStore } from "../app/store";
import {
  type LastSessionSong,
  OpenFailure,
  type RecentFile,
  type SessionState,
  type SongSource,
  type SongTabs,
  sourceName,
  type Transport,
  viewZoom,
} from "../bridge/transport";
import type { installLayoutMode } from "../focus";
import { m, runningLanguage } from "../i18n";
import { defaultStylesheetJson } from "../app/stylesheet";
import { Landing } from "../landing";
import { OpenButtons } from "../open";
import type { installSession } from "../session";
import type { createDock } from "../shell/dock";
import { createLayoutMemory } from "../shell/memory";
import { ViewMenu } from "../shell/viewmenu";
import { SongTabStrip } from "../songtabs";
import type { ScoreView } from "../view";
import { canvas, dropOverlay, loopButton, status, titleElement } from "./elements";
import { problemText } from "./messages";
import { importMessage } from "./imported";
import { createClosedSongs, reopenPath } from "./closed";
import { createSerial } from "./serial";
import { songPlace } from "./songdata";
import { asError, asWarning } from "../messagestack";
import type { ShowMessage } from "../messagestackview";

/** What the songs need from the rest of the window. */
export interface SongDeps {
  transport: Transport;
  view: ScoreView;
  app: AppStore;
  dock: ReturnType<typeof createDock>;
  layout: ReturnType<typeof installLayoutMode>;
  session: ReturnType<typeof installSession>;
  showMessage: ShowMessage;
  hideMessage(): void;
  isPlaying(): boolean;
  /** The host stopped playback: the window shows it. */
  stopped(): void;
  refreshMixer(): Promise<void>;
  refreshInserts(): Promise<void>;
  showZoom(): void;
  /** The view of the song that comes to the front, before its first page is asked for. */
  adoptView(state: SessionState | null): void;
  /** The zoom that Ctrl+0 goes back to. */
  setDefaultZoom(zoom: number): void;
  /** Settles when the first page is there. */
  ready: Promise<void>;
}

export function installSongs(deps: SongDeps) {
  const {
    transport,
    view,
    app,
    dock,
    layout,
    session,
    showMessage,
    hideMessage,
    isPlaying,
    stopped,
    refreshMixer,
    refreshInserts,
    showZoom,
    adoptView,
    setDefaultZoom,
    ready,
  } = deps;

  /** Whether the title shows the mark for unsaved changes. */
  let shownDirty = false;

  /** The view's status changed: the mark follows. */
  function showDirty(): void {
    if (view.dirty !== shownDirty) {
      shownDirty = view.dirty;
      showTitle();
    }
  }

  /** After a save or a new unsaved change: the title again. */
  function retitle(): void {
    shownDirty = view.dirty;
    showTitle();
  }

  /** Saved under a name: the tab shows it, and the song's layout goes with its file. */
  function saved(name: string): void {
    currentFileName = name;
    void refreshTabs().then(() => memory.saved());
  }

  /** The file name the title falls back to: the name the host gives the song in front. */
  let currentFileName: string | null = null;

  /** The songs of the window, one per tab (from the host). */
  const [songTabs, setSongTabs] = createSignal<SongTabs>({ active: "", songs: [] });
  /** Whether the start has asked the host for the tabs (until then the start page isn't shown). */
  const [tabsKnown, setTabsKnown] = createSignal(false);
  /** The user asked for the start page with songs open (the logo, #556); any change of the
   * songs, or a click on a tab, takes them back. */
  const [startAsked, setStartAsked] = createSignal(false);
  /** The window shows the start page (landing.tsx): no song is open, or the logo asked for it. */
  const startShown = () => tabsKnown() && (songTabs().songs.length === 0 || startAsked());
  /** What the start page lists: the last session's songs and the recent files. */
  const [lastSession, setLastSession] = createSignal<LastSessionSong[]>([]);
  const [recentFiles, setRecentFiles] = createSignal<RecentFile[]>([]);

  async function refreshLanding(): Promise<void> {
    const [last, recent] = await Promise.all([
      transport.lastSession().catch(() => null),
      transport.recentFiles().catch(() => []),
    ]);
    setLastSession(last?.songs ?? []);
    setRecentFiles(recent);
  }

  /** The start page comes and goes: what is behind it can't be reached meanwhile. */
  function landingShown(shown: boolean): void {
    document.body.dataset.landing = String(shown);
    for (const id of ["workspace", "transport", "statusbar", "layout-switch"]) {
      const element = document.getElementById(id);
      if (element) element.inert = shown;
    }
    if (shown) void refreshLanding();
  }

  /** The focus goes to the score, or to the start page while it is shown. */
  function focusMain(): void {
    if (startShown()) document.querySelector<HTMLElement>("#landing .landing-action")?.focus();
    else canvas.focus();
  }

  function applyTabs(tabs: SongTabs): void {
    setSongTabs(tabs);
    view.forgetClosed(tabs.songs.map((s) => s.id));
    const front = tabs.songs.find((s) => s.id === tabs.active);
    currentFileName = front?.name || null;
  }

  async function refreshTabs(): Promise<void> {
    try {
      applyTabs(await transport.songs());
    } catch {
      // The tabs stay as they were.
    }
  }

  /** The song's title in the toolbar and the window title: its title, else the file name; a
   * song with unsaved changes is marked. Its tab shows the same mark. */
  function showTitle(fileName: string | null = currentFileName): void {
    currentFileName = fileName;
    // On the start page the placeholder song behind it has no name.
    const song = startShown() ? "" : view.system?.title || fileName || "";
    const shown = song && view.dirty ? m.unsavedTitle({ song }) : song;
    titleElement.textContent = shown;
    titleElement.dataset.dirty = String(view.dirty);
    app.set("song", { title: view.system?.title ?? "", fileName });
    transport.setTitle(song ? m.windowTitle({ song: shown }) : m.title());
    const tabs = songTabs();
    setSongTabs({
      ...tabs,
      songs: tabs.songs.map((s) =>
        s.id === tabs.active
          ? { ...s, dirty: view.dirty, name: s.file || s.imported ? s.name : (view.system?.title ?? s.name) }
          : s,
      ),
    });
  }

  let switching = false;

  /** The song in front, or null on the start page. */
  const frontSong = () => songTabs().songs.find((s) => s.id === songTabs().active) ?? null;
  /** The layout each song was left in (shell/memory.ts, #350). */
  const memory = createLayoutMemory({
    dock,
    front: frontSong,
    uiSize: () => settingValue<number>("uiSize"),
    setUiSize: (percent) => setSetting("uiSize", percent),
    zoom: () => view.zoom,
    setZoom: (zoom) => view.setZoom(zoom),
    setStartZoom: (percent) => {
      setDefaultZoom(percent / 100);
      saveScoreSize(percent);
      app.set("ui", "scoreSize", percent);
    },
    held: () => switching,
  });
  dock.api.onDidLayoutChange(() => memory.changed());
  // The layout of the song in front is kept when the window goes (the page is hidden or closed).
  window.addEventListener("pagehide", () => memory.flush(true));
  render(() => createComponent(ViewMenu, { dock, app, layout, memory }), document.getElementById("view-controls")!);

  /** The changes of the song in front, one after the other, from the first page on (#684). */
  const frontChanges = createSerial(ready);

  /** Runs `change` (which may bring another song to the front) and shows the song in front
   * afterwards: the view the song was left in (mode, zoom, scroll position, cursor), its mixer
   * and inserts. Playback stops. A change asked for while another runs, or before the first
   * page is there, waits for its turn (#684). */
  function frontChange(change: () => Promise<SongTabs | void>): Promise<void> {
    return frontChanges.run(() => changeFront(change));
  }

  async function changeFront(change: () => Promise<SongTabs | void>): Promise<void> {
    // The layout the song in front has now is written before another one takes its place.
    memory.flush(true);
    switching = true;
    // What is under way in the song in front ends there (a fader's undo step, #863).
    await view.queued(() => Promise.resolve());
    // The view of the song that goes to the back stays with it.
    await session.leave();
    session.hold(true);
    try {
      const before = songTabs().active;
      const answer = await change();
      applyTabs(answer ?? (await transport.songs()));
      // Whatever changed (a song opened, a tab clicked), the songs are back in front.
      setStartAsked(false);
      if (songTabs().active !== before) await showFront(before);
    } finally {
      session.hold(false);
      switching = false;
      focusMain();
    }
  }

  /** The Note tab always has a beat to show (issue #333): a song without a cursor gets one on
   * the first beat of the first staff in view. */
  async function ensureCursor(): Promise<void> {
    if (view.cursor || !view.system || view.system.modelStaves.length === 0) return;
    const [first] = view.visibleColumns();
    await view.ensureColumn(first);
    view.placeCursor(first, null);
  }

  /** Shows the song that is now in front; `before` was in front until now. */
  async function showFront(before: string): Promise<void> {
    // The host has stopped playback.
    if (isPlaying()) stopped();
    hideMessage();
    loopButton.setAttribute("aria-pressed", "false");
    app.set("playback", "looping", false);
    const state = await transport.sessionState().catch(() => null);
    // The layout of this song (the panels, the interface size) before its first page is cut.
    const front = frontSong();
    const layoutZoom = front ? memory.enter(front) : null;
    adoptView(state);
    if (state?.view) {
      view.zoom = viewZoom(state.view);
    } else if (layoutZoom !== null) {
      // A song opened now: it starts at the zoom its layout has.
      view.zoom = layoutZoom;
    }
    showZoom();
    const stillOpen = songTabs().songs.some((s) => s.id === before);
    await view.reopen(stillOpen ? before : null, songTabs().active);
    const place = songPlace(state);
    if (place) await view.restoreView(place);
    await ensureCursor();
    view.dirty = state?.song.dirty ?? false;
    shownDirty = view.dirty;
    void refreshMixer();
    void refreshInserts();
    showTitle();
  }

  /** Opens a song in a new tab (or brings its tab to the front, if it is open); playback stops.
   * On error the song in front stays. */
  async function openSong(source: SongSource): Promise<boolean> {
    const name = sourceName(source);
    const before = status.textContent;
    const openBefore = songTabs().songs.map((song) => song.id);
    status.textContent = m.opening({ name });
    try {
      await frontChange(() => transport.open(source));
      status.textContent = m.opened({ name });
      // A song whose tab only came to the front has said it already.
      const { active, songs } = songTabs();
      const opened = songs.find((song) => song.id === active && !openBefore.includes(song.id));
      const message = opened ? importMessage(opened.import_report, runningLanguage()) : null;
      if (message) showMessage(message, asWarning);
      return true;
    } catch (error) {
      status.textContent = before;
      showMessage(error instanceof OpenFailure ? problemText(error.problem) : m.error({ message: String(error) }), asError);
      return false;
    } finally {
      focusMain();
    }
  }

  /** A new, empty song in a new tab, with the cursor in its first bar. */
  async function newSong(): Promise<void> {
    try {
      await frontChange(() => transport.newSong(m.newSongTrack(), defaultStylesheetJson()));
      // On the top string, as after a click there.
      const first = view.columns.get(0);
      const strings = view.system?.modelStaves[0]?.strings ?? 1;
      const cursor = first ? view.endSlot(first, 0, 0, Math.max(strings - 1, 0)) : null;
      if (cursor) view.setCursor(cursor);
    } catch (error) {
      showMessage(m.error({ message: String(error) }), asError);
    }
  }

  /** The demo song in a new tab. */
  async function demoSong(): Promise<void> {
    try {
      await frontChange(() => transport.demoSong());
    } catch (error) {
      showMessage(m.error({ message: String(error) }), asError);
    }
  }

  /** A restore of the last session is asked for and not done yet. */
  let restoring = false;

  /** The songs of the last session come back in their tabs, with their unsaved changes. Asked
   * for again while it runs (a double click), it is the same request: once is enough. */
  async function restoreSession(): Promise<void> {
    if (restoring) return;
    restoring = true;
    const unsaved = lastSession()
      .filter((s) => s.unsaved)
      .map((s) => s.name || m.untitledSong());
    let missing: string[] = [];
    try {
      await frontChange(async () => {
        const tabs = await transport.restoreSession();
        missing = tabs.missing ?? [];
        return tabs;
      });
      if (missing.length > 0) showMessage(m.restoreMissing({ name: missing.join(", ") }), asWarning);
      else if (unsaved.length > 1) showMessage(m.restoredSeveral({ names: unsaved.join(", ") }));
      else if (unsaved.length === 1) showMessage(m.restored({ name: unsaved[0] }));
      else status.textContent = m.sessionRestored();
    } catch (error) {
      showMessage(m.error({ message: String(error) }), asError);
    } finally {
      restoring = false;
    }
    void refreshLanding();
  }

  /** At start, after an update restarted Taktloft (#661): the songs of the last session come back
   * by themselves, with their unsaved changes, where a normal start offers them on the start page. */
  async function restoreAfterUpdate(): Promise<void> {
    if (songTabs().songs.length > 0) return;
    const last = await transport.lastSession().catch(() => null);
    if (!last?.afterUpdate || last.songs.length === 0) return;
    setLastSession(last.songs);
    await restoreSession();
  }

  async function forgetRecent(path: string): Promise<void> {
    try {
      setRecentFiles(await transport.forgetRecent(path));
    } catch (error) {
      showMessage(m.error({ message: String(error) }), asError);
    }
  }

  /** Brings the song `id` to the front (if it is still open when its turn comes). */
  async function switchSong(id: string): Promise<void> {
    if (id === songTabs().active) {
      setStartAsked(false);
      focusMain();
      return;
    }
    await switchTo(() => id);
  }

  /** Brings the song that `target` names when the change's turn comes to the front. */
  async function switchTo(target: () => string | null): Promise<void> {
    try {
      await frontChange(async () => {
        const id = target();
        if (id === null || id === songTabs().active || !songTabs().songs.some((s) => s.id === id)) return;
        return transport.switchSong(id);
      });
    } catch (error) {
      showMessage(m.error({ message: String(error) }), asError);
    }
  }

  /** The next (1) or previous (-1) tab, counted from the song in front when it is this step's
   * turn: two quick presses go two tabs on. */
  function switchStep(step: number): void {
    if (songTabs().songs.length < 2) return;
    void switchTo(() => {
      const { songs, active } = songTabs();
      if (songs.length < 2) return null;
      const at = songs.findIndex((s) => s.id === active);
      return songs[(at + step + songs.length) % songs.length]?.id ?? null;
    });
  }

  /** The tabs closed lately, for Ctrl+Shift+T (#705). */
  const closedSongs = createClosedSongs();

  /** Remembers a closed song if it is gone from the tabs and a file can bring it back. */
  function rememberClosed(song: SongTabs["songs"][number], index: number): void {
    if (songTabs().songs.some((s) => s.id === song.id)) return;
    const path = reopenPath(song);
    if (path !== null) closedSongs.remember(path, index);
  }

  /** Reopens the song closed last, in the place its tab had; each call goes one further back.
   * A file that can't be opened is passed over with a message (the next call tries the one
   * before). A song that is open again just comes to the front. */
  async function reopenClosed(): Promise<void> {
    const closed = closedSongs.take();
    if (!closed) {
      status.textContent = m.nothingToReopen();
      return;
    }
    const before = new Set(songTabs().songs.map((s) => s.id));
    if (!(await openSong({ path: closed.path }))) return;
    const { songs, active } = songTabs();
    // Only a tab that is new goes back to its old place.
    if (before.has(active) || songs.length < 2) return;
    await moveSong(active, Math.min(closed.index, songs.length - 1));
  }

  let closing = false;

  /** Closes the song `id` (the one in front by default). A song with unsaved changes comes to
   * the front and the user decides: save, throw them away or keep the tab. */
  async function closeSong(id: string = songTabs().active): Promise<void> {
    if (closing) return;
    closing = true;
    try {
      const song = songTabs().songs.find((s) => s.id === id);
      if (!song) return;
      const index = songTabs().songs.indexOf(song);
      if (id !== songTabs().active) {
        if (!song.dirty) {
          applyTabs(await transport.closeSong(id, false, m.newSongTrack()));
          rememberClosed(song, index);
          return;
        }
        await switchSong(id);
        if (songTabs().active !== id) return;
      }
      if ((await session.confirmUnsaved()) === "cancel") return;
      // Saving from the prompt may have given the song a file: remember that one.
      const saved = (await transport.songs().catch(() => songTabs())).songs.find((s) => s.id === id) ?? song;
      await frontChange(() => transport.closeSong(id, true, m.newSongTrack()));
      rememberClosed(saved, index);
    } catch (error) {
      showMessage(m.error({ message: String(error) }), asError);
    } finally {
      closing = false;
      focusMain();
    }
  }

  /** Before the window closes: the user decides about every song with unsaved changes, the
   * one in front first. False if they cancelled. */
  async function confirmAll(): Promise<boolean> {
    if ((await session.confirmUnsaved()) === "cancel") return false;
    const tabs = await transport.songs().catch(() => songTabs());
    for (const song of tabs.songs) {
      if (!song.dirty || song.id === songTabs().active) continue;
      await switchSong(song.id);
      if (songTabs().active !== song.id) return false;
      if ((await session.confirmUnsaved()) === "cancel") return false;
    }
    return true;
  }

  /** The songs of the window in tab order, as the host has them now: for the update panel. */
  async function openSongs(): Promise<{ name: string; dirty: boolean }[]> {
    const tabs = await transport.songs().catch(() => songTabs());
    return tabs.songs.map((song) => ({ name: song.name || m.untitledSong(), dirty: song.dirty }));
  }

  /** Saves every song with unsaved changes (a song without a file asks for a name); the song
   * in front stays in front. False if one wasn't saved. */
  async function saveAll(): Promise<boolean> {
    const original = songTabs().active;
    const tabs = await transport.songs().catch(() => songTabs());
    for (const song of tabs.songs) {
      if (!song.dirty) continue;
      if (song.id !== songTabs().active) {
        await switchSong(song.id);
        if (songTabs().active !== song.id) return false;
      }
      if (!(await session.save(false))) return false;
    }
    if (songTabs().active !== original) await switchSong(original);
    return true;
  }

  async function moveSong(id: string, to: number): Promise<void> {
    try {
      applyTabs(await transport.moveSong(id, to));
    } catch (error) {
      showMessage(m.error({ message: String(error) }), asError);
    }
  }

  render(
    () =>
      createComponent(SongTabStrip, {
        // While the start page covers the songs, no tab is in front.
        tabs: () => (startAsked() ? { ...songTabs(), active: "" } : songTabs()),
        onSwitch: (id: string) => void switchSong(id),
        onClose: (id: string) => void closeSong(id),
        onNew: () => void newSong(),
        onMove: (id: string, to: number) => void moveSong(id, to),
      }),
    document.getElementById("song-tabs-holder")!,
  );

  async function chooseSong(): Promise<void> {
    const source = await transport.chooseSong();
    if (source) await openSong(source);
  }

  render(
    () =>
      createComponent(Landing, {
        visible: startShown,
        lastSession,
        recent: recentFiles,
        onShown: landingShown,
        onNew: () => void newSong(),
        onOpen: () => void chooseSong(),
        onDemo: () => void demoSong(),
        onRestore: () => void restoreSession(),
        onOpenRecent: (path: string) => void openSong({ path }),
        onForget: (path: string) => void forgetRecent(path),
      }),
    document.getElementById("landing-holder")!,
  );

  // The logo in the title bar brings the start page back over the open songs (#556).
  const mark = document.getElementById("app-mark")!;
  mark.title = m.landingShow();
  mark.setAttribute("aria-label", m.landingShow());
  mark.addEventListener("click", () => {
    if (!tabsKnown() || startShown()) return;
    memory.flush(true);
    setStartAsked(true);
  });

  const hasRecent = transport.name === "tauri";
  render(
    () =>
      createComponent(OpenButtons, {
        onNew: () => void newSong(),
        onOpen: () => void chooseSong(),
        recent: hasRecent ? () => transport.recentFiles() : null,
        onOpenRecent: (path: string) => void openSong({ path }),
      }),
    document.getElementById("open-controls")!,
  );

  transport.onDrop(
    (source) => void openSong(source),
    (over) => (dropOverlay.hidden = !over),
  );

  return {
    songTabs,
    setTabsKnown,
    startShown,
    startAsked,
    setStartAsked,
    frontSong,
    memory,
    showDirty,
    retitle,
    saved,
    showTitle,
    refreshTabs,
    ensureCursor,
    openSong,
    chooseSong,
    newSong,
    closeSong,
    reopenClosed,
    switchStep,
    confirmAll,
    openSongs,
    saveAll,
    restoreAfterUpdate,
  };
}
