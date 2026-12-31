// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the window does when the cursor moves: the ghost rest, the inspector's track and the
// drum grid that comes up on a drum staff.

import type { AppActions, AppStore } from "../app/store";
import type { NoteValueName } from "../bridge/api";
import { editorApi } from "../editor-api";
import type { createDock } from "../shell/dock";
import type { ScoreView } from "../view";
import { whenIdle } from "../widgets/edit-sections";
import { canvas } from "./elements";

export function installGhostRest(view: ScoreView): void {
  // The ghost rest at the end slot (issue #333): its note value is the one the next typed beat
  // gets, which only the engine knows (a value chosen at the end slot, else the beat before).
  // Asked whenever the cursor or the song changes; the ghost keeps its last value until the
  // answer is here, so moving between end slots doesn't flicker.
  const NOTE_VALUE_ORDER: NoteValueName[] = [
    "long",
    "doubleWhole",
    "whole",
    "half",
    "quarter",
    "eighth",
    "sixteenth",
    "thirtySecond",
    "sixtyFourth",
    "oneHundredTwentyEighth",
    "twoHundredFiftySixth",
  ];
  let ghostAsked = 0;
  function refreshGhostRest(): void {
    const cursor = view.cursor;
    if (!cursor || cursor.beat !== null || view.selection) {
      view.setGhostRest(null);
      return;
    }
    const mine = ++ghostAsked;
    void editorApi()
      .inspect(true)
      .then((info) => {
        if (mine !== ghostAsked) return;
        const duration = info?.beats?.ghost ? info.beats.duration : null;
        const value = duration && duration !== "mixed" ? NOTE_VALUE_ORDER.indexOf(duration.value) : -1;
        view.setGhostRest(duration && duration !== "mixed" && value >= 0 ? { value, dots: duration.dots } : null);
      })
      .catch(() => mine === ghostAsked && view.setGhostRest(null));
  }
  editorApi().onTargetChange(refreshGhostRest);
  editorApi().onChange(refreshGhostRest);
}

export function installCursorFollow(
  view: ScoreView,
  app: AppStore,
  actions: AppActions,
  dock: ReturnType<typeof createDock>,
): void {
  // The inspector's selection group is there while the cursor is; the drum grid comes up the first time the cursor goes onto a drum staff.
  // The inspector follows the cursor only once typing pauses (plan §5.1).
  let drumGridOffered = false;
  let cancelFollow: (() => void) | undefined;
  function followCursor(): void {
    const cursor = view.cursor;
    if ((app.state.inspector !== null) !== Boolean(cursor)) actions.setInspector(cursor ? { target: true } : null);
  }
  /** The selected track is the cursor's, at once: every track setting follows it, and a part of
   * them that waited would show another track than the rest (#913). This is the only place that
   * writes it. It writes only when the track changes, which typing doesn't do. */
  function followTrack(): void {
    const cursor = view.cursor;
    const model = cursor && view.system?.modelStaves[cursor.staff];
    if (model && app.state.selection.track !== model.track) app.set("selection", "track", model.track);
  }
  // An edit, an undo or showing other tracks can change which track the cursor's staff is.
  view.onUpdate(followTrack);
  /** When the pointer last went down in the track overview (it moves the cursor from there). */
  let overviewTouched = Number.NEGATIVE_INFINITY;
  let mixerTouched = Number.NEGATIVE_INFINITY;
  document.addEventListener(
    "pointerdown",
    (e) => {
      mixerTouched = (e.target as Element | null)?.closest?.(".console .channel-strip") ? performance.now() : Number.NEGATIVE_INFINITY;
      if ((e.target as Element | null)?.closest?.('.tl-panel[data-panel="overview"]')) overviewTouched = performance.now();
    },
    true,
  );

  view.onTarget(() => {
    followTrack();
    cancelFollow?.();
    cancelFollow = whenIdle(followCursor);
    const cursor = view.cursor;
    const model = cursor && view.system?.modelStaves[cursor.staff];
    // Not in the focus layout: showing a panel would end it.
    // The instrument panel shows the kit already: the grid doesn't come up over it.
    if (model?.instrument === 1 && !drumGridOffered && !dock.isFocusLayout() && !dock.isVisible("instrument")) {
      // Selecting the first pair starts a range selection across instrument outputs.
      // Keep that mixer mounted, including its selection anchor and scroll position.
      if (dock.api.getPanel("mixer")?.api.isVisible && performance.now() - mixerTouched < 1500) return;
      drumGridOffered = true;
      // The first hit entered in the grid itself brings the cursor here: the focus stays there.
      if (document.activeElement?.closest(".drumgrid")) return;
      // Not over the track overview when the click that brought the cursor here was in it (a drum
      // track's bar there): the overview stays where the user is working.
      const overview = dock.api.getPanel("overview");
      const fromOverview = overview?.api.isVisible === true && performance.now() - overviewTouched < 1500;
      dock.show("drumgrid", false);
      // Its tab comes to the front (the overview's or the mixer's is in front of it), without taking the focus.
      if (fromOverview) overview?.api.setActive();
      else dock.api.getPanel("drumgrid")?.api.setActive();
      canvas.focus();
    }
  });
}
