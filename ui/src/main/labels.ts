// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The texts and icons of the title bar, the transport row and the status bar.

import { SPEEDS, settingValue } from "../app/settings";
import { m } from "../i18n";
import { iconSvg, setIconButton } from "../icon";
import { shortcutLabel } from "../shortcuts";
import {
  backButton,
  countInBox,
  dropOverlay,
  exportAudioButton,
  loopButton,
  messageClose,
  pageViewButton,
  playButton,
  redoButton,
  saveAsButton,
  saveButton,
  speedSelect,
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
  speedSelect.title = m.speed();
  for (const percent of SPEEDS) {
    speedSelect.add(new Option(`${percent} %`, String(percent / 100), false, percent === settingValue<number>("speed")));
  }
  document.getElementById("metronome-label")!.textContent = m.metronome();
  document.getElementById("metronome-icon")!.innerHTML = iconSvg("metronome");
  document.getElementById("count-in-label")!.textContent = m.countIn();
  countInBox.checked = settingValue<boolean>("countIn");
  setIconButton(loopButton, "repeat", m.loop(), m.loop());
  setIconButton(pageViewButton, "file-text", m.pageView(), m.pageView());
  messageClose.textContent = "×";
  messageClose.title = m.dismiss();
  messageClose.setAttribute("aria-label", m.dismiss());
  dropOverlay.textContent = m.dropHint();
  setIconButton(saveButton, "save", m.save());
  setIconButton(saveAsButton, "save-all", m.saveAs());
  setIconButton(exportAudioButton, "file-audio", m.exportAudio());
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
  document.getElementById("hint")!.textContent = m.hint({
    rest: keyOf("rest"),
    tie: keyOf("tie"),
    dot: keyOf("dot"),
    copy: keyOf("copy"),
    paste: keyOf("paste"),
    undo: keyOf("undo"),
    play: keyOf("play"),
    panels: ["panelPalette", "panelInspector", "panelMixer"].map(keyOf).join(", "),
  });
  playButton.title = playing ? m.pauseTooltip({ key: keyOf("play") }) : m.playTooltip({ key: keyOf("play"), stopKey: keyOf("playOrStop") });
  stopButton.title = m.stopTooltip({ key: keyOf("playOrStop") });
  loopButton.title = m.loopTooltip({ key: keyOf("loop") });
  pageViewButton.title = m.pageViewTooltip({ key: keyOf("toggleView") });
  document.getElementById("follow-playback")!.title = m.followPlaybackTitle({ key: keyOf("followPlayback") });
  saveButton.title = m.saveTooltip({ key: keyOf("save") });
  saveAsButton.title = m.saveAsTooltip({ key: keyOf("saveAs") });
  exportAudioButton.title = m.exportAudioTooltip({ key: keyOf("exportAudio") });
}
