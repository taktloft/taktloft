// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Studio and the focus layout, as the View menu and the layout switch see them. The control
// is built in focus.tsx (installLayoutMode); the types are here so the shell needs not import it.

export type LayoutMode = "studio" | "focus";

export interface LayoutControl {
  mode: () => LayoutMode;
  set(mode: LayoutMode): void;
  toggle(): void;
}
