// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The texts and icons of the title bar, the transport row and the status bar.

import { m } from "../i18n";
import { iconSvg, setIconButton } from "../icon";
import { shortcutLabel } from "../shortcuts";
import {
  backButton,
  countInBox,
  hearBox,
  dropOverlay,
  exportButton,
  loopButton,
  playButton,
  redoButton,
  saveAsButton,
  saveButton,
  status,
  stopButton,
  themeButton,
  undoButton,
  zoomIn,
  zoomOut,
} from "./elements";

/** The fixed texts and icons, once at start (after the language is chosen). */
export function labelControls(): void {
  document.title = m.title();
  status.textContent = m.loading();
  setIconButton(undoButton, "undo-2", m.undo());
  setIconButton(redoButton, "redo-2", m.redo());
  zoomIn.title = m.zoomIn();
  zoomOut.title = m.zoomOut();
  setIconButton(zoomIn, "zoom-in", m.zoomIn());
  setIconButton(zoomOut, "zoom-out", m.zoomOut());
  themeButton.title = m.themeTooltip();
  backButton.title = m.backTooltip();
  setIconButton(backButton, "skip-back", m.back());
  setIconButton(playButton, "play", m.play());
  setIconButton(stopButton, "square", m.stop());
  document.getElementById("metronome-label")!.textContent = m.metronome();
  document.getElementById("metronome-icon")!.innerHTML = iconSvg("metronome");
  document.getElementById("count-in-label")!.textContent = m.practiceCountIn();
  document.getElementById("count-in-icon")!.innerHTML = iconSvg("count-in");
  document.getElementById("count-in-toggle")!.title = m.countInTooltip();
  countInBox.setAttribute("aria-label", m.practiceCountIn()); // Narrow windows hide the word.
  document.getElementById("hear-icon")!.innerHTML = iconSvg("volume-2");
  document.getElementById("hear-toggle")!.title = m.settingsHearEdits();
  hearBox.setAttribute("aria-label", m.settingsHearEdits()); // An icon alone.
  setIconButton(loopButton, "repeat", m.loop(), m.loop());
  dropOverlay.textContent = m.dropHint();
  setIconButton(saveButton, "save", m.save());
  setIconButton(saveAsButton, "save-all", m.saveAs());
  setIconButton(exportButton, "upload", m.exportTitle());
}

/** A command's first key as shown in a tooltip ("no key" if the user took them all). */
const keyOf = (id: string) => shortcutLabel(id) || m.shortcutNone();

/** The texts that name keys: the user can change the keys (shortcuts.ts), so they follow. */
export function showShortcutTexts(playing: boolean): void {
  const searchKey = shortcutLabel("search");
  document.getElementById("search-key")!.textContent = searchKey;
  document.getElementById("search-key")!.hidden = searchKey === "";
  const searchOpen = document.getElementById("search-open")!;
  searchOpen.title = searchKey ? `${m.cmdSearch()} (${searchKey})` : m.cmdSearch();
  searchOpen.setAttribute("aria-label", m.cmdSearch());
  playButton.title = playing ? m.pauseTooltip({ key: keyOf("play") }) : m.playTooltip({ key: keyOf("play"), stopKey: keyOf("playOrStop") });
  stopButton.title = m.stopTooltip({ key: keyOf("playOrStop") });
  loopButton.title = m.loopTooltip({ key: keyOf("loop") });
  document.getElementById("follow-playback")!.title = m.followPlaybackTitle({ key: keyOf("followPlayback") });
  saveButton.title = m.saveTooltip({ key: keyOf("save") });
  saveAsButton.title = m.saveAsTooltip({ key: keyOf("saveAs") });
  exportButton.title = m.exportOpenTooltip({ key: keyOf("print") });
}
