// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A button with a menu, for the toolbar and the panels: arrow keys, Home and End move, Enter
// and Space choose, Esc closes and gives the focus back to the button. It looks like the View
// menu (`.popup-menu` in style.css).

import { createSignal, For, type JSX, onCleanup, Show } from "solid-js";
import { Icon, type IconName } from "../icon";
import { menuPosition } from "../menuposition";

export interface MenuItem {
  id: string;
  label: string;
  icon?: IconName;
  /** A choice that is on or off (or one of several); undefined: a plain command. */
  checked?: boolean;
  /** Its key, as shown. */
  key?: string;
  disabled?: boolean;
  run: () => void;
}

export type MenuEntry = MenuItem | "separator";

/** The menu stays this far from the window's edges, in pixels. */
const MARGIN = 8;

export function MenuButton(props: {
  /** The button's id; the menu's is `<id>-menu`. */
  id: string;
  class?: string;
  title: string;
  label: string;
  /** What the button shows. */
  children: JSX.Element;
  entries: () => MenuEntry[];
}): JSX.Element {
  const [open, setOpen] = createSignal(false);
  const [style, setStyle] = createSignal<JSX.CSSProperties>({});
  let button!: HTMLButtonElement;
  let menu: HTMLUListElement | undefined;

  const items = () => [...(menu?.querySelectorAll<HTMLElement>('[role^="menuitem"]:not([aria-disabled="true"])') ?? [])];

  function show(): void {
    const win = button.ownerDocument.defaultView ?? window;
    const zoom = Number(win.getComputedStyle(win.document.documentElement).getPropertyValue("--ui-zoom")) || 1;
    const rect = button.getBoundingClientRect();
    const below = menuPosition(rect, zoom);
    setStyle({ left: `${below.left}px`, top: `${below.top}px`, "max-height": `${below.maxHeight}px` });
    setOpen(true);
    queueMicrotask(() => {
      if (!menu) return;
      // Its size is known now: inside the window, and above the button if there is more room.
      const size = menu.getBoundingClientRect();
      const left = Math.max(MARGIN, Math.min(rect.left, win.innerWidth - size.width - MARGIN));
      const roomBelow = win.innerHeight - rect.bottom - 2 - MARGIN;
      const roomAbove = rect.top - 2 - MARGIN;
      const up = menu.scrollHeight * zoom > roomBelow && roomAbove > roomBelow;
      setStyle({
        left: `${left / zoom}px`,
        ...(up ? { bottom: `${(win.innerHeight - rect.top + 2) / zoom}px` } : { top: `${below.top}px` }),
        "max-height": `${Math.max(0, up ? roomAbove : roomBelow) / zoom}px`,
      });
      (menu.querySelector<HTMLElement>('[aria-checked="true"]') ?? items()[0] ?? menu).focus();
    });
  }

  function close(focusButton: boolean): void {
    setOpen(false);
    if (focusButton) button.focus();
  }

  function outside(event: Event): void {
    const target = event.target as Node | null;
    if (open() && !menu?.contains(target) && !button.contains(target)) close(false);
  }
  // The panel may be in a window of its own: the document the button is in when it is used.
  let watched: Document | null = null;
  function watch(): void {
    if (watched === button.ownerDocument) return;
    watched?.removeEventListener("mousedown", outside);
    watched = button.ownerDocument;
    watched.addEventListener("mousedown", outside);
  }
  onCleanup(() => watched?.removeEventListener("mousedown", outside));

  function keydown(event: KeyboardEvent): void {
    const list = items();
    const at = list.indexOf(button.ownerDocument.activeElement as HTMLElement);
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
        list[at]?.click();
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  function choose(item: MenuItem): void {
    if (item.disabled) return;
    close(true);
    item.run();
  }

  return (
    <>
      <button
        type="button"
        id={props.id}
        class={props.class}
        ref={button}
        title={props.title}
        aria-label={props.label}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-controls={`${props.id}-menu`}
        onClick={() => {
          watch();
          if (open()) close(false);
          else show();
        }}
      >
        {props.children}
      </button>
      <Show when={open()}>
        <ul ref={menu} id={`${props.id}-menu`} class="popup-menu" role="menu" aria-label={props.label} tabindex="-1" style={style()} onKeyDown={keydown}>
          <For each={props.entries()}>
            {(entry) =>
              entry === "separator" ? (
                <li role="separator" />
              ) : (
                <li
                  role={entry.checked === undefined ? "menuitem" : "menuitemradio"}
                  aria-checked={entry.checked}
                  aria-disabled={entry.disabled}
                  tabindex="-1"
                  data-item={entry.id}
                  onClick={() => choose(entry)}
                >
                  <span class="menu-check" aria-hidden="true">
                    {entry.checked ? "✓" : ""}
                  </span>
                  <Show when={entry.icon}>{(icon) => <Icon name={icon()} />}</Show>
                  <span class="menu-label">{entry.label}</span>
                  <Show when={entry.key}>
                    <kbd>{entry.key}</kbd>
                  </Show>
                </li>
              )
            }
          </For>
        </ul>
      </Show>
    </>
  );
}
