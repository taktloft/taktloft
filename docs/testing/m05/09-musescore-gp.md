<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Test: MuseScore files and Guitar Pro files (#160, #161, #743)

Files for this are in `files/`. "Your song" is one with bends, slides, palm mutes, chords, lyrics,
a repeat with endings and drums.

## Opening MuseScore files (#160)

- [ ] **Open…** → `import-musescore-3.mscz` (saved by MuseScore 3): *Harbour Lights*, a guitar with
      notes and tab, and drums, 96 BPM, G major, no message. Guitar, bar by bar:
      1. palm mutes, then a strummed Em
      2. a triplet, a hammer-on, a slide, and a note that rings on
      3. first ending: a bend, a dead note, a natural harmonic
      4. second ending: a grace note, vibrato, tremolo picking, a strum
      5. a rest
- [ ] Play it: bars 1 to 3, then 1, 2 and 4, 5.
- [ ] Open the same file in **MuseScore 4**, save it there under another name, and drop that file on
      Taktloft: it looks the same. (No file saved by MuseScore 4 is among the project's tests, so this
      one matters.)
- [ ] Open MuseScore files of your own, from version 3 and from 4: notes, frets, repeats and tempo are
      right. If a message says that something was left out, that fits the song.
- [ ] A file from MuseScore 2 says that it is too old, and that MuseScore 3 or 4 can save it anew.

## Saving Guitar Pro files (#161)

- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: **Guitar Pro** is in the list and marked experimental.
- [ ] With the demo song it says that bars of single tracks are cut at the song's bar lines. Untick
      **Guitar 2**: the sentence goes.
- [ ] Save your song as Guitar Pro and open the file in Taktloft: it looks and plays the same, apart
      from what the window named.

## In Guitar Pro 8 (#161)

Nobody has opened these files in Guitar Pro yet: this is the test that decides whether the export
stays experimental.

- [ ] `export-guitar-pro-demo.gp` opens without an error: 32 bars, four tracks, 112 BPM, sections
      *Intro*, *Verse*, *Odd part*, *Chorus*. The guitars show notes and tab.
- [ ] `export-guitar-pro-techniques.gp` opens: *Harbour Lights* with the techniques of the list above.
- [ ] Both play, with a guitar, a bass and a drum kit that sound like ones.
- [ ] A song of yours in which you changed volume, pan, mute and a tempo, saved from Taktloft: the
      mixer and the tempo are the same in Guitar Pro.
- [ ] A strum with a length: open **Brush** on it in Guitar Pro. Is the position (before or on the
      beat) the one set in Taktloft? That it isn't the other way round is a guess.
- [ ] Save the file in Guitar Pro and open that in Taktloft: still the same song.

## Tremolo picking and trills from Guitar Pro (#743)

- [ ] Open a Guitar Pro 6, 7 or 8 song with tremolo picking and trills: the strokes through the stem
      are as many as in Guitar Pro (one is eighths, three are thirty-seconds), and a trill goes to
      the same fret.

## Pasting drum notes (#160)

- [ ] Open `paste-drums.musicxml` in a text editor and copy everything. In the demo song, click an
      empty place in the **Drums** track, <kbd>Ctrl</kbd>+<kbd>V</kbd>: two snare hits arrive, and a
      message says that 2 drum notes were left out, because the kit has no such sounds (cowbells).
