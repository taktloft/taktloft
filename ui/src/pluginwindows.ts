// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A plugin's window can be closed by its own close button (issue #318): the player closes the
// editor then, but the UI only learns it when it asks. While a window is shown as open, this
// asks again every half second, and at once when the app's window gets the focus back (which
// is where it goes when a plugin window closes).

const EVERY_MS = 500;

export interface PluginWindowWatch {
  /** Call with every new state: whether any plugin window is shown as open. */
  update: (anyOpen: boolean) => void;
  dispose: () => void;
}

export function watchPluginWindows(refresh: () => void): PluginWindowWatch {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let listening = false;
  const onFocus = () => refresh();
  const listen = (on: boolean) => {
    if (on === listening || typeof window === "undefined") return;
    listening = on;
    if (on) window.addEventListener("focus", onFocus);
    else window.removeEventListener("focus", onFocus);
  };
  return {
    update: (anyOpen) => {
      clearTimeout(timer);
      listen(anyOpen);
      if (anyOpen) timer = setTimeout(refresh, EVERY_MS);
    },
    dispose: () => {
      clearTimeout(timer);
      listen(false);
    },
  };
}
