<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: GPL-3.0-or-later
-->

# UI redesign: research, principles and three mockups (2026-11-20)

The owner asked for a full redesign that follows common design principles, with a colour
palette that is derived from a primary colour the user picks. This folder holds the proposal:
three mockups of the main window (as it looks right after start, with the demo song open), a
colour system, and the research behind both.

**Decided (owner, 2026-11-20):** mockup A, **Studio**, is built, with mockup B's idea as a
second layout, **Focus**, for practising and basic editing (switch: title bar, View menu, F7).
The colour engine is `ui/src/theme.ts`; `mockups/palette.js` is the proposal it grew from (the
light theme's band and the lightness nudge below were added while building it). The app as
built:

![Studio, dark, blue](screenshots/app-studio-dark-blue.png)

![Focus, dark, purple](screenshots/app-focus-dark-purple.png)

![Studio, light, green](screenshots/app-studio-light-green.png)

![Settings with the accent colours](screenshots/app-settings-dark-red.png)

Research facts and sources: [`knowledge/ui-design-and-colour.md`](../../../knowledge/ui-design-and-colour.md).

## What the research says, in short

- **Trend 2026: restraint.** The flashy styles are passing. What lasts is purposeful
  interfaces built from patterns people recognize, accessibility as a baseline, and dark/light
  themes that follow the system. "Liquid glass" belongs to spatial and mobile OSes, not dense
  desktop tools.
- **Principles we apply** (function before form):
  1. *Visibility of system status:* transport, position, tempo and saved state are always
     visible.
  2. *Recognition over recall:* labelled tool groups and visible shortcuts, not rows of
     cryptic two-letter buttons.
  3. *Consistency and standards:* one button style, one control height, one spacing scale
     (4 px grid), one icon set (Lucide, 1.75 px stroke).
  4. *Proximity and grouping (Gestalt):* tools grouped by what they act on: duration,
     voice, dynamics, technique, bar.
  5. *Progressive disclosure:* the score gets the space, and rare tools sit behind "More…" or
     the command search (Ctrl K).
  6. *Colour carries meaning:* 60 % neutral, 30 % secondary surfaces, 10 % accent. The accent
     marks only what is active, selected or primary. Red, amber and green keep fixed meanings
     (error, warning/solo, OK).
  7. *Accessibility:* WCAG 2.2 AA, so text at least 4.5:1 and controls and focus at least 3:1,
     checked automatically for every palette, including custom picks.

## The colour system: one colour in, the whole palette out

![Colour system](screenshots/palette.png)

The user picks one accent colour: red, green, blue or purple by default (dark tones), or any
colour from a picker. [`mockups/palette.js`](mockups/palette.js) derives every token in
OKLCH, a perceptual colour space (the approach Linear moved to; Material 3 does the same in
HCT):

| Token group | How it is derived |
|---|---|
| Neutrals: window, panel, control, hover, borders, text | Fixed lightness steps per theme; the accent's hue at chroma ≤ 0.012, so the greys are slightly tinted |
| Accent solid: buttons, play, active toggles | The user's hue and chroma; lightness clamped to 0.54–0.60 (dark) or 0.42–0.54 (light), then moved away from the panels until white or black text on it reaches 4.5:1 |
| Accent text, accent soft, accent line | Same hue; lightness set for text (0.80 dark / 0.46 light) and selected backgrounds |
| Text on the accent | White or near-black, whichever has more contrast (yellow picks get dark text) |
| Error, warning, success, playhead | Fixed hues; they don't follow the accent |
| Score (WebGL roles) | Ink, staff and bar lines from the neutrals; section names, cursor, selection and region lines from the accent |

All four defaults pass all nine contrast checks in both themes, and so does every pick: the app's
test (`npm run test:layout` in `ui/`) sweeps 2,160 colours over the whole OKLCH space in both
themes, 38,880 checks. A grey pick gives a graphite theme. Track colours (in
the bar overview) are hue rotations of the accent, so they always match it.

Implementation note: the engine must produce plain sRGB values because the score renderer
needs RGB uniforms, so the tokens are computed in TypeScript and set as CSS custom properties.
CSS relative colour syntax isn't needed.

## Mockup A: Studio (dark, DAW-like, dense)

![Mockup A, Studio](screenshots/a-studio.png)

For people who come from DAWs and Guitar Pro. Title bar with song tabs and a command search;
a transport row with a large play button and an "LCD" (bar, time, tempo, meter, key); an icon
rail on the left switches the side panel (Edit, Tracks, Mixer, Sound, Comments); the Edit
panel has labelled groups with real note glyphs (Bravura); the inspector uses tabs (Track,
Song, Note); and the bottom panel merges the mixer strip and a bar overview per track (the GP
"Global View", modernized), with section markers and the playhead.

*Strong at:* everything in reach, closest to what users of GP already know.
*Weak at:* busiest of the three; on small laptop screens the score gets less space.

## Mockup B: Focus (score first, floating tools)

![Mockup B, Focus](screenshots/b-focus.png)

The song is a sheet of paper on a dark desk (as in Dorico or MuseScore 4). The header shows
the song, a transport pill in the centre and sharing on the right. Tools float: a slim tool dock
on the left, a track switcher on the right, and a **contextual bar** at the bottom that shows
only the tools for what is selected (duration, common techniques, "…" for the rest).

*Strong at:* the calmest of the three, with the most room for the music; good for reading,
practising and sharing.
*Weak at:* heavy editing needs more clicks or shortcuts; floating panels can cover the score.

## Mockup C: Workbench (light, modes and sidebar)

![Mockup C, Workbench](screenshots/c-workbench.png)

Built like a modern document tool. A sidebar with the library and the song's tracks (mute,
solo, track colour). A **mode switch** (Write / Practice / Mix) changes the toolbar row
underneath, so each mode shows only its own tools. A properties panel on the right (track,
sound with amp knobs, mix). The transport and a **section timeline** (A Intro, B Verse …,
loop range, playhead) sit at the bottom.

*Strong at:* the clearest structure; modes keep the toolbar short; the section timeline suits
the band's rehearsal use.
*Weak at:* switching modes is one more concept to learn; the sidebar takes width.

## Every mockup works with every colour and theme

![Variants](screenshots/variants.png)

A custom pick (orange #CC6A1F) in mockup A:
[`screenshots/v-a-custom-orange.png`](screenshots/v-a-custom-orange.png).

Parts can also be mixed, for example A's layout with C's section timeline and B's contextual
bar.

## Reproducing the screenshots

The mockups are static HTML pages; the score in them is the real renderer drawing the demo
song in each palette (never a corpus song).

```sh
cargo run -p devserver &                                   # demo song on :8317
cd docs/design/ui-redesign/mockups
node capture-score.mjs                                     # score/*.png in every palette
npm pack lucide-static@0.460.0 && mkdir lucide && tar xzf lucide-static-0.460.0.tgz -C lucide
node render.mjs ../screenshots                             # all shots in shots.json
node render.mjs serve                                      # or browse http://127.0.0.1:8420/a-studio.html?primary=red&mode=light
```

`primary` takes `red`, `green`, `blue`, `purple` or a hex colour; `mode` takes `dark` or
`light`.
