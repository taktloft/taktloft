// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { describe, expect, it } from "vitest";

import { anchor, readHandbookIndex, readPage } from "../../plugins/handbook-index.mjs";
import { type HandbookIndex, pageEntries, sectionEntries, wholeWordPoints } from "./handbook";

const source = `---
# a comment: not a field
title: "What's new"
description: 'Every ''change''.'
sidebar:
  order: 3
---

## Keys

\`\`\`sh
## not a heading
\`\`\`

### The \`.tlft\` file, [saved](/how-to/save-and-restore/) with <kbd>Ctrl</kbd>+<kbd>S</kbd>

## Keys

#### Too deep
`;

describe("the index of the handbook", () => {
  it("reads title, description, order and headings of a page", () => {
    expect(readPage(source)).toEqual({
      title: "What's new",
      description: "Every 'change'.",
      order: 3,
      headings: [
        ["Keys", "keys"],
        ["The .tlft file, saved with Ctrl+S", "the-tlft-file-saved-with-ctrls"],
        ["Keys", "keys-1"],
      ],
    });
  });

  it("makes anchors as the handbook does", () => {
    expect(anchor("Über Taktloft: Song & Takt", new Map())).toBe("über-taktloft-song--takt");
  });

  it("has every page in English and German, without the home page and What's new", () => {
    const index = readHandbookIndex();
    const paths = index.en.map((p) => p.path);
    expect(index.de.map((p) => p.path)).toEqual(paths);
    expect(paths).toContain("how-to/lyrics");
    expect(paths).toContain("how-to");
    expect(paths).not.toContain("");
    expect(paths.filter((p) => p.startsWith("whats-new") || p.startsWith("de/"))).toEqual([]);
    const lyrics = (language: "en" | "de") => index[language].find((p) => p.path === "how-to/lyrics")?.title;
    expect(lyrics("en")).toBe("Write lyrics");
    expect(lyrics("de")).toBe("Songtext schreiben");
  });
});

const page = { path: "how-to/lyrics", title: "Write lyrics", description: "Words under the notes.", headings: [["Copy lyrics", "copy-lyrics"] as [string, string]] };
const index: HandbookIndex = { en: [page], de: [{ ...page, title: "Songtext schreiben", headings: [["Songtext kopieren", "songtext-kopieren"]] }] };

describe("the handbook in the search", () => {
  it("finds a page by its title and description, and opens it in the language's folder", () => {
    expect(pageEntries(index, "en")).toEqual([{ page: "how-to/lyrics", label: "Write lyrics", terms: "write lyrics words under the notes." }]);
    expect(pageEntries(index, "de")[0]?.page).toBe("de/how-to/lyrics");
  });

  it("ranks a whole word above the beginning of one", () => {
    expect(wholeWordPoints("Einen Takt auswählen", ["takt"])).toBe(4);
    expect(wholeWordPoints("Taktloft installieren", ["takt"])).toBe(0);
  });

  it("finds a section by its heading, not by its page's title alone", () => {
    expect(sectionEntries(index, "en", ["write"])).toEqual([]);
    expect(sectionEntries(index, "en", ["copy", "write"])).toEqual([
      { page: "how-to/lyrics#copy-lyrics", label: "Copy lyrics", detail: "Write lyrics", terms: "copy lyrics write lyrics" },
    ]);
    expect(sectionEntries(index, "de", [])[0]?.page).toBe("de/how-to/lyrics#songtext-kopieren");
  });
});
