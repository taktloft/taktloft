// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The size the user gave a floating panel (#745): it floats at that size again the next time it
// is shown, also after a restart; in a smaller window as large as fits.

const KEY = "floatSizes";

export interface FloatSize {
  width: number;
  height: number;
}

function sizes(): Record<string, FloatSize> {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return value !== null && typeof value === "object" ? (value as Record<string, FloatSize>) : {};
  } catch {
    return {};
  }
}

/** The size the user gave panel `id` (CSS px at --ui-zoom 1), if any. */
export function floatSize(id: string): FloatSize | null {
  const size = sizes()[id];
  return size && size.width > 0 && size.height > 0 ? size : null;
}

/** Remembers the size of a floating group when the user drags its edge or corner. `panelsOf`:
 *  the panels in the floating box. */
export function watchFloatSizes(host: HTMLElement, zoom: () => number, panelsOf: (box: HTMLElement) => string[]): void {
  host.addEventListener(
    "pointerdown",
    (event) => {
      const handle = event.target instanceof Element ? event.target.closest('[class*="dv-resize-handle"]') : null;
      const box = handle?.closest<HTMLElement>(".dv-resize-container");
      if (!box) return;
      const win = event.view ?? window;
      const done = () => {
        win.removeEventListener("pointerup", done);
        win.removeEventListener("pointercancel", done);
        const size = { width: Math.round(box.offsetWidth / zoom()), height: Math.round(box.offsetHeight / zoom()) };
        try {
          localStorage.setItem(KEY, JSON.stringify({ ...sizes(), ...Object.fromEntries(panelsOf(box).map((id) => [id, size])) }));
        } catch {
          // Only a preference.
        }
      };
      win.addEventListener("pointerup", done);
      win.addEventListener("pointercancel", done);
    },
    true,
  );
}
