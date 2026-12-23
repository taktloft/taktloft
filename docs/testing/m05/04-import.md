<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Test: opening files of other programs (#158, #163, #165)

The files are in `files/`. Four of them are the same short song ("Import test": guitar, bass and
drums, 10 bars). Open each with <kbd>Ctrl</kbd>+<kbd>O</kbd>.

## TuxGuitar (#165)

- [ ] <kbd>Ctrl</kbd>+<kbd>O</kbd>: the dialog shows `.tg` files. Open `import-tuxguitar.tg`. It
      opens in a tab of its own with the tracks Guitar, Bass and Drums.
- [ ] A message at the top right says: "Not in the song, because Taktloft can't take it over: texts
      above the bars." (The file has the words "the end" over bar 10.)
- [ ] Guitar, bars 1–4: open strings getting louder (*p*, *mp*, *f*, *fff*); a triplet, a bend
      ("full"), vibrato, a slide; hammer-on, "P.M.", "let ring", a dead note (x), a ghost note in
      brackets; a natural harmonic at fret 12, a small grace note 7 before the 8, a trill, tremolo
      picking.
- [ ] Bars 5–7: chord diagrams Em and C, strums down and up, a pick stroke, the words "One two three
      four", a repeat with a first and a second ending, a second voice in bar 7.
- [ ] Bars 8–10: staccato and two accents, slap, pop, tap, fade-in, a dip with the whammy bar, a tie.
- [ ] Press <kbd>Space</kbd>: guitar, bass and a rock beat play; bars 5 and 6 are played, then 5
      and 7.
- [ ] Close the tab and drag `import-tuxguitar-1.2.tg` (saved in the old format) from the file
      manager onto the window: the same song.
- [ ] Press <kbd>Ctrl</kbd>+<kbd>S</kbd>: Taktloft asks for a name for a `.tlft` file. The `.tg`
      file is not changed.

## Guitar Pro 3 and 4 (#158)

- [ ] Open `import-guitar-pro-4.gp4`: the same song. Bar 7 has one voice, bars 8 and 9 have no
      triplet feel, and the strong accent in bar 8 is missing: Guitar Pro 4 has none of these.
- [ ] Open `import-guitar-pro-3.gp3`: the same notes with fewer marks (no lyrics, palm mute, trill
      or chord diagrams). The message also names "vibrato of whole beats".

## Drums of Guitar Pro 6 (#163)

- [ ] Open `import-guitar-pro-6-drums.gpx`. No message appears. Show the drum grid
      (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>D</kbd>).
- [ ] Bar 1 plays a rock beat: crash, hi-hat, kick, snare; the last hi-hat is open.
- [ ] Bar 2, eight sounds: hi-hat closed, half open, open, pedal, ride, ride edge, ride bell,
      china.
- [ ] Bar 3: toms from high to low.
- [ ] Bar 4: snare twice, rim shot twice, side stick twice, crash, splash. The second track plays
      low and high congas.

## With your own files

- [ ] Open a few old `.gp3` and `.gp4` files and compare them with Guitar Pro 8.
- [ ] Open a `.gpx` file with drums and compare the drum sounds with Guitar Pro 8: above all the
      toms and which of the two crashes plays.
- [ ] Open the two exported drum tabs from the comment on #163.
