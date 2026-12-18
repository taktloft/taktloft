// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Playing, pausing, stopping and looping, the buttons for it, and following the playhead.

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
  speedSelect,
  status,
  stopButton,
} from "./elements";
import { showShortcutTexts as showTexts } from "./labels";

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
        : m.playingBar({ bar: state.bar + 1 });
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

  /** Starts playing at beat `beat` of master bar `bar` (null: the bar's start). */
  async function play(bar: number, beat: Id | null, keep = false): Promise<boolean> {
    const loop = view.looping ? view.loopSpan() : null;
    try {
      await transport.play(
        bar,
        {
          speed: Number(speedSelect.value),
          metronome: metronomeBox.checked,
          countIn: countInBox.checked,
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
    stopped();
    await transport.pause();
    if (place === "song") await toSongStart();
    else if (place) view.restorePlace(place.cursor, place.selection);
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
    canvas.focus();
  });

  /** Turns looping on or off. While playing, the music goes on where it is, now with or without
   * the loop (a loop that lies ahead is entered when the music gets there). */
  async function toggleLoop(): Promise<void> {
    view.looping = !view.looping;
    loopButton.setAttribute("aria-pressed", String(view.looping));
    view.requestDraw();
    if (playing) {
      // Where the music is, if the engine can't go on from there (it was counting in).
      const at = lastPosition;
      const start = at ? { bar: at.bar, beat: null } : playStart();
      await play(start.bar, start.beat, true);
    }
  }

  /** The speed was changed: while playing, the music goes on where it is at the new speed
   * (like turning the loop on or off). Still counting in, it starts again at the new speed. */
  async function changeSpeed(): Promise<void> {
    if (!playing) return;
    app.set("playback", "speed", Number(speedSelect.value));
    const at = lastPosition;
    const start = at ? { bar: at.bar, beat: null } : playStart();
    await play(start.bar, start.beat, true);
  }

  speedSelect.addEventListener("change", () => {
    void changeSpeed();
  });

  loopButton.setAttribute("aria-pressed", "false");
  loopButton.addEventListener("click", () => {
    void toggleLoop();
    canvas.focus();
  });

  return { isPlaying: () => playing, stopped, togglePlay, playFromCursor, playOrStop, stopPlay, toggleLoop };
}
