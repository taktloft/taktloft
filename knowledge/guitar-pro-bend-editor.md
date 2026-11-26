---
updated: 2026-11-26
area: competitors, notation
---

# Guitar Pro's bend and whammy-bar windows

**Summary:** GP8 edits a bend in its own Bend window (palette icon, Effects menu or **B**):
a graph with pitch from ¼ tone to 3 tones upwards and time across the note's duration
sideways, shaped by dragging blue points, plus a list of bend types (Bend, Release,
Bend/Release, Hold, Prebend, Prebend/Bend, Prebend/Release). The whammy bar has a sibling
window (pitch and curve). The docs say nothing about grids, snapping or adding points;
the file formats bound the curve: GP7/8 store origin, middle and destination (four points),
GP5 stores free points on a 0–60 time grid.

**Used by:** issue #107 (Taktloft's bend editor, `ui/src/inspector/bendeditor.tsx`)

**Related:** [gp-file-format](gp-file-format.md) (how the curves are stored and their units),
[guitar-pro-8-interface](guitar-pro-8-interface.md) (where the palette and windows sit),
[guitar-physical-model](guitar-physical-model.md) (how our engine plays the curve)

## Findings

- **Opening:** select a note, then the Bend icon in the Editing Palette, the Effects menu,
  or **B**. **verified**: [GP8 docs, Bends](https://www.guitar-pro.com/docs/gp8/playeffects/touch-effects/bends),
  checked 2026-11-26
- **Graph:** "The vertical axis adjusts the pitch of the bend, from ¼ tone to 3 tones. The
  horizontal axis adjusts the temporal progression of the bend, spread over the note's
  duration." The curve is shaped by moving blue points. **verified**: same page, 2026-11-26
- **Types** ("Editing options"): Bend, Release, Bend/Release, Hold (the notes must be tied
  first), Prebend, Prebend/Bend, Prebend/Release. Workflow: choose a type, set the pitch,
  adjust the timing. **verified**: same page, 2026-11-26
- GP8 can show the heard pitch of bends in standard notation (File > Stylesheet >
  Notation). **verified**: same page, 2026-11-26
- **Whammy bar:** its own window, opened from the palette's whammy-bar icon, where "pitch and
  curve" are set; a vibrato indication appears in the score. Its presets, range and points
  are not described. **verified**: [GP8 docs, Vibratos](https://www.guitar-pro.com/docs/gp8/playeffects/touch-effects/vibrato),
  checked 2026-11-26
- **GP6** had the same model: "drag the second blue dot to the ½ mark on the bend chart";
  types Bend, Bend/Release, Prebend, Prebend/Release, Bend + Vibrato. **reported**:
  [GP blog, Bends and vibrato in GP6](https://www.guitar-pro.com/blog/p/12520-bends-and-vibrato-in-guitar-pro-6),
  checked 2026-11-26
- **What the curve can hold** (from the formats, see [gp-file-format](gp-file-format.md)):
  GPIF (GP7/8) stores origin, middle (one value, two offsets) and destination, so a GP7/8
  bend has at most four points and the two middle points share a value (Bend/Release/Bend
  isn't storable). GP5 stores a list of points with time 0–60 (steps of 5 = twelfths of
  the note) and values 25 per quarter tone. **verified**: our importers
  (`crates/io-gp/src/gpif.rs`, `gp5.rs`), 2026-11-26
- **Tab notation** (GP and engraving convention): a curved arrow up from the fret number
  with the amount above ("¼", "½", "full", "1½", "2"), an arrow down for a release, a
  vertical arrow for a pre-bend. Taktloft draws this already (`layout::notation::bend_shape`,
  `bend_label`). **reported**: own knowledge of GP's output; MuseScore's
  [guitar bends](https://handbook.musescore.org/idiomatic-notation/guitar/guitar-bends)
  handbook uses the same labels, checked 2026-11-26
- **Others:** MuseScore 4 edits a bend's curve in the Properties panel by dragging the
  start or end point; the end point moves in ¼-tone steps. Dorico has start, middle and end
  handles in Engrave mode. **reported**: search summaries of the MuseScore handbook and
  Dorico docs, 2026-11-26

## Dead ends

- `guitar-pro.com/docs/gp8/playeffects/touch-effects/whammy-bar` is a 404; the whammy bar
  is on the Vibratos page (2026-11-26)
- No source found for GP's grid, snapping, adding/removing points, or a double-click to open
  the window; the docs' screenshots weren't readable through the fetcher (2026-11-26)
- No GP5 manual found for its bend dialog (2026-11-26)

## Open questions

- Does GP8's window snap to twelfths and quarter tones, and can points be added? Needs a
  look at GP8 itself (the owner has it).

## Changelog

- 2026-11-26: created for issue #107 (bend editor)
