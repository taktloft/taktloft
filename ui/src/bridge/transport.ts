// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// How the UI talks to the engine. In the desktop app: Tauri's IPC, binary in both directions
// where it matters. In a browser (tools/devserver): HTTP to the same engine. The UI above
// this file doesn't know which.
//
// This file is what the UI imports; the parts are beside it: contract.ts (the interface),
// songs.ts and sound.ts (what it carries), tauri.ts and http.ts (the two implementations).

import type { Transport } from "./contract";
import { HttpTransport } from "./http";
import { type TauriGlobal, TauriTransport } from "./tauri";

export * from "./contract";
export * from "./songs";
export * from "./sound";
export * from "./updates";

export function connect(): Transport {
  const tauri = (window as unknown as { __TAURI__?: TauriGlobal }).__TAURI__;
  return tauri ? new TauriTransport(tauri) : new HttpTransport();
}
