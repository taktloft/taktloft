// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The song tabs closed lately, newest first, for "reopen closed tab" (Ctrl+Shift+T, #705).
// Only what a file can bring back is remembered; the list lives as long as the app runs.

/** A closed song: the file it comes back from and the place its tab had. */
export interface ClosedSong {
  path: string;
  /** The tab's position in the row when it was closed. */
  index: number;
}

/** How many closed songs are remembered. */
export const CLOSED_LIMIT = 20;

export function createClosedSongs(limit: number = CLOSED_LIMIT) {
  const list: ClosedSong[] = [];
  return {
    /** Remembers a closed song. The same file twice keeps only the later close. */
    remember(path: string, index: number): void {
      const at = list.findIndex((s) => s.path === path);
      if (at >= 0) list.splice(at, 1);
      list.push({ path, index });
      if (list.length > limit) list.shift();
    },
    /** The song closed last, taken off the list; undefined when the list is empty. */
    take(): ClosedSong | undefined {
      return list.pop();
    },
    get size(): number {
      return list.length;
    },
  };
}

/** The file a song tab can be reopened from: its Taktloft file, else the Guitar Pro file it
 * was imported from; null for a song no file holds. */
export function reopenPath(song: { file: string | null; imported: string | null }): string | null {
  return song.file ?? song.imported;
}
