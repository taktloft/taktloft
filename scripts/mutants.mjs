// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Mutation testing of the changed code (#630): do the tests notice when the code a pull request
// touches is broken? cargo-mutants changes that code one mutant at a time (a function returns a
// default, `<` becomes `<=`, ...) and runs the tests of the GATED crates; a mutant the tests
// still pass is a survivor ("missed"). Only the code in the diff is mutated (`--in-diff`), so the time follows the
// size of the change, not of the workspace.
//
// The rule (CLAUDE.md): in the crates of GATED, every mutant of the changed code is caught. The
// diff's mutation score, caught / (caught + missed), is 100 %, so a pull request can't lower the
// score of the crates it touches. A survivor is fixed with a test, or, when no test can tell
// (an equivalent mutant: the change makes no observable difference), excluded in
// `.cargo/mutants.toml` with the reason next to it, and explained in the pull request. A mutant
// that makes the tests hang (timeout) counts as caught; one that doesn't build (unviable) doesn't
// count.
//
//   node scripts/mutants.mjs [--base REV] [--shard K/N] [--minutes N] [--plan] [--summary FILE]
//   node scripts/mutants.mjs --build-tests
//
// --base: compare with the merge base of REV and HEAD, working tree included (default
// origin/main). --plan: only print the gated packages the diff touches (and write
// `packages=...` to $GITHUB_OUTPUT), so CI skips the job's setup when there are none.
// --build-tests: only build the gated crates' tests (CI on main, for the build cache).
// --minutes: stop after that time (#869): the survivors found so far fail the run, the mutants
// it didn't get to are counted in the summary. Pull requests run so; the nightly run on main
// tests every mutant of what changed since the last one.
// --shard: only every N-th mutant, starting with the K-th (CI runs the shards in parallel).
// The mutants are made in the checkout itself: don't edit it while this runs (cargo-mutants
// puts each file back; if it was killed, `git diff` shows what is left). The job summary goes
// to --summary (default $GITHUB_STEP_SUMMARY), the full results to target/mutants.out/. Exit code 1 when a mutant survived or the run failed.
// Needs cargo-mutants (the version pinned in .github/workflows/ci.yml):
// `cargo install --locked cargo-mutants@<version>`.

import { execFileSync, spawn, spawnSync } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

// The crates whose tests have clear oracles (#630); add a crate here once its changed code is
// held to the rule. The directory under crates/ is the package's name.
export const GATED = ["model", "timing", "playback", "io-gp", "document"];

/** The gated packages a list of changed files touches: their Rust sources, tests excluded. */
export function gatedPackages(files) {
  const touched = new Set();
  for (const file of files) {
    const m = /^crates\/([^/]+)\/(.+\.rs)$/.exec(file);
    if (m && GATED.includes(m[1]) && !/^(tests|benches|examples)\//.test(m[2])) touched.add(m[1]);
  }
  return GATED.filter((p) => touched.has(p));
}

/** The lines of one of cargo-mutants' result lists (caught.txt, missed.txt, ...). */
export function readList(dir, name) {
  const file = join(dir, name);
  if (!existsSync(file)) return [];
  return readFileSync(file, "utf8").split("\n").map((l) => l.trim()).filter(Boolean);
}

/** How many mutants cargo-mutants chose (mutants.json); null when it didn't get that far. */
function countMutants(dir) {
  const file = join(dir, "mutants.json");
  return existsSync(file) ? JSON.parse(readFileSync(file, "utf8")).length : null;
}

/**
 * The Markdown for the job summary, and whether the gate passed. `stopped`: the time was up
 * before the last mutant, `total`: how many there were (null: unknown).
 */
export function report({ shard, packages, caught, missed, timeout, unviable, status, seconds, stopped = false, total = null }) {
  const killed = caught.length + timeout.length;
  const viable = killed + missed.length;
  const score = viable === 0 ? "n/a (no viable mutant)" : `${((100 * killed) / viable).toFixed(1)} %`;
  // cargo-mutants: 0 all caught, 2 survivors, 3 timeouts; anything else is a failed run
  // (4: the tests fail without a mutant; 1: bad arguments).
  // Stopped by us, the exit code says nothing.
  const runFailed = !stopped && ![0, 2, 3].includes(status);
  const lines = [
    `### Mutation testing of the changed code (#630)${shard ? `, shard ${shard}` : ""}`,
    "",
    `Crates: ${packages.map((p) => `\`${p}\``).join(", ")}. Mutation score of the diff: **${score}** ` +
      `(caught ${caught.length}, timeout ${timeout.length}, missed ${missed.length}, unviable ${unviable.length}; ${seconds} s).`,
    "",
  ];
  if (runFailed) {
    lines.push(`**The run failed** (cargo-mutants exit code ${status}); see the job's log.`, "");
  }
  if (stopped) {
    const tested = viable + unviable.length;
    const left = total === null ? "The rest" : `${total - tested} of ${total} mutants`;
    lines.push(`**Stopped: the time was up.** ${left} not tested here; the nightly run on \`main\` tests them all.`, "");
  }
  if (missed.length > 0) {
    lines.push(
      "**Survivors**: the tests still pass with these changes. Add a test that fails with each, or, if " +
        "the change makes no observable difference, exclude it in `.cargo/mutants.toml` with the reason " +
        "and explain it in the pull request (CLAUDE.md).",
      "",
      ...missed.map((m) => `- \`${m}\``),
      "",
    );
  } else if (stopped) {
    lines.push("No survivor so far.", "");
  } else if (!runFailed) {
    lines.push(viable === 0 ? "No mutant in the changed code." : "Every viable mutant was caught.", "");
  }
  return { ok: !runFailed && missed.length === 0, markdown: lines.join("\n") };
}

/** `K/N` counted from 1 (as uitests.mjs counts) to cargo-mutants' count from 0. */
export function zeroBased(shard) {
  const m = /^(\d+)\/(\d+)$/.exec(shard);
  if (!m || +m[1] < 1 || +m[1] > +m[2]) throw new Error(`--shard wants K/N with 1 <= K <= N, not ${shard}`);
  return `${+m[1] - 1}/${m[2]}`;
}

/**
 * Runs cargo-mutants, at most `minutes` long (0: no limit). Resolves to its exit code and
 * whether it was stopped. Ctrl+C's signal to the whole process group: `cargo` alone would leave
 * cargo-mutants running, and cargo-mutants puts the code back when it gets it.
 */
function runMutants(args, minutes) {
  return new Promise((done) => {
    const child = spawn("cargo", args, { stdio: "inherit", detached: minutes > 0 });
    let stopped = false;
    const timers = [];
    const signal = (name) => {
      try {
        process.kill(-child.pid, name);
      } catch {
        // already gone
      }
    };
    if (minutes > 0) {
      timers.push(setTimeout(() => {
        stopped = true;
        signal("SIGINT");
        timers.push(setTimeout(() => signal("SIGKILL"), 30_000));
      }, minutes * 60_000));
    }
    const finish = (status) => {
      timers.forEach(clearTimeout);
      done({ status, stopped });
    };
    child.on("error", () => finish(1));
    child.on("exit", (code) => finish(code ?? 1));
  });
}

function git(args) {
  return execFileSync("git", args, { encoding: "utf8", maxBuffer: 1 << 28 });
}

function parseArgs(argv) {
  const args = { base: "origin/main", shard: "", minutes: 0, plan: false, summary: process.env.GITHUB_STEP_SUMMARY };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--plan") args.plan = true;
    else if (a === "--build-tests") args.buildTests = true;
    else if (a === "--base") args.base = argv[++i];
    else if (a === "--shard") args.shard = argv[++i];
    else if (a === "--minutes") args.minutes = Number(argv[++i]);
    else if (a === "--summary") args.summary = argv[++i];
    else throw new Error(`unknown argument ${a}`);
  }
  if (!(args.minutes >= 0)) throw new Error("--minutes wants a number of minutes");
  return args;
}

async function main(argv) {
  const args = parseArgs(argv);
  if (args.buildTests) {
    // A push to main: only build what the mutants need, for the build cache.
    return spawnSync("cargo", ["test", "--no-run", ...GATED.flatMap((p) => ["--package", p])], { stdio: "inherit" }).status ?? 1;
  }
  // A base this clone doesn't have (the nightly's last tested commit, gone after a rebase).
  if (spawnSync("git", ["cat-file", "-e", `${args.base}^{commit}`]).status !== 0) args.base = "origin/main";
  const mergeBase = git(["merge-base", args.base, "HEAD"]).trim();
  const paths = GATED.map((p) => `crates/${p}/`);
  // Against the working tree, so uncommitted changes count when run locally.
  const files = git(["diff", "--name-only", "--no-renames", mergeBase, "--", ...paths]).split("\n").filter(Boolean);
  const packages = gatedPackages(files);
  if (args.plan) {
    console.log(packages.length ? `Gated crates changed: ${packages.join(" ")}` : "No gated crate's code changed.");
    if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `packages=${packages.join(" ")}\n`);
    return 0;
  }
  if (packages.length === 0) {
    console.log(`No code of ${GATED.join(", ")} changed since ${mergeBase.slice(0, 9)}: nothing to mutate.`);
    return 0;
  }

  mkdirSync("target", { recursive: true });
  const out = join("target", "mutants.out");
  // No results of an earlier run may count for this one.
  for (const dir of [out, `${out}.old`]) rmSync(dir, { recursive: true, force: true });
  const diffFile = join("target", "mutants.diff");
  writeFileSync(diffFile, git(["diff", "--no-renames", mergeBase, "--", ...packages.map((p) => `crates/${p}/`)]));
  const cargoArgs = [
    "mutants",
    "--in-diff", diffFile,
    ...packages.flatMap((p) => ["--package", p]),
    // Each mutant runs the tests of all gated crates (a helper of `timing` may be tested through
    // `model`), not the workspace's: the app crates are slow to build and test.
    ...GATED.flatMap((p) => ["--test-package", p]),
    // In the checkout, one mutant at a time: copies of the tree would each rebuild the
    // dependencies (cargo sees their build scripts as changed); here the build cache is warm and a
    // mutant takes seconds to build. cargo-mutants puts the code back after each mutant.
    "--in-place",
    ...(args.shard ? ["--shard", zeroBased(args.shard), "--sharding", "round-robin"] : []),
    // A mutant that makes the tests hang is stopped at five times the baseline test time, at
    // least this long (a loaded runner varies).
    "--minimum-test-timeout", "60",
    "--no-shuffle",
    "--output", "target",
  ];
  console.log(`cargo ${cargoArgs.join(" ")}`);
  const started = Date.now();
  const { status, stopped } = await runMutants(cargoArgs, args.minutes);
  const seconds = Math.round((Date.now() - started) / 1000);
  const result = report({
    shard: args.shard,
    packages,
    caught: readList(out, "caught.txt"),
    missed: readList(out, "missed.txt"),
    timeout: readList(out, "timeout.txt"),
    unviable: readList(out, "unviable.txt"),
    status,
    seconds,
    stopped,
    total: countMutants(out),
  });
  console.log(`\n${result.markdown}`);
  if (args.summary) appendFileSync(args.summary, `${result.markdown}\n`);
  return result.ok ? 0 : 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) process.exit(await main(process.argv.slice(2)));
