---
updated: 2026-12-25
area: competitors, notation, sounds
---

# Guitar Pro 8's feature set, and what Taktloft lacks (2026-11-25)

**Summary:** The official GP8 manual (guitar-pro.com/docs/gp8) lists ten chapters. Compared with
it, Taktloft at the end of M3 has the editing core, the techniques with playback, a mixer with
plugins, repeats, chords, lyrics, automation, polymeter and a drum kit. It lacks, in order of
weight: sounds and instruments beyond guitar, bass, drums and General MIDI (GP8's "Orchestra"
and keyboard families); output (print, PDF/PNG/SVG, MIDI, MusicXML, ASCII; audio export
exists since 2026-12-03, without a sample-rate choice or AIFF);
part of the notation that GP8 draws (numbered notation,
ornaments, fingering); design mode (manual breaks, bars per system, #147); GP8's tools (scales, transposition, tuner, MIDI capture, line-in, assistants,
command palette, file protection); and the audio track. The gap list of issue #97 is built
from this note; since 2026-11-27 every gap is a GitHub issue labelled `gp-parity`, its ID
(N1, S8, F4 …) at the start of the title.

**Used by:** the `gp-parity` issues and the parity milestones (`docs/PLAN.md` §17); `docs/PLAN.md` §12.7
(sounds for every instrument)

**Related:** [drum-editors](drum-editors.md) (how drum editors enter hits); [guitar-pro-8-interface](guitar-pro-8-interface.md) (GP8's screen layout),
[guitar-pro-user-complaints](guitar-pro-user-complaints.md) (what users dislike),
[guitar-pro-8-baseline](guitar-pro-8-baseline.md) (speed), [gp-file-format](gp-file-format.md)
(what GP files store, and what the importer skips), [virtual-instruments](virtual-instruments.md),
[sound-content-licences](sound-content-licences.md) (free libraries per instrument family),
[guitar-pro-tab-entry](guitar-pro-tab-entry.md) (GP8's keyboard entry and shortcut table)

## GP8's features, by manual chapter

All **verified**: the official manual pages under
[guitar-pro.com/docs/gp8](https://www.guitar-pro.com/docs/gp8/basics/first-steps/main-screen),
read 2026-11-25 through a summarizing fetcher (pages named below).

- **Notation and score** (`score/…`): notation types per track: standard, tab, slash
  (rhythmic), jianpu (numbered), any combination; single or grand staff (split/merge staves);
  clefs (treble, bass, C3, C4, octave clefs), key and time signature (the time-signature
  window sets beaming), triplet feel, free time, double bar, single and double repeat sign
  (simile), repeat start/close, alternate endings, directions (coda, double coda, segno, segno
  segno, fine, 11 jumps), 8va/8vb/15ma/15mb; durations to 1/64, dots, double dots, triplets,
  custom and **nested** tuplets, ties, fermata (short/medium/long, across all tracks),
  accidentals incl. double sharp/flat, enharmonic change, courtesy accidentals, dynamics
  ppp–fff, crescendo/decrescendo with target dynamic; chord (library with search, alternative
  diagrams, name styles classical/jazz/rock), slash, extended barre, timer (elapsed time), free
  text, section, stem direction, beaming control (auto, force, break, break secondary, force
  groups); 4 voices; lyrics; drums and percussion (staff input with keypad, drum view, MIDI
  notes 27–87, stick or brush stroke); assistants: Let Ring, Palm Mute, Bar Arranger,
  Automatic Finger Positioning, Move/Copy/Swap Voices, Check Bar Duration. (Pages: score/note,
  symbols/bars, /note, /notation, score/track-settings/*, score/assistant.)
- **Effects** (`playeffects/…`, `symbols/effects`, 56 palette symbols): ghost, accent, heavy
  accent, staccato, legato slur, let ring, sustain pedal, palm mute, dead note, fades, natural
  and artificial harmonics, bend, grace notes (before/on the beat), upper/lower mordent, turn,
  inverted turn, trill, hammer-on/pull-off, tremolo picking, tapping, legato and shift slide,
  slide in/out (4 kinds), slight/wide left-hand vibrato, whammy bar, slight/wide bridge
  vibrato, quarter-tone bar, wah (open/closed), arpeggio and brush (up/down), rasgueado,
  pick stroke, left- and right-hand fingering, string number, slap, pop, finger/thumb golpe,
  pick scrape (up/down), dead slap, piano sustain pedal.
- **Sound** (`audio/…`): two engines per track, **RSE** (sampled "Realistic Sound Engine":
  guitars, basses, drums, "other instruments") and **MIDI** (wavetable, General MIDI); sound
  library by category (acoustic guitars, electric guitars, basses, keyboards, others) plus a
  *Signatures* menu: 265 presets (97 clean, 89 overdrive, 72 distortion, 4 jazz, 2 twelve-string,
  1 electric sitar); sound bank (raw sample set; mono/stereo, microphone positions); effect
  pedalboard of up to 6 slots on RSE tracks (appendix: 11 guitar amps, 3 bass amps, 39 pedals);
  song mastering with up to 3 of 14 studio effects; sound-change automation; drum mix (volume
  and pan per drum element); playing style (pick, fingers, picking, bass slap), palm-mute
  amount, accentuation, automatic let ring, automatic brush; "stringed instrument" switch (off =
  piano mode); mixer ("global view") with 3-band EQ per track, focus/unfocus track; MIDI output
  on up to 4 ports with banks and channels; audio-latency calibration for RSE vs MIDI.
  (Pages: soundsetup/*, appendix/effects, appendix/signature-sounds, audio/midi.)
- **Playback**: tempo and metronome (visual metronome and countdown), speed as percent
  (10–300 %, presets 25–100 %), fixed BPM (10–300), **speed trainer** (start/end percent,
  repetitions, increment), loop, fixed tempo overriding automations, decimal tempos and below
  30 bpm, +/- keys change speed by 5 % during playback. (Pages: audio/playback/speed,
  basics/intro/whats-new.)
- **Audio track**: one audio file (MPEG, M4A, WAV, FLAC, AIFF, OGG), manual sync points
  between entry and exit brackets (import/export them as tempo automations), plays linearly
  (ignores repeats, codas), unaffected by effects/automations; can be embedded in the file;
  "Extract Audio File" to MP3. No automatic alignment. (Page: audio/backing-track.)
- **Tools** (`tools/…`): chord diagrams; scale diagrams and **Scale tool** (> 1,000 scales,
  plays them, "find scales in selection"); **transposition** (semitones, chromatic interval,
  diatonic, chord diagrams and key signature optional, selection or all tracks); **MIDI
  capture** beat by beat (keyboard, MIDI guitar); **polyphonic tuner**; **line-in** (play a real
  guitar through the track's sound: input gain, effect chain, noise gate, limiter, lock);
  **command palette** (Ctrl+E); **file protection** (finalize, password for editing or
  opening; "basic"); Fretlight guitar support (page not retrieved).
- **Views** (`display-options/…`): panels (palette F2, inspectors F5/F6, global view F8);
  instrument views: guitar fretboard (click to add, left-handed), keyboard, drum view (staff and
  MIDI sub-views), all mouse-enterable; notation types; **design mode** (drag bar width, beat
  position, bars per system); page modes (vertical, horizontal, grid, scroll) and screen modes
  (vertical, horizontal); track visibility; zoom; stylesheet options.
- **Stylesheet** (`preferences-stylesheet/…`, F7): five tabs: page and score format, systems and
  staves, header and footer, texts and styles, notation (about 40 switches, e.g. hide
  dynamics, beams on rests, HoPo labels, "C" for 4/4, real pitch for bends, fingering types
  T1234/P1234 and pimac etc.). Preferences: general, interface, notation errors, user info,
  audio/MIDI. Details of three tabs below.
- **Import**: ASCII tab, MIDI, MusicXML, PowerTab, TablEdit, batch converter. **Export**: audio
  (MP3, WAV, OGG, FLAC, AIFF; selection only; per-track files; with or without metronome and
  count-in), ASCII, MIDI, MusicXML, PDF, PNG (resolution, selection, transparent background),
  SVG; printing. (Pages: import-export/*.)
- **New in GP8** (whats-new): audio track, nested tuplets, scale diagrams, pedalboard, command
  palette, design-mode improvements, drum mix, focus/unfocus track, audio note settings
  (offset, duration, velocity per note), locked line-in sound, piano fingerings and pedal
  marks, fixed tempo, chord and diatonic transposition, quarter-tone bar, slash notation,
  courtesy accidentals, resizable selection.
- **mySongBook**: paid song shop inside GP (out of scope for us).

### Stylesheet details (read 2026-12-03, for #145)

- **Header and footer** (**verified**,
  [stylesheet/header-footer](https://www.guitar-pro.com/docs/gp8/preferences-stylesheet/stylesheet/header-footer)):
  fields `%TITLE%`, `%SUBTITLE%`, `%ARTIST%`, `%ALBUM%`, `%WORDS%`, `%MUSIC%`, `%TABBER%`,
  `%COPYRIGHT%`, `%PAGE%`, `%PAGES%`; the labels can be changed; each text is aligned left,
  centre or right; the first page and the other pages are set separately.
- **Page format** (**verified**,
  [stylesheet/page-format](https://www.guitar-pro.com/docs/gp8/preferences-stylesheet/stylesheet/page-format)):
  12 preset paper formats plus custom, portrait or landscape, margins, an overall proportion
  (scale). The page gives no units and no default values.
- **Notation** (**verified**,
  [stylesheet/notation](https://www.guitar-pro.com/docs/gp8/preferences-stylesheet/stylesheet/notation)):
  lists "Hide rhythmic in tablature when standard notation is visible" and "Hide dynamics".
  Hiding tempo marks, chord diagrams and bar numbers is not on that page (where GP8 offers
  them, if at all, is unchecked). Whether "Hide dynamics" also hides hairpins is unchecked;
  Taktloft's switch hides both (#136).
- **Forcing the default stylesheet** (**reported**, search-result summary, not confirmed in the
  manual): Preferences → General → "Force stylesheet" applies the user's default stylesheet to
  files as they are opened.

## Where Taktloft stands (checked in code and handbook, 2026-11-25)

**verified**: this repository at the commit of this note; method: handbook pages, `crates/model`,
`crates/layout` (glyph list and drawing code), `crates/io-gp` (what `skip` counts),
`crates/player` (sound choices), `ui/messages/en.json`.

- Has: tab, standard and drum notation; 4 voices; durations from the longa to the 256th, tuplets of any ratio (two levels), ties, grace notes, rests; palm mute, let ring, dead, ghost,
  vibrato, hammer/pull, tapping, slides, harmonics, bends (presets), whammy, trills, tremolo
  picking, slap/pop/tap, fades, strokes, accents/staccato/tenuto; chord diagrams; lyrics;
  sections; repeats, endings, jumps; time/key signatures; triplet feel; polymeter; swing and
  grooves; automation (tempo, volume, pan); capo and tuning; copy/paste v2; arranger;
  drum grid; mouse editing; mixer with VST3/CLAP inserts and instruments; GM SoundFont; guitar
  and bass engine with amp; Rock Kit; speed 25–150 %, loop, metronome, count-in (one bar);
  `.tlft`; import of GP3 to 8 and TuxGuitar.
- Everything stored is drawn; the glyph list has no ornament glyphs.
- No model or UI for: ornaments (mordent,
  turn), wah, dead slap, fingering marks, numbered notation (N10 #288), transposition setting,
  beaming and stem control, courtesy accidentals, piano pedal.
- No: print, PDF/PNG/SVG, MIDI/MusicXML/ASCII export, MusicXML or ASCII
  import, design mode, scale/transposition/tuner/capture/line-in tools,
  speed trainer, file protection, audio track, MIDI input, instrument views
  (fretboard, keyboard), sound-change automation, per-element drum mix, playing-style settings.
- Sound: tracks play GM (MuseScore General, 128 programs), the guitar/bass engine, the Rock
  Kit or any CLAP/VST3 instrument. GP's *Orchestra* and keyboard families therefore play, but
  with General MIDI quality.
- Since this check (2026-11-26): semitone and octave transposition keys for the selection
  (#115); the search (Ctrl+K) runs commands, a partial answer to GP's command palette.
  2026-12-24: pages, GP's page modes and the panel *Page and style* (#143, #144, #146, #150)
  cover most of GP's stylesheet; what is left out is listed in the handbook
  (`how-to/stylesheet.md`, "Not offered"). 2026-12-23: free text, triplet-feel and free-time marks
  (#138, #139), strum length and position (#367). 2026-12-03: dynamics drawn
  under the staff where they change, with GP's "Hide dynamics" switch (#135); tempo marks
  (♩ = 120, with their text, accel./rit.) above the system, with "Hide tempo" (#137, PR #366);
  stroke marks (#140): brush and arpeggio arrows left of the chord on standard and tab staves,
  pick strokes as down-bow/up-bow signs in the marks lane, all six set from the Edit panel;
  crescendo and decrescendo hairpins (#136): imported from GP6–8 files (GP3–5 have none), drawn
  under the staff, set from the Note tab and played as a velocity ramp to the next dynamic
  that held notes follow too (#390); notation per track (#141): standard notation, tab or both
  for each fretted track, single or grand staff (split and merge) for any instrument but drums,
  guitars and basses, imported from GP5–8, set in the Track tab; a piano's two staves joined by a brace and shared
  bar lines, notes moved between them (#142). Audio export (#157): WAV, FLAC, MP3 and Ogg
  Vorbis (GP's "OGG" is Vorbis), of the song, the selection or the loop, as the mix or one file
  per track, with or without metronome and count-in. Still missing against GP8: choosing the
  sample rate (#396) and AIFF (#397). Encoder crates: [rust-crates](rust-crates.md).
  2026-12-10/13: Add Track lists all 128 General MIDI instruments and the kit (#483, #484), and
  every instrument but the drums gets strings and tab, as in GP, so a piano or violin is
  entered as frets; a grand staff has guitar strings above and bass strings below (#553).
  Entering notes by pitch on a staff without tab is still missing (#552).

## Dead ends

- `guitar-pro.com/guitar-pro-8` and `/docs/gp8` return 404 (2026-11-25); the pages under
  `/docs/gp8/<chapter>/…` work.
- `…/preferences-stylesheet/stylesheet/header-and-footer` is 404 (2026-12-03); the page is
  `…/stylesheet/header-footer`.
- Not retrieved: Fretlight page, preferences pages, voices/bars/sections/lyrics/directions
  pages, the list of instruments per RSE bank ("other instruments"
  has no list in the manual), mixer details (EQ per track is from the interface note).

## Open questions

- Which instruments GP8's RSE actually samples beyond guitars, basses and drums (the manual
  names none). A look at a GP8 install's sound-bank folder would settle it.
- Does GP8's "Hide dynamics" also hide hairpins? (A GP8 file with both and the switch on.)

## Changelog

- 2026-11-25: created for issue #97 (research by the agent working on the plan change)
- 2026-11-27: the gap list moved from the plan (§17.1) to GitHub issues; "Used by" and summary
  updated; two changes since the check added (#115, search runs commands). Rest still current.
- 2026-11-28: the shortcuts appendix was read for guitar-pro-tab-entry (removed from the
  dead ends; linked); rest reviewed, nothing outdated
- 2026-12-03: stylesheet details (header/footer fields, page format, notation switches, "Force
  stylesheet" reported) from the #145 work; "Where Taktloft stands" corrected for the
  stylesheet (#145) and drawn dynamics (#135); one more dead end
- 2026-12-03: tempo marks (#137) and stroke marks (#140) drawn: summary and "Where Taktloft
  stands" corrected (the not-drawn list, metronome-mark glyphs); rest reviewed, still current
- 2026-12-03: hairpins (#136) and per-track notation (#141): summary and "Where Taktloft stands"
  corrected (no longer in the "no model or UI" list; slash/numbered linked to their issues);
  "Hide dynamics" vs hairpins added as unchecked and as an open question. Rest reviewed, still
  current
- 2026-12-04: audio export done (#157), with sample rate (#396) and AIFF (#397) still open;
  grand staff brace (#142) added; summary and the "No" list corrected. Rest reviewed, still
  current
- 2026-12-13: "Where Taktloft stands" corrected for the instrument catalogue (#483, #484: the
  five track presets were outdated) and strings for every instrument (#553, owner's decision
  to follow GP); entry by pitch linked (#552). Rest reviewed, still current
- 2026-12-23: held notes swell under a hairpin (#390). Rest unchecked since 2026-12-13.
- 2026-12-24: pages, view modes and Page and style; free text, feel and free-time marks; summary
  and lists corrected. GP8's manual unchecked since 2026-12-03.
- 2026-12-24: pickup bars, fermatas, simile signs and nested tuplets exist (#399, #175, #179, #181); the storage of the time marks is in
  [gpif-time-marks](gpif-time-marks.md). Rest unchecked.
- 2026-12-25: octave signs and clefs per bar exist (#177, #178). Rest unchecked.
- 2026-12-25: slash notation and the techniques of #185 exist. Rest unchecked.
