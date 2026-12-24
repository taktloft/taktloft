// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Free text on beats (#138): which text is under the pointer, and where on the canvas the text of
// the cursor's beat stands or would stand (for the field that types it, text-entry.ts).

import { type ColumnData, sameId, type TextTarget } from "../bridge/protocol";
import type { Cursor } from "./types";
import { PAGE_MARGIN } from "./constants";
import { ViewCursor } from "./cursor";
import { systemAt } from "./systems";

/** Above and below its baseline, how far a click still means the text (staff spaces). */
const ABOVE = 1.6;
const BELOW = 0.6;
/** Where a text goes on a staff that has none yet: its baseline above the staff's top line, and
 * its start left of the beat. */
const FIRST_TEXT = 1.8;
const BEFORE_BEAT = 0.5;

export abstract class ViewTexts extends ViewCursor {
  /** The beat whose text is under a point of the canvas (CSS pixels), as a cursor; else null. */
  textAt(cssX: number, cssY: number): Cursor | null {
    let y = this.y + cssY / this.scale;
    let x = this.x + cssX / this.scale;
    let shown: number[];
    if (this.isPage) {
      const k = systemAt(this.systems, y);
      const system = this.systems[k];
      if (!system) return null;
      y -= this.systemTop(k);
      x -= PAGE_MARGIN;
      shown = Array.from({ length: system.end - system.first }, (_, n) => system.first + n);
    } else {
      shown = [this.columnAt(x)];
    }
    for (const index of shown) {
      const column = this.columns.get(index);
      const local = x - (this.offsets[index] ?? 0);
      const text = column?.texts.find((t) => local >= t.x0 && local <= t.x1 && y >= t.y - ABOVE && y <= t.y + BELOW);
      const beat = text && column?.beats.find((b) => b.staff === text.staff && sameId(b.id, text.beat));
      if (!column || !beat) continue;
      // The string the cursor has, if it is on this staff already.
      const string = this.cursor?.staff === beat.staff ? this.cursor.string : 0;
      return this.cursorOn(column, beat, string);
    }
    return null;
  }

  /** Where the text of the cursor's beat begins on the canvas (CSS pixels), its baseline and the
   * height of a staff space; null without a beat or while its bar isn't loaded. */
  textPlace(): { x: number; y: number; space: number } | null {
    const found = this.cursorBeat();
    if (!found) return null;
    const { column, beat } = found;
    const k = this.isPage ? this.systemOf(column.index) : 0;
    const own = column.texts.find((t) => t.staff === beat.staff && sameId(t.beat, beat.id));
    const y = own?.y ?? this.textLine(column, beat.staff, k);
    const x = (this.offsets[column.index] ?? 0) + (own?.x0 ?? beat.x - BEFORE_BEAT);
    return {
      x: (x + (this.isPage ? PAGE_MARGIN : 0) - this.x) * this.scale,
      y: (y + this.systemTop(k) - this.y) * this.scale,
      space: this.scale,
    };
  }

  /** The baseline of the texts of a model staff: that of another text in the system `k`, or a
   * little above the staff. */
  private textLine(column: ColumnData, staff: number, k: number): number {
    const system = this.isPage ? this.systems[k] : undefined;
    const of = (texts: TextTarget[]) => texts.find((t) => t.staff === staff)?.y;
    const same = of(column.texts);
    if (same !== undefined) return same;
    for (const other of this.columns.values()) {
      if (system && (other.index < system.first || other.index >= system.end)) continue;
      const y = of(other.texts);
      if (y !== undefined) return y;
    }
    const top = this.stavesOf(k).find((s) => s.model === staff)?.top ?? 0;
    return top - FIRST_TEXT;
  }
}
