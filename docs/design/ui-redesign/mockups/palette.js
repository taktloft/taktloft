// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Palette engine for the redesign mockups: every colour of the UI and of the score is derived
// from one primary colour in OKLCH. The primary keeps its hue and (within limits) its chroma;
// lightness is fixed per role and per theme, so any picked colour gives readable text.
// Works in a browser (sets CSS custom properties) and in Node (contrast report).

export const PRESETS = {
  red: { l: 0.5, c: 0.16, h: 25 },
  green: { l: 0.5, c: 0.12, h: 150 },
  blue: { l: 0.5, c: 0.15, h: 258 },
  purple: { l: 0.5, c: 0.16, h: 300 },
};

// --- OKLCH <-> sRGB -------------------------------------------------------------------------

function oklchToLinear(l, c, h) {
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

const inGamut = (rgb) => rgb.every((v) => v >= -1e-4 && v <= 1 + 1e-4);
const encode = (v) => {
  v = Math.min(1, Math.max(0, v));
  return v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055;
};
const decode = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);

/** OKLCH to sRGB hex; chroma is reduced until the colour fits sRGB (hue and lightness kept). */
export function hex(l, c, h) {
  let rgb = oklchToLinear(l, c, h);
  for (let lo = 0, hi = c, i = 0; !inGamut(rgb) && i < 24; i++) {
    const mid = (lo + hi) / 2;
    rgb = oklchToLinear(l, mid, h);
    if (inGamut(rgb)) lo = mid;
    else hi = mid;
    if (i === 23) rgb = oklchToLinear(l, lo, h);
  }
  return "#" + rgb.map((v) => Math.round(encode(v) * 255).toString(16).padStart(2, "0")).join("");
}

/** sRGB hex (from a colour picker) to OKLCH. */
export function toOklch(value) {
  const n = parseInt(value.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => decode(v / 255));
  const l = Math.cbrt(0.4122214708 * r + 0.5363015264 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { l: L, c: Math.hypot(A, B), h: ((Math.atan2(B, A) * 180) / Math.PI + 360) % 360 };
}

function luminance(value) {
  const n = parseInt(value.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => decode(v / 255));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 2 contrast ratio. */
export function contrast(a, b) {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

// --- The palette ------------------------------------------------------------------------------

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

/**
 * All design tokens for one primary colour and theme. Neutrals carry a trace of the primary's
 * hue (chroma ≤ 0.012) so the whole window feels tinted without looking coloured.
 */
export function palette(primary, mode = "dark") {
  const h = primary.h;
  const c = clamp(primary.c, 0, 0.2); // a grey pick gives a graphite theme
  const nc = Math.min(0.012, c * 0.09); // neutral tint
  const dark = mode === "dark";
  // The solid primary (buttons, active toggles, fader caps): the user's lightness, kept in a band
  // where white text on it stays readable in both themes.
  const solidL = dark ? clamp(primary.l, 0.54, 0.6) : clamp(primary.l, 0.42, 0.56);
  const t = {};
  if (dark) {
    Object.assign(t, {
      bg0: hex(0.165, nc, h), // window, behind panels
      bg1: hex(0.195, nc, h), // panels
      bg2: hex(0.235, nc, h), // controls, raised
      bg3: hex(0.275, nc, h), // hover
      line: hex(0.27, nc, h), // separators
      border: hex(0.33, nc, h), // control borders
      borderStrong: hex(0.53, nc, h),
      text: hex(0.94, nc * 0.4, h),
      muted: hex(0.74, nc, h),
      faint: hex(0.56, nc, h),
      page: hex(0.185, nc, h), // score background
      primary: hex(solidL, c, h),
      primaryHover: hex(solidL + 0.05, c, h),
      primaryText: hex(0.8, Math.min(c, 0.13), h), // accent text and icons on panels
      primarySoft: hex(0.29, c * 0.32, h), // selected rows, pressed toggles
      primaryLine: hex(0.5, c * 0.7, h),
      danger: hex(0.7, 0.17, 25),
      warning: hex(0.82, 0.15, 80),
      success: hex(0.75, 0.15, 150),
      playhead: hex(0.8, 0.15, 80),
    });
  } else {
    Object.assign(t, {
      bg0: hex(0.94, nc * 0.8, h),
      bg1: hex(0.975, nc * 0.6, h),
      bg2: hex(1, 0, h),
      bg3: hex(0.93, nc, h),
      line: hex(0.9, nc, h),
      border: hex(0.84, nc, h),
      borderStrong: hex(0.6, nc, h),
      text: hex(0.22, nc, h),
      muted: hex(0.47, nc, h),
      faint: hex(0.62, nc, h),
      page: hex(1, 0, h),
      primary: hex(solidL, c, h),
      primaryHover: hex(solidL - 0.05, c, h),
      primaryText: hex(0.46, c, h),
      primarySoft: hex(0.93, c * 0.22, h),
      primaryLine: hex(0.72, c * 0.6, h),
      danger: hex(0.52, 0.19, 25),
      warning: hex(0.7, 0.15, 75),
      success: hex(0.52, 0.14, 150),
      playhead: hex(0.68, 0.16, 60),
    });
  }
  // Text on the solid primary: whichever of white or near-black reads better.
  t.onPrimary = contrast("#ffffff", t.primary) >= contrast("#141418", t.primary) ? "#ffffff" : "#141418";
  return t;
}

/** The score renderer's colour roles (renderer.ts) from the tokens. */
export function scoreRoles(t, mode = "dark") {
  const a = (value, alpha) => [value, alpha];
  return {
    background: t.page,
    roles: [
      a(t.text, 1), // 0 ink
      a(mode === "dark" ? t.borderStrong : t.borderStrong, 1), // 1 staff line
      a(t.muted, 1), // 2 bar line
      a(t.text, 1), // 3 tab number
      a(t.muted, 1), // 4 tab rhythm
      a(t.faint, 1), // 5 bar number
      a(t.primaryText, 1), // 6 section
      a(t.page, 1), // 7 background
      a(t.faint, 1), // 8 secondary
      a(t.danger, 1), // 9 error
      a(t.primaryLine, 1), // 10 region bar line
      a(t.primary, mode === "dark" ? 0.3 : 0.16), // 11 cursor
      a(t.primaryText, 1), // 12 cursor edge
      a(t.playhead, 1), // 13 playhead
      a(t.primary, mode === "dark" ? 0.16 : 0.08), // 14 selected bars
      a(t.playhead, 0.12), // 15 looped bars
    ],
  };
}

/** Sets the tokens as CSS custom properties (--bg0, --primary-text, …). */
export function apply(t, root = document.documentElement) {
  for (const [k, v] of Object.entries(t)) root.style.setProperty("--" + k.replace(/[A-Z]/g, (x) => "-" + x.toLowerCase()), v);
}

/** Contrast pairs the palette must pass (WCAG 2.2 AA: 4.5 text, 3 for UI parts). */
export function checks(t) {
  return [
    ["text on bg0", contrast(t.text, t.bg0), 4.5],
    ["text on bg2", contrast(t.text, t.bg2), 4.5],
    ["muted on bg1", contrast(t.muted, t.bg1), 4.5],
    ["primaryText on bg1", contrast(t.primaryText, t.bg1), 4.5],
    ["text on primarySoft", contrast(t.text, t.primarySoft), 4.5],
    ["onPrimary on primary", contrast(t.onPrimary, t.primary), 4.5],
    ["primary on bg1 (UI)", contrast(t.primary, t.bg1), 3],
    ["borderStrong on bg1 (UI)", contrast(t.borderStrong, t.bg1), 3],
    ["ink on page", contrast(t.text, t.page), 4.5],
  ];
}
