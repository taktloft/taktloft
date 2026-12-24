---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Play a song
description: Listen to a song, loop a passage and practise with metronome, count-in and slower speeds.
sidebar:
  order: 3
---

Press <kbd>Space</kbd> or the round **Play** button: Taktloft plays from the cursor. Press
<kbd>Space</kbd> again to pause. An amber line follows the music and the view scrolls along.

## Start and stop

| Key or button | While stopped | While playing |
| --- | --- | --- |
| <kbd>Space</kbd>, **Play** / **Pause** | Plays from the cursor. | **Pause:** the cursor stays on the beat that was playing, so the next <kbd>Space</kbd> goes on from there. |
| <kbd>Ctrl</kbd>+<kbd>Space</kbd> | Plays from the start of the song. | **Stop:** the cursor goes back to where playback started. |
| **Stop** (the square) | | Like <kbd>Ctrl</kbd>+<kbd>Space</kbd>. |
| **Back** (left of Play) | Puts the cursor on the first beat of the song and clears the selection. | The music goes on from the start of the song. |

- **Where it starts:** at the cursor's beat; with a selection, at its first beat; without a
  cursor, at the first bar on screen. A beat inside a repeat plays from the first time it comes.
- **<kbd>Space</kbd> always plays,** whatever you clicked last; press a focused button with
  <kbd>Enter</kbd>. Only while you type text (a lyric, a name, a search) or in an open menu or
  dialog does <kbd>Space</kbd> type or choose.
- **The song plays as written:** repeats, endings, *D.C.*, *D.S.*, *al Coda* and *al Fine*
  ([Repeats, endings and jumps](/how-to/repeats-and-jumps/#how-it-is-played)), and tempo
  changes, gradual ones too.
- **The display** next to the Play button shows the bar that plays (and the beats of the
  count-in); stopped, it shows the cursor's bar with its tempo, time signature and key.
- **Its Time cell** reads like `0:28 / 1:09`: the time at the playhead (stopped: at the
  cursor's beat) and how long the whole song plays. That is the time of the song as written:
  repeats are played out and tempo changes count, so a new repeat or a slower tempo makes the
  song longer. The count-in and the speed don't change it. Hover the cell for a short
  explanation.
- **Edits are heard at once,** from where the music is, without stopping it. Notes that ring at
  that moment start again from there.

## Jump while it plays

Click a note or a beat in the score, or a bar in the
[track overview](/getting-started/panels/#the-track-overview): the music goes on from there,
and **Stop** takes the cursor back to that place. Dragging to select doesn't jump.
<kbd>Ctrl</kbd>+<kbd>→</kbd> jumps to the next bar, <kbd>Ctrl</kbd>+<kbd>←</kbd> to the start
of the bar (pressed again, to the previous bar).

## Switch track while it plays

Click a track's name (in the mixer, beside the score or in the track overview) or choose a
track in the [search](/getting-started/search/), and the cursor goes to that track where the
music is now, on the beat that plays. The music doesn't stop or jump, and the score doesn't
scroll to the cursor if you scrolled away: only the Edit panel and the cursor follow, so you
can change the track's sound or settings while you listen. A loop that plays keeps playing.

## Scroll while it plays

You can scroll anywhere while the song plays. The view keeps following the music as long as the
amber line stays in reach:

- **Horizontal line:** scrolling up or down to another instrument never stops it; scrolling
  sideways past the amber line does.
- **The other views:** you can scroll within the line that plays; the view moves on to the next line
  with the music and shows the same instruments there. Scrolling the line out of view stops it.

Once you scrolled away, a **Follow playback** button appears at the bottom right of the score:
click it or press <kbd>F</kbd> to follow the music again. Starting playback also follows it.

## Practise

Next to the **Play** button:

- **Speed:** 25 % to 150 % of the written tempo; the pitch stays the same.
- **Metronome:** a click on every beat, louder on the first beat of each bar. The slider next to
  it sets its volume, from silent to +6 dB (double-click for 0 dB); the volume is yours, the same
  for every song.
- **Count-in:** one bar of clicks before the music starts. Before a
  [pickup bar](/how-to/pickup-bars/) it goes on until the pickup's beat.

Speed, metronome and count-in apply from the next **Play**; the metronome's volume at once. Which
values Taktloft starts with is in the [settings](/getting-started/settings/#playback).

Start in the middle of a held note (a long note, a tie, a note that rings on) and you hear it
from there, a little quieter the longer it has been ringing; the same at the start of a loop and
the end of the count-in.

## Loop a passage

1. Select the passage: click the first note, then <kbd>Shift</kbd>+click the last (or
   <kbd>Shift</kbd> and the arrow keys, or select bars).
2. Press **Loop** or <kbd>L</kbd>. The selection turns amber.
3. Press <kbd>Space</kbd>. Taktloft plays from the first selected note to the end of the last
   and starts again until you stop. A loop can begin and end inside a bar.

Without a selection, **Loop** repeats the whole song. Press **Loop** again to play on normally;
turning it on or off while the song plays doesn't interrupt the music.

- A click or a key that moves the cursor clears the selection, and the loop becomes the whole
  song again. <kbd>Esc</kbd> clears it too.
- Start before the loop (with **Back**, say) and the music plays up to it, then repeats it;
  start after its end and the music plays to the end of the song.
- Drag the handles at the ends of the selection to change the loop
  ([Change a selection with its edges](/how-to/edit-with-the-mouse/#change-a-selection-with-its-edges)).

## Techniques you hear

Taktloft plays the techniques written in the song, on guitars and basses with
[Taktloft Guitar or Taktloft Bass](/how-to/choose-a-sound/) and on every instrument that plays the SoundFont:

- **Bends** follow their curve: a bend rises over the note, a pre-bend starts bent, a release
  comes back down ([Edit bends](/how-to/edit-bends/)).
- **The whammy bar** dips or dives all the notes of its beat, so a chord moves as one.
- **Slides** glide to the next note: a *shift* slide strikes it again, a *legato* slide doesn't.
  A slide in starts a little below or above the note; a slide out leaves it and fades.
- **Vibrato** sets in a moment after the note starts, about a quarter of a semitone either way.
- **Trills** alternate with the trill's fret in sixteenths (thirty-seconds on notes shorter than
  a quarter). **Tremolo picking** strikes the note again in eighths, sixteenths or
  thirty-seconds, as many as the slashes on the stem (on a whole note, above or below the
  notehead).
- **Ties** continue the note before. A tied note keeps its own marks and takes the rest from the
  note it follows: tremolo picking, the note's own dynamic, vibrato, palm mute, let ring and a
  dead or harmonic note, so tremolo picking goes on through the tie. While it picks, a tie keeps
  the loudness of the note before.
- **Harmonics** sound their overtone: a natural harmonic at the 12th fret an octave above the
  open string, at the 7th or 19th an octave and a fifth, at the 5th or 24th two octaves, at the
  4th or 9th two octaves and a major third; an artificial or tapped harmonic an octave above the
  fretted note, a pinch harmonic an octave and a fifth.
- **Fades** (fade in, fade out, volume swell) change the loudness over the beat.
- **Dynamics and hairpins** set how loud each beat plays; held notes swell or fade under a
  hairpin ([Dynamics](/how-to/enter-tab/#dynamics)).

On the SoundFont, a bent note plays on a channel of its own so that it doesn't bend the track's
other notes; with very many bent notes at once the channels run out, and the last bends move the
whole track. Notes that swell do the same; without a free channel they keep the loudness they
start with. How instrument plugins play techniques:
[Instrument plugins](/how-to/choose-a-sound/#instrument-plugins).

Next: [mix the tracks](/getting-started/mixer/).
