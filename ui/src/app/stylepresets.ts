// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The user's presets of page and style (#787): whole stylesheets under names of their own, kept
// in localStorage like the default (stylesheet.ts). A song isn't linked to a preset: which one it
// has is found by comparing.

import type { StylesheetJson } from "../bridge/api";
import { changesTo, withDefaults } from "./stylesheet";

export interface StylePreset {
  name: string;
  style: StylesheetJson;
}

const PRESETS_KEY = "stylesheetPresets";

/** The longest name of a preset. */
export const PRESET_NAME_MAX = 60;

const byName = (a: StylePreset, b: StylePreset): number => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" });

/** Whether two names are the same to the user: capitals and spaces around them don't count. */
export const sameName = (a: string, b: string): boolean => a.trim().toLocaleLowerCase() === b.trim().toLocaleLowerCase();

/** The presets in a stored text, by name; what isn't one is left out. */
export function presetsFrom(json: string | null): StylePreset[] {
  let stored: unknown;
  try {
    stored = JSON.parse(json ?? "[]");
  } catch {
    return [];
  }
  if (!Array.isArray(stored)) return [];
  const presets: StylePreset[] = [];
  for (const entry of stored as unknown[]) {
    const { name, style } = (entry ?? {}) as { name?: unknown; style?: unknown };
    if (typeof name !== "string" || name.trim() === "" || typeof style !== "object" || style === null) continue;
    if (!presets.some((p) => sameName(p.name, name))) presets.push({ name, style: withDefaults(JSON.stringify(style)) });
  }
  return presets.sort(byName);
}

export const withPreset = (presets: readonly StylePreset[], preset: StylePreset): StylePreset[] =>
  [...withoutPreset(presets, preset.name), { ...preset, name: preset.name.trim() }].sort(byName);

export const withoutPreset = (presets: readonly StylePreset[], name: string): StylePreset[] => presets.filter((p) => !sameName(p.name, name));

export function loadPresets(): StylePreset[] {
  try {
    return presetsFrom(localStorage.getItem(PRESETS_KEY));
  } catch {
    return [];
  }
}

/** Whether they could be stored. */
export function storePresets(presets: readonly StylePreset[]): boolean {
  try {
    localStorage.setItem(PRESETS_KEY, JSON.stringify(presets));
    return true;
  } catch {
    return false;
  }
}

/** A whole page and style a song can have: `id` is one of these or `preset:<name>`. */
export interface NamedStyle {
  id: string;
  style: StylesheetJson;
}

export const presetId = (name: string): string => `preset:${name}`;

/** Which of `named` a song has: the one it was last known to have if that still fits, else the
 *  first that does. If none does, the last one, changed since. */
export function styleInUse(style: StylesheetJson, named: readonly NamedStyle[], last: string | undefined): { id: string; changed: boolean } | null {
  const fits = named.filter((n) => Object.keys(changesTo(style, n.style)).length === 0);
  const match = fits.find((n) => n.id === last) ?? fits[0];
  if (match) return { id: match.id, changed: false };
  return last !== undefined && named.some((n) => n.id === last) ? { id: last, changed: true } : null;
}
