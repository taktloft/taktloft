// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A short notice over the window that goes away by itself. It takes no clicks and no focus.

import "./popup.css";

const SHOWN_MS = 3000;
const timers = new WeakMap<HTMLElement, number>();

export function showPopup(page: Document, text: string): void {
  let popup = page.getElementById("popup");
  if (!popup) {
    popup = page.createElement("div");
    popup.id = "popup";
    popup.setAttribute("role", "status");
    page.body.append(popup);
  }
  const shown = popup;
  shown.textContent = text;
  clearTimeout(timers.get(shown));
  timers.set(
    shown,
    window.setTimeout(() => shown.remove(), SHOWN_MS),
  );
}
