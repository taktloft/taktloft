// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The theme: follows the system until chosen, then remembered; the colours from the accent.

import { onSetting, setSetting, settingValue, type ThemeSetting } from "../app/settings";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { setIconButton } from "../icon";
import { logoSvg } from "../logo";
import type { scoreRenderer } from "../nowebgl";
import type { createDock } from "../shell/dock";
import { syncWindows } from "../shell/popout";
import {
  type Accent,
  applyTheme as applyColours,
  scoreScheme,
  scoreTheme,
  THEME_CYCLE,
  type ThemeName,
  tokens as themeTokens,
} from "../theme";
import type { ScoreView } from "../view";
import { themeButton } from "./elements";

export /** The theme the settings ask for: light, dark, paper, or the system's. */
function loadTheme(): ThemeName {
  const chosen = settingValue<ThemeSetting>("theme");
  if (chosen === "dark" || chosen === "light" || chosen === "paper") return chosen;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

/** The browser tab's icon: the logo in the accent colour (#496). */
function setFavicon(svg: string): void {
  const link = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
  if (link) link.href = `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const THEME_ICONS = { light: "sun", dark: "moon", paper: "file-text" } as const;

const themeLabel = (name: ThemeName) =>
  name === "light" ? m.themeLight() : name === "dark" ? m.themeDark() : m.themePaper();

/** The theme after `name` in the title bar button's cycle. */
function nextTheme(name: ThemeName): ThemeName {
  return THEME_CYCLE[(THEME_CYCLE.indexOf(name) + 1) % THEME_CYCLE.length];
}

export function installTheme(
  app: AppStore,
  view: ScoreView,
  renderer: ReturnType<typeof scoreRenderer>,
  dock: ReturnType<typeof createDock>,
): void {
  // The title bar's mark: the logo, its colours follow the theme's CSS variables.
  const mark = document.getElementById("app-mark");
  if (mark) mark.innerHTML = logoSvg("var(--primary)", "var(--on-primary)", "app-mark-logo");
  let accent: Accent = settingValue<Accent>("accent");
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  function applyTheme(name: ThemeName): void {
    const tokens = applyColours(document.documentElement, accent, name);
    setFavicon(logoSvg(tokens.primary, tokens.onPrimary, "favicon-logo"));
    // In the paper theme the score has the light colours, the interface the dark ones.
    const scheme = scoreScheme(name);
    renderer.theme = scoreTheme(scheme === "dark" ? tokens : themeTokens(accent, scheme), scheme);
    // The button offers the next theme.
    const next = nextTheme(name);
    setIconButton(themeButton, THEME_ICONS[next], themeLabel(next));
    app.set("ui", "theme", name);
    syncWindows(dock);
    view.requestDraw();
  }
  applyTheme(loadTheme());
  media.addEventListener("change", () => {
    if (settingValue<ThemeSetting>("theme") === "system") applyTheme(loadTheme());
  });
  onSetting<ThemeSetting>("theme", () => applyTheme(loadTheme()));
  onSetting<Accent>("accent", (value) => {
    accent = value;
    applyTheme(app.state.ui.theme);
  });
  themeButton.addEventListener("click", () => setSetting("theme", nextTheme(app.state.ui.theme)));
}
