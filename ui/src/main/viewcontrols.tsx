// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// How the score is shown (#144): the toolbar's view dropdown, the zoom's menu, and the view
// each song is remembered with. The view is kept in the user's data, not in the song: choosing
// another one doesn't change the song.

import { createSignal } from "solid-js";
import { render } from "solid-js/web";
import type { AppStore } from "../app/store";
import { openPageStyle } from "../app/stylesheet";
import type { SessionState } from "../bridge/songs";
import type { Transport } from "../bridge/transport";
import { VIEW_MODES, type ViewMode } from "../bridge/viewmodes";
import { m } from "../i18n";
import { Icon, type IconName } from "../icon";
import { shortcutLabel } from "../shortcuts";
import type { ScoreView } from "../view";
import { MenuButton, type MenuEntry } from "../widgets/popupmenu";
import { FIRST_VIEW, ownZoom, refittedZoom, type SongView, songView, stillFitted, VIEW_KEY, viewAfter } from "./songdata";

const VIEWS: Record<ViewMode, { icon: IconName; label: () => string; short: () => string }> = {
  horizontal: { icon: "view-line", label: () => m.viewHorizontal(), short: () => m.viewShortHorizontal() },
  page: { icon: "view-scroll", label: () => m.viewPage(), short: () => m.viewShortPage() },
  pages: { icon: "view-pages", label: () => m.viewPages(), short: () => m.viewShortPages() },
  spread: { icon: "view-spread", label: () => m.viewSpread(), short: () => m.viewShortSpread() },
  grid: { icon: "layout-grid", label: () => m.viewGrid(), short: () => m.viewShortGrid() },
};

/** The commands of the views and the page zooms (keymap.json). */
export const VIEW_COMMANDS: Readonly<Record<string, ViewMode>> = {
  viewHorizontal: "horizontal",
  viewPage: "page",
  viewPages: "pages",
  viewSpread: "spread",
  viewGrid: "grid",
};

/** What has to fit into the view when the user chooses an arrangement of pages: they get
 *  smaller for it, never larger. */
const FIT: Partial<Record<ViewMode, "width" | "page" | "two">> = { pages: "width", spread: "page", grid: "two" };

/** The sizes the zoom's menu offers, in percent. */
const ZOOMS = [50, 75, 100, 150, 200];

export interface ViewControls {
  /** Shows the front song in another view and remembers it. */
  choose(mode: ViewMode): void;
  /** V: the horizontal line, or the view used last. */
  toggle(): void;
  /** The view of the song that comes to the front, before its first page is asked for. */
  adopt(state: SessionState | null): void;
  /** Runs a view command; false if `id` is none. */
  run(id: string): boolean;
  /** The zoom changed: the control shows it. */
  showZoom(): void;
}

export function installViewControls(view: ScoreView, transport: Transport, app: AppStore): ViewControls {
  let kept: SongView = FIRST_VIEW;
  const [mode, setMode] = createSignal<ViewMode>(kept.mode);
  const [zoom, setZoom] = createSignal(100);
  const show = (next: SongView) => {
    kept = next;
    setMode(next.mode);
    app.set("ui", "viewMode", next.mode);
  };

  const remember = () => void transport.setSongData(VIEW_KEY, kept).catch(() => undefined); // Only for next time.
  function choose(next: ViewMode): void {
    if (next === mode()) return;
    const zoom = ownZoom(kept, view.zoom);
    show(viewAfter(kept, next));
    remember();
    const mine = kept;
    void view.setMode(next, zoom, FIT[next]).then(() => {
      if (kept !== mine || !FIT[next]) return;
      kept = { ...kept, fitted: { zoom: view.zoom, before: zoom } };
      remember();
    });
  }
  function fit(what: "width" | "page"): void {
    const before = ownZoom(kept, view.zoom);
    view.setZoom(view.zoomToFit(what));
    kept = { ...kept, fitted: { zoom: view.zoom, before, what } };
    remember();
  }
  /** The view or its pages have another size (a panel, the window, the paper): pages that were fitted
   *  are fitted again; a zoom the user set stays. */
  let later: ReturnType<typeof setTimeout> | undefined;
  view.onPagesResized = () => {
    const fitted = stillFitted(kept, view.zoom);
    const what = fitted?.what ?? FIT[kept.mode];
    if (!fitted || !what || view.canvas.clientWidth === 0) return;
    const zoom = refittedZoom(fitted, view.zoomToFit(what));
    if (Math.abs(zoom - view.zoom) < 1e-6) return;
    view.setZoom(zoom, 0, 0);
    kept = { ...kept, fitted: { ...fitted, zoom: view.zoom } };
    clearTimeout(later);
    later = setTimeout(remember, 300);
  };
  const isPaper = () => mode() !== "horizontal" && mode() !== "page";

  const viewEntries = (): MenuEntry[] => [
    ...VIEW_MODES.flatMap((id): MenuEntry[] => {
      const item: MenuEntry = {
        id,
        label: VIEWS[id].label(),
        icon: VIEWS[id].icon,
        checked: id === mode(),
        key: shortcutLabel(id === "horizontal" ? "toggleView" : `view${id[0]!.toUpperCase()}${id.slice(1)}`),
        run: () => {
          choose(id);
          app.actions.focusScore();
        },
      };
      return id === "pages" ? ["separator", item] : [item];
    }),
    "separator",
    { id: "style", label: m.viewStyleEntry(), key: shortcutLabel("panelPageStyle"), run: () => openPageStyle() },
  ];
  const zoomEntries = (): MenuEntry[] => [
    ...(isPaper()
      ? ([
          { id: "width", label: m.zoomFitWidth(), run: () => fit("width") },
          { id: "page", label: m.zoomFitPage(), run: () => fit("page") },
          "separator",
        ] satisfies MenuEntry[])
      : []),
    ...ZOOMS.map((percent) => ({ id: String(percent), label: `${percent} %`, checked: percent === zoom(), run: () => view.setZoom(percent / 100) })),
  ];

  render(
    () => (
      <MenuButton
        id="view-mode"
        label={m.viewModeLabel({ view: VIEWS[mode()].label() })}
        title={m.viewModeTooltip({ view: VIEWS[mode()].label(), key: shortcutLabel("toggleView") || m.shortcutNone() })}
        entries={viewEntries}
      >
        <Icon name={VIEWS[mode()].icon} />
        <span class="button-label">{VIEWS[mode()].short()}</span>
        <Icon name="chevron-down" />
      </MenuButton>
    ),
    document.getElementById("view-mode-holder")!,
  );
  render(
    () => (
      <MenuButton id="zoom-level" class="num" label={m.zoomMenuLabel({ percent: zoom() })} title={m.zoomMenuTooltip()} entries={zoomEntries}>
        {`${zoom()} %`}
      </MenuButton>
    ),
    document.getElementById("zoom-level-holder")!,
  );

  return {
    choose,
    toggle: () => choose(mode() === "horizontal" ? kept.last : "horizontal"),
    adopt(state) {
      clearTimeout(later);
      show(songView(state?.data ?? {}, state?.view?.mode));
      view.mode = mode();
    },
    run(id) {
      const next = VIEW_COMMANDS[id];
      if (next) choose(next);
      else if (id === "zoomWidth" || id === "zoomPage") {
        if (isPaper()) fit(id === "zoomWidth" ? "width" : "page");
      } else return false;
      return true;
    },
    showZoom: () => setZoom(Math.round(view.zoom * 100)),
  };
}
