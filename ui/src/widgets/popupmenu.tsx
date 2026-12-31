// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A button with a menu, for the toolbar and the panels: arrow keys, Home and End move, Enter
// and Space choose, Esc closes and gives the focus back to the button. It looks like the View
// menu (`.popup-menu` in style.css). Or the menu of a button that does something else at a click:
// holding it, a right-click or the down arrow opens it.

import { createEffect, createSignal, For, type JSX, on, onCleanup, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { Icon, type IconName } from "../icon";
import { placeMenu } from "../menuposition";

export interface MenuItem {
  id: string;
  label: string;
  icon?: IconName;
  /** A choice that is on or off (or one of several); undefined: a plain command. */
  checked?: boolean;
  /** A second line under the label. */
  note?: string;
  /** Its key, as shown. */
  key?: string;
  disabled?: boolean;
  run: () => void;
  /** A ✕ at the end of the row, for what the user made: Delete does the same, and the right arrow
   *  goes to it. */
  remove?: { label: string; run: () => void };
}

export type MenuEntry = MenuItem | { heading: string } | "separator";

/** How long a button is held until its menu opens. */
const HOLD_MS = 400;

interface MenuProps {
  /** The button's id; the menu's is `<id>-menu`. */
  id: string;
  label: string;
  entries: () => MenuEntry[];
  /** In a panel: the menu lies over the whole window. The panels are below the toolbar, and in a
   * small window the menu reaches up to it. */
  overlay?: boolean;
}

/** A menu for a button that is in the page already and keeps its click (undo, #865). `ready` gets
 * the entries when the menu is about to open. */
export function HoldMenu(props: MenuProps & { button: HTMLButtonElement; ready: () => Promise<void> }): JSX.Element {
  return <MenuButton {...props} title="" held={props.button} ready={props.ready} />;
}

export function MenuButton(
  props: MenuProps & {
    class?: string;
    title: string;
    /** What the button shows. */
    children?: JSX.Element;
    /** For `HoldMenu`. */
    held?: HTMLButtonElement;
    ready?: () => Promise<void>;
  },
): JSX.Element {
  const [open, setOpen] = createSignal(false);
  const [style, setStyle] = createSignal<JSX.CSSProperties>({});
  let button!: HTMLButtonElement;
  let menu: HTMLUListElement | undefined;

  const items = () => [...(menu?.querySelectorAll<HTMLElement>('[role^="menuitem"]:not([aria-disabled="true"]):not(.menu-remove)') ?? [])];

  function show(): void {
    focusedId = undefined;
    setOpen(true);
    queueMicrotask(() => {
      if (!menu) return;
      setStyle(placeMenu(button, menu));
      (menu.querySelector<HTMLElement>('[aria-checked="true"]') ?? items()[0] ?? menu).focus();
    });
  }

  // When the entries change while the menu is open, they are drawn again, and the one with the
  // focus is gone: the new one gets it, or no key would reach the menu.
  let focusedId: string | undefined;
  createEffect(
    on(
      () => open() && props.entries(),
      () =>
        // After the new entries are in the page.
        queueMicrotask(() => {
          const active = button.ownerDocument.activeElement;
          if (!open() || !menu || focusedId === undefined || (active && active !== button.ownerDocument.body)) return;
          (items().find((item) => item.dataset["item"] === focusedId) ?? items()[0] ?? menu).focus();
        }),
    ),
  );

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
    const focused = button.ownerDocument.activeElement as HTMLElement | null;
    const row = focused?.closest(".menu-row");
    const remove = row?.querySelector<HTMLElement>(".menu-remove");
    const at = list.indexOf((row?.querySelector<HTMLElement>("[data-item]") ?? focused) as HTMLElement);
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
      case "ArrowRight":
        remove?.focus();
        break;
      case "ArrowLeft":
        list[at]?.focus();
        break;
      case "Delete":
        remove?.click();
        break;
      case "Escape":
        close(true);
        break;
      case "Tab":
        close(false);
        return;
      case "Enter":
      case " ":
        (focused === remove ? remove : list[at])?.click();
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  /** Opens the menu of a button that has a click of its own. */
  function hold(target: HTMLButtonElement): void {
    button = target;
    button.setAttribute("aria-haspopup", "menu");
    button.setAttribute("aria-controls", `${props.id}-menu`);
    createEffect(() => button.setAttribute("aria-expanded", String(open())));
    let timer: ReturnType<typeof setTimeout> | undefined;
    /** The click at the end of a hold isn't one. */
    let held = false;
    // A long press on a touch screen is a hold and a right-click at once.
    let opening = false;
    const openIt = async () => {
      if (open() || opening || button.disabled) return;
      opening = true;
      try {
        watch();
        await props.ready?.();
        show();
      } finally {
        opening = false;
      }
    };
    const release = () => clearTimeout(timer);
    const listen = new AbortController();
    const on = <K extends keyof HTMLElementEventMap>(type: K, run: (event: HTMLElementEventMap[K]) => void, capture = false) =>
      button.addEventListener(type, run, { signal: listen.signal, capture });
    on("pointerdown", (event) => {
      held = false;
      release();
      if (event.button !== 0) return;
      timer = setTimeout(() => {
        held = true;
        void openIt();
      }, HOLD_MS);
    });
    for (const type of ["pointerup", "pointerleave", "pointercancel"] as const) on(type, release);
    on("click", (event) => {
      // A key's click (detail 0) is one, also after a hold that was let go elsewhere.
      if (held && event.detail > 0) event.stopImmediatePropagation();
      else close(false);
      held = false;
    }, true);
    on("contextmenu", (event) => {
      event.preventDefault();
      release();
      void openIt();
    });
    on("keydown", (event) => {
      if (event.key !== "ArrowDown") return;
      event.preventDefault();
      event.stopPropagation();
      void openIt();
    });
    onCleanup(() => {
      release();
      listen.abort();
    });
  }
  if (props.held) hold(props.held);

  function choose(item: MenuItem): void {
    if (item.disabled) return;
    close(true);
    item.run();
  }

  const itemProps = (entry: MenuItem) => ({
    role: entry.checked === undefined ? ("menuitem" as const) : ("menuitemradio" as const),
    "aria-checked": entry.checked,
    "aria-disabled": entry.disabled,
    tabindex: "-1" as const,
    "data-item": entry.id,
    onClick: () => choose(entry),
  });

  const list = () => (
    <ul ref={menu} id={`${props.id}-menu`} class="popup-menu" classList={{ "popup-overlay": props.overlay }} role="menu" aria-label={props.label} tabindex="-1" style={style()} onKeyDown={keydown} onFocusIn={(event) => (focusedId = (event.target as HTMLElement).closest(".menu-row")?.querySelector<HTMLElement>("[data-item]")?.dataset["item"] ?? (event.target as HTMLElement).dataset["item"])}>
      <For each={props.entries()}>
        {(entry) =>
          entry === "separator" ? (
            <li role="separator" />
          ) : "heading" in entry ? (
            <li role="presentation" class="menu-heading">
              {entry.heading}
            </li>
          ) : entry.remove ? (
            <li role="none" class="menu-row">
              <div {...itemProps(entry)} title={entry.label}>
                <ItemText entry={entry} />
              </div>
              <button type="button" role="menuitem" class="menu-remove" tabindex="-1" aria-label={entry.remove.label} title={entry.remove.label} onClick={() => (close(true), entry.remove?.run())}>
                <Icon name="x" />
              </button>
            </li>
          ) : (
            <li {...itemProps(entry)}>
              <ItemText entry={entry} />
            </li>
          )
        }
      </For>
    </ul>
  );

  return (
    <>
      <Show when={!props.held}>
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
      </Show>
      <Show when={open()}>
        <Show when={props.overlay} fallback={list()}>
          <Portal mount={button.ownerDocument.body}>{list()}</Portal>
        </Show>
      </Show>
    </>
  );
}

/** What an item shows: the check, its picture, its text and its key. */
function ItemText(props: { entry: MenuItem }): JSX.Element {
  return (
    <>
      <span class="menu-check" aria-hidden="true">
        {props.entry.checked ? "✓" : ""}
      </span>
      <Show when={props.entry.icon}>{(icon) => <Icon name={icon()} />}</Show>
      <span class="menu-label">
        {props.entry.label}
        <Show when={props.entry.note}>
          <span class="menu-note">{props.entry.note}</span>
        </Show>
      </span>
      <Show when={props.entry.key}>
        <kbd>{props.entry.key}</kbd>
      </Show>
    </>
  );
}
