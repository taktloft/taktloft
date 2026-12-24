---
updated: 2026-12-24
area: formats
---

# TuxGuitar files (`.tg`)

**Summary:** Two families under one extension. TuxGuitar 2 writes a ZIP archive with the song as
XML (format 2.x); TuxGuitar 1 wrote a binary format whose versions 1.0, 1.1, 1.2, 1.3 and 1.5 differ
a little. Taktloft reads all of these (#165). The formats before 1.0 (0.7 to 0.9) are not read.

**Used by:** `docs/PLAN.md` §3.7, `crates/io-tuxguitar`

**Related:** [gp-legacy-formats](gp-legacy-formats.md) (TuxGuitar's Guitar Pro readers);
[open-source-licences](open-source-licences.md)

## Findings

All from TuxGuitar's own readers and writers (`io/tg` in `TuxGuitar-lib` and `TuxGuitar-compat`,
github.com/helge17/tuxguitar, commit `2b52b5f8`, 2026-12-03, LGPL), read 2026-12-23. **verified**: one
song written by hand, saved by that code in all six versions, imports alike from each
(`crates/io-tuxguitar/tests/files/`); so do TuxGuitar's own reference files in 1.5 and 2.0.

- **Format 2.x:** entries `version.txt` ("TuxGuitar_file_format 2.0") and `content.xml`. TuxGuitar
  reads newer minor versions and refuses a newer major one. An XSD is in its tests
  (`tuxguitar_20.xsd`).
- **What a bar leaves out:** time signature, tempo, clef and key signature stay as in the bar
  before; repeats, endings, markers and the triplet feel don't.
- **Time:** `preciseStart` counts 11,531,520 to the whole note, and the song starts at one quarter
  (2,882,880). A voice can have gaps. The binary formats have no times: a beat starts where its
  voice ends so far.
- **Binary:** a length byte and the UTF-16 text "TuxGuitar File Format - 1.x", then the song. 1.0
  has one voice; 1.1 two; 1.2 adds date, copyright, writer, transcriber, comments and let ring;
  1.3 has a channel list, before that each track has its channel. Note effects are 3 bytes of
  flags in all of them.
- **Units:** strings count from the highest (1); velocities 15 (ppp) to 127 (fff) in steps of 16,
  a note without one is forte; key signatures 0–7 sharps, 8–14 one to seven flats; bends in
  quarter tones and tremolo bar in semitones, both over positions 0–12; repeats count the
  repetitions after the first time.
- **Percussion:** a track whose channel has bank 128. A note's sound is string value + fret, a
  General MIDI note.
- **Harmonics:** `data` is an index into the frets 12, 9, 5, 7, 4, 3 above the note.
- **Track offset:** semitones added to the sound: up is a capo, down a lower tuning.
- **Mute and solo:** in format 2.0 `<soloMute>` of a track, "solo" or "mute"; in the binary formats
  bits 0x01 (solo) and 0x02 (mute) of the track's flags, in 1.0 of the byte in front of its channel.
  Chorus, reverb, phaser and tremolo are channel values, 0 without the effect. **verified**:
  `TGSongReaderImpl`, `TGStream` (all versions) and `TGChannel` on `master`, read 2026-12-24
- **Strum:** the value is a note length; TuxGuitar waits an eighth of it from string to string.

## Open questions

- Formats 0.7 to 0.9: TuxGuitar still reads them (`TuxGuitar-compat`); worth it only if somebody has
  such files.

## Changelog

- 2026-12-24: mute, solo and channel effects (#757)
- 2026-12-23: created for the import (#165)
