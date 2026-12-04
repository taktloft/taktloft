// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The toolbar's New and Open buttons and the menu of recent songs (the menu in the desktop
// app only; the start page lists the recent songs everywhere).

import { createSignal, For, onCleanup, Show } from "solid-js";
import { Icon } from "./icon";
import { m } from "./i18n";
import { menuPosition } from "./menuposition";
import { shortcutLabel } from "./shortcuts";
import type { RecentFile } from "./bridge/transport";

export interface OpenButtonsProps {
  /** A new, empty song in a new tab. */
  onNew: () => void;
  /** Shows the open dialog. */
  onOpen: () => void;
  /** Recent songs, the last first; null where the menu isn't shown (browser). */
  recent: (() => Promise<RecentFile[]>) | null;
  onOpenRecent: (path: string) => void;
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export function OpenButtons(props: OpenButtonsProps) {
  const [items, setItems] = createSignal<string[]>([]);
  const [open, setOpen] = createSignal(false);
  const [position, setPosition] = createSignal({ left: 0, top: 0, maxHeight: 0 });
  let button!: HTMLButtonElement;
  let menu: HTMLUListElement | undefined;

  const entries = () => [...(menu?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];

  async function show(): Promise<void> {
    if (!props.recent) return;
    // Files that are gone are left out here; the start page shows them.
    setItems((await props.recent()).filter((f) => f.exists).map((f) => f.path));
    // Fixed position: the toolbar clips what overflows it.
    const rect = button.getBoundingClientRect();
    // The toolbar is zoomed (the interface size setting); fixed coordinates are in its units.
    const zoom = Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
    setPosition(menuPosition(rect, zoom));
    setOpen(true);
    (entries()[0] ?? menu)?.focus();
  }

  function close(focusButton: boolean): void {
    setOpen(false);
    if (focusButton) button.focus();
  }

  const outside = (event: MouseEvent) => {
    if (open() && !menu?.contains(event.target as Node) && event.target !== button) close(false);
  };
  document.addEventListener("mousedown", outside);
  onCleanup(() => document.removeEventListener("mousedown", outside));

  function keydown(event: KeyboardEvent): void {
    const list = entries();
    const at = list.indexOf(document.activeElement as HTMLElement);
    switch (event.key) {
      case "ArrowDown":
        list[(at + 1) % list.length]?.focus();
        break;
      case "ArrowUp":
        list[(at - 1 + list.length) % list.length]?.focus();
        break;
      case "Home":
        list[0]?.focus();
        break;
      case "End":
        list[list.length - 1]?.focus();
        break;
      case "Escape":
        close(true);
        break;
      case "Tab":
        close(false);
        return;
      case "Enter":
      case " ":
        if (at >= 0) choose(items()[at]);
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  function choose(path: string): void {
    close(false);
    props.onOpenRecent(path);
  }

  return (
    <>
      <button type="button" id="new" title={m.newSongTooltip({ key: shortcutLabel("newSong") || m.shortcutNone() })} aria-label={m.newSong()} onClick={() => props.onNew()}>
        <Icon name="file-plus" />
        <span class="button-label">{m.newShort()}</span>
      </button>
      <button type="button" id="open"class="icon-button" title={m.openTooltip({ key: shortcutLabel("open") || m.shortcutNone() })} aria-label={m.open()} onClick={() => props.onOpen()}>
        <Icon name="folder-open" />
      </button>
      <Show when={props.recent}>
        <button
          type="button"
          id="recent"
          ref={button}
          title={m.recentTooltip()}
          aria-haspopup="menu"
          aria-expanded={open()}
          onClick={() => (open() ? close(false) : void show())}
        >
          {m.recent()}
        </button>
      </Show>
      <Show when={open()}>
        <ul
          ref={menu}
          id="recent-menu"
          role="menu"
          aria-label={m.recentTooltip()}
          tabindex="-1"
          style={{ left: `${position().left}px`, top: `${position().top}px`, "max-height": `${position().maxHeight}px` }}
          onKeyDown={keydown}
        >
          <For each={items()} fallback={<li class="menu-empty">{m.recentNone()}</li>}>
            {(path) => (
              <li role="menuitem" tabindex="-1" title={path} onClick={() => choose(path)}>
                {fileName(path)}
              </li>
            )}
          </For>
        </ul>
      </Show>
    </>
  );
}
