// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Sizes of the score view that more than one of its parts needs.

/**
 * CSS pixels per staff space at zoom 1 (shown as 100 %). It was 8 until 80 % of that became
 * the new 100 % (#350); `viewZoom` (bridge/songs.ts) converts the zooms older versions stored.
 * The limits are the old 0.3 and 5 in the new unit.
 */
export const BASE_SCALE = 6.4;
export const ZOOM_MIN = 0.375;
export const ZOOM_MAX = 6.25;
/**
 * The page view: space around the systems and between them, in staff spaces. (A continuous
 * vertical scroll of systems; paper pages with margins and page breaks come with printing,
 * plan §11 step 5.)
 */
export const PAGE_MARGIN = 2;
export const SYSTEM_GAP = 4;
