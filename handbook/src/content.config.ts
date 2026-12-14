// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

import { defineCollection } from "astro:content";
import { z } from "astro/zod";
import { docsLoader, i18nLoader } from "@astrojs/starlight/loaders";
import { docsSchema, i18nSchema } from "@astrojs/starlight/schema";

// The texts of the version dropdown and banner (#596), in `src/content/i18n/<language>.json`;
// `{version}` in them is filled in by the browser.
const versionTexts = z.object({
  "version.label": z.string(),
  "version.latest": z.string(),
  "version.prerelease": z.string(),
  "version.next": z.string(),
  "version.old": z.string(),
  "version.banner.old": z.string(),
  "version.banner.prerelease": z.string(),
  "version.banner.next": z.string(),
  "version.banner.link": z.string(),
});

export const collections = {
  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
  i18n: defineCollection({ loader: i18nLoader(), schema: i18nSchema({ extend: versionTexts.partial() }) }),
};
