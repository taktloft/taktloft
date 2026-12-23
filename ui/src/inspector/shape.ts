// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The shape the Edit panel lays itself out in (#726). It follows the panel's own size, never
// where the panel is docked; sizes are layout px, so the interface size is already in them.

/** "column": one column, tabs on top (the side column). "columns": as many columns as fit.
 *  "strip": short and wide, tabs on a rail, columns side by side. "cramped": short and narrow,
 *  the rail and one column. */
export type EditShape = "column" | "columns" | "strip" | "cramped";

/** From this width there is room for two columns. */
export const COLUMNS_FROM = 600;
/** A wide panel lower than this is a strip. */
export const STRIP_BELOW = 360;
/** A narrow panel lower than this gives the tabs' height to the content. */
export const CRAMPED_BELOW = 200;

export function editShape(width: number, height: number): EditShape {
  if (width >= COLUMNS_FROM) return height < STRIP_BELOW ? "strip" : "columns";
  return height < CRAMPED_BELOW ? "cramped" : "column";
}
