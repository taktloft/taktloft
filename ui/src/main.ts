// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The app's window: the Studio layout (title bar with the song tabs, transport row, icon rail,
// the dock with the score and the panels, status bar) or the focus layout (focus.tsx);
// the score, its input, playback, the songs, the theme from the accent colour (theme.ts), and
// latency measurements (ADR 0004).

// First: repairs key events before any other listener sees them.
import "./keyfix";
// The webview's own context menu and browser keys (reload, print, find, …) are blocked (#101).
import "./browserkeys";
import "./style.css";
import { createComponent, createSignal } from "solid-js";
import { initDownloads, offerAtStart } from "./downloads";
import { Landing } from "./landing";
import { reconcile } from "solid-js/store";
import { render } from "solid-js/web";
import { type AppActions, createAppStore, type MeterFrame } from "./app/store";
import { m, startLanguage } from "./i18n";
import { drumGridPanel, setDrumGridApi } from "./drumgrid/drumgrid";
import { type NoteValueName, ProblemError } from "./bridge/api";
import { installEditor, problemText as editProblemText } from "./editor";
import { installAudioExport } from "./exportaudio";
import { installLyricsEntry } from "./lyrics";
import { createEditorApi, editorApi, setEditorApi } from "./editor-api";
import { openCurveEditor } from "./widgets/bendeditor";
import { registerEditInspector, whenIdle } from "./widgets/edit-sections";
import { registerEditPalette } from "./widgets/edit-tiles";
import { commandById, resolve } from "./input";
import { nextFrame } from "./latency";
import { OpenButtons } from "./open";
import { installSession } from "./session";
import { SongTabStrip } from "./songtabs";
import { decodeAtlas, EditCode, type Id } from "./bridge/protocol";
import { Renderer } from "./renderer";
import { createInsertsController } from "./inserts";
import { type EditTab, showEditTab } from "./app/edit-tab";
import {
  applyUiSize,
  focusSetting,
  loadScoreSize,
  loadUiSize,
  onSetting,
  SETTINGS,
  saveScoreSize,
  setSetting,
  setSettingsOpener,
  settingValue,
  SPEEDS,
  type ThemeSetting,
} from "./app/settings";
import { SettingsButton, settingsDialogOpen, settingsPanel, toggleSettingsDialog } from "./settings/settings";
import { onShortcutsChanged, shortcutCommands, shortcutLabel } from "./shortcuts";
import { inspectorPanel, installEditKeys } from "./inspector/inspector";
import { installSearch } from "./search/search";
import { registerNoteTab } from "./inspector/note-tab";
import { defaultStylesheetJson, registerStylesheetSection } from "./inspector/stylesheet";
import { mixerPanel } from "./mixer/mixer";
import { automationPanel } from "./automation/automation";
import { overviewPanel } from "./overview/overview";
import { focusCycle, installShortcuts } from "./shell/commands";
import { createDock } from "./shell/dock";
import { nextFrameOfAnyWindow, syncWindows } from "./shell/popout";
import { panelDefinitions, registerPanel, registerSection } from "./shell/registry";
import { createLayoutMemory } from "./shell/memory";
import { ViewMenu } from "./shell/viewmenu";
import { FocusTools, installLayoutMode, LayoutSwitch } from "./focus";
import { installTrackHeaders } from "./trackheaders";
import { Rail } from "./shell/rail";
import { iconSvg, setIconButton } from "./icon";
import { Lcd } from "./lcd";
import {
  type Accent,
  applyTheme as applyColours,
  contrastChecks,
  oklchHex,
  scoreTheme,
  type ThemeName,
  tokens as themeTokens,
} from "./theme";
import { dbText } from "./tracks";
import {
  connect,
  type LastSessionSong,
  type MixChange,
  OpenFailure,
  type OpenProblem,
  type PlaybackStatus,
  type RecentFile,
  type SongSource,
  type SongTabs,
  sourceName,
  viewZoom,
} from "./bridge/transport";
import { installScoreScrolling } from "./scrollbars";
import { type Cursor, ScoreView, type SelectionState } from "./view";

// The language chosen in the settings, else the system's (#93).
startLanguage();

const canvas = document.getElementById("score") as HTMLCanvasElement;
const status = document.getElementById("status")!;
const engineStatus = document.getElementById("engine-status")!;
const latencyStatus = document.getElementById("latency")!;
const themeButton = document.getElementById("theme") as HTMLButtonElement;
const undoButton = document.getElementById("undo") as HTMLButtonElement;
const redoButton = document.getElementById("redo") as HTMLButtonElement;
const zoomIn = document.getElementById("zoom-in") as HTMLButtonElement;
const zoomOut = document.getElementById("zoom-out") as HTMLButtonElement;
const titleElement = document.getElementById("title")!;
const backButton = document.getElementById("back") as HTMLButtonElement;
const playButton = document.getElementById("play") as HTMLButtonElement;
const stopButton = document.getElementById("stop") as HTMLButtonElement;
const speedSelect = document.getElementById("speed") as HTMLSelectElement;
const metronomeBox = document.getElementById("metronome") as HTMLInputElement;
const metronomeVolume = document.getElementById("metronome-volume") as HTMLInputElement;
const countInBox = document.getElementById("count-in") as HTMLInputElement;
const loopButton = document.getElementById("loop") as HTMLButtonElement;
const playbackStatus = document.getElementById("playback")!;
const pageViewButton = document.getElementById("page-view") as HTMLButtonElement;
const message = document.getElementById("message")!;
const messageText = document.getElementById("message-text")!;
const messageClose = document.getElementById("message-close") as HTMLButtonElement;
const dropOverlay = document.getElementById("drop-overlay")!;
const saveButton = document.getElementById("save") as HTMLButtonElement;
const saveAsButton = document.getElementById("save-as") as HTMLButtonElement;
const exportAudioButton = document.getElementById("export-audio") as HTMLButtonElement;
const zoomLevel = document.getElementById("zoom-level")!;

document.title = m.title();
status.textContent = m.loading();
setIconButton(undoButton, "undo-2", m.undo());
setIconButton(redoButton, "redo-2", m.redo());
zoomIn.title = m.zoomIn();
zoomOut.title = m.zoomOut();
setIconButton(zoomIn, "zoom-in", m.zoomIn());
setIconButton(zoomOut, "zoom-out", m.zoomOut());
themeButton.title = m.themeTooltip();
backButton.title = m.backTooltip();
setIconButton(backButton, "skip-back", m.back());
setIconButton(playButton, "play", m.play());
setIconButton(stopButton, "square", m.stop());
speedSelect.title = m.speed();
for (const percent of SPEEDS) {
  speedSelect.add(new Option(`${percent} %`, String(percent / 100), false, percent === settingValue<number>("speed")));
}
document.getElementById("metronome-label")!.textContent = m.metronome();
document.getElementById("metronome-icon")!.innerHTML = iconSvg("metronome");
document.getElementById("count-in-label")!.textContent = m.countIn();
countInBox.checked = settingValue<boolean>("countIn");
setIconButton(loopButton, "repeat", m.loop(), m.loop());
setIconButton(pageViewButton, "file-text", m.pageView(), m.pageView());
messageClose.textContent = "×";
messageClose.title = m.dismiss();
messageClose.setAttribute("aria-label", m.dismiss());
dropOverlay.textContent = m.dropHint();
setIconButton(saveButton, "save", m.save());
setIconButton(saveAsButton, "save-all", m.saveAs());
setIconButton(exportAudioButton, "file-audio", m.exportAudio());

/** A command's first key as shown in a tooltip ("no key" if the user took them all). */
const keyOf = (id: string) => shortcutLabel(id) || m.shortcutNone();

/** The texts that name keys: the user can change the keys (shortcuts.ts), so they follow. */
function showShortcutTexts(): void {
  const searchKey = shortcutLabel("search");
  document.getElementById("search-key")!.textContent = searchKey;
  document.getElementById("search-key")!.hidden = searchKey === "";
  const searchOpen = document.getElementById("search-open")!;
  searchOpen.title = searchKey ? `${m.cmdSearch()} (${searchKey})` : m.cmdSearch();
  searchOpen.setAttribute("aria-label", m.cmdSearch());
  document.getElementById("hint")!.textContent = m.hint({
    rest: keyOf("rest"),
    tie: keyOf("tie"),
    dot: keyOf("dot"),
    copy: keyOf("copy"),
    paste: keyOf("paste"),
    undo: keyOf("undo"),
    play: keyOf("play"),
    panels: ["panelPalette", "panelInspector", "panelMixer"].map(keyOf).join(", "),
  });
  playButton.title = playing ? m.pauseTooltip({ key: keyOf("play") }) : m.playTooltip({ key: keyOf("play"), stopKey: keyOf("playOrStop") });
  stopButton.title = m.stopTooltip({ key: keyOf("playOrStop") });
  loopButton.title = m.loopTooltip({ key: keyOf("loop") });
  pageViewButton.title = m.pageViewTooltip({ key: keyOf("toggleView") });
  document.getElementById("follow-playback")!.title = m.followPlaybackTitle({ key: keyOf("followPlayback") });
  saveButton.title = m.saveTooltip({ key: keyOf("save") });
  saveAsButton.title = m.saveAsTooltip({ key: keyOf("saveAs") });
  exportAudioButton.title = m.exportAudioTooltip({ key: keyOf("exportAudio") });
}

const transport = connect();
// Free instruments to download (#383): the picker, the settings and the first start use it.
initDownloads(transport);
saveButton.addEventListener("click", () => {
  void session.save(false);
  canvas.focus();
});
saveAsButton.addEventListener("click", () => {
  void session.save(true);
  canvas.focus();
});
// File → Export → Audio (#157): the dialog asks what and how, the engine renders.
const audioExport = installAudioExport({
  transport,
  selectedBars: () => view.selectedBars(),
  loopBars: () => (view.looping ? view.loopRange() : null),
  songName: () => view.system?.title ?? "",
  stopMusic: async () => {
    if (playing) await stopPlay();
  },
  done: () => canvas.focus(),
});
exportAudioButton.addEventListener("click", () => void audioExport.open());

// ---- The app store and the dock ------------------------------------------------------------

/** The plugin inserts of the open song. */
const inserts = createInsertsController(transport);

/** The mixer's limits, as in `player::mix` (decibels). */
const MIN_DB = -60;
const MAX_DB = 6;

/** A change from the strips: shown at once, sent to the engine as it comes. */
function changeMix(track: number | null, change: MixChange): void {
  const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));
  if (track === null) {
    if (change.master !== undefined) app.set("mixer", "master", clamp(change.master, MIN_DB, MAX_DB));
  } else {
    const current = app.state.mixer.tracks[track];
    if (!current) return;
    const next = { ...current };
    if (change.volume !== undefined) next.volume = clamp(change.volume, MIN_DB, MAX_DB);
    if (change.pan !== undefined) next.pan = clamp(change.pan, -1, 1);
    if (change.mute !== undefined) next.mute = change.mute;
    if (change.solo !== undefined) next.solo = change.solo;
    app.set("mixer", "tracks", track, next);
  }
  void transport.setMixer(track, change).catch(() => undefined);
}

/** The theme the settings ask for: light, dark, or the system's. */
function loadTheme(): "light" | "dark" {
  const chosen = settingValue<ThemeSetting>("theme");
  if (chosen === "dark" || chosen === "light") return chosen;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

const actions: AppActions = {
  setMix: changeMix,
  showTracks: (shown) => view.showTracks(shown),
  selectTrack: (track) => app.set("selection", "track", track),
  togglePlay: () => togglePlay(),
  playFromCursor: () => playFromCursor(),
  focusScore: () => {
    // From a pop-out window the main window comes first.
    window.focus();
    canvas.focus();
  },
  showMessage: (text) => showMessage(text),
  setSelection: (selection) => app.set("selection", selection),
  setInspector: (data) => app.set("inspector", data ? reconcile(data) : null),
};
const app = createAppStore(transport, actions, inserts, {
  theme: loadTheme(),
  uiSize: loadUiSize(),
  scoreSize: loadScoreSize(),
});

registerPanel(inspectorPanel);
registerPanel(mixerPanel);
registerPanel(overviewPanel);
registerPanel(automationPanel);
// The settings (#96): closed, and floating over the window when opened.
registerPanel(settingsPanel);
// Editing (M2): the drum grid is tabbed with the mixer and hidden until a drum staff is chosen.
registerPanel(drumGridPanel);
setDrumGridApi(editorApi());
registerEditInspector();
registerStylesheetSection();

// The old "trackPanel" preference is gone: the track list lives in the inspector now.
try {
  localStorage.removeItem("trackPanel");
} catch {
  // Only a preference.
}
// The interface size first: the panels' default sizes follow it.
applyUiSize(loadUiSize());
// The dock takes the score canvas out of its holder: before the renderer is made.
const dock = createDock(document.getElementById("dock")!, app);
installShortcuts(dock, app, {
  // On the start page the dock is out of sight: the settings open as a dialog there.
  toggle: (id) => (id === "settings" && document.body.dataset.landing === "true" ? toggleSettings() : dock.toggle(id)),
});

const renderer = new Renderer(canvas);
const view = new ScoreView(canvas, renderer, transport);
// Scrollbars over the score and the "Follow playback" button.
installScoreScrolling(view);

// Studio or focus layout (focus.tsx), and the rail of panel buttons.
const layout = installLayoutMode(dock, () => view.resize());
// The track names beside the score (issue #95).
installTrackHeaders(view, {
  onSelect: (track) => {
    app.actions.selectTrack(track);
    showEditTab("track");
    canvas.focus();
  },
  narrow: () => layout.mode() === "focus",
  resize: () => view.resize(),
});
render(() => createComponent(LayoutSwitch, { layout, onChange: () => canvas.focus() }), document.getElementById("layout-switch")!);
render(() => createComponent(Rail, { dock, app }), document.getElementById("rail")!);
// The view the song was last shown in.
try {
  if (localStorage.getItem("view") === "page") view.mode = "page";
} catch {
  // Only a preference.
}
pageViewButton.setAttribute("aria-pressed", String(view.isPage));
const session = installSession(view, transport, {
  refreshTitle: () => {
    shownDirty = view.dirty;
    showTitle();
  },
  setFileName: (name) => {
    currentFileName = name;
    // Saved under a name: the tab shows it, and the song's layout goes with its file.
    void refreshTabs().then(() => memory.saved());
  },
  showMessage: (text) => showMessage(text),
  setStatus: (text) => (status.textContent = text),
  confirmAll: () => confirmAll(),
  tabName: () => songTabs().songs.find((s) => s.id === songTabs().active)?.name ?? "",
  anyDirty: () => songTabs().songs.some((s) => s.dirty),
});
// ---- Settings (settings.tsx): a panel, or a dialog over the start page ----------------------

/** Whether the settings are shown (the panel, or the dialog); follows the dock. */
const [settingsShown, setSettingsShown] = createSignal(false);
const showSettingsState = () => setSettingsShown(settingsDialogOpen() || dock.isVisible("settings"));
dock.onChange(showSettingsState);

/** The gear and Ctrl+, (also on the start page): show the settings, or hide them. */
function toggleSettings(): void {
  if (document.body.dataset.landing === "true" || settingsDialogOpen()) {
    toggleSettingsDialog(showSettingsState);
  } else if (dock.isVisible("settings")) {
    dock.hide("settings");
    app.actions.focusScore();
  } else {
    dock.show("settings", true);
  }
}
setSettingsOpener(() => {
  if (document.body.dataset.landing === "true") {
    if (!settingsDialogOpen()) toggleSettingsDialog(showSettingsState);
  } else {
    dock.show("settings", false);
  }
});
render(() => createComponent(SettingsButton, { open: settingsShown, onToggle: toggleSettings }), document.getElementById("settings-controls")!);

let defaultZoom = loadScoreSize() / 100;
view.zoom = defaultZoom;
onSetting<number>("uiSize", (percent) => {
  applyUiSize(percent);
  app.set("ui", "uiSize", percent);
  syncWindows(dock);
  view.resize();
  memory.changed();
});
onSetting<number>("scoreSize", (percent) => {
  defaultZoom = percent / 100;
  app.set("ui", "scoreSize", percent);
  view.setZoom(defaultZoom);
});
onSetting<boolean>("countIn", (on) => (countInBox.checked = on));
onSetting<number>("speed", (percent) => {
  speedSelect.value = String(percent / 100);
});
const format = (value: number) => (Number.isFinite(value) ? value.toFixed(1) : "–");

// ---- Theme: follows the system until chosen, then remembered; colours from the accent -------

let accent: Accent = settingValue<Accent>("accent");
const media = window.matchMedia("(prefers-color-scheme: dark)");
function applyTheme(name: ThemeName): void {
  const tokens = applyColours(document.documentElement, accent, name);
  renderer.theme = scoreTheme(tokens, name);
  // The button offers the other theme.
  setIconButton(themeButton, name === "dark" ? "sun" : "moon", name === "dark" ? m.themeLight() : m.themeDark());
  app.set("ui", "theme", name);
  syncWindows(dock);
  view.requestDraw();
}
applyTheme(loadTheme());
media.addEventListener("change", () => {
  if (settingValue<ThemeSetting>("theme") === "system") applyTheme(loadTheme());
});
onSetting<ThemeSetting>("theme", () => applyTheme(loadTheme()));
onSetting<Accent>("accent", (value) => {
  accent = value;
  applyTheme(app.state.ui.theme);
});
themeButton.addEventListener("click", () => setSetting("theme", renderer.theme.name === "dark" ? "light" : "dark"));

// ---- Status ------------------------------------------------------------------------------

let shownDirty = false;
view.onStatus = () => {
  if (view.dirty !== shownDirty) {
    shownDirty = view.dirty;
    showTitle();
  }
  undoButton.disabled = !view.canUndo;
  redoButton.disabled = !view.canRedo;
  const timings = view.lastTimings;
  if (timings) {
    engineStatus.textContent = m.engine({
      total: timings.total.toFixed(0),
      operation: timings.operation.toFixed(0),
      layout: timings.layout.toFixed(0),
      encoding: timings.encoding.toFixed(0),
    });
  }
  const stats = view.latency.stats();
  latencyStatus.textContent =
    stats.n === 0
      ? m.latencyNone()
      : m.latency({ p50: format(stats.p50), p99: format(stats.p99), max: format(stats.max), n: stats.n });
};

// ---- Playback ----------------------------------------------------------------------------

let playing = false;
showShortcutTexts();
onShortcutsChanged(showShortcutTexts);
/** Where the play that runs (or ran last) started, for Stop: the cursor and the selection
 * then, or the start of the song. */
let startPlace: { cursor: Cursor | null; selection: SelectionState | null } | "song" | null = null;
/** Where the music was at the last poll, for Pause. */
let lastPosition: { bar: number; offset: number } | null = null;

function showPlayback(state: PlaybackStatus | null): void {
  setIconButton(playButton, playing ? "pause" : "play", playing ? m.pause() : m.play());
  showShortcutTexts();
  if (!state || state.state === "stopped") {
    playbackStatus.hidden = true;
    return;
  }
  playbackStatus.hidden = false;
  playbackStatus.textContent =
    state.state === "countIn"
      ? m.countingIn({ beat: state.beat, beats: state.beats })
      : m.playingBar({ bar: state.bar + 1 });
}

let meterReset: ReturnType<typeof setTimeout> | undefined;

/** The meters fall to silence (they animate themselves), then the column goes away. */
function settleMeters(): void {
  clearTimeout(meterReset);
  const tracks = app.state.mixer.tracks.map(() => 0);
  if (app.state.meters) app.set("meters", { tracks, master: [0, 0] });
  meterReset = setTimeout(() => {
    if (!playing) app.set("meters", null);
  }, 2500);
}

function stopped(): void {
  playing = false;
  app.set("playback", { playing: false, status: { state: "stopped" } });
  settleMeters();
  view.playhead = null;
  showPlayback(null);
  view.requestDraw();
}

/** Follows playback once per frame until it stops. */
async function follow(): Promise<void> {
  while (playing) {
    const state = await transport.playback();
    if (!playing) break;
    if (state.state === "stopped") {
      stopped();
      break;
    }
    if (state.state === "playing") lastPosition = { bar: state.bar, offset: state.offset };
    if (state.state === "playing" && state.x !== null) {
      view.setPlayhead(state.x, state.bar);
      view.followPlayhead();
      view.requestDraw();
    }
    app.set("playback", "status", state);
    // The engine reports the peak levels since the last poll while playing (an older one
    // doesn't: then there are no meters).
    const meters = (state as { meters?: MeterFrame }).meters;
    if (meters) {
      clearTimeout(meterReset);
      app.set("meters", meters);
    }
    showPlayback(state);
    // Not the main window's frame: minimised or covered, it gets none, and the meters in a
    // pop-out window would stand still (issue #248).
    await nextFrameOfAnyWindow();
  }
}

/** Where Space plays from: the selection's first beat, else the cursor's beat (looping: the
 * cursor's beat if it is in the loop, else the loop's first bar), else the first bar in view. */
function playStart(): { bar: number; beat: Id | null } {
  const loop = view.looping ? view.loopRange() : null;
  const cursor = view.cursor ? { bar: view.cursor.column, beat: view.cursor.beat } : null;
  if (loop) {
    if (cursor && cursor.bar >= loop[0] && cursor.bar <= loop[1]) return cursor;
    return { bar: loop[0], beat: null };
  }
  const selected = view.selectionStart();
  if (selected) return { bar: selected.column, beat: selected.beat };
  return cursor ?? { bar: view.visibleColumns()[0], beat: null };
}

/** Starts playing at beat `beat` of master bar `bar` (null: the bar's start). */
async function play(bar: number, beat: Id | null): Promise<boolean> {
  const loop = view.looping ? view.loopRange() : null;
  try {
    await transport.play(
      bar,
      {
        speed: Number(speedSelect.value),
        metronome: metronomeBox.checked,
        countIn: countInBox.checked,
        loop: loop ?? undefined,
      },
      beat,
    );
  } catch (error) {
    status.textContent = m.playError({ message: String(error) });
    return false;
  }
  lastPosition = null;
  // Starting playback follows it again, also after the user scrolled away.
  view.following = true;
  if (!playing) {
    playing = true;
    app.set("playback", { playing: true, speed: Number(speedSelect.value) });
    showPlayback(null);
    void follow();
  }
  return true;
}

/** Space and the play button: plays from the cursor (see `playStart`); while playing,
 * pauses with the cursor on the beat that was playing. */
async function togglePlay(): Promise<void> {
  if (playing) return pausePlay();
  const start = playStart();
  const place = { cursor: view.cursor, selection: view.selection };
  if (await play(start.bar, start.beat)) startPlace = place;
}

/** A click put the cursor somewhere (issue #304): while playing, the music goes on from
 * there (as Space would start it), and Stop comes back there. Not playing: nothing. */
async function playFromCursor(): Promise<void> {
  if (!playing) return;
  const start = playStart();
  const place = { cursor: view.cursor, selection: view.selection };
  if (await play(start.bar, start.beat)) startPlace = place;
}

/** Ctrl+Space: plays from the start of the song; while playing, stops. */
async function playOrStop(): Promise<void> {
  if (playing) return stopPlay();
  if (await play(0, null)) startPlace = "song";
}

/** Pause: the music stops, and the cursor goes to the beat that was playing (in its staff and
 * voice), so the next Space goes on from there. The selection goes (but not a loop's). */
async function pausePlay(): Promise<void> {
  const at = lastPosition;
  stopped();
  await transport.pause();
  if (!at) return;
  const model = view.system?.modelStaves[view.cursor?.staff ?? 0];
  const beat = model ? await transport.beatAt(at.bar, at.offset, model.id, view.cursor?.voice ?? 0).catch(() => null) : null;
  await view.ensureColumn(at.bar);
  if (!view.looping) view.clearSelection();
  view.placeCursor(at.bar, beat);
}

/** Stop: the music stops, and the cursor (and selection) go back to where the play started. */
async function stopPlay(): Promise<void> {
  const place = startPlace;
  stopped();
  await transport.pause();
  if (place === "song") await toSongStart();
  else if (place) view.restorePlace(place.cursor, place.selection);
}

/** The cursor to the first beat of the song (in its staff and voice); the selection goes,
 * unless it is the loop. */
async function toSongStart(): Promise<void> {
  await view.ensureColumn(0);
  if (!view.looping) view.clearSelection();
  view.placeCursor(0, null);
}

/** Back: while playing, the music goes on from the start of the song (of the loop, when
 * looping); else the cursor goes there. */
async function back(): Promise<void> {
  if (playing) {
    if (await play(0, null)) startPlace = "song";
    return;
  }
  await toSongStart();
}

backButton.addEventListener("click", () => {
  void back();
  canvas.focus();
});
playButton.addEventListener("click", () => {
  void togglePlay();
  canvas.focus();
});
stopButton.addEventListener("click", () => {
  if (playing) void stopPlay();
  canvas.focus();
});

/** Turns looping on or off. While playing, playback starts again with the new setting. */
async function toggleLoop(): Promise<void> {
  view.looping = !view.looping;
  // Looping without a selection loops the cursor's bar: show it.
  if (view.looping && !view.selection) {
    const range = view.loopRange();
    if (range) view.selectBars(range[0], range[1]);
  }
  loopButton.setAttribute("aria-pressed", String(view.looping));
  view.requestDraw();
  if (playing) {
    // Starts again with the new setting, from where Space would; Stop still goes back to
    // where the play started.
    const start = playStart();
    await play(start.bar, start.beat);
  }
}

loopButton.setAttribute("aria-pressed", "false");
loopButton.addEventListener("click", () => {
  void toggleLoop();
  canvas.focus();
});

/** Switches between the horizontal view and the page view; remembered. */
async function toggleView(): Promise<void> {
  const mode = view.isPage ? "horizontal" : "page";
  pageViewButton.setAttribute("aria-pressed", String(mode === "page"));
  try {
    localStorage.setItem("view", mode);
  } catch {
    // Only a preference.
  }
  await view.setMode(mode);
}

pageViewButton.addEventListener("click", () => {
  void toggleView();
  canvas.focus();
});

// ---- Messages ----------------------------------------------------------------------------

function showMessage(text: string): void {
  messageText.textContent = text;
  message.hidden = false;
  view.resize();
}

function hideMessage(): void {
  if (message.hidden) return;
  message.hidden = true;
  view.resize();
}

messageClose.addEventListener("click", () => {
  hideMessage();
  canvas.focus();
});

function problemText(problem: OpenProblem): string {
  switch (problem.kind) {
    case "unreadable":
      return m.openUnreadable({ name: problem.name, detail: problem.detail });
    case "newer":
      return m.newerFormat({ name: problem.name });
    default:
      return m.openUnsupported({ name: problem.name, detail: problem.detail });
  }
}

// ---- Songs: open dialog, recent files, drag and drop -------------------------------------

/** The file name the title falls back to: the name the host gives the song in front. */
let currentFileName: string | null = null;

/** The songs of the window, one per tab (from the host). */
const [songTabs, setSongTabs] = createSignal<SongTabs>({ active: "", songs: [] });
/** Whether the start has asked the host for the tabs (until then the start page isn't shown). */
const [tabsKnown, setTabsKnown] = createSignal(false);
/** No song is open: the window shows the start page (landing.tsx). */
const noSong = () => tabsKnown() && songTabs().songs.length === 0;
/** What the start page lists: the last session's songs and the recent files. */
const [lastSession, setLastSession] = createSignal<LastSessionSong[]>([]);
const [recentFiles, setRecentFiles] = createSignal<RecentFile[]>([]);

async function refreshLanding(): Promise<void> {
  const [last, recent] = await Promise.all([
    transport.lastSession().catch(() => []),
    transport.recentFiles().catch(() => []),
  ]);
  setLastSession(last);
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
  if (noSong()) document.querySelector<HTMLElement>("#landing .landing-action")?.focus();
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
  const song = noSong() ? "" : view.system?.title || fileName || "";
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
    defaultZoom = percent / 100;
    saveScoreSize(percent);
    app.set("ui", "scoreSize", percent);
  },
  held: () => switching,
});
dock.api.onDidLayoutChange(() => memory.changed());
// The layout of the song in front is kept when the window goes (the page is hidden or closed).
window.addEventListener("pagehide", () => memory.flush(true));
render(() => createComponent(ViewMenu, { dock, app, layout, memory }), document.getElementById("view-controls")!);

/** Runs `change` (which may bring another song to the front) and shows the song in front
 * afterwards: the view the song was left in (mode, zoom, scroll position, cursor), its mixer
 * and inserts. Playback stops. False if another change is under way. */
async function frontChange(change: () => Promise<SongTabs | void>): Promise<boolean> {
  if (switching || !harness.ready) return false;
  // The layout the song in front has now is written before another one takes its place.
  memory.flush(true);
  switching = true;
  // The view of the song that goes to the back stays with it.
  await session.sendView();
  session.hold(true);
  try {
    const before = songTabs().active;
    const answer = await change();
    applyTabs(answer ?? (await transport.songs()));
    if (songTabs().active !== before) await showFront(before);
    return true;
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
  if (playing) stopped();
  hideMessage();
  loopButton.setAttribute("aria-pressed", "false");
  const state = await transport.sessionState().catch(() => null);
  // The layout of this song (the panels, the interface size) before its first page is cut.
  const front = frontSong();
  const layoutZoom = front ? memory.enter(front) : null;
  if (state?.view) {
    view.mode = state.view.mode;
    view.zoom = viewZoom(state.view);
  } else if (layoutZoom !== null) {
    // A song opened now: it starts at the zoom its layout has.
    view.zoom = layoutZoom;
  }
  showZoom();
  pageViewButton.setAttribute("aria-pressed", String(view.isPage));
  const stillOpen = songTabs().songs.some((s) => s.id === before);
  await view.reopen(stillOpen ? before : null, songTabs().active);
  if (state?.view) await view.restoreView(state.view);
  await ensureCursor();
  view.dirty = state?.song.dirty ?? false;
  shownDirty = view.dirty;
  void refreshMixer();
  void refreshInserts();
  showTitle();
}

let opening = false;

/** Opens a song in a new tab (or brings its tab to the front, if it is open); playback stops.
 * On error the song in front stays. */
async function openSong(source: SongSource): Promise<void> {
  if (opening || !harness.ready) return;
  opening = true;
  const name = sourceName(source);
  const before = status.textContent;
  status.textContent = m.opening({ name });
  try {
    await frontChange(() => transport.open(source));
    status.textContent = m.opened({ name });
  } catch (error) {
    status.textContent = before;
    showMessage(error instanceof OpenFailure ? problemText(error.problem) : m.error({ message: String(error) }));
  } finally {
    opening = false;
    focusMain();
  }
}

/** A new, empty song in a new tab, with the cursor in its first bar. */
async function newSong(): Promise<void> {
  try {
    if (!(await frontChange(() => transport.newSong(m.newSongTrack(), defaultStylesheetJson())))) return;
    // On the top string, as after a click there.
    const first = view.columns.get(0);
    const strings = view.system?.modelStaves[0]?.strings ?? 1;
    const cursor = first ? view.endSlot(first, 0, 0, Math.max(strings - 1, 0)) : null;
    if (cursor) view.setCursor(cursor);
  } catch (error) {
    showMessage(m.error({ message: String(error) }));
  }
}

/** The demo song in a new tab. */
async function demoSong(): Promise<void> {
  try {
    await frontChange(() => transport.demoSong());
  } catch (error) {
    showMessage(m.error({ message: String(error) }));
  }
}

/** The songs of the last session come back in their tabs, with their unsaved changes. */
async function restoreSession(): Promise<void> {
  const unsaved = lastSession()
    .filter((s) => s.unsaved)
    .map((s) => s.name || m.untitledSong());
  let missing: string[] = [];
  try {
    const done = await frontChange(async () => {
      const tabs = await transport.restoreSession();
      missing = tabs.missing ?? [];
      return tabs;
    });
    if (!done) return;
    if (missing.length > 0) showMessage(m.restoreMissing({ name: missing.join(", ") }));
    else if (unsaved.length > 1) showMessage(m.restoredSeveral({ names: unsaved.join(", ") }));
    else if (unsaved.length === 1) showMessage(m.restored({ name: unsaved[0] }));
    else status.textContent = m.sessionRestored();
  } catch (error) {
    showMessage(m.error({ message: String(error) }));
  }
  void refreshLanding();
}

async function forgetRecent(path: string): Promise<void> {
  try {
    setRecentFiles(await transport.forgetRecent(path));
  } catch (error) {
    showMessage(m.error({ message: String(error) }));
  }
}

/** Brings the song `id` to the front. */
async function switchSong(id: string): Promise<void> {
  if (id === songTabs().active) {
    canvas.focus();
    return;
  }
  try {
    await frontChange(() => transport.switchSong(id));
  } catch (error) {
    showMessage(m.error({ message: String(error) }));
  }
}

/** The next (1) or previous (-1) tab. */
function switchStep(step: number): void {
  const { songs, active } = songTabs();
  if (songs.length < 2) return;
  const at = songs.findIndex((s) => s.id === active);
  void switchSong(songs[(at + step + songs.length) % songs.length].id);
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
    if (id !== songTabs().active) {
      if (!song.dirty) {
        applyTabs(await transport.closeSong(id, false, m.newSongTrack()));
        return;
      }
      await switchSong(id);
      if (songTabs().active !== id) return;
    }
    if ((await session.confirmUnsaved()) === "cancel") return;
    await frontChange(() => transport.closeSong(id, true, m.newSongTrack()));
  } catch (error) {
    showMessage(m.error({ message: String(error) }));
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

async function moveSong(id: string, to: number): Promise<void> {
  try {
    applyTabs(await transport.moveSong(id, to));
  } catch (error) {
    showMessage(m.error({ message: String(error) }));
  }
}

render(
  () =>
    createComponent(SongTabStrip, {
      tabs: songTabs,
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
      visible: noSong,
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

// ---- Track list and mixer state ----------------------------------------------------------

view.onTitle = () => showTitle();
view.onSystem = (system) => {
  app.set("song", "tracks", reconcile(system.tracks));
  // Tracks were added or removed: the mixer follows.
  if (system.tracks.length !== app.state.mixer.tracks.length && harness.ready) void refreshMixer();
};

/** Loads the mixer of the open song (it starts from the file, or what was saved for it). */
async function refreshMixer(): Promise<void> {
  try {
    app.set("mixer", reconcile(await transport.mixer()));
    // The metronome's level is the user's, not the song's: it goes to every song.
    void transport.setMixer(null, { metronome: metronomeDb }).catch(() => undefined);
  } catch {
    // Without a mixer the strips stay at their defaults.
  }
}

// ---- Metronome volume: a preference, remembered ------------------------------------------

// The same setting as in the settings (settings.tsx): the slider here and there go together.
let metronomeDb = settingValue<number>("metronomeVolume");
function showMetronomeVolume(): void {
  metronomeVolume.value = String(metronomeDb);
  metronomeVolume.setAttribute("aria-valuetext", dbText(metronomeDb));
  metronomeVolume.title = `${m.metronomeVolume()}: ${dbText(metronomeDb)}`;
}
onSetting<number>("metronomeVolume", (db) => {
  metronomeDb = db;
  showMetronomeVolume();
  void transport.setMixer(null, { metronome: db }).catch(() => undefined);
});
const setMetronomeDb = (db: number) => setSetting("metronomeVolume", db);
metronomeVolume.setAttribute("aria-label", m.metronomeVolume());
showMetronomeVolume();
metronomeVolume.addEventListener("input", () => setMetronomeDb(Number(metronomeVolume.value)));
metronomeVolume.addEventListener("dblclick", () => setMetronomeDb(0));

void refreshMixer();

/** Loads the song's inserts; says which saved plugins are no longer installed. */
async function refreshInserts(): Promise<void> {
  await inserts.refresh();
  const missing = inserts.state().missing;
  if (missing.length > 0) showMessage(m.insertsMissing({ names: missing.join(", ") }));
}
void refreshInserts();

// ---- Input -------------------------------------------------------------------------------

/** Filled in once the drum grid panel exists (see below). */
const drumGridHooks = { show: (): void => dock.show("drumgrid", true) };

/** The keys and the mouse of the score are in editor.ts (keymap.json lists the shortcuts). */
const lyricsEntry = installLyricsEntry(canvas, (text) => showMessage(text));
const editor = installEditor(view, transport, {
  togglePlay: () => void togglePlay(),
  playOrStop: () => void playOrStop(),
  clickedPlace: () => void playFromCursor(),
  toggleLoop: () => void toggleLoop(),
  toggleView: () => void toggleView(),
  chooseSong: () => void chooseSong(),
  save: (asNew) => void session.save(asNew),
  newSong: () => void newSong(),
  closeSong: () => void closeSong(),
  switchSong: (step) => switchStep(step),
  zoom: (factor) => view.setZoom(factor === null ? defaultZoom : view.zoom * factor),
  showMessage: (text) => showMessage(text),
  drumGrid: () => drumGridHooks.show(),
  enterLyrics: () => lyricsEntry.open(),
  editBend: () => void openCurveEditor({ kind: "bend", showMessage }),
  exportAudio: () => void audioExport.open(),
  noSong,
  chordFromNotes: () => {
    editorApi()
      .set({ chordFromNotes: true }, true)
      .catch((error) => {
        if (error instanceof ProblemError) showMessage(editProblemText(error.problem, error.detail));
        else showMessage(m.error({ message: String(error) }));
      });
  },
});
// The Edit panel's tiles run the editor's commands; a refused change shows why.
registerEditPalette(editor, {
  message: (error) => {
    if (error instanceof ProblemError) showMessage(editProblemText(error.problem, error.detail));
    else showMessage(m.error({ message: String(error) }));
  },
});
registerNoteTab();
installEditKeys(dock);
// The search in the title bar (Ctrl+K, issue #99).
document.getElementById("search-icon")!.innerHTML = iconSvg("search");
document.getElementById("search-hint")!.textContent = m.searchTitleHint();
const PANEL_COMMANDS = new Map(panelDefinitions().filter((d) => d.shortcut).map((d) => [d.shortcut!, d.id]));
const EDIT_TAB_COMMANDS: Record<string, EditTab> = { editTabNote: "note", editTabBar: "bar", editTabTrack: "track", editTabSong: "song", panelPalette: "note" };
installSearch(document.getElementById("search-open")!, {
  app,
  canRun: (id) =>
    PANEL_COMMANDS.has(id) || id in EDIT_TAB_COMMANDS || ["focusLayout", "panelNext", "panelPrevious"].includes(id) || (commandById(id)?.kind ?? "digit") !== "digit",
  runCommand: (id) => {
    const tab = EDIT_TAB_COMMANDS[id];
    if (tab) {
      showEditTab(tab);
      dock.show("inspector", true);
    } else if (PANEL_COMMANDS.has(id)) dock.show(PANEL_COMMANDS.get(id)!, true);
    else if (id === "focusLayout") layout.toggle();
    else if (id === "panelNext" || id === "panelPrevious") focusCycle(dock, app, id === "panelNext" ? 1 : -1);
    else {
      canvas.focus();
      editor.run(id);
    }
  },
  showPanel: (id) => dock.show(id, true),
  showEditPanel: () => {
    if (!dock.isVisible("inspector")) dock.show("inspector", false);
  },
  panelElement: (id) => dock.elementOf(id),
  focusPreference: (id) => focusSetting(id),
  goTo: (track, bar) => {
    if (!editorApi().goTo(track, bar)) {
      void app.actions.showTracks(null).then(() => editorApi().goTo(track, bar));
    }
    canvas.focus();
  },
  cursorAt: () => editorApi().cursorAt(),
  barCount: () => view.system?.masterBars.length ?? 0,
  sections: () => view.system?.sections ?? [],
  lyrics: () => transport.lyrics(),
});
setEditorApi(createEditorApi(view, transport, editor));

// The ghost rest at the end slot (issue #333): its note value is the one the next typed beat
// gets, which only the engine knows (a value chosen at the end slot, else the beat before).
// Asked whenever the cursor or the song changes; the ghost keeps its last value until the
// answer is here, so moving between end slots doesn't flicker.
const NOTE_VALUE_ORDER: NoteValueName[] = [
  "long",
  "doubleWhole",
  "whole",
  "half",
  "quarter",
  "eighth",
  "sixteenth",
  "thirtySecond",
  "sixtyFourth",
  "oneHundredTwentyEighth",
  "twoHundredFiftySixth",
];
let ghostAsked = 0;
function refreshGhostRest(): void {
  const cursor = view.cursor;
  if (!cursor || cursor.beat !== null || view.selection) {
    view.setGhostRest(null);
    return;
  }
  const mine = ++ghostAsked;
  void editorApi()
    .inspect(true)
    .then((info) => {
      if (mine !== ghostAsked) return;
      const duration = info?.beats?.ghost ? info.beats.duration : null;
      const value = duration && duration !== "mixed" ? NOTE_VALUE_ORDER.indexOf(duration.value) : -1;
      view.setGhostRest(duration && duration !== "mixed" && value >= 0 ? { value, dots: duration.dots } : null);
    })
    .catch(() => mine === ghostAsked && view.setGhostRest(null));
}
editorApi().onTargetChange(refreshGhostRest);
editorApi().onChange(refreshGhostRest);
render(() => createComponent(Lcd, { app }), document.getElementById("lcd-holder")!);
render(() => createComponent(FocusTools, { app, layout }), document.getElementById("focus-holder")!);

// The inspector's selection group is there while the cursor is; the track follows the cursor.
// The drum grid comes up the first time the cursor goes onto a drum staff.
// The store follows the cursor only once typing pauses: updating it re-renders the
// inspector's track sections, which on every keystroke broke the 8 ms budget (plan §5.1).
let drumGridOffered = false;
let cancelFollow: (() => void) | undefined;
function followCursor(): void {
  const cursor = view.cursor;
  const model = cursor && view.system?.modelStaves[cursor.staff];
  if ((app.state.inspector !== null) !== Boolean(cursor)) actions.setInspector(cursor ? { target: true } : null);
  if (model && app.state.selection.track !== model.track) app.set("selection", "track", model.track);
}
/** When the pointer last went down in the track overview (it moves the cursor from there). */
let overviewTouched = Number.NEGATIVE_INFINITY;
document.addEventListener(
  "pointerdown",
  (e) => {
    if ((e.target as Element | null)?.closest?.('.tl-panel[data-panel="overview"]')) overviewTouched = performance.now();
  },
  true,
);

view.onTarget(() => {
  cancelFollow?.();
  cancelFollow = whenIdle(followCursor);
  const cursor = view.cursor;
  const model = cursor && view.system?.modelStaves[cursor.staff];
  // Not in the focus layout: showing a panel would end it.
  if (model?.instrument === 1 && !drumGridOffered && !dock.isFocusLayout()) {
    drumGridOffered = true;
    // Not over the track overview when the click that brought the cursor here was in it (a drum
    // track's bar there): the overview stays where the user is working.
    const overview = dock.api.getPanel("overview");
    const fromOverview = overview?.api.isVisible === true && performance.now() - overviewTouched < 1500;
    dock.show("drumgrid", false);
    // Its tab comes to the front (the overview's or the mixer's is in front of it), without taking the focus.
    if (fromOverview) overview?.api.setActive();
    else dock.api.getPanel("drumgrid")?.api.setActive();
    canvas.focus();
  }
});

undoButton.addEventListener("click", () => void view.history(EditCode.Undo, performance.now()));
redoButton.addEventListener("click", () => void view.history(EditCode.Redo, performance.now()));
zoomIn.addEventListener("click", () => view.setZoom(view.zoom * 1.25));
zoomOut.addEventListener("click", () => view.setZoom(view.zoom * 0.8));
/** The zoom next to the buttons; follows Ctrl+wheel and the keys too. */
function showZoom(): void {
  zoomLevel.textContent = `${Math.round(view.zoom * 100)} %`;
}
view.onZoom = () => {
  showZoom();
  memory.changed();
};
showZoom();
new ResizeObserver(() => view.resize()).observe(canvas);

/** Moving the window to a screen with another pixel ratio changes no size, so the
 * ResizeObserver misses it: a media query on the current ratio notices, once per ratio. */
function watchPixelRatio(): void {
  const query = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
  query.addEventListener(
    "change",
    () => {
      view.resize();
      watchPixelRatio();
    },
    { once: true },
  );
}
watchPixelRatio();

// ---- The keystroke benchmark (plan §5.1) -------------------------------------------------

/**
 * Types `count` fret numbers into the notes in view, one after another, as key events that go
 * through the same handler as real keys, and waits for each to be on screen.
 */
async function benchKeys(count: number) {
  const targets = view.beatsWithNotes();
  if (targets.length === 0) throw new Error("no notes in view");
  view.latency.clear();
  for (let k = 0; k < count; k++) {
    const target = targets[k % targets.length];
    view.setCursor(view.cursorOn(view.columns.get(target.column)!, target.beat, target.note.string));
    const digit = (target.note.fret + 1 + (k % 9)) % 10;
    window.dispatchEvent(new KeyboardEvent("keydown", { key: String(digit), code: `Digit${digit}` }));
    await view.enqueue(() => null, 0);
    await nextFrame();
  }
  return {
    keys: count,
    transport: transport.name,
    renderer: renderer.info,
    userAgent: navigator.userAgent,
    devicePixelRatio: window.devicePixelRatio,
    canvas: [canvas.width, canvas.height],
    frame: view.latency.stats("frame"),
    drawn: view.latency.stats("drawn"),
    response: view.latency.stats("response"),
    draw: view.latency.stats("draw"),
    engineMicros: view.latency.stats("engine"),
  };
}

/** Round trips through the transport for messages of different sizes (columns 0..n). */
async function benchIpc(rounds = 200) {
  const result: Record<string, { bytes: number; p50: number; p90: number; p99: number }> = {};
  for (const count of [0, 1, 4, 16]) {
    const times: number[] = [];
    let bytes = 0;
    for (let k = 0; k < rounds; k++) {
      const started = performance.now();
      bytes = (await transport.columns(0, count)).byteLength;
      times.push(performance.now() - started);
    }
    times.sort((a, b) => a - b);
    const at = (q: number) => times[Math.min(times.length - 1, Math.floor(q * times.length))];
    result[`columns ${count}`] = { bytes, p50: at(0.5), p90: at(0.9), p99: at(0.99) };
  }
  return result;
}

/**
 * Keyboard test with real keys (ADR 0004): the cursor goes to the first note of a fretted
 * staff, and every key event is reported with what the layout made of it and the fret
 * afterwards. Run the desktop app with --keyboard-test and press keys on the keyboard to test.
 */
function startKeyboardTest(): void {
  const first = view.beatsWithNotes()[0];
  if (!first) return;
  view.setCursor(view.cursorOn(view.columns.get(first.column)!, first.beat, first.note.string));
  view.requestDraw();
  const fret = () => {
    const found = view.cursorBeat();
    if (!found || !view.cursor) return null;
    for (let k = 0; k < found.beat.noteCount; k++) {
      const note = found.column.notes[found.beat.firstNote + k];
      if (note.string === view.cursor.string) return note.fret;
    }
    return null;
  };
  void transport.report("keyboard-ready", { fret: fret(), zoom: view.zoom });
  window.addEventListener("keydown", (event) => {
    const action = resolve(event);
    const record = {
      key: event.key,
      code: event.code,
      ctrl: event.ctrlKey,
      alt: event.altKey,
      shift: event.shiftKey,
      altGraph: event.getModifierState("AltGraph"),
      action: action?.kind ?? null,
    };
    void view.enqueue(() => null, 0).then(() => transport.report("key", { ...record, fret: fret(), zoom: view.zoom }));
  });
}

// For test harnesses (Playwright, the desktop app's --bench-keys).
const harness = {
  view,
  editor,
  app,
  dock,
  editorApi: editorApi(),
  registerSection,
  /** The colour engine, for the contrast sweep in scripts/layout.mjs. */
  theme: { tokens: themeTokens, contrastChecks, oklchHex },
  /** The settings and the shortcuts (scripts/settings.mjs). */
  settings: { SETTINGS, focusSetting, shortcutCommands, setSetting },
  benchKeys,
  benchIpc,
  firstPage: 0,
  /** performance.now() when each step of starting finished. */
  marks: {} as Record<string, number>,
  ready: false,
};
(window as unknown as { taktloft: typeof harness }).taktloft = harness;

// ---- Start: atlas and first page at the same time ----------------------------------------

async function start(): Promise<void> {
  const marks = harness.marks;
  marks.script = performance.now();
  view.resize();
  const config = await transport.config();
  marks.config = performance.now();
  const atlasLoaded = transport.atlas().then((buffer) => {
    marks.atlasReceived = performance.now();
    return decodeAtlas(buffer);
  });
  // No song open: the start page, unless the address asks for the demo song (`?demo`, for
  // tests and screenshots).
  const first = await transport.songs().catch(() => null);
  if (first && first.songs.length === 0 && new URLSearchParams(location.search).has("demo")) {
    await transport.demoSong();
    // The inserts asked for at load time were those of the empty song before it.
    void refreshInserts();
  }
  // The view the last session kept (or that a reload of the page left): its mode and zoom
  // decide what the first page is.
  const state = await transport.sessionState().catch(() => null);
  if (state?.view) {
    view.mode = state.view.mode;
    view.zoom = viewZoom(state.view);
    pageViewButton.setAttribute("aria-pressed", String(view.isPage));
    showZoom();
  }
  const opened = view
    .open()
    .then(() => (state?.view ? view.restoreView(state.view) : undefined))
    .then(ensureCursor)
    .then(() => (marks.viewDrawn = performance.now()));
  const [atlas] = await Promise.all([atlasLoaded, opened]);
  renderer.setAtlas(atlas);
  view.drawNow();
  marks.drawn = performance.now();
  await nextFrame();
  harness.firstPage = performance.now();
  harness.ready = true;
  status.textContent = m.firstPage({ ms: harness.firstPage.toFixed(0) });
  const startFile = await transport.startFile();
  await refreshTabs();
  setTabsKnown(true);
  // The window shows what it was left with: the layout of the song in front is only checked.
  const front = frontSong();
  if (front) memory.enter(front, false);
  memory.enable();
  showTitle();
  // A file given at start that can't be opened: the start page, and why.
  if (startFile.error) showMessage(problemText(startFile.error));
  await transport.report("first-page", {
    ms: harness.firstPage,
    marks,
    transport: transport.name,
    renderer: renderer.info,
    columns: view.columns.size,
  });
  view.fetchMissing();
  view.onStatus();
  // The first start asks once whether to download Surge XT (not during benchmarks and tests).
  if (!config.benchIpc && config.benchKeys === 0 && !config.keyboardTest) void offerAtStart(transport);
  if (config.benchIpc || config.benchKeys > 0) {
    // Benchmarks measure the steady state, after every column has arrived.
    while (view.allColumnsAt === 0) await new Promise((resolve) => setTimeout(resolve, 20));
    await transport.report("all-columns", { ms: view.allColumnsAt, columns: view.columns.size });
  }
  if (config.keyboardTest) startKeyboardTest();
  if (config.benchIpc) await transport.report("ipc", await benchIpc());
  if (config.benchKeys > 0) {
    const result = await benchKeys(config.benchKeys);
    await transport.report("keys", result);
  }
}

start().catch((error: unknown) => {
  status.textContent = m.error({ message: String(error) });
  console.error(error);
});
