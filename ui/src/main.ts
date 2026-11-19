// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The spike S2 app: one score in the horizontal view, a cursor, fret entry, undo, zoom, light
// and dark theme, and latency measurements (ADR 0004).

import "./style.css";
import { createComponent } from "solid-js";
import { reconcile } from "solid-js/store";
import { render } from "solid-js/web";
import { type AppActions, createAppStore, type MeterFrame } from "./app/store";
import { m, setLanguage } from "./i18n";
import { resolve } from "./input";
import { nextFrame } from "./latency";
import { OpenButtons } from "./open";
import { CommandKind, decodeAtlas } from "./protocol";
import { DARK, LIGHT, Renderer } from "./renderer";
import { createInsertsController } from "./inserts";
import { applyUiSize, loadScoreSize, loadUiSize, SettingsButton } from "./settings";
import { inspectorPanel } from "./inspector/inspector";
import { mixerPanel } from "./mixer/mixer";
import { palettePanel } from "./palette/palette";
import { installShortcuts } from "./shell/commands";
import { createDock } from "./shell/dock";
import { popoutKeyHandlers, syncWindows } from "./shell/popout";
import { registerPanel, registerSection } from "./shell/registry";
import { ViewMenu } from "./shell/viewmenu";
import { dbText } from "./tracks";
import {
  connect,
  type MixChange,
  OpenFailure,
  type OpenProblem,
  type PlaybackStatus,
  type SongSource,
  sourceName,
} from "./transport";
import { ScoreView } from "./view";

setLanguage(navigator.language);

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
const playButton = document.getElementById("play") as HTMLButtonElement;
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

document.title = m.title();
status.textContent = m.loading();
undoButton.textContent = m.undo();
redoButton.textContent = m.redo();
zoomIn.title = m.zoomIn();
zoomOut.title = m.zoomOut();
themeButton.title = m.themeTooltip();
document.getElementById("hint")!.textContent = m.hint();
playButton.textContent = m.play();
playButton.title = m.playTooltip();
speedSelect.title = m.speed();
for (const percent of [25, 50, 75, 90, 100, 110, 125, 150]) {
  speedSelect.add(new Option(`${percent} %`, String(percent / 100), false, percent === 100));
}
document.getElementById("metronome-label")!.textContent = m.metronome();
document.getElementById("count-in-label")!.textContent = m.countIn();
loopButton.textContent = m.loop();
loopButton.title = m.loopTooltip();
pageViewButton.textContent = m.pageView();
pageViewButton.title = m.pageViewTooltip();
messageClose.textContent = "×";
messageClose.title = m.dismiss();
messageClose.setAttribute("aria-label", m.dismiss());
dropOverlay.textContent = m.dropHint();

const transport = connect();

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

function loadTheme(): "light" | "dark" {
  const stored = localStorage.getItem("theme");
  if (stored === "dark" || stored === "light") return stored;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

const actions: AppActions = {
  setMix: changeMix,
  showTracks: (shown) => view.showTracks(shown),
  selectTrack: (track) => app.set("selection", "track", track),
  togglePlay: () => togglePlay(),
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

registerPanel(palettePanel);
registerPanel(inspectorPanel);
registerPanel(mixerPanel);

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
render(() => createComponent(ViewMenu, { dock, app }), document.getElementById("view-controls")!);
installShortcuts(dock, app);

const renderer = new Renderer(canvas);
const view = new ScoreView(canvas, renderer, transport);
// The view the song was last shown in.
try {
  if (localStorage.getItem("view") === "page") view.mode = "page";
} catch {
  // Only a preference.
}
pageViewButton.setAttribute("aria-pressed", String(view.isPage));
// ---- Settings: interface size and the zoom a song opens with ------------------------------

let defaultZoom = loadScoreSize() / 100;
view.zoom = defaultZoom;
render(
  () =>
    createComponent(SettingsButton, {
      onUiSize: (percent: number) => {
        applyUiSize(percent);
        app.set("ui", "uiSize", percent);
        syncWindows(dock);
        view.resize();
      },
      onScoreSize: (percent: number) => {
        defaultZoom = percent / 100;
        app.set("ui", "scoreSize", percent);
        view.setZoom(defaultZoom);
      },
    }),
  document.getElementById("settings-controls")!,
);
const format = (value: number) => (Number.isFinite(value) ? value.toFixed(1) : "–");

// ---- Theme: follows the system until chosen, then remembered ---------------------------------

const media = window.matchMedia("(prefers-color-scheme: dark)");
function applyTheme(name: "light" | "dark"): void {
  renderer.theme = name === "dark" ? DARK : LIGHT;
  document.documentElement.dataset.theme = name;
  themeButton.textContent = name === "dark" ? m.themeLight() : m.themeDark();
  app.set("ui", "theme", name);
  syncWindows(dock);
  view.requestDraw();
}
applyTheme(loadTheme());
media.addEventListener("change", (e) => {
  if (!localStorage.getItem("theme")) applyTheme(e.matches ? "dark" : "light");
});
themeButton.addEventListener("click", () => {
  const next = renderer.theme.name === "dark" ? "light" : "dark";
  localStorage.setItem("theme", next);
  applyTheme(next);
});

// ---- Status ------------------------------------------------------------------------------

view.onStatus = () => {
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

function showPlayback(state: PlaybackStatus | null): void {
  playButton.textContent = playing ? m.pause() : m.play();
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
    await nextFrame();
  }
}

async function togglePlay(): Promise<void> {
  if (playing) {
    stopped();
    await transport.pause();
    return;
  }
  // Looping: from the loop's first bar. Else from the cursor's bar, the selection's first
  // bar, or the first bar in view.
  const loop = view.looping ? view.loopRange() : null;
  const bar = loop?.[0] ?? view.selection?.[0] ?? view.cursor?.column ?? view.visibleColumns()[0];
  try {
    await transport.play(bar, {
      speed: Number(speedSelect.value),
      metronome: metronomeBox.checked,
      countIn: countInBox.checked,
      loop: loop ?? undefined,
    });
  } catch (error) {
    status.textContent = m.playError({ message: String(error) });
    return;
  }
  playing = true;
  app.set("playback", { playing: true, speed: Number(speedSelect.value) });
  showPlayback(null);
  void follow();
}

playButton.addEventListener("click", () => {
  void togglePlay();
  canvas.focus();
});

/** Turns looping on or off. While playing, playback starts again with the new setting. */
async function toggleLoop(): Promise<void> {
  view.looping = !view.looping;
  // Looping without a selection loops the cursor's bar: show it.
  if (view.looping && !view.selection) {
    const range = view.loopRange();
    if (range) view.selection = range;
  }
  loopButton.setAttribute("aria-pressed", String(view.looping));
  view.requestDraw();
  if (playing) {
    stopped();
    await transport.pause();
    await togglePlay();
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
  return problem.kind === "unreadable"
    ? m.openUnreadable({ name: problem.name, detail: problem.detail })
    : m.openUnsupported({ name: problem.name, detail: problem.detail });
}

// ---- Songs: open dialog, recent files, drag and drop -------------------------------------

/** The song's title in the toolbar and the window title: its title, else the file name. */
function showTitle(fileName: string | null): void {
  const song = view.system?.title || fileName || "";
  titleElement.textContent = song;
  app.set("song", { title: view.system?.title ?? "", fileName });
  transport.setTitle(song ? m.windowTitle({ song }) : m.title());
}

let opening = false;

/** Opens a song in place of the current one: playback stops, cursor, selection, loop and
 * scroll position start afresh. On error the current song stays. */
async function openSong(source: SongSource): Promise<void> {
  if (opening || !harness.ready) return;
  opening = true;
  const name = sourceName(source);
  const before = status.textContent;
  status.textContent = m.opening({ name });
  try {
    await transport.open(source);
    // The engine has stopped playback.
    if (playing) stopped();
    hideMessage();
    loopButton.setAttribute("aria-pressed", "false");
    await view.reopen();
    void refreshMixer();
    void refreshInserts();
    showTitle(name);
    status.textContent = m.opened({ name });
  } catch (error) {
    status.textContent = before;
    showMessage(error instanceof OpenFailure ? problemText(error.problem) : m.error({ message: String(error) }));
  } finally {
    opening = false;
    canvas.focus();
  }
}

async function chooseSong(): Promise<void> {
  const source = await transport.chooseSong();
  if (source) await openSong(source);
}

const hasRecent = transport.name === "tauri";
render(
  () =>
    createComponent(OpenButtons, {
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

view.onSystem = (system) => app.set("song", "tracks", reconcile(system.tracks));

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

function loadMetronomeDb(): number {
  try {
    const value = Number(localStorage.getItem("metronomeVolume"));
    return Number.isFinite(value) && value >= -60 && value <= 6 ? value : 0;
  } catch {
    return 0;
  }
}

let metronomeDb = loadMetronomeDb();
function showMetronomeVolume(): void {
  metronomeVolume.value = String(metronomeDb);
  metronomeVolume.setAttribute("aria-valuetext", dbText(metronomeDb));
  metronomeVolume.title = `${m.metronomeVolume()}: ${dbText(metronomeDb)}`;
}
function setMetronomeDb(db: number): void {
  metronomeDb = db;
  try {
    localStorage.setItem("metronomeVolume", String(db));
  } catch {
    // Only a preference.
  }
  showMetronomeVolume();
  void transport.setMixer(null, { metronome: db }).catch(() => undefined);
}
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

/** The keys of the score and the song, for the main window and every pop-out window. */
function handleGlobalKey(event: KeyboardEvent): void {
  // `tagName`, not instanceof: the target may belong to a pop-out window (another realm).
  const tag = (event.target as Element | null)?.tagName;
  if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
  // Space and Enter on a focused button press that button, nothing else.
  if (tag === "BUTTON" && (event.key === " " || event.key === "Enter")) return;
  const action = resolve(event);
  if (!action) return;
  event.preventDefault();
  const time = event.timeStamp;
  switch (action.kind) {
    case "digit":
      void view.digit(action.digit, time);
      break;
    case "delete":
      void view.remove(time);
      break;
    case "undo":
      void view.history(CommandKind.Undo, time);
      break;
    case "redo":
      void view.history(CommandKind.Redo, time);
      break;
    case "move": {
      const from = view.cursor?.column;
      view.move(action.dx, action.dy, action.bar);
      if (action.extend && from !== undefined) view.extendSelection(from);
      else if (!view.looping) view.clearSelection();
      else view.dropAnchor();
      break;
    }
    case "loop":
      void toggleLoop();
      break;
    case "toggleView":
      void toggleView();
      break;
    case "clearSelection":
      view.clearSelection();
      break;
    case "zoom":
      view.setZoom(view.zoom * action.factor);
      break;
    case "zoomReset":
      view.setZoom(defaultZoom);
      break;
    case "play":
      void togglePlay();
      break;
    case "open":
      void chooseSong();
      break;
  }
}
window.addEventListener("keydown", handleGlobalKey);
popoutKeyHandlers.push(handleGlobalKey);

canvas.addEventListener("mousedown", (event) => {
  const rect = canvas.getBoundingClientRect();
  const from = view.cursor?.column;
  view.click(event.clientX - rect.left, event.clientY - rect.top);
  if (event.shiftKey && from !== undefined) view.extendSelection(from);
  else if (!view.looping) view.clearSelection();
  else view.dropAnchor();
  canvas.focus();
});
canvas.addEventListener(
  "wheel",
  (event) => {
    event.preventDefault();
    const pixels = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? canvas.clientWidth : 1;
    if (event.ctrlKey) {
      const rect = canvas.getBoundingClientRect();
      view.setZoom(view.zoom * Math.exp(-event.deltaY * pixels * 0.002), event.clientX - rect.left);
    } else if (event.shiftKey || view.isPage) {
      view.scrollBy(0, (event.deltaY * pixels) / view.scale);
    } else {
      view.scrollBy(((event.deltaX + event.deltaY) * pixels) / view.scale, 0);
    }
  },
  { passive: false },
);
undoButton.addEventListener("click", () => void view.history(CommandKind.Undo, performance.now()));
redoButton.addEventListener("click", () => void view.history(CommandKind.Redo, performance.now()));
zoomIn.addEventListener("click", () => view.setZoom(view.zoom * 1.25));
zoomOut.addEventListener("click", () => view.setZoom(view.zoom * 0.8));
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
    view.setCursor({ staff: target.beat.staff, column: target.column, beat: target.beat.id, string: target.note.string });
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
  view.setCursor({ staff: first.beat.staff, column: first.column, beat: first.beat.id, string: first.note.string });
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
  app,
  dock,
  registerSection,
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
  const opened = view.open().then(() => (marks.viewDrawn = performance.now()));
  const [atlas] = await Promise.all([atlasLoaded, opened]);
  renderer.setAtlas(atlas);
  view.drawNow();
  marks.drawn = performance.now();
  await nextFrame();
  harness.firstPage = performance.now();
  harness.ready = true;
  status.textContent = m.firstPage({ ms: harness.firstPage.toFixed(0) });
  const startFile = await transport.startFile();
  showTitle(startFile.name);
  if (startFile.error) showMessage(`${problemText(startFile.error)} ${m.demoInstead()}`);
  await transport.report("first-page", {
    ms: harness.firstPage,
    marks,
    transport: transport.name,
    renderer: renderer.info,
    columns: view.columns.size,
  });
  view.fetchMissing();
  view.onStatus();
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
