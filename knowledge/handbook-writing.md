---
updated: 2027-01-01
area: tooling
---

# Writing a handbook for newcomers, in English and German

**Summary:** Readers scan and want to finish a task, so a page serves one need (learn, do, look
up), opens with the answer, and uses numbered steps with one action each. Style guides agree on:
second person, active, present tense, place before action, condition before instruction, sentences
up to about 25 words. German technical writing adds: verbs instead of nouns, "wenn" clauses, no
nested clauses, one word per thing. Our rules built on this are the `handbook` skill.

**Used by:** `.claude/skills/handbook/`, `docs/PLAN.md` §18.1, issues #941, #942

**Related:** [documentation-tooling](documentation-tooling.md) (site, link checks, Vale);
[german-music-terminology](german-music-terminology.md) (which words the German handbook uses)

## Findings

### Page types and structure

- Diátaxis separates tutorials (learning), how-to guides (a task), reference (facts) and
  explanation (understanding). A how-to has "action and only action", no teaching; its title says
  what it shows how to do; it is written from the user's goal, not the tool's functions.
  **verified**: [diataxis.fr, how-to guides](https://diataxis.fr/how-to-guides/), 2027-01-01
- A tutorial avoids explanation, choices and abstraction, gives a visible result at every step and
  says what the learner should see. **verified**: [diataxis.fr, tutorials](https://diataxis.fr/tutorials/), 2027-01-01
- Reference describes and only describes, in uniform patterns, structured like the product.
  **verified**: [diataxis.fr, reference](https://diataxis.fr/reference/), 2027-01-01
- 79 % of test users scanned a new web page, 16 % read word by word. Usability rose by 58 % with
  half the words, by 47 % with a scannable layout, by 124 % with both plus neutral language.
  One study from 1997, on a tourism site. **verified**:
  [Nielsen Norman Group](https://www.nngroup.com/articles/how-users-read-on-the-web/), 2027-01-01
- Minimalist manuals (Carroll) anchor instruction in real tasks, cut what doesn't serve them, and
  put help for an error right after the step where it happens. **reported**:
  [instructionaldesign.org](https://www.instructionaldesign.org/theories/minimalism/), search summary, 2027-01-01

### Steps

- Google: one action per step; say where before what; goal before action; result after the action
  in the same step; "Optional:" first; document one way, the shortest one that works with the
  keyboard; don't repeat a procedure, link to it. **verified**:
  [Google style guide, procedures](https://developers.google.com/style/procedures), 2027-01-01
- Microsoft: a numbered list for several steps, each a full sentence starting with an imperative;
  all steps of a procedure should fit on one screen; an introduction never repeats the heading.
  **verified**: [Microsoft style guide](https://learn.microsoft.com/en-us/style-guide/procedures-instructions/writing-step-by-step-instructions), 2027-01-01

### Sentences and words

- GOV.UK: split sentences over 25 words; at most 5 sentences per paragraph; active voice; explain
  a specialist term at first use; use the words users use; experts prefer plain language too.
  **verified**: [GOV.UK, clear language](https://guidance.publishing.service.gov.uk/writing-to-gov-uk-standards/writing-guidelines/clear-language/), 2027-01-01
- Google: second person, active voice, conditions before instructions, sentence case, names of
  screen elements in bold, descriptive link text, nothing announced in advance. **verified**:
  [Google style guide, highlights](https://developers.google.com/style/highlights), 2027-01-01
- Comprehension above 90 % at 14 words per sentence and below 10 % at 43 is widely quoted (from
  Ann Wylie); the original study wasn't found. **unverified**:
  [Inside GOV.UK](https://insidegovuk.blog.gov.uk/2014/08/04/sentence-length-why-25-words-is-our-limit/), search summary, 2027-01-01

### German

- tekom's guideline "Regelbasiertes Schreiben" (2nd ed. 2013) lists, among others: conditions as
  "wenn" clauses (S 201), no long sentences (S 302), no clauses inserted into others (S 310,
  S 402), verb parts close together (S 305), at most two simultaneous actions per sentence
  (S 313), no process passive (S 501), no nominalisations (S 505), direct address (S 506a),
  present tense (S 507), no "sein + zu" (S 511), names of controls used consistently (B 301),
  common terms (L 107), no filler words (L 108). **verified** for the titles (table of contents of
  the [sample](https://www.tekom.de/fileadmin/tekom.de/Die_tekom/Publikationen/Leseproben/2013_RBS_Deutsch_fuer_die_TK_Leseprobe.pdf)), 2027-01-01
- The guideline collects rules without recommending them, so each team picks its own.
  **reported**: Congree white paper, search summary, 2027-01-01
- University of Innsbruck's guide: present tense, no modal verbs, active, say where first, leave
  out "einfach", give one way only. **verified**:
  [uibk.ac.at](https://www.uibk.ac.at/de/zid/best-practices-fur-userdokumentation/syntax-und-semantik/), 2027-01-01
- Ableton's German manual shows what to avoid: it mixes "du" and "Sie", and "Spur" and "Track",
  on one page. **verified**: [Ableton, Mischen](https://www.ableton.com/de/manual/mixing/), 2027-01-01

### Our choices (no source gives these numbers)

- German sentences up to 20 words (English 25), because German packs more into a word; paragraphs
  up to 4 sentences or 60 words; 7 steps per procedure; list items up to 40 words.

## Dead ends

- The text of tekom's rules is only in the book; the sample has the table of contents. Steinberg's
  German PDF manuals refuse automated downloads (403). (2027-01-01)
- Microsoft's German localization style guide: only copies on Scribd found. (2027-01-01)

## Open questions

- Do newcomers find answers faster with the rewritten pages? Watch two or three people use them.

## Changelog

- 2027-01-01: created for the handbook rewrite (#942)
