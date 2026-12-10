// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The start page (issue #113): what the window shows while no song is open, at start and after
// the last tab was closed. Big buttons for a new song, the open dialog, the demo song and the
// songs of the last session (only when there are some), and the songs opened or saved last.
// Fully usable with the keyboard: Tab and the arrow keys move between the buttons, Enter
// opens, Delete takes a recent song out of the list; Ctrl+N and Ctrl+O work as everywhere.

import { createEffect, For, type JSX, Show } from "solid-js";
import { Icon, type IconName } from "./icon";
import { m } from "./i18n";
import { logoSvg } from "./logo";
import { shortcutLabel } from "./shortcuts";
import { getLocale } from "./paraglide/runtime.js";
import type { LastSessionSong, RecentFile } from "./bridge/transport";

export interface LandingProps {
  visible: () => boolean;
  /** Called when the page comes up (true) or goes (false), and once at first. */
  onShown: (shown: boolean) => void;
  lastSession: () => LastSessionSong[];
  recent: () => RecentFile[];
  onNew: () => void;
  onOpen: () => void;
  onDemo: () => void;
  onRestore: () => void;
  onOpenRecent: (path: string) => void;
  onForget: (path: string) => void;
}

/** The name of a song of the last session as the start page lists it, marked if it has
 * unsaved changes (they come back with it). */
function sessionSongName(song: LastSessionSong): string {
  const name = song.name || m.untitledSong();
  return song.unsaved ? m.landingUnsavedMark({ name }) : name;
}

/** "3 minutes ago", "yesterday", or the date for anything older than a week. */
function openedText(seconds: number): string {
  if (!seconds) return "";
  const locale = getLocale();
  const diff = seconds - Date.now() / 1000;
  const relative = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
  const abs = Math.abs(diff);
  if (abs < 60) return relative.format(0, "second");
  if (abs < 3600) return relative.format(Math.round(diff / 60), "minute");
  if (abs < 86400) return relative.format(Math.round(diff / 3600), "hour");
  if (abs < 7 * 86400) return relative.format(Math.round(diff / 86400), "day");
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(new Date(seconds * 1000));
}

function Action(props: {
  id: string;
  icon: IconName;
  title: string;
  hint: JSX.Element;
  shortcut?: string;
  onClick: () => void;
}) {
  return (
    <button type="button" id={props.id} class="landing-action" data-item onClick={() => props.onClick()}>
      <span class="landing-action-icon">
        <Icon name={props.icon} />
      </span>
      <span class="landing-action-text">
        <strong>{props.title}</strong>
        <span class="landing-action-hint">{props.hint}</span>
      </span>
      <Show when={props.shortcut}>
        <kbd>{props.shortcut}</kbd>
      </Show>
    </button>
  );
}

export function Landing(props: LandingProps) {
  let root!: HTMLElement;

  // Coming up (at start, or after the last tab was closed): the focus goes to the first button.
  createEffect(() => {
    const shown = props.visible();
    props.onShown(shown);
    if (shown) queueMicrotask(() => focusFirst());
  });

  function focusFirst(): void {
    if (!root.contains(document.activeElement)) root.querySelector<HTMLElement>(".landing-action")?.focus();
  }

  /** The arrow keys move between the buttons of a column; Delete removes a recent song. */
  function keydown(event: KeyboardEvent): void {
    const target = event.target as HTMLElement;
    const group = target.closest<HTMLElement>("[data-nav]");
    if (event.key === "Delete" && target.dataset.path) {
      event.preventDefault();
      const items = [...root.querySelectorAll<HTMLElement>(".recent-open")];
      const at = items.indexOf(target);
      props.onForget(target.dataset.path);
      // The focus stays in the list: on the entry that takes its place.
      queueMicrotask(() => {
        const after = [...root.querySelectorAll<HTMLElement>(".recent-open")];
        (after[Math.min(at, after.length - 1)] ?? root.querySelector<HTMLElement>(".landing-action"))?.focus();
      });
      return;
    }
    if (!group) return;
    const items = [...group.querySelectorAll<HTMLElement>("[data-item]")].filter((e) => !(e as HTMLButtonElement).disabled);
    const at = items.indexOf(target);
    let to = -1;
    if (event.key === "ArrowDown") to = Math.min(at + 1, items.length - 1);
    else if (event.key === "ArrowUp") to = Math.max(at - 1, 0);
    else if (event.key === "Home") to = 0;
    else if (event.key === "End") to = items.length - 1;
    if (to < 0 || at < 0) return;
    event.preventDefault();
    items[to]?.focus();
  }

  const restoreHint = () => {
    const songs = props.lastSession();
    const names = songs.map(sessionSongName).join(", ");
    return songs.length === 1 ? m.landingRestoreOne({ names }) : m.landingRestoreMany({ count: String(songs.length), names });
  };

  return (
    <section
      id="landing"
      ref={root}
      aria-label={m.landingLabel()}
      hidden={!props.visible()}
      onKeyDown={keydown}
    >
      <div class="landing-inner">
        <header class="landing-head">
          <span class="landing-mark" aria-hidden="true" innerHTML={logoSvg("var(--primary)", "var(--on-primary)", "landing-logo")} />
          <div>
            <h1>{m.landingHeading()}</h1>
            <p>{m.landingIntro()}</p>
          </div>
        </header>
        <div class="landing-columns">
          <section class="landing-start" aria-labelledby="landing-start-title" data-nav>
            <h2 id="landing-start-title">{m.landingStart()}</h2>
            <div class="landing-actions">
              <Action id="landing-new" icon="file-plus" title={m.newSong()} hint={m.landingNewHint()} shortcut={shortcutLabel("newSong")} onClick={props.onNew} />
              <Action id="landing-open" icon="folder-open" title={m.landingOpen()} hint={m.landingOpenHint()} shortcut={shortcutLabel("open")} onClick={props.onOpen} />
              <Action id="landing-demo" icon="music" title={m.landingDemo()} hint={m.landingDemoHint()} onClick={props.onDemo} />
              <Show when={props.lastSession().length > 0}>
                <Action
                  id="landing-restore"
                  icon="history"
                  title={m.landingRestore()}
                  hint={restoreHint()}
                  onClick={props.onRestore}
                />
              </Show>
            </div>
          </section>
          <section class="landing-recent" aria-labelledby="landing-recent-title" data-nav>
            <h2 id="landing-recent-title">{m.landingRecent()}</h2>
            <Show when={props.recent().length > 0} fallback={<p class="landing-empty">{m.landingRecentNone()}</p>}>
              <ul class="recent-list">
                <For each={props.recent()}>
                  {(file) => (
                    <li class="recent-item" data-exists={String(file.exists)}>
                      <button
                        type="button"
                        class="recent-open"
                        data-item
                        data-path={file.path}
                        disabled={!file.exists}
                        title={file.path}
                        aria-label={file.exists ? m.landingRecentOpen({ name: file.name, folder: file.folder }) : `${file.name}: ${m.landingRecentMissing()}`}
                        onClick={() => props.onOpenRecent(file.path)}
                      >
                        <span class="recent-icon">
                          <Icon name={file.exists ? "file-music" : "file-x"} />
                        </span>
                        <span class="recent-text">
                          <span class="recent-name">{file.name}</span>
                          <span class="recent-folder">{file.folder}</span>
                        </span>
                        <span class="recent-when">{file.exists ? openedText(file.opened) : m.landingRecentMissing()}</span>
                      </button>
                      <button
                        type="button"
                        class="recent-remove"
                        data-path={file.path}
                        title={m.landingRecentRemove({ name: file.name })}
                        aria-label={m.landingRecentRemove({ name: file.name })}
                        onClick={() => props.onForget(file.path)}
                      >
                        <Icon name="x" />
                      </button>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
          </section>
        </div>
      </div>
    </section>
  );
}
