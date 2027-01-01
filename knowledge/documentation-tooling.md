---
updated: 2027-01-01
area: tooling
---

# Documentation site: hosting and tools

**Summary:** On GitHub's free plan, GitHub Pages works only from a **public** repository; paid
plans can publish from a private repository, but the site itself is always public (private
sites need Enterprise Cloud). Pages allows 1 GB per site, ~100 GB traffic a month (soft) and
forbids using it as hosting for a commercial SaaS. For the site itself: **Starlight** (Astro, MIT)
has i18n built in; **mdBook** (Rust, MPL-2.0) is simpler and needs a separate helper for
translations. **lychee** (MIT/Apache-2.0) checks links, **Vale** (MIT) lints prose.

**Used by:** `docs/PLAN.md` §18 (Documentation)

**Related:** [open-source-licences](open-source-licences.md) (tool licences must fit the policy;
docs are CC-BY-4.0),
[ui-tooling](ui-tooling.md) (the UI's npm toolchain),
[handbook-writing](handbook-writing.md) (how pages are written),
[github-actions](github-actions.md) (CI on GitHub-hosted runners)

## Findings

### GitHub Pages

- With GitHub Free, the repository of a Pages site must be public. "GitHub Pages sites are
  publicly available on the internet, even if the repository for the site is private (if your
  plan or organization allows it)." **verified**:
  [Creating a GitHub Pages site](https://docs.github.com/en/pages/getting-started-with-github-pages/creating-a-github-pages-site),
  2026-11-09
- Private (access-controlled) Pages sites require GitHub Enterprise Cloud. **verified**:
  [Changing the visibility of your GitHub Pages site](https://docs.github.com/en/enterprise-cloud@latest/pages/getting-started-with-github-pages/changing-the-visibility-of-your-github-pages-site),
  2026-11-09
- Making a repository private unpublishes its Pages site. **reported**:
  [GitHub docs, repository visibility](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility)
  via search summary, 2026-11-09
- Limits: source repo recommended ≤ 1 GB; published site ≤ 1 GB; soft bandwidth limit 100 GB/month;
  soft limit of 10 builds/hour, which does not apply when publishing via a custom GitHub Actions
  workflow. Pages must not be used as free hosting for an online business, e-commerce or
  commercial SaaS. **verified**:
  [GitHub Pages limits](https://docs.github.com/en/pages/getting-started-with-github-pages/github-pages-limits),
  2026-11-09. A project's documentation is a normal use; the pricing/sign-up pages of the paid
  service should live elsewhere (own assessment, **unverified**).

### Alternative host

- Cloudflare Pages free plan: 500 builds per month (account-wide per a community thread), one
  concurrent build, 20-minute timeout. **verified** for the limits:
  [Cloudflare Pages limits](https://developers.cloudflare.com/pages/platform/limits), 2026-11-09
  (via search summary). Whether it builds from private GitHub repos on the free plan: not found.

### Site generators

- **Starlight** (Astro docs framework): MIT; i18n routing built in; versioning only via community
  plugin `starlight-versions` (MIT). **reported**: [GitHub withastro/starlight](https://github.com/withastro/starlight),
  [npm](https://npmjs.com/package/@astrojs/starlight), [toolquestor comparison](https://toolquestor.com/vs/docusaurus-vs-astro-starlight), 2026-11-09
- **mdBook**: MPL-2.0; translations via Google's `mdbook-i18n-helpers` (gettext, Apache-2.0),
  not in core. **reported**: [mdbook-i18n-helpers](https://github.com/google/mdbook-i18n-helpers),
  2026-11-09
- **In use (2026-11-16):** `@astrojs/starlight` 0.43.1 (MIT, peer `astro` ^7.2.10), `astro`
  7.4.12 (MIT), `starlight-links-validator` 0.27.0 (MIT, peers astro ≥ 7.2.10, Starlight ≥
  0.42). 236 npm packages; licences MIT (312 lock entries), Apache-2.0, ISC, BSD, MPL-2.0,
  BlueOak-1.0.0, CC0, 0BSD, and LGPL-3.0-or-later for sharp's libvips binaries (image
  processing at build time). **verified** (`npm view`, `package-lock.json`, 2026-11-16)
- Starlight ≥ 0.39 rejects a sidebar entry that has both `label` and `autogenerate`: it must
  be a group `{ label, items: [{ autogenerate: { directory } }] }`; `translations` works on
  the group. **verified** (build error message, 2026-11-16)
- A locale without a page falls back to the default locale's content at the same URL, with
  the note "Dieser Inhalt ist noch nicht in deiner Sprache verfügbar." **verified** (own
  build, 2026-11-16)
- `starlight-links-validator` reports links to such fallback pages (e.g. `/de/x/` when only
  `x.md` exists) as invalid, and validates anchors. **verified** (own build, 2026-11-16)
- Docusaurus has versioning built in (reported, same comparison); not looked at further.

### Checks

- **lychee-action** v2.9.0 (2026-07-09) is the latest release, Apache-2.0. **verified**
  (GitHub API, 2026-11-16)
- **lychee** link checker: Apache-2.0 OR MIT; GitHub Action `lychee-action` reportedly
  Apache-2.0. **reported**: [lychee README](https://docs.rs/crate/lychee/0.24.1/source/README.md),
  [Arch package](https://www.archlinux.org/packages/extra/x86_64/lychee), 2026-11-09
- **Vale** prose linter: CLI is MIT (a separate paid Vale Server exists). **reported**:
  [Vale on GitHub](https://github.com/jdkato/vale), 2026-11-09

## Dead ends

- Third-party blogs claim GitHub Pro allows *private* Pages sites; GitHub's docs say private sites
  need Enterprise Cloud. Trust the docs. (2026-11-09)
- docs.github.com pages are readable as Markdown via
  `https://docs.github.com/api/article/body?pathname=/en/<path>`. (2026-11-09)

## Open questions

- Cloudflare Pages with a private repo on the free plan.

## Changelog

- 2026-11-09: created (documentation requirement, PLAN §18)
- 2026-11-11: links to the notes of spike S2
- 2026-11-16: versions and behaviour of the handbook set up for M1 (Starlight sidebar groups,
  fallback pages, links validator, lychee-action)
- 2027-01-01: linked to handbook-writing (versions and licences not checked again)
