// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Keeps floating panels inside the dock when the app window gets smaller: dockview itself only
// keeps 100 px of one in view, so its far side was cut off and it covered the status bar. A
// panel made smaller for that gets its size back when there is room again.

import type { DockviewApi } from "dockview";
import type { FloatSize } from "./floatsize";

export interface FloatBox extends FloatSize {
  left: number;
  top: number;
}

/** The box as large as `wanted`, or as the room allows, moved in from the edges of `room`. */
export function fitFloat(at: { left: number; top: number }, wanted: FloatSize, room: FloatSize): FloatBox {
  const width = Math.min(wanted.width, room.width);
  const height = Math.min(wanted.height, room.height);
  return {
    left: Math.max(0, Math.min(at.left, room.width - width)),
    top: Math.max(0, Math.min(at.top, room.height - height)),
    width,
    height,
  };
}

/** The part of dockview its API doesn't offer: the box a floating group is in. */
interface FloatingInternals {
  floatingGroups?: readonly { overlay: { element: HTMLElement; setBounds(bounds: FloatBox): void } }[];
}

const same = (a: FloatSize, b: FloatSize) => Math.abs(a.width - b.width) < 1 && Math.abs(a.height - b.height) < 1;

/** Fits the floating panels of `api` into `host` each time that changes its size. */
export function keepFloatsInside(api: DockviewApi, host: HTMLElement): void {
  /** What was made smaller: the size it had, and the size it got. */
  const shrunk = new WeakMap<HTMLElement, { wanted: FloatSize; given: FloatSize }>();
  new ResizeObserver(() => {
    const room = { width: host.clientWidth, height: host.clientHeight };
    if (room.width === 0 || room.height === 0) return;
    const origin = host.getBoundingClientRect();
    for (const { overlay } of (api as unknown as { component?: FloatingInternals }).component?.floatingGroups ?? []) {
      const box = overlay.element.getBoundingClientRect();
      if (box.width === 0 || box.height === 0) continue;
      const before = shrunk.get(overlay.element);
      // Another size than it was given: the user has changed it since.
      const wanted = before && same(before.given, box) ? before.wanted : { width: box.width, height: box.height };
      const at = { left: box.left - origin.left, top: box.top - origin.top };
      const next = fitFloat(at, wanted, room);
      if (same(next, wanted)) shrunk.delete(overlay.element);
      else shrunk.set(overlay.element, { wanted, given: { width: next.width, height: next.height } });
      if (!same(next, box) || Math.abs(next.left - at.left) >= 1 || Math.abs(next.top - at.top) >= 1) overlay.setBounds(next);
    }
  }).observe(host);
}
