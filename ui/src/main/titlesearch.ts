// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the search in the title bar can do: run commands, show panels and settings, go to bars.

import { type EditTab, showEditTab } from "../app/edit-tab";
import { goToTrack } from "../app/go-to-track";
import { focusSetting } from "../app/settings";
import type { AppStore } from "../app/store";
import type { Transport } from "../bridge/transport";
import type { installEditor } from "../editor";
import { editorApi } from "../editor-api";
import type { installLayoutMode } from "../focus";
import { m } from "../i18n";
import { iconSvg } from "../icon";
import { commandById } from "../input";
import { installSearch } from "../search/search";
import { focusCycle } from "../shell/commands";
import type { createDock } from "../shell/dock";
import { panelDefinitions } from "../shell/registry";
import type { ScoreView } from "../view";
import { openAddTrack, openChangeInstrument } from "../widgets/edit/addtrack";
import { toggleScoreAutomation } from "../widgets/scoreautomation";
import { canvas } from "./elements";

export function installTitleSearch(
  app: AppStore,
  dock: ReturnType<typeof createDock>,
  layout: ReturnType<typeof installLayoutMode>,
  editor: ReturnType<typeof installEditor>,
  view: ScoreView,
  transport: Transport,
): void {
  // The search in the title bar (Ctrl+K, issue #99).
  document.getElementById("search-icon")!.innerHTML = iconSvg("search");
  document.getElementById("search-hint")!.textContent = m.searchTitleHint();
  const PANEL_COMMANDS = new Map(panelDefinitions().filter((d) => d.shortcut).map((d) => [d.shortcut!, d.id]));
  const EDIT_TAB_COMMANDS: Record<string, EditTab> = { editTabNote: "note", editTabBar: "bar", editTabTrack: "track", editTabSong: "song", panelPalette: "note" };
  installSearch(document.getElementById("search-open")!, {
    app,
    canRun: (id) =>
      PANEL_COMMANDS.has(id) || id in EDIT_TAB_COMMANDS || ["focusLayout", "scoreAutomation", "panelNext", "panelPrevious"].includes(id) || (commandById(id)?.kind ?? "digit") !== "digit",
    runCommand: (id) => {
      const tab = EDIT_TAB_COMMANDS[id];
      if (tab) {
        showEditTab(tab);
        dock.show("inspector", true);
      } else if (PANEL_COMMANDS.has(id)) dock.show(PANEL_COMMANDS.get(id)!, true);
      else if (id === "focusLayout") layout.toggle();
      else if (id === "scoreAutomation") toggleScoreAutomation();
      else if (id === "panelNext" || id === "panelPrevious") focusCycle(dock, app, id === "panelNext" ? 1 : -1);
      else {
        canvas.focus();
        editor.run(id);
      }
    },
    showPanel: (id) => dock.show(id, true),
    showEditPanel: () => {
      if (!dock.isVisible("inspector")) dock.show("inspector", false);
    },
    addTrack: () => openAddTrack(app),
    changeInstrument: () => void openChangeInstrument(app),
    panelElement: (id) => dock.elementOf(id),
    focusPreference: (id) => focusSetting(id),
    goToPage: (track, page) => {
      const bar = view.firstBarOf(page);
      if (bar === null) return;
      if (!editorApi().goTo(track, bar)) editorApi().goTo(view.system?.modelStaves[0]?.track ?? 0, bar);
      view.scrollToPage(page);
      canvas.focus();
    },
    goTo: (track, bar) => {
      if (!editorApi().goTo(track, bar)) {
        void app.actions.showTracks(null).then(() => editorApi().goTo(track, bar));
      }
      canvas.focus();
    },
    goToTrack: (track) => {
      void goToTrack(app, track);
      canvas.focus();
    },
    cursorAt: () => editorApi().cursorAt(),
    barCount: () => view.system?.masterBars.length ?? 0,
    pageCount: () => view.paper?.pages.length ?? 0,
    sections: () => view.system?.sections ?? [],
    lyrics: () => transport.lyrics(),
  });
}
