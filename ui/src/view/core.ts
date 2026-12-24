// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The state of the score view and the listeners that tell others about it.

import { LatencyLog } from "../latency";
import type { ColumnData, Id, Paper, System, SystemInfo, Timings, Update } from "../bridge/protocol";
import { GlyphBatch, QuadBatch, type Renderer } from "../renderer";
import type { GhostRestGlyphs, Transport } from "../bridge/transport";
import type { ViewMode } from "../bridge/viewmodes";
import type { Cursor, GhostDuration, Parked, RubberBand, SelectionState } from "./types";

export abstract class ViewCore {
  system: System | null = null;
  generation = 0;
  /** How the score is shown. All but the horizontal view (one long system) have systems below
   * each other and are called page views here. */
  mode: ViewMode = "horizontal";
  /** The pages of a view on paper, else null. */
  paper: Paper | null = null;
  /** The space between two systems of the continuous page view. */
  protected systemGap = 0;
  /** How large all the pages together are. */
  protected paperSize = { width: 0, height: 0 };
  /** Page views: the systems; empty in the horizontal view. */
  systems: SystemInfo[] = [];
  /** x of each column's left edge in its system, and the end (horizontal view: from the start). */
  offsets: Float32Array<ArrayBufferLike> = new Float32Array(1);
  readonly columns = new Map<number, ColumnData>();
  protected readonly pending = new Set<number>();
  /** An update dropped columns: the horizontal view's background load fetches them again. */
  protected droppedColumns = false;
  zoom = 1;
  x = -2;
  y = 0;
  cursor: Cursor | null = null;
  /** Where playback is (x in staff spaces from the system's start), or null when stopped. */
  playhead: number | null = null;
  /** The master bar playback is in (the page view finds the system from it). */
  playheadBar = 0;
  /** Whether the view scrolls with the playhead. A scroll by the user during playback that
   * takes the view away from the playhead turns it off (the "Follow playback" button, its key
   * and starting playback turn it on again). */
  following = true;
  /** The system the page view followed last (issue #331): when the music reaches another,
   * the camera moves on to it. */
  protected followedSystem: number | null = null;
  /** Called after each frame drawn (the scrollbars and the follow button show the camera). */
  protected readonly cameraListeners = new Set<() => void>();
  /** The system width (staff spaces) the page view was last cut for. */
  protected pageWidth = 0;
  protected relayoutTimer: ReturnType<typeof setTimeout> | undefined;
  /** What is selected, or null. */
  selection: SelectionState | null = null;
  /** Whether playback loops the selection (drawn in the loop colour). */
  looping = false;
  canUndo = false;
  canRedo = false;
  /** The document has changes no file has (the engine says so with every update). */
  dirty = false;
  /** The tracks shown (indices), null for all. */
  protected shown: number[] | null = null;
  /** The highest fret the keyboard accepts (the engine's `MAX_FRET`, from `editorInfo`). */
  maxFret = 30;
  lastTimings: Timings | null = null;
  readonly latency = new LatencyLog();
  /** Called after anything the toolbar shows has changed. */
  onStatus: () => void = () => {};
  /** Called with each update after it was applied (edits, undo, inspector and grid writes). */
  protected readonly updateListeners = new Set<(update: Update) => void>();
  /** Called when the cursor or the selection moved or changed. */
  private readonly targetListeners = new Set<() => void>();
  /** Called when a command did nothing, or not everything (code of the engine's `Problem`). */
  onProblem: (code: number, detail: string) => void = () => {};
  /** Called when a new view starts (another song, other tracks, a change of structure). */
  onSystem: (system: System) => void = () => {};
  /** The song information changed (an update with `FLAG_TITLE`): `system.title` is new. */
  onTitle: () => void = () => {};
  /** When the last column arrived (performance.now()), 0 until then. */
  allColumnsAt = 0;
  protected edits: Promise<void> = Promise.resolve();
  protected lastDigit: { time: number; value: number; beat: Id | null; string: number; selection: string | null } | null = null;
  /** The fret typed last: a double click on a string adds this one. */
  lastFret = 0;
  /** The rubber band being dragged, in CSS pixels of the canvas. */
  band: RubberBand | null = null;
  /** Where a note being dragged would land (CSS pixels of the canvas). */
  ghost: { x: number; y: number } | null = null;
  protected drawScheduled = false;
  /**
   * The horizontal camera was last placed to keep the cursor in view (not by the user, the
   * playhead or a restored position). The engine's offsets are estimates for columns not laid
   * out yet, so they change when the columns arrive; while this is set, the camera is placed
   * again then (`followOffsets`, issue #502).
   */
  protected cursorFollowed = false;
  protected readonly background = new QuadBatch();
  protected readonly overlay = new QuadBatch();
  protected readonly overlayGlyphs = new GlyphBatch();
  /** How the ghost rest is drawn (from the engine's editor info), and the note value it has
   * at the cursor's end slot now (from the inspection; null: none drawn). Issue #333. */
  ghostGlyphs: GhostRestGlyphs | null = null;
  protected ghostRest: GhostDuration | null = null;
  protected backgroundFetch = false;
  /** The songs in the back whose views are kept, by song ID; the one left last at the end. */
  protected readonly parked = new Map<string, Parked>();
  /** Counts the songs brought to the front: an answer to a request made before is dropped. */
  protected epoch = 0;

  constructor(
    readonly canvas: HTMLCanvasElement,
    readonly renderer: Renderer,
    readonly transport: Transport,
  ) {}

  /** Called after every zoom change (the toolbar shows the zoom). */
  onZoom: () => void = () => undefined;
  /** The view got another size, with pages in it: fitted ones are fitted again. */
  onPagesResized: () => void = () => undefined;
  /** The pages changed (or there are none any more). */
  onPaper: () => void = () => undefined;

  // The parts above this one call these; the layers further up implement them (each layer
  // of the view extends the one below it, so a call upward is declared here).
  abstract requestDraw(): void;
  abstract drawNow(): void;
  abstract fetchMissing(): void;

  /** Calls `listener` after every applied update. Returns the function that stops it. */
  onUpdate(listener: (update: Update) => void): () => void {
    this.updateListeners.add(listener);
    return () => this.updateListeners.delete(listener);
  }

  /** Calls `listener` when the cursor or the selection moved. Returns the function that stops it. */
  onTarget(listener: () => void): () => void {
    this.targetListeners.add(listener);
    return () => this.targetListeners.delete(listener);
  }

  protected notifyTarget(): void {
    for (const listener of this.targetListeners) listener();
  }

  /** Calls `listener` after every frame drawn: the camera may have moved. */
  onCamera(listener: () => void): () => void {
    this.cameraListeners.add(listener);
    return () => this.cameraListeners.delete(listener);
  }
}
