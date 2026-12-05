// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The triplet menu.

import { For, Show, onCleanup, onMount } from "solid-js";
import { Portal } from "solid-js/web";
import { m } from "../i18n";
import { Icon } from "../icon";

/** The choices for the beats the triplet command acts on (issue #338, point 8): eighth
 * triplets (3, also `T`), 16th triplets (6), or straight; the current one checked (none when
 * the beats differ). Opened by the toolbar's "Triplet" and as the grid's context menu, at
 * `at` (px in the window). The arrows choose, Enter picks, Escape or a click elsewhere closes. */
export function TripletMenu(props: {
  doc: Document;
  at: { x: number; y: number };
  /** The button that opened it: a press on it closes the menu by its own click. */
  anchor?: HTMLElement;
  current: number | null;
  straight: number;
  onPick: (division: number) => void;
  onClose: () => void;
}) {
  const zoom = Number(getComputedStyle(props.doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const view = props.doc.defaultView ?? window;
  const width = 232 * zoom;
  const style = {
    left: `${Math.max(4, Math.min(props.at.x, view.innerWidth - width - 4)) / zoom}px`,
    top: `${Math.min(props.at.y, view.innerHeight - 120 * zoom) / zoom}px`,
  };
  const items = [
    { division: 3, label: () => m.drumGridEighthTriplets(), key: "T" },
    { division: 6, label: () => m.drumGridSixteenthTriplets(), key: "" },
    { division: 0, label: () => m.drumGridStraightBeat({ n: props.straight / 4 }), key: "" },
  ];
  let element!: HTMLDivElement;
  const outside = (event: MouseEvent) => {
    const target = event.target as Node;
    if (!element.contains(target) && !props.anchor?.contains(target)) props.onClose();
  };
  onMount(() => {
    props.doc.addEventListener("mousedown", outside);
    (element.querySelector<HTMLElement>("[aria-checked=true]") ?? element.querySelector<HTMLElement>("button"))?.focus();
  });
  onCleanup(() => props.doc.removeEventListener("mousedown", outside));
  function onKeyDown(event: KeyboardEvent): void {
    const buttons = [...element.querySelectorAll<HTMLElement>("button")];
    const at = buttons.indexOf(props.doc.activeElement as HTMLElement);
    if (event.key === "Escape") props.onClose();
    else if (event.key === "ArrowDown") buttons[Math.min(buttons.length - 1, at + 1)]?.focus();
    else if (event.key === "ArrowUp") buttons[Math.max(0, at - 1)]?.focus();
    else if (event.key.toLowerCase() === "t" && !event.ctrlKey && !event.metaKey && !event.altKey) props.onPick(props.current === 3 || props.current === 6 ? 0 : 3);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
  return (
    <Portal mount={props.doc.body}>
      <div ref={element} class="drumgrid-menu" role="menu" aria-label={m.drumGridTriplet()} style={style} onKeyDown={onKeyDown}>
        <For each={items}>
          {(item) => (
            <>
              <Show when={item.division === 0}>
                <div class="drumgrid-menu-sep" role="separator" />
              </Show>
              <button
                type="button"
                class="drumgrid-menu-item"
                role="menuitemradio"
                aria-checked={props.current === item.division}
                data-division={item.division}
                onClick={() => props.onPick(item.division)}
              >
                <span class="drumgrid-menu-check">
                  <Show when={props.current === item.division}>
                    <Icon name="check" />
                  </Show>
                </span>
                {item.label()}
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
