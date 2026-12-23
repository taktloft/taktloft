<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# ADR 0004, continued: the page view

How the page view breaks a song into systems and stacks them; part of
[ADR 0004](0004-layout-and-rendering.md).

- **Page view (M1, 2026-11-16).** `Layout::set_page(width)` cuts the columns into systems by
  total fit on their natural widths (next point; all columns are laid out first; the benchmark
  song takes 13 ms, the monster 58 ms in release builds, against 0.7 and 3 ms for the
  horizontal first screen), then justifies each system: a column's **fixed** part (what is
  before its first event: signatures, padding) stays, everything after it is stretched by the
  system's `scale` (≤ 2, last system ≤ 1.3). A stretched column is laid out again with that
  factor on demand (`ensure_shown`, ~0.1 ms each) for the systems the UI asks for; the
  natural columns stay as they are. A system after the first starts with a **start column**
  (opening bar line, clefs, the key of the previous bar; the volta line if an ending goes
  on), sent with the system's first column under the index `START | column`. The update's
  offsets are x within the system, followed by a table of systems (version 3). An edit
  lays out its column again, then `rebreak`; the engine answers with the changed columns the UI holds
  (`sent`). The playhead's x is inside the stretched system; the UI finds the system from
  the bar. Edit in page view: median 0.7 ms (benchmark) and 2.9 ms (monster), against 0.35
  and 1.7 ms horizontally. The UI shows a continuous vertical scroll; paper pages, margins
  and page breaks (plan §11 step 5) belong to printing in M4.
- **System breaking is a total fit (#168, 2026-12-23).** `breaking.rs`: the breaks with the
  least sum of costs over the song, a system's cost being the square of how much it is
  stretched; a last system that is nearly empty costs too, so it isn't left with a lonely bar.
  Dynamic programming over the bar lines in whole numbers, so a change continues from the
  changed bar and stops as soon as the rest of the table would come out the same; a property
  test compares that with breaking afresh. Systems before the edit can change too, if the
  whole gets better. A `BreakRule` per bar line (free, always, never) is where manual breaks
  and "N bars per system" (#147) plug in.
- **Vertical layout per system (#167, 2026-12-23).** Columns are laid out once, with every mark
  where the song-wide layout has it, and say which **row** of which staff each item belongs to
  (`rows.rs`). `placement.rs` reads each row's skyline (how far it reaches up and down per
  staff space) from the natural columns of a system, stacks the rows outwards from their
  staff and the staves below each other, and gets a `Placement`: a shift per row, the staves'
  tops and the height. Sending a column applies the shifts, so a system whose heights change
  is sent again but not laid out again. The update (version 8) has each system's height and
  staff tops; the UI only stacks the systems (`ui/src/view/systems.ts`).
  - *A row is one straight line per system:* "P.M.", chord names and words stay aligned, as in
    printed music, also where one bar alone would allow less.
  - *The horizontal view* is one endless system: were it stacked by its skylines, the staves
    would move with every high note typed. It keeps the song-wide places, and only where marks
    really collide the rows and staves beyond move outwards, by whole staff spaces, and never
    back until the song is opened again (`fit_line`). A song is checked once its last bar is
    loaded, not bar by bar.
  - *An edit can change much of a long song* (breaks ripple; the line's staves move). One
    answer holds the nearest columns (`RESEND_STAVES`) and names the others the UI holds as
    dropped; it asks for them when they come into view.
