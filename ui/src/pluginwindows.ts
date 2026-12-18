// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A plugin's window can be closed by its own close button (issue #318): the player closes the
// editor then, but the UI only learns it when it asks. While a window is shown as open, this
// asks again every half second, and at once when the app's window gets the focus back (which
// is where it goes when a plugin window closes).

const EVERY_MS = 500;

export interface PluginWindowWatch {
  /** Call with every new state: whether any plugin window is shown as open. */
  update: (anyOpen: boolean, monitor?: boolean) => void;
  dispose: () => void;
}

export function watchPluginWindows(refresh: () => void): PluginWindowWatch {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let listening = false;
  let disposed = false;
  const onFocus = () => refresh();
  const listen = (on: boolean) => {
    if (on === listening || typeof window === "undefined") return;
    listening = on;
    if (on) window.addEventListener("focus", onFocus);
    else window.removeEventListener("focus", onFocus);
  };
  return {
    update: (anyOpen, monitor = false) => {
      if (disposed) return;
      clearTimeout(timer);
      listen(anyOpen);
      // A worker can also fail while its editor is closed.
      if (anyOpen || monitor) timer = setTimeout(refresh, anyOpen ? EVERY_MS : 1500);
    },
    dispose: () => {
      disposed = true;
      clearTimeout(timer);
      listen(false);
    },
  };
}
