---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
title: Write lyrics
description: Type the words of a song under the notes, or paste a whole verse.
---

Lyrics stand under the notes, one syllable for each note. Write the notes first, because a syllable needs a note to
stand under.

## Type the syllables

1. Put the cursor on the first note you sing.
2. Press <kbd>Shift</kbd>+<kbd>L</kbd>. The **Lyrics** box opens at the bottom of the score.
3. Type the first syllable. If the word goes on, press <kbd>-</kbd>. If it ends, press <kbd>Space</kbd>. The cursor
   moves to the next note.
4. Go on like this to the end, and press <kbd>Enter</kbd>.

For "Hello world", type `Hel-lo world`.

Rests, grace notes and tied notes get no syllable. Taktloft skips them for you.

| Key | What it does |
|---|---|
| <kbd>Space</kbd> or <kbd>Tab</kbd> | Goes to the next note |
| <kbd>-</kbd> | Goes to the next note and draws a hyphen between the syllables |
| <kbd>Shift</kbd>+<kbd>Tab</kbd>, or <kbd>Backspace</kbd> in an empty box | Goes back one note |
| <kbd>Enter</kbd> | Writes the syllable and closes the box |
| <kbd>Esc</kbd> | Closes the box without writing the syllable in it |

To correct a syllable, go to its note and type over it. To remove it, empty the box and press <kbd>Space</kbd>.

### Hold a syllable or join two words

- **One syllable over several notes:** type `_` for each note that holds it. Taktloft draws a line.
- **Two words on one note:** write `+` between them. `a+b` becomes "a b".

## Write several verses

A song can have five lines of lyrics, one below the other. Choose the line under **Line** before you type, for
example 2 for the second verse.

## Paste a whole text

1. Put the cursor on the note where the text starts.
2. Press <kbd>Shift</kbd>+<kbd>L</kbd> and choose the **Line**.
3. Click **Paste text…** and paste the words.
4. Click **Spread over the notes**.

Each word goes to one note. To split a word over several notes, write hyphens in it, such as `Hel-lo`. If the text
is longer than the song, the rest is left out, and Taktloft tells you how many syllables that was.

| In the text | What happens |
|---|---|
| `[Chorus]` | Text in square brackets is skipped |
| Two spaces | One note stays without a syllable |
| `You___` | The lines at the end are removed, so it becomes "You" |

You can do the same in the **Edit** panel (<kbd>F6</kbd>), on the **Note** tab under **Lyrics**.

## Copy lyrics

When you [copy beats](/how-to/copy-and-paste/), their lyrics go along. If you merge them into other beats, a syllable
that is already there stays.

## Lyrics from Guitar Pro

Taktloft reads the lyrics of Guitar Pro 4 to 8 files and writes them under the notes of their track.
