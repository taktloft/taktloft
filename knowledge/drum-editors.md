---
updated: 2026-12-30
area: competitors
---

# Drum editors: how others enter and edit hits

**Summary:** Toontrack's Grid Editor (EZdrummer 3, Superior Drummer 3) is the model for drum
editing: two tools on the keys 1 and 2, a pencil that inserts or removes on drag, a velocity lane
under the grid, selecting by note value, and new notes at the last velocity. Ableton Live has the
most complete velocity editing. FL Studio fills every 2nd, 4th or 8th step with one command.

**Related:** [virtual-instruments](virtual-instruments.md) (drum samplers),
[guitar-pro-feature-gap](guitar-pro-feature-gap.md) (what Guitar Pro has)

## Findings

### Toontrack Superior Drummer 3 and EZdrummer 3

- Superior Drummer 3.1: key 1 is the arrow tool, 2 the pencil; both work in the note area and the
  velocity lane. Dragging the pencil inserts or removes a note at every snap value. Arrow keys
  change the selected note; Ctrl (PC) + arrows move or nudge the selected notes; G toggles snap,
  Q quantizes, Shift+I inverts the selection. The Select menu picks e.g. only the eighth notes.
  **verified**: [3.1.0 release notes](https://www.toontrack.com/faq/release-notes-for-superior-drummer-3-1-0/), checked 2026-12-30
- The velocity lane has sliders for velocity, dynamics (spread) and randomize. **verified**: same
  release notes, checked 2026-12-30
- Both programs add new notes at the most recently set velocity. Toontrack's advice for hi-hats:
  draw eighths, select only the quarters, move them to another articulation; for swells, apply a
  velocity slope. **verified**: [How to program drums](https://www.toontrack.com/blog/how-to-program-drums/), checked 2026-12-30
- Alt+drag duplicates notes on the Mac; the pencil's pointer shows a minus over a note, because a
  click removes it. **verified**: [EZdrummer 3](https://www.toontrack.com/release-notes/ezdrummer-3/)
  and [Superior Drummer 3](https://www.toontrack.com/release-notes/superior-drummer-3/) release notes, checked 2026-12-30
- EZdrummer 3's Edit Play Style changes dynamics and the number of hits, and adds ghost notes to a
  snare pattern. **reported**: [Sound on Sound review](https://www.soundonsound.com/reviews/toontrack-ezdrummer-3), checked 2026-12-30

### Ableton Live 12

- B toggles Draw Mode: drag adds notes, a click on a note deletes it; Pitch Lock keeps a stroke in
  one row, Alt switches it. Outside it, arrows or dragging move the selected notes. **verified**:
  [Editing MIDI](https://www.ableton.com/en/manual/editing-midi/), checked 2026-12-30
- Velocity shows as colour saturation and as markers in a lane. Alt+vertical drag on a note changes
  it without the lane, Ctrl+up/down by 10. The lane takes freehand and straight-line drawing,
  ramps and randomizing; with a selection only the selected notes change. **verified**: same page,
  checked 2026-12-30

### Others

- FL Studio's channel rack: "Fill each 2/4/8 steps", and a graph editor (Ctrl+K) with velocity per
  step. **verified**: [Channel rack](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/channelrack.htm), checked 2026-12-30
- Cubase's drum editor inserts at the toolbar's Insert Velocity; dragging the drumstick inserts
  several notes; hits are diamonds coloured by velocity. **reported**:
  [Sound on Sound](https://www.soundonsound.com/techniques/cubase-midi-drum-editor), search summary, checked 2026-12-30
- Logic Pro for iPad: drag vertically in a step for its velocity (1 to 127), across steps for a
  ramp. **reported**: [Apple](https://support.apple.com/guide/logicpro-ipad/lpip92c1e9a1/ipados),
  search summary, checked 2026-12-30
- Guitar Pro 8's drum view enters notes by clicking kit elements; no velocity editing in it was
  found. **reported**: [Instrument views](https://www.guitar-pro.com/docs/gp8/display-options/instrument-views), search summary, checked 2026-12-30

## Dead ends

- Toontrack's manual pages (`toontrack.com/manual/…`) load their text by script: `curl` gets only
  the menu. Release notes and blog are readable (2026-12-30)
- Steinberg's help answers 403 or an empty script page, Apple's Mac guide 429 (2026-12-30)

## Open questions

- EZdrummer 3's own keys and modifiers on Windows: read the manual in a browser

## Changelog

- 2026-12-30: created (how drum editors handle tools, velocity and keyboard entry, for the drum
  grid's editing modes)
