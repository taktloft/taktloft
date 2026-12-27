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
/** Millimetres per staff space of a usual staff (7 mm high): on paper the zoom counts from the
 * page, so 100 % is the same size of paper whatever the staff size. */
export const USUAL_SPACE_MM = 1.75;
/** The continuous page view: space around the systems, in staff spaces. */
export const PAGE_MARGIN = 2;
/** The band between two systems of the continuous page view (#793), in the middle of the space
 * between them, which it is added to. */
export const SYSTEM_BAND = 1.5;
