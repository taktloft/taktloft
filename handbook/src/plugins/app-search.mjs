// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The app's search (Ctrl+K, #990) links to pages and sections of this handbook from an index it
// makes from the sources (ui/plugins/handbook-index.mjs). This integration fails the build when
// a page or an anchor of that index is not on the built page.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { readHandbookIndex } from "../../../ui/plugins/handbook-index.mjs";

export default function appSearch() {
  return {
    name: "taktloft-app-search",
    hooks: {
      "astro:build:done": ({ dir }) => {
        const dist = fileURLToPath(dir);
        const missing = [];
        for (const [language, pages] of Object.entries(readHandbookIndex())) {
          const prefix = language === "en" ? "" : `${language}/`;
          for (const page of pages) {
            const path = `${prefix}${page.path}`;
            let html;
            try {
              html = readFileSync(`${dist}/${path}/index.html`, "utf8");
            } catch {
              missing.push(path);
              continue;
            }
            for (const [, anchor] of page.headings) {
              if (!html.includes(`id="${anchor}"`)) missing.push(`${path}#${anchor}`);
            }
          }
        }
        if (missing.length > 0) {
          throw new Error(
            `The app's search would link to what isn't there (ui/plugins/handbook-index.mjs):\n  ${missing.join("\n  ")}`,
          );
        }
      },
    },
  };
}
