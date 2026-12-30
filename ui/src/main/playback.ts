// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Playing, pausing, stopping and looping, the buttons for it, and following the playhead.

import { reconcile } from "solid-js/store";
import { setMusicPlaying, tellOutputProblem } from "../app/audiooutput";
import { lastCountIn, onSetting, setSetting, settingValue } from "../app/settings";
import type { AppStore } from "../app/store";
import type { Id } from "../bridge/protocol";
import type { PlaybackStatus, Transport } from "../bridge/transport";
import { m } from "../i18n";
import { setIconButton } from "../icon";
import { nextFrameOfAnyWindow } from "../shell/popout";
import { onShortcutsChanged } from "../shortcuts";
import type { Cursor, ScoreView, SelectionState } from "../view";
import {
  backButton,
  canvas,
  countInBox,
  loopButton,
  metronomeBox,
  playbackStatus,
  playButton,
  status,
  stopButton,
} from "./elements";
import { showShortcutTexts as showTexts } from "./labels";
import { barNumber } from "../barnumbers";
import { createLatest } from "./latest";
import { installPractice } from "./practice";

/** A slider that moves changes the speed of the music at most this often, in ms. */
const CHANGE_MS = 120;

export function installPlayback(transport: Transport, view: ScoreView, app: AppStore) {
  let playing = false;
  const showShortcutTexts = () => showTexts(playing);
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
        : m.playingBar({ bar: barNumber(state.bar) });
  }

  let meterReset: ReturnType<typeof setTimeout> | undefined;

  /** The meters fall to silence (they animate themselves), then the column goes away. */
  function settleMeters(): void {
    clearTimeout(meterReset);
    const tracks = app.state.mixer.tracks.map((): [number, number] => [0, 0]);
    if (app.state.meters) app.set("meters", { tracks,rms:[],bus_rms:[],master_rms:[0,0],drums:[], buses: [], master: [0, 0] });
    meterReset = setTimeout(() => {
      if (!playing) app.set("meters", null);
    }, 2500);
  }

  function stopped(): void {
    playing = false;
    setMusicPlaying(false);
    app.set("playback", { playing: false, status: { state: "stopped" } });
    settleMeters();
    view.playhead = null;
    showPlayback(null);
    view.requestDraw();
  }

  /** Follows playback once per frame until it stops. */
  async function follow(): Promise<void> {
    while (playing) {
      const state = await transport.playback().catch((error: unknown) => {
        // The output is gone and there is no other.
        status.textContent = m.playError({ message: String(error) });
        return { state: "stopped" } as const;
      });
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
      // Not merged: the trainer's step goes when the trainer is off.
      app.set("playback", "status", reconcile(state));
      if (state.state === "playing") tellOutputProblem(state.output);
      // The engine reports the peak levels since the last poll while playing (an older one
      // doesn't: then there are no meters).
      const meters = state.meters;
      if (meters) {
        clearTimeout(meterReset);
        app.set("meters",{buses:[],rms:[],bus_rms:[],master_rms:[0,0],drums:[],...meters});
      }
      showPlayback(state);
      // Not the main window's frame: minimised or covered, it gets none, and the meters in a
      // pop-out window would stand still (issue #248).
      await nextFrameOfAnyWindow();
    }
  }

  /** Where Space plays from: the selection's first beat, else the cursor's beat, else the first
   * bar in view. A selection is the cursor on all of its beats at once (a click or a move
   * takes it away), so the cursor is never outside a selection or its loop. */
  function playStart(): { bar: number; beat: Id | null } {
    const selected = view.selectionStart();
    if (selected) return { bar: selected.column, beat: selected.beat };
    const cursor = view.cursor;
    return cursor ? { bar: cursor.column, beat: cursor.beat } : { bar: view.visibleColumns()[0], beat: null };
  }

  /** The start under way: the player has it, its answer isn't here yet. The music may sound. */
  let starting: Promise<boolean> | null = null;
  /** How often playing was started: an answer that comes late may be about music before it. */
  let starts = 0;

  /** Starts playing at beat `beat` of master bar `bar` (null: the bar's start). */
  async function play(bar: number, beat: Id | null, keep = false): Promise<boolean> {
    const start = startPlaying(bar, beat, keep);
    starting = start;
    try {
      return await start;
    } finally {
      if (starting === start) starting = null;
    }
  }

  async function startPlaying(bar: number, beat: Id | null, keep: boolean): Promise<boolean> {
    const loop = view.looping ? view.loopSpan() : null;
    starts++;
    try {
      await transport.play(
        bar,
        {
          ...practice.playSettings(keep),
          loop: loop ?? undefined,
          keep,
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
      setMusicPlaying(true);
      app.set("playback", "playing", true);
      showPlayback(null);
      void follow();
    }
    return true;
  }

  /** The speed, the trainer, the metronome or the count-in changed: music that plays goes on
   * with it. */
  async function change(): Promise<void> {
    await starting;
    if (!playing) return;
    const at = lastPosition;
    const start = at ? { bar: at.bar, beat: null } : playStart();
    const loop = view.looping ? view.loopSpan() : null;
    const before = starts;
    try {
      await transport.play(start.bar, { ...practice.playSettings(true), loop: loop ?? undefined, keep: true }, start.beat);
    } catch (error) {
      status.textContent = m.playError({ message: String(error) });
    }
    // Stopped meanwhile: it stays so, unless it was started again since.
    if (!playing && starts === before) await transport.pause();
  }
  const changeSoon = createLatest(change, CHANGE_MS);
  const practice = installPractice(transport, app, () => {
    if (playing || starting) changeSoon();
  });

  metronomeBox.checked = settingValue<boolean>("metronome");
  onSetting<boolean>("metronome", (on) => (metronomeBox.checked = on));
  metronomeBox.addEventListener("change", () => setSetting("metronome", metronomeBox.checked));
  countInBox.checked = settingValue<number>("countIn") > 0;
  onSetting<number>("countIn", (bars) => (countInBox.checked = bars > 0));
  countInBox.addEventListener("change", () => setSetting("countIn", countInBox.checked ? lastCountIn() : 0));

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

  /** Whether a selection stays when the cursor goes to master bar `bar` without a click: only
   * the loop's, and only if the cursor is in it (the cursor is never outside the selection). */
  function keepsSelection(bar: number): boolean {
    const loop = view.looping && view.selection ? view.loopSpan() : null;
    return !!loop && bar >= loop.from.bar && bar <= loop.to.bar;
  }

  /** Pause: the music stops, and the cursor goes to the beat that was playing (in its staff and
   * voice), so the next Space goes on from there. The selection goes (but not a loop's). */
  async function pausePlay(): Promise<void> {
    const at = lastPosition;
    practice.paused();
    stopped();
    await transport.pause();
    if (!at) return;
    const model = view.system?.modelStaves[view.cursor?.staff ?? 0];
    const beat = model ? await transport.beatAt(at.bar, at.offset, model.id, view.cursor?.voice ?? 0).catch(() => null) : null;
    await view.ensureColumn(at.bar);
    if (!keepsSelection(at.bar)) view.clearSelection();
    view.placeCursor(at.bar, beat);
  }

  /** Stop: the music stops, and the cursor (and selection) go back to where the play started. */
  async function stopPlay(): Promise<void> {
    const place = startPlace;
    practice.startOver();
    stopped();
    // Before the player answers: what is selected right after Stop stays selected.
    if (place !== "song" && place) view.restorePlace(place.cursor, place.selection);
    await transport.pause();
    if (place === "song") await toSongStart();
  }

  /** The cursor to the first beat of the song (in its staff and voice); the selection goes,
   * unless it is the loop. */
  async function toSongStart(): Promise<void> {
    await view.ensureColumn(0);
    if (!keepsSelection(0)) view.clearSelection();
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
    // Paused: the trainer starts over too.
    else practice.startOver();
    canvas.focus();
  });

  /** Turns looping on or off. While playing, the music goes on where it is, now with or without
   * the loop (a loop that lies ahead is entered when the music gets there). */
  async function toggleLoop(): Promise<void> {
    view.looping = !view.looping;
    loopButton.setAttribute("aria-pressed", String(view.looping));
    app.set("playback", "looping", view.looping);
    view.requestDraw();
    if (playing) {
      // Where the music is, if the engine can't go on from there (it was counting in).
      const at = lastPosition;
      const start = at ? { bar: at.bar, beat: null } : playStart();
      await play(start.bar, start.beat, true);
    }
  }

  loopButton.setAttribute("aria-pressed", "false");
  loopButton.addEventListener("click", () => {
    void toggleLoop();
    canvas.focus();
  });

  return { practice, isPlaying: () => playing, isStarting: () => starting !== null, stopped, togglePlay, playFromCursor, playOrStop, stopPlay, toggleLoop };
}
