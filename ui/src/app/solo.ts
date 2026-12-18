// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { createMemo } from "solid-js";
import type { InsertsController } from "../inserts";
import type { MixState } from "../bridge/transport";

type Solo = "direct" | "source" | "bus";
type Routes = {
  buses: { id: number; solo?: boolean }[];
  sends: { from: number; to: number; group?: boolean }[];
};

// Only direct solos are persisted. Walk both ways from those roots separately:
// a parent that lights up for one source must never open the source's siblings.
export function createSoloState(mixer: () => MixState, inserts: InsertsController) {
  const routes = createMemo<Routes>(() => JSON.parse(inserts.state().routing || '{"buses":[],"sends":[]}'));
  const states = createMemo(() => {
    const { buses, sends } = routes();
    const result = new Map<number, Solo>();
    mixer().tracks.forEach((t, i) => {
      if (t.solo) result.set(i, "direct");
    });
    for (const b of buses) if (b.solo) result.set(b.id, "direct");
    if (!result.size) return result;

    const roots = [...result.keys()];
    for (const direction of ["source", "bus"] as const) {
      const edges = new Map<number, number[]>();
      for (const { from, to, group } of sends) {
        if (!group) continue; // An FX send or sidechain does not make a channel a group member.
        const [a, b] = direction === "source" ? [from, to] : [to, from];
        if (!edges.has(a)) edges.set(a, []);
        edges.get(a)!.push(b);
      }
      const pending = new Set(roots);
      for (const id of pending) {
        for (const other of edges.get(id) ?? []) {
          if (!result.has(other)) result.set(other, direction);
          pending.add(other);
        }
      }
    }
    return result;
  });
  return (id: number) => states().get(id);
}
