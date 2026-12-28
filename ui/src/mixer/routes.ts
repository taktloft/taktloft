// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The song's routing as the player stores it (`crates/player/src/session/routing.rs`): buses,
// separate outputs and drums with a strip, sends and output links, input trims, strip styles.

import type { StripStyle } from "../channelcolors";

export const BUS = 1_000_000;
export const MAIN = BUS - 1;
/** The first output pair of a kit's drums: a drum's pair is this plus its key. */
export const DRUM_PAIR = 128;
export interface Bus {
  port?: { track: number; pair: number; label: string };
  solo?: boolean;
  fx?: boolean;
  id: number;
  name: string;
  db: number;
  pan: number;
  mute: boolean;
}
export interface Link {
  from: number;
  to: number;
  key: number | null;
  db: number;
  group: boolean;
  pre?: boolean;
}
export interface DrumFader {
  mono?: boolean;
  color?: string;
  track: number;
  key: number;
  db: number;
  mute: boolean;
  solo: boolean;
}
export interface Routes {
  drums?: DrumFader[];
  styles?: StripStyle[];
  inputs?: { id: number; db: number; invert: boolean }[];
  buses: Bus[];
  sends: Link[];
}
