// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The app's window: the Desk layout (title bar with the song tabs, transport row, icon rail,
// the dock with the score and the panels, status bar) or the focus layout (focus.tsx);
// the score, its input, playback, the songs, the theme from the accent colour (theme.ts), and
// latency measurements (ADR 0004).
//
// This file puts the window together; the parts with their own state are in main/.

// First: repairs key events before any other listener sees them.
import "./keyfix";
// The webview's own context menu and browser keys (reload, print, find, …) are blocked (#101).
import "./browserkeys";
import "./style.css";
import { createComponent, createSignal } from "solid-js";
import { initDownloads, offerAtStart } from "./downloads";
import { initUpdates, UpdateButton } from "./updates";
import { reconcile } from "solid-js/store";
import { render } from "solid-js/web";
import { type AppActions, createAppStore } from "./app/store";
import { setAppVersion } from "./help";
import { m, startLanguage } from "./i18n";
import { drumGridPanel, setDrumGridApi } from "./drumgrid/drumgrid";
import { ProblemError } from "./bridge/api";
import { installEditor, problemText as editProblemText } from "./editor";
import { installExport } from "./export/window";
import { installLyricsEntry } from "./lyrics";
import { installTextEntry } from "./text-entry";
import { createEditorApi, editorApi, setEditorApi } from "./editor-api";
import { openCurveEditor } from "./widgets/bendeditor";
import { TRACK_COMMANDS, runTrackAction } from "./widgets/edit/trackactions";
import { registerEditInspector } from "./widgets/edit-sections";
import { registerEditPalette } from "./widgets/edit-tiles";
import { nextFrame } from "./latency";
import { decodeAtlas, EditCode, type Id, idText } from "./bridge/protocol";
import { scoreRenderer } from "./nowebgl";
import { benchIpc, benchKeys, startKeyboardTest } from "./bench";
import { controllerFor } from "./widgets/sound";
import { createInsertsController } from "./inserts";
import { showEditTab } from "./app/edit-tab";
import { goToTrack, selectTrack } from "./app/go-to-track";
import {
  applyUiSize,
  focusSetting,
  loadScoreSize,
  loadUiSize,
  onSetting,
  outputChoice,
  SETTING_TOPICS,
  SETTINGS,
  setSetting,
  setSettingsOpener,
  setSettingsTopic,
  settingValue,
} from "./app/settings";
import { installAudioInput } from "./app/audioinput";
import { chooseAudioOutput, installAudioOutput } from "./app/audiooutput";
import { SettingsButton, settingsDialogOpen, settingsPanel, toggleSettingsDialog } from "./settings/settings";
import { shortcutCommands } from "./shortcuts";
import { inspectorPanel, installEditKeys } from "./inspector/inspector";
import { instrumentPanel } from "./instrument/panel";
import { tunerPanel } from "./tuner/panel";
// Imported here, not with the rest of main/: its styles keep their place in the cascade.
import { installTitleSearch } from "./main/titlesearch";
import { registerNoteTab } from "./inspector/note-tab";
import { registerStylesheetSection } from "./inspector/stylesheet";
import { installPageStyle, pageStylePanel } from "./pagestyle/pagestyle";
import { mixerPanel } from "./mixer/mixer";
import { registerStripSection } from "./mixer/inspectorstrip";
import { automationPanel } from "./automation/automation";
import { overviewPanel } from "./overview/overview";
import { installShortcuts } from "./shell/commands";
import { createDock } from "./shell/dock";
import { syncWindows } from "./shell/popout";
import { registerPanel, registerSection } from "./shell/registry";
import { FocusTools, installLayoutMode, LayoutSwitch } from "./focus";
import { installTrackHeaders } from "./trackheaders";
import { Rail } from "./shell/rail";
import { installCompactLayout } from "./shell/compact";
import { Lcd } from "./lcd";
import { contrastChecks, oklchHex, tokens as themeTokens } from "./theme";
import { connect, viewZoom } from "./bridge/transport";
import { installScoreScrolling } from "./scrollbars";
import { installSession } from "./session";
import { ScoreView } from "./view";
import { installCursorFollow, installGhostRest } from "./main/cursor";
import {
  canvas,
  exportButton,
  redoButton,
  saveAsButton,
  saveButton,
  status,
  undoButton,
  zoomIn,
  zoomOut,
} from "./main/elements";
import { labelControls } from "./main/labels";
import { installMessages, problemText } from "./main/messages";
import { installMixing } from "./main/mixing";
import { installPlayback } from "./main/playback";
import { PracticeCells } from "./main/practicecells";
import { Countdown } from "./main/practicemenu";
import { songPlace } from "./main/songdata";
import { installSongs } from "./main/songs";
import { installReplays } from "./main/replay";
import { installStatusBar } from "./main/statusbar";
import { UndoMenus } from "./main/undomenu";
import { installViewControls } from "./main/viewcontrols";
import { installTheme, loadTheme } from "./main/theme";
import { asError, asWarning } from "./messagestack";

// The language chosen in the settings, else the system's (#93).
startLanguage();

labelControls();

const transport = connect();
// Free instruments to download (#383): the picker, the settings and the first start use it.
initDownloads(transport);
// Updating from inside the app (#252): looks by itself, downloads on request and restarts on
// request; unsaved changes stay in their journals and come back (#661).
initUpdates(transport, { openSongs: () => songs.openSongs(), saveAll: () => songs.saveAll() });
saveButton.addEventListener("click", () => {
  void session.save(false);
  canvas.focus();
});
saveAsButton.addEventListener("click", () => {
  void session.save(true);
  canvas.focus();
});
// Print and export (#152): the window asks what and how, the engine draws, writes and renders.
const exportWindow = installExport({
  transport,
  tracks: () => view.system?.tracks ?? [],
  selectedBars: () => view.selectedBars(),
  loopBars: () => (view.looping ? view.selectedBars() : null),
  songName: () => view.system?.title ?? "",
  stopMusic: async () => {
    if (playback.isPlaying()) await stopPlay();
  },
  done: () => canvas.focus(),
});
exportButton.addEventListener("click", () => void exportWindow.open());

// ---- The app store and the dock ------------------------------------------------------------

/** The plugin inserts of the open song. */
const inserts = createInsertsController(transport, {
  run: (work, slow) => mixing.recorder.run(work, slow),
  moves: (key) => mixing.recorder.moves(key),
  noted: (step) => mixing.recorder.noted(step),
});

const actions: AppActions = {
  setMix: (track, change) => changeMix(track, change),
  recorded: (work, slow) => mixing.recorder.run(work, slow),
  noted: (step) => mixing.recorder.noted(step),
  showTracks: (shown) => view.showTracks(shown),
  selectTrack: (track) => void selectTrack(app, track),
  togglePlay: () => togglePlay(),
  playFromCursor: () => playFromCursor(),
  setViewMode: (mode) => viewControls.choose(mode),
  showAutomation: () => dock.show("automation", true),
  focusScore: () => {
    // From a pop-out window the main window comes first.
    window.focus();
    canvas.focus();
  },
  showMessage: (text, options) => showMessage(text, options),
  setSelection: (selection) => app.set("selection", selection),
  setInspector: (data) => app.set("inspector", data ? reconcile(data) : null),
};
const app = createAppStore(transport, actions, inserts, {
  theme: loadTheme(),
  uiSize: loadUiSize(),
  scoreSize: loadScoreSize(),
  viewMode: "horizontal",
  staffMm: null,
});
const mixing = installMixing(transport, app, inserts, (text, options) => showMessage(text, options), {
  inHand: () => replays.inHand(),
  queued: (work) => view.queued(work),
  made: (step, origin) => {
    replays.made(step, origin);
    view.canUndo = true;
    view.canRedo = false;
    view.onStatus();
  },
});
const { changeMix, refreshMixer, refreshInserts } = mixing;

registerPanel(inspectorPanel);
registerPanel(mixerPanel);
// "Level and pan" in the Edit panel is the mixer's channel strip of the track.
registerStripSection();
registerPanel(overviewPanel);
registerPanel(automationPanel);
registerPanel(instrumentPanel);
registerPanel(tunerPanel);
registerPanel(pageStylePanel);
// The settings (#96): closed, and floating over the window when opened.
registerPanel(settingsPanel);
// Editing (M2): the drum grid is tabbed with the mixer and hidden until a drum staff is chosen.
registerPanel(drumGridPanel);
setDrumGridApi(editorApi());
let colorRevision=0;
let colorTimer:ReturnType<typeof setTimeout>;
function refreshColors(){
 const current=++colorRevision;
 clearTimeout(colorTimer);
 colorTimer=setTimeout(async()=>{
 try{
 const ov=await transport.overview();
 if(current===colorRevision)app.set("song","colors",reconcile(ov.tracks.map(t=>"#"+t.color.map(v=>v.toString(16).padStart(2,"0")).join(""))));
 }catch{ /* Use the palette while the document is loading. */ }
 },100);
}
editorApi().onChange(refreshColors);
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

const renderer = scoreRenderer(canvas, transport);
const view = new ScoreView(canvas, renderer, transport);
const { showMessage, hideMessage } = installMessages();
// Scrollbars over the score and the "Follow playback" button.
installScoreScrolling(view);

// Desk or focus layout (focus.tsx), and the rail of panel buttons.
const layout = installLayoutMode(dock, () => view.resize());
// The track names beside the score (issue #95).
installTrackHeaders(view, app, {
  onSelect: (track, options) => {
    // The cursor moves to that track, in the bar it is in now (while playing: where the music
    // is), as in the track overview, and the selected track with it (#511, #716, #913).
    void goToTrack(app, track, undefined, options);
    showEditTab("track");
    canvas.focus();
  },
  resize: () => view.resize(),
});
render(() => createComponent(LayoutSwitch, { layout, onChange: () => canvas.focus() }), document.getElementById("layout-switch")!);
render(() => createComponent(Rail, { dock, app }), document.getElementById("rail")!);
const viewControls = installViewControls(view, transport, app);
view.onPaper = () => app.set("ui", "staffMm", view.paper ? view.paper.spaceMm * 4 : null);
const session = installSession(view, transport, {
  refreshTitle: () => retitle(),
  setFileName: (name) => saved(name),
  showMessage: (text, options) => showMessage(text, options),
  confirmAll: () => confirmAll(),
  tabName: () => songTabs().songs.find((s) => s.id === songTabs().active)?.name ?? "",
  anyDirty: () => songTabs().songs.some((s) => s.dirty),
  leaving: () => practice.flush(),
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
installPageStyle(
  () => dock.show("pagestyle", true),
  () => songTabs().active || null,
);
setSettingsOpener(() => {
  if (document.body.dataset.landing === "true") {
    if (!settingsDialogOpen()) toggleSettingsDialog(showSettingsState);
  } else {
    dock.show("settings", false);
  }
});
render(
  () => [createComponent(UpdateButton, {}), createComponent(SettingsButton, { open: settingsShown, onToggle: toggleSettings })],
  document.getElementById("settings-controls")!,
);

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
// Where the sound comes out (#203): the player starts with the system's default output.
installAudioOutput(transport, showMessage);
installAudioInput(transport);
const chooseOutput = () => void chooseAudioOutput(outputChoice());
for (const id of ["outputDevice", "outputDriver", "outputBuffer"]) onSetting(id, chooseOutput);
if (outputChoice().device || outputChoice().exclusive || outputChoice().buffer) chooseOutput();
// What the score marks as probably wrong (#203); the engine marks everything until told.
const showChecks = async () => {
  await transport.setChecks(settingValue("checkBars"), settingValue("checkNotes"));
  await view.refresh();
};
for (const id of ["checkBars", "checkNotes"]) onSetting(id, () => void showChecks());
if (!settingValue("checkBars") || !settingValue("checkNotes")) void showChecks();
// An edit is heard (#768); the app starts silent until told.
const hearEdits = () => void transport.setAudition(settingValue("hearEdits"));
onSetting<boolean>("hearEdits", () => hearEdits());
hearEdits();
installTheme(app, view, renderer, dock);

// ---- Status ------------------------------------------------------------------------------

view.onStatus = () => {
  showDirty();
  undoButton.disabled = !view.canUndo;
  redoButton.disabled = !view.canRedo;
};

// ---- Playback (main/playback.ts) ----------------------------------------------------------

const playback = installPlayback(transport, view, app);
const { practice, togglePlay, playFromCursor, playOrStop, stopPlay, toggleLoop } = playback;

// ---- Songs (main/songs.ts) ----------------------------------------------------------------

/** Settles when the first page is there (`harness.ready`): what changes the song in front waits
 * for it. */
let firstPageShown!: () => void;
const firstPage = new Promise<void>((done) => (firstPageShown = done));

const songs = installSongs({
  transport,
  view,
  app,
  dock,
  layout,
  session,
  showMessage,
  hideMessage,
  isPlaying: playback.isPlaying,
  stopped: playback.stopped,
  refreshMixer,
  refreshInserts,
  showZoom: viewControls.showZoom,
  adoptView: (state) => {
    viewControls.adopt(state);
    practice.adopt(state);
  },
  setDefaultZoom: (zoom) => (defaultZoom = zoom),
  ready: firstPage,
});
const { songTabs, setTabsKnown, startShown, frontSong, memory, showDirty, retitle, saved, showTitle } = songs;
const { refreshTabs, ensureCursor, chooseSong, newSong, closeSong, reopenClosed, switchStep, confirmAll } = songs;

// ---- Track list and mixer state ----------------------------------------------------------

view.onTitle = () => showTitle();
/** The tracks in order, by their first staff: tells a track that moved from one that stayed. */
const trackOrder = (tracks: readonly { staves: readonly Id[] }[]): string => tracks.map((t) => (t.staves[0] ? idText(t.staves[0]) : "")).join(",");
view.onSystem = (system) => {
  const moved = trackOrder(app.state.song.tracks) !== trackOrder(system.tracks);
  app.set("song", "tracks", reconcile(system.tracks));
  refreshColors();
  // Tracks were added, removed or moved: the mixer, the inserts and the sounds follow them
  // (the player keeps each track's settings with the track, #579).
  if ((system.tracks.length !== app.state.mixer.tracks.length || moved) && harness.ready) {
    void refreshMixer();
    if (moved) void refreshInserts();
  }
};

void refreshMixer();
void refreshInserts();

// ---- Input -------------------------------------------------------------------------------

/** Filled in once the drum grid panel exists (see below). */
const drumGridHooks = { show: (): void => dock.show("drumgrid", true) };

/** The keys and the mouse of the score are in editor.ts (keymap.json lists the shortcuts). */
const lyricsEntry = installLyricsEntry(canvas, showMessage);
const textEntry = installTextEntry(view, showMessage);
const editor = installEditor(view, transport, {
  togglePlay: () => void togglePlay(),
  playOrStop: () => void playOrStop(),
  clickedPlace: () => void playFromCursor(),
  toggleLoop: () => void toggleLoop(),
  changeSpeed: (direction) => {
    if (!playback.isPlaying() && !playback.isStarting()) return false;
    practice.nudge(direction);
    return true;
  },
  toggleView: () => viewControls.toggle(),
  viewCommand: (id) => viewControls.run(id),
  chooseSong: () => void chooseSong(),
  save: (asNew) => void session.save(asNew),
  newSong: () => void newSong(),
  closeSong: () => void closeSong(),
  reopenSong: () => void reopenClosed(),
  switchSong: (step) => switchStep(step),
  zoom: (factor) => view.setZoom(factor === null ? defaultZoom : view.zoom * factor),
  showMessage: (text, options) => showMessage(text, options),
  drumGrid: () => drumGridHooks.show(),
  enterLyrics: () => lyricsEntry.open(),
  enterText: () => textEntry.open(),
  editBend: () => void openCurveEditor({ kind: "bend", showMessage }),
  openExport: (format) => void exportWindow.open(format),
  trackCommand: (id) => {
    const action = TRACK_COMMANDS[id];
    if (action) void runTrackAction(app, action);
  },
  startShown,
  chordFromNotes: () => {
    editorApi()
      .set({ chordFromNotes: true }, true)
      .catch((error) => {
        if (error instanceof ProblemError) showMessage(editProblemText(error.problem, error.detail), asWarning);
        else showMessage(m.error({ message: String(error) }), asError);
      });
  },
});
// The Edit panel's tiles run the editor's commands; a refused change shows why.
registerEditPalette(editor, {
  message: (error) => {
    if (error instanceof ProblemError) showMessage(editProblemText(error.problem, error.detail), asWarning);
    else showMessage(m.error({ message: String(error) }), asError);
  },
});
registerNoteTab();
installEditKeys(dock);
installTitleSearch(app, dock, layout, editor, view, transport);
setEditorApi(createEditorApi(view, transport, editor));
// Tips at the bottom left, the cursor and the selection at the bottom right (#723).
const statusBar = installStatusBar({
  target: () => editorApi().target(),
  statusBar: (target) => transport.statusBar(target),
  onChange: (listener) => editorApi().onChange(listener),
  onTargetChange: (listener) => editorApi().onTargetChange(listener),
  focusScore: () => app.actions.focusScore(),
});
dock.api.onDidAddPopoutGroup(({ window: popup }) => statusBar.watch(popup.document));

installGhostRest(view);
render(() => createComponent(Lcd, { app }), document.getElementById("lcd-holder")!);
render(
  () => createComponent(PracticeCells, { app, view, transport, practice }),
  document.getElementById("practice-holder")!,
);
render(() => createComponent(Countdown, { app }), document.getElementById("countdown")!);
installCompactLayout(dock, {
  resize: () => view.resize(),
  focusScore: () => app.actions.focusScore(),
  // A second display, in the top bar, while the compact layout is on (the first is in ⋯).
  showLcd: (holder) => render(() => createComponent(Lcd, { app }), holder),
});
render(() => createComponent(FocusTools, { app, layout }), document.getElementById("focus-holder")!);

installCursorFollow(view, app, actions, dock);
// Undo and redo go to what they changed (#863).
const replays = installReplays({
  view,
  app,
  dock,
  refreshMixer: () => Promise.all([refreshMixer(), inserts.refresh(), controllerFor(app).refresh()]),
});
view.beforeEdit = mixing.commitLevels;
dock.api.onDidAddPopoutGroup(({ window: popup }) => mixing.watchPointer(popup));

undoButton.addEventListener("click", () => void view.history(EditCode.Undo, performance.now()));
redoButton.addEventListener("click", () => void view.history(EditCode.Redo, performance.now()));
render(() => createComponent(UndoMenus, { app, view, undo: undoButton, redo: redoButton }), document.body);
zoomIn.addEventListener("click", () => view.setZoom(view.zoom * 1.25));
zoomOut.addEventListener("click", () => view.setZoom(view.zoom * 0.8));
/** The zoom next to the buttons follows Ctrl+wheel and the keys too. */
view.onZoom = () => {
  viewControls.showZoom();
  memory.changed();
};
viewControls.showZoom();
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
  settings: { SETTINGS, SETTING_TOPICS, focusSetting, shortcutCommands, setSetting, showTopic: setSettingsTopic },
  benchKeys: (count: number) => benchKeys(view, transport, count),
  benchIpc: (rounds?: number) => benchIpc(transport, rounds),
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
  setAppVersion(config.version);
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
  viewControls.adopt(state);
  practice.adopt(state);
  if (state?.view) {
    view.zoom = viewZoom(state.view);
    viewControls.showZoom();
  }
  const opened = view
    .open()
    .then(() => {
      const place = songPlace(state);
      return place ? view.restoreView(place) : undefined;
    })
    .then(ensureCursor)
    .then(() => (marks.viewDrawn = performance.now()));
  const [atlas] = await Promise.all([atlasLoaded, opened]);
  renderer.setAtlas(atlas);
  view.drawNow();
  marks.drawn = performance.now();
  await nextFrame();
  harness.firstPage = performance.now();
  harness.ready = true;
  firstPageShown();
  status.textContent = "";
  const startFile = await transport.startFile();
  await refreshTabs();
  // An update restarted Taktloft: the songs come back before the start page would show.
  await songs.restoreAfterUpdate();
  setTabsKnown(true);
  // The window shows what it was left with: the layout of the song in front is only checked.
  const front = frontSong();
  if (front) memory.enter(front, false);
  memory.enable();
  showTitle();
  // A file given at start that can't be opened: the start page, and why.
  if (startFile.error) showMessage(problemText(startFile.error), asError);
  await transport.report("first-page", {
    ms: harness.firstPage,
    marks,
    transport: transport.name,
    renderer: renderer.info,
    columns: view.columns.size,
  });
  view.fetchMissing();
  view.onStatus();
  // Asks once whether to download what the host asks about at the start: nothing for now (#583).
  // Not during benchmarks and tests.
  if (!config.benchIpc && config.benchKeys === 0 && !config.keyboardTest) void offerAtStart(transport);
  if (config.benchIpc || config.benchKeys > 0) {
    // Benchmarks measure the steady state, after every column has arrived.
    while (view.allColumnsAt === 0) await new Promise((resolve) => setTimeout(resolve, 20));
    await transport.report("all-columns", { ms: view.allColumnsAt, columns: view.columns.size });
  }
  if (config.keyboardTest) startKeyboardTest(view, transport);
  if (config.benchIpc) await transport.report("ipc", await benchIpc(transport));
  if (config.benchKeys > 0) {
    const result = await benchKeys(view, transport, config.benchKeys);
    await transport.report("keys", result);
  }
}

start().catch((error: unknown) => {
  status.textContent = m.error({ message: String(error) });
  console.error(error);
});
