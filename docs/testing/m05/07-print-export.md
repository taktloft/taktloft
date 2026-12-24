<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Test: print and export (#149, #151, #152)

Open `files/pages.tlft`: 32 bars for two guitars, bass and drums, with chords, lyrics and four
sections.

## The window (#152)

- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: **Print and export** opens at **Print**, all four tracks ticked, the
      first page on the right. The button with the arrow up, next to **Save as…**, opens the same
      window; <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> opens it at **Audio**.
- [ ] The arrows below the page go through all pages. They look like the view *Pages, one below the
      other*, black on white also in the dark theme.
- [ ] **Page and style…**: the window closes, the panel opens. Choose *Landscape* there, press
      <kbd>Ctrl</kbd>+<kbd>P</kbd>: the preview is landscape and says "A4, landscape". Undo it.
- [ ] Make the window small (and the interface 200 %): the preview goes, then the formats become a
      list at the top. Everything can still be reached.

## Printing (#151)

- [ ] **On Windows:** <kbd>Ctrl</kbd>+<kbd>P</kbd>, <kbd>Enter</kbd>: the system's print window opens. Its
      paper is A4 and it shows as many pages as Taktloft says, without empty ones in between.
- [ ] Print page 1 on paper: nothing is cut off, the margins are 15 mm (measure the left one, up
      to the staff), curves and letters are sharp.
- [ ] Cancel in the print window: Taktloft goes on as before.
- [ ] **Pages** `2-3`: only these two are printed. `99`: a hint, and **Print…** is off.
- [ ] The same on Linux, if you have a printer there. (*Print to File* was tried.)

## PDF (#152)

- [ ] **PDF** → **Save PDF…**: choose a folder and a name, open the file in your PDF reader. It looks
      like the preview, stays sharp at 800 %, and is A4.
- [ ] Search in the PDF reader for a word of the lyrics: it is found. Copy the title: the text is
      right.

## Parts (#149)

- [ ] **Both: the full score and every part**: the button says "Save 5 PDF files…", and the preview
      goes from the score through every part. Choose an empty folder: five files, named after the
      song and the tracks.
- [ ] The bass part has only the bass, its name at the top left of page 1, and page and line breaks
      of its own.
- [ ] Do it again with the same folder: Taktloft lists the files and asks. <kbd>Esc</kbd>: nothing is
      changed. Again, **Replace**: they are new.
- [ ] Untick both guitars, **One file with all of them**: a score of bass and drums.

## Audio, moved into the window (#157)

- [ ] <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>, **MP3**, **Export…**: the file sounds as before.
      **Cancel** while it runs goes back to the options and leaves no file.

## Remembered per song

- [ ] Choose **PDF**, untick the drums, **One file per track**, close the window. The song's tab has no
      mark for unsaved changes. The button next to **Save as…** opens it with these choices, also
      after a restart of Taktloft.
- [ ] Another song has its own choices; one you never exported starts with **Print**, all tracks, one
      score.

## Fitted pages (#144)

- [ ] View *Pages, one below the other*, then open **Page and style…**: the pages get smaller, none is
      cut off at the side. Close the panel: they have their old size.
- [ ] Zoom with <kbd>Ctrl</kbd>+wheel, open the panel again: the zoom stays.
- [ ] In a window narrower than 1500 px, the view dropdown between **View** and the zoom shows its
      icon.
