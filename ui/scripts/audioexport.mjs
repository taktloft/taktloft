// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The audio export (#157) in a real browser, against `tools/devserver --demo` with the
// SoundFont: the dialog (button and Ctrl+Shift+E), its choices, an export of the selected
// bars as one FLAC file per track with the metronome (progress, then the files are
// downloaded), and Cancel while an export runs.
//
//   node scripts/audioexport.mjs [URL]

import { chromium } from "playwright-core";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8328/";
const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}

const errors = [];
// The checks read English labels, whatever the system's language (#413).
const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, acceptDownloads: true, locale: "en-US" });
const page = await context.newPage();
page.on("pageerror", (e) => errors.push(e.message));

const api = (path, method = "GET") =>
  page.evaluate(
    async ([path, method]) => {
      const r = await fetch(path, { method });
      return r.json();
    },
    [path, method],
  );
const waitFor = async (test, ms = 60000) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await test()) return true;
    await page.waitForTimeout(100);
  }
  return false;
};

const withDemo = new URL(url);
withDemo.searchParams.set("demo", "");
await page.goto(withDemo.href);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });

const dialog = page.locator("dialog.audio-export");
const button = page.locator("#export-audio");
check("the toolbar has Export audio", /Export/.test((await button.getAttribute("title")) ?? ""), await button.getAttribute("title"));

// ---- The dialog -----------------------------------------------------------------------------

await page.locator("#score").focus();
await page.keyboard.press("Control+Shift+E");
check("Ctrl+Shift+E opens it", await waitFor(() => dialog.isVisible(), 5000));
const formats = await dialog.locator("#audio-export-format option").allInnerTexts();
check("four formats", formats.join("|") === "WAV|FLAC|MP3|Ogg Vorbis", formats);
const qualities = () => dialog.locator("#audio-export-quality option").allInnerTexts();
check("WAV: three depths, 24-bit chosen", (await qualities()).length === 3 && (await dialog.locator("#audio-export-quality").evaluate((s) => s.value)) === "24");
await dialog.locator("#audio-export-format").selectOption("mp3");
check("MP3: bit rates", (await qualities()).every((q) => /kbit\/s/.test(q)), await qualities());
const range = (value) => dialog.locator(`input[name="audio-export-range"][value="${value}"]`);
check("the whole song is chosen", await range("song").isChecked());
check("nothing selected: no selection to export", await range("selection").isDisabled());
check("not looping: no loop", await range("loop").isDisabled());
await page.keyboard.press("Escape");
check("Esc closes it", await waitFor(async () => !(await dialog.isVisible()), 3000));

// ---- Selected bars, one FLAC per track, with the metronome --------------------------------

const tracks = (await api("api/mixer")).tracks.length;
await page.evaluate(() => window.taktloft.view.selectBars(1, 2));
await button.click();
await dialog.waitFor({ state: "visible", timeout: 5000 });
check("the selection can be exported", !(await range("selection").isDisabled()));
check("it names the bars", /2–3/.test(await range("selection").locator("..").innerText()));
await range("selection").check();
await dialog.locator("#audio-export-format").selectOption("flac");
await dialog.locator("#audio-export-quality").selectOption("16");
await dialog.locator("#audio-export-per-track").check();
await dialog.locator("#audio-export-metronome").check();

const downloads = [];
page.on("download", (d) => downloads.push(d));
await dialog.locator("#audio-export-start").click();
await waitFor(async () => ["done", "failed"].includes((await api("api/export/status")).state));
const first = await api("api/export/status");
if (first.state === "failed" && /SoundFont/.test(first.error)) {
  // CI has no sounds (build.sh passes the SoundFont when apps/desktop/sounds has it).
  console.log("skip the exports: the devserver has no SoundFont");
  check("the dialog says why", /SoundFont/.test(await dialog.locator("#audio-export-state").innerText()));
} else {
  check("the progress shows", await dialog.locator("#audio-export-progress").isVisible());
  check("it finishes", await waitFor(async () => /Done/.test(await dialog.locator("#audio-export-state").innerText())));
  const status = await api("api/export/status");
  check("one file per track and the metronome", status.state === "done" && status.files.length === tracks + 1, status);
  check(
    "named after the song",
    status.files?.every((f) => f.endsWith(".flac")) && status.files.some((f) => f.endsWith(" - Metronome.flac")),
    status.files,
  );
  check("the dialog lists them", (await dialog.locator(".audio-export-list li").count()) === tracks + 1);
  check("the browser downloads them", await waitFor(() => downloads.length === tracks + 1, 10000), downloads.length);
  if (downloads.length > 0) {
    const path = await downloads[0].path();
    const { readFileSync } = await import("node:fs");
    const bytes = readFileSync(path);
    check("a FLAC file", bytes.subarray(0, 4).toString("latin1") === "fLaC");
    check("with sound in it", bytes.length > 10_000, bytes.length);
  }
  await dialog.locator("#audio-export-cancel").click();
  check("Close ends the dialog", await waitFor(async () => !(await dialog.isVisible()), 3000));

  // ---- Cancel while it runs -----------------------------------------------------------------

  await page.evaluate(() => window.taktloft.view.clearSelection());
  await button.click();
  await dialog.waitFor({ state: "visible", timeout: 5000 });
  await dialog.locator("#audio-export-format").selectOption("wav");
  await dialog.locator("#audio-export-mix").check();
  await dialog.locator("#audio-export-start").click();
  await dialog.locator("#audio-export-progress").waitFor({ state: "visible", timeout: 5000 });
  await dialog.locator("#audio-export-cancel").click();
  check("Cancel stops it", await waitFor(async () => (await api("api/export/status")).state === "cancelled", 20000));
  check("and the dialog closes", await waitFor(async () => !(await dialog.isVisible()), 3000));
}

check("no page errors", errors.length === 0, errors);
await browser.close();
if (failed > 0) {
  console.log(`${failed} check(s) failed`);
  process.exit(1);
}
console.log("audio export: all checks passed");
