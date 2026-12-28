// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Icons: Lucide's (lucide.ts) plus a few of our own in the same style. Decorative: the button
// around an icon carries the name (aria-label), so the svg is hidden from screen readers.

import type { JSX } from "solid-js";
import { LUCIDE } from "./lucide";

const OWN = {
  metronome: `<path d="M9 3h6l4 18H5z" /> <path d="M12 16l5-9" /> <path d="M7.5 16h9" />`,
  // The count-in: three taps, then the bar line (#826).
  "count-in": `<g fill="currentColor" stroke="none"><circle cx="3.2" cy="12" r="2.1" /> <circle cx="8.6" cy="12" r="2.1" /> <circle cx="14" cy="12" r="2.1" /></g> <path d="M20.2 5v14" />`,
  // The views of the score (#144).
  "view-line": `<path d="M2 8h20" /> <path d="M2 12h20" /> <path d="M2 16h20" /> <path d="M7 8v8" /> <path d="M17 8v8" />`,
  "view-scroll": `<path d="M4 5h16" /> <path d="M4 10h16" /> <path d="M4 15h16" /> <path d="M4 20h16" />`,
  "view-pages": `<rect width="10" height="8" x="7" y="2" rx="1" /> <rect width="10" height="8" x="7" y="14" rx="1" />`,
  "view-spread": `<rect width="8" height="11" x="2" y="6.5" rx="1" /> <rect width="8" height="11" x="14" y="6.5" rx="1" />`,
  // The instrument panel (#192): a piece of a neck, with a note on it.
  instrument: `<path d="M3 6h18" /> <path d="M3 12h7" /> <path d="M18 12h3" /> <path d="M3 18h18" /> <path d="M7 3v18" /> <circle cx="14" cy="12" r="4" fill="currentColor" stroke="none" /> <path d="M21 3v18" />`,
  // The tuner (#202).
  "tuning-fork": `<path d="M7 2v8a5 5 0 0 0 10 0V2" /> <path d="M12 15v7" />`,
  // The mixer (#695): a bus that collects channels, and "invert the phase".
  bus: `<path d="M4 6h10" /> <path d="M4 12h16" /> <path d="M4 18h10" /> <path d="M14 6v12" />`,
  phase: `<circle cx="12" cy="12" r="8" /> <path d="M19 5 5 19" />`,
} as const;

const ICONS: Record<string, string> = { ...LUCIDE, ...OWN };

export type IconName = keyof typeof LUCIDE | keyof typeof OWN;

/** The markup of an icon, for code outside Solid (main.ts fills plain buttons with it). */
export function iconSvg(name: IconName): string {
  return `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[name]}</svg>`;
}

export function Icon(props: { name: IconName }): JSX.Element {
  return <span class="icon-box" aria-hidden="true" innerHTML={iconSvg(props.name)} />;
}

/** Puts an icon (and optionally a visible label) into a plain button; the name stays in
 *  aria-label and the tooltip. */
export function setIconButton(button: HTMLElement, name: IconName, label: string, visibleLabel?: string): void {
  button.innerHTML = iconSvg(name);
  if (visibleLabel) {
    const text = document.createElement("span");
    text.className = "button-label";
    text.textContent = visibleLabel;
    button.append(text);
  }
  button.setAttribute("aria-label", label);
  if (!button.title) button.title = label;
}
