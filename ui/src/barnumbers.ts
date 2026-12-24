// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * The bars' numbers as the score shows them (#399): counted from the first full bar, so a pickup
 * bar is number 0. The engine and the bridge know bars by their index; whatever shows or reads a
 * bar number goes through here.
 */

import { createSignal } from "solid-js";

const [first, setFirst] = createSignal(1);

/** Whether the shown song starts with a pickup bar. */
export const setPickup = (pickup: boolean): void => void setFirst(pickup ? 0 : 1);

/** The number of the first bar: 1, or 0 for a pickup bar. */
export const firstBarNumber = first;

/** The number of the bar with this index. */
export const barNumber = (index: number): number => index + first();

/** The index of the bar with this number. */
export const barIndex = (number: number): number => number - first();
