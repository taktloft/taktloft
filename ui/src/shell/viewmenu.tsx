// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The toolbar's View menu: show and hide the panels, move the panel used last to an edge,
// float it or open it in its own window, and bring the default layout back. This is the
// keyboard (and screen reader) way to do what dragging a tab does.

import type { DockviewGroupPanel } from "dockview-core";
import { createSignal, For, onCleanup, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { Icon } from "../icon";
import { m } from "../i18n";
import { isSide } from "./areas";
import type { Dock, Place } from "./dock";
import type { LayoutControl } from "./layoutmode";
import type { LayoutMemory } from "./memory";
import { setSetting, settingValue } from "../app/settings";
import { menuPosition } from "../menuposition";
import { shortcutLabel } from "../shortcuts";
import { canPopout } from "./popout";
import { type DockEdge, panelDefinition, panelDefinitions } from "./registry";
import { asQuick } from "../messagestack";

export interface ViewMenuProps {
  dock: Dock;
  app: AppStore;
  layout: LayoutControl;
  /** The personal default layout and the layouts of the songs (#350). */
  memory: LayoutMemory;
}

export function ViewMenu(props: ViewMenuProps) {
  const [open, setOpen] = createSignal(false);
  const [position, setPosition] = createSignal({ left: 0, top: 0, maxHeight: 0 });
  // Bumped when panels are shown, hidden or moved, so the checkmarks follow.
  const [tick, setTick] = createSignal(0);
  let button!: HTMLButtonElement;
  let menu: HTMLUListElement | undefined;

  const stop = props.dock.onChange(() => setTick((t) => t + 1));
  onCleanup(stop);

  const entries = () => [
    ...(menu?.querySelectorAll<HTMLElement>('[role^="menuitem"]:not([aria-disabled="true"])') ?? []),
  ];
  /** The panel "Move to" applies to: the one used last. */
  const target = () => {
    tick();
    return props.dock.lastPanel();
  };
  const targetTitle = () => {
    const id = target();
    return id ? (panelDefinition(id)?.title() ?? id) : "";
  };
  const checked = (id: string) => {
    tick();
    return props.dock.api.getPanel(id) !== undefined;
  };

  function show(): void {
    // Fixed position: the toolbar clips what overflows it, and it is zoomed (the interface
    // size setting): the coordinates of a fixed child are in its units.
    const rect = button.getBoundingClientRect();
    const zoom = Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
    setPosition(menuPosition(rect, zoom));
    setOpen(true);
    queueMicrotask(() => (entries()[0] ?? menu)?.focus());
  }

  function close(focusButton: boolean): void {
    setOpen(false);
    if (focusButton) button.focus();
  }

  const outside = (event: MouseEvent) => {
    if (open() && !menu?.contains(event.target as Node) && !button.contains(event.target as Node)) close(false);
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
        if (at >= 0) list[at].click();
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  function toggle(id: string): void {
    close(false);
    // In the focus layout every panel is out of sight: choosing one brings the Desk back with it.
    if (props.dock.api.getPanel(id) && props.layout.mode() === "desk") {
      props.dock.hide(id);
      props.app.actions.focusScore();
    } else {
      props.dock.show(id, true);
    }
  }

  function moveTo(place: Place | "window"): void {
    const id = target();
    close(false);
    if (!id) return;
    if (place === "window") void props.dock.popout(id);
    else props.dock.moveTo(id, place);
  }

  /** The separate windows the panel used last could move into (not its own). */
  const windows = () => {
    tick();
    const id = target();
    const own = id ? props.dock.api.getPanel(id)?.group.element.ownerDocument : undefined;
    return props.dock.windows().filter((win) => (props.dock.api.getGroup(win.id) as DockviewGroupPanel | undefined)?.element.ownerDocument !== own);
  };

  function moveToWindow(win: string): void {
    const id = target();
    close(false);
    if (id) props.dock.moveToWindow(id, win);
  }

  /** The area of the panel "Move to" applies to, if it is docked beside the score. */
  const areaEdge = (): DockEdge | null => {
    const id = target();
    const place = id ? props.dock.placeOf(id) : null;
    return place === "left" || place === "right" || place === "top" || place === "bottom" ? place : null;
  };

  function toggleWhole(edge: DockEdge): void {
    close(false);
    props.dock.setAreaWhole(edge, !props.dock.areaWhole(edge));
  }

  function toggleLayout(): void {
    close(false);
    props.layout.toggle();
    props.app.actions.focusScore();
  }

  function toggleTrackHeaders(): void {
    close(false);
    setSetting("trackHeaders", !settingValue<boolean>("trackHeaders"));
    props.app.actions.focusScore();
  }

  function reset(): void {
    close(false);
    if (props.memory.reset() === "personal") props.app.actions.showMessage(m.layoutResetPersonalDone(), asQuick);
    props.app.actions.focusScore();
  }

  function saveDefault(): void {
    close(false);
    props.memory.saveAsDefault();
    setTick((t) => t + 1);
    props.app.actions.showMessage(m.layoutSaveDefaultDone(), asQuick);
    props.app.actions.focusScore();
  }

  function forgetDefault(): void {
    close(false);
    props.memory.forgetDefault();
    setTick((t) => t + 1);
    props.app.actions.showMessage(m.layoutForgetDefaultDone(), asQuick);
    props.app.actions.focusScore();
  }

  /** Whether a personal default is saved (read again when the menu opens). */
  const hasDefault = () => {
    tick();
    open();
    return props.memory.hasDefault();
  };

  const moves: Array<{ place: Place | "window"; label: () => string }> = [
    { place: "left", label: () => m.panelMoveLeft() },
    { place: "right", label: () => m.panelMoveRight() },
    { place: "bottom", label: () => m.panelMoveBottom() },
    { place: "top", label: () => m.panelMoveTop() },
    { place: "float", label: () => m.panelFloat() },
  ];
  if (canPopout(props.app.transport)) moves.push({ place: "window", label: () => m.panelPopout() });

  return (
    <>
      <button
        type="button"
        id="view-menu-button"
        ref={button}
        title={m.viewMenuTooltip()}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-controls="view-menu"
        onClick={() => (open() ? close(false) : show())}
      >
        <Icon name="layout-grid" />
        <span class="button-label">{m.viewMenu()}</span>
      </button>
      <Show when={open()}>
        <ul
          ref={menu}
          id="view-menu"
          class="popup-menu"
          role="menu"
          aria-label={m.viewMenuTooltip()}
          tabindex="-1"
          style={{ left: `${position().left}px`, top: `${position().top}px`, "max-height": `${position().maxHeight}px` }}
          onKeyDown={keydown}
        >
          <li
            role="menuitemcheckbox"
            aria-checked={props.layout.mode() === "focus"}
            tabindex="-1"
            data-action="focus-layout"
            onClick={toggleLayout}
          >
            <span class="menu-check" aria-hidden="true">
              {props.layout.mode() === "focus" ? "✓" : ""}
            </span>
            <span class="menu-label">{m.layoutFocusMenu()}</span>
            <kbd>{shortcutLabel("focusLayout")}</kbd>
          </li>
          <li
            role="menuitemcheckbox"
            aria-checked={settingValue<boolean>("trackHeaders")}
            tabindex="-1"
            data-action="track-headers"
            onClick={toggleTrackHeaders}
          >
            <span class="menu-check" aria-hidden="true">
              {settingValue<boolean>("trackHeaders") ? "✓" : ""}
            </span>
            <span class="menu-label">{m.trackHeadersMenu()}</span>
          </li>
          <li role="separator" />
          <For each={panelDefinitions()}>
            {(def) => (
              <li
                role="menuitemcheckbox"
                aria-checked={checked(def.id) && props.layout.mode() === "desk"}
                tabindex="-1"
                data-panel={def.id}
                onClick={() => toggle(def.id)}
              >
                <span class="menu-check" aria-hidden="true">
                  {checked(def.id) && props.layout.mode() === "desk" ? "✓" : ""}
                </span>
                <span class="menu-label">{def.title()}</span>
                <Show when={def.shortcut && shortcutLabel(def.shortcut)}>
                  <kbd>{shortcutLabel(def.shortcut!)}</kbd>
                </Show>
              </li>
            )}
          </For>
          <li role="separator" />
          <Show when={target()}>
            <li role="presentation" class="menu-heading">
              {m.panelMoveTo({ panel: targetTitle() })}
            </li>
            <For each={moves}>
              {(move) => (
                <li role="menuitem" tabindex="-1" data-move={move.place} onClick={() => moveTo(move.place)}>
                  <span class="menu-check" aria-hidden="true" />
                  <span class="menu-label">{move.label()}</span>
                </li>
              )}
            </For>
            <For each={windows()}>
              {(win) => (
                <li role="menuitem" tabindex="-1" data-move-window={win.id} onClick={() => moveToWindow(win.id)}>
                  <span class="menu-check" aria-hidden="true" />
                  <span class="menu-label">{m.panelMoveToWindow({ panels: win.title })}</span>
                </li>
              )}
            </For>
            <Show when={areaEdge()}>
              {(edge) => (
                <li
                  role="menuitemcheckbox"
                  aria-checked={props.dock.areaWhole(edge())}
                  tabindex="-1"
                  data-action="area-whole"
                  onClick={() => toggleWhole(edge())}
                >
                  <span class="menu-check" aria-hidden="true">
                    {props.dock.areaWhole(edge()) ? "✓" : ""}
                  </span>
                  <span class="menu-label">{isSide(edge()) ? m.areaWholeHeight() : m.areaWholeWidth()}</span>
                </li>
              )}
            </Show>
            <li role="separator" />
          </Show>
          <li role="menuitem" tabindex="-1" data-action="reset" onClick={reset}>
            <span class="menu-check" aria-hidden="true" />
            <span class="menu-label">{m.layoutReset()}</span>
          </li>
          <li role="menuitem" tabindex="-1" data-action="save-default" onClick={saveDefault}>
            <span class="menu-check" aria-hidden="true" />
            <span class="menu-label">{m.layoutSaveDefault()}</span>
          </li>
          <Show when={hasDefault()}>
            <li role="menuitem" tabindex="-1" data-action="forget-default" onClick={forgetDefault}>
              <span class="menu-check" aria-hidden="true" />
              <span class="menu-label">{m.layoutForgetDefault()}</span>
            </li>
          </Show>
        </ul>
      </Show>
    </>
  );
}
