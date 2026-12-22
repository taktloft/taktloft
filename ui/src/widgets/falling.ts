// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// How the level meters fall. The engine reports the loudest sample since the last poll, so a
// poll that falls between two audio blocks reads silence: a meter that showed each reading as
// it came would flicker wherever a block is about as long as a screen frame or longer (#720).

/** The quietest level the meters show, in dBFS. */
export const FLOOR_DB = -60;
export const FALL_DB_PER_SECOND = 24;

/** A linear peak (1 = full scale) in dBFS, no lower than the floor. */
export const toDb = (peak: number) => (peak > 0.000001 ? Math.max(FLOOR_DB, 20 * Math.log10(peak)) : FLOOR_DB);

/** A meter's level: a louder peak shows at once, and from there it falls. Times are in ms,
 *  all from the same clock. */
export class FallingLevel {
  private peakDb = FLOOR_DB;
  private peakAt = 0;

  feed(peak: number, now: number): void {
    const db = toDb(peak);
    if (db < this.at(now)) return;
    this.peakDb = db;
    this.peakAt = now;
  }

  /** The level shown at `now`, in dBFS. */
  at(now: number): number {
    const seconds = Math.max(0, now - this.peakAt) / 1000;
    return Math.max(FLOOR_DB, this.peakDb - FALL_DB_PER_SECOND * seconds);
  }
}
