// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Reading and writing the values typed into the value editor (valueeditor.tsx): a level in dB
// and a pan position left or right. Both are forgiving about what people type (a comma for the
// decimal point, a real minus sign, "30 L", "right 20") and return null for what they can't read.

import { VOLUME_MIN, VOLUME_MAX } from "../levels";

/** A number from text: digits with `.` or `,`, an optional sign (also the real minus sign). */
function number(text: string): number | null {
  const match = /^([+\-−–]?)\s*(\d+(?:[.,]\d+)?|[.,]\d+)$/.exec(text.trim());
  if (!match) return null;
  const value = Number(match[2].replace(",", "."));
  return match[1] === "-" || match[1] === "−" || match[1] === "–" ? -value : value;
}

/** A level in dB for the text field: "-3.5", with the minus sign as typed on a keyboard. */
export function volumeText(db: number): string {
  if (db <= VOLUME_MIN) return "−∞";
  return String(Math.round(db * 10) / 10);
}

/** A gain in dB up to `limit` either way: "3", "-4,5 dB"; clamped, rounded to 0.1 dB. */
export function parseGain(text: string, limit: number): number | null {
  const value = number(text.trim().replace(/\s*db$/i, ""));
  if (value === null) return null;
  return Math.round(Math.max(-limit, Math.min(limit, value)) * 10) / 10;
}

/** "-3.5", "+2", "-3,5 dB", "-inf" (silence); clamped to the range, rounded to 0.1 dB. */
export function parseVolume(text: string): number | null {
  const plain = text.trim().replace(/\s*db$/i, "");
  if (/^[+\-−–]?\s*(inf|infinity|∞)$/i.test(plain) && /^[\-−–]/.test(plain)) return VOLUME_MIN;
  const value = number(plain);
  if (value === null) return null;
  return Math.round(Math.max(VOLUME_MIN, Math.min(VOLUME_MAX, value)) * 10) / 10;
}

/** A pan position (−1 left … 1 right) for the text field: "30 L", "45 R" or "0". */
export function panValueText(pan: number): string {
  const amount = Math.round(Math.abs(pan) * 100);
  if (amount === 0) return "0";
  return `${amount} ${pan < 0 ? "L" : "R"}`;
}

/**
 * "30 L", "L30", "30 left", "45 right", "-30" (left), "+30" (right), "0", "C", "centre":
 * a whole percent from 0 to 100 either side, as −1 … 1.
 */
export function parsePan(text: string): number | null {
  const plain = text.trim().toLowerCase().replace(/%$/, "").trim();
  if (/^(c|centre|center|mitte|middle)$/.test(plain)) return 0;
  const side = /^(l|left|links|r|right|rechts)\s*(.+)$/.exec(plain) ?? /^(.+?)\s*(l|left|links|r|right|rechts)$/.exec(plain);
  let amount: number | null;
  let sign = 1;
  if (side) {
    // The word is first in "L30" and last in "30 L".
    const [word, rest] = /^(l|r|left|links|right|rechts)$/.test(side[1]) ? [side[1], side[2]] : [side[2], side[1]];
    amount = number(rest.replace(/^[+\-−–]/, ""));
    sign = word.startsWith("l") ? -1 : 1;
  } else {
    amount = number(plain);
    if (amount !== null && amount < 0) {
      sign = -1;
      amount = -amount;
    }
  }
  if (amount === null) return null;
  const percent = Math.round(Math.min(100, amount));
  return percent === 0 ? 0 : (sign * percent) / 100;
}
