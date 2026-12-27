// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Drawing a frame: the score, the cursor, the ghost rest and the gestures.

import { type ModelStaff, PAGE, START } from "../bridge/protocol";
import {
  ROLE_CURSOR,
  ROLE_CURSOR_EDGE,
  ROLE_DESK,
  ROLE_GHOST,
  ROLE_PAPER,
  ROLE_PAPER_EDGE,
  ROLE_SELECTION,
  ROLE_STAFF_LINE,
  type Writing,
} from "../renderer";
import type { GhostDuration } from "./types";
import { ViewRelayout } from "./relayout";
import { bandAbove } from "./systems";

const STAFF_LINE = 0.13;

export abstract class ViewDraw extends ViewRelayout {
  requestDraw(): void {
    if (this.drawScheduled) return;
    this.drawScheduled = true;
    requestAnimationFrame(() => {
      this.drawScheduled = false;
      this.drawNow();
    });
  }

  drawNow(): void {
    const system = this.system;
    if (!system) return;
    const [first, last] = this.visibleColumns();
    const right = this.x + this.widthInStaffSpaces;
    const end = this.offsets[this.offsets.length - 1];

    this.background.clear();
    const columns: [number, number, number][] = [];
    let missing = false;
    if (this.isPage) {
      this.drawPaper(columns);
      const [firstSystem, lastSystem] = this.visibleSystems();
      if (!this.paper) this.drawBands(firstSystem, lastSystem + 1);
      for (let k = firstSystem; k <= lastSystem; k++) {
        const info = this.systems[k];
        if (!info) continue;
        const [left, top] = [this.systemLeft(k), this.systemTop(k)];
        for (const staff of this.stavesOf(k)) {
          for (let line = 0; line < staff.lines; line++) {
            const y = top + staff.top + line * staff.lineSpacing;
            this.background.push(left + info.indent, y, left + info.width, y, STAFF_LINE, ROLE_STAFF_LINE);
          }
        }
        if (k > 0 && this.renderer.hasColumn(START + info.first)) columns.push([START + info.first, left + info.indent, top]);
      }
    } else {
      for (const staff of system.staves) {
        for (let line = 0; line < staff.lines; line++) {
          const y = staff.top + line * staff.lineSpacing;
          this.background.push(Math.max(0, this.x), y, Math.min(end, right), y, STAFF_LINE, ROLE_STAFF_LINE);
        }
      }
    }
    for (let i = first; i <= last; i++) {
      if (this.renderer.hasColumn(i)) columns.push([i, this.columnX(i), this.columnY(i)]);
      else missing = true;
    }
    this.overlay.clear();
    this.overlayGlyphs.clear();
    this.drawSelection();
    this.drawEdgeHandles();
    this.drawGestures();
    this.drawCursor();
    this.drawPlayhead();
    this.renderer.draw(this.camera(), this.background, columns, this.visibleStaves(), this.overlay, this.overlayGlyphs, this.writing());
    for (const listener of this.cameraListeners) listener();
    if (missing) this.fetchMissing();
  }

  /** The voice at the cursor and the staves it is on: the notes of the other voices there are
   * grey (#792), but not while the song plays. */
  writing(): Writing | null {
    const model = this.cursor && this.system?.modelStaves[this.cursor.staff];
    if (!this.cursor || !model || this.playhead !== null) return null;
    const staves = [model.standard, model.tab].filter((k) => k >= 0);
    if (staves.length === 0) return null;
    return { voice: this.cursor.voice + 1, staves: [Math.min(...staves), Math.max(...staves)] };
  }

  /** In the continuous page view: a band as the desk around pages between two systems (#793). */
  private drawBands(first: number, last: number): void {
    const right = this.x + this.widthInStaffSpaces;
    const edge = 1 / this.scale;
    for (let k = first; k <= last; k++) {
      const band = bandAbove(this.systems, k);
      if (!band) continue;
      this.background.push(this.x, band[0] - edge, right, band[1] + edge, 0, ROLE_PAPER_EDGE, 2);
      this.background.push(this.x, band[0], right, band[1], 0, ROLE_DESK, 2);
    }
  }

  /** On paper: the desk, the sheets in view and their texts. */
  private drawPaper(columns: [number, number, number][]): void {
    const paper = this.paper;
    if (!paper) return;
    const [right, bottom] = [this.x + this.widthInStaffSpaces, this.y + this.canvas.clientHeight / this.scale];
    this.background.push(this.x, this.y, right, bottom, 0, ROLE_DESK, 2);
    const edge = 1 / this.scale;
    const [first, last] = this.visiblePages();
    for (let k = first; k <= last; k++) {
      const { x, y } = paper.pages[k] ?? { x: 0, y: 0 };
      this.background.push(x - edge, y - edge, x + paper.width + edge, y + paper.height + edge, 0, ROLE_PAPER_EDGE, 2);
      this.background.push(x, y, x + paper.width, y + paper.height, 0, ROLE_PAPER, 2);
      if (this.renderer.hasColumn(PAGE + k)) columns.push([PAGE + k, x, y]);
    }
  }

  /** The rubber band and the ghost of a note being dragged. */
  private drawGestures(): void {
    const world = (cssX: number, cssY: number): [number, number] => [
      this.x + cssX / this.scale,
      this.y + cssY / this.scale,
    ];
    const edge = 0.12;
    const rectangle = (x0: number, y0: number, x1: number, y1: number) => {
      this.overlay.push(x0, y0, x1, y1, 0, ROLE_SELECTION, 2);
      this.overlay.push(x0, y0, x1, y0, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x0, y1, x1, y1, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x0, y0, x0, y1, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x1, y0, x1, y1, edge, ROLE_CURSOR_EDGE);
    };
    const area = this.band && this.bandArea(this.band);
    if (this.band && area) {
      // A free band (Alt) is the rectangle itself; otherwise it covers the whole height of the
      // staves it touches, like the beats it selects (issue #104).
      const staves = this.band.free ? null : area.staves;
      if (!staves) {
        const [x0, y0] = world(Math.min(this.band.x0, this.band.x1), Math.min(this.band.y0, this.band.y1));
        const [x1, y1] = world(Math.max(this.band.x0, this.band.x1), Math.max(this.band.y0, this.band.y1));
        rectangle(x0, y0, x1, y1);
      } else {
        for (let k = area.systems[0]; k <= area.systems[1]; k++) {
          const y = this.systemTop(k);
          const extent = this.stavesExtent(staves, k);
          if (extent) rectangle(area.left, y + extent[0], area.right, y + extent[1]);
        }
      }
    }
    if (this.ghost) {
      const [x, y] = world(this.ghost.x, this.ghost.y);
      this.overlay.push(x - 0.9, y - 0.75, x + 0.9, y + 0.75, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x - 0.9, y - 0.75, x + 0.9, y - 0.75, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x - 0.9, y + 0.75, x + 0.9, y + 0.75, edge, ROLE_CURSOR_EDGE);
    }
  }

  private drawCursor(): void {
    const cursor = this.cursor;
    if (!cursor || !this.system) return;
    const column = this.columns.get(cursor.column);
    if (!column) return;
    const model = this.system.modelStaves[cursor.staff];
    if (!model) return;
    let x: number;
    let half: number;
    const found = this.cursorBeat();
    if (found) {
      x = this.columnX(column.index) + found.beat.x;
      half = Math.max(0.9, (found.beat.x1 - found.beat.x0) / 2 + 0.2);
    } else {
      // The end slot: after the last beat of the voice, or at the start of an empty bar.
      x = this.columnX(column.index) + this.endSlotX(column, cursor);
      half = Math.max(0.9, this.drawGhostRest(x, model) / 2 + 0.2);
    }
    const top = this.columnY(column.index);
    const staves = this.columnStaves(column.index);
    const box = (y0: number, y1: number) => {
      this.overlay.push(x - half, y0, x + half, y1, 0, ROLE_CURSOR, 2);
      const edge = 0.12;
      this.overlay.push(x - half, y0, x + half, y0, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x - half, y1, x + half, y1, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x - half, y0, x - half, y1, edge, ROLE_CURSOR_EDGE);
      this.overlay.push(x + half, y0, x + half, y1, edge, ROLE_CURSOR_EDGE);
    };
    if (model.tab >= 0) {
      const staff = staves[model.tab];
      const line = staff.lines - 1 - Math.min(cursor.string === 255 ? 0 : cursor.string, staff.lines - 1);
      const y = top + staff.top + line * staff.lineSpacing;
      box(y - 0.75, y + 0.75);
    } else if (model.standard >= 0) {
      const staff = staves[model.standard];
      box(top + staff.top - 1, top + staff.top + 5);
    }
  }

  /** The ghost rest at the end slot (issue #333): the beat Enter adds and a typed fret turns
   * into a note, faint, in the standard notation and the tab, placed as the layout places a
   * rest (crates/layout/src/column.rs). Answers its width (0: none drawn). */
  private drawGhostRest(x: number, model: ModelStaff): number {
    const glyphs = this.ghostGlyphs;
    const ghost = this.ghostRest;
    const cursor = this.cursor;
    if (!glyphs || !ghost || !cursor || this.selection || !this.system) return 0;
    const glyph = glyphs.rests[ghost.value];
    const em = glyphs.widths[ghost.value];
    if (glyph === undefined || em === undefined) return 0;
    const top = this.columnY(cursor.column);
    const staves = this.columnStaves(cursor.column);
    // Whole, double whole and longa (indices 0–2) hang from the second line.
    const long = ghost.value <= 2;
    let width = 0;
    if (model.standard >= 0) {
      const staff = staves[model.standard];
      const w = em * glyphs.music;
      const y = top + staff.top + (long ? 1 : 2);
      this.overlayGlyphs.push(x - w / 2, y, glyphs.music, glyph, ROLE_GHOST);
      for (let dot = 0; dot < ghost.dots; dot++) {
        this.overlayGlyphs.push(x + w / 2 + 0.3 + dot * 0.5, top + staff.top + 1.5, glyphs.music, glyphs.dot, ROLE_GHOST);
      }
      width = w + ghost.dots * 0.9;
    }
    if (model.tab >= 0) {
      const staff = staves[model.tab];
      const w = em * glyphs.tab;
      const middle = staff.top + ((staff.lines - 1) * staff.lineSpacing) / 2;
      const y = top + middle + (ghost.value === 2 ? -0.4 : ghost.value === 3 ? 0.2 : 0);
      this.overlayGlyphs.push(x - w / 2, y, glyphs.tab, glyph, ROLE_GHOST);
      width = Math.max(width, w);
    }
    return width;
  }

  /** The note value of the ghost rest at the cursor's end slot (null: none). */
  setGhostRest(ghost: GhostDuration | null): void {
    const same =
      ghost === this.ghostRest || (ghost !== null && this.ghostRest !== null && ghost.value === this.ghostRest.value && ghost.dots === this.ghostRest.dots);
    this.ghostRest = ghost;
    if (!same) this.requestDraw();
  }
}
