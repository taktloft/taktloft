// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The dock: the workspace is a dockview (docking, tabbing, floating groups, pop-out windows)
// with the score in the centre and the registered panels around it. The score is a panel too
// (id "score", no tab header, nothing can be dropped onto its centre, never floated or
// popped out), so the one canvas lives in one place for good.
//
// Keyboard access to everything dragging can do is ours, because dockview's own keyboard
// navigation is part of its paid modules: the View menu (viewmenu.tsx), the function keys
// (commands.ts) and "Move to" in the View menu, which docks, floats or pops out the panel
// last used, or moves it into a separate window that is open.
//
// Where a dragged panel may be dropped, and tearing a panel off into a window of its own, is in
// dockdrop.ts; resizing two splits at once where they meet is in corners.ts.

import "dockview/dist/styles/dockview.css";
import "./dock.css";
import {
  type ContextMenuItem,
  createDockview,
  type DockviewApi,
  type DockviewGroupPanel,
  type DockviewMessages,
  type IContentRenderer,
  type IDockviewPanel,
} from "dockview-core";
import { createComponent, createSignal } from "solid-js";
import { render } from "solid-js/web";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { type AreaOrder, DEFAULT_ORDER, isSide, isWhole, normalizeOrder, withWhole } from "./areas";
import { arrangeAreas } from "./arrange";
import { areaMinimum } from "./room";
import { keepFloatsInside } from "./floatfit";
import { floatSize, watchFloatSizes } from "./floatsize";
import { createSheet } from "./sheet";
import { attachCorners } from "./corners";
import { areaGroups, type DropRules, type DropSource, dropAllowed, watchDragOut } from "./dockdrop";
import {
  clearSavedLayout,
  type DockLayout,
  restoreFrom,
  restoreLayout,
  savedLayoutOutdated,
  saveLayoutOnChange,
  showPanelGroups,
} from "./layout";
import type { Dock, Place } from "./docktypes";
import { canPopout, popoutPanel, watchPopouts } from "./popout";
import {
  type DockEdge,
  type PanelDefinition,
  type PanelHandle,
  panelDefinition,
  panelDefinitions,
  SCORE_ID,
} from "./registry";

import { asQuick } from "../messagestack";

export { SCORE_ID };

export type { Dock, Place } from "./docktypes";

export interface DockOptions {
  /** Panels left out of the first default layout (a saved layout wins). */
  initiallyHidden?: string[];
}

const FOCUSABLE =
  '[data-autofocus], [tabindex]:not([tabindex="-1"]), button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled)';

const DIRECTION = { left: "left", right: "right", top: "above", bottom: "below" } as const;

/** In the default layout the score keeps at least this share of the dock's width and height. */
const SCORE_SHARE = 0.4;
/** The bottom area's height for the mixer (CSS pixels): compact strips with long faders. */
const MIXER_HEIGHT = 420;

/** Panels the app has, the score included; a saved layout may hold others (older, newer). */
const knownPanel = (id: string) => panelDefinition(id) !== undefined || id === SCORE_ID;
/** A panel's title in the current language (a restored layout carries the saved one). */
const panelTitle = (id: string) => (id === SCORE_ID ? m.panelScore() : panelDefinition(id)?.title());

function uiZoom(): number {
  return Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
}

export function createDock(host: HTMLElement, app: AppStore, options: DockOptions = {}): Dock {
  const canvas = document.getElementById("score") as HTMLCanvasElement;
  const dropOverlay = document.getElementById("drop-overlay") as HTMLElement;
  const holder = document.getElementById("score-holder");
  const scoreExtras = ["score-scroll-x", "score-scroll-y", "follow-playback", "track-headers-host", "no-webgl", "countdown"]
    .map((id) => document.getElementById(id))
    .filter((element) => element !== null);
  const elements = new Map<string, HTMLElement>();
  const places = new Map<string, Place>();
  const unavailable = new Set<string>();
  const listeners = new Set<() => void>();
  let last: string | null = null;
  let api!: DockviewApi;
  let focusLayout = false;
  /** The compact layout (#647): the panel in the sheet, where its element came from, and
   *  whether it was added for the sheet (it goes again when the sheet closes). */
  let compact = false;
  let sheetPanel: string | null = null;
  let sheetHome: HTMLElement | null = null;
  let sheetAdded = false;
  /** The tab that was in front in the sheet panel's area: in front again when the sheet closes. */
  let sheetFront: IDockviewPanel | undefined;
  /** How the areas around the score nest, the outermost first (areas.ts, #522). */
  let order: AreaOrder = DEFAULT_ORDER;
  let saveLayout: () => void = () => undefined;
  const leaveFocus = new Set<() => void>();

  /** Hides (focus layout) or shows every docked group but the score's. A group without a panel
   *  stays hidden: dockview keeps the old place of a panel that is in a window of its own as
   *  an empty, hidden group (#531). */
  function applyFocusLayout(): void {
    const score = scoreGroup();
    for (const group of api.groups) {
      if (group === score || group.api.location.type !== "grid") continue;
      const show = !focusLayout && !compact && group.panels.length > 0;
      if (group.api.isVisible !== show) group.api.setVisible(show);
      // dockview keeps a hidden group's content at no size, not out of reach of the keyboard.
      group.element.inert = !show;
    }
  }

  /** A panel is about to be shown: the focus layout ends (the panels come back). */
  function endFocusLayout(): void {
    if (focusLayout) for (const fn of [...leaveFocus]) fn();
  }

  const notify = () => listeners.forEach((fn) => fn());

  /** Where panel `id` shows its own header buttons: beside its tab, or at the top of the sheet. */
  function headerSlot(id: string): HTMLElement | null {
    if (!dock.isVisible(id)) return null;
    if (sheetPanel === id) return sheet.actions;
    return api.getPanel(id)?.group.element.querySelector<HTMLElement>(".dv-right-actions-container") ?? null;
  }

  function handleOf(id: string): PanelHandle & { dispose: () => void } {
    const [header, setHeader] = createSignal<HTMLElement | null>(null);
    const update = () => void setHeader(() => headerSlot(id));
    listeners.add(update);
    // The dock isn't laid out yet while a panel is being made.
    queueMicrotask(update);
    return {
      header,
      dispose: () => listeners.delete(update),
      id,
      window: () => api.getPanel(id)?.api.getWindow() ?? window,
      visible: () => dock.isVisible(id),
      focus: () => dock.show(id, true),
      close: () => dock.hide(id),
      setTitle: (title) => api.getPanel(id)?.setTitle(title),
    };
  }

  function panelElement(id: string, title: string): HTMLElement {
    const element = document.createElement("section");
    element.className = "tl-panel";
    element.dataset.panel = id;
    // So a panel without a control (the empty palette) can still take the focus.
    element.tabIndex = -1;
    element.setAttribute("aria-label", title);
    elements.set(id, element);
    return element;
  }

  function createContent(id: string, name: string): IContentRenderer {
    if (name === SCORE_ID) {
      const element = panelElement(id, m.panelScore());
      // The canvas and what is drawn over it (drop overlay, scrollbars, follow button).
      element.append(canvas, dropOverlay, ...scoreExtras);
      return { element, init: () => undefined };
    }
    const def = panelDefinition(name);
    if (!def) {
      unavailable.add(id);
      const element = panelElement(id, m.panelUnavailable());
      element.textContent = m.panelUnavailable();
      return { element, init: () => undefined };
    }
    const element = panelElement(id, def.title());
    element.addEventListener("focusin", () => {
      last = id;
    });
    // Escape in any panel goes back to the score, unless a control inside used it.
    element.addEventListener("keydown", (event) => {
      const tag = (event.target as Element).tagName;
      if (event.key !== "Escape" || event.defaultPrevented || tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
      event.preventDefault();
      if (sheetPanel === id) closeSheet();
      app.actions.focusScore();
    });
    let dispose: (() => void) | undefined;
    return {
      element,
      init: () => {
        const panel = handleOf(id);
        const unmount = render(() => createComponent(def.component, { app, panel }), element);
        dispose = () => {
          panel.dispose();
          unmount();
        };
      },
      dispose: () => {
        dispose?.();
        elements.delete(id);
      },
    };
  }

  const messages: Partial<DockviewMessages> = {
    panelOpened: (title) => m.dockPanelOpened({ title }),
    panelClosed: (title) => m.dockPanelClosed({ title }),
    groupMaximized: (title) => m.dockGroupMaximized({ title }),
    groupRestored: (title) => m.dockGroupRestored({ title }),
    groupFloated: (title) => m.dockGroupFloated({ title }),
    groupDocked: (title) => m.dockGroupDocked({ title }),
    groupPoppedOut: (title) => m.dockGroupPoppedOut({ title }),
    closeTab: (title) => m.dockCloseTab({ title }),
    closeTabPlain: () => m.dockCloseTabPlain(),
  };

  function tabMenu(panel: IDockviewPanel): ContextMenuItem[] {
    if (panel.id === SCORE_ID) return [];
    const items: ContextMenuItem[] = [{ label: m.panelFloat(), action: () => dock.moveTo(panel.id, "float") }];
    if (canPopout(app.transport)) items.push({ label: m.panelPopout(), action: () => void dock.popout(panel.id) });
    for (const win of dock.windows()) {
      if (panel.group.api.location.type === "popout" && windowOf(panel.group) === win.id) continue;
      items.push({ label: m.panelMoveToWindow({ panels: win.title }), action: () => dock.moveToWindow(panel.id, win.id) });
    }
    const edge = edgeOf(panel.group);
    if (edge) {
      const whole = dock.areaWhole(edge);
      const label = isSide(edge) ? m.areaWholeHeight() : m.areaWholeWidth();
      items.push("separator", { label: whole ? `✓ ${label}` : label, action: () => dock.setAreaWhole(edge, !whole) });
    }
    items.push("separator", { label: m.panelHide({ panel: panel.title ?? panel.id }), action: () => dock.hide(panel.id) });
    return items;
  }

  api = createDockview(host, {
    createComponent: ({ id, name }) => createContent(id, name),
    theme: { name: "taktloft", className: "dockview-theme-taktloft", gap: 0, dndTabIndicator: "line" },
    // Relative, so it is same-origin under tauri://localhost and under the devserver.
    popoutUrl: "popout.html",
    messages,
    getTabContextMenuItems: ({ panel }) => tabMenu(panel),
  });

  // ---- Places ------------------------------------------------------------------------------

  const scorePanel = () => api.getPanel(SCORE_ID);
  const scoreGroup = () => scorePanel()?.group;

  /** Which edge of the score a group in the grid is at, from where it is on screen. */
  function edgeOf(group: DockviewGroupPanel): DockEdge | null {
    const score = scoreGroup();
    // Hidden groups (the place a panel in a window keeps, the focus layout) have no edge.
    if (!score || group === score || group.api.location.type !== "grid" || !group.api.isVisible) return null;
    const a = group.element.getBoundingClientRect();
    const s = score.element.getBoundingClientRect();
    const tolerance = 2;
    if (a.right <= s.left + tolerance) return "left";
    if (a.left >= s.right - tolerance) return "right";
    if (a.top >= s.bottom - tolerance) return "bottom";
    if (a.bottom <= s.top + tolerance) return "top";
    return null;
  }

  function placeOfPanel(panel: IDockviewPanel): Place | "window" | null {
    const type = panel.group.api.location.type;
    if (type === "floating") return "float";
    if (type === "popout") return "window";
    return edgeOf(panel.group);
  }

  function groupAtEdge(edge: DockEdge, except?: DockviewGroupPanel): DockviewGroupPanel | undefined {
    return api.groups.find((g) => g !== except && edgeOf(g) === edge);
  }

  /** Remembers where each shown panel is, for when it is hidden and shown again. */
  function rememberPlaces(): void {
    for (const panel of api.panels) {
      if (panel.id === SCORE_ID) continue;
      const place = placeOfPanel(panel);
      if (place && place !== "window") places.set(panel.id, place);
    }
  }

  /** Where a panel floats: offset from the others that float; a panel with a size of its own
   *  (`float`, the settings) in the middle of the dock, as large as fits. The size the user
   *  gave it wins. */
  function floatRect(def: PanelDefinition | undefined): { x: number; y: number; width: number; height: number } {
    const zoom = uiZoom();
    const slot = api.panels.filter((p) => p.group.api.location.type === "floating").length;
    const own = (def && floatSize(def.id)) ?? def?.float ?? { width: 360, height: 420 };
    const width = Math.min(own.width * zoom, host.clientWidth - 32);
    const height = Math.min(own.height * zoom, host.clientHeight - 32);
    if (!def?.float) return { x: 80 + slot * 24, y: 80 + slot * 24, width, height };
    return {
      x: Math.max(16, (host.clientWidth - width) / 2) + slot * 24,
      y: Math.max(16, (host.clientHeight - height) / 2) + slot * 24,
      width,
      height,
    };
  }

  function addAt(def: PanelDefinition, place: Place, known?: Map<DockEdge, DockviewGroupPanel>): IDockviewPanel {
    const zoom = uiZoom();
    const size = def.defaultSize * zoom;
    const base = { id: def.id, component: def.id, title: def.title() };
    if (place === "float") return api.addPanel({ ...base, floating: floatRect(def) });
    const horizontal = place === "left" || place === "right";
    const minimum = areaMinimum((def.minimumSize ?? 120) * zoom, horizontal ? host.clientWidth : host.clientHeight);
    const existing = known?.get(place) ?? (known ? undefined : groupAtEdge(place));
    const group = scoreGroup();
    if (!group) throw new Error("the score panel is missing");
    return api.addPanel({
      ...base,
      position: existing
        ? { referenceGroup: existing, direction: "within" }
        : { referenceGroup: group, direction: DIRECTION[place] },
      ...(horizontal ? { initialWidth: size, minimumWidth: minimum } : { initialHeight: size, minimumHeight: minimum }),
    });
  }

  function configureScore(): void {
    const group = scoreGroup();
    if (!group) return;
    group.header.hidden = true;
    // Locked: nothing is dropped onto the centre, panels only dock beside the score.
    group.locked = true;
  }

  let mixerSized = false;
  function defaultLayout(hidden: readonly string[] = []): void {
    mixerSized = false;
    api.clear();
    places.clear();
    order = DEFAULT_ORDER;
    api.addPanel({ id: SCORE_ID, component: SCORE_ID, title: m.panelScore(), renderer: "always" });
    const byEdge = new Map<DockEdge, DockviewGroupPanel>();
    // A panel added beside the score lands inside the areas that are there: the outermost
    // area goes first.
    const defs = panelDefinitions()
      .filter((def) => def.defaultVisible && !hidden.includes(def.id))
      .sort((a, b) => order.indexOf(a.defaultEdge) - order.indexOf(b.defaultEdge));
    for (const def of defs) {
      const first = !byEdge.has(def.defaultEdge);
      const panel = addAt(def, def.defaultEdge, byEdge);
      if (first) byEdge.set(def.defaultEdge, panel.group);
    }
    // The first panel of each edge is the one to see.
    for (const group of byEdge.values()) group.panels[0]?.api.setActive();
    configureScore();
    makeRoomForScore();
    scorePanel()?.api.setActive();
    rememberPlaces();
  }

  /**
   * The default sizes grow with the interface size: at 200 % in a small window they would leave
   * the score a sliver. Then the areas beside it shrink, in proportion and not below their
   * panels' minimum, until the score has `SCORE_SHARE` of the dock across and down.
   */
  function makeRoomForScore(): void {
    const score = scoreGroup();
    if (!score || host.clientWidth === 0) return;
    const axes = [
      { edges: ["left", "right"], room: host.clientWidth, length: (g: DockviewGroupPanel) => g.width },
      { edges: ["top", "bottom"], room: host.clientHeight, length: (g: DockviewGroupPanel) => g.height },
    ] as const;
    for (const axis of axes) {
      const sides = axis.edges.map((edge) => {
        const groups = api.groups.filter((g) => edgeOf(g) === edge);
        // Two groups in one area share its length across (stacked at the sides, side by
        // side at the top and bottom).
        return { groups, length: Math.max(0, ...groups.map(axis.length)) };
      });
      const taken = sides.reduce((sum, side) => sum + side.length, 0);
      const wanted = axis.room * (1 - SCORE_SHARE);
      if (taken <= wanted || taken === 0) continue;
      for (const side of sides) {
        const length = side.length * (wanted / taken);
        for (const group of side.groups) {
          group.api.setSize(axis.edges[0] === "left" ? { width: length } : { height: length });
        }
      }
    }
  }

  // ---- Separate windows ----------------------------------------------------------------------

  /** A separate window is named by the id of its first group. */
  function windowOf(group: DockviewGroupPanel): string | undefined {
    const doc = group.element.ownerDocument;
    return api.groups.find((g) => g.api.location.type === "popout" && g.element.ownerDocument === doc)?.id;
  }

  // ---- The areas keep their shape ------------------------------------------------------------

  /**
   * An area beside the score holds at most two panels (groups of tabs), stacked at the left and
   * right, side by side at the top and bottom. A layout saved before these rules can break
   * them: the extra panels become tabs of the area's first panel.
   */
  function enforceAreas(): void {
    const score = scoreGroup();
    if (!score || score.element.getBoundingClientRect().width === 0) return;
    for (const edge of ["left", "right", "top", "bottom"] as const) {
      const [first, ...others] = areaGroups(rules, edge);
      if (!first || others.length === 0) continue;
      const a = first.element.getBoundingClientRect();
      const keep = others.find((g) => {
        const b = g.element.getBoundingClientRect();
        const sameColumn = Math.min(a.right, b.right) - Math.max(a.left, b.left) > 4;
        const sameRow = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 4;
        return edge === "left" || edge === "right" ? sameColumn && !sameRow : sameRow && !sameColumn;
      });
      // Two at most: the first and one that sits the right way; the rest join the first.
      for (const group of others) {
        if (group !== keep) group.api.moveTo({ group: first, position: "center", skipSetActive: true });
      }
    }
  }

  /** A layout was put in place and dockview has measured it: the areas keep their shape and
   *  nest by their order. */
  function settleAreas(): void {
    enforceAreas();
    nestAreas();
  }

  // ---- The areas keep their size -------------------------------------------------------------

  type AreaSizes = Map<string, { edge: DockEdge; width: number; height: number }>;

  /** The size of every area beside the score, before a panel moves. */
  function areaSizes(): AreaSizes {
    const sizes: AreaSizes = new Map();
    for (const group of api.groups) {
      const edge = edgeOf(group);
      if (edge) sizes.set(group.id, { edge, width: group.width, height: group.height });
    }
    return sizes;
  }

  /**
   * After a panel moved: the areas that were there keep their width (left, right) or height
   * (top, bottom), and the score takes what is left or missing. Without this, dockview shares
   * the room of an area that went away equally between the score and the other areas. A new
   * area gets the size of the area that was at that edge, or its panel's default size.
   */
  function keepAreaSizes(before: AreaSizes): void {
    const zoom = uiZoom();
    for (let pass = 0; pass < 2; pass++) {
      for (const group of api.groups) {
        const edge = edgeOf(group);
        if (!edge) continue;
        let size: { width: number; height: number } | undefined;
        const was = before.get(group.id);
        if (was?.edge === edge) size = was;
        else size = [...before].find(([id, s]) => s.edge === edge && id !== group.id)?.[1];
        if (!size) {
          const def = panelDefinition(group.activePanel?.id ?? "");
          if (!def) continue;
          // The default size is a width for a panel made for the sides, a height for one made
          // for the top or bottom; across, a quarter of the dock at most.
          const sides = (e: DockEdge) => e === "left" || e === "right";
          let length = def.defaultSize * zoom;
          if (sides(def.defaultEdge) !== sides(edge)) {
            const room = sides(edge) ? host.clientWidth : host.clientHeight;
            length = Math.min(length, Math.max((def.minimumSize ?? 120) * zoom, room / 4));
          }
          size = { width: length, height: length };
        }
        if (edge === "left" || edge === "right") group.api.setSize({ width: size.width });
        else group.api.setSize({ height: size.height });
      }
    }
  }

  /** Runs a change of the layout and keeps the areas' sizes (`keepAreaSizes`). */
  function keepingSizes(change: () => void): void {
    const before = areaSizes();
    change();
    keepAreaSizes(before);
  }

  // ---- The areas nest by their order ---------------------------------------------------------

  /** Moves the areas that don't nest as `order` says (areas.ts, arrange.ts). Not in the focus
   *  layout (the groups are out of sight; they come back as they were) and not before dockview
   *  has measured the dock. */
  function nestAreas(): void {
    const score = scoreGroup();
    if (focusLayout || compact || !score || score.element.getBoundingClientRect().width === 0) return;
    arrangeAreas({ api, groupsAt: (edge) => areaGroups(rules, edge), keepingSizes }, order);
  }

  /**
   * dockview offers a right-click menu on tabs only. The empty part of a tab strip gets the
   * menu of the group's front tab: the event is handed to that tab, which opens its menu there.
   */
  function attachStripMenu(root: HTMLElement): void {
    root.addEventListener("contextmenu", (event) => {
      const target = event.target as Element | null;
      if (!event.isTrusted || !target?.closest(".dv-void-container")) return;
      const group = api.groups.find((g) => g.element.contains(target));
      if (!group || group === scoreGroup()) return;
      const tab =
        group.element.querySelector<HTMLElement>(".dv-tab.dv-active-tab") ?? group.element.querySelector<HTMLElement>(".dv-tab");
      if (!tab) return;
      event.preventDefault();
      const View = (tab.ownerDocument.defaultView ?? window) as typeof window;
      tab.dispatchEvent(
        new View.MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: event.clientX, clientY: event.clientY, view: View }),
      );
    });
  }

  // ---- Minimums follow the room (#647) -------------------------------------------------------

  /** An area's minimum is its front panel's, but never more than its share of the dock
   *  (room.ts): otherwise areas that ask for more than the dock has run past its edge. */
  const minimums = new WeakMap<DockviewGroupPanel, number>();
  function fitMinimums(): void {
    const zoom = uiZoom();
    for (const group of api.groups) {
      const edge = edgeOf(group);
      if (!edge) continue;
      const side = isSide(edge);
      const wanted = (panelDefinition(group.activePanel?.id ?? "")?.minimumSize ?? 120) * zoom;
      const minimum = Math.round(areaMinimum(wanted, side ? host.clientWidth : host.clientHeight));
      if (minimums.get(group) === minimum) continue;
      minimums.set(group, minimum);
      group.api.setConstraints(side ? { minimumWidth: minimum } : { minimumHeight: minimum });
    }
  }

  // ---- The sheet of the compact layout (#647) --------------------------------------------------

  watchFloatSizes(host, uiZoom, (box) => api.panels.filter((p) => box.contains(p.group.element)).map((p) => p.id));

  const sheet = createSheet(host, () => {
    closeSheet();
    app.actions.focusScore();
  });

  /** Shows panel `id` in the sheet. A panel in a window of its own stays there. */
  function openSheet(id: string): void {
    if (sheetPanel === id) return;
    closeSheet();
    let panel = api.getPanel(id);
    const def = panelDefinition(id);
    if (panel?.api.location.type === "popout" || (!panel && !def)) return;
    sheetAdded = !panel;
    sheetFront = panel?.group.activePanel;
    if (!panel && def) panel = addAt(def, places.get(id) ?? (def.float ? "float" : def.defaultEdge));
    panel?.api.setActive();
    applyFocusLayout();
    const element = elements.get(id);
    if (!panel || !element) return;
    sheetHome = element.parentElement;
    sheetPanel = id;
    sheet.show(element, panel.title ?? id);
    notify();
  }

  /** Puts the panel in the sheet back where it was (or away, if it was added for the sheet). */
  function closeSheet(): void {
    const id = sheetPanel;
    if (!id) return;
    sheetPanel = null;
    const panel = api.getPanel(id);
    const element = elements.get(id);
    // dockview shows the front panel of a group by keeping its element in the group: put it back.
    if (element && panel && sheetHome && panel.group.activePanel === panel) sheetHome.append(element);
    else element?.remove();
    sheet.hide();
    sheetHome = null;
    if (sheetAdded) panel?.api.close();
    else if (sheetFront && sheetFront !== panel && sheetFront.group === panel?.group) sheetFront.api.setActive();
    sheetAdded = false;
    sheetFront = undefined;
    notify();
  }

  // ---- The dock ----------------------------------------------------------------------------

  function focusFirst(id: string): void {
    const element = elements.get(id);
    if (!element) return;
    const target = element.querySelector<HTMLElement>("[data-autofocus]") ?? element.querySelector<HTMLElement>(FOCUSABLE);
    (target ?? element).focus();
  }

  const dock: Dock = {
    api,
    canvas,
    isVisible: (id) =>
      compact && api.getPanel(id)?.api.location.type !== "popout" ? sheetPanel === id : (api.getPanel(id)?.api.isVisible ?? false),
    toggle(id) {
      if (!api.getPanel(id) || !dock.isVisible(id)) {
        dock.show(id, true);
        return;
      }
      // Hidden wherever the focus is (#962); a focus in another panel stays there.
      const element = elements.get(id);
      const active = element?.ownerDocument.activeElement;
      const elsewhere = active?.closest(".tl-panel") && !element?.contains(active);
      dock.hide(id);
      // Taking a group away moves the others in the page, which drops the focus.
      if (elsewhere) (active as HTMLElement).focus({ preventScroll: true });
      else app.actions.focusScore();
    },
    show(id, focus = false) {
      endFocusLayout();
      if (compact && api.getPanel(id)?.api.location.type !== "popout") {
        openSheet(id);
        if (focus) dock.focusPanel(id);
        return;
      }
      const existing = api.getPanel(id);
      if (existing) {
        existing.api.setActive();
      } else {
        const def = panelDefinition(id);
        if (!def) return;
        addAt(def, places.get(id) ?? (def.float ? "float" : def.defaultEdge));
        nestAreas();
      }
      if (focus) dock.focusPanel(id);
    },
    hide(id) {
      if (sheetPanel === id) {
        closeSheet();
        return;
      }
      const panel = api.getPanel(id);
      if (!panel || id === SCORE_ID) return;
      rememberPlaces();
      keepingSizes(() => api.removePanel(panel));
    },
    moveTo(id, place) {
      endFocusLayout();
      const panel = api.getPanel(id);
      const score = scoreGroup();
      if (!panel || !score || id === SCORE_ID) return;
      if (place === "float") {
        if (panel.group.api.location.type !== "floating") api.addFloatingGroup(panel, floatRect(panelDefinition(id)));
      } else if (edgeOf(panel.group) !== place) {
        const existing = groupAtEdge(place, panel.group);
        keepingSizes(() => {
          if (existing) panel.api.moveTo({ group: existing, position: "center" });
          else panel.api.moveTo({ group: score, position: place });
        });
        nestAreas();
        // A tall mixer and a newly docked panel can squeeze the score to its minimum.
        if (score.height < 128 * uiZoom()) makeRoomForScore();
      }
      places.set(id, place);
      panel.api.setActive();
      dock.focusPanel(id);
    },
    async popout(id, at) {
      const before = areaSizes();
      await popoutPanel(dock, app, id, at);
      keepAreaSizes(before);
    },
    windows() {
      const named = new Map<string, string[]>();
      for (const group of api.groups) {
        const id = group.api.location.type === "popout" ? windowOf(group) : undefined;
        if (!id) continue;
        named.set(id, [...(named.get(id) ?? []), ...group.panels.map((p) => p.title ?? p.id)]);
      }
      return [...named].map(([id, titles]) => ({ id, title: titles.join(", ") }));
    },
    moveToWindow(id, win) {
      endFocusLayout();
      const panel = api.getPanel(id);
      const target = api.getGroup(win) as DockviewGroupPanel | undefined;
      if (!panel || !target || id === SCORE_ID || target.api.location.type !== "popout") return;
      if (panel.group !== target) panel.api.moveTo({ group: target, position: "center" });
      panel.api.setActive();
      dock.focusPanel(id);
    },
    reset() {
      endFocusLayout();
      clearSavedLayout();
      defaultLayout();
      app.actions.showMessage(m.layoutResetDone(), asQuick);
    },
    areaWhole: (edge) => isWhole(order, edge),
    setAreaWhole(edge, whole) {
      if (isWhole(order, edge) === whole) return;
      order = withWhole(order, edge, whole);
      nestAreas();
      saveLayout();
      notify();
    },
    layout() {
      const json: DockLayout = { ...api.toJSON(), areas: [...order] };
      if (focusLayout || compact) showPanelGroups(json);
      return json;
    },
    applyLayout(layout, endFocus = false) {
      if (endFocus) endFocusLayout();
      const wasFocus = focusLayout;
      if (!restoreFrom(api, layout, knownPanel, unavailable, panelTitle)) {
        defaultLayout();
      } else {
        order = normalizeOrder(layout.areas);
        configureScore();
        rememberPlaces();
        scorePanel()?.api.setActive();
        // Once dockview has measured the new layout.
        requestAnimationFrame(() => requestAnimationFrame(settleAreas));
      }
      // The new groups are shown; the focus layout hides them again.
      if (wasFocus || compact) applyFocusLayout();
      notify();
    },
    onChange(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    lastPanel: () => (last && api.getPanel(last) ? last : null),
    placeOf(id) {
      const panel = api.getPanel(id);
      return panel ? placeOfPanel(panel) : (places.get(id) ?? null);
    },
    elementOf: (id) => elements.get(id),
    setFocusLayout(on) {
      focusLayout = on;
      applyFocusLayout();
      // An area may have been set to use the whole width or height meanwhile.
      if (!on) nestAreas();
      notify();
    },
    isFocusLayout: () => focusLayout,
    setCompact(on) {
      if (compact === on) return;
      if (!on) closeSheet();
      compact = on;
      applyFocusLayout();
      if (!on) requestAnimationFrame(() => requestAnimationFrame(settleAreas));
      notify();
    },
    onLeaveFocus(fn) {
      leaveFocus.add(fn);
      return () => leaveFocus.delete(fn);
    },
    focusPanel(id) {
      focusFirst(id);
      // The panel may have been added or shown a moment ago.
      requestAnimationFrame(() => {
        const element = elements.get(id);
        // Only if nothing else has taken the focus meanwhile.
        const active = element?.ownerDocument.activeElement;
        if (element && (!active || active === element.ownerDocument.body)) focusFirst(id);
      });
    },
  };

  // ---- Drag and drop (dockdrop.ts) -----------------------------------------------------------

  const rules: DropRules = { api, scoreGroup, edgeOf };
  // Drops that break the rules show no overlay, and are refused should one get through.
  api.onWillShowOverlay((event) => {
    if (!dropAllowed(rules, event.kind, event.position, event.group, event.getData())) event.preventDefault();
  });
  let dropped = false;
  api.onWillDrop((event) => {
    dropped = true;
    const source: DropSource | undefined = event.getData();
    if (!dropAllowed(rules, event.kind, event.position, event.group, source)) {
      event.preventDefault();
      return;
    }
    // dockview moves the panel right after this, in the same event.
    const before = areaSizes();
    queueMicrotask(() => {
      keepAreaSizes(before);
      nestAreas();
    });
    // An edge of the score: into the area that is there already, as a tab (as "Move to").
    if (!source || source.viewId !== api.id || event.group !== scoreGroup() || event.position === "center") return;
    const edge = event.position as DockEdge;
    const from = api.getGroup(source.groupId) as DockviewGroupPanel | undefined;
    const leaves = from && (source.panelId === null || from.panels.length <= 1) ? from : undefined;
    const existing = areaGroups(rules, edge, leaves)[0];
    if (!existing || !from) return;
    event.preventDefault();
    if (source.panelId === null) {
      from.api.moveTo({ group: existing, position: "center" });
    } else {
      api.getPanel(source.panelId)?.api.moveTo({ group: existing, position: "center" });
      places.set(source.panelId, edge);
    }
  });
  // A tab (or a tab strip) dragged out of its window and not dropped in a Taktloft window: a window of its own.
  const tearOff = (source: { panelId: string | null; groupId: string }, at: { x: number; y: number }) => {
    const group = api.getGroup(source.groupId) as DockviewGroupPanel | undefined;
    const id = source.panelId ?? group?.activePanel?.id;
    if (!id || id === SCORE_ID || !canPopout(app.transport)) return;
    const before = areaSizes();
    void popoutPanel(dock, app, id, at, source.panelId === null).then(() => keepAreaSizes(before));
  };
  api.onWillDragPanel((event) => {
    dropped = false;
    watchDragOut(event.nativeEvent, { panelId: event.panel.id, groupId: event.panel.group.id }, () => dropped, tearOff);
  });
  api.onWillDragGroup((event) => {
    dropped = false;
    watchDragOut(event.nativeEvent, { panelId: null, groupId: event.group.id }, () => dropped, tearOff);
  });
  api.onDidLayoutChange(() => {
    // A panel that comes back from its window (the window was closed) docks into a hidden
    // group and shows it: in the focus layout it stays out of sight (#533).
    if (focusLayout || compact) applyFocusLayout();
    fitMinimums();
    notify();
  });
  api.onDidAddPanel((panel) => {
    // The X of a tab is dockview's own and closes through this: it keeps the sizes of the other
    // areas as every other way to hide a panel does (#784).
    if (panel.id !== SCORE_ID) panel.api.close = () => dock.hide(panel.id);
    notify();
  });
  api.onDidRemovePanel(notify);
  // The mixer shares the overview's short tab group. The first time it is in front there, in the
  // default layout, the group grows so that the faders have room; a size the user chose stays.
  function fitMixer() {
    const mixer = api.getPanel("mixer");
    const score = scoreGroup();
    if (mixerSized || !mixer?.api.isVisible || !score || !score.height) return;
    const edge = edgeOf(mixer.group);
    if (edge !== "bottom" && edge !== "top") return;
    mixerSized = true;
    const target = MIXER_HEIGHT * uiZoom();
    const available = mixer.group.height + score.height - Math.max(175, host.clientHeight * 0.26);
    const height = Math.min(target, available);
    if (height > mixer.group.height) mixer.group.api.setSize({ height });
  }
  api.onDidActivePanelChange((event) => {
    const id = event?.panel?.id;
    if (id && id !== SCORE_ID) last = id;
    notify();
    if (id === "mixer" && !mixerSized) requestAnimationFrame(fitMixer);
  });

  // ---- Start: the saved layout, or the default one -----------------------------------------

  const outdated = savedLayoutOutdated();
  const restored = restoreLayout(api, knownPanel, unavailable, panelTitle);
  if (restored) {
    order = normalizeOrder(restored.areas);
    mixerSized = true;
  } else {
    defaultLayout(options.initiallyHidden);
    // Said once the app is up (the message pop-ups are placed at the score).
    if (outdated) setTimeout(() => app.actions.showMessage(m.layoutUpgraded()), 0);
  }
  configureScore();
  // Once dockview has measured the restored layout.
  requestAnimationFrame(() => requestAnimationFrame(() => {
    settleAreas();
    fitMixer();
  }));
  // The score had been in a hidden holder; the dock owns it now.
  holder?.remove();
  attachCorners(api, host);
  attachStripMenu(host);
  api.onDidAddPopoutGroup(({ window: popup }) => {
    attachCorners(api, popup.document.body);
    attachStripMenu(popup.document.body);
  });
  saveLayout = saveLayoutOnChange(api, rememberPlaces, () => dock.layout());
  new ResizeObserver(() => fitMinimums()).observe(host);
  keepFloatsInside(api, host);
  watchPopouts(dock);
  notify();
  return dock;
}
