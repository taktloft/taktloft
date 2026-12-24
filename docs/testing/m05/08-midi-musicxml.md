<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Test: MIDI and MusicXML (#154, #155)

Files for this are in `files/`. "Your song" is one with bends, slides, palm mutes, chords, lyrics,
a repeat with endings and drums.

## Opening (#154, #155)

- [ ] **Open…** → `import-midi.mid`: *Night Train*, three tracks (guitar, bass, drums), 104 BPM, E
      minor, sections *Verse* and *Chorus*. The guitar has eighth notes with frets up to 3 in the
      verse and four strummed chords per bar in the chorus; the bass has quarter notes. A message
      asks you to check the rhythms, because the file was "played" a little off the grid.
- [ ] Drop `import-musicxml.mxl` (saved by MuseScore) on the window: *Evening*, a voice with chord
      names and lyrics, and a piano with two staves, a treble and a bass clef. The repeat signs are
      there, and no message shows.
- [ ] Open a MusicXML file and a MIDI file of your own, from another program: the notes, bars and
      tempo are right; what the message says fits.

## The window (#154, #155)

- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd> → **MusicXML**, with the demo song: below the options it says that
      bars of single tracks are cut at the song's bar lines. Untick **Guitar 2**: the sentence goes.
- [ ] The search (<kbd>Ctrl</kbd>+<kbd>K</kbd>) finds "MusicXML" and "MIDI file" and opens the window there.
- [ ] Close the window, open it again: the format and **Staves of guitar and bass** are remembered,
      also after a restart.

## MusicXML in MuseScore 4 and Dorico (#155)

- [ ] Save your song and the demo song as MusicXML and open them in **MuseScore 4**: same bars,
      notes, frets, chord diagrams, lyrics, repeats and sections. Bends and slides are there.
- [ ] The same in **Dorico**.
- [ ] In the demo song, the second guitar's own bars are tied over the shared bar lines; playing it
      sounds as in Taktloft.
- [ ] **Compressed (.mxl)** opens as well. **Tab** gives only the tab, **Standard notation** only the
      notes.
- [ ] Open the exported file in Taktloft again: it looks like the song.

## MIDI in a DAW (#154)

- [ ] Save your song as MIDI and open it in your DAW: one track per staff with its name, the tempo
      changes are right, the repeats are played out, the drums play a drum kit.
- [ ] Bends and slides sound right in tune. (The file says which bend range it uses. If the DAW's instrument
      ignores that, set it there: 2 semitones, or 12 if a track has wider bends.)
- [ ] Open the MIDI file in Taktloft again: the notes and note values are those of the song, on
      strings that can be played.

## Clipboard (#155)

- [ ] Copy two bars, paste into a text editor: ASCII tab, as before.
- [ ] Open a small MusicXML file in a text editor, copy everything, click a bar in Taktloft,
      <kbd>Ctrl</kbd>+<kbd>V</kbd>: its notes are there.

## Toolbar

- [ ] German, window 1280 pixels wide: the toolbar is one row and every button has its icon.
