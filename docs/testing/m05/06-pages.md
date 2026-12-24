<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Test: views, pages, Page and style (#143, #144, #146, #150)

Open `files/pages.tlft`: 32 bars for two guitars, bass and drums, with chords, lyrics, three
sections and a text in bar 5.

## The view dropdown (#144)

- [ ] The song opens as the horizontal line. The dropdown right of **View** in the transport says
      "Line". Open it and choose each entry in turn: continuous scroll, pages one below the other,
      side by side, grid. The score follows at once.
- [ ] The song's tab gets no mark for unsaved changes.
- [ ] Click a note in bar 20, then switch through the views: bar 20 stays in sight.
- [ ] Choose the grid, press <kbd>V</kbd> twice: horizontal line, then the grid again.
- [ ] On pages, click the percentage beside the dropdown: **Page width** and **Whole page** do
      what they say.
- [ ] On page 2, type a fret, undo it, drag a selection over two lines, and play: everything works
      as in the horizontal line, and the view goes along with the playback.
- [ ] **Two songs, a restart:** leave `pages.tlft` in the grid, open `notation.tlft` and choose the
      continuous scroll. Quit Taktloft, start it, open both again: each has its own view.
- [ ] A song you never opened before starts as the horizontal line.
- [ ] **Save as** a new name, close the song and open the new file: it still has the view. Rename
      the file in the file manager and open it: horizontal line.

## Pages (#143)

- [ ] View *Pages, one below the other*. Page 1 has the title "Pages", the subtitle, the artist and
      who wrote it above the music, and the track names before the first line.
- [ ] Every page has the copyright at the bottom left and "1/…" in the centre.
- [ ] No line of music is cut in two by a page's end.

## Page and style (#146)

- [ ] View dropdown → **Page and style…**: the panel opens at the right, the score stays visible.
      The button in the Edit panel's **Song** tab and the **View** menu open the same panel.
- [ ] **Page:** *Letter*, then *Landscape*, then a top margin of 40: the pages follow each time. A dot
      stands beside each of the three. Click the dot of the margin: it is 15 again.
      <kbd>Ctrl</kbd>+<kbd>Z</kbd> three times: A4 portrait.
- [ ] **Header, footer:** click into the header's centre and on **Title**: "Pages" stands at the
      top of page 2, not of page 1. *Header on page 1 too* adds it there.
- [ ] **Spacing:** *Between systems* to the right: the lines move apart. *Track names* → *Every
      system*.
- [ ] **Text, fonts:** *Noto Serif* changes all texts; *Section names* to 150 % only those.
- [ ] **Notation:** switch *Dynamics*, *Lyrics*, *Free text* off and on; *Bar numbers* → *Start of a
      system*.
- [ ] Search for "clef" in the panel: only what fits is left. <kbd>Esc</kbd> shows all again.
- [ ] **My default** → *Save as my default*, then <kbd>Ctrl</kbd>+<kbd>N</kbd>: the new song has the
      same page and style. Afterwards: *Taktloft's defaults*, *Save as my default*.
- [ ] Save, close and open the song: page and style are as you left them.
- [ ] Make the window small (or the interface 200 %): the subjects become a list at the top, and
      every setting can still be reached.

## Chord diagrams (#150)

- [ ] **Chords** → *List on page 1*: the diagrams E5, G5 and A5 stand under the title, only the names
      above the notes. *Both*: diagrams in both places.
- [ ] Sizes S, M and L change the diagrams above the score and in the list separately.
- [ ] *Finger numbers*, *Open and muted strings*, *Frets shown* 4 and 6 change the diagrams.
- [ ] *Repeated chord* → *Name only*: a chord that follows itself has no second diagram.
