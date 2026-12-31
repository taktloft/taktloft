// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Songs in the back: opening, parking and restoring a song's view, and which tracks are shown.

import {
  decodeUpdate,
  FLAG_RESET,
  GLYPH_BYTES,
  idText,
  parseIdText,
  QUAD_BYTES,
  sameId,
} from "../bridge/protocol";
import { type SongPlace, VIEW_FORMAT, type ViewState } from "../bridge/transport";
import type { Parked } from "./types";
import { ViewLoading } from "./loading";

/**
 * How much the songs in the back may keep on the GPU (bytes of glyphs and quads), so that
 * switching back to one shows it at once instead of laying it out and sending it again.
 * The song left longest ago goes first. The largest test song (the "monster", ADR 0004) has
 * 36 MB.
 */
const PARKED_BYTES = 96 * 1024 * 1024;

export abstract class ViewTabs extends ViewLoading {
  /** The height every track needs beside the score for its name and controls, in CSS px (0:
   * none; the track headers set it, #571), and what the engine was last asked for, in staff
   * spaces. */
  protected trackRoom = 0;
  protected sentRoom = 0;
  /** The scroll place `restoreView` brought back, where it put the view (inside the layout of
   * that moment) and the width it was for. */
  private restored: { x: number; y: number; at: [number, number]; width: number } | null = null;

  /** The room every track is asked to have, in staff spaces: `trackRoom` at the current zoom,
   * with two spaces to spare (the headers' bands lie halfway between the tracks' lines, not
   * where the engine starts a track). Remembered as sent. */
  protected room(): number {
    this.sentRoom = this.wantedRoom();
    return this.sentRoom;
  }

  /** On paper the tracks have no controls beside them. */
  protected wantedRoom(): number {
    return this.trackRoom > 0 && this.kind !== "paper" ? Math.ceil(this.trackRoom / this.scale) + 2 : 0;
  }

  /** The first page: the system and the columns that fill the screen. */
  async open(): Promise<void> {
    const update = decodeUpdate(await this.transport.view(this.requestWidth(), this.kind, this.room()));
    this.pageWidth = this.requestWidth();
    this.apply(update);
    this.toStart();
    this.drawNow();
  }

  /** The start of the song: the page view has no margin to the left. */
  private toStart(): void {
    if (!this.isPage) return;
    this.x = 0;
    this.clampScroll();
  }

  /** The width the engine is asked for: the horizontal view fills the screen with a margin,
   * the page view cuts systems of the screen's width (on paper the paper's counts). */
  protected requestWidth(): number {
    return this.isPage ? this.systemWidth() : this.widthInStaffSpaces + 8;
  }

  /**
   * Another song came to the front (`to`; `from` went to the back, null if it is gone):
   * forgets cursor, selection, loop and scroll position, then shows the new song's first
   * page. The zoom stays. The view of `from` is kept (its columns stay on the GPU), and if
   * the view of `to` was kept and is still current, it comes back without being laid out
   * and sent again.
   */
  async reopen(from: string | null, to: string): Promise<void> {
    const kept = this.parked.get(to);
    this.parked.delete(to);
    const leavingRoom = this.sentRoom;
    // A kept view asks for the room its layout has: the room at this zoom may differ without
    // changing a track's height, and another one would make the engine lay the song out
    // again (#641). If the height does change, the relayout below starts a new view.
    let room: number;
    if (kept) {
      room = kept.room;
      this.sentRoom = room;
    } else room = this.room();
    // Until the answer is here, the song that leaves stays on the screen.
    let answer: Awaited<ReturnType<typeof this.transport.view>>;
    try {
      answer = await this.transport.view(this.requestWidth(), this.kind, room, kept?.generation);
    } catch (error) {
      // Nothing changed on the screen: the view that was asked for stays kept, and the room
      // the shown layout has stays the one the relayout check compares with.
      this.sentRoom = leavingRoom;
      if (kept) this.parked.set(to, kept);
      throw error;
    }
    if (from !== null && from !== to) this.park(from, leavingRoom);
    this.epoch++;
    this.pending.clear();
    this.backgroundFetch = false;
    this.cursor = null;
    this.selection = null;
    this.looping = false;
    this.playhead = null;
    this.lastDigit = null;
    this.dirty = false;
    this.shown = null;
    this.x = -2;
    this.y = 0;
    this.restored = null;
    this.cursorFollowed = false;
    const update = decodeUpdate(answer);
    this.pageWidth = this.requestWidth();
    if (kept && !(update.flags & FLAG_RESET) && update.generation === kept.generation) this.unpark(kept);
    else if (kept) this.renderer.freeColumns(kept.buffers);
    this.apply(update);
    this.toStart();
    this.drawNow();
    this.fetchMissing();
    if (kept) this.scheduleRelayout();
  }

  /** Starts a new view if the width or the tracks' room no longer fit the layout (after a
   * short delay). */
  protected abstract scheduleRelayout(): void;

  /** Keeps what is shown now as the view of song `id`, which goes to the back; its layout
   * has `room` per track. */
  private park(id: string, room: number): void {
    const system = this.system;
    if (!system) return;
    let bytes = 0;
    for (const column of this.columns.values()) bytes += column.glyphCount * GLYPH_BYTES + column.quadCount * QUAD_BYTES;
    this.parked.set(id, {
      system,
      generation: this.generation,
      room,
      mode: this.mode,
      systems: this.systems,
      paper: this.paper,
      systemGap: this.systemGap,
      offsets: this.offsets,
      columns: new Map(this.columns),
      buffers: this.renderer.takeColumns(),
      pageWidth: this.pageWidth,
      shown: this.shown,
      allColumnsAt: this.allColumnsAt,
      bytes,
    });
    this.columns.clear();
    this.system = null;
    // The songs left longest ago give their columns up first.
    let total = 0;
    for (const p of this.parked.values()) total += p.bytes;
    for (const [other, p] of this.parked) {
      if (total <= PARKED_BYTES) break;
      this.renderer.freeColumns(p.buffers);
      this.parked.delete(other);
      total -= p.bytes;
    }
  }

  /** Brings back the kept view of the song now in front (the engine said it is current). */
  private unpark(kept: Parked): void {
    this.system = kept.system;
    this.generation = kept.generation;
    this.systems = kept.systems;
    this.paper = kept.paper;
    this.systemGap = kept.systemGap;
    this.offsets = kept.offsets;
    this.columns.clear();
    for (const [index, column] of kept.columns) this.columns.set(index, column);
    this.renderer.restoreColumns(kept.buffers);
    this.pageWidth = kept.pageWidth;
    this.shown = kept.shown;
    this.allColumnsAt = kept.allColumnsAt;
    this.onSystem(kept.system);
    this.notifyTarget();
  }

  /** Lets go of the kept views of songs that are no longer open. */
  forgetClosed(open: readonly string[]): void {
    for (const [id, p] of this.parked) {
      if (open.includes(id)) continue;
      this.renderer.freeColumns(p.buffers);
      this.parked.delete(id);
    }
  }

  /**
   * Shows only `tracks` (all with null). The cursor stays on its beat if its track is still
   * shown, else it moves to the first shown staff in the same bar.
   */
  async showTracks(tracks: number[] | null): Promise<void> {
    this.shown = tracks;
    const cursor = this.cursor;
    const staffId = cursor && this.system ? this.system.modelStaves[cursor.staff]?.id : undefined;
    this.cursor = null;
    const update = decodeUpdate(await this.transport.showTracks(tracks, this.requestWidth(), this.kind, this.room()));
    this.pageWidth = this.requestWidth();
    this.apply(update);
    if (cursor && this.system) {
      const staff = staffId ? this.system.modelStaves.findIndex((s) => sameId(s.id, staffId)) : -1;
      this.cursor = staff >= 0 ? { ...cursor, staff } : null;
      if (!this.cursor) {
        const column = this.columns.get(cursor.column);
        const beat = column?.beats.find((b) => b.voice === 0);
        if (column && beat) this.cursor = this.cursorOn(column, beat, 0);
      }
    }
    // The selection's staves are model staves: they keep their meaning.
    this.notifyTarget();
    // The system may be shorter now.
    this.scrollBy(0, 0);
    this.drawNow();
    this.fetchMissing();
  }

  /** What the next session needs to bring this view back: mode, zoom, scroll position, the
   * cursor and the shown tracks. */
  viewState(): ViewState {
    const c = this.cursor;
    const staff = c && this.system?.modelStaves[c.staff];
    return {
      format: VIEW_FORMAT,
      mode: this.mode,
      zoom: this.zoom,
      x: Math.round(this.x * 100) / 100,
      y: Math.round(this.y * 100) / 100,
      cursor:
        c && staff
          ? { staff: idText(staff.id), bar: idText(c.bar), beat: c.beat && idText(c.beat), voice: c.voice, string: c.string }
          : null,
      tracks: this.shown,
    };
  }

  /** Brings back what `viewState` saved, after the song's first page is here (the mode and
   * the zoom are set before it: they decide what the first page is). */
  async restoreView(state: SongPlace): Promise<void> {
    if (state.tracks && state.tracks.length > 0 && state.tracks.length !== this.system?.tracks.length) {
      // The engine keeps the tracks a song shows while it is in the back: a new view only if
      // they differ.
      const shown = (this.system?.tracks ?? []).flatMap((track, index) => (track.shown ? [index] : []));
      if (shown.join() === [...state.tracks].sort((a, b) => a - b).join()) this.shown = state.tracks;
      else await this.showTracks(state.tracks);
    }
    this.x = state.x;
    this.y = state.y;
    this.cursorFollowed = false;
    const system = this.system;
    const wanted = state.cursor;
    if (system && wanted) {
      const staffId = parseIdText(wanted.staff);
      const bar = parseIdText(wanted.bar);
      const beat = wanted.beat === null ? null : parseIdText(wanted.beat);
      const staff = staffId ? system.modelStaves.findIndex((s) => sameId(s.id, staffId)) : -1;
      const column = bar ? system.masterBars.findIndex((b) => sameId(b, bar)) : -1;
      if (staff >= 0 && column >= 0 && bar && (wanted.beat === null || beat)) {
        this.cursor = { staff, column, bar, voice: wanted.voice, beat, string: wanted.string };
        this.notifyTarget();
      }
    }
    this.clampScroll();
    this.restored = { x: state.x, y: state.y, at: [this.x, this.y], width: this.requestWidth() };
    this.requestDraw();
    this.fetchMissing();
  }

  /** The place `restoreView` brought back, for a layout of `width`: null once the view has
   * moved, or for another width, where it would be another place. */
  protected restoredPlace(width: number): [number, number] | null {
    const place = this.restored;
    if (!place || this.x !== place.at[0] || this.y !== place.at[1] || Math.abs(width - place.width) >= 0.5) return null;
    return [place.x, place.y];
  }

  /** Puts the view at the place brought back, now that there is another layout. */
  protected restorePlaceAgain([x, y]: [number, number]): void {
    [this.x, this.y] = [x, y];
    this.clampScroll();
    if (this.restored) this.restored.at = [this.x, this.y];
  }
}
