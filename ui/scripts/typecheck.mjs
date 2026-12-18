// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The type check and the linter of ui/ (#633), with a baseline that only shrinks: `tsc` with
// `noUncheckedIndexedAccess` and oxlint's type-aware rules (.oxlintrc.json: promises that are
// never awaited or handled). Their errors are counted per file and code; lint-baseline.json
// holds the counts of the code that was there before the rules, and a count may never grow.
// When one shrinks, the check asks to lower it: `node scripts/typecheck.mjs --update-baseline`
// does that, and never raises a count or adds a file. Fix new code instead of adding to it.
// Run by `npm run build` and `npm run check` (the `ui` step of build.sh and build.ps1).

import { spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ui = join(dirname(fileURLToPath(import.meta.url)), "..");
const baselineFile = join(ui, "lint-baseline.json");
const update = process.argv.includes("--update-baseline");

function run(bin, args) {
  // The packages' own entry points, through node: no shell, the same on Windows.
  const result = spawnSync(process.execPath, [join(ui, "node_modules", bin), ...args], {
    cwd: ui,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  return result;
}

/** Each problem: { file, code, text }. */
const problems = [];

// tsc: `file(line,col): error TS1234: message`, further lines of a message indented.
const tsc = run("typescript/bin/tsc", ["--noEmit", "--pretty", "false"]);
for (const line of (tsc.stdout + tsc.stderr).split(/\r?\n/)) {
  const m = /^(.+?)\((\d+),(\d+)\): error (TS\d+): (.*)$/.exec(line);
  if (m) problems.push({ file: m[1].replaceAll("\\", "/"), code: m[4], text: line });
  else if (line.trim() && !/^\s/.test(line)) problems.push({ file: "(tsc)", code: "tsc", text: line });
}
if (tsc.status !== 0 && problems.length === 0) problems.push({ file: "(tsc)", code: "tsc", text: `tsc failed (exit code ${tsc.status})` });

const ox = run("oxlint/bin/oxlint", ["--type-aware", "--format", "json", "src"]);
let report;
try {
  report = JSON.parse(ox.stdout);
} catch {
  console.error(ox.stdout + ox.stderr);
  console.error("oxlint: no JSON report");
  process.exit(1);
}
for (const d of report.diagnostics) {
  const rule = /\(([^)]+)\)$/.exec(d.code ?? "")?.[1] ?? d.code ?? "oxlint";
  const at = d.labels?.[0]?.span;
  problems.push({ file: d.filename.replaceAll("\\", "/"), code: rule, text: `${d.filename}${at ? `(${at.line},${at.column})` : ""}: ${d.code}: ${d.message}` });
}

const counts = {};
for (const p of problems) {
  counts[p.file] ??= {};
  counts[p.file][p.code] = (counts[p.file][p.code] ?? 0) + 1;
}

const baseline = JSON.parse(readFileSync(baselineFile, "utf8"));
const failed = [];
const lower = [];
for (const [file, codes] of Object.entries(counts)) {
  for (const [code, n] of Object.entries(codes)) {
    const allowed = baseline[file]?.[code] ?? 0;
    if (n > allowed) failed.push({ file, code, n, allowed });
  }
}
for (const [file, codes] of Object.entries(baseline)) {
  for (const [code, allowed] of Object.entries(codes)) {
    const n = counts[file]?.[code] ?? 0;
    if (n < allowed) lower.push({ file, code, n, allowed });
  }
}

if (failed.length > 0) {
  const shown = new Set(failed.map((f) => `${f.file}\0${f.code}`));
  for (const p of problems) if (shown.has(`${p.file}\0${p.code}`)) console.log(p.text);
  console.log("");
  for (const f of failed) {
    console.log(`${f.file}: ${f.n} × ${f.code}, the baseline allows ${f.allowed}`);
  }
  console.log("\nFix the new ones (the lines above show every one of that file and code; lint-baseline.json may only shrink, #633).");
}

if (lower.length > 0 && update) {
  for (const { file, code, n } of lower) {
    if (n === 0) delete baseline[file][code];
    else baseline[file][code] = n;
    if (Object.keys(baseline[file]).length === 0) delete baseline[file];
  }
  writeFileSync(baselineFile, JSON.stringify(baseline, null, 2) + "\n");
  console.log(`lint-baseline.json: lowered ${lower.length} count(s).`);
} else if (lower.length > 0) {
  for (const l of lower) console.log(`${l.file}: ${l.n} × ${l.code}, the baseline still allows ${l.allowed}`);
  console.log("\nFewer than the baseline allows: lower it with `node scripts/typecheck.mjs --update-baseline` (in ui/) and commit lint-baseline.json.");
}

process.exit(failed.length > 0 || (lower.length > 0 && !update) ? 1 : 0);
