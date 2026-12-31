// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Runs the browser tests (#628): every script in ui/scripts/ is listed below as a test, as a
// helper or as a tool, and every test runs on every pull request, except the ones in
// `quarantine.txt` (one line each: script, issue, reason; the list may only shrink). Each test
// gets a fresh `tools/devserver` (the tests change the song), or starts its own. `build.sh
// uitest` and `build.ps1 uitest` call this; CI splits the tests into shards (`--shard`).
//
//   node scripts/uitests.mjs                    # every test, one after the other
//   node scripts/uitests.mjs keyboard panels    # only these (with or without .mjs)
//   node scripts/uitests.mjs --shard 2/4        # the second of four shards (by time)
//   node scripts/uitests.mjs --jobs 2           # two at a time (each with its own devserver)
//   node scripts/uitests.mjs --quarantined      # only the quarantined ones (to see if they pass)
//   node scripts/uitests.mjs --retries 1        # a failed test runs once more; if it passes
//                                               # then, it counts as flaky (reported, not failed)
//   node scripts/uitests.mjs --strict           # a test that skips a part fails
//   node scripts/uitests.mjs --check [--base REF]  # the lists only: every script is listed,
//                                               # the quarantine didn't grow since REF
//
// Environment: CHROMIUM (the browser), DEVSERVER (default: target/debug/devserver; CI uses a
// release build, which keeps up with playback on a slow runner), TESTPLUGIN (for mixer.mjs
// and pluginoutputs.mjs),
// TAKTLOFT_SOUNDFONT and TAKTLOFT_KIT (default: apps/desktop/sounds/, when there), PORT (the
// first port, default 8340), UITEST_TIMING=lenient (CI: a test's wall-clock limit that measures
// the machine prints a skip line instead of failing, #651).

import { execFileSync, spawn } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "../..");
const here = import.meta.dirname;

// The tests: the devserver's arguments (`own`: the script starts its own devserver and takes a
// port) and about how many seconds a run takes on a CI runner (to balance the shards).
// Every devserver gets `--test-song`: "the demo song" is the small song the tests know (#849).
// `--demo` opens the demo song; tests without it open it themselves (`?demo`) or need none.
const TESTS = {
  "addtrack.mjs": { args: ["--demo"], seconds: 20 },
  "areas.mjs": { args: ["--demo"], seconds: 30 },
  "adrian.mjs": { args: ["--demo"], seconds: 10 },
  "audioexport.mjs": { args: ["--demo"], seconds: 10 },
  "audiooutput.mjs": { args: ["--demo", "--fake-audio"], seconds: 15 },
  "automation.mjs": { args: ["--demo"], seconds: 25 },
  "bussolo.mjs": { args: ["--demo"], seconds: 35 },
  "scoreautomation.mjs": { args: ["--demo"], seconds: 35 },
  "bend.mjs": { args: ["--demo"], seconds: 15 },
  "blankscore.mjs": { args: [], seconds: 30 },
  "changeinstrument.mjs": { args: ["--demo"], seconds: 20 },
  "checks.mjs": { args: [], seconds: 15 },
  "compact.mjs": { args: ["--demo"], seconds: 15 },
  "docking.mjs": { args: ["--demo"], seconds: 30 },
  "downloads.mjs": { args: ["--demo", "--fake-downloads"], seconds: 20 },
  "drumgrid-addlane.mjs": { args: ["--demo"], seconds: 10 },
  "drumgrid-groups.mjs": { args: ["--demo"], seconds: 15 },
  "drumgrid-modes.mjs": { args: ["--demo"], seconds: 20 },
  "drumgrid-moving.mjs": { args: ["--demo"], seconds: 20 },
  "drumgrid-selection.mjs": { args: ["--demo"], seconds: 15 },
  "drumgrid-song.mjs": { args: ["--demo"], seconds: 15 },
  "drumgrid-tracks.mjs": { args: ["--demo"], seconds: 15 },
  "drumgrid-triplets.mjs": { args: ["--demo"], seconds: 15 },
  "edges.mjs": { args: ["--demo", "--fake-updates", "--fake-audio"], seconds: 75 },
  "editing.mjs": { args: ["--demo"], seconds: 30 },
  "editpanel.mjs": { args: ["--demo"], seconds: 25 },
  "editshape.mjs": { args: ["--demo"], seconds: 30 },
  "editpanel-strip.mjs": { args: ["--demo"], seconds: 30 },
  "help.mjs": { args: ["--demo"], seconds: 10 },
  "imports.mjs": { args: ["--demo"], seconds: 15 },
  "inserts.mjs": { args: ["--demo"], seconds: 15 },
  "inspector.mjs": { args: ["--demo"], seconds: 30 },
  "instrument.mjs": { args: ["--demo", "--fake-audio"], seconds: 25 },
  "keyboard.mjs": { args: [], seconds: 25 },
  "landing.mjs": { own: true, seconds: 25 },
  "layout.mjs": { args: ["--demo"], seconds: 25 },
  "layouts.mjs": { args: ["--demo"], seconds: 25 },
  "messages.mjs": { args: ["--demo"], seconds: 40 },
  "mixer.mjs": { own: true, seconds: 30 },
  "mixerlook.mjs": { args: ["--demo"], seconds: 40 },
  "mixerplay.mjs": { args: ["--demo"], seconds: 20 },
  "nowebgl.mjs": { args: [], seconds: 5 },
  "notation.mjs": { args: ["--demo"], seconds: 20 },
  "overview.mjs": { args: ["--demo"], seconds: 25 },
  "overviewhead.mjs": { args: ["--demo"], seconds: 20 },
  "pageview.mjs": { args: [], seconds: 20 },
  "panels.mjs": { args: ["--demo"], seconds: 40 },
  "pedal.mjs": { args: ["--demo"], seconds: 20 },
  "ringbreak.mjs": { args: ["--demo"], seconds: 20 },
  "practice.mjs": { args: ["--demo", "--fake-audio"], seconds: 30 },
  "playback.mjs": { args: ["--demo"], seconds: 20 },
  "pluginoutputs.mjs": { own: true, seconds: 40 },
  "pluginwindows.mjs": { args: ["--demo"], seconds: 10 },
  "printexport.mjs": { args: ["--demo"], seconds: 15 },
  "scroll.mjs": { args: ["--demo"], seconds: 25 },
  "search.mjs": { args: ["--demo"], seconds: 15 },
  "trackswitchplay.mjs": { args: ["--demo"], seconds: 30 },
  "selection-edges.mjs": { args: ["--demo"], seconds: 15 },
  "selection.mjs": { args: ["--demo"], seconds: 30 },
  "session.mjs": { own: true, seconds: 60 },
  "settings.mjs": { args: ["--demo"], seconds: 25 },
  "songtime.mjs": { args: ["--demo"], seconds: 15 },
  "sound.mjs": { args: ["--demo"], seconds: 20 },
  "statusbar.mjs": { args: ["--demo"], seconds: 15 },
  "stylepresets.mjs": { args: ["--demo"], seconds: 15 },
  "stylesheet.mjs": { args: ["--demo"], seconds: 25 },
  "tabs.mjs": { own: true, seconds: 25 },
  "clefs.mjs": { args: ["--demo"], seconds: 12 },
  "graces.mjs": { args: ["--demo"], seconds: 15 },
  "guitarmarks.mjs": { args: ["--demo"], seconds: 15 },
  "time.mjs": { args: ["--demo"], seconds: 15 },
  "trackmenu.mjs": { args: ["--demo"], seconds: 25 },
  "tuner.mjs": { args: ["--demo", "--fake-audio"], seconds: 60 },
  "transport.mjs": { args: ["--demo"], seconds: 20 },
  "tuning.mjs": { args: ["--demo"], seconds: 25 },
  "uisize.mjs": { args: ["--demo"], seconds: 30 },
  "views.mjs": { own: true, seconds: 30 },
  "voices.mjs": { args: ["--demo"], seconds: 10 },
  "updates.mjs": { args: ["--demo", "--fake-updates"], seconds: 15 },
};

// The scripts that aren't tests, and why.
const NOT_TESTS = {
  "browser.mjs": "helper: starts Chromium for the tests",
  "drumgrid-common.mjs": "helper of the drumgrid-*.mjs tests",
  "uitests.mjs": "this runner",
  "importrules.mjs": "the import rules, checked by `npm run build`",
  "import-layers.mjs": "helper of importrules.mjs",
  "typecheck.mjs": "the type check and linter with their baseline, run by `npm run build`",
  "measure.mjs": "tool: measures key-to-frame times (benchmark, no pass or fail)",
  "frames.mjs": "tool: measures frame times while scrolling (benchmark)",
  "screenshots.mjs": "tool: screenshots of the demo song for the handbook",
  "logo.mjs": "tool: renders the logo",
};

const QUARANTINE_FILE = "ui/scripts/quarantine.txt";

// The platform of this machine, as quarantine lines name it.
const PLATFORM = { win32: "windows", darwin: "macos" }[process.platform] ?? process.platform;

/** The quarantine lines: `script.mjs #123 reason`, or `script.mjs #123 [windows] reason` for a
 * test that fails on one platform only; # starts a comment. Returns { key, name, issue, platform, why }. */
function parseQuarantine(text) {
  const list = [];
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (line === "" || line.startsWith("#")) continue;
    const [name, issue = "", ...rest] = line.split(/\s+/);
    const platform = /^\[(\w+)\]$/.exec(rest[0] ?? "")?.[1] ?? null;
    const why = (platform ? rest.slice(1) : rest).join(" ");
    list.push({ key: `${name} ${platform ?? "all"}`, name, issue, platform, why });
  }
  return list;
}

/** What is wrong with the lists (empty: nothing). */
function checkLists(quarantine, base) {
  const problems = [];
  const scripts = readdirSync(here).filter((f) => f.endsWith(".mjs"));
  for (const f of scripts) {
    if (!(f in TESTS) && !(f in NOT_TESTS)) {
      problems.push(`${f} is neither a test nor a helper or tool: add it to TESTS (it runs in CI) or NOT_TESTS (with why) in uitests.mjs`);
    }
  }
  for (const f of [...Object.keys(TESTS), ...Object.keys(NOT_TESTS)]) {
    if (!scripts.includes(f)) problems.push(`${f} is listed in uitests.mjs but isn't in ui/scripts/`);
  }
  for (const q of quarantine) {
    if (!(q.name in TESTS)) problems.push(`${QUARANTINE_FILE}: ${q.name} is not a test`);
    if (!/^#\d+$/.test(q.issue) || q.why === "") {
      problems.push(`${QUARANTINE_FILE}: ${q.name} needs an issue and a reason (\`${q.name} #123 why\`)`);
    }
    if (q.platform && !["linux", "windows", "macos"].includes(q.platform)) {
      problems.push(`${QUARANTINE_FILE}: ${q.name}: [${q.platform}] is not a platform (linux, windows, macos)`);
    }
  }
  if (base) {
    let old = "";
    try {
      old = execFileSync("git", ["show", `${base}:${QUARANTINE_FILE}`], { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
    } catch {
      old = null; // no list there yet: nothing to compare with
    }
    if (old !== null) {
      const before = new Set(parseQuarantine(old).map((q) => q.key));
      for (const q of quarantine) {
        if (!before.has(q.key)) {
          problems.push(`${QUARANTINE_FILE}: ${q.name}${q.platform ? ` [${q.platform}]` : ""} is new since ${base}; the quarantine may only shrink (fix the test, or ask the owner)`);
        }
      }
    }
  }
  return problems;
}

/** Splits the tests into `count` shards of about the same time; returns shard `index` (1-based). */
function shard(tests, index, count) {
  const bins = Array.from({ length: count }, () => ({ seconds: 0, tests: [] }));
  const byTime = [...tests].sort((a, b) => TESTS[b].seconds - TESTS[a].seconds || a.localeCompare(b));
  for (const t of byTime) {
    const bin = bins.reduce((min, b) => (b.seconds < min.seconds ? b : min));
    bin.seconds += TESTS[t].seconds;
    bin.tests.push(t);
  }
  return bins[index - 1].tests.sort();
}

function devserverPath() {
  if (process.env.DEVSERVER) return process.env.DEVSERVER;
  const exe = process.platform === "win32" ? "devserver.exe" : "devserver";
  return join(root, "target", "debug", exe);
}

function sounds() {
  const sf = process.env.TAKTLOFT_SOUNDFONT ?? join(root, "apps/desktop/sounds/MuseScore_General.sf3");
  const kit = process.env.TAKTLOFT_KIT ?? join(root, "apps/desktop/sounds/Taktloft_Rock_Kit.zip");
  return [...(existsSync(sf) ? ["--soundfont", sf] : []), ...(existsSync(kit) ? ["--kit", kit] : [])];
}

async function up(url, timeout) {
  const end = Date.now() + timeout;
  while (Date.now() < end) {
    try {
      if ((await fetch(url)).ok) return true;
    } catch {
      // not yet
    }
    await new Promise((r) => setTimeout(r, 250));
  }
  return false;
}

/** Runs one test on `port`; resolves to { name, status: "ok" | "skipped" | "failed", seconds, output }. */
async function runOne(name, port, timeoutSeconds) {
  const started = Date.now();
  const spec = TESTS[name];
  let server = null;
  const output = [];
  const add = (chunk) => output.push(chunk.toString());
  const url = `http://127.0.0.1:${port}/`;
  try {
    if (!spec.own) {
      server = spawn(devserverPath(), ["--port", String(port), "--ui", join(root, "ui/dist"), "--test-song", ...sounds(), ...spec.args], {
        cwd: root,
        stdio: ["ignore", "pipe", "pipe"],
      });
      server.stdout.on("data", add);
      server.stderr.on("data", add);
      if (!(await up(url, 60000))) {
        output.push(`devserver did not start on port ${port}\n`);
        return { name, status: "failed", seconds: (Date.now() - started) / 1000, output: output.join("") };
      }
    }
    const code = await new Promise((done) => {
      const child = spawn(process.execPath, [join(here, name), spec.own ? String(port) : url], {
        cwd: join(root, "ui"),
        stdio: ["ignore", "pipe", "pipe"],
      });
      child.stdout.on("data", add);
      child.stderr.on("data", add);
      const timer = setTimeout(() => {
        output.push(`\nuitests: ${name} took longer than ${timeoutSeconds} s: stopped\n`);
        child.kill("SIGKILL");
      }, timeoutSeconds * 1000);
      child.on("exit", (c, signal) => {
        clearTimeout(timer);
        done(c ?? (signal ? 1 : 0));
      });
    });
    const text = output.join("");
    const skipped = /^skip /m.test(text);
    return { name, status: code !== 0 ? "failed" : skipped ? "skipped" : "ok", seconds: (Date.now() - started) / 1000, output: text };
  } finally {
    if (server) {
      server.kill("SIGKILL");
      await new Promise((r) => (server.exitCode !== null ? r() : server.once("exit", r)));
    }
  }
}

// --- Main ---------------------------------------------------------------------------------

const argv = process.argv.slice(2);
const flag = (f) => argv.includes(f);
const value = (f) => (argv.includes(f) ? argv[argv.indexOf(f) + 1] : undefined);
const names = argv.filter((a, i) => !a.startsWith("--") && !["--shard", "--jobs", "--base", "--timeout", "--retries"].includes(argv[i - 1]));

const quarantine = parseQuarantine(existsSync(join(root, QUARANTINE_FILE)) ? readFileSync(join(root, QUARANTINE_FILE), "utf8") : "");
// The tests quarantined here: everywhere, or on this platform.
const quarantinedHere = new Set(quarantine.filter((q) => q.platform === null || q.platform === PLATFORM).map((q) => q.name));
const problems = checkLists(quarantine, value("--base"));
for (const p of problems) console.log(`uitests: ${p}`);
if (problems.length > 0) process.exit(1);
if (flag("--check")) {
  console.log(`uitests: ${Object.keys(TESTS).length} tests (${quarantinedHere.size} quarantined on ${PLATFORM}), ${Object.keys(NOT_TESTS).length} other scripts: the lists are complete`);
  process.exit(0);
}

let tests;
if (names.length > 0) {
  tests = names.map((n) => (n.endsWith(".mjs") ? n : `${n}.mjs`));
  const unknown = tests.filter((t) => !(t in TESTS));
  if (unknown.length > 0) {
    console.log(`uitests: not a test: ${unknown.join(", ")}`);
    process.exit(2);
  }
} else if (flag("--quarantined")) {
  tests = [...quarantinedHere];
} else {
  tests = Object.keys(TESTS).filter((t) => !quarantinedHere.has(t));
}
const shardArg = value("--shard");
if (shardArg) {
  const [i, n] = shardArg.split("/").map(Number);
  if (!(n >= 1 && i >= 1 && i <= n)) {
    console.log(`uitests: --shard wants I/N, e.g. 2/4 (got ${shardArg})`);
    process.exit(2);
  }
  tests = shard(tests, i, n);
}
const jobs = Math.max(1, Number(value("--jobs") ?? 1));
const timeout = Number(value("--timeout") ?? 300);
const retries = Math.max(0, Number(value("--retries") ?? 0));
const strict = flag("--strict");
if (!existsSync(devserverPath())) {
  console.log(`uitests: no devserver at ${devserverPath()}: cargo build -p devserver (or set DEVSERVER)`);
  process.exit(1);
}

console.log(`uitests: ${tests.length} tests${shardArg ? ` (shard ${shardArg})` : ""}: ${tests.join(" ")}`);
if (quarantinedHere.size > 0 && !flag("--quarantined") && names.length === 0) {
  console.log(`uitests: quarantined on ${PLATFORM} (${QUARANTINE_FILE}): ${[...quarantinedHere].join(" ")}`);
}
const firstPort = Number(process.env.PORT ?? 8340);
const queue = [...tests];
const results = [];
await Promise.all(
  Array.from({ length: Math.min(jobs, tests.length) }, async (_, worker) => {
    for (let name = queue.shift(); name; name = queue.shift()) {
      let result = await runOne(name, firstPort + worker, timeout);
      // A retry after a failure: passing then makes the test flaky. Its first output is kept
      // (and shown), so the failure is seen even when the retry passes.
      for (let attempt = 1; attempt <= retries && result.status === "failed"; attempt++) {
        const first = result;
        console.log(`retry   ${name} (failed after ${first.seconds.toFixed(0)} s; attempt ${attempt + 1})`);
        result = await runOne(name, firstPort + worker, timeout);
        if (result.status !== "failed") {
          result = { ...result, status: "flaky", output: `${first.output}\n-- passed on attempt ${attempt + 1}:\n${result.output}` };
          if (process.env.GITHUB_ACTIONS) console.log(`::warning title=Flaky browser test::${name} failed, then passed on attempt ${attempt + 1}`);
        }
      }
      results.push(result);
      // The header is what build.sh and build.ps1 look for to show a failing test's lines.
      const failed = result.status === "failed" || (strict && result.status === "skipped");
      if (failed || result.status === "flaky" || jobs === 1 || flag("--verbose")) {
        console.log(`-- browser test ${name}`);
        process.stdout.write(result.output.endsWith("\n") || result.output === "" ? result.output : `${result.output}\n`);
      }
      console.log(`${result.status.padEnd(7)} ${name} (${result.seconds.toFixed(0)} s)`);
    }
  }),
);

// The failing tests' output once more at the end, where build.sh and build.ps1 take their
// excerpt from (after this marker, without the passed checks).
const failures = results.filter((r) => r.status === "failed" || (strict && r.status === "skipped"));
if (failures.length > 0) {
  console.log("== failed browser tests");
  for (const r of failures) {
    console.log(`-- browser test ${r.name}`);
    process.stdout.write(r.output.endsWith("\n") || r.output === "" ? r.output : `${r.output}\n`);
  }
}
const failed = results.filter((r) => r.status === "failed").map((r) => r.name);
const skipped = results.filter((r) => r.status === "skipped").map((r) => r.name);
const flaky = results.filter((r) => r.status === "flaky").map((r) => r.name);
console.log(
  `uitests: ${results.length - failed.length - skipped.length - flaky.length} passed, ${flaky.length} flaky, ${skipped.length} skipped a part, ` +
    `${failed.length} failed${failed.length ? `: ${failed.join(" ")}` : ""}`,
);
if (flaky.length > 0) console.log(`uitests: flaky (failed, then passed): ${flaky.join(" ")}`);
if (skipped.length > 0) {
  console.log(`uitests: skipped a part (see their "skip" lines): ${skipped.join(" ")}${strict ? " (--strict: counts as failed)" : ""}`);
}
process.exit(failed.length > 0 || (strict && skipped.length > 0) ? 1 : 0);
