// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The user handbook (plan §18.1): Starlight, English first, German alongside. A German page
// that doesn't exist yet shows the English one with a "not translated yet" note.
import { defineConfig } from "astro/config";
import starlight from "@astrojs/starlight";
import starlightLinksValidator from "starlight-links-validator";
import baseLinks from "./src/plugins/base-links.mjs";
import installerNames from "./src/plugins/installer-names.mjs";
import appSearch from "./src/plugins/app-search.mjs";

// Where this build is served (#594, #595): "" for the site root (the latest stable version),
// "/next" for main, "/v1.2.3" for a release. The deploy workflow and the release workflow set it.
const base = (process.env.HANDBOOK_BASE ?? "").replace(/\/+$/, "");

export default defineConfig({
  base: base || undefined,
  // Where the handbook is published (GitHub Pages with a custom domain, #595); canonical links
  // and the sitemap use it.
  site: "https://docs.taktloft.com",
  integrations: [
    baseLinks(base),
    installerNames(process.env.HANDBOOK_VERSION),
    // The pages and sections the app's search links to exist (#990).
    appSearch(),
    starlight({
      title: "Taktloft",
      description: "The Taktloft handbook",
      // The logo (#496), written by ui/scripts/logo.mjs from ui/src/logo.ts.
      logo: { src: "./src/assets/logo.svg" },
      favicon: "/favicon.svg",
      customCss: ["./src/styles/theme.css"],
      // A link into a version that hasn't the page (the app opens `/v1.2.3/<page>/`, #597; a
      // page that was renamed since) goes on to the same page of the latest version, which is
      // the site root. Pages serves the root's 404 page for every missing path; only that page
      // acts on it (its canonical link ends in /404/), and only for a path in a version folder,
      // so a page the root lacks too ends on the 404 page, not in a loop.
      head: [
        {
          tag: "script",
          content:
            "addEventListener('DOMContentLoaded',()=>{const m=/^\\/v\\d[^/]*\\/(.+)$/.exec(location.pathname);const c=document.querySelector('link[rel=canonical]');" +
            "if(m&&c&&/\\/404\\/$/.test(c.href))location.replace('/'+m[1]+location.search+location.hash);});",
        },
      ],
      // The version dropdown (in the theme select's place) and the version notice (#596).
      components: {
        Banner: "./src/components/Banner.astro",
        ThemeSelect: "./src/components/ThemeSelect.astro",
      },
      defaultLocale: "root",
      locales: {
        root: { label: "English", lang: "en" },
        de: { label: "Deutsch", lang: "de" },
      },
      // Fails the build on a broken internal link or anchor (check 1 of plan §18.1). Relative
      // links are allowed (and then not checked): the two buttons of the home pages are relative
      // because Starlight doesn't put the base in front of a link in the front matter (#594).
      plugins: [starlightLinksValidator({ errorOnRelativeLinks: false })],
      sidebar: [
        { label: "Getting started", translations: { de: "Erste Schritte" }, items: [{ autogenerate: { directory: "getting-started" } }] },
        { label: "Coming from Guitar Pro", translations: { de: "Umstieg von Guitar Pro" }, items: [{ autogenerate: { directory: "coming-from-guitar-pro" } }] },
        { label: "How-to guides", translations: { de: "Anleitungen" }, items: [{ autogenerate: { directory: "how-to" } }] },
        { label: "Reference", translations: { de: "Referenz" }, items: [{ autogenerate: { directory: "reference" } }] },
        { label: "Self-hosting", translations: { de: "Selbst hosten" }, items: [{ autogenerate: { directory: "self-hosting" } }] },
        { label: "Developers", translations: { de: "Entwicklung" }, items: [{ autogenerate: { directory: "developers" } }] },
        { label: "About", translations: { de: "Über Taktloft" }, items: [{ autogenerate: { directory: "about" } }] },
        { label: "What's new", translations: { de: "Neuigkeiten" }, items: [{ autogenerate: { directory: "whats-new" } }] },
      ],
    }),
  ],
});
