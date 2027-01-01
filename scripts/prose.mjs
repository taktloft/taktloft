// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Measures handbook pages against the writing rules that can be counted
// (.claude/skills/handbook/): long sentences, paragraphs and list items, semicolons, long
// brackets and words to avoid. Everything else needs a reader.
//
//   node scripts/prose.mjs PAGE...      each finding of these pages (Markdown files)
//   node scripts/prose.mjs              one line per page of the handbook, worst first
//   node scripts/prose.mjs --strict …   the same; exit code 1 when there is a finding

import { readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const DOCS = path.join(path.dirname(fileURLToPath(import.meta.url)), "../handbook/src/content/docs");

export const LIMITS = {
  en: { sentence: 25, paragraph: 60, sentences: 4, item: 40, brackets: 10 },
  de: { sentence: 20, paragraph: 60, sentences: 4, item: 40, brackets: 10 },
};

const AVOID = {
  en: [
    [/\b(simply|just|easily|obviously|of course)\b/gi, "filler"],
    [/\b(no longer|since version|older versions?|used to)\b/gi, "history"],
    [/\b(here|more)\]\(/gi, "link text"],
  ],
  de: [
    [/\b(einfach|natürlich|selbstverständlich|entsprechend|jeweils)\b/gi, "Füllwort"],
    [/\b(seit Version|ab Version|ältere[nr]? Version(en)?|in Versionen davor)\b/gi, "Geschichte"],
    [/\b(lässt|lassen) sich\b/gi, "nicht aktiv"],
    // Capitalised inside a sentence, so the formal address and not "sie" at its start.
    [/(?<=[\p{Ll},]\s)(Sie|Ihnen|Ihre?[mnrs]?)\b/gu, "Sie"],
    [/\bman\b/g, "man"],
    [/\b(hier|mehr)\]\(/gi, "Linktext"],
  ],
};

const words = (s) => s.split(/\s+/).filter((w) => /[\p{L}\p{N}]/u.test(w)).length;

/** The text as a reader sees it: no link targets, tags or emphasis marks. */
export function plain(text) {
  return text
    .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/<[^>]+>/g, "")
    .replace(/&nbsp;/g, " ")
    .replace(/[*`]/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/** The sentences of a plain text. "z. B." and "e.g." don't end one. */
export function sentences(text) {
  return text
    .split(/(?<!\b(?:e\.g|i\.e|z|z\. ?B|d|d\. ?h|bzw|ca)\.)(?<=[.!?]["”“)]?)\s+(?=["„“(]?[\p{Lu}\p{N}])/u)
    .filter((s) => words(s) > 0);
}

/** The blocks of prose of a page, with their line: paragraphs and list items. */
export function blocks(source) {
  const found = [];
  let current = null;
  let fence = false;
  let front = false;
  const lines = source.replace(/\r\n/g, "\n").split("\n");
  lines.forEach((line, i) => {
    if (line === "---" && (i === 0 || front)) {
      front = i === 0;
      return;
    }
    if (/^\s*```/.test(line)) fence = !fence;
    const skip = front || fence || /^\s*(```|\||#|:::|import |<!--|$)/.test(line) || /^\s*<\/?[A-Z]/.test(line);
    if (skip) {
      current = null;
      return;
    }
    const item = /^\s*(?:[-*]|\d+\.)\s+(.*)$/.exec(line);
    if (item || !current) {
      current = { line: i + 1, item: Boolean(item), text: item ? item[1] : line.replace(/^\s*>\s?/, "") };
      found.push(current);
    } else {
      current.text += `\n${line.replace(/^\s*>\s?/, "")}`;
    }
  });
  return found;
}

/** The findings of a page: [{ line, rule, text }]. */
export function check(source, lang) {
  const limits = LIMITS[lang];
  const findings = [];
  const add = (line, rule, text) => findings.push({ line, rule, text: text.length > 90 ? `${text.slice(0, 90)}…` : text });
  for (const block of blocks(source)) {
    const text = plain(block.text);
    const all = sentences(text);
    for (const s of all) {
      if (words(s) > limits.sentence) add(block.line, `sentence of ${words(s)} words (max ${limits.sentence})`, s);
    }
    const max = block.item ? limits.item : limits.paragraph;
    const kind = block.item ? "list item" : "paragraph";
    if (words(text) > max) add(block.line, `${kind} of ${words(text)} words (max ${max})`, text);
    else if (!block.item && all.length > limits.sentences) add(block.line, `paragraph of ${all.length} sentences (max ${limits.sentences})`, text);
    if (text.includes(";")) add(block.line, "semicolon", text.slice(Math.max(0, text.indexOf(";") - 40)));
    for (const [, inside] of text.matchAll(/\(([^()]*)\)/g)) {
      if (words(inside) > limits.brackets) add(block.line, `brackets of ${words(inside)} words (max ${limits.brackets})`, inside);
    }
    for (const [pattern, why] of AVOID[lang]) {
      for (const hit of block.text.matchAll(pattern)) add(block.line, why, hit[0].replace("](", ""));
    }
  }
  return findings;
}

const generated = (source) => /generated (by|from)|do not edit/i.test(source.slice(0, 1500)) && /docgen/.test(source.slice(0, 1500));

function pages(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) return e.name === "whats-new" ? [] : pages(full);
    return /\.mdx?$/.test(e.name) ? [full] : [];
  });
}

const langOf = (file) => (path.resolve(file).startsWith(path.join(DOCS, "de") + path.sep) ? "de" : "en");

function main(argv) {
  const strict = argv.includes("--strict");
  const named = argv.filter((a) => a !== "--strict");
  let total = 0;
  if (named.length > 0) {
    for (const file of named) {
      const findings = check(readFileSync(file, "utf8"), langOf(file));
      total += findings.length;
      for (const f of findings) console.log(`${file}:${f.line}: ${f.rule}: ${f.text}`);
      if (findings.length === 0) console.log(`${file}: nothing found`);
    }
  } else {
    const rows = pages(DOCS)
      .map((file) => ({ file, source: readFileSync(file, "utf8") }))
      .filter((p) => !generated(p.source))
      .map((p) => ({ page: path.relative(DOCS, p.file).split(path.sep).join("/"), n: check(p.source, langOf(p.file)).length }))
      .sort((a, b) => b.n - a.n);
    for (const r of rows) console.log(`${String(r.n).padStart(4)}  ${r.page}`);
    total = rows.reduce((sum, r) => sum + r.n, 0);
    console.log(`${total} findings on ${rows.filter((r) => r.n > 0).length} of ${rows.length} pages`);
  }
  if (strict && total > 0) process.exitCode = 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main(process.argv.slice(2));
