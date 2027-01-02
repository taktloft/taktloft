// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The index of the handbook that the app's search (Ctrl+K, #990) is built with, so it finds
// pages without a connection: of every page its title, description and section headings (`##`,
// `###`), in English and German. Read from the handbook's sources when the UI is built; Vite
// gives it to the app as `virtual:handbook-index` (`handbookIndexPlugin`, vite.config.ts). The
// handbook's build checks that every section it names is on the built page
// (handbook/src/plugins/app-search.mjs), so the anchors here match Starlight's.
//
// Plain Node, no dependencies: the handbook's build imports it without ui/node_modules.

import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

const DOCS = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "handbook", "src", "content", "docs");

/** The sidebar's order of the folders (handbook/astro.config.mjs). */
const SECTIONS = ["getting-started", "coming-from-guitar-pro", "how-to", "reference", "self-hosting", "developers", "about"];

/** A page's anchor for a heading, as Starlight makes it (github-slugger); `used` counts the
 * anchors of the page so far: a second "Keys" is `keys-1`. */
export function anchor(text, used) {
  const base = text
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, "")
    .replace(/ /g, "-");
  let slug = base;
  while (used.has(slug)) {
    used.set(base, used.get(base) + 1);
    slug = `${base}-${used.get(base)}`;
  }
  used.set(slug, 0);
  return slug;
}

/** A heading's text as the page shows it: no links, code marks, emphasis or HTML tags. */
function plain(markdown) {
  return markdown
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/<[^>]*>/g, "")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/(\*\*|\*)(.+?)\1/g, "$2")
    .replace(/(^|\W)_(.+?)_(?=\W|$)/g, "$1$2")
    .trim();
}

/** A value of the front matter, without its quotes. */
function value(text) {
  if (text.startsWith('"')) return JSON.parse(text);
  if (text.startsWith("'")) return text.slice(1, -1).replaceAll("''", "'");
  return text;
}

/** One page's source: its title, description, place in the sidebar and headings. */
export function readPage(source) {
  const text = source.replace(/\r\n/g, "\n");
  const front = /^---\n([\s\S]*?)\n---\n/.exec(text);
  const field = (name, from = front?.[1] ?? "") => {
    const found = new RegExp(`^${name}: *(.+)$`, "m").exec(from);
    return found ? value(found[1].trim()) : "";
  };
  const title = field("title");
  if (title === "") throw new Error("no title in the front matter");
  const order = /^sidebar:\n(?:[ \t]+.*\n)*?[ \t]+order: *(\d+)/m.exec(`${front?.[1] ?? ""}\n`);

  const headings = [];
  const used = new Map();
  let fence = "";
  const body = text
    .slice(front?.[0].length ?? 0)
    .replace(/<!--[\s\S]*?-->|\{\/\*[\s\S]*?\*\/\}/g, "");
  for (const line of body.split("\n")) {
    const mark = /^\s*(`{3,}|~{3,})/.exec(line)?.[1];
    if (mark) {
      if (fence === "") fence = mark;
      else if (mark.startsWith(fence)) fence = "";
      continue;
    }
    if (fence !== "") continue;
    const heading = /^ {0,3}(#{2,6}) +(.*?)(?: +#+)? *$/.exec(line);
    if (!heading) continue;
    const name = plain(heading[2]);
    // Every heading takes its anchor; the search offers the first two levels.
    const slug = anchor(name, used);
    if (heading[1].length <= 3) headings.push([name, slug]);
  }
  return { title, description: field("description"), order: order ? Number(order[1]) : Infinity, headings };
}

/** The pages of the handbook in the folder `dir`: `{ path, file }`, without the home page, the
 * German pages and What's new (a generated list of releases). */
function pageFiles(dir) {
  const out = [];
  const walk = (folder) => {
    for (const entry of readdirSync(folder, { withFileTypes: true })) {
      const file = join(folder, entry.name);
      const name = relative(dir, file).split(sep).join("/");
      if (entry.isDirectory()) {
        if (name !== "de" && name !== "whats-new") walk(file);
        continue;
      }
      if (!/\.mdx?$/.test(name)) continue;
      const path = name.replace(/\.mdx?$/, "").replace(/(^|\/)index$/, "");
      if (path !== "") out.push({ path, name, file });
    }
  };
  walk(dir);
  return out;
}

/** `{ en: [page], de: [page] }`, a page being `{ path, title, description, headings }`, in the
 * sidebar's order. A page without a German version is listed in English there too, as the
 * handbook shows it. `files`: collects the files read. */
export function readHandbookIndex(dir = DOCS, files = []) {
  const read = (file) => {
    files.push(file);
    try {
      return readPage(readFileSync(file, "utf8"));
    } catch (error) {
      throw new Error(`${file}: ${error.message}`);
    }
  };
  const section = (path) => {
    const at = SECTIONS.indexOf(path.split("/")[0]);
    return at < 0 ? SECTIONS.length : at;
  };
  const pages = pageFiles(dir).map((p) => {
    const en = read(p.file);
    const german = join(dir, "de", p.name);
    return { path: p.path, en, de: existsSync(german) ? read(german) : en };
  });
  pages.sort((a, b) => section(a.path) - section(b.path) || a.en.order - b.en.order || a.path.localeCompare(b.path, "en"));
  const language = (code) =>
    pages.map((p) => ({ path: p.path, title: p[code].title, description: p[code].description, headings: p[code].headings }));
  return { en: language("en"), de: language("de") };
}

/** The Vite plugin: `import index from "virtual:handbook-index"`. */
export function handbookIndexPlugin() {
  const id = "virtual:handbook-index";
  const resolved = `\0${id}`;
  return {
    name: "taktloft-handbook-index",
    resolveId: (source) => (source === id ? resolved : undefined),
    load(loaded) {
      if (loaded !== resolved) return undefined;
      const files = [];
      const index = readHandbookIndex(DOCS, files);
      // The dev server builds the index anew when a page changes.
      for (const file of files) this.addWatchFile(file);
      return `export default ${JSON.stringify(index)};`;
    },
  };
}
