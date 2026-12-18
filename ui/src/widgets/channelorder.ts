// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { createSignal } from "solid-js";
import type { AppStore } from "../app/store";
import { change } from "./edit/inspection";
import { goToTrack } from "../app/go-to-track";

export const [moving, move] = createSignal<number>();
export const [marker, mark] = createSignal<{ at: number; after: boolean }>();
export function endMove() {
  move(undefined);
  mark(undefined);
}
export function startMove(e: DragEvent, id: number) {
  if (!e.dataTransfer) return;
  e.dataTransfer.effectAllowed = "move";
  e.dataTransfer.setData("text/x-taktloft-channel", String(id));
  move(id);
}
export function overMove(e: DragEvent, id: number, vertical = false) {
  if (moving() === undefined || moving() === id) return;
  e.preventDefault();
  const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
  mark({ at: id, after: vertical ? e.clientY > b.top + b.height / 2 : e.clientX > b.left + b.width / 2 });
}
export async function dropMove(e: DragEvent, app: AppStore, other?: (id: number, to: number, after: boolean) => void) {
  const id = moving(),
    m = marker();
  if (id === undefined || !m) return;
  e.preventDefault();
  endMove();
  if (id >= 1e6 || m.at >= 1e6) {
    other?.(id, m.at, m.after);
    return;
  }
  const ts = (await app.transport.overview()).tracks;
  const dest = m.at + Number(m.after);
  if (dest === id || dest === id + 1 || !ts[id] || !ts[m.at]) return;
  if (await change(app, { moveTrack: { track: ts[id].id, before: ts[dest]?.id ?? null } }, true)) {
    await goToTrack(app, dest > id ? dest - 1 : dest);
    await app.inserts.refresh();
  }
}
