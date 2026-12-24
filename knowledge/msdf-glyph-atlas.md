---
updated: 2026-12-24
area: notation, rust, tooling
---

# Glyph atlas with multi-channel signed distance fields (MSDF)

**Summary:** Glyphs are drawn from an atlas of multi-channel signed distance fields, which
stay sharp at any zoom. `fdsm` 0.8 (MIT, pure Rust) generates them; it takes about one second
for 191 glyphs on one core, so the atlas is made at build time, not when the app starts. Our
atlas holds the SMuFL symbols and, in two fonts, Latin, Greek and Cyrillic text in 2048 × 1920
RGB pixels: 16 pixels per staff space for music, 48 pixels per em for text (32 for rare
characters), with a distance range of 4 pixels. The shader is msdfgen's: median of the three channels, scaled by the range in
screen pixels.

**Used by:** [ADR 0004](../docs/adr/0004-layout-and-rendering.md), `crates/layout/build.rs`,
`ui/src/renderer.ts`, `deny.toml` (advisory exceptions)

**Related:** [music-fonts](music-fonts.md) (the fonts and their licences),
[rust-crates](rust-crates.md) (versions and licences of the crates),
[tauri-webview](tauri-webview.md) (where the atlas is drawn)

## Findings

### Generator

- `fdsm` 0.8.0 (MIT, gitlab.com/Kyarei/fdsm): pure-Rust MSDF generation following Chlumský's
  thesis, with error correction and sign correction; depends on `nalgebra` 0.34 and `image`
  0.25 (used without default features: only pixel buffers). The ttf-parser loader moved to a
  separate crate, `fdsm-ttf-parser` 0.2.0 (MIT). **verified**: `cargo info`, crate source,
  2026-11-11
- Output orientation: a pixel row's y is the shape's y, so with font coordinates (y up) the
  image is upside down; flip rows. Float images hold values in 0…1 with 0.5 on the edge
  (`(distance / range + 0.5)` clamped). Error correction must run before sign correction and
  only works on `f32` images. **verified**: fdsm 0.8.0 source (`generate.rs`,
  `correct_error.rs`) and README, 2026-11-11
- Speed: 191 glyphs (Bravura at 12 px per staff space, Noto Sans ASCII at 40 px per em,
  4 px range) take about 1.0 s on one core of the VM in a release build, 1.07 s with error
  correction. **verified**: own measurement (throwaway probe), 2026-11-11
- What more scripts cost (#756; build script on 4 threads in a debug build, UI against the
  devserver). Latin-1 and Latin Extended-A in two fonts: 1024 × 1152, 3.5 MB, made in 1.7 s.
  With Greek, Cyrillic, Vietnamese, currencies and other signs: 2048 × 1920, 11.8 MB (3.8 MB
  gzipped), 4.5 s; loading takes the UI 45 ms plus 9 ms for the texture. All at 48 px per em
  would be 2048 × 2880. **verified**: own measurement, 2026-12-24
- 32 px per em is sharp for the bundled text fonts also at 500 % (Vietnamese, with two accents
  on a letter). **verified**: screenshots, 2026-12-24

### Shader (msdfgen README)

- `median(r, g, b) = max(min(r, g), min(max(r, g), b))`; `screenPxDistance =
  screenPxRange * (median − 0.5)`; `opacity = clamp(screenPxDistance + 0.5, 0, 1)`.
  **verified**: [msdfgen README](https://github.com/Chlumsky/msdfgen), checked 2026-11-11
- `screenPxRange` is "the distance field range in output screen pixels", e.g. range 2, a
  32 px field drawn at 72 px gives 4.5. It "must never be lower than 1"; below 2,
  antialiasing will likely fail. MSDF channels are linear, not sRGB. For 2D, a precomputed
  value per glyph works; we compute it per instance in the vertex shader from the quad's
  screen width. **verified**: msdfgen README, 2026-11-11
- The README gives no default pixel range; its example uses `-pxrange 4`. **verified**:
  msdfgen README, 2026-11-11

### Licensing

- An atlas generated from an OFL font is a graphic made with the font (OFL FAQ 1.1), so
  generating it at build time from the unchanged fonts is fine. See [music-fonts](music-fonts.md).
- `ttf-parser` (RUSTSEC-2026-0192) and `paste` (via nalgebra's `simba`, RUSTSEC-2024-0436)
  are flagged unmaintained; both are build dependencies only, listed as exceptions in
  `deny.toml`. A maintained alternative for outline loading is `skrifa` (fontations).
  **verified**: `cargo deny check`, 2026-11-11

## Dead ends

- Generating the atlas when the app starts: ~1 s single-threaded, far over the open-time
  budget (plan §16). (2026-11-11)
- `fdsm`'s former `ttf-parser` feature no longer exists in 0.8; use `fdsm-ttf-parser`.
  (2026-11-11)

## Open questions

- Scripts that the bundled fonts don't have (Chinese, Japanese, Korean) need glyphs generated on
  demand (in a background thread, cached) or another text path (ADR 0004).
- Whether 16 px per staff space is enough at small zoom on low-DPI screens (thin flag strokes);
  looked fine on 1× and 2× screenshots.

## Changelog

- 2026-12-24: size and times of the atlas with Greek and Cyrillic (#756); its outdated size
  corrected
- 2026-11-11: created in spike S2
