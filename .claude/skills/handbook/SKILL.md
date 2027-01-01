---
name: handbook
description: How to write and change the Taktloft handbook, in English and German. Use before you create, edit, rewrite or review any page in handbook/src/content/docs/, a What's new entry in handbook/changes/, or German app texts in ui/messages/de.json, and with every user-facing change, because each one updates both languages.
---

<!--
SPDX-FileCopyrightText: 2026 Taktloft contributors
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Write the handbook

**The reader** plays guitar, bass, drums or keys in a band and has just installed Taktloft. They
can read tab. They may not know Guitar Pro, a DAW, MIDI or music theory, and they may not be
technical. They have a question, scan for the answer and go back to their song. The *Developers*
pages have another reader: see "Developer pages" below.

Where the rules come from: `knowledge/handbook-writing.md`.

## Steps

1. **Try it.** Do the task in the app (`tools/devserver`) or read the code and the message
   catalog. Never describe from memory or from the old page.
2. **Read the whole page** you will change, and search the handbook for other places that
   describe the same thing.
3. **Decide the page type** (below) and what the reader wants to get done.
4. **Write the English page.** Rework the whole page if it breaks these rules, not only your part.
5. **Write the German page** in the same pull request, by `german.md` in this folder. Read that
   file first, every time.
   Until #944 closes, skip this step unless the German page is already rewritten. Skip it for
   developer pages: they are in English only.
6. **Check** (last section).

## One page, one type

| Type | The reader wants to | It contains | Folder |
|---|---|---|---|
| **Tutorial** | learn by doing | one path that always works, no choices; after each step, what they see | `getting-started/` |
| **How-to** | get one thing done | the steps, then variations; no theory | `how-to/` |
| **Reference** | look something up | complete, uniform facts, mostly tables; no instructions | `reference/` |

An explanation ("why are doubled parts apart?") is a short section at the end of a how-to, with a
heading that says what it explains. If a page mixes types, move the part that doesn't belong to
the page that owns it, and link there.

## Build of a how-to page

1. **Title:** what the reader wants to do, verb first: "Repeat a passage", not "Loop function".
2. **First paragraph:** what you get, and the fastest way to do it. Most readers can stop here.
3. **Steps** for the main task.
4. **Variations,** one heading each, the most common first.
5. **If something goes wrong:** the likely problem, next to the step where it happens.
6. **Details** only few readers need, at the end.
7. **Next:** at most two links.

**Leave out** what nobody would act on:

- what the screen already shows, such as colours, positions and what a button looks like;
- how Taktloft works inside, unless the reader hears or sees a result they would wonder about;
- every rare case. Describe the rule; name an exception only if it costs work or data.

## Steps

- Two or more actions in a row are a **numbered list**. A single action is a sentence.
- One action per step, at most seven steps. Split a longer task under two headings.
- Say **where**, then **what**: "In the **Track** tab, drag **Humanize**."
- Say **what for** before the action if it isn't obvious: "To hear only the bass, click **S**."
- Put the result in the same step, after the action: "Press <kbd>L</kbd>. The selection turns
  amber."
- Start an optional step with "Optional:".
- **Show one way,** the one a newcomer finds on the screen, with its key in brackets: "Click
  **Loop** (<kbd>L</kbd>)." Other ways go in one sentence after the steps.

## Sentences and paragraphs

- **One thought per sentence.** Aim for 15 words; never more than 25.
- **Talk to the reader:** "you", active, present tense. "Taktloft saves the song", not "the song
  is saved" or "will be saved".
- **Condition first, then the action:** "If the bar is full, press →."
- **Say what to do,** not what not to do. No double negatives.
- **A paragraph has one topic,** named in its first sentence, and at most four sentences or 60
  words.
- **Three or more parallel things are a list.** List items are built alike and stay under 40
  words. An item that needs more is a section.
- **Tables** are for looking up, with a few words per cell, not for sentences.
- **Brackets** hold a key, a unit or a short example, nothing the reader needs.
- No semicolons. No "simply", "just", "easily", "of course". No advertising.
- Plain words: "use", not "utilize"; "about", not "approximately".

## Words

- **One name for one thing,** everywhere, exactly as the app writes it (`ui/messages/en.json`).
- **Explain a term where it first appears** on a page, in half a sentence: "the **SoundFont** (the
  built-in collection of sampled instruments)". Link to the page that owns it for more.
- **Terms that always need it:** SoundFont, General MIDI, velocity, voice, bus, send, insert,
  automation, plugin, DI, polymeter, and every name Taktloft invented.
- Tab, fret, riff, bar, bend, palm mute and chord need no explanation.
- **Bold** is for names on the screen and the lead words of a list item. Keys are `<kbd>`.
- **Headings** are in sentence case, short, and make sense in the sidebar on their own.
- **Link text** says where the link goes, never "here" or "more".

## Content rules (owner, #644)

- **Answers first,** details after.
- **Say each thing once.** One page owns a feature; the others link to it.
- **Only what is:** no history ("now", "no longer", "since version …") and nothing Taktloft
  doesn't do. Exception: a feature on the roadmap, named briefly with a link to its issue. History
  belongs in *What's new*.
- **Users and developers apart:** building, code and architecture only under *Developers*.

## Developer pages (`developers/`, #952)

**The reader** programs and wants to build, change or contribute to Taktloft. They know Git, a
terminal and general programming terms, but not this project. All rules above hold, except:

- **Don't explain general programming terms** such as Git, a branch, CI, a crate or Markdown. Do
  explain Taktloft's own terms (a crate layer, the corpus, a change entry), tools few people know,
  and music and audio words: a programmer may not play an instrument.
- **Commands, file paths and how things work inside belong here,** and so does the reason for a
  decision, in a sentence, with a link to its ADR or issue.
- **Try it** means: run every command on the page, in the order a reader would, and compare the
  paths and names with the repository. Say which system a command is for.
- **Point to the source, don't repeat it:** `CONTRIBUTING.md`, `docs/` and the issues own their
  content. What is planned stays in the issues.
- **English only.** There is no German version, and `docgen check` doesn't ask for one.

`scripts/prose.mjs` applies as it does everywhere.

## Pictures

Add one where a reader would otherwise search the screen for something, such as the parts of a
panel. Use the demo song only (`ui/scripts/screenshots.mjs`), and write alt text that says what
the picture shows. The text must work without the picture.

## Example

Before (one sentence, 47 words, from *Play a song*):

> Start in the middle of a held note (a long note, a tie, a note that rings on) and you hear it
> from there, a little quieter the longer it has been ringing; the same at the start of a loop and
> the end of the count-in.

After:

> You can start in the middle of a long note. Taktloft plays the rest of it, a little quieter.

## Check

- [ ] `node scripts/prose.mjs <page>` for each language the page has. It finds long
      sentences, long paragraphs and words to avoid. Fix each, or have a reason.
- [ ] Follow your own steps in the app (developer pages: in a terminal), word by word. Every name
      matches the screen.
- [ ] Read only the title, first paragraph and headings. Do they answer the question?
- [ ] Read each sentence as someone who opened Taktloft for the first time today. Is there a word
      they don't know?
- [ ] English and German say the same, in the same order, with the same headings and links (not
      for developer pages). `cargo run -p docgen -- mark <page>` records it for the German page.
- [ ] `./build.sh handbook docgen` (links, anchors, generated pages, German pages that are behind).
