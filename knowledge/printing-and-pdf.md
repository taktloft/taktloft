---
updated: 2026-12-24
area: platforms, rust, formats
---

# Printing from a webview, and writing PDF files

**Summary:** WebKitGTK 2.52 ignores the paper of `@page { size }` when it prints: the page setup
of the print operation decides, so the Linux app prints through `webkit2gtk::PrintOperation`
with the song's paper and no margins. Chromium (and so WebView2) takes the paper from `@page`.
SVG pictures print as vectors in both. PDF files are written with `pdf-writer` and `subsetter`
(both MIT OR Apache-2.0); text stays searchable with Identity-H fonts plus `ToUnicode`, and music
symbols are kept out of the extracted text with `ActualText`.

**Used by:** `crates/pdf`, `crates/engine/src/printout.rs`, `apps/desktop/src/print.rs`,
`ui/src/export/printing.ts`, [ADR 0004](../docs/adr/0004-page-view.md)

**Related:** [tauri-webview](tauri-webview.md) (the webviews), [rust-crates](rust-crates.md),
[music-fonts](music-fonts.md)

## Findings

### Printing (own measurements, 2026-12-24, WebKitGTK 2.52.6, Chromium of Playwright; verified)

- WebKitGTK prints an element of 210 mm × 297 mm at its true size on A4 only if the print
  operation's `GtkPageSetup` has that paper and margins of 0. Content narrower than the paper is
  laid out at a screen-dependent scale (100 mm came out as 106.7 mm), content wider than it is
  shrunk to fit: the pages have to be exactly as wide as the paper.
- A page box as high as the paper gives an empty sheet after each page (rounding); 1 px less
  doesn't. A wrapper with `overflow: hidden` around the picture still gave the empty sheets;
  the height has to be on the `<img>` itself (`object-fit: cover`).
- `<img>` with an SVG `blob:` URL prints as vectors in WebKitGTK and Chromium (`pdfimages -list`
  is empty).
- `run_dialog` of `PrintOperation` blocks until the user has chosen; `finished` and `failed` come
  later, and the operation has to be kept alive until then. The app was driven under Xvfb with
  `openbox` and `xdotool` through GTK's print window to *Print to File*.
- Tauri's `print()` is `window.print()` on Windows and `PrintOperation` without a page setup on
  Linux (source of wry 0.57.2, tauri 2.12.5): neither takes a paper size.
- `window.print()` doesn't say whether the user printed; `afterprint` only says that the window is
  gone. Not tried here: WebView2's real print window (needs Windows).

### PDF crates (read in their sources and Cargo.toml, 2026-12-24; verified)

- `pdf-writer` 0.16 (MIT OR Apache-2.0): writes objects by hand, no layout, few dependencies.
- `subsetter` 0.2 (MIT OR Apache-2.0): subsets OpenType fonts for PDF and gives the new glyph IDs.
  With CFF outlines (Bravura) the result goes in as `FontFile3` (`CIDFontType0C`), with TrueType
  outlines (Noto) as `FontFile2`.
- Text extraction: without `/ActualText ()` around them, music symbols come out as private-use
  characters between the words. poppler and MuPDF respect it.
- Embedding the fonts is fine: the SIL OFL 1.1 says in its text that documents made with a font
  don't have to be under it (`LICENSES/OFL-1.1.txt`; [music-fonts](music-fonts.md)).

### Size and speed (own measurement, release build, 2026-12-24)

| Song | Pages | PDF | Time |
|---|---|---|---|
| Benchmark (7 tracks, 25,000 notes) | 142 | 2.2 MB | 0.25 s |
| Generated (28 tracks, 200,000 notes) | 71 | 16.4 MB | 2.0 s |

## Dead ends

- `@page { size }` for the Linux app: ignored, see above.

## Changelog

- 2026-12-24: created (#151, #152)
