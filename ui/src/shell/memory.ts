// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Which layout a song gets (#350). The window has one layout at a time (the panels, the
// interface size, the score zoom); this remembers it per song:
//
// - while a song is in front, every change of the layout is written under that song, 0.4 s
//   after the last, and once more when it goes to the back or the window closes (layouts.ts
//   keeps it per user, by the song's file);
// - a song that comes to the front gets its layout back: the one it was left in, else the
//   user's personal default the first time it is shown (a new song, a file opened for the first
//   time), else the window stays as it is;
// - the personal default is saved from, and put back into, the window on request.
//
// Switching between open songs only rebuilds the panels when their arrangement differs (no
// flicker, no lost focus); a song's panel sizes come back when it is opened. The focus layout
// and windows of their own are left alone.

import { UI_SIZES } from "../app/settings";
import type { SongInfo } from "../bridge/transport";
import type { Dock } from "./dock";
import { layoutStructure } from "./layout";
import {
  forgetPersonalDefault,
  type Layout,
  personalDefault,
  savePersonalDefault,
  saveSongLayout,
  songKey,
  songLayout,
} from "./layouts";

export interface LayoutMemoryHooks {
  dock: Dock;
  /** The song in front, or null (the start page). */
  front(): SongInfo | null;
  /** The interface size in percent. */
  uiSize(): number;
  setUiSize(percent: number): void;
  /** The score zoom of the song in front (a factor); `setZoom` zooms it. */
  zoom(): number;
  setZoom(zoom: number): void;
  /** The zoom songs start with (the score size setting, in percent), without zooming now. */
  setStartZoom(percent: number): void;
  /** Another song is coming to the front: nothing is recorded meanwhile. */
  held(): boolean;
}

export interface LayoutMemory {
  /** The layout of the window changed (panels, interface size or zoom). */
  changed(): void;
  /** Writes the layout of the song in front now, if it changed (`always`: whether it did or not:
   *  the song is being left, and the layout it was left in is the one it gets back). */
  flush(always?: boolean): void;
  /** Recording starts: before this, what the window shows is only what was left over. */
  enable(): void;
  /** `song` is in front now. Puts its layout into the window and returns the zoom it had, or
   *  null if it had none. `force` rebuilds the panels even if they are arranged alike
   *  (default: the first time the song is shown in this window). */
  enter(song: SongInfo, force?: boolean): number | null;
  /** The song in front got a file (saved under a name): its layout goes with it. */
  saved(): void;
  hasDefault(): boolean;
  /** Keeps the window's layout as the personal default. */
  saveAsDefault(): void;
  /** Puts the personal default into the window, else the factory layout. Returns which. */
  reset(): "personal" | "factory";
  /** Forgets the personal default and puts the factory layout into the window. */
  forgetDefault(): void;
}

const FACTORY = { uiSize: 100, zoom: 1 };
const DELAY_MS = 400;

export function createLayoutMemory(hooks: LayoutMemoryHooks): LayoutMemory {
  const { dock } = hooks;
  /** The layout each song was last seen with, by song ID (a song without a file has no other place). */
  const seen = new Map<string, Layout>();
  /** The songs that have been in front in this window. */
  const shown = new Set<string>();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending = false;
  let enabled = false;

  /** The panels of the song in front were not put in (the focus layout hides them): what the
   *  window arranges is another song's, so what the song has stays what it has. */
  let stale = false;

  const current = (): Layout => {
    const song = hooks.front();
    const kept = stale && song ? seen.get(song.id)?.dock : undefined;
    return { dock: kept ?? dock.layout(), uiSize: hooks.uiSize(), zoom: hooks.zoom() };
  };

  function write(always = false): void {
    clearTimeout(timer);
    if (!pending && !always) return;
    pending = false;
    const song = hooks.front();
    if (!song || hooks.held()) return;
    const layout = current();
    seen.set(song.id, layout);
    const key = songKey(song);
    if (key) saveSongLayout(key, layout);
  }

  /** Puts a layout into the window. */
  function apply(layout: Layout, force: boolean): void {
    if (layout.uiSize !== hooks.uiSize() && UI_SIZES.includes(layout.uiSize)) hooks.setUiSize(layout.uiSize);
    if (!layout.dock) return;
    stale = dock.isFocusLayout();
    if (stale || dock.windows().length > 0) return;
    if (force || layoutStructure(layout.dock) !== layoutStructure(dock.layout())) dock.applyLayout(layout.dock);
  }

  /** When the focus layout ends, the panels come back: those of the song in front. */
  let inFocus = dock.isFocusLayout();
  dock.onChange(() => {
    const now = dock.isFocusLayout();
    const left = inFocus && !now;
    inFocus = now;
    const song = hooks.front();
    if (left && stale && song && !hooks.held()) {
      const own = seen.get(song.id);
      if (own) apply(own, false);
    }
  });

  return {
    changed() {
      if (!enabled || hooks.held() || !hooks.front()) return;
      pending = true;
      clearTimeout(timer);
      timer = setTimeout(() => write(), DELAY_MS);
    },
    flush: (always = false) => {
      if (enabled) write(always);
    },
    enable() {
      enabled = true;
    },
    enter(song, force = !shown.has(song.id)) {
      const first = !shown.has(song.id);
      shown.add(song.id);
      const key = songKey(song);
      const own = seen.get(song.id) ?? (key ? songLayout(key) : null);
      const layout = own ?? (first ? personalDefault() : null);
      if (!layout) return null;
      apply(layout, force);
      seen.set(song.id, layout);
      return layout.zoom;
    },
    saved() {
      const song = hooks.front();
      const key = song && songKey(song);
      if (song && key && seen.has(song.id)) write(true);
    },
    hasDefault: () => personalDefault() !== null,
    saveAsDefault() {
      const layout = current();
      savePersonalDefault(layout);
      hooks.setStartZoom(Math.round(layout.zoom * 100));
    },
    reset() {
      const mine = personalDefault();
      if (!mine) {
        stale = false;
        dock.reset();
        return "factory";
      }
      if (mine.uiSize !== hooks.uiSize() && UI_SIZES.includes(mine.uiSize)) hooks.setUiSize(mine.uiSize);
      stale = false;
      if (mine.dock) dock.applyLayout(mine.dock, true);
      else dock.reset();
      hooks.setZoom(mine.zoom);
      return "personal";
    },
    forgetDefault() {
      forgetPersonalDefault();
      stale = false;
      dock.reset();
      if (hooks.uiSize() !== FACTORY.uiSize) hooks.setUiSize(FACTORY.uiSize);
      hooks.setZoom(FACTORY.zoom);
      hooks.setStartZoom(FACTORY.zoom * 100);
    },
  };
}
