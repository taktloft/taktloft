// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The keyboard handlers that pop-out windows get too. The editor and the shell's commands add
// theirs here; shell/popout.ts hands them to each window it opens. Here, not in popout.ts, so
// the editor core need not import the shell (#377).

/** Key handlers every pop-out window gets (global shortcuts, panel keys). */
export const popoutKeyHandlers: Array<(event: KeyboardEvent) => void> = [];

/** Handlers of keydown and keyup that come before the focused element, in the capture phase
 * (Space and Ctrl+Space for playback). */
export const popoutCaptureHandlers: Array<(event: KeyboardEvent) => void> = [];
