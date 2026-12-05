// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The editor the drum grid works with.

import type { EditorApi } from "../editor-api";

export let api: EditorApi | null = null;

/** Gives the panel the editor to work with (set once by main.ts). */
export function setDrumGridApi(editor: EditorApi): void {
  api = editor;
}
