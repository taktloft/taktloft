// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The edges of a selection: a handle at its start and at its end, which a drag moves (#196).

import { type Beat, sameId } from "../bridge/protocol";
import { ROLE_CURSOR_EDGE } from "../renderer";
import type { Pos, SelectionState } from "./types";
import { PAGE_MARGIN } from "./constants";
import { ViewSelection } from "./selection";

/** Which end of a selection: the earlier one or the later one. */
export type SelectionEdge = "start" | "end";

/** The pointer grabs an edge within this many CSS pixels of it. */
const GRAB_PIXELS = 5;

/** Where a selection's edge is drawn, in the world (staff spaces). */
interface EdgePlace {
  x: number;
  top: number;
  bottom: number;
}

const samePos = (a: Pos, b: Pos): boolean =>
  a.column === b.column && sameId(a.bar, b.bar) && (a.beat === null || b.beat === null ? a.beat === b.beat : sameId(a.beat, b.beat));

export abstract class ViewSelectionEdges extends ViewSelection {
  /** The selection, if it has edges to drag: beats or bars (not single notes), and not while
   * looping (the loop is the selection). */
  private edgeSelection(): SelectionState | null {
    const s = this.selection;
    return s && !s.notes && !this.looping && this.system ? s : null;
  }

  /** The two edges as drawn now; an edge outside the systems in view (page view) is null. */
  private edgePlaces(): Record<SelectionEdge, EdgePlace | null> | null {
    const s = this.edgeSelection();
    const extent = s && this.stavesExtent(s.staves);
    if (!s || !extent || this.offsets[Math.min(s.anchor.column, s.focus.column)] === undefined) return null;
    const segments = this.selectionSegments(s);
    if (segments.length === 0) return null;
    const [a, b] = this.selectionOrder(s);
    const first = segments[0];
    const last = segments[segments.length - 1];
    const place = (x: number, system: number): EdgePlace => {
      const y = this.isPage ? this.systemTop(system) : 0;
      return { x, top: y + extent[0], bottom: y + extent[1] };
    };
    return {
      start: !this.isPage || first.system === this.systemOf(a.column) ? place(first.x0, first.system) : null,
      end: !this.isPage || last.system === this.systemOf(b.column) ? place(last.x1, last.system) : null,
    };
  }

  /** Draws a handle on each edge of the selection: a line the height of its staves and a
   * grip in the middle. */
  protected drawEdgeHandles(): void {
    const places = this.edgePlaces();
    if (!places) return;
    for (const place of [places.start, places.end]) {
      if (!place) continue;
      this.overlay.push(place.x, place.top, place.x, place.bottom, 0.25, ROLE_CURSOR_EDGE);
      const middle = (place.top + place.bottom) / 2;
      const half = Math.min(2, (place.bottom - place.top) / 2);
      this.overlay.push(place.x, middle - half, place.x, middle + half, 0.8, ROLE_CURSOR_EDGE);
    }
  }

  /** The edge of the selection under a point of the canvas (CSS pixels), or null. */
  edgeAt(cssX: number, cssY: number): SelectionEdge | null {
    const places = this.edgePlaces();
    if (!places) return null;
    const x = this.x + cssX / this.scale;
    const y = this.y + cssY / this.scale;
    let found: SelectionEdge | null = null;
    let nearest = GRAB_PIXELS / this.scale;
    for (const edge of ["start", "end"] as const) {
      const place = places[edge];
      if (!place || y < place.top - 1 || y > place.bottom + 1) continue;
      const distance = Math.abs(x - place.x);
      if (distance <= nearest) {
        found = edge;
        nearest = distance;
      }
    }
    return found;
  }

  /** The end of the selection that stays where it is while `edge` is dragged. Hand it to
   * `dragEdge`. */
  edgeFixedEnd(edge: SelectionEdge): Pos | null {
    const s = this.edgeSelection();
    if (!s) return null;
    const [a, b] = this.selectionOrder(s);
    return edge === "start" ? b : a;
  }

  /** Moves the dragged edge to the pointer (CSS pixels): the bar (of a selection of whole
   * bars) or the beat nearest to it becomes the edge's. Past the fixed end, the edges swap. */
  dragEdge(fixed: Pos, cssX: number, cssY: number): void {
    const s = this.edgeSelection();
    const target = s && this.edgeTarget(s, cssX, cssY);
    if (!s || !target || (samePos(s.anchor, fixed) && samePos(s.focus, target))) return;
    this.selection = { ...s, anchor: fixed, focus: target };
    this.notifyTarget();
    this.requestDraw();
  }

  /** The place of the selection's kind (a bar, or a beat on its staves) nearest to a point of
   * the canvas; null where there is none or the bar isn't loaded. */
  private edgeTarget(s: SelectionState, cssX: number, cssY: number): Pos | null {
    const system = this.system;
    if (!system || this.offsets.length < 2) return null;
    let x = this.x + cssX / this.scale;
    let column: number;
    if (this.isPage) {
      const y = this.y + cssY / this.scale;
      const k = Math.max(0, Math.min(this.systems.length - 1, Math.floor((y - PAGE_MARGIN) / this.pitch)));
      const info = this.systems[k];
      x -= PAGE_MARGIN;
      column = info.first;
      while (column + 1 < info.end && this.offsets[column + 1] <= x) column++;
    } else {
      column = Math.min(this.offsets.length - 2, this.columnAt(x));
    }
    const data = this.columns.get(column);
    if (!data) return null;
    if (s.wholeBars) return { column, bar: system.masterBars[column], beat: null };
    const local = x - this.offsets[column];
    let best: Beat | null = null;
    for (const beat of data.beats) {
      if (beat.staff < s.staves[0] || beat.staff > s.staves[1]) continue;
      if (!best || Math.abs(beat.x - local) < Math.abs(best.x - local) - 0.01) best = beat;
    }
    return best ? { column, bar: data.bars[best.bar].id, beat: best.id } : null;
  }
}
