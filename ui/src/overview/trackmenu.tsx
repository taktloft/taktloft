// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The context menu of a track's name in the track overview (#575): add a track below or above
// it, move it up or down, change its instrument, remove it. The arrows choose, Enter does it,
// Escape or a click elsewhere closes. An action that makes no sense is dimmed and can't be
// chosen: the first track can't move up, the last can't move down, the only track stays.

import { For, onCleanup, onMount } from "solid-js";
import { Portal } from "solid-js/web";
import { m } from "../i18n";
import { TRACK_ACTIONS, type TrackAction, trackActionDisabled } from "../widgets/edit/trackactions";

export function TrackMenu(props: {
  doc: Document;
  /** Where it opens, in px of the window. */
  at: { x: number; y: number };
  /** The track it is for (0-based) and how many tracks there are. */
  track: number;
  count: number;
  /** The track's name, for the screen reader. */
  name: string;
  onPick: (action: TrackAction) => void;
  onClose: () => void;
}) {
  const zoom = Number(getComputedStyle(props.doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const view = props.doc.defaultView ?? window;
  const style = {
    left: `${Math.max(4, Math.min(props.at.x, view.innerWidth - 240 * zoom - 4)) / zoom}px`,
    top: `${Math.max(4, Math.min(props.at.y, view.innerHeight - 190 * zoom)) / zoom}px`,
  };
  let element!: HTMLDivElement;
  const outside = (event: Event) => {
    if (!element.contains(event.target as Node)) props.onClose();
  };
  onMount(() => {
    props.doc.addEventListener("mousedown", outside, true);
    props.doc.addEventListener("contextmenu", outside, true);
    view.addEventListener("blur", props.onClose);
    element.querySelector<HTMLElement>("button:not(:disabled)")?.focus();
  });
  onCleanup(() => {
    props.doc.removeEventListener("mousedown", outside, true);
    props.doc.removeEventListener("contextmenu", outside, true);
    view.removeEventListener("blur", props.onClose);
  });
  function onKeyDown(event: KeyboardEvent): void {
    const buttons = [...element.querySelectorAll<HTMLElement>("button:not(:disabled)")];
    const at = buttons.indexOf(props.doc.activeElement as HTMLElement);
    if (event.key === "Escape") props.onClose();
    else if (event.key === "ArrowDown") buttons[(at + 1) % buttons.length]?.focus();
    else if (event.key === "ArrowUp") buttons[(at - 1 + buttons.length) % buttons.length]?.focus();
    else if (event.key === "Home") buttons[0]?.focus();
    else if (event.key === "End") buttons[buttons.length - 1]?.focus();
    else if (event.key === "Tab") props.onClose();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
  return (
    <Portal mount={props.doc.body}>
      <div ref={element} class="ov-menu" role="menu" aria-label={`${m.trackActionsMenu()}: ${props.name}`} style={style} onKeyDown={onKeyDown}>
        <For each={TRACK_ACTIONS}>
          {(action, index) => (
            <>
              {/* Change instrument and Remove are apart from the position actions. */}
              {action.id === "changeInstrument" && <div class="ov-menu-sep" role="separator" />}
              <button
                type="button"
                class="ov-menu-item"
                classList={{ danger: action.id === "remove" }}
                role="menuitem"
                data-action={action.id}
                data-index={index()}
                disabled={trackActionDisabled(action.id, props.track, props.count)}
                onClick={() => props.onPick(action.id)}
              >
                {action.label()}
              </button>
            </>
          )}
        </For>
      </div>
    </Portal>
  );
}
