// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The app's shared state, one Solid store (M2 UI shell): what the song is, the mixer, what is
// selected, what plays. The panels (mixer, inspector, palette, track list) read
// `app.state.*` and change things only through `app.actions` or `app.inserts`; `main.ts` owns
// the store and fills it from the engine. The editor core fills `selection` and `inspector`.

import type { Recorder } from "../mixsteps";
import { createSoloState } from "./solo";
import { createStore, type SetStoreFunction } from "solid-js/store";
import type { InsertsController } from "../inserts";
import type { ThemeName } from "../theme";
import type { ViewMode } from "../bridge/viewmodes";
import type { TrackInfo } from "../bridge/protocol";
import type { MeterFrame, MixChange, MixState, PlaybackStatus, Transport } from "../bridge/transport";
import type { ShowMessage } from "../messagestackview";

export interface SongState {
  title: string;
  fileName: string | null;
  tracks: TrackInfo[];
  colors?:string[];
}
export interface PlaybackState {
  playing: boolean;
  status: PlaybackStatus;
  looping: boolean;
}
export interface SelectionState {
  /** The cursor's track, which every track setting follows. Written only where it follows the
   *  cursor (main/cursor.ts); `actions.selectTrack` changes it by moving the cursor (#913). */
  track: number | null;
  /** The editor core fills these. */
  cursor: { staff: number; column: number; beat: number; string: number } | null;
  bars: [number, number] | null;
}
export interface AppState {
  song: SongState;
  mixer: MixState;
  /** null: no meter feed (the engine reports none, or nothing plays). */
  meters: MeterFrame | null;
  requestedDrum?:{track:number;key:number;label:string};
  playback: PlaybackState;
  selection: SelectionState;
  /** The editor core's JSON inspector data for the selection. Opaque to the shell. */
  inspector: Record<string, unknown> | null;
  ui: {
    theme: ThemeName;
    uiSize: number;
    scoreSize: number;
    /** How the score is shown (main/viewcontrols.tsx). */
    viewMode: ViewMode;
    /** On pages: how high a staff is drawn, in mm (less than the stylesheet's staff height if
     *  the tracks don't fit on a page); null in the other views. */
    staffMm: number | null;
  };
}
export interface AppActions {
  /** Clamps, updates the store and sends the change to the engine. Track null: the master. */
  setMix(track: number | null, change: MixChange): void;
  /** Runs a change of the mixer that undo can take back (`Recorder.run`). */
  recorded: Recorder["run"];
  /** A step that was made in a plugin's own window. */
  noted: Recorder["noted"];
  showTracks(shown: number[] | null): Promise<void>;
  /** Selects a track by putting the cursor on it: the selected track is always the cursor's. */
  selectTrack(track: number): void;
  togglePlay(): Promise<void>;
  /** The user put the cursor somewhere with a click (a note in the score, a bar in the track
   * overview): while playing, the music goes on from there, and Stop comes back there. */
  playFromCursor(): Promise<void>;
  /** Shows the score in another view and remembers it for the song. */
  setViewMode(mode: ViewMode): void;
  /** Moves the focus to the score (from a panel, also from a pop-out window). */
  focusScore(): void;
  showAutomation(): void;
  showMessage: ShowMessage;
  /** For the editor core. */
  setSelection(selection: Partial<Omit<SelectionState, "track">>): void;
  /** For the editor core. */
  setInspector(data: Record<string, unknown> | null): void;
}
export interface AppStore {
  state: AppState;
  /** For main.ts and the shell only; panels use the actions. */
  set: SetStoreFunction<AppState>;
  actions: AppActions;
  inserts: InsertsController;
  solo: ReturnType<typeof createSoloState>;
  soloOnly(id: number): Promise<void>;
  transport: Transport;
}

let current: AppStore | null = null;

export function createAppStore(
  transport: Transport,
  actions: AppActions,
  inserts: InsertsController,
  ui: AppState["ui"],
): AppStore {
  const [state, set] = createStore<AppState>({
    song: { title: "", fileName: null, tracks: [] },
    mixer: { master: 0, metronome: 0, tracks: [] },
    meters: null,
    playback: {
      playing: false,
      status: { state: "stopped" },
      looping: false,
    },
    selection: { track: null, cursor: null, bars: null },
    inspector: null,
    ui,
  });
  const solo = createSoloState(() => state.mixer, inserts);
  const soloOnly = (id: number) => inserts.soloOnly(id, () => {
    state.mixer.tracks.forEach((track, i) => {
      if (track.solo !== (i === id)) set("mixer", "tracks", i, "solo", i === id);
    });
  });
  current = { state, set, actions, inserts, transport, solo, soloOnly };
  return current;
}

/** The store of this window (a module singleton, set by `createAppStore`). */
export function app(): AppStore {
  if (!current) throw new Error("the app store is not created yet");
  return current;
}
