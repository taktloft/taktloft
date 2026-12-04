// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The tabs of the open songs above the score, like Guitar Pro's document tabs: click one to
// bring its song to the front, × (or a middle click) to close it, drag one to move it, + for
// a new song. The arrow keys move between tabs once one has the focus.

import { createSignal, For } from "solid-js";
import { m } from "./i18n";
import { shortcutLabel } from "./shortcuts";
import type { SongInfo, SongTabs } from "./bridge/transport";

export interface SongTabsProps {
  tabs: () => SongTabs;
  onSwitch: (id: string) => void;
  onClose: (id: string) => void;
  onNew: () => void;
  onMove: (id: string, to: number) => void;
}

/** What a tab shows: the file's name or the title, "Untitled" for a new song without one. */
export function songLabel(song: SongInfo): string {
  return song.name || m.untitledSong();
}

export function SongTabStrip(props: SongTabsProps) {
  const [dragging, setDragging] = createSignal<string | null>(null);
  let list!: HTMLDivElement;

  const tabElements = () => [...list.querySelectorAll<HTMLElement>("[role=tab]")];

  function keydown(event: KeyboardEvent, at: number): void {
    const songs = props.tabs().songs;
    let to = -1;
    if (event.key === "ArrowRight") to = (at + 1) % songs.length;
    else if (event.key === "ArrowLeft") to = (at - 1 + songs.length) % songs.length;
    else if (event.key === "Home") to = 0;
    else if (event.key === "End") to = songs.length - 1;
    else if (event.key === "Delete") {
      event.preventDefault();
      props.onClose(songs[at].id);
      return;
    }
    if (to < 0) return;
    event.preventDefault();
    tabElements()[to]?.focus();
    props.onSwitch(songs[to].id);
  }

  return (
    <div id="song-tabs" class="song-tabs">
      <div class="song-tab-list" role="tablist" aria-label={m.songTabs()} ref={list}>
        <For each={props.tabs().songs}>
          {(song, index) => {
            const active = () => song.id === props.tabs().active;
            return (
              <div
                class="song-tab"
                role="tab"
                data-song={song.id}
                data-dirty={String(song.dirty)}
                aria-selected={active()}
                tabindex={active() ? 0 : -1}
                title={song.file ?? song.imported ?? songLabel(song)}
                draggable={true}
                onClick={() => props.onSwitch(song.id)}
                onAuxClick={(event) => {
                  if (event.button !== 1) return;
                  event.preventDefault();
                  props.onClose(song.id);
                }}
                onKeyDown={(event) => keydown(event, index())}
                onDragStart={(event) => {
                  setDragging(song.id);
                  event.dataTransfer?.setData("text/x-taktloft-song", song.id);
                  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
                }}
                onDragEnd={() => setDragging(null)}
                onDragOver={(event) => {
                  if (dragging() === null) return;
                  event.preventDefault();
                  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
                }}
                onDrop={(event) => {
                  const id = dragging();
                  if (id === null) return;
                  event.preventDefault();
                  // Dropped on the left half: before the tab; on the right half: after it.
                  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
                  const after = event.clientX > rect.left + rect.width / 2;
                  const songs = props.tabs().songs;
                  const from = songs.findIndex((s) => s.id === id);
                  let to = index() + (after ? 1 : 0);
                  if (from < to) to -= 1;
                  setDragging(null);
                  if (from !== to) props.onMove(id, to);
                }}
              >
                <span class="song-tab-name">{songLabel(song)}</span>
                <span class="song-tab-dirty" aria-hidden="true">
                  {song.dirty ? "•" : ""}
                </span>
                <button
                  class="song-tab-close"
                  tabindex={-1}
                  aria-label={m.closeSongTab({ song: songLabel(song), key: shortcutLabel("closeSong") || m.shortcutNone() })}
                  title={m.closeSongTab({ song: songLabel(song), key: shortcutLabel("closeSong") || m.shortcutNone() })}
                  onClick={(event) => {
                    event.stopPropagation();
                    props.onClose(song.id);
                  }}
                >
                  ×
                </button>
              </div>
            );
          }}
        </For>
      </div>
      <button id="new-song" class="song-tab-new" title={m.newSongTooltip({ key: shortcutLabel("newSong") || m.shortcutNone() })} aria-label={m.newSong()} onClick={() => props.onNew()}>
        +
      </button>
    </div>
  );
}
