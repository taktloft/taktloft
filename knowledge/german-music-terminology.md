---
updated: 2027-01-02
area: notation
---

# German music terminology (UI and handbook glossary)

**Summary:** The agreed German terms for `ui/messages/de.json` and the German handbook. Rule: the
word German musicians say in the rehearsal room and read in workshops and DAW manuals. That is
English for techniques, sound and mixing (Palm Mute, Let Ring, Bending, Mixer, Loop, Sound,
Tuning) and German for notation and basics (Takt, Schlag, Spur, Saite, Bund, Haltebogen).

**Used by:** `ui/README.md` (translator glossary), `.claude/skills/handbook/german.md`, issues #100, #944

**Related:** [guitar-pro-8-interface](guitar-pro-8-interface.md) (English GP8 names); [instrument-abbreviations](instrument-abbreviations.md) (short names of instruments); [handbook-writing](handbook-writing.md) (how the German text is written)

## Findings

- German Wikipedia has the article "Dead-Note" (percussive, unpitched click, written as x
  notehead, also used for ghost notes); there is no German word that replaces it. **verified**:
  [de.wikipedia.org/wiki/Dead-Note](https://de.wikipedia.org/wiki/Dead-Note), checked 2026-11-25
- German Wikipedia names the technique "Palm Muting" (Handballen near the bridge). **reported**:
  [de.wikipedia.org/wiki/Palm_Muting](https://de.wikipedia.org/wiki/Palm_Muting), search summary, 2026-11-25
- LilyPond's German docs use "Flageolett" and "gedämpfte Noten". **reported**:
  [LilyPond de](https://lilypond.org/doc/v2.25/Documentation/notation/indicating-harmonics-and-dampened-notes.de.html), 2026-11-25
- Guitar Pro 8's own documentation is English only; English GP names (Dead/Ghost Note, Palm Mute,
  Let Ring, Whammy Bar) are the ones German players use. **reported**:
  [GP8 docs](https://www.guitar-pro.com/docs/gp8/playeffects/dynamic-tone-effects/dead-ghost-notes), 2026-11-25
- DAW manuals in German say **Mixer**, never Mischpult: Ableton's mixing chapter 46 to 0, Logic's
  table of contents 25 to 0. Both say Spur, Loop, Preset, Plug-in, Groove, Automation, Sound.
  Ableton calls the count-in **Vorzähler** and writes Velocity 78 times, Anschlagstärke 12 times,
  in its MIDI chapter. **verified** (own word counts):
  [Mischen](https://www.ableton.com/de/manual/mixing/), [Clips aufnehmen](https://www.ableton.com/de/manual/recording-new-clips/),
  [MIDI-Bearbeitung](https://www.ableton.com/de/manual/editing-midi/), [Logic Pro](https://support.apple.com/de-de/guide/logicpro/welcome/mac), 2027-01-01
- German guitar workshops (5 bonedo articles, delamar) say **Tuning** 29 times and Stimmung 9
  times, and use Riff, Bending, Hammer-on, Pull-off, Slide, Palm Mute and Dead Note as they are,
  next to Saite, Bund, Takt, Zählzeit and Noten. "Flageolett" 5 times, "Harmonics" twice.
  **verified** (own word counts): [Drop D riffs](https://www.bonedo.de/artikel/die-10-besten-drop-d-tuning-riffs-gitarren-workshop/),
  [Metal-Riffing](https://www.bonedo.de/artikel/metal-riffing-2/), [delamar](https://www.delamar.de/gitarre/gitarren-tabs-lesen-49773/), 2027-01-01
- A German drum workshop says Fill, Groove, Shuffle, Snare, Hi-Hat and **Bassdrum** (not Kick).
  **verified**: [bonedo](https://www.bonedo.de/artikel/5-fill-ins-die-jeder-schlagzeuger-kennen-sollte), 2027-01-01
- German Wikipedia's article is "Kapodaster" and uses "Capo" as well (27 and 12 times).
  **verified**: [Kapodaster](https://de.wikipedia.org/wiki/Kapodaster), 2027-01-01
- The owner approved the list on 2027-01-01 and corrected two entries:
  Abschlag / Aufschlag are the common words, and "ausklingen lassen" is said of a long note that
  fades, not of Let Ring. **reported** (#942)
- Let Ring, Songtext, Klammer, Humanize and Drum-Grid rest on usage and that approval, not on a
  published source. **unverified**
- Other terms (Haltebogen vs Bindebogen, Punktierung, N-tole, Notensystem, Zählzeit) come
  from standard German notation vocabulary, not from a looked-up source. **unverified**

### Glossary (English UI term, German term)

"was" names the word the app used before #944.

| English | German | Note |
|---|---|---|
| Dead note | Dead Note; short "Dead" | never "Tote Note" |
| Ghost note | Ghost Note | |
| Palm mute | Palm Mute | |
| Let ring | Let Ring | the technique; was Ausklingen lassen, which only describes a long note that fades away ("die Note ausklingen lassen") |
| Hammer-on / pull-off | Hammer-on / Pull-off | |
| Bend / pre-bend / release | Bending / Pre-Bend / Release | |
| Slide (shift, legato) | Slide (Shift-Slide, Legato-Slide) | |
| Tapped | Tapping | |
| Whammy bar, dive, dip | die Whammy Bar, Dive, Dip | |
| Harmonic | Flageolett (natürliches, künstliches), Pinch Harmonic | |
| Tremolo picking | Tremolo Picking | |
| Down-/up-stroke | Abschlag / Aufschlag | not Downstroke / Upstroke (owner) |
| Strum | Strumming | was Anschlag |
| Tie | Haltebogen | same pitch; slur = Bindebogen |
| Dot, double dot | Punktierung, doppelte Punktierung | not "Punkt" |
| Triplet, tuplet | Triole, N-tole (Quintole, Septole) | |
| Rest | Pause | |
| Bar / measure | Takt | |
| Beat | Schlag | rhythmic position; never for a drum hit |
| Drums; drum kit; drum track | Drums; Drumset, Drumkit; Drumspur | was Schlagzeug, Schlagzeugspur |
| Hit (drums) | Hit | was Schlag |
| Time signature | Taktart | |
| Key signature / key | Tonart | |
| Staff | Notensystem | "Zeile" only for a line of systems in page view or lyrics |
| Score | Partitur | panel and view name |
| Double bar line | Doppelstrich | |
| Repeat start/end | Wiederholungsanfang / -ende | |
| Alternate ending | Klammer (1. Klammer, 2. Klammer) | was Volta |
| To Coda, Double Coda | Zur Coda, Doppel-Coda | D.C., D.S., Segno, Fine unchanged |
| Chord diagram | Akkorddiagramm | |
| Count-in | Vorzähler | was Einzähler |
| Loop | Loop | was Schleife |
| Mute, solo | Mute, Solo | was Stummschalten; the verb "stummschalten" is fine in a sentence |
| Speed (playback) | Geschwindigkeit; "Geschw." in the transport bar | "Tempo" is the written tempo; Tempotrainer stays |
| Fade in, fade out, volume swell | Fade-in, Fade-out, Volume Swell | was Einblenden, Ausblenden, Anschwellen |
| Slash (notation) | Slash, die Slashes | was Schrägstrich |
| Standard notation | Standardnotation | was Notenschrift |
| Simile sign | Faulenzer | |
| Laid back | Laid back | |
| Amp | Amp, die Amps | was Verstärker |
| Mixer, pan, send, bus | Mixer, Pan, Send, Bus | was Mischpult, Panorama |
| Preset | Preset | was also Voreinstellung |
| Sound | Sound | was Klang |
| Velocity | Velocity | |
| Humanize | Humanize | was Humanisieren |
| Drum grid, kick | Drum-Grid, Bassdrum | was Schlagzeug-Raster; never "Kick" for the drum itself |
| Lane (automation, drum grid) | Zeile | never "Spur", which is a track |
| Tile, cell (drum grid) | Kachel | was Feld, Zelle |
| Button; key | Knopf; Taste | "Taste" only for the computer keyboard and a piano |
| Track / voice | Spur / Stimme | |
| Tuning, capo | Tuning, Capo | was Stimmung, Kapodaster; the verb is "stimmen" |
| Accent, staccato, tenuto | Akzent, Staccato, Tenuto | |
| Lyrics | Songtext | was Liedtext |
| Tab | Tab (die Tabs); first use "Tabulatur (Tab)" | a tab of the screen is "Reiter" |
| Panel | Bereich | |
| Title bar, transport bar, side bar, status bar | Titelleiste, Transportleiste, Seitenleiste, Statusleiste | outside *Das Fenster*, say "die Leiste mit dem Knopf **Abspielen**" |
| Song | Song | not "Lied" or "Stück" in new text |

## Dead ends

- Guitar Pro 8's German UI strings: no German manual or screenshot found by web search (2026-11-25);
  term choices follow German Wikipedia and common usage instead.

## Open questions

- Check the German names in a real German GP8 UI (Haltebogen, Mixer vs Mischpult, Whammy Bar vs
  Tremolohebel).
- Ask two or three German band musicians about the unverified terms above.

## Changelog

- 2026-11-25: created for issue #100 (glossary and sources).
- 2027-01-01: reworked for #942: checked against German DAW manuals and workshops; more English
  terms (Mixer, Loop, Sound, Tuning, Let Ring …); "Hit" split from "Schlag".
- 2027-01-01: the app texts follow the list (#944).
- 2027-01-02: added Zeile (lane), Kachel, Knopf and Taste, the bars, and "die" Whammy Bar; the app
  texts follow (#944).
- 2026-12-13: linked to instrument-abbreviations (related note only; facts unchanged).
