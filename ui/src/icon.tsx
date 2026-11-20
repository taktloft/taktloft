// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Icons: Lucide's (lucide.ts) plus a few of our own in the same style. Decorative: the button
// around an icon carries the name (aria-label), so the svg is hidden from screen readers.

import type { JSX } from "solid-js";
import { LUCIDE } from "./lucide";

const OWN = {
  metronome: `<path d="M9 3h6l4 18H5z" /> <path d="M12 16l5-9" /> <path d="M7.5 16h9" />`,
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
