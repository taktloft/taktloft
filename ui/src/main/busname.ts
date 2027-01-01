// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import type { AppStore } from "../app/store";
import type { Routes } from "../mixer/routes";

/** The name of the bus or output with the channel number `id`; null: it isn't there (now). */
export function busName(app: AppStore, id: number): string | null {
  const routes = JSON.parse(app.inserts.state().routing || "{}") as Partial<Routes>;
  return routes.buses?.find((bus) => bus.id === id)?.name ?? null;
}
