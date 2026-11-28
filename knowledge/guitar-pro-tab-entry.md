---
updated: 2026-11-28
area: competitors, notation, users
---

# Guitar Pro 8's keyboard entry of tab

**Summary:** GP8 enters tab with digits on the cursor's string (two-digit frets after a short
delay), R for a rest, + shorter / − longer, . for a dot, and the arrow keys. Its shortcut
table lists Enter as "Type Note", Ins as Insert Bar and Ctrl+Ins as Insert Beat (the opposite
of Taktloft), and Ctrl+arrows as rewind / fast forward and previous / next track (Taktloft:
by a bar). The docs don't say what GP shows at an empty position (no word on placeholder
rests). Taktloft's ghost rest at the end slot (#333) follows how GP behaves in use, not
anything the docs state.

**Used by:** issue #333 (ghost rest, Enter at the end slot), decision issue #334 (Insert and
Ctrl+arrow keys)

**Related:** [guitar-pro-8-interface](guitar-pro-8-interface.md) (GP8's screen layout),
[guitar-pro-feature-gap](guitar-pro-feature-gap.md) (GP8's feature set),
[keyboard-layouts](keyboard-layouts.md) (how our shortcuts match keys on every layout)

## Findings

Pages: [note input](https://www.guitar-pro.com/docs/gp8/score/note/note-input),
[shortcuts](https://www.guitar-pro.com/docs/gp8/appendix/shortcuts),
[quick start](https://www.guitar-pro.com/docs/gp8/basics/intro/quick-start),
[musical notation](https://www.guitar-pro.com/docs/gp8/score/musical-notation),
[score errors](https://www.guitar-pro.com/docs/gp8/preferences-stylesheet/preferences/score-errors);
read through a summarizing fetcher, 2026-11-28.

- Cursor: a square whose colour follows the voice; a click only places it, it adds no note.
  **verified** (note input)
- Digits set the fret in tab; "a short delay allows entering two-digit fret numbers" (no
  value given; ours is ~0.5 s). In standard notation digits pick the string. **verified**
  (note input)
- Entry "mainly uses the numeric keypad"; arrow keys move within the track's bars. **verified**
  (note input)
- R inserts a rest; + shortens, − lengthens the note value (table: "Decrease Note Duration
  + / =", "Increase − / _"); . dots, Ctrl+. double-dots. Same as Taktloft. **verified**
  (note input, shortcuts)
- Enter = "Type Note" (the table's only Enter entry; what it does exactly is not described).
  **verified** (shortcuts); behaviour **unverified**
- Ins = Insert Bar, Ctrl+Ins = Insert a Beat; but the note-input page says "The Insert and
  Delete keys insert or remove notes": the docs contradict each other. **verified** that both
  texts exist; real behaviour **unverified**
- Backspace = delete note, Shift+Del = delete beats, Ctrl+Del = delete bar (as ours).
  **verified** (shortcuts)
- ←/→ previous/next beat, ↑/↓ previous/next line, Tab/Shift+Tab next/previous staff,
  Home = beginning of bar, Ctrl+Home = first bar, End/Ctrl+End = "Last Bar" (wording as read
  by the fetcher), Ctrl+←/→ rewind/fast forward, Ctrl+↑/↓ previous/next track. **verified**
  (shortcuts; End's exact meaning **unverified**)
- Alt+←/→ step through the notes and play each without starting playback. **verified** (note
  input)
- Incomplete or overfull bars: shown in red if the notation-error option is on; F4 checks bar
  durations; the LCD shows how much of the bar is left to fill. **verified** (musical notation,
  score errors)
- An empty or incomplete bar shows a rest where the next beat goes, which typing replaces.
  **unverified** (from general use of GP; not in the docs; what Taktloft's ghost rest copies)

## Dead ends

- No GP8 doc page describes empty-bar entry, the cursor after a typed fret, or moving right
  past the last beat (2026-11-28)
- Web search for a grey/placeholder rest in Guitar Pro found only MuseScore threads (2026-11-28)
- Not read: [bar management](https://www.guitar-pro.com/docs/gp8/score/bars), voice
  management, navigate (2026-11-28)

## Open questions

- What GP8 really does on Ins, Ctrl+Ins, End and Enter; check in GP8 itself (#334)
- Whether GP8 shows the placeholder rest in an empty bar as a whole-bar rest or at the entry
  note value

## Changelog

- 2026-11-28: created for #333 (ghost rest at the end slot) and #334
