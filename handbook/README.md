<!--
SPDX-FileCopyrightText: 2026 Andreas Strasser
SPDX-License-Identifier: CC-BY-4.0
-->

# Taktloft handbook

The user handbook: a [Starlight](https://starlight.astro.build/) (Astro) site. Its content is
licensed CC-BY-4.0. What goes in it and the rules for keeping it current are in
`docs/PLAN.md` §18.1.

## Requirements

- Node.js 22.23.4 or newer, as Astro requires (CI uses Node 24).
- npm 9.6.5 or newer.

Run all commands below in `handbook/`.

## Run it locally while writing

```sh
npm ci          # once, and again after package-lock.json changes
npm run dev
```

This starts a dev server at <http://localhost:4321/> that reloads each page when you save it.

To open it from another device on your network, such as a phone or a second computer:

```sh
npm run dev -- --host
```

Astro then prints the network address to open. Anyone on the same network can open it, so
only use it on networks you trust.

## Build it

```sh
npm ci
npm run build
```

This writes the finished static site to `dist/`, which git ignores. The build fails on a
broken internal link or anchor (`starlight-links-validator`), so a successful build also means
the links are valid. Every CI run (each pull request, and nightly on `main`) does the same build and uploads `dist/` as the `handbook` artifact.

Don't open `dist/index.html` directly: browsers block the site's JavaScript modules when loaded
from `file://`. Serve the built site over HTTP instead:

```sh
npm run preview   # serves dist/ at http://localhost:4321/
```

From the repository root, you can run `npm --prefix handbook run preview`.

## Where things are

- `src/content/docs/`: the pages, in Markdown or MDX. The sidebar follows the folders (see
  `astro.config.mjs`).
- `src/content/docs/de/`: German pages, at the same paths as the English ones. A page that
  isn't translated yet shows the English text with a "not translated yet" note. See "German
  pages" below.
- `examples/`: example songs the handbook offers. A test checks that each one opens.
- `changes/`: the entries of the *What's new* page, one file per change (see below).

Some reference pages are **generated** from the code by `tools/docgen`, and they say so at
the top. Don't edit them by hand: change the code's metadata, then run this from the
repository root:

```sh
cargo run -p docgen -- write   # rewrite the generated pages
cargo run -p docgen -- check   # also part of `./build.sh check` and every CI run: fails if a generated page is out of date
```

## German pages

Every page but the *Developers* section (English only, #952) exists in English and German, and a
change updates both in the same pull request (#941). The writing rules for both languages are in
[`.claude/skills/handbook/`](../.claude/skills/handbook/SKILL.md).

Each German page says which English version it follows, in a `source:` line in its front matter:
git's id of the English page's text.

```md
---
title: Tabs mit der Tastatur eingeben
source: ba7dcbfdbd0c
---
```

`cargo run -p docgen -- check` (part of `./build.sh check`) fails if a German page is
missing, has no `source:` or is behind, and prints the `git diff` that shows what changed in English. It
also fails on an app text without German.
After updating a page, run `cargo run -p docgen -- mark <page>` (for example
`how-to/enter-tab.md`) to record the new source.
The generated reference pages are German too and always current.

## Measure the text

`node scripts/prose.mjs <page>` lists long sentences, long paragraphs and words to avoid;
without a page it counts the findings of every page.

## What's new: one file per change

The *What's new* page (`src/content/docs/whats-new/index.md`) is not in the repository: it is
git-ignored, and `scripts/whats-new.mjs` writes it at the start of every `npm run build` and
`npm run dev` (so `./build.sh handbook` too). A change that users can see adds one file,
`changes/<issue>-<slug>.md`:

```md
---
# SPDX-FileCopyrightText: 2026 Andreas Strasser
# SPDX-License-Identifier: CC-BY-4.0
issue: 164
added: 2026-12-04
---

**Whammy bars from Guitar Pro 6.** `.gpx` files now bring their whammy bar dives and dips
([Bends and whammy bar](/how-to/edit-bends/#choose-a-preset)).
```

- `issue` is the issue the change closes; `area` (optional) is a free label.
- `added` is the day, `YYYY-MM-DD`, in UTC. Entries are listed newest first; to order several
  of one day, add the time: `2026-12-04T07:20`. Ties go by file name.
- The text is Markdown as it should read on the page, wrapped like the other entries, without
  the leading `- `. Link to the handbook page that explains the change.
- A malformed file fails the build with its name.

**How the page is made** (#665). Every stable tag `vX.Y.Z` is a section, dated by the tagged
commit. Its entries are the files in the tag's tree that no earlier stable tag has, with the
text they have in that first tag, so a released entry never changes, whatever happens to the
file later. "Not released yet" lists the files of the working tree that no stable tag has, and
is left out when there are none, so the handbook built from a release tag opens with its
version. A pre-release (`v1.2.0-rc1`) is not a section: its handbook lists the entries since the
last stable tag under its own version (`HANDBOOK_VERSION`, which `scripts/package-handbook.sh`
sets). Publishing a release in GitHub is all it takes; nothing is committed to `main`. Because
the tags are the record:

- Entry files stay where they are after a release; don't rename or delete one that is released
  (it would come back as "Not released yet"). Old files may be deleted in a batch: the tags have
  them.
- A checkout without the tags (a shallow clone, a source archive) lists every entry as not
  released yet, with a warning; in CI it is an error. Workflows that build the handbook fetch the
  whole history (`fetch-depth: 0`).
- Tags `v*` must not be moved or deleted (a repository ruleset can forbid it).
- `node --test scripts/whats-new.test.mjs` tries it against throwaway repositories.

## Publishing

`dist/` is a plain static site that any static host can serve. Every version of the handbook is
served under its own path (`/v1.2.3/`, `/next/`, and the latest stable version also at the site
root, #256), so a build has to know where it will live: `HANDBOOK_BASE` is that path (`/v1.2.3`;
empty or unset for the root). It sets Astro's `base`, and `src/plugins/base-links.mjs` puts it in
front of the pages' root-absolute links (`/how-to/lyrics/`), which Astro leaves alone in
Markdown. The two buttons of the home pages are relative links (`./getting-started/install/`),
because Starlight doesn't add the base to a link in the front matter; the link check doesn't
check relative links.

```bash
HANDBOOK_BASE=/next ./build.sh handbook
```

The installation page links to the installers of its release (#958). Its version comes from
`HANDBOOK_VERSION`, which `scripts/package-handbook.sh` sets. The page writes file names as
`Taktloft_…_amd64.deb`, and the build puts the version in (`src/plugins/installer-names.mjs`).
A build without a version, such as `/next/`, links to the page with all releases, and the browser
fills in the version that `/versions.json` names. To see the page as a release has it:

```bash
HANDBOOK_VERSION=0.1.0 ./build.sh handbook
```

`scripts/package-handbook.sh <tag> <prerelease|stable>` builds the handbook of a release for its
folder (and, for a stable release, once more for the root) and packs both with a `manifest.json`
into `handbook-v<version>.zip`. The release workflow attaches that file to every release, a
pre-release (`v1.3.0-rc1`) included (#594).

The workflow `.github/workflows/handbook.yml` publishes the site on GitHub Pages at
https://docs.taktloft.com (#595). `scripts/assemble-handbook-site.mjs` puts it together from
`/next/` (built from `main`) and the zip of every release (`node --test scripts/*.test.mjs`
tries its rules):

- `/` is the latest stable version, a redirect to `/next/` before the first stable release;
- `/vX.Y.Z/` is every stable version, kept for good;
- `/vX.Y.Z-rcN/` is the newest pre-release, while it is newer than the latest stable version;
  any other pre-release redirects to its final version (or the newest pre-release);
- `/versions.json` is what the version dropdown reads (#596): `latest` and `prerelease`
  (`{version, path}` or `null`), `next` (`{path}`) and `stable`, one entry per minor series
  (the newest patch version, `{version, series, path}`), newest first.

The site is rebuilt on a change to `handbook/` on `main`, when a Release run finishes, and by
hand (Actions → Handbook → Run workflow).

### Version dropdown and notices

Every version is a frozen build, so it can't know which versions came after it: the dropdown
(`src/components/VersionSelect.astro`, in the place of the theme select) and the notice at the
top of the page (`src/components/Banner.astro`) read `/versions.json` of the site when the page
loads (the rules are in `src/lib/versions.mjs`, tried by `scripts/handbook-versions.test.mjs`).
The dropdown lists the latest stable version, the release candidate while it is ahead, `next`
and the older minor series; it stays hidden with fewer than two entries (before the first
stable release) and on a local build, which has no `versions.json`. Switching goes to the same
page of the other version, else to the home page of the language, else of the version. The
notice appears on every version but the latest: "older version" with a link to the latest,
"release candidate" and "next, not released yet". Their texts are in `src/content/i18n/`, English
and German.

Search is the version's own (Pagefind indexes each build), and the language switch stays in
the version because the language folders (`/de/`) are inside each version. What a search engine
sees is decided when the site is assembled, not in the build: `scripts/assemble-handbook-site.mjs`
points the canonical link of every page of an older version and of the release candidate to the
same page of the latest version and marks them `noindex`.
