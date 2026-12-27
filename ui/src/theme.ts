// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The colours of the app, all derived from one accent colour the user picks (settings): the
// window, the panels, the mixer and the score. The accent keeps its hue and (within limits)
// its chroma; lightness is fixed per role and theme in OKLCH, so any pick gives readable text
// (WCAG 2.2 AA, checked by `contrastChecks`). Research and the mockups behind it:
// knowledge/ui-design-and-colour.md, docs/design/ui-redesign/.
//
// The tokens are plain sRGB hex values: CSS gets them as custom properties (`applyTheme`), and
// the score renderer, which needs numbers for its uniforms, gets them as colour roles
// (`scoreTheme`).

import type { Theme } from "./renderer";

/** The colour scheme of a set of tokens. */
export type Scheme = "light" | "dark";
/** The themes: "paper" is a dark interface around a light score view (#620). */
export type ThemeName = Scheme | "paper";
/** The order of the title bar's button. */
export const THEME_CYCLE: readonly ThemeName[] = ["light", "dark", "paper"];

/** The scheme of the interface, and of the score view, in a theme. */
export const interfaceScheme = (theme: ThemeName): Scheme => (theme === "light" ? "light" : "dark");
export const scoreScheme = (theme: ThemeName): Scheme => (theme === "dark" ? "dark" : "light");

export interface Oklch {
  l: number;
  c: number;
  h: number;
}

/** The accent colours on offer; the dark tones the owner asked for (2026-11-20). */
export const ACCENT_PRESETS = {
  red: { l: 0.5, c: 0.16, h: 25 },
  green: { l: 0.5, c: 0.12, h: 150 },
  blue: { l: 0.5, c: 0.15, h: 258 },
  purple: { l: 0.5, c: 0.16, h: 300 },
} satisfies Record<string, Oklch>;

export type AccentPreset = keyof typeof ACCENT_PRESETS;
/** A preset's name, or "#rrggbb" from the colour picker. */
export type Accent = AccentPreset | `#${string}`;
/** The accent until the user picks one. Red, to stay clear of Guitar Pro's blue (#539). */
export const DEFAULT_ACCENT: Accent = "red";

export function isPreset(accent: string): accent is AccentPreset {
  return Object.hasOwn(ACCENT_PRESETS, accent);
}

export function isAccent(value: unknown): value is Accent {
  return typeof value === "string" && (isPreset(value) || /^#[0-9a-fA-F]{6}$/.test(value));
}

// ---- OKLCH <-> sRGB ------------------------------------------------------------------------

function oklchToLinear(l: number, c: number, h: number): [number, number, number] {
  const a = c * Math.cos((h * Math.PI) / 180);
  const b = c * Math.sin((h * Math.PI) / 180);
  const l_ = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m_ = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s_ = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l_ - 3.3077115913 * m_ + 0.2309699292 * s_,
    -1.2684380046 * l_ + 2.6097574011 * m_ - 0.3413193965 * s_,
    -0.0041960863 * l_ - 0.7034186147 * m_ + 1.707614701 * s_,
  ];
}

const inGamut = (rgb: number[]) => rgb.every((v) => v >= -1e-4 && v <= 1 + 1e-4);
const encode = (v: number) => {
  const x = Math.min(1, Math.max(0, v));
  return x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055;
};
const decode = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);

/** OKLCH to "#rrggbb"; the chroma is reduced until the colour fits sRGB (hue and lightness kept). */
export function oklchHex(l: number, c: number, h: number): string {
  let rgb = oklchToLinear(l, c, h);
  if (!inGamut(rgb)) {
    let lo = 0;
    let hi = c;
    for (let i = 0; i < 24; i++) {
      const mid = (lo + hi) / 2;
      if (inGamut(oklchToLinear(l, mid, h))) lo = mid;
      else hi = mid;
    }
    rgb = oklchToLinear(l, lo, h);
  }
  return `#${rgb.map((v) => Math.round(encode(v) * 255).toString(16).padStart(2, "0")).join("")}`;
}

function channels(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

/** "#rrggbb" (from a colour picker) to OKLCH. */
export function hexToOklch(hex: string): Oklch {
  const [r, g, b] = channels(hex).map(decode);
  const l = Math.cbrt(0.4122214708 * r + 0.5363015264 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { l: L, c: Math.hypot(A, B), h: ((Math.atan2(B, A) * 180) / Math.PI + 360) % 360 };
}

function luminance(hex: string): number {
  const [r, g, b] = channels(hex).map(decode);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 2 contrast ratio of two "#rrggbb" colours. */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

// ---- The tokens ----------------------------------------------------------------------------

export interface Tokens {
  /** Window background, behind the panels. */
  bg0: string;
  /** Panels and bars. */
  bg1: string;
  /** Controls, raised surfaces. */
  bg2: string;
  /** Hover. */
  bg3: string;
  /** Separators. */
  line: string;
  /** Control borders. */
  border: string;
  borderStrong: string;
  text: string;
  muted: string;
  faint: string;
  /** The score's background. */
  page: string;
  /** Solid accent: the play button, active toggles' fill, fader caps. */
  primary: string;
  primaryHover: string;
  /** Accent for text, icons and focus rings on panels. */
  primaryText: string;
  /** Selected rows and pressed toggles. */
  primarySoft: string;
  primaryLine: string;
  /** Text and icons on the solid accent: white or near-black. */
  onPrimary: string;
  danger: string;
  warning: string;
  success: string;
  playhead: string;
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

export function accentColor(accent: Accent): Oklch {
  return isPreset(accent) ? ACCENT_PRESETS[accent] : hexToOklch(accent);
}

/** Every token for an accent and a theme. */
export function tokens(accent: Accent, theme: Scheme): Tokens {
  const primary = accentColor(accent);
  const h = primary.c < 0.005 ? 260 : primary.h;
  // A grey pick gives a graphite theme.
  const c = clamp(primary.c, 0, 0.2);
  // The neutrals carry a trace of the accent's hue.
  const nc = Math.min(0.012, c * 0.09);
  const dark = theme === "dark";
  // The solid accent keeps the pick's lightness inside a band where it stands out from the
  // panels (3:1) and its text stays readable (4.5:1).
  let solidL = dark ? clamp(primary.l, 0.54, 0.6) : clamp(primary.l, 0.42, 0.54);
  // Some hues (greens, cyans) at middle lightness are too light for white text and too dark
  // for black: move away from the panels (lighter in dark, darker in light) until one reads.
  for (let i = 0; i < 20; i++) {
    const solid = oklchHex(solidL, c, h);
    if (contrast(readableOn(solid), solid) >= 4.5) break;
    solidL += dark ? 0.01 : -0.01;
  }
  const t: Omit<Tokens, "onPrimary"> = dark
    ? {
        bg0: oklchHex(0.165, nc, h),
        bg1: oklchHex(0.195, nc, h),
        bg2: oklchHex(0.235, nc, h),
        bg3: oklchHex(0.275, nc, h),
        line: oklchHex(0.27, nc, h),
        border: oklchHex(0.33, nc, h),
        borderStrong: oklchHex(0.53, nc, h),
        text: oklchHex(0.94, nc * 0.4, h),
        muted: oklchHex(0.74, nc, h),
        faint: oklchHex(0.6, nc, h),
        page: oklchHex(0.185, nc, h),
        primary: oklchHex(solidL, c, h),
        primaryHover: oklchHex(solidL + 0.05, c, h),
        primaryText: oklchHex(0.8, Math.min(c, 0.13), h),
        primarySoft: oklchHex(0.29, c * 0.32, h),
        primaryLine: oklchHex(0.5, c * 0.7, h),
        danger: oklchHex(0.7, 0.17, 25),
        warning: oklchHex(0.82, 0.15, 80),
        success: oklchHex(0.75, 0.15, 150),
        playhead: oklchHex(0.8, 0.15, 80),
      }
    : {
        bg0: oklchHex(0.94, nc * 0.8, h),
        bg1: oklchHex(0.975, nc * 0.6, h),
        bg2: oklchHex(1, 0, h),
        bg3: oklchHex(0.93, nc, h),
        line: oklchHex(0.9, nc, h),
        border: oklchHex(0.84, nc, h),
        borderStrong: oklchHex(0.6, nc, h),
        text: oklchHex(0.22, nc, h),
        muted: oklchHex(0.47, nc, h),
        faint: oklchHex(0.56, nc, h),
        page: oklchHex(1, 0, h),
        primary: oklchHex(solidL, c, h),
        primaryHover: oklchHex(solidL - 0.05, c, h),
        primaryText: oklchHex(0.46, c, h),
        primarySoft: oklchHex(0.93, c * 0.22, h),
        primaryLine: oklchHex(0.72, c * 0.6, h),
        danger: oklchHex(0.52, 0.19, 25),
        warning: oklchHex(0.7, 0.15, 75),
        success: oklchHex(0.52, 0.14, 150),
        playhead: oklchHex(0.68, 0.16, 60),
      };
  return { ...t, onPrimary: readableOn(t.primary) };
}

/** The pairs a palette must pass: WCAG 2.2 AA, 4.5:1 for text, 3:1 for parts of controls. */
export function contrastChecks(t: Tokens): Array<{ name: string; ratio: number; minimum: number }> {
  const pair = (name: string, a: string, b: string, minimum: number) => ({ name, ratio: contrast(a, b), minimum });
  return [
    pair("text on window", t.text, t.bg0, 4.5),
    pair("other voices on the page", otherVoice(t), t.page, 3),
    pair("text on controls", t.text, t.bg2, 4.5),
    pair("muted text on panels", t.muted, t.bg1, 4.5),
    pair("accent text on panels", t.primaryText, t.bg1, 4.5),
    pair("text on selected", t.text, t.primarySoft, 4.5),
    pair("text on the accent", t.onPrimary, t.primary, 4.5),
    pair("accent on panels", t.primary, t.bg1, 3),
    pair("strong border on panels", t.borderStrong, t.bg1, 3),
    pair("notes on the page", t.text, t.page, 4.5),
  ];
}

// ---- CSS -----------------------------------------------------------------------------------

/** White or near-black, whichever reads better on `background`. */
export function readableOn(background: string): string {
  return contrast("#ffffff", background) >= contrast("#141418", background) ? "#ffffff" : "#141418";
}

const kebab = (name: string) => name.replace(/[A-Z]/g, (x) => `-${x.toLowerCase()}`);

/** The custom properties for the stylesheets: the tokens, plus the names the panels used
 *  before the redesign (style.css, mixer.css, ...), mapped onto them. */
export function cssVariables(t: Tokens, theme: Scheme): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const [name, value] of Object.entries(t)) vars[`--${kebab(name)}`] = value;
  Object.assign(vars, {
    "--background": t.bg0,
    "--panel": t.bg1,
    "--button": t.bg2,
    "--pressed": t.primarySoft,
    "--pressed-border": t.primaryText,
    // The mixer.
    "--console-bg": t.bg0,
    "--strip-bg": t.bg1,
    "--strip-edge": t.line,
    "--strip-highlight": "transparent",
    "--scribble-bg": t.bg2,
    "--scribble-text": t.text,
    "--fader-slot": theme === "dark" ? t.bg0 : t.border,
    "--fader-cap": t.text,
    "--fader-cap-line": t.primaryText,
    "--scale-text": t.faint,
    "--knob-body": t.bg3,
    "--knob-pointer": t.primaryText,
    "--knob-arc": t.primary,
    "--meter-bg": theme === "dark" ? t.bg0 : t.bg3,
    "--meter-off": t.bg2,
    "--meter-green": t.success,
    "--meter-yellow": t.warning,
    "--meter-red": t.danger,
    "--mute-on": t.danger,
    "--solo-on": t.warning,
    "--insert-slot-bg": t.bg0,
    "--insert-slot-text": t.muted,
    "--insert-slot-bypass": t.faint,
    // Text on the fixed signal colours (mute and solo buttons).
    "--on-danger": readableOn(t.danger),
    "--on-warning": readableOn(t.warning),
  });
  Object.assign(vars, drumGroupVariables(theme));
  return vars;
}

/** The drum grid's group colours (issue #338, variant A "Band" of its mock-ups in
 * docs/design/issues/338): one hue per group, found by a search for the largest difference
 * under simulated colour blindness and kept clear of the accent blue; lightness per theme.
 * `--drum-<group>` is the colour of hits, rails and marks, `--drum-<group>-text` the group's
 * name on its tinted band (4.5:1 or better). The name is always written, so colour is never
 * the only cue. */
const DRUM_GROUP_COLORS: Record<string, { h: number; c: number; light: number; dark: number }> = {
  crash: { h: 53, c: 0.15, light: 0.57, dark: 0.68 },
  china: { h: 170, c: 0.15, light: 0.56, dark: 0.74 },
  splash: { h: 190, c: 0.15, light: 0.6, dark: 0.8 },
  ride: { h: 99, c: 0.15, light: 0.62, dark: 0.84 },
  "hi-hat": { h: 14, c: 0.15, light: 0.5, dark: 0.81 },
  toms: { h: 333, c: 0.15, light: 0.5, dark: 0.72 },
  snare: { h: 293, c: 0.15, light: 0.65, dark: 0.74 },
  kick: { h: 210, c: 0.15, light: 0.6, dark: 0.8 },
  percussion: { h: 75, c: 0.03, light: 0.58, dark: 0.68 },
};

/** The drum grid's group colours as custom properties, for a theme. */
export function drumGroupVariables(theme: Scheme): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const [name, g] of Object.entries(DRUM_GROUP_COLORS)) {
    vars[`--drum-${name}`] = oklchHex(theme === "dark" ? g.dark : g.light, g.c, g.h);
    vars[`--drum-${name}-text`] = oklchHex(theme === "dark" ? 0.88 : 0.4, g.c * 0.65, g.h);
  }
  return vars;
}

/** The track colours of the CSS (trackheaders.css) that the light score view of the paper theme
 *  needs back, because the root has the dark ones. */
const PAPER_TRACKS = ["#2f68c4", "#0f7f7a", "#a8650a", "#7a4fc2", "#b8406a", "#4f7a1c"];

/** The paper theme: the light colours, for the score view only. Everything inside the score
 *  panel reads these custom properties, so the panel gets its own set. */
export function paperCss(accent: Accent): string {
  const light = { ...cssVariables(tokens(accent, "light"), "light") };
  PAPER_TRACKS.forEach((c, i) => {
    light[`--track-${i}`] = c;
  });
  const body = Object.entries(light)
    .map(([name, value]) => `${name}:${value}`)
    .join(";");
  return `:root[data-theme="paper"] .tl-panel[data-panel="score"]{${body};color-scheme:light}`;
}

/** Sets the theme on a document (the main window, and each pop-out window). Returns the tokens
 *  of the interface. */
export function applyTheme(root: HTMLElement, accent: Accent, theme: ThemeName): Tokens {
  const scheme = interfaceScheme(theme);
  const t = tokens(accent, scheme);
  for (const [name, value] of Object.entries(cssVariables(t, scheme))) root.style.setProperty(name, value);
  root.dataset.theme = theme;
  root.style.colorScheme = scheme;
  const doc = root.ownerDocument;
  let style = doc.getElementById("paper-theme");
  if (!style) {
    style = doc.createElement("style");
    style.id = "paper-theme";
    doc.head.append(style);
  }
  style.textContent = theme === "paper" ? paperCss(accent) : "";
  return t;
}

// ---- The score -----------------------------------------------------------------------------

function rgba(hex: string, alpha = 1): [number, number, number, number] {
  return [...channels(hex), alpha];
}

/** The notes of the voices not being written: halfway between the ink and the page, opaque,
 * so that staff lines don't shine through. */
function otherVoice(t: Tokens): string {
  const [ink, page] = [channels(t.text), channels(t.page)];
  const middle = ink.map((v, k) => Math.round(((v + (page[k] ?? v)) / 2) * 255));
  return `#${middle.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
}

/** The score renderer's colour roles (renderer.ts) from the tokens. */
export function scoreTheme(t: Tokens, theme: Scheme): Theme {
  const dark = theme === "dark";
  return {
    name: theme,
    background: rgba(t.page),
    roles: [
      rgba(t.text), // 0 ink
      rgba(t.borderStrong), // 1 staff line
      rgba(t.muted), // 2 bar line
      rgba(t.text), // 3 tab number
      rgba(t.muted), // 4 tab rhythm
      rgba(t.faint), // 5 bar number
      rgba(t.primaryText), // 6 section
      rgba(t.page), // 7 background
      rgba(t.faint), // 8 secondary
      rgba(t.danger), // 9 error
      rgba(t.primaryLine), // 10 region bar line
      rgba(t.primary, dark ? 0.32 : 0.18), // 11 cursor
      rgba(t.primaryText), // 12 cursor edge
      rgba(t.playhead), // 13 playhead
      rgba(t.primary, dark ? 0.16 : 0.09), // 14 selected bars
      rgba(t.playhead, 0.12), // 15 looped bars
      rgba(t.text, dark ? 0.38 : 0.32), // 16 ghost rest at the end slot (#333)
      rgba(dark ? t.bg0 : t.bg3), // 17 what the pages lie on
      rgba(t.border), // 18 a page's edge
      rgba(otherVoice(t)), // 19 the voices not being written (#792)
    ],
  };
}

// ---- The user's choice ---------------------------------------------------------------------

export function loadAccent(): Accent {
  try {
    const stored = localStorage.getItem("accent");
    return isAccent(stored) ? stored : DEFAULT_ACCENT;
  } catch {
    return DEFAULT_ACCENT;
  }
}

export function saveAccent(accent: Accent): void {
  try {
    localStorage.setItem("accent", accent);
  } catch {
    // Only a preference.
  }
}
