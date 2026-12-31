// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Performance CI (#174; the nightly run, #869): is this change slower than what it is based on? Builds
// `tools/perfbench` with the crates of the base and of the change, runs the two in turns on the
// same machine, compares, and fails when something got slower than FAIL allows.
//
//   node scripts/perf.mjs [--base REV] [--rounds N] [--soundfont FILE] [--summary FILE]
//   node scripts/perf.mjs --plan [--base REV]
//   node scripts/perf.mjs --rejudge results.json
//
// --base: compare with the merge base of REV and HEAD (default origin/main); the change is the
// checkout as it is, uncommitted edits included. --plan: only say whether the change touches
// anything measured (writes `measure=true|false` to $GITHUB_OUTPUT). --rejudge: the verdict
// for stored results. The summary goes to --summary (default $GITHUB_STEP_SUMMARY), everything
// measured to target/perf/results.json. Exit code 1 for a regression or a failed run.
//
// Why the same machine and in turns: runners differ by more than any limit worth having, and one
// runner changes its speed within minutes as its neighbours work. So nothing is compared with
// stored numbers of another run, and a slow phase hits both sides.
//
// How a slowdown is judged. Other work on the machine only ever adds time, so each run reports
// the best of its repetitions, and a measurement is compared in two ways: the best run of each
// side, and the median of the ratios of neighbouring runs. Only when BOTH are over a limit does
// the slowdown count: a lucky run of the base moves the first, a slow phase the second, hardly
// anything both. A slowdown over FAIL is measured again, and only fails when all rounds
// together still say so. The numbers behind the limits are at WARN and FAIL.
//
// Both sides run the change's perfbench, so they do the same work. If that doesn't build with
// the base's crates (the API changed), the base runs its own perfbench; if it has none, the
// change is measured alone and nothing is compared.

import { execFileSync, spawnSync } from "node:child_process";
import { appendFileSync, copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

// The limits come from comparing one program with itself (2026-12-23, a shared 4-core VM that was
// compiling at times, 30 runs per song, 6,000 random draws of rounds). Single runs differed by
// 20 to 50 %. After 12 rounds the two ways together were off by 3 to 12 % in 95 of 100 draws
// and never by more than 25 %; after 6 rounds up to 21 % for the short measurements of the
// benchmark song (it gets more rounds), 14 % for the monster. So 25 % measured twice is a real
// slowdown; 15 % is worth a look, not a red check.
export const WARN = 1.15;
export const FAIL = 1.25;
/** Smaller differences don't count, whatever the ratio: nobody can feel 0.05 ms. */
export const FLOOR_MS = 0.05;
/** Rounds (one run of each side) per song; as many again when something is over FAIL. */
const ROUNDS = { benchmark: 10, monster: 6 };
/** Repetitions inside a run: as many as fit the time. */
const REPEAT = { benchmark: 7, monster: 3 };

/** What is measured, and its budget in ms per song (docs/PLAN.md §16). */
export const METRICS = {
  import: { label: "Guitar Pro file → first page", budget: { benchmark: 500, monster: 1500 } },
  open: { label: "Taktloft file → first page", budget: { benchmark: 300, monster: 1000 } },
  layout: { label: "Full layout", budget: { benchmark: 500, monster: 3000 } },
  fret_p50: { label: "Keystroke, changing a fret: median" },
  fret_p99: { label: "Keystroke, changing a fret: 99 %", budget: { benchmark: 8, monster: 8 } },
  type_p50: { label: "Keystroke, typing at the end: median" },
  type_p99: { label: "Keystroke, typing at the end: 99 %", budget: { benchmark: 8, monster: 8 } },
  paste: { label: "Paste 32 bars × 7 tracks", budget: { benchmark: 50, monster: 50 } },
  save: { label: "Save (without the disk)", budget: { benchmark: 100, monster: 200 } },
  play: { label: "Play → first sound (without the device)", budget: { benchmark: 75, monster: 75 } },
};

const SONGS = Object.keys(REPEAT);

/** Whether a change to these files can change what is measured. */
export function measured(files) {
  return files.some(
    (f) =>
      /^(crates|tools\/perfbench)\/.+\.(rs|toml|c|cc|cpp|h|hpp|otf|ttf)$/.test(f) && !/\/tests?(\/|\.rs$)|_tests?\.rs$/.test(f)
      || ["Cargo.toml", "Cargo.lock", "scripts/perf.mjs"].includes(f),
  );
}

export function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/**
 * The verdict per measurement. `rounds[song]` lists the rounds, each `{ base, head }` with what
 * perfbench printed (`base` is null when there is nothing to compare with).
 */
export function judge(rounds) {
  const rows = [];
  for (const [song, list] of Object.entries(rounds)) {
    for (const metric of Object.keys(METRICS)) {
      const heads = list.map((r) => r.head.best[metric]);
      if (heads.some((v) => v === undefined)) continue;
      const budget = METRICS[metric].budget?.[song];
      const time = median(list.map((r) => r.head.ms[metric]));
      const row = { song, metric, head: time, budget, overBudget: budget !== undefined && time > budget };
      const bases = list.map((r) => r.base?.best[metric]);
      if (bases.some((v) => v === undefined)) {
        rows.push({ ...row, verdict: "new" });
        continue;
      }
      const best = Math.min(...heads) / Math.min(...bases);
      const typical = median(heads.map((h, i) => h / bases[i]));
      // The change both ways of comparing agree on: slower, faster, or none.
      const ratio = best > 1 && typical > 1 ? Math.min(best, typical) : best < 1 && typical < 1 ? Math.max(best, typical) : 1;
      const slower = Math.min(...heads) - Math.min(...bases);
      const counts = (limit) => ratio > limit && slower > FLOOR_MS;
      const verdict = counts(FAIL) ? "fail" : counts(WARN) ? "warn" : "ok";
      rows.push({ ...row, base: median(list.map((r) => r.base.ms[metric])), best, typical, ratio, verdict });
    }
  }
  return rows;
}

const percent = (ratio) => {
  const change = Math.round((ratio - 1) * 100);
  return `${change > 0 ? "+" : change < 0 ? "−" : ""}${Math.abs(change)} %`;
};
const time = (ms) => `${ms >= 100 ? ms.toFixed(0) : ms >= 10 ? ms.toFixed(1) : ms.toFixed(2)} ms`;

/** The Markdown of the job summary. */
export function report({ rounds, base, head, note }) {
  const rows = judge(rounds);
  const failed = rows.filter((r) => r.verdict === "fail");
  const warned = rows.filter((r) => r.verdict === "warn");
  const lines = ["### Performance (#174)", ""];
  if (note) lines.push(note, "");
  if (failed.length) lines.push(`**Slower than the base by more than ${limitText(FAIL)}: ${names(failed)}.**`, "");
  if (warned.length) lines.push(`Slower than the base by more than ${limitText(WARN)} (a warning): ${names(warned)}.`, "");
  if (!failed.length && !warned.length && rows.some((r) => r.verdict === "ok")) lines.push("Nothing got slower.", "");
  for (const [song, list] of Object.entries(rounds)) {
    const { tracks, bars, notes } = list[0].head;
    lines.push(
      `**${song}** (generated: ${tracks} tracks, ${bars} bars, ${notes.toLocaleString("en")} notes; ${list.length} rounds)`,
      "",
      "| | Base | This change | Change | Best / typical | Budget (§16) |",
      "|---|---:|---:|---:|---:|---:|",
    );
    for (const r of rows.filter((x) => x.song === song)) {
      const mark = { fail: " **slower**", warn: " slower?" }[r.verdict] ?? "";
      const compared = r.verdict === "new" ? ["–", "–", "–"] : [time(r.base), percent(r.ratio) + mark, `${percent(r.best)} / ${percent(r.typical)}`];
      const budget = r.budget === undefined ? "–" : `${r.budget} ms${r.overBudget ? " (over)" : ""}`;
      lines.push(`| ${METRICS[r.metric].label} | ${compared[0]} | ${time(r.head)} | ${compared[1]} | ${compared[2]} | ${budget} |`);
    }
    lines.push("");
  }
  lines.push(
    `Base \`${(base ?? "none").slice(0, 7)}\`, change \`${head.slice(0, 7)}\`, on the same machine in turns. Times are medians; "Change" is what the best`
      + " runs and the typical neighbouring runs agree on. The budgets are for a mid-range laptop and don't fail this job."
      + " Not measured: sending an answer to the window and drawing it, the audio device and its latency, writing to the disk.",
    "",
  );
  return { markdown: lines.join("\n"), failed, warned };
}

const limitText = (ratio) => `${Math.round((ratio - 1) * 100)} %`;
const names = (rows) => rows.map((r) => `${METRICS[r.metric].label} (${r.song}, ${percent(r.ratio)})`).join("; ");

function main() {
  const args = process.argv.slice(2);
  const option = (name, fallback) => (args.includes(name) ? args[args.indexOf(name) + 1] : fallback);
  const git = (...a) => execFileSync("git", a, { encoding: "utf8" }).trim();
  const summary = option("--summary", process.env.GITHUB_STEP_SUMMARY);

  const conclude = (results) => {
    const { markdown, failed, warned } = report(results);
    console.log(markdown);
    if (summary) appendFileSync(summary, markdown);
    if (process.env.GITHUB_ACTIONS) {
      if (warned.length) console.log(`::warning title=Performance::Slower than the base: ${names(warned)}`);
      if (failed.length) console.log(`::error title=Performance::Slower than the base: ${names(failed)}`);
    }
    process.exitCode = failed.length ? 1 : 0;
  };
  if (args.includes("--rejudge")) return conclude(JSON.parse(readFileSync(option("--rejudge"), "utf8")));

  process.chdir(git("rev-parse", "--show-toplevel"));
  const base = git("merge-base", option("--base", "origin/main"), "HEAD");
  const files = git("diff", "--name-only", base).split("\n");
  const untracked = git("ls-files", "--others", "--exclude-standard").split("\n");
  const measure = measured([...files, ...untracked]);
  if (args.includes("--plan")) {
    console.log(measure ? "The change touches measured code." : "The change touches nothing that is measured.");
    if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `measure=${measure}\n`);
    return;
  }

  const dir = resolve("target/perf");
  mkdirSync(dir, { recursive: true });
  // A target directory for each side: Cargo takes a crate at the same place in two checkouts
  // for the same crate, and would link one side's into the other. The base's starts as a copy,
  // for the compiled third-party crates; our own crates are always built again there, because
  // its sources are checked out after that and so are newer.
  const targets = { head: join(dir, "build"), base: join(dir, "base-build") };
  const build = (cwd, name) => {
    console.log(`Building perfbench (${name})`);
    const target = targets[name];
    const done = spawnSync("cargo", ["build", "--release", "-p", "perfbench"], {
      cwd,
      stdio: "inherit",
      env: { ...process.env, CARGO_TARGET_DIR: target },
    });
    if (done.status !== 0) return null;
    const exe = process.platform === "win32" ? ".exe" : "";
    copyFileSync(join(target, "release", `perfbench${exe}`), join(dir, name + exe));
    return join(dir, name + exe);
  };
  const headProgram = build(".", "head");
  if (!headProgram) throw new Error("perfbench doesn't build");

  if (!existsSync(targets.base)) cpSync(targets.head, targets.base, { recursive: true, preserveTimestamps: true });
  const source = join(dir, "base-source");
  const removeSource = () => {
    spawnSync("git", ["worktree", "remove", "--force", source], { stdio: "ignore" });
    rmSync(source, { recursive: true, force: true });
    git("worktree", "prune");
  };
  removeSource();
  git("worktree", "add", "--detach", source, base);
  let note = "";
  let baseProgram;
  try {
    const bench = join(source, "tools/perfbench");
    rmSync(bench, { recursive: true, force: true });
    cpSync("tools/perfbench", bench, { recursive: true });
    baseProgram = build(source, "base");
    if (!baseProgram) {
      rmSync(bench, { recursive: true, force: true });
      spawnSync("git", ["checkout", "--", "tools/perfbench"], { cwd: source, stdio: "ignore" });
      baseProgram = existsSync(bench) ? build(source, "base") : null;
      note = baseProgram
        ? "This change's `perfbench` doesn't build with the base's crates, so the base ran its own."
        : "**Nothing to compare with:** `perfbench` doesn't build with the base's crates. The times are this change's alone.";
      console.log(process.env.GITHUB_ACTIONS ? `::warning title=Performance::${note}` : note);
    }
  } finally {
    removeSource();
  }

  const soundfont = option("--soundfont", "apps/desktop/sounds/MuseScore_General.sf3");
  if (!existsSync(soundfont)) console.log(`No SoundFont at ${soundfont}: "play" isn't measured.`);
  const run = (program, song) => {
    const a = ["--song", song, "--repeat", String(REPEAT[song])];
    if (existsSync(soundfont)) a.push("--soundfont", soundfont);
    return JSON.parse(execFileSync(program, a, { encoding: "utf8" }));
  };
  const rounds = Object.fromEntries(SONGS.map((song) => [song, []]));
  const wanted = option("--rounds");
  const measureSongs = (songs) => {
    const counts = Object.fromEntries(songs.map((song) => [song, Number(wanted ?? ROUNDS[song])]));
    const most = Math.max(...Object.values(counts));
    for (let i = 0; i < most; i++) {
      for (const song of songs.filter((s) => i < counts[s])) {
        // The side that goes first changes, so that neither always has the warmer machine.
        const baseFirst = i % 2 === 0;
        let baseRun = baseProgram && baseFirst ? run(baseProgram, song) : null;
        const headRun = run(headProgram, song);
        if (baseProgram && !baseFirst) baseRun = run(baseProgram, song);
        if (baseRun && baseRun.notes !== headRun.notes) throw new Error("the two sides measured different songs");
        rounds[song].push({ base: baseRun, head: headRun });
      }
      console.log(`round ${i + 1} of ${most} (${songs.join(", ")})`);
    }
  };
  measureSongs(SONGS);
  const suspects = [...new Set(judge(rounds).filter((r) => r.verdict === "fail").map((r) => r.song))];
  if (suspects.length) {
    console.log(`Slower: ${suspects.join(", ")}. Measuring again.`);
    measureSongs(suspects);
  }
  const results = { base: baseProgram ? base : null, head: git("rev-parse", "HEAD"), note, rounds };
  writeFileSync(join(dir, "results.json"), JSON.stringify(results, null, 1));
  conclude(results);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
