<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0008: Automation lanes

Status: built (M3-7), 2026-11-21: part A (model, document store, import, playback, audio,
engine API) and part B (panel, point editing, clipboard, arranger, handbook; decisions 10 to
13 and the last section). Plan §5.3, §9, §10.2, §12.2.

## Context

Plan §5.3 wants DAW-style lanes: breakpoints with curve shapes, per-track volume, pan (later
plugin parameters), the tempo as a lane on the same editor. Guitar Pro files already carry
such changes (GPIF automations of the channel strip, GP5 mix table changes), which were
dropped on import.

## Decisions

**1. Model** (`model::automation`, `Score::automation`). One `AutomationLane { id, target,
points }` per target; at most one lane per target. `AutomationTarget` is `MasterVolume`,
`TrackVolume(track id)` or `TrackPan(track id)`; plugin parameters are added as further
variants at the end (the codec stores the target as a tag byte plus the track's ID, new tags
are appended). A point is `AutomationPoint { id, bar, offset, value, shape }`: `bar` is the
index of a master bar and `offset` the whole notes into it (like `TempoChange` and
`Section`; the store keeps the bar's ID, decision 4). `value` is dB for volumes (`-60` to
`+6`, `-60` is silence) and `-1..1` for pans; `target.range()`, `target.accepts()` and
`target.neutral()` (0) say so. `lane.points` are ordered by (bar, offset, ID); two points at
one position are a jump (the later one counts from there). `Score::automation` is ordered by
lane ID and only lists lanes whose track exists.

**2. Curve shapes.** `shape` is the curve *from this point to the next*; the last point's
shape does nothing (its value holds, and before the first point the first value holds). With
`u` from 0 to 1 between the two points and `ease(u)` below, the value is
`from + (to - from) * ease(u)` **in the lane's own unit** (dB for volumes, so a Linear
volume fade is a constant dB per second, which sounds even):

| shape | `ease(u)` |
|---|---|
| `Step` | 0 for `u < 1` (the value jumps at the next point) |
| `Linear` | `u` |
| `Exponential` | `(e^(4u) - 1) / (e^4 - 1)`: slow start, fast end; 11.9 % at the middle |
| `SCurve` | `3u^2 - 2u^3` (smoothstep): zero slope at both ends; 15.6 % at 1/4, 50 % at 1/2 |

`model::CurveShape::ease` is the one definition. `u` is linear in **musical time**; playback
keeps it so across tempo changes (decision 7). Ease-out ("fast start") is not a shape; a
further variant can be appended, nothing else changes. JSON names: `step`, `linear`,
`exponential`, `sCurve`.

**3. Semantics.** Automation is a separate stage after the channel's fader and mute/solo,
which it doesn't touch. A **volume lane's dB is added to the fader's** (0 dB on the lane
means no change; the fader stays the user's trim), a **pan lane replaces the fader's pan**
while the song plays (the lane holds before its first point and after its last), the
**master volume lane** works the same way on the master volume. Playing without a lane
sounds exactly as before. A bar played twice (repeat, jump) plays its points twice; the
curve runs from the last point of one pass to the first of the next like from any point to
its neighbour in performance order (so a repeat that returns to a bar with a point at its
start ends a fade there with a jump or a ramp, depending on the shape on the last point).
A point behind the end of a bar that was shortened sits at the bar line.

**4. The tempo is not a lane in the model.** The tempo map is exact in closed form only for
steps and linear ramps (plan §10.2; `TempoMap` integrates 1/tempo), and `tempo_changes` with
`ramp_to_next` already are that. Part B shows the tempo as a lane on top of the same editor
and offers only **Step and Linear** for it, writing `Op::AddTempoChange`/`SetTempoChange`/
`RemoveTempoChange` (`ramp_to_next` = Linear). No model change. Curved tempo shapes would
need the tempo map to integrate numerically, a separate decision.

**5. Store** (`document`). Root map `automation`: lane ID to **one binary value per lane**
(`codec::encode_automation`: version 1, lane ID, target tag and track ID, then the points:
ID, master bar **ID**, offset as two i64, value f32, shape byte). Lanes are small, so
last-writer-wins per lane is the merge rule (two replicas editing one lane at once: one wins,
as for any map value; the same target added at once gives two stored lanes, the smaller lane
ID is shown on every replica, like decision 12 of ADR 0003). Because points hold the bar's
ID, inserting, moving and deleting master bars shifts, reorders and hides points by itself,
exactly as for tempo changes; the points of a deleted bar are hidden and come back with it
on undo, and `SetAutomationPoints` keeps hidden points. Removing a track only removes its
ID from the track list (as before), so its lanes are hidden (`read_automation` takes the
track IDs) and undo of the removal brings them back; `RemoveTrack` needed no change.
Operations, each one undo step and with an exact inverse (`Action::PutAutomation`, which
sets the stored bytes or deletes the lane):

- `Op::AddAutomationLane { target, points }`: creates the lane (`Document::created()` lists
  the lane ID, then the IDs of the points that came without one). Refuses a track that doesn't
  exist (`NotFound`), a target that has a lane (`AlreadyExists`), a bar that doesn't exist, a
  value out of range or not a number, a negative offset or a repeated point ID
  (`InvalidScore`).
- `Op::RemoveAutomationLane { lane }`.
- `Op::SetAutomationPoints { lane, points }`: replaces the points (a point given with its
  `PointAt::id` keeps its identity). A whole-lane replace was chosen over per-point
  operations: lanes are small, one value per lane keeps the format and the merge simple, and
  the UI edits a lane as a unit (drag, snap, paste). If per-point merging between
  collaborators turns out to matter, points can become map entries later (a format level).

`Change::Automation` reports a change to the read model. Decision 15 of ADR 0003 gains
**format level 3**: a new root container is ignored by older readers (the mixer containers
needed no bump for that reason), which would silently play without lanes and save a song
that looks unchanged; the level is still unreleased, so it was bumped rather than adding a
lazily written level. A level-2 build refuses level-3 documents cleanly (`NewerFormat`).
`io-native` needed no change (the snapshot holds everything; round trip tested).
**Format level 5** (#695): version 2 of a lane can target a drum's volume, and volumes go down
to -100 dB, which is silence. In version 1, -60 dB was: a version 1 lane is silent where it
holds -60 dB, and a fade that ends or starts there keeps its shape and ends at -60 dB,
which the lane then holds until its next point (a thousandth of full level).

**6. Import** (`io-gp`, `automation.rs`). A lane holds the change **relative to the start**:
its first point is the start value at bar 0, offset 0, and one point follows per later
change. Lanes are only made when some value differs from the start value after it.

- GPIF (7/8): `Track/RSE/ChannelStrip/Automations`, entries of `DSPParam_12` (volume) and
  `DSPParam_11` (pan) other than the first one in bar 0 (which stays the start value).
  `Linear` true gives `Linear` on that point, else `Step`; `Position` is a fraction of the
  bar, rounded to 1/1920 like tempo. Volume: fader 0-1 to dB with the taper the player
  uses for the start value (`model::db_from_gp_fader`, 40 log10(v / 0.8), moved from the
  player to model so both agree; unverified, note in `knowledge/gp-rse-sound.md`),
  minus the dB of the start fader, so the lane starts at 0 dB and the fader keeps the start
  volume. Pan: `2v - 1`, absolute, the start point being the start pan.
- GP5: beat mix table changes of volume and balance (0-16, balance 8 = centre) with their
  transition: a change taking `n` beats (read as quarter notes) is a `Linear` ramp from the
  value held until then to the new one over `n` quarters, else a `Step`. The change applies
  to the track it is in (the "applies to all tracks" flags are not read). alphaTab reads these
  as linear automations without a transition. The tempo of the mix table was already imported
  (steps; its transition is ignored).
- Not imported: GP7 master track automations other than the tempo (none seen), the
  instrument and effect changes of mix tables, sound automations.

**7. Playback** (`playback::automation`). `Performance::automation` has one
`AutomationCurve { target: Target::{MasterVolume, TrackVolume(i), TrackPan(i)}, knots }` per
lane with points (`i` is the index into `Score::tracks`, also the mixer channel). The lane's
points are placed once per **occurrence** of their bar (repeats and jumps unrolled like notes)
and turned into **knots (seconds, value) joined by straight lines**; every shape is
reduced to that so the audio thread only needs straight lines: Step is two knots with the
same value (the next point's knot at the same time is the jump; from that time on the later
knot counts), Linear is two knots, Exponential and SCurve are `SAMPLES` = 32 straight pieces
along `ease` at equal musical distances (largest error 0.25 % of the span: 0.15 dB of a
60 dB fade), and a Linear segment across a tempo change gets the same pieces, because `u` is
linear in musical time, not seconds. `value_at`, `value_before` (the value approaching a
time from the left, at a jump the earlier one) and `window` (cut a curve to a time range
exactly, since lines stay lines) are public.

**8. Audio** (`audio::automation`, `Graph`). `Cue::automation` travels with the sequences
(a play, a count-in, a loop and a re-cue after an edit use the same cue, so lanes are
re-sent exactly where notes are: `Player::recue` builds `Plan::automation` next to
`Plan::sequences`, and every write of the panels' API cues again while playing). The player
maps the curves onto the sequences' clock like it maps notes (`Timeline::automation`): from
the start position (cut with `window`; the count-in holds the value there), to the loop end,
with the loop's section once more when playback starts inside it, looped like the sequences.
The graph evaluates every lane **once per block at the block's end** (binary search over the
knots, no allocation, checked by tests with the allocation counter) into per-track gain and
pan arrays and the master gain, and feeds them into the existing `Ramp` smoothing
(`Mixer::targets_automated`: fader volume times the lane's gain, the lane's pan instead of
the fader's). **Resolution:** a block is at most 1024 frames (21 ms at 48 kHz) and the ramp
moves at most 1/512 per sample, so a fade is smooth and runs at most one block ahead, and a
jump takes about 10 ms; it is not sample-accurate (not needed for faders). After a cue the
gains **snap** to the value at the cue's position (no ramp from the old value), so a seek, a
loop start or a re-cue starts at the right level. The audio crate keeps its own copy of the
straight-line evaluation (it has no dependency on `model` or `playback`); a player test
checks that both agree. The mixer's fader and pan knob follow the lanes (decision 14).

**9. Engine API** (`engine::automation`; for part B and tests). Reads return JSON, writes
the binary update of `engine::protocol` like every write of the panels' API.

- `Engine::automation() -> String`: `{"lanes": [{"id", "target", "track", "trackIndex",
  "unit", "min", "max", "points": [{"id", "bar", "barId", "offset": [n, d], "value",
  "shape"}]}]}`. `target` is `"masterVolume"`, `"trackVolume"` or `"trackPan"`; `track` is
  the track ID or `null`; `unit` is `"dB"` or `"pan"`; points are in position order; `bar`
  is the master bar index.
- `Engine::automation_set(request) -> Result<Vec<u8>, Error>` with one of
  `{"op": "add", "target", "track"?, "points": [...]}`, `{"op": "set", "lane", "points":
  [...]}`, `{"op": "put", "target", "track"?, "points": [...]}` (replaces the points of the
  target's lane, adding the lane if there is none: what an editor wants) and
  `{"op": "remove", "lane"}`. A request point is `{"id"?, "bar" (index), "offset": [n, d],
  "value", "shape"? (default "linear")}`; a point with an `id` of an existing point keeps it.
  Each write is one undo step (Ctrl+Z through the normal edit command takes it back); a
  refused request (range, unknown bar, shape, target, existing lane) changes nothing and
  answers `Error::Request` or `Error::Document`.
- Devserver: `GET /api/automation`, `POST /api/automation/set`; desktop commands
  `automation`, `automation_set`. Writes cue the playing music again.
- The tempo lane uses the existing tempo operations (`inspect_set` with `tempo`, decision 4).

**10. Engine additions for the panel (part B).** `Engine::automation()` also answers what the
panel draws on: `bars` (each master bar's length as `[n, d]`), `signatures` (its time
signature, whose denominator is the beat the grid snaps to), `barIds`, `tracks` (track IDs by
index) and `tempo` (the tempo changes in order: `id`, `bar`, `offset`, `beatsPerMinute`,
`quartersPerMinute`, `beatUnit`, `ramp`). The tempo is still not a lane in the model
(decision 4). Its writes go through `inspect_set` as planned, which gained two optional fields
next to `tempo`: `tempoOffset` (`[n, d]` into the target's bar; the old operation only reached
a bar's start) and `tempoChange` (the ID of the change to set, which then also moves to the
target bar and offset, or to remove). The panel targets any bar through
`EditorApi::setAtBar`, which makes a cursor target on the bar's ID.

**11. Clipboard.** A clip of **whole bars** carries `Clip::automation`: per lane its target
kind (master volume, track volume, track pan), the clip staff that stands for the track (the
first copied staff of the track) and the points as offsets from the clip start with value and
shape (copied tracks and the master only; part of a bar, and paste special, carry none). The
text form appends them after the chords (older clips end earlier and read as without lanes).
Paste maps a track's lane to the track of each target staff its clip staff goes to (fan-out
and cross-track included; a repeat or fill lays the points out per copy) and writes whole
lanes with `SetAutomationPoints` inside the paste's undo group: **insert** adds (points after
the insertion move with their bars by themselves), **overwrite** drops the existing points of
the pasted bars in the lanes the clip has points for and adds the new, **merge** keeps all and
adds. Lanes the clip doesn't carry stay. Points are placed bar to bar by the clip's bar
lengths, an offset past a shorter target bar goes to the bar's end.

**12. Arranger.** Duplicating a section or bars adds copies of the points inside the range to
the same lanes, anchored to the new bars (`Op::SetAutomationPoints` after the bars are
inserted). Moving bars needs nothing (points hold bar IDs; tested). Deleting bars hides their
points as decision 5 says and undo brings them back (tested); later writes of the lane keep the
hidden points.

**13. The panel** (`ui/src/automation/`; panel `automation`, bottom edge, tabbed after the
track overview, **not shown in the default layout**, key F4). It has its own timeline of bars
(section names, numbers, the cursor's bar and the playhead like the overview), zoomed with the
buttons or Ctrl+wheel and scrolling to follow the cursor; **it is not aligned with the score's
columns** (ADR 0004; not required). All bars have the same width and a place inside a bar is a
share of it; curves are drawn linear in musical time. Lanes with points are shown, the others
sit behind the "Lane" picker (a chosen empty lane is only a UI state until its first point;
deleting the last point removes the stored lane). Editing: click adds (snap bar, beat, 1/8,
1/16 or off; Shift frees it), drag moves in time and value with a preview and **one `put` on
release** (ids kept; Ctrl/Alt fine steps; several selected points move together), Delete
removes, shape by toolbar or context menu, numeric fields (value, bar, beat) for one point,
arrows/Tab/Enter/Escape on the keyboard, Ctrl+Z/Y in the panel. The curves are drawn with
`ui/src/widgets/curve.ts`, a copy of `CurveShape::ease`; `ease-fixture.json` holds 32
values that a Rust test (`engine::automation`) and `scripts/automation.mjs` check against the
model and the TypeScript. The tempo lane selects, moves and deletes several points at once (decision 14),
offers Step and Linear, shows quarter notes per minute as its axis and the point's own beat
unit in the BPM field, and keeps its first point at the start of the song. Tests:
`npm run test:automation`, Rust tests in `edit/tests/` (clipboard, arranger, undo) and
`api_tests/`.

**14. Follow-up (2026-11-21).** *The mixer follows the lanes.* The mixer panel evaluates the
lanes itself (`ui/src/mixer/automated.ts`, with `valueAt` of `curve.ts`) instead of the engine
reporting the automated gain and pan with the meter levels. Reason: the engine is only cued
while playing, and a stopped song should show the value at the cursor too (a DAW's "read" mode);
one source in the UI serves both, from the data the automation panel already reads
(`GET /api/automation`, reloaded when the document changes). While playing the time is the
status' bar and offset (whole notes), stopped it is the start of the cursor's bar. A repeat's
pass is not told apart, which only differs between passes (documented in the handbook). A
volume lane is shown as fader plus lane dB (as the engine adds them, `-60` is silence), a pan
lane replaces the knob's value. The control keeps editing the trim: while it is held (and for
1.5 s after a key, 0.4 s after a release) it shows the trim, then goes back to the lane; strips
and knobs with a lane carry an "A" with a tooltip saying so. Per-strip memos round the value
(0.1 dB, 0.01 pan) so a steady value updates nothing; the status already updates once per
frame. *The tempo lane edits several points at once.* `inspect_set` gained `tempoEdits`
(`[{change, bar, offset?, tempo | null}]`, `TempoEditJson`): all edits are ops of one command, so
one undo step, a missing change refuses the whole command. The panel selects with Shift/Ctrl
click like the other lanes; the point at the start of the song keeps its place when a
selection moves, and one tempo change always remains.

## Left out of part B

- Open: ease-out shape, per-point merging for collaborators, plugin parameters as targets, the
  GP5 "applies to all tracks" flags, whether GP's mix table transition is in quarter notes,
  curved tempo shapes (decision 4).
