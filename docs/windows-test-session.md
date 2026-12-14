<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Windows test session

All Phase 0 spikes were built and measured on the Linux development machine, a virtual
machine without a graphics card. Windows is the main platform (plan §1), so every spike has
a part only the Windows test machine can answer: a real graphics card, the Windows audio
drivers (ASIO), WebView2 as the webview, a German keyboard. This guide collects all of it
into one session, to be done once the last spike (S4) is finished.

**Done on 2026-11-13**; the results are in ADRs 0001–0005. The commands below include the
corrections found that day (`layoutbench` takes one song, plugin names and `clap:`/`vst3:`
prefixes, `--device`, overruns instead of xruns). Part 4 needs manual steps until `tonecheck`
is fixed: see "Known problems" there.

| Part | Spike | What it answers | Time |
|---|---|---|---|
| [1](#part-1-the-document-store-s1) | S1 document store | Are opening and editing as fast on the reference machine as on Linux? | 5 min |
| [2](#part-2-the-app-layout-and-drawing-s2) | S2 layout and rendering | Does a keystroke appear within 8 ms with WebView2 and a real graphics card? Do shortcuts work on a German keyboard? How long does the app take to start, and how much memory does it use? | 20 min |
| [3](#part-3-audio-and-plugins-s3) | S3 audio and plugins | Does audio run without dropouts at 128 samples (ASIO)? Do our test plugins and the band's plugins load, play and show their editors? | 45 min |
| [4](#part-4-guitar-sound-s4) | S4 guitar sound | Does the built-in guitar sound as real as Guitar Pro 8's, in a blind test? How many amped guitar tracks fit on one core? | 90 min (+ listeners) |

Everything you run writes text files. At the end you send those files and a few notes
([what to send back](#what-to-send-back)). Nothing here installs Taktloft or changes the
system; the test programs run from a folder and can be deleted afterwards.

**Privacy:** the benchmark song and the monster are private. They stay on your machines.
The tools never print their notes or track names (only counts and times), but `gpstat` and
`docbench` print the file name you give them. That's fine to send to Claude in a session, it
just never goes into the repository.

---

## Preparation (about 20 minutes)

### 0.1 Note the machine

Open a text editor and start a file `notes.txt` in the test folder (created in 0.2). Write
down, as far as you know them:

- Windows version (Settings → System → About: "Edition" and "Version"),
- processor and memory (same page),
- graphics card (Task Manager → Performance → GPU),
- screen resolution, scaling (Settings → System → Display: "Scale") and refresh rate
  (Display → Advanced display: "Choose a refresh rate"),
- audio interface and whether it has its own ASIO driver (the manufacturer's driver page
  says so; ASIO4ALL or FlexASIO don't count as "own"),
- keyboard layout (German QWERTZ, presumably).

These explain the numbers: a 144 Hz screen shows a change sooner than a 60 Hz one, and the
audio results depend entirely on the interface's driver.

### 0.2 Download the test programs

GitHub Actions builds the programs when the CI workflow is started by hand (the measuring
tools and `audiocheck` are built only then). To try just the app, the run of any pull request
has it as the artifact `taktloft-windows-exe`: unpack the folder and start `taktloft-desktop.exe`.

1. On github.com, open the repository `taktloft/taktloft` → tab **Actions**.
2. Click **CI** in the list on the left, then **Run workflow**, keep branch `main` and click the
   green **Run workflow** button. The Windows job takes about 20 minutes.
3. Open that run once it has a green tick. At the bottom of the run's page, under **Artifacts**, download:
   - `windows-test-tools` (the app, `layoutbench`, `docbench`, `gpstat`, `tonecheck`),
   - `audiocheck-windows` (audio, Windows' own driver model),
   - `audiocheck-windows-asio` (audio through ASIO; if this one is missing, the ASIO build
     failed in CI: note it and skip the ASIO steps).
4. Create a folder, e.g. `C:\taktloft-test`, and unpack all three zips into it. The
   `audiocheck` from the ASIO zip has the same name as the other one: rename it to
   `audiocheck-asio.exe`.

The programs aren't signed yet. If Windows shows "Windows protected your PC", click **More
info** → **Run anyway** (once per program).

### 0.3 Songs and sounds

1. Copy the **benchmark song** (the one in `bench/corpus/` on the Linux machine; you have the
   original from Guitar Pro too) into the folder and rename it to `benchmark.gp`.
2. The **monster** (the benchmark song with every track four times and every bar twice) can
   be made right there; see 0.4 for the window to type it in:
   ```powershell
   .\gpstat.exe monster benchmark.gp monster.gp
   ```
3. Download **MuseScore General** (the SoundFont the app's built-in sounds come from):
   `MuseScore_General.sf3` from
   `https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/`, into the folder.
4. Install **plugin test set A** with their normal Windows installers, choosing VST3 and CLAP
   where asked: Neural Amp Modeler, Surge XT, Airwindows Consolidated, Dragonfly Reverb
   (plan §12.6; download pages in `knowledge/plugin-formats-and-free-plugins.md`). Also
   install the band's plugins (**set B**) if they aren't on this machine yet; ask the drummer
   for the list.

### 0.4 Open PowerShell in the folder

In Explorer, open `C:\taktloft-test`, click into the address bar, type `powershell` and press
Enter. A blue or black window opens in that folder. Every command below is typed there and
starts with `.\` (run the program from this folder).

Two things to know:

- `| Tee-Object x.txt` at the end of a command shows the output and also saves it to `x.txt`.
- The desktop app is a window program: PowerShell gets the prompt back at once while the
  window stays open. It writes its results with `--report FILE`; wait until its window has
  closed before you look at the file.

---

## Part 1: the document store (S1)

**What it does:** `docbench` opens a song into the collaborative document store, edits it
thousands of times, undoes, pastes, saves and merges two copies, and times all of it. On
Linux the benchmark song opened in 17 ms and a note change took 0.01 ms. This repeats it on
the real machine (ADR 0003).

```powershell
.\gpstat.exe stats benchmark.gp monster.gp | Tee-Object s1-gpstat.txt
.\docbench.exe benchmark.gp monster.gp | Tee-Object s1-docbench.txt
```

`gpstat` takes a few seconds, `docbench` about a minute (the monster is the slow part). Check
that `docbench` ends without an error message and that its "Read model" and "Sync" lines say
the check passed.

---

## Part 2: the app, layout and drawing (S2)

**What it does:** `taktloft-desktop.exe` is the app as it stands: it shows a song, you click a
note and type fret numbers. It measures how long a keystroke takes to reach the screen
(budget: 8 ms) and how long the first page takes. On Linux: 5–6 ms per keystroke, about
1 second from start to first page (ADR 0004).

### 2.1 Look at it (5 minutes)

```powershell
.\taktloft-desktop.exe
```

The demo song opens (4 tracks, 32 bars). Check and note anything that looks wrong:

- The music looks sharp and complete: tab numbers, notes, beams, rests, the drum staff. In
  bars 17–23 the second guitar plays 7/8 against everyone else's 4/4; its purple bar lines
  sit between the other tracks' beats.
- **Theme:** it follows Windows' light or dark mode. The toolbar button switches it.
- **Zoom:** Ctrl and mouse wheel, or Ctrl++ and Ctrl+-. The music stays sharp at every size.
- **Scrolling:** the mouse wheel scrolls sideways, Shift+wheel up and down. It should feel
  smooth, without stutter.
- **Editing:** click a fret number, type `5`; type `1` then `2` quickly for 12; Ctrl+Z
  undoes, Ctrl+Y redoes. Arrow keys move the blue box. Typing feels instant.

The status bar at the bottom shows the keystroke times. Close the window.

### 2.2 Keyboard test (3 minutes)

**What it does:** checks that shortcuts follow the letters printed on a German keyboard
(Ctrl+Z is the key labelled Z, which sits where Y is on an English keyboard), and that AltGr,
which Windows reports as Ctrl+Alt, never triggers a shortcut. It records every key with what
Windows made of it.

```powershell
.\taktloft-desktop.exe --keyboard-test --report s2-keys.txt
```

The cursor sits on the first note. With the German layout active, press these keys one after
another, slowly:

1. `7` → the note becomes 7
2. Ctrl+Z → back to the original number (undo)
3. Ctrl+Y → 7 again (redo)
4. AltGr+Q (types @) → nothing happens
5. AltGr+7 (types {) → nothing happens
6. Ctrl++ (the + key next to Ü) → zooms in
7. Ctrl+- (the - key next to the right Shift) → zooms out
8. Ctrl+Shift+Z → nothing visible (nothing left to redo)
9. `9` → the note becomes 9

Close the window. Note in `notes.txt` whether each step did what it says.

### 2.3 Speed of the app (5 minutes, the window works on its own)

**What it does:** types 1,000 fret numbers by itself through the same code a real key press
takes, and times each one; also times the messages between the app's window and its engine.
It loads the song, waits until it has everything, runs, and closes itself. Don't touch the
mouse or keyboard meanwhile.

```powershell
.\taktloft-desktop.exe --bench-ipc --bench-keys 1000 --report s2-bench.txt
.\taktloft-desktop.exe --bench-ipc --bench-keys 1000 --report s2-bench.txt benchmark.gp
.\taktloft-desktop.exe --bench-ipc --bench-keys 1000 --report s2-bench.txt monster.gp
```

Run them one after another, waiting each time until the window has closed (the monster takes
about a minute). All three append to `s2-bench.txt`.

### 2.4 Memory (5 minutes)

**What it does:** shows how much memory the app needs with a large song. The budget is
500 MB for the monster; on Linux it was about 520 MB, half of it the webview.

1. `.\taktloft-desktop.exe monster.gp`, wait 10 seconds after the music appears.
2. Open Task Manager (Ctrl+Shift+Esc) → **Details**. Write into `notes.txt` the "Memory
   (active private working set)" of `taktloft-desktop.exe` and of every `msedgewebview2.exe`
   (WebView2 runs as several processes; add them up).
3. Close the app. Repeat with `benchmark.gp`.

### 2.5 The engine alone (2 minutes)

**What it does:** times layout and editing without any window, to separate the engine from
the webview.

```powershell
.\layoutbench.exe benchmark.gp | Tee-Object s2-layoutbench.txt
.\layoutbench.exe monster.gp | Tee-Object -Append s2-layoutbench.txt
```

`layoutbench` takes one song at a time; `-Append` adds the second run to the same file.

---

## Part 3: audio and plugins (S3)

**What it does:** `audiocheck` drives the audio engine directly: it lists the audio devices,
loads the SoundFont and the plugins, and plays through them while it measures how much of
each audio buffer the processing uses ("load") and whether there were dropouts ("xruns",
audible clicks). The goal is 128 samples per buffer (about 2.7 ms) without dropouts, which on
Windows needs ASIO (ADR 0002). On Linux all of this passed with set A.

Turn the volume down before the first `play`: it plays a riff.

### 3.1 Devices and the SoundFont

```powershell
.\audiocheck.exe devices | Tee-Object s3-devices.txt
.\audiocheck-asio.exe devices | Tee-Object s3-devices-asio.txt
.\audiocheck.exe soundfont MuseScore_General.sf3 | Tee-Object s3-soundfont.txt
```

The second command lists the ASIO drivers. In the SoundFont output, "loops out of range" must
be 0.

### 3.2 Plugins load (test set A and B)

```powershell
.\audiocheck.exe scan --load --editor | Tee-Object s3-scan.txt
```

It finds every installed CLAP and VST3 plugin, loads each, lets it process a second of audio
and opens its editor for two seconds. Many windows flash by; don't click them. A plugin that
crashes the program is a finding: note its name and run again with `--path` pointing at the
other plugins' folders, or send what you have. This covers the band's plugins (set B) too, if
they are installed on this machine.

### 3.3 Playing with Windows' own driver (WASAPI)

```powershell
.\audiocheck.exe play --soundfont MuseScore_General.sf3 --song benchmark.gp --seconds 60 | Tee-Object s3-wasapi.txt
```

All tracks of the benchmark song through the built-in SoundFont player. WASAPI ignores the
requested buffer and uses its own (usually 480 samples); this is the baseline without ASIO.
Listen for clicks.

### 3.4 Playing through ASIO at 128 samples

Skip if there is no ASIO driver or no `audiocheck-asio.exe`. If 3.1 lists more than one ASIO
driver, add `--device` with part of the right one's name (e.g. `--device "Studio USB"`) and
check the `device:` line at the start of the output. A plugin installed as both CLAP and VST3
needs the `clap:` or `vst3:` prefix in `--instrument` and `--effect`.

```powershell
.\audiocheck-asio.exe play --host ASIO --buffer 128 --soundfont MuseScore_General.sf3 --song benchmark.gp --seconds 60 | Tee-Object s3-asio-soundfont.txt
.\audiocheck-asio.exe play --host ASIO --buffer 128 --instrument "clap:Surge XT" --effect "NeuralAmpModeler" --effect "clap:Dragonfly Room Reverb" --editor --seconds 300 | Tee-Object s3-asio-plugins-clap.txt
.\audiocheck-asio.exe play --host ASIO --buffer 128 --instrument "vst3:Surge XT" --effect "NeuralAmpModeler" --effect "vst3:Dragonfly Room Reverb" --editor --seconds 300 | Tee-Object s3-asio-plugins-vst3.txt
```

In the second and third command the plugin editors open. NAM starts without a model and
stays almost silent: load `amp.nam` with its model button first. Then play with the knobs (Surge XT's
presets, the reverb's size) while it plays, for up to five minutes, then close the editors.
Note whether you heard clicks.

### 3.5 Where the limit is

```powershell
.\audiocheck-asio.exe play --host ASIO --buffer 128 --instrument "clap:Surge XT" --effect "clap:Dragonfly Room Reverb" --copies 8 --seconds 30 | Tee-Object s3-copies.txt
```

`--copies 8` loads the chain eight times. Watch **overruns** (buffers that took longer to
compute than they last) and the **load**, not xruns: the ASIO driver may not report xruns at
all, so "xruns 0" can appear even when the sound is broken. If the summary shows
`overrun 0` and the average load is well below 100 %, raise the number (16, 24, 32, …); if it
has overruns, lower it. Note the highest number with no overruns, its average load, and
whether you heard clicks. Name each run's file after its count (`s3-copies-16.txt`, …).

---

## Part 4: guitar sound (S4)

The question: is Taktloft's built-in guitar (a physical model of the strings and pickup,
followed by a NAM amp model and a cabinet) good enough to be the default guitar sound? Only
ears can answer it, so this part is a **blind listening test**: the same few bars from
several sources, matched in loudness, in random order, rated without knowing which is which.
Background and the go/no-go rule: [ADR 0005](adr/0005-guitar-sound.md); the tool:
[`tools/tonecheck/README.md`](../tools/tonecheck/README.md).

The test doesn't need the Windows machine itself, only Guitar Pro 8 and a browser; do it
wherever GP8 is installed. More listeners make it more reliable: if bandmates can spare 15
minutes each, give them the finished test folder (4.6).

**Known problems (2026-11-13), until `tonecheck` is fixed** (ADR 0005, plan step 3):

- `render` and `amp` clip at 0 dBFS. If a "wrote … (peak … dBFS)" line shows a peak above 0,
  use a quieter copy of the cabinet IR (an IR is used as it is, so −15 dB on the IR is −15 dB
  on the output) for all versions of that excerpt.
- GP8's DI is 15–20 dB louder than ours, which drives the amp harder. Measure both with
  `abtest` (the "LUFS" before the arrow) and pass the difference to `amp` as `--trim`.
- `abtest` can't find an excerpt in amped high-gain audio reliably (it placed some 0.3–4 s
  off). Export GP8's audio from 2 bars before the excerpt, cut every GP8 file to the excerpt
  plus a little margin, and build each test file with that file first and its `--start` given.
- The NAM plugin release 0.7.13 can't load current TONE3000 captures; use its development
  build (`knowledge/plugin-formats-and-free-plugins.md`).

### 4.1 An amp model and a cabinet (10 minutes)

The built-in chain plays NAM amp models (`.nam` files, 48 kHz) and cabinet impulse
responses (`.wav`). For the test, use what you have or download them for your own use:

- **amp.nam**: a NAM capture of a crunch or high-gain amp, "amp only" (no cabinet), e.g. from
  TONE3000 (tone3000.com). If you have your own captures, even better.
- **cab.wav**: a cabinet impulse response you own (most IR packs, including free ones, may be
  used but not passed on). Without one, `tonecheck` uses a built-in stand-in cabinet; that is
  a weaker test, note it.

Copy both into the test folder. They stay private (licences, plan §12.6); don't send them.

### 4.2 Choose the excerpts (10 minutes)

Pick **four to six excerpts of 2–4 bars** from songs you know well, from the benchmark song
or other `.gp` files, so you can judge them. Cover:

1. a clean or lightly crunchy part (arpeggios, chords that ring): the hardest test,
2. palm-muted rhythm, power chords,
3. a lead line with bends, slides, vibrato, hammer-ons,
4. a bass line,
5. optionally a 7-string riff and natural harmonics.

If a song lacks one of these, the étude fills the gap: `.\tonecheck.exe etude --tab` prints
short phrases for each as tab, to type into Guitar Pro (tempo 100, 4/4).

Write into `notes.txt` for each excerpt: song file, track number (as in Guitar Pro, from 1),
bars (from 1), and a short name (`clean`, `riff`, `lead`, `bass`…).

### 4.3 Export from Guitar Pro 8 (20 minutes)

For each excerpt's track in GP8: **solo the track** and switch off reverb, delay and any
stereo effects in its sound settings, so all versions are compared dry. Then export audio
(WAV) of the whole song:

- `gp8-<name>.wav`: with the track's normal GP8 sound, amp included. Pick a GP8 preset close
  to the amp model's sound (clean / crunch / high gain).
- `gp8di-<name>.wav`: the same with GP8's amp and cabinet **switched off**, if GP8 lets you,
  so only its sampled guitar remains (a "DI"). If GP8 doesn't allow it, skip this file and
  note it.

### 4.4 Render Taktloft's versions and run GP8's DI through the same amp (5 minutes)

For each excerpt (replace song, track, bars and name):

```powershell
.\tonecheck.exe render --song benchmark.gp --track 2 --bars 9-12 --amp amp.nam --ir cab.wav --wav ours-lead.wav --di oursdi-lead.wav | Tee-Object -Append s4-render.txt
.\tonecheck.exe amp --input gp8di-lead.wav --amp amp.nam --ir cab.wav --wav gp8diamp-lead.wav
```

The first writes our amped version and our DI; the second puts GP8's DI through exactly the
same amp and cabinet, so the comparison is about the guitar, not the amp. Without `cab.wav`,
leave out `--ir cab.wav` in both.

**Optional, the best reference:** record the excerpt on your own guitar straight into the
audio interface (DI, no amp, about −18 dBFS peaks on single notes), as `realdi-lead.wav`, and
run it through the chain the same way (`realamp-lead.wav`).

### 4.5 Build the test (5 minutes)

Two comparisons per excerpt: amped, and DI only (the DI one is much harder on the model).
The first `--source` is our render, from which the excerpt is cut; `tonecheck` finds the same
bars in the GP8 exports by itself.

```powershell
.\tonecheck.exe abtest --out test --name lead-amp --source taktloft=ours-lead.wav --source gp8=gp8-lead.wav --source gp8di=gp8diamp-lead.wav | Tee-Object -Append s4-abtest.txt
.\tonecheck.exe abtest --out test --name lead-di --source taktloft=oursdi-lead.wav --source gp8di=gp8di-lead.wav | Tee-Object -Append s4-abtest.txt
```

Add `--source real=realamp-lead.wav` (or `realdi-lead.wav`) if you recorded yourself. The
output lists each source's offset; if an offset looks wrong (the excerpt wasn't found), add
`--start`/`--end` in seconds to cut a shorter, more distinctive passage. Our render ends with
two seconds of ring-out: `s4-render.txt` says where the last bar ends; pass that as `--end`.

**Don't listen to the files before the test**, and don't look at their names in the folder.

### 4.6 Listen (15 minutes per listener)

Open `test\abtest.html` in a browser (double-click), choose all `.wav` files in `test`, and
follow the page: headphones or good speakers, one volume for the whole test, rate every
version (0 = clearly fake, 100 = can't tell it from a recording), pick the most real one per
page. At the end, download the results: `listening-test-results.json`, renamed to
`s4-results-<who>.json`. Bandmates do the same with a copy of the `test` folder.

### 4.7 CPU on this machine (2 minutes)

```powershell
.\tonecheck.exe bench --amp amp.nam | Tee-Object s4-bench.txt
.\tonecheck.exe tuning | Tee-Object s4-tuning.txt
```

---

## What to send back

Send everything in one go (zip the folder's `.txt` files, or paste them into the chat):

| File | From step |
|---|---|
| `notes.txt` | 0.1 machine, 2.1 what looked wrong, 2.2 which keys did what, 2.4 memory, 3.3/3.4 clicks heard, 3.5 highest number of copies, 4.2 excerpts, 4.3 GP8 presets used and whether its amp could be switched off, anything you noticed while listening |
| `s1-gpstat.txt`, `s1-docbench.txt` | Part 1 |
| `s2-keys.txt`, `s2-bench.txt`, `s2-layoutbench.txt` | Part 2 |
| `s3-devices.txt`, `s3-devices-asio.txt`, `s3-soundfont.txt`, `s3-scan.txt`, `s3-wasapi.txt`, `s3-asio-*.txt`, `s3-copies.txt` | Part 3 |
| `s4-render.txt`, `s4-abtest.txt`, `s4-bench.txt`, `s4-tuning.txt`, `s4-results-*.json` | Part 4 (not the audio files, the amp model or the IR) |

Plus a screenshot (Win+Shift+S) of anything that looked wrong, of the **demo song only**.

Claude then compares the numbers with the budgets (plan §16) and the Linux results in ADRs
0002–0005, writes the Windows results into those ADRs, and proposes what to change where a
budget is missed.

## If something goes wrong

- **A program closes at once or prints an error:** copy the error text into `notes.txt` and go
  on with the next step.
- **The app window stays white:** WebView2 is missing (rare on Windows 10 and 11). Install the
  "Evergreen Bootstrapper" from Microsoft's WebView2 download page and try again.
- **The app's report file is empty:** the window was closed before it finished; run the step
  again and wait.
- **A plugin is not found in 3.2:** it may have installed only one format, or into another
  folder. Add `--path "C:\path\to\folder"` and note where it was.
