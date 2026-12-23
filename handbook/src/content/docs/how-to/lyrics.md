---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Lyrics
description: Write the words of a song under the notes, one syllable per note.
---

Put the cursor on the first sung note, press <kbd>Shift</kbd>+<kbd>L</kbd> and type the words,
syllable by syllable, with <kbd>Space</kbd> between them; or paste a whole text
([Paste a whole text](#paste-a-whole-text)).

A beat can carry a **syllable** of the song's words. Syllables are written under the staff, each
one centred under its note. Up to five **lines** of lyrics are possible, for example the verses, one line each; they are written one below the other.

A syllable can only sit on a beat that is *sung*: a beat with a struck note. Rests, grace notes
and notes that only hold a tie have none. When you type or paste lyrics, Taktloft skips these
beats for you.

Lyrics are written below the five-line staff when it is shown (above the tab), and below the tab
when the staff is hidden. The first syllable of a song makes room, so the staves below move down
a little.

## Type the syllables

1. Put the cursor on the first note that has a syllable.
2. Press <kbd>Shift</kbd>+<kbd>L</kbd> (the key <kbd>L</kbd> alone loops). A small panel opens
   at the bottom of the score. **Line** chooses which of the five lines you type (1 to 5).
3. Type the syllable of the note under the cursor and press <kbd>Space</kbd> or <kbd>Tab</kbd>:
   the syllable is written and the cursor moves to the next sung note.

While the panel is open:

| Key | What it does |
| --- | --- |
| <kbd>Space</kbd>, <kbd>Tab</kbd> | Writes the syllable and moves to the next sung note. |
| <kbd>-</kbd> | Writes the syllable *with* a hyphen ("Hel-") and moves on: the word goes on in the next syllable. A hyphen is drawn between the two. |
| <kbd>Shift</kbd>+<kbd>Tab</kbd> | Writes the syllable and goes back one sung note. |
| <kbd>Backspace</kbd> on an empty field | Goes back one sung note without changing anything. |
| <kbd>Enter</kbd> | Writes the syllable and leaves the panel. |
| <kbd>Esc</kbd> | Leaves the panel without writing what is in the field. |

The field always shows the syllable the note already has, so you can correct it. Clear the field
and press <kbd>Space</kbd> to take a syllable away. Every syllable is one undo step.

Two special syllables: a lone `_` means that the previous syllable is held over this note (a
melisma): a line is drawn from this note to the next. A `+` inside a syllable stands for a space
("a+b" is written "a b").

## Paste a whole text

Typing syllable by syllable is slow for a long verse. Instead, paste the text:

1. Put the cursor on the note where the text starts and choose the line.
2. In the lyrics panel, press **Paste text…**, paste the words and press **Spread over the
   notes**. (The [Edit panel](/getting-started/inspector/#the-note-tab) has the same: **Text for the line** and
   **Spread from this beat**.)

The text is cut into syllables like this:

- A space or a line break ends a syllable.
- A hyphen ends a syllable too and stays on it: "Hel-lo wor-ld" becomes *Hel-*, *lo*, *wor-*,
  *ld*.
- Text in square brackets, such as `[Chorus]`, is a comment and is skipped.
- A second space in a row leaves a note without a syllable.
- Trailing underscores are cut off ("You___" is "You").

The syllables go onto the sung notes from the cursor on, across the bars. Syllables that don't
fit before the end of the song are dropped; Taktloft tells you how many. Unlike a
[paste of notes](/how-to/copy-and-paste/#copy-cut-and-paste), this doesn't add bars at the end
of the song: a new bar is empty, and a syllable needs a note to sit on. Write the notes first,
then paste the rest of the text. The whole paste is one undo step.

## In the Edit panel

With the cursor on a sung beat, the Edit panel's **Note** tab has a folded **Lyrics** row at the
bottom (it shows the beat's syllable): the line, the syllable of this beat on that line, and the
text box for pasting.

## Copy and paste

Lyrics are part of the beat, so they go along when you copy beats. When you paste with
**merge**, the syllables of both beats are kept; if both have one on the same line, the one that
was already there stays.

## Guitar Pro files

The lyrics of Guitar Pro 4 and 5 files (one track, five lines, each starting in a bar) and of Guitar Pro
6, 7 and 8 files are imported and spread over the sung notes of that track the way described
above. Guitar Pro 7 and 8 files that store the syllable on every beat are read as they are. Guitar
Pro's own special characters are the ones listed above; anything else is kept as written.
