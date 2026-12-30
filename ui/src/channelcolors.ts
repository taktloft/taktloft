// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import type { AppStore } from "./app/store";

export interface StripStyle {
  id: number;
  color?: string;
  notes?: boolean;
  collapsed?: boolean;
  rank?: number;
  allOutputs?: boolean;
}
const cache = new WeakMap<AppStore, { json: string; styles: Map<number, StripStyle> }>();
export function stripStyle(app: AppStore, id: number) {
  const json = app.inserts.state().routing || "{}";
  let entry = cache.get(app);
  if (entry?.json !== json) {
    const styles: StripStyle[] = JSON.parse(json).styles ?? [];
    entry = { json, styles: new Map(styles.map((s) => [s.id, s])) };
    cache.set(app, entry);
  }
  return entry.styles.get(id);
}
export function channelColor(app: AppStore, id: number, fallback?: string) {
  return (
    stripStyle(app, id)?.color ??
    app.state.song.colors?.[id] ??
    fallback ??
    ["#6f9fea", "#3fb8b0", "#e0a040", "#ad8cf0", "#ee7fa6", "#8fc35a"][id % 6]
  );
}
