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
import { MusicXmlOptions } from "./musicxml";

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
  /** Not proven yet: the window says so next to its name. */
  experimental?: boolean;
  /** Its own options, below the tracks and the files. */
  Options?: Component<OptionsProps>;
  /** A sentence below the options, for example what the format can't hold for any song. What
   *  it can't hold of this one comes from the engine (issues.ts). */
  note?: () => string;
}

export const FORMATS: readonly ExportFormat[] = [
  { id: "print", group: 0, icon: "printer", label: () => m.exportPrint(), kind: "print", pages: true },
  { id: "pdf", group: 0, icon: "file-text", label: () => m.exportPdf(), kind: "notes", pages: true },
  { id: "musicxml", group: 1, icon: "file-music", label: () => m.exportMusicXml(), kind: "notes", Options: MusicXmlOptions, note: () => m.exportMusicXmlNote() },
  { id: "gp", group: 1, icon: "guitar", label: () => m.exportGp(), kind: "notes", experimental: true, note: () => m.exportGpNote() },
  { id: "midi", group: 1, icon: "music", label: () => m.exportMidi(), kind: "notes", note: () => m.exportMidiNote() },
  { id: "audio", group: 2, icon: "audio-lines", label: () => m.exportAudio(), kind: "audio", Options: AudioOptions, note: () => m.exportAudioNote() },
];

export const formatOf = (id: string): ExportFormat => FORMATS.find((format) => format.id === id) ?? FORMATS[0]!;
