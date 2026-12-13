---
updated: 2026-12-13
area: notation
---

# German music terminology (UI and handbook glossary)

**Summary:** The agreed German terms for `ui/messages/de.json` and the German handbook. Issue #100
found literal translations such as "Tote Note" for Dead Note. Rule: use what German guitarists and
German Wikipedia use; keep English technique names that Germans use as they are (Dead Note, Palm
Mute, Hammer-on, Bending, Slide, Vibrato), translate notation terms with an established German
word (Haltebogen, Volta, Punktierung, Notensystem).

**Used by:** `ui/README.md` (translator glossary), issue #100

**Related:** [guitar-pro-8-interface](guitar-pro-8-interface.md) (English GP8 names); [instrument-abbreviations](instrument-abbreviations.md) (short names of instruments)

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
- Other terms (Haltebogen vs Bindebogen, Volta, Punktierung, N-tole, Notensystem, Zählzeit) come
  from standard German notation vocabulary, not from a looked-up source. **unverified**

### Glossary (English UI term, German term)

| English | German | Note |
|---|---|---|
| Dead note | Dead Note (gedämpfte Note); short "Dead" | never "Tote Note" |
| Ghost note | Ghost Note | |
| Palm mute | Palm Mute | |
| Let ring | Ausklingen lassen; short "Ausklingen" | |
| Hammer-on / pull-off | Hammer-on / Pull-off | |
| Bend / pre-bend / release | Bending / Pre-Bend / Release | |
| Slide (shift, legato) | Slide (Shift-Slide, Legato-Slide) | |
| Tapped | Tapping | |
| Whammy bar, dive, dip | Whammy Bar, Dive, Dip | |
| Harmonic | Flageolett (natürliches, künstliches), Pinch Harmonic | |
| Tremolo picking | Tremolo Picking | |
| Down-/up-stroke | Abschlag / Aufschlag | strum direction |
| Tie | Haltebogen | same pitch; slur = Bindebogen |
| Dot, double dot | Punktierung, doppelte Punktierung | not "Punkt" |
| Triplet, tuplet | Triole, N-tole (Quintole, Septole) | |
| Rest | Pause | |
| Bar / measure | Takt | |
| Beat | Schlag | rhythmic position; numerator = Schläge pro Takt |
| Time signature | Taktart | |
| Key signature / key | Tonart | |
| Staff | Notensystem | "Zeile" only for a line of systems in page view or lyrics |
| Score | Partitur | panel and view name |
| Double bar line | Doppelstrich | |
| Repeat start/end | Wiederholungsanfang / -ende | |
| Alternate ending | Volta | |
| To Coda, Double Coda | Zur Coda, Doppel-Coda | D.C., D.S., Segno, Fine unchanged |
| Chord diagram | Akkorddiagramm | |
| Count-in | Einzähler | |
| Speed (playback) | Geschwindigkeit | "Tempo" is the written tempo |
| Mixer | Mischpult | |
| Track / voice | Spur / Stimme | |
| Tuning, capo | Stimmung, Kapodaster | |
| Accent, staccato, tenuto | Akzent, Staccato, Tenuto | |
| Lyrics | Liedtext | |
| Song | Song | not "Lied" or "Stück" in new text |

## Dead ends

- Guitar Pro 8's German UI strings: no German manual or screenshot found by web search (2026-11-25);
  term choices follow German Wikipedia and common usage instead.

## Open questions

- Check the German names in a real German GP8 UI (Haltebogen, Mixer vs Mischpult, Whammy Bar vs
  Tremolohebel).

## Changelog

- 2026-11-25: created for issue #100 (glossary and sources).
- 2026-12-13: linked to instrument-abbreviations (related note only; facts unchanged).
