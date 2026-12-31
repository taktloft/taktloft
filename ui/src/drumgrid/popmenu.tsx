// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A menu of the drum grid (the triplet choices, the selection's fills and shapes), at a point in
// the window. The arrows choose, Enter picks, an item's key too; Escape, Tab or a click elsewhere closes.

import { For, Show, onCleanup, onMount } from "solid-js";
import { Portal } from "solid-js/web";
import { Icon } from "../icon";

export interface MenuItem {
  id: string;
  label: string;
  /** The key that picks it, shown beside it. */
  key?: string;
  /** Whether it is the current choice (a menu of choices). */
  checked?: boolean;
  separated?: boolean;
}

export function PopMenu(props: {
  doc: Document;
  label: string;
  at: { x: number; y: number };
  /** The button that opened it: a press on it closes the menu by its own click. */
  anchor?: Element | undefined;
  items: MenuItem[];
  onPick: (id: string) => void;
  /** `outside`: by a press elsewhere, which has the focus then. */
  onClose: (outside?: boolean) => void;
}) {
  let element!: HTMLDivElement;
  const zoom = () => Number(getComputedStyle(props.doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const view = () => props.doc.defaultView ?? window;
  /** Within the window, whatever the interface size. */
  const style = () => ({
    left: `${Math.max(4, Math.min(props.at.x, view().innerWidth - 232 * zoom() - 4)) / zoom()}px`,
    top: `${Math.max(4, Math.min(props.at.y, view().innerHeight - (props.items.length * 26 + 24) * zoom())) / zoom()}px`,
  });
  const outside = (event: MouseEvent) => {
    const target = event.target as Node;
    if (!element.contains(target) && !props.anchor?.contains(target)) props.onClose(true);
  };
  onMount(() => {
    props.doc.addEventListener("mousedown", outside);
    (element.querySelector<HTMLElement>("[aria-checked=true]") ?? element.querySelector<HTMLElement>("button"))?.focus();
  });
  onCleanup(() => props.doc.removeEventListener("mousedown", outside));
  function onKeyDown(event: KeyboardEvent): void {
    const buttons = [...element.querySelectorAll<HTMLElement>("button")];
    const at = buttons.indexOf(props.doc.activeElement as HTMLElement);
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
    const keyed = plain && props.items.find((item) => item.key?.toLowerCase() === event.key.toLowerCase());
    if (event.key === "Escape" || event.key === "Tab") props.onClose();
    else if (event.key === "ArrowDown") buttons[Math.min(buttons.length - 1, at + 1)]?.focus();
    else if (event.key === "ArrowUp") buttons[Math.max(0, at - 1)]?.focus();
    else if (keyed) props.onPick(keyed.id);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
  return (
    <Portal mount={props.doc.body}>
      <div ref={element} class="drumgrid-menu" role="menu" aria-label={props.label} style={style()} onKeyDown={onKeyDown}>
        <For each={props.items}>
          {(item) => (
            <>
              <Show when={item.separated}>
                <div class="drumgrid-menu-sep" role="separator" />
              </Show>
              <button
                type="button"
                class="drumgrid-menu-item"
                role={item.checked === undefined ? "menuitem" : "menuitemradio"}
                aria-checked={item.checked}
                data-id={item.id}
                onClick={() => props.onPick(item.id)}
              >
                <Show when={item.checked !== undefined}>
                  <span class="drumgrid-menu-check">
                    <Show when={item.checked}>
                      <Icon name="check" />
                    </Show>
                  </span>
                </Show>
                {item.label}
                <Show when={item.key}>
                  <kbd>{item.key}</kbd>
                </Show>
              </button>
            </>
          )}
        </For>
      </div>
    </Portal>
  );
}
