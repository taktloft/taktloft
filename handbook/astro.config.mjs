// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The user handbook (plan §18.1): Starlight, English first, German alongside. A German page
// that doesn't exist yet shows the English one with a "not translated yet" note.
import { defineConfig } from "astro/config";
import starlight from "@astrojs/starlight";
import starlightLinksValidator from "starlight-links-validator";

export default defineConfig({
  // No site URL yet: the handbook is published only once the repository is public.
  integrations: [
    starlight({
      title: "Taktloft",
      description: "The Taktloft handbook",
      // The logo (#496), written by ui/scripts/logo.mjs from ui/src/logo.ts.
      logo: { src: "./src/assets/logo.svg" },
      favicon: "/favicon.svg",
      customCss: ["./src/styles/theme.css"],
      defaultLocale: "root",
      locales: {
        root: { label: "English", lang: "en" },
        de: { label: "Deutsch", lang: "de" },
      },
      // Fails the build on a broken internal link or anchor (check 1 of plan §18.1).
      plugins: [starlightLinksValidator()],
      sidebar: [
        { label: "Getting started", translations: { de: "Erste Schritte" }, items: [{ autogenerate: { directory: "getting-started" } }] },
        { label: "Coming from Guitar Pro", translations: { de: "Umstieg von Guitar Pro" }, items: [{ autogenerate: { directory: "coming-from-guitar-pro" } }] },
        { label: "How-to guides", translations: { de: "Anleitungen" }, items: [{ autogenerate: { directory: "how-to" } }] },
        { label: "Reference", translations: { de: "Referenz" }, items: [{ autogenerate: { directory: "reference" } }] },
        { label: "Self-hosting", translations: { de: "Selbst betreiben" }, items: [{ autogenerate: { directory: "self-hosting" } }] },
        { label: "Developers", translations: { de: "Entwicklung" }, items: [{ autogenerate: { directory: "developers" } }] },
        { label: "What's new", translations: { de: "Neuigkeiten" }, items: [{ autogenerate: { directory: "whats-new" } }] },
      ],
    }),
  ],
});
