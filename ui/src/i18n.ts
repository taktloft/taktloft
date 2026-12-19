// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The message catalog (plan §18.1): no user-visible text outside it. The messages live in
// `messages/<locale>.json` (English is the source, German follows); Paraglide compiles them
// into one typed function per message (`npm run i18n`, part of every build), so a missing
// message or parameter is a type error. A message not translated yet falls back to English.
//
// The language is the one chosen in the settings (#93), else the system's. It is set once,
// when the interface starts: the messages are read where they are shown, not re-rendered, so
// the settings switch the language by reloading the interface (the songs stay in the engine).

import { m } from "./paraglide/messages.js";
import { baseLocale, getLocale, isLocale, setLocale } from "./paraglide/runtime.js";

export { m };

export type Language = "en" | "de";

/** The catalog for a browser language tag such as "de-AT"; English if we have none. */
function catalogFor(tag: string): Language {
  const code = tag.slice(0, 2).toLowerCase();
  return isLocale(code) ? (code as Language) : (baseLocale as Language);
}

/** The language the system asks for (the browser's or webview's language). */
export function systemLanguage(): Language {
  return catalogFor(navigator.language);
}

/** The language chosen in the settings, or "system". */
export function languageSetting(): Language | "system" {
  try {
    const stored = localStorage.getItem("language");
    return stored === "en" || stored === "de" ? stored : "system";
  } catch {
    return "system";
  }
}

/** The language the interface shows now. */
export function runningLanguage(): Language {
  return getLocale() as Language;
}

/** Sets the language when the interface starts: the chosen one, else the system's. */
export function startLanguage(): void {
  const chosen = languageSetting();
  // Synchronous with our strategies (globalVariable, baseLocale): nothing to await.
  void setLocale(chosen === "system" ? systemLanguage() : chosen, { reload: false });
  document.documentElement.lang = runningLanguage();
}
