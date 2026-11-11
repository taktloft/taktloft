// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The message catalog (plan §18.1): no user-visible text outside it. English is the source;
// German follows. A minimal stand-in until M1 picks the catalog library.

const en = {
  title: "Taktloft",
  loading: "Loading…",
  themeLight: "Light",
  themeDark: "Dark",
  themeTooltip: "Switch between light and dark",
  zoomIn: "Zoom in",
  zoomOut: "Zoom out",
  undo: "Undo",
  redo: "Redo",
  hint: "Click a note, then type a fret number. Arrows move, Ctrl+Z undoes.",
  latency: "Keystroke to frame: median {p50} ms, 99 % {p99} ms, slowest {max} ms ({n} keys)",
  latencyNone: "Keystroke to frame: no keys yet",
  engine: "Engine: {total} µs (edit {operation}, layout {layout}, encoding {encoding})",
  firstPage: "First page after {ms} ms",
  error: "Error: {message}",
} as const;

type Key = keyof typeof en;

const de: Record<Key, string> = {
  title: "Taktloft",
  loading: "Wird geladen …",
  themeLight: "Hell",
  themeDark: "Dunkel",
  themeTooltip: "Zwischen hell und dunkel wechseln",
  zoomIn: "Vergrößern",
  zoomOut: "Verkleinern",
  undo: "Rückgängig",
  redo: "Wiederholen",
  hint: "Note anklicken, dann Bundnummer tippen. Pfeiltasten bewegen, Strg+Z macht rückgängig.",
  latency: "Taste bis Bild: Median {p50} ms, 99 % {p99} ms, langsamste {max} ms ({n} Tasten)",
  latencyNone: "Taste bis Bild: noch keine Tasten",
  engine: "Engine: {total} µs (Änderung {operation}, Layout {layout}, Kodierung {encoding})",
  firstPage: "Erste Seite nach {ms} ms",
  error: "Fehler: {message}",
};

const catalogs: Record<string, Record<Key, string>> = { en, de };

let catalog: Record<Key, string> = en;

export function setLanguage(language: string): void {
  catalog = catalogs[language.slice(0, 2).toLowerCase()] ?? en;
}

export function t(key: Key, values: Record<string, string | number> = {}): string {
  return catalog[key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? `{${name}}`));
}
