// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The formats of the window "Print and export" (window.tsx, #152). Only formats that work are
// here. A new format for the notes is one entry of FORMATS and one of the engine's list with
// the same id (`FORMATS` in crates/workspace/src/app/export.rs): the window then has its
// tracks, its files and its options, saves it, and remembers all of that per song.

import type { Component } from "solid-js";
import { m } from "../i18n";
import type { IconName } from "../icon";
import { AudioOptions } from "./audio";
import type { OptionsProps } from "./choices";

export interface ExportFormat {
  id: string;
  /** Formats of one group are together in the list, with a line between the groups. */
  group: number;
  icon: IconName;
  label: () => string;
  /** `print`: pages to the printer; `notes`: the tracks as files; `audio`: the player's sound. */
  kind: "print" | "notes" | "audio";
  /** It has pages: the window shows them, with their paper. */
  pages?: boolean;
  /** Its own options, below the tracks and the files. */
  Options?: Component<OptionsProps>;
  /** A sentence below the options, for example what the format can't hold. */
  note?: () => string;
}

export const FORMATS: readonly ExportFormat[] = [
  { id: "print", group: 0, icon: "printer", label: () => m.exportPrint(), kind: "print", pages: true },
  { id: "pdf", group: 0, icon: "file-text", label: () => m.exportPdf(), kind: "notes", pages: true },
  { id: "audio", group: 1, icon: "audio-lines", label: () => m.exportAudio(), kind: "audio", Options: AudioOptions, note: () => m.exportAudioNote() },
];

export const formatOf = (id: string): ExportFormat => FORMATS.find((format) => format.id === id) ?? FORMATS[0]!;
