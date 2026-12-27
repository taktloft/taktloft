<!-- SPDX-FileCopyrightText: 2026 Taktloft contributors -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Trying milestone M05: scores, pages, print, files

Go through this page from top to bottom, or only through [the ten most important
steps](#most-important-first). Every step says what to do and what you should see. What a
program couldn't check for us is in [Only you can check](#only-you-can-check). If something is
different, write the step and what you saw into a comment on the pull request.

## Before you start

1. **The program:** on the pull request's page, find the comment "Programs to try this change".
   Download the Windows folder (unpack it, start `taktloft-desktop.exe`) or the Linux AppImage
   (`chmod +x`, start it).
2. **The files:** on the pull request's page, click the branch name under the title, then
   **Code → Download ZIP**. The files are in `docs/testing/m05/files/`. For a single file, open it
   on GitHub and click the download button at its top right.
3. In Taktloft, press <kbd>Ctrl</kbd>+<kbd>O</kbd> and open **`m05-test-song.tlft`**. Unless a
   step names another file, it is about this song. Undo what you try with
   <kbd>Ctrl</kbd>+<kbd>Z</kbd>; the numbers below are those of the untouched song.

What is where in the song (52 bars; tracks Guitar, Tab guitar, Strings, Bass, Drums):

| Bars | Section | To look at |
| --- | --- | --- |
| 1–8 | A Intro | chords with diagrams, texts (5), free time (6), short and long strums (7, 8) |
| 9–16 | B Verse | two lines of words, a repeat with two endings, many marks close together |
| 17–24 | C Shuffle, D Laid back | triplet feel, then a groove |
| 25–38 | E Quiet | dynamics, notes that swell |
| 39–42 | F Two in a bar | 2/2 |
| 43–50 | G Solo | guitar techniques |
| 51–52 | H End | slower, a last long strum |

To go to a bar, press <kbd>Ctrl</kbd>+<kbd>K</kbd>, type `:` and its number, <kbd>Enter</kbd>, or
click the bar in the track overview.

## Most important first

- [ ] **1. Pages:** in the transport, click the dropdown right of **View** (it says "Line") and
      choose **Pages, one below the other**. Eleven pages, the title on page 1; nothing in the score
      overlaps.
- [ ] **2. Play** the whole song (<kbd>Space</kbd>). Bars 9–12, then 9–11 and 13; nothing hangs,
      crackles or jumps.
- [ ] **3. Swelling notes:** play from bar 29. The strings get louder and softer while they are
      held.
- [ ] **4. Text:** click the first note of bar 1, press <kbd>Shift</kbd>+<kbd>X</kbd>, type a text,
      <kbd>Enter</kbd>: it stands above the note.
- [ ] **5. Page and style:** the same dropdown → **Page and style…**. Change the paper, a margin,
      the font: the pages follow at once.
- [ ] **6. PDF:** <kbd>Ctrl</kbd>+<kbd>P</kbd> → **PDF** → **Save PDF…**. The file looks like the
      pages in Taktloft.
- [ ] **7. Print** a page on paper, on Windows: <kbd>Ctrl</kbd>+<kbd>P</kbd>, **Pages** `3`,
      **Print…**. Nothing is cut off.
- [ ] **8. Guitar Pro 8:** <kbd>Ctrl</kbd>+<kbd>P</kbd> → **Guitar Pro** → **Save Guitar Pro…**. The
      file opens in Guitar Pro 8 without an error and looks like the song.
- [ ] **9. MuseScore 4:** the same with **MusicXML**.
- [ ] **10. Your own files:** open a few old Guitar Pro (`.gp3`, `.gp4`, `.gpx`), MuseScore, MIDI
      and TuxGuitar files. The notes are right, and a message says what was left out.

## The score

Choose **Continuous scroll** in the dropdown right of **View**. A grey band separates each line of
music from the next.

### Nothing overlaps (#167)

- [ ] Bar 9, from top to bottom: the section "B Verse", the tempo "Moderate ♩ = 108", the coda
      sign (it is there only to be in the way), the chord G with its diagram, high notes. None
      touches another.
- [ ] Bar 10: under the low notes come *p*, the hairpin and *ff*, then two straight lines of words.
- [ ] Bar 11: a tie of the upper voice, over a higher note of the lower voice.
- [ ] Click the first note of bar 11, then press <kbd>Ctrl</kbd>+<kbd>2</kbd> and <kbd>Ctrl</kbd>+<kbd>1</kbd>:
      the notes of the voice you don't write in are grey on the Guitar's tab and notation (#792). Press
      <kbd>Space</kbd>: nothing is grey while it plays. The print preview shows all notes black.
- [ ] Bar 12: the ending "1." is above the chord; the bracket of the triplet is above the high note.
- [ ] Bars 43–50: bend, vibrato, slide (43); P.M. and dead notes (44); H, P and let ring (45); trill
      and tremolo picking (46); harmonics, a grace note, a dip with the whammy bar (47); staccato,
      two accents, tenuto (48); S, P, T and a ghost note (49); slides in and out, a fade-in (50). You
      can read all of them.

### Typing doesn't make the score jump (#167)

- [ ] In bar 44, click the first number in the Guitar's tab, press <kbd>↑</kbd> until the cursor is on
      the top line and type `24`. The line gets higher so that the note fits; the tab you type in stays
      where it is on the screen. <kbd>Ctrl</kbd>+<kbd>Z</kbd>.
- [ ] Press <kbd>V</kbd> for the horizontal line and type frets from 0 to 12 in a few bars: the staves
      don't move up or down. Undo it.
- [ ] Still in the horizontal line, look at bars 1–8: texts, chord names and "let ring" stand close to
      their staves, bar by bar, and the dashed line after "let ring" keeps one height (#791). Scroll
      to the end: the staves keep their distances.

### Even lines (#168)

- [ ] Press <kbd>V</kbd> again. No line has clearly wider spaced notes than its neighbours. Make the
      window narrower and wider, and zoom with <kbd>Ctrl</kbd>+wheel: the lines are broken anew and
      fill the width.

## Text, feel, strums

### Text on the score (#138)

- [ ] Bar 5: "clean", "let ring" and "near the bridge" stand side by side, and "hold the last note"
      ends before "rubato" in bar 6.
- [ ] Click the first note of bar 1, press <kbd>Shift</kbd>+<kbd>X</kbd> and type `cl`: "clean", "used
      1×" is offered. <kbd>↓</kbd>, <kbd>Enter</kbd>: the text is on the score.
- [ ] <kbd>Shift</kbd>+<kbd>X</kbd> again, change the text, <kbd>Tab</kbd>: it is kept and the field is
      above the next note. Type something, <kbd>Esc</kbd>: that note has no text.
- [ ] Click the text "rubato" in bar 6: nothing happens. Double-click it: the field opens with it. Empty
      it, <kbd>Enter</kbd>: it is gone. <kbd>Ctrl</kbd>+<kbd>Z</kbd> brings it back.
- [ ] Double-click bar 5, <kbd>Ctrl</kbd>+<kbd>C</kbd>, click bar 26, <kbd>Ctrl</kbd>+<kbd>V</kbd>: the
      four texts come along. Undo it.
- [ ] Click the first note of bar 5. In the Edit panel, tab **Note**, the row **Text** shows "clean"; in
      tab **Bar**, **Text on beat 1** shows the same.

### Feel and free time (#139)

- [ ] Bar 6 has **FREE** from top to bottom on notation and tab, where the time signature would be, and
      nothing about it above the staff; bar 7 shows 4/4 again (#795).
- [ ] Bar 17 has the mark "♫ = …" with a triplet, bar 21 "Swing 62 %, Laid back 80 %", bar 25 "♫ = ♫"
      (straight again).
- [ ] Play bars 17–28: the eighths shuffle, then swing less and a little late, then are straight.
- [ ] Click bar 1, tab **Bar**, tick **Free time (no meter)**: FREE stands in the place of
      the 4/4, and bar 2 has the 4/4. Undo it.
- [ ] Click bar 2, tab **Bar**, **Triplet feel** → *Triplet eighths (swing)*: the mark is under the list
      and above bar 2, and bar 3 says that it is straight again. Undo it.

### Strum length and position (#367)

- [ ] Play bars 7 and 8 with the metronome on. Bar 7: a short strum, then a slower one upwards. Bar 8:
      two very slow strums; the first starts on the beat, the second ends on it.
- [ ] Click the first chord of bar 8, tab **Note**, **Details → Strum**: **Strum length** says "1/4 ·
      625 ms", **Strum position** "on the beat". For the second chord it says "100 % before the beat".
      A note of bar 5 has no such sliders.
- [ ] Drag **Strum length** to the left and play: the strum is faster. **Natural length** makes it a
      normal strum. Undo both.
- [ ] Drag **Strum position** to the left: the strum begins earlier. Double-click the slider: "on the
      beat". Double-click **Strum length**: natural. Undo all.
- [ ] Select bars 7 and 8, tab **Note**, drag **Strum position** to the middle: all four strums have it.
      One <kbd>Ctrl</kbd>+<kbd>Z</kbd> takes the whole drag back.

## Dynamics

- [ ] **After rests (#363):** double-click bar 25 in the Guitar and click *p* in tab **Note**: at once an
      *f* appears under bar 28, after the two empty bars. Undo it: the *f* is gone.
- [ ] **Held notes (#390):** solo the **Strings** (**S**) and play bars 29–35. Bar 29 swells into the
      louder bar 30; bar 31 fades to bar 32; the tied chord of bars 33–34 swells over the bar line
      without starting again, up to *ff* in bar 35.
- [ ] Start playback in bar 34: the chord begins about as loud as it is there, and swells on.
- [ ] **Guitar:** solo the Guitar and play bars 36–38. In bar 37 each eighth is louder than the one
      before. The held chord in bar 36 still dies away, as a plucked string does.
- [ ] **Piano at *p* (#734):** click bar 32 in the Strings, tab **Track**, **Change instrument…**, type
      `grand`, <kbd>Enter</kbd>, and play bar 32: you can hear it. Undo it and switch solo off.

## Views and pages (#143, #144)

- [ ] Click a note in bar 20, then choose each of the five views in the dropdown right of **View**. The
      score follows at once, bar 20 stays in sight, and the song's tab gets no mark for unsaved changes.
- [ ] Choose **Pages, grid**, press <kbd>V</kbd> twice: horizontal line, then the grid again.
- [ ] On pages, click the percentage beside the dropdown: **Page width** and **Whole page** do what they
      say.
- [ ] **Pages, one below the other:** page 1 has the title, the subtitle, "The Loft Mice" and who wrote
      words and music above the notes. Every page has the copyright at the bottom left and "1/11", "2/11"
      … in the centre.
- [ ] Page 8 (bars 25–35): click a note in bar 27, type a fret, undo it. Drag from bar 27 into bar 31, one
      line further down: the selection spans both lines. Play from bar 33: the pages follow the playback.
- [ ] **Remembered:** leave this song in the grid. Open `import-midi.mid`: it starts as the horizontal
      line. Quit Taktloft, start it and open the test song: it is in the grid.

## Page and style (#146)

Show **Pages, one below the other** and choose **Page and style…** in the same dropdown.

- [ ] The panel opens at the right. The pages get smaller if they have to, so that none is cut off;
      close the panel, and they have their old size. The button in the Edit panel's **Song** tab opens it
      too.
- [ ] **Page:** *Letter*, then *Landscape* (the wider pages are fitted into the window again), then a
      top margin of 40. A dot stands beside each of the three. Click the margins' dot: the margin is 15 again. Undo everything: A4, portrait, no dots.
- [ ] **Header, footer:** click into the header's **Centre**, then on **Title**: the title stands at the
      top of page 2, not of page 1. *Header on page 1 too* adds it there.
- [ ] **Spacing:** drag *Between systems* all the way to the right: the second line of page 7 no longer
      fits and moves to the next page. Short names stand before every line (#809);
      *Track names* → *First system*: only before the first. Undo both.
- [ ] **Spacing:** *Strokes between systems*: two slanted strokes stand between the two lines of page 7,
      none below the last line. Also in the preview of <kbd>Ctrl</kbd>+<kbd>P</kbd>. Undo (#810).
- [ ] **Text, fonts:** *Noto Serif* changes all texts; *Section names* to 150 % only those.
- [ ] **Notation:** *C for 4/4, cut C for 2/2* changes bar 1 and bar 39. Switch *Dynamics*, *Lyrics* and
      *Free text* off and on.
- [ ] Search for `clef` in the panel: only **TAB clef** is left. <kbd>Esc</kbd> shows all again.
- [ ] **Reset all**: all dots are gone.
- [ ] **Presets:** the button at the bottom left says *Taktloft's defaults* (or *Own style*). Choose *A5*
      as the paper, then in that menu *Save preset…* and call it `Handout`: the button says *Handout*.
      Change a margin: *Handout (changed)*. Choose *Taktloft's defaults*, then *Handout*: A5 is back.
      Undo takes it back in one step. Restart Taktloft: the preset is still in the menu; **✕**
      deletes it (#787).
- [ ] The same menu → *Save as my default* after a change, then <kbd>Ctrl</kbd>+<kbd>N</kbd>: the new
      song has the same page and style. Afterwards: *Taktloft's defaults*, *Save as my default*.

### Chord diagrams (#150)

Subject **Chords**, page 1 in sight:

- [ ] *List on page 1*: Em, C, D, G and Bm stand under the title, only the names above the notes. *Both*:
      diagrams in both places. Then *Above the score* again.
- [ ] *Repeated chord* → *Name only*: the second Em (bar 2) has no diagram.
- [ ] S, M and L change the size; *Finger numbers* and *Frets shown* change the diagrams. **Reset all**.

- [ ] **Edit → Song → Information:** change **Words by** and **Music by**: the names on page 1
      follow. The same name in both: "Words and music by". Undo (#807).
- [ ] **Edit → Song → Information:** give the song an **Album**. **Page and style → Page → Title block** →
      *Album*: it stands below the artist; without the switch it doesn't (#822).
- [ ] In a view with pages, <kbd>Ctrl</kbd>+<kbd>K</kbd>, `page 3`, <kbd>Enter</kbd>: page 3 is at the
      top, the cursor in its first bar (#808).

## Print and export (#149, #151, #152)

- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd>: **Print and export** opens at **Print**, all five tracks ticked, the
      first page on the right. The arrows below it go through eleven pages, black on white also in the dark
      theme.
- [ ] **Page and style…** in the window: it closes, the panel opens. Choose *Landscape*,
      <kbd>Ctrl</kbd>+<kbd>P</kbd>: the preview says "A4, landscape". Undo it.
- [ ] **Pages** `99`: a hint, and **Print…** is off. `2-3, 5`: the preview has only these three pages,
      with their own numbers (#811).
- [ ] **PDF** → **Save PDF…**: the file looks like the preview and stays sharp at 800 %. Your PDF reader
      finds the word `Rain`.
- [ ] **PDF**, **Both: the full score and every part**: the button says "Save 6 PDF files…". Choose an
      empty folder: six files, named after the song and its tracks. The bass part has only the bass, its
      name at the top left, and lines and pages of its own.
- [ ] After one PDF: **Open file** opens it, **Open folder** shows it in its folder (on Windows it is
      selected there). After the six: only **Open folder** (#812).
- [ ] The same again into the same folder: Taktloft lists the files and asks. <kbd>Esc</kbd>: nothing is
      changed.
- [ ] **Letters (#756):** open `letters.tlft`. You can read German, Greek, Vietnamese and Russian words,
      №, ½ and €, and the chords F♯m7 and B♭; the last sung syllable is `?`. <kbd>Ctrl</kbd>+<kbd>P</kbd>:
      in the preview the title ends with `?`, and the window says that 歌 and 海 are shown as "?". The
      same under **PDF**; both still work. Go back to the test song.
- [ ] Untick both guitars and the strings, **One file with all of them**: a score of bass and drums.
- [ ] **Audio** (also <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>), **MP3**, **Export…**: the file sounds
      as the song does here.
- [ ] Close the window and open it with the arrow-up button in the toolbar: your last choices are there,
      also after a restart. Another song has its own.

## Opening other programs' files

Open each file with <kbd>Ctrl</kbd>+<kbd>O</kbd>, or drop it on the window. A message about what was left
out or guessed stays until you close it; close it before you open the next file.

- [ ] **`import-tuxguitar.tg`** (#165): "Import test" with Guitar, Bass and Drums, no message. Triplet, bend
      and slide in bar 2, "P.M." and "let ring" in bar 3; chords, strums and the words "One two three four"
      in bars 5–6 (they repeat with two endings), a second voice in bar 7, "the end" over bar 10.
      <kbd>Ctrl</kbd>+<kbd>S</kbd> asks for a name for a `.tlft` file; the `.tg` file stays as it is.
- [ ] **`import-tuxguitar-reverb.tg`** (#757), the same song with a muted bass and reverb on the guitar: the
      **M** of the bass is on, and a message says: "Not in the song, because Taktloft can't take it over:
      chorus, reverb, phaser and tremolo of tracks."
- [ ] **`import-tuxguitar-1.2.tg`**, the old format: the same song.
- [ ] **`import-guitar-pro-4.gp4`** (#158): the same song, with one voice in bar 7.
- [ ] **`import-guitar-pro-3.gp3`** (#158): the same notes with fewer marks. A message says: "Not in the
      song, because Taktloft can't take it over: vibrato of whole beats."
- [ ] **`import-guitar-pro-6-drums.gpx`** (#163): no message. Bar 1 plays a rock beat with an open hi-hat
      at its end, bar 2 hi-hats, rides and a china, bar 3 toms from high to low, bar 4 snare, rim shot,
      side stick, crash and splash; the second track plays congas.
- [ ] **`import-midi.mid`** (#154): *Night Train*, guitar, bass and drums. Plain eighths in the verse, chords
      in the chorus, though it was "played" a little off. A message asks you to check the rhythms.
- [ ] **`import-musicxml.mxl`** (#155): *Evening*, a voice with chord names and words, and a piano with two
      staves; no message.
- [ ] **`import-musescore-3.mscz`** (#160): *Harbour Lights*, guitar and drums, no message. Playback: bars 1,
      2, 3, then 1, 2, 4, 5.

## Saving for other programs

- [ ] <kbd>Ctrl</kbd>+<kbd>P</kbd> → **MusicXML** (#155): the window says that the grooves of sections and how
      long strums take are not in the file. Save it and open the file here: it looks like the song, down to
      the diagrams.
- [ ] **Guitar Pro** (#161), marked experimental: only the grooves of sections are not in the file. Save it and
      open the file here: it looks like the song.
- [ ] <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd>, then **MusicXML**, then **Audio**: each has only its own
      settings (#821).
- [ ] Save the guitar as **MIDI** and open it: bar 5 is in one voice, with *let ring*, bar 6 in
      one without (#819).
- [ ] **MIDI** (#154): save it and open the file here: the notes are right; repeats are written out, and
      shuffle, strums and techniques are note values, so it looks different.
- [ ] Press <kbd>Ctrl</kbd>+<kbd>K</kbd> and type `MusicXML`, <kbd>Enter</kbd>: the window opens there.

### Clipboard (#155, #160)

- [ ] Copy bars 5 and 6 and paste them into a text editor: tab made of letters and lines.
- [ ] Open `paste-drums.musicxml` in a text editor and copy everything. Open the demo song (click the
      logo at the top left, then **Demo song**), click bar 3 of the drums, <kbd>Ctrl</kbd>+<kbd>V</kbd>: two snare hits
      arrive, and a message says that 2 drum notes were left out, because this kit has no cowbell.

## Small windows

- [ ] Make the window as small as you can, and set the interface to 200 % (**Settings** → **Interface size**).
      Open **Page and style** and **Print and export**: every control can still be reached.

## Only you can check

We had no way to try these: they need other programs, devices or your ears.

**Printer**

- [ ] On Windows, **Print…** opens the system's print window with A4 and as many pages as Taktloft says,
      without empty ones. Cancel: Taktloft goes on as before.
- [ ] On paper, the left margin up to the staff is 15 mm in the Bass part; lines and letters are sharp.
- [ ] The same on Linux, if you have a printer there.

**Guitar Pro 8** (this decides whether the export stays experimental)

- [ ] The test song and the demo song, saved as Guitar Pro, open without an error: bars, notes, frets,
      techniques and words are right, and both play with a guitar, a bass and drums that sound like ones.
- [ ] Volume, pan, mute and tempo that you changed in Taktloft are the same there.
- [ ] Bar 8 of the test song: open **Brush** on both chords. The first is on the beat, the second before it
      (#820).
- [ ] Save the file in Guitar Pro and open that here: still the same song, and an electric guitar sounds the
      same here before and after (#835). In Guitar Pro it plays a humbucker guitar ("Classic-Guitar").
- [ ] Your own Guitar Pro 3, 4 and 6 files look and sound here as they do there: above all drums (toms, which
      of the two crashes; also the two drum tabs of #163), texts, tremolo picking and trills (#743).

**MuseScore 4 and Dorico**

- [ ] The test song and the demo song as MusicXML: same bars, notes, frets, chord diagrams, words, repeats and
      sections. Also **Compressed (.mxl)**, and **Tab** or **Standard notation** alone.
- [ ] Open `import-musescore-3.mscz` in MuseScore 4, save it there under another name and open that here:
      the same song. Then MuseScore files of your own, from version 3 and 4.

**A DAW**

- [ ] The test song as MIDI: a track per staff with its name, the tempo changes in bars 9 and 51, the repeat
      played out, drums on a drum kit.
- [ ] Bends and slides (bars 43–50) are in tune. If not, set the instrument's bend range: 2 semitones, or 12
      for a track with wider bends.

**Your ears and your songs**

- [ ] The swells of bars 29–38 sound natural; try one with a distorted guitar and with an instrument plugin.
- [ ] A plugin whose volume follows expression (CC 11) is not too quiet before the first swell (#834).
- [ ] A few of your own songs: the pages, a PDF and a part look right, and nothing is slow. (A song with
      200,000 notes and 71 pages needs about 18 seconds before it prints.)
- [ ] Copying and pasting between Taktloft and other programs, in the Windows and the Linux program.
