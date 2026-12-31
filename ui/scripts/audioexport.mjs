// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The audio export (#157) in a real browser, against `tools/devserver --demo` with the
// SoundFont: the window "Print and export" at Audio (button and Ctrl+Shift+E), its choices, an export of the selected
// bars as one FLAC file per track with the metronome (progress, then the files are
// downloaded), and Cancel while an export runs.
//
//   node scripts/audioexport.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8328/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}

const errors = [];
const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, acceptDownloads: true });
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

const dialog = page.locator("dialog.export-window");
const button = page.locator("#print-export");
check("the toolbar has Print and export", /PDF, MusicXML, Guitar Pro, MIDI or audio/.test((await button.getAttribute("title")) ?? ""), await button.getAttribute("title"));

// ---- The dialog -----------------------------------------------------------------------------

await page.locator("#score").focus();
await page.keyboard.press("Control+Shift+E");
check("Ctrl+Shift+E opens it", await waitFor(() => dialog.isVisible(), 5000));
const formats = await dialog.locator("#export-audio-type option").allInnerTexts();
check("four formats", formats.join("|") === "WAV|FLAC|MP3|Ogg Vorbis", formats);
const qualities = () => dialog.locator("#export-audio-quality option").allInnerTexts();
check("WAV: three depths, 24-bit chosen", (await qualities()).length === 3 && (await dialog.locator("#export-audio-quality").evaluate((s) => s.value)) === "24");
await dialog.locator("#export-audio-type").selectOption("mp3");
check("MP3: bit rates", (await qualities()).every((q) => /kbit\/s/.test(q)), await qualities());
const range = (value) => dialog.locator(`input[name="export-audio-range"][value="${value}"]`);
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
await dialog.locator("#export-audio-type").selectOption("flac");
await dialog.locator("#export-audio-quality").selectOption("16");
await dialog.locator('input[name="export-audio-files"][value="tracks"]').check();
await dialog.locator("#export-audio-metronome").check();

const downloads = [];
page.on("download", (d) => downloads.push(d));
const action = async () => (await dialog.locator("#export-start").allInnerTexts()).join();
const state = async () => (await api("api/export/status")).state;
await dialog.locator("#export-start").click();
// The server keeps the files of an earlier run: they may be replaced.
await waitFor(async () => (await action()) === "Replace" || ["done", "failed"].includes(await state()));
if ((await action()) === "Replace") {
  await dialog.locator("#export-start").click();
  await waitFor(async () => (await action()) !== "Replace");
}
await waitFor(async () => ["done", "failed"].includes(await state()));
const first = await api("api/export/status");
if (first.state === "failed" && /SoundFont/.test(first.error)) {
  // CI has no sounds (build.sh passes the SoundFont when apps/desktop/sounds has it).
  console.log("skip the exports: the devserver has no SoundFont");
  // The dialog polls the status on its own clock: wait for it to show the error.
  check(
    "the dialog says why",
    await waitFor(async () => /SoundFont/.test(await dialog.locator("#export-state").innerText()), 10000),
  );
} else {
  check("it finishes", await waitFor(async () => /Done/.test(await dialog.locator("#export-state").innerText())));
  const status = await api("api/export/status");
  check("one file per track and the metronome", status.state === "done" && status.files.length === tracks + 1, status);
  check(
    "named after the song",
    status.files?.every((f) => f.endsWith(".flac")) && status.files.some((f) => f.endsWith(" - Metronome.flac")),
    status.files,
  );
  check("the dialog lists them", (await dialog.locator(".export-state li").count()) === tracks + 1);
  check("the browser downloads them", await waitFor(() => downloads.length === tracks + 1, 10000), downloads.length);
  if (downloads.length > 0) {
    const path = await downloads[0].path();
    const { readFileSync } = await import("node:fs");
    const bytes = readFileSync(path);
    check("a FLAC file", bytes.subarray(0, 4).toString("latin1") === "fLaC");
    check("with sound in it", bytes.length > 10_000, bytes.length);
  }
  // The same files again (#883): it names them, and Cancel goes back to the options.
  await dialog.locator("#export-cancel").click();
  await button.click();
  await dialog.locator("#export-start").click();
  check("asks before it replaces the tracks' files", await waitFor(async () => (await action()) === "Replace"), await action());
  check("and names every one", (await dialog.locator(".export-state li").count()) === tracks + 1);
  await dialog.locator("#export-cancel").click();
  check("Cancel goes back to the options", await waitFor(() => dialog.locator("#export-audio-type").isVisible(), 3000));
  await dialog.locator("#export-cancel").click();
  check("Close ends the dialog", await waitFor(async () => !(await dialog.isVisible()), 3000));

  // ---- Cancel while it runs -----------------------------------------------------------------

  await page.evaluate(() => window.taktloft.view.clearSelection());
  await button.click();
  await dialog.waitFor({ state: "visible", timeout: 5000 });
  await dialog.locator("#export-audio-type").selectOption("wav");
  await dialog.locator('input[name="export-audio-files"][value="mix"]').check();
  await dialog.locator("#export-start").click();
  await dialog.locator("#export-progress").waitFor({ state: "visible", timeout: 5000 });
  await dialog.locator("#export-cancel").click();
  check("Cancel stops it", await waitFor(async () => (await api("api/export/status")).state === "cancelled", 20000));
  check("and the options are back", await waitFor(() => dialog.locator("#export-audio-type").isVisible(), 3000));
  await page.keyboard.press("Escape");
}

// ---- The song changed before the export could begin (#858) -----------------------------------

const answer = (body) => (route) => route.fulfill({ json: body });
let started = 0;
await page.route(/api\/export\?/, (route) => {
  started++;
  return answer({})(route);
});
await page.route(/api\/export\/status/, answer({ state: "songChanged" }));
if (await dialog.isVisible()) await dialog.locator("#export-cancel").click();
await waitFor(async () => !(await dialog.isVisible()), 3000);
await button.click();
await dialog.locator("#export-start").click();
const says = async () => (await dialog.locator("#export-state").allInnerTexts()).join();
check("it says that the song changed", await waitFor(async () => /failed: the song changed/.test(await says()), 5000), await says());
check("the export was asked for once", started === 1, started);
check("and offers the way back", await dialog.locator("#export-back").isVisible());

// ---- Files that exist (#883) ------------------------------------------------------------------

await page.unroute(/api\/export\/status/);
await page.route(/api\/export\/status/, answer({ state: "exist", files: ["/music/Song - 01 Lead.wav", "/music/Song - 02 Bass.wav"] }));
const asked = [];
page.on("request", (request) => {
  if (/api\/export\?/.test(request.url())) asked.push(new URL(request.url()).searchParams.get("replace"));
});
await dialog.locator("#export-back").click();
await dialog.locator("#export-start").click();
check("it asks before it replaces files", await waitFor(async () => (await action()) === "Replace", 5000), await action());
const listed = await dialog.locator(".export-state li").allInnerTexts();
check("and names them", listed.join() === "Song - 01 Lead.wav,Song - 02 Bass.wav", listed);
await page.unroute(/api\/export\/status/);
await page.route(/api\/export\/status/, answer({ state: "done", files: [] }));
await dialog.locator("#export-start").click();
check("Replace sends the same request with the answer", await waitFor(() => asked.join() === "0,1", 5000), asked);

check("no page errors", errors.length === 0, errors);
await browser.close();
if (failed > 0) {
  console.log(`${failed} check(s) failed`);
  process.exit(1);
}
console.log("audio export: all checks passed");
