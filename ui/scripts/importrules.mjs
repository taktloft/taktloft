// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Checks the relative imports of ui/src against the folder structure of #377 (#378): no cycle
// between folders or between files, panels never import each other, and every layer imports
// only layers below it. Plain Node, no dependencies. `node scripts/importrules.mjs [src-dir]`.
// Run by `./build.sh check` and `.\build.ps1 check` (the `ui` step, after the type check).

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

import { LAYERS } from "./import-layers.mjs";


const srcDir = resolve(process.argv[2] ?? join(dirname(fileURLToPath(import.meta.url)), "..", "src"));
const rel = (file) => relative(srcDir, file).split(sep).join("/");

function sources(dir) {
  const found = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== "paraglide") found.push(...sources(path)); // generated, git-ignored
    } else if (/\.tsx?$/.test(entry.name) && !entry.name.endsWith(".d.ts")) found.push(path);
  }
  return found;
}

const files = new Set(sources(srcDir).map(rel));
const IMPORT = /(?:^|\n)[ \t]*(?:import|export)\b[^;"']*?\bfrom\s*["'](\.[^"']*)["']|(?:^|\n)[ \t]*import\s*["'](\.[^"']*)["']|\bimport\(\s*["'](\.[^"']*)["']\s*\)/g;

/** The files each file imports (relative specifiers that name a .ts or .tsx file). */
const imports = new Map();
for (const file of files) {
  const text = readFileSync(join(srcDir, file), "utf8");
  const targets = new Set();
  for (const match of text.matchAll(IMPORT)) {
    const spec = match[1] ?? match[2] ?? match[3];
    const base = join(dirname(file), spec).split(sep).join("/");
    const target = [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`].find((c) => files.has(c));
    if (target && target !== file) targets.add(target);
  }
  imports.set(file, [...targets].sort());
}

function layerOf(file) {
  for (const layer of LAYERS) if (layer.paths.some((p) => (p.endsWith("/") ? file.startsWith(p) : file === p))) return layer;
  return file.includes("/") ? undefined : LAYERS.find((l) => l.flat);
}
const folderOf = (file) => (file.includes("/") ? file.slice(0, file.indexOf("/")) : file); // a flat file is its own node

const problems = [];

for (const file of files) {
  if (!layerOf(file)) problems.push(`${file}: in a folder that no layer names; add it to LAYERS in ui/scripts/importrules.mjs`);
}

for (const [file, targets] of imports) {
  const from = layerOf(file);
  if (!from) continue;
  for (const target of targets) {
    const to = layerOf(target);
    if (!to) continue;
    if (to === from) {
      if (from.isolated && folderOf(file) !== folderOf(target)) {
        problems.push(`${file} imports ${target}: panels must not import each other (shared parts belong in widgets/ or app/)`);
      }
    } else if (!from.below.includes(to.name)) {
      problems.push(`${file} imports ${target}: ${from.name} must not import ${to.name} (it may import ${from.below.join(", ") || "nothing"})`);
    }
  }
}

/** Strongly connected groups of more than one node (Tarjan). */
function cycles(edges) {
  const index = new Map();
  const low = new Map();
  const onStack = new Set();
  const stack = [];
  const groups = [];
  let counter = 0;
  const visit = (node) => {
    index.set(node, counter);
    low.set(node, counter++);
    stack.push(node);
    onStack.add(node);
    for (const next of edges.get(node) ?? []) {
      if (!index.has(next)) {
        visit(next);
        low.set(node, Math.min(low.get(node), low.get(next)));
      } else if (onStack.has(next)) low.set(node, Math.min(low.get(node), index.get(next)));
    }
    if (low.get(node) === index.get(node)) {
      const group = [];
      let top;
      do {
        top = stack.pop();
        onStack.delete(top);
        group.push(top);
      } while (top !== node);
      if (group.length > 1) groups.push(group.sort());
    }
  };
  for (const node of [...edges.keys()].sort()) if (!index.has(node)) visit(node);
  return groups;
}

const fileEdges = new Map([...imports].map(([file, targets]) => [file, targets]));
for (const group of cycles(fileEdges)) problems.push(`import cycle between files: ${group.join(" ⇄ ")}`);

const folderEdges = new Map();
for (const [file, targets] of imports) {
  const set = folderEdges.get(folderOf(file)) ?? new Set();
  for (const target of targets) if (folderOf(target) !== folderOf(file)) set.add(folderOf(target));
  folderEdges.set(folderOf(file), set);
}
for (const group of cycles(new Map([...folderEdges].map(([k, v]) => [k, [...v]])))) {
  problems.push(`import cycle between folders: ${group.join(" ⇄ ")}`);
}

if (problems.length > 0) {
  console.error(`importrules: ${problems.length} problem${problems.length === 1 ? "" : "s"} in the UI imports (the structure: ui/README.md, ui/scripts/import-layers.mjs)`);
  for (const problem of problems) console.error(`  ${problem}`);
  process.exit(1);
}
console.log(`importrules: ${files.size} files, ${[...imports.values()].reduce((n, t) => n + t.length, 0)} imports, all in order`);
