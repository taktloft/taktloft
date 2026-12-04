// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Which tab of the Edit panel is shown (Note, Bar, Track, Song), remembered in localStorage.
// The panel itself is inspector/inspector.tsx; the state is here so the search and the
// shortcuts can switch tabs without importing the panel (#377).

import { createSignal } from "solid-js";

export type EditTab = "note" | "bar" | "track" | "song";
export const EDIT_TABS: readonly EditTab[] = ["note", "bar", "track", "song"];

const TAB_KEY = "editTab";

function loadTab(): EditTab {
  try {
    const tab = localStorage.getItem(TAB_KEY) as EditTab | null;
    return tab && EDIT_TABS.includes(tab) ? tab : "note";
  } catch {
    return "note";
  }
}

const [tab, setTab] = createSignal<EditTab>(loadTab());

/** The tab the Edit panel shows (reactive). */
export const editTab = tab;

/** Shows a tab of the Edit panel (it does not show the panel itself). */
export function showEditTab(next: EditTab): void {
  setTab(next);
  try {
    localStorage.setItem(TAB_KEY, next);
  } catch {
    // Only a preference.
  }
}
