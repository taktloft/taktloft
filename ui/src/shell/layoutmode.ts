// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Desk and the focus layout, as the View menu and the layout switch see them. The control
// is built in focus.tsx (installLayoutMode); the types are here so the shell needs not import it.

export type LayoutMode = "desk" | "focus";

export interface LayoutControl {
  mode: () => LayoutMode;
  set(mode: LayoutMode): void;
  toggle(): void;
}
