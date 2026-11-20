// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Repairs key events that a webview reports without a usable `key`, before any other listener
// sees them. WebKitGTK (the Linux desktop app) reports Shift+Tab, and so Ctrl+Shift+Tab, as
// `key: "Unidentified"`, because GTK turns it into the keysym ISO_Left_Tab; `code` is still
// "Tab". Without this, Ctrl+Shift+Tab doesn't switch songs and the edit palette's Shift+Tab
// doesn't move between groups there.

/** `key` for events whose `key` is "Unidentified", by `code`. */
const BY_CODE: Record<string, string> = { Tab: "Tab" };

function repair(event: KeyboardEvent): void {
  if (event.key !== "Unidentified") return;
  const key = BY_CODE[event.code];
  if (key) Object.defineProperty(event, "key", { value: key });
}

/** Installs the repair on `win`; it must run before the window's other key listeners are
 *  added, so it is a capture listener on the window, the first place an event reaches. */
export function installKeyFix(win: Window): void {
  win.addEventListener("keydown", repair, true);
  win.addEventListener("keyup", repair, true);
}

installKeyFix(window);
