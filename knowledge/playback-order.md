---
updated: 2026-11-16
area: notation, formats, audio
---

# Playback order and timing (repeats, endings, jumps, tempo, swing, grace notes)

**Summary:** alphaTab's playback controller defines the order bars are played in, and its
test file has 55 cases with expected bar orders. `crates/playback` follows those rules and
passes all 55 cases. alphaTab plays tempo changes in steps, without ramps. It swings only
exact eighth (or sixteenth) pairs. It shortens grace notes by group size. We ramp tempo
linearly in musical time and swing every onset by stretching the halves of each beat
continuously; both are our own choices and still need a check against Guitar Pro.

**Used by:** `docs/PLAN.md` §12.2 (playback compiler), `crates/playback`

**Related:** [groove-timing](groove-timing.md) (measured swing and microtiming);
[gp-file-format](gp-file-format.md) (how repeats, endings, directions and
triplet feel are stored)

## Findings

All facts below come from alphaTab's `main` branch, raw files read on 2026-11-16. The fetch
showed no commit SHA.
[MidiPlaybackController.ts](https://raw.githubusercontent.com/CoderLine/alphaTab/main/packages/alphatab/src/midi/MidiPlaybackController.ts),
[MidiFileGenerator.ts](https://raw.githubusercontent.com/CoderLine/alphaTab/main/packages/alphatab/src/midi/MidiFileGenerator.ts)
(about the first 80 % read), [Beat.ts](https://raw.githubusercontent.com/CoderLine/alphaTab/main/packages/alphatab/src/model/Beat.ts),
[MidiPlaybackController.test.ts](https://raw.githubusercontent.com/CoderLine/alphaTab/main/packages/alphatab/test/audio/MidiPlaybackController.test.ts).

- **Repeat count:** a close's count is the total number of plays; count 2 plays the range twice.
  **verified** (controller code and tests)
- **Nesting:** repeats nest on a stack. A close with no start goes back to the song start.
  Without alternate endings, each close keeps its own counter. When a later close repeats, the
  counters of the earlier closes reset ("start, A, close, B, close" plays A A B A A B). A close
  that is done does not repeat again after a Coda (test `interleaved-repeat-and-jump`).
  **verified** (tests; our implementation reproduces them)
- **Alternate endings:** the endings are a bitmask of passes. A bar with no mask inherits the
  mask of the last bar that had one, even if that bar was skipped. With endings, all closes of
  a repeat share one pass counter. The last close repeats even when its bar is skipped (tests
  `alternate-endings-1046`, `sign-only-in-last-ending`). A repeat without a close ignores its
  endings. **verified** (tests)
- **Jumps:** D.C., D.S. and D.S.S. are each taken once. They wait while a repeat will still
  come back over their bar. Segno targets are searched backwards first; Coda and Fine targets
  forwards first. "To Coda" and Fine only act after a jump "al Coda" or "al Fine". A missing
  target means no jump. After a jump, repeats play once and only the last alternate ending
  plays. After the Coda, repeats are normal again. **verified** (controller code and tests)
- **Tempo:** alphaTab applies tempo automations as steps at their position. Its code shows no
  interpolation for tempo; the only linear fade it has is for expression. **verified** for
  the part read; the tail of MidiFileGenerator.ts was not read.
- **Triplet feel:** alphaTab swings only a pair of plain eighths (sixteenths for the 16th
  feels) that starts on a pair boundary. The first note of the pair takes 2/3 (triplet),
  3/4 (dotted) or 1/4 (Scottish) of the pair. **verified** (code), the 2/3 factor inferred from
  the sums. Our continuous version gives the same result for those pairs and also moves
  sixteenths inside the pair and lone off-beat eighths (our choice).
- **Grace notes:** alphaTab gives a grace beat a playback length by group size: 1 grace note
  plays as a 32nd, 2 as 64ths, 3 or more as 128ths. **verified** (Beat.ts). Whether the time
  comes from the previous beat or the main beat was not found in the files read. We play "before
  beat" ones before the beat, "on beat" ones delay it, several in a row one after another, for
  their note value up to half of the note they take from (#797); imported ones last a 32nd at
  most. **unverified** against Guitar Pro.
- **Tempo ramps in Guitar Pro:** GPIF marks a tempo automation as `Linear`
  ([gp-file-format](gp-file-format.md)). Whether Guitar Pro ramps linearly in time or in beats
  is **unverified**. We ramp linearly in beats, which keeps both directions closed-form
  (a logarithm).

## Dead ends

- alphaTab's `RepeatGroup.ts`, `Automation.ts` and `MidiUtils.ts` were not read (2026-11-16).
  The tests were enough to pin down the order rules.

## Open questions

- Tempo ramps and grace-note timing in Guitar Pro itself: compare an exported WAV or MIDI from
  GP8 on Windows with ours.
- Should a repeat play again after D.C./D.S. ("con ripetizione")? alphaTab and we say no.

## Changelog

- 2026-11-16: created for the playback compiler (`crates/playback`): alphaTab's playback-order
  rules and test cases, tempo, triplet feel and grace notes.
- 2026-11-21: linked the new groove-timing note (measured swing). Reviewed the note; still current
