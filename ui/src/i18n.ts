// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The message catalog (plan §18.1): no user-visible text outside it. The messages live in
// `messages/<locale>.json` (English is the source, German follows); Paraglide compiles them
// into one typed function per message (`npm run i18n`, part of every build), so a missing
// message or parameter is a type error. A message not translated yet falls back to English.

import { m } from "./paraglide/messages.js";
import { baseLocale, isLocale, setLocale } from "./paraglide/runtime.js";

export { m };

/** Picks the catalog for a browser language tag such as "de-AT"; English if we have none. */
export function setLanguage(language: string): void {
  const code = language.slice(0, 2).toLowerCase();
  setLocale(isLocale(code) ? code : baseLocale, { reload: false });
}
