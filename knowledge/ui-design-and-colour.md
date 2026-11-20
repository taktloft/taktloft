---
updated: 2026-11-20
area: users, tooling
---

# UI design principles, 2026 trends and colour systems

**Summary:** 2026 UI writing favours restraint: familiar patterns, accessibility as a
baseline, and themes that follow the system. Glass effects belong to spatial and mobile
platforms. Nielsen's 10 heuristics and the Gestalt grouping principles are the standard
checklist. Palettes generated from one colour work best in a perceptual space (OKLCH, LCH or
HCT): Linear and Material 3 both do it, and fixing lightness per role keeps contrast
predictable. WCAG 2.2 AA requires 4.5:1 for text and 3:1 for UI parts and focus.

**Used by:** `docs/PLAN.md` §21 question 9 (redesign direction, decided 2026-11-20); `ui/src/theme.ts`;
[`docs/design/ui-redesign/`](../docs/design/ui-redesign/README.md)

**Related:** [guitar-pro-8-interface](guitar-pro-8-interface.md) (the layout we compete with),
[guitar-pro-user-complaints](guitar-pro-user-complaints.md) (complaint 3: UI, dark mode),
[docking-layout-and-windows](docking-layout-and-windows.md)

## Findings

**Trends (2026)**

- Agency and vendor blogs agree on these: a move away from flashy visuals toward
  purposeful interfaces, a return to predictable patterns, accessibility as a baseline, AI
  features users can check and override, and personalization. **reported**:
  [daisyUI trends 2026](https://trends.daisyui.com/ui-design-trends-2026/),
  [UXPin 2026](https://www.uxpin.com/studio/blog/ui-ux-design-trends-2025/),
  [raw.studio](https://raw.studio/blog/ui-and-ux-design-trends-for-2026-what-founders-and-designers-need-to-know/),
  checked 2026-11-20. Source quality is mixed (marketing blogs).
- The "Liquid glass" or glassmorphism look is tied to spatial computing (visionOS), not dense
  desktop tools. **reported**: same sources, 2026-11-20

**Principles**

- Nielsen's 10 usability heuristics (visibility of system status, match with the real world,
  user control, consistency, error prevention, recognition over recall, flexibility,
  minimalist design, error recovery, help) are rules of thumb, not strict rules. Sources
  disagree on the year: 1990 or 1994. **reported**:
  [The Decision Lab](https://thedecisionlab.com/reference-guide/design/nielsens-heuristics),
  [principles.design](https://principles.design/examples/10-usability-heuristics-for-user-interface-design),
  2026-11-20. The primary source, nngroup.com, wasn't read.
- Gestalt (proximity, similarity and grouping) governs how a layout is perceived; the
  heuristics govern how it works. **reported**, thin sources, 2026-11-20
- Colour: the 60-30-10 split (dominant neutral, secondary, accent). The accent is reserved
  for calls to action and highlights. A complementary colour works best as a small accent.
  NN/g: analogous schemes give low contrast, complementary ones high. **reported**:
  [NN/g colour](https://www.nngroup.com/articles/color-enhance-design/),
  [UXPin palette guide](https://www.uxpin.com/studio/blog/choose-color-pallete/), 2026-11-20
- Dark themes: avoid pure black (Material's commonly cited base is #121212), show elevation
  by lighter surfaces rather than shadows, use off-white text, and desaturate or lighten
  accents. **reported**: [uxcel](https://uxcel.com/blog/12-principles-of-dark-mode-design-627),
  [netguru](https://www.netguru.com/blog/tips-dark-mode-ui), 2026-11-20. Material's own page
  wasn't checked.
- WCAG 2.2 AA thresholds: text 4.5:1, large text (18 pt, or 14 pt bold) 3:1. Non-text 1.4.11
  requires 3:1 for component boundaries, states and focus indicators; disabled components are
  exempt. The thresholds are unchanged from 2.1. **reported**:
  [WebAIM](https://webaim.org/articles/contrast/),
  [Access Board](https://ictbaseline.access-board.gov/web-baselines/08Contrast/), 2026-11-20

**Palettes from one colour**

- Linear rebuilt its theme generator in LCH instead of HSL, from three inputs (base colour,
  accent, contrast) instead of 98 variables per theme. The contrast input makes high-contrast
  themes automatic. **verified** (their own post):
  [How we redesigned the Linear UI](https://linear.app/now/how-we-redesigned-the-linear-ui),
  checked 2026-11-20, read through search summaries.
- Material 3 starts from one source colour, converts it to HCT and builds tonal palettes of
  13 tones. Roles take fixed tones (for example primary at T40 in light), and the variants
  (Tonal Spot, Vibrant, …) assign tones differently. **reported**:
  [Android colour system](https://developer.android.com/design/ui/wear/guides/styles/color/system),
  [material-color-utilities](https://www.github.com/material-foundation/material-color-utilities/blob/main/make_schemes.md),
  2026-11-20. Sources disagree on five or six palettes (error separate).
- Radix's 12-step scales: steps 1–2 for app backgrounds, 3–5 for component backgrounds
  (normal, hover, selected), 6–8 for borders and focus, 9–10 for solid fills (the most
  saturated step), 11–12 for text. Light hues like amber need dark text on step 9.
  **reported**: [Radix: understanding the scale](https://www.radix-ui.com/colors/docs/palette-composition/understanding-the-scale),
  2026-11-20
- CSS relative colour syntax (`oklch(from var(--x) l c h)`) derives shades from one token.
  Support: Chrome 119+, Firefox 128+, Safari 16.4+. OKLCH doesn't guarantee contrast, so
  pairs still need checking. **reported**:
  [Chrome blog](https://developer.chrome.com/blog/css-relative-color-syntax),
  [web.dev](https://web.dev/articles/baseline-in-action-color-theme), 2026-11-20. Whether
  WebKitGTK 2.52 supports it wasn't checked; our engine computes sRGB in JS anyway.
- Music software: Ableton Live 12 has theme hue and intensity settings, contrast controls and
  OS light/dark awareness. Its stock dark theme draws contrast complaints. Bitwig has one
  scheme plus contrast controls. **reported**:
  [CDM on Live 12 themes](https://cdm.link/2024/05/makeover-live-12-themes/),
  [CDM on Bitwig themes](https://cdm.link/bitwig-themes/), 2026-11-20

**Own measurement**

- Our generator (`ui/src/theme.ts`, grown from the mockups' `palette.js`) fixes lightness per
  role and clamps the solid accent to L 0.54–0.60 (dark) and 0.42–0.54 (light). Measured
  2026-11-20 with `npm run test:layout` (a sweep of 2,160 picks over hue, lightness and chroma,
  both themes, 9 WCAG pairs each = 38,880 checks):
  - A dark accent at L 0.50 on a dark panel misses 3:1, which is why the dark band starts at 0.54.
  - With the light band up to 0.56, cyan (#00e5ff) gave 4.49:1 for white text: the band ends at 0.54.
  - 98 checks still failed: greens and cyans at middle lightness are too light for white text
    and too dark for black. Moving the accent's lightness away from the panels (up in dark,
    down in light, 0.01 per step) until one of them reaches 4.5:1 fixed all of them: 0 failures.

## Dead ends

- Search results for desktop-specific 2026 trends are thin; most trend articles target
  web and mobile (2026-11-20)
- Bitwig's official accent-colour options weren't found (2026-11-20)

## Open questions

- Does WebKitGTK 2.52 render `oklch()` and `color-mix()`? It matters only if we use them in
  CSS. Check it in the Linux app.

## Changelog

- 2026-11-20: own measurement updated to the built engine (light band 0.54, lightness nudge,
  the 38,880-check sweep); used by the Studio/Focus layouts in the app
- 2026-11-20: created for the UI redesign proposal (trends, principles, colour systems)
