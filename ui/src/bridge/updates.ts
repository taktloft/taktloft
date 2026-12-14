// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// In-app updates (#252): what the host says about them. The desktop app does the work
// (apps/desktop/src/updates.rs: `Snapshot`); the devserver pretends with `--fake-updates`, a
// browser has none.

export type UpdatePhase = "idle" | "checking" | "upToDate" | "available" | "downloading" | "ready" | "installing";

/** Why there are no updates: a build that is no release or not installed from an installer, a
 *  build without the key that signs them, or a browser. */
export type UpdateUnsupported = "notRelease" | "notInstalled" | "noKey" | "browser";

export interface UpdateState {
  phase: UpdatePhase;
  /** The running version. */
  current: string;
  /** The version on offer, from `available` on. */
  version: string | null;
  /** Whether it is a pre-release (a hyphen in its tag: `v1.2.0-rc.1`). */
  prerelease: boolean;
  /** Bytes downloaded and the total; the total is 0 when the server didn't say. */
  done: number;
  total: number;
  /** What went wrong with the last step. */
  error: string | null;
  unsupported: UpdateUnsupported | null;
}

/** What a transport without updates answers. */
export const NO_UPDATES: UpdateState = {
  phase: "idle",
  current: "",
  version: null,
  prerelease: false,
  done: 0,
  total: 0,
  error: null,
  unsupported: "browser",
};
