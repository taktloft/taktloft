// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The ways to look at the score, and what each asks the engine for.

/** How the score is shown (#144): one long system, systems as wide as the view below each
 * other, and the three arrangements of pages. */
export type ViewMode = "horizontal" | "page" | "pages" | "spread" | "grid";

export const VIEW_MODES: readonly ViewMode[] = ["horizontal", "page", "pages", "spread", "grid"];

/** The value if it is a view mode, else null (what a song remembers may come from another version). */
export function asViewMode(value: unknown): ViewMode | null {
  return VIEW_MODES.find((mode) => mode === value) ?? null;
}

/** What the engine lays the score out as. */
export type LayoutKind = "horizontal" | "page" | "paper";

export function layoutKind(mode: ViewMode): LayoutKind {
  return mode === "horizontal" || mode === "page" ? mode : "paper";
}

/** The arguments of a request for a view (`view_mode` in crates/workspace/src/app/table.rs). */
export function kindArguments(kind: LayoutKind): { page: boolean; paper: boolean } {
  return { page: kind === "page", paper: kind === "paper" };
}
