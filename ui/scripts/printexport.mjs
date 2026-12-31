// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The window "Print and export" (#152, #151, #149, #154, #155) in a real browser, against
// `tools/devserver --demo`: Ctrl+P, the preview and its pages, a choice of tracks, printing
// (Chromium's own PDF of what would go to the printer: paper size, number of pages, no
// pictures), PDF files for the score and every part with the question before files are
// replaced, and the choices remembered for the song. The audio export has audioexport.mjs.
//
//   node scripts/printexport.mjs [URL]

import { fileURLToPath } from "node:url";
import { readFileSync } from "node:fs";
import { fileChoosers, launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8328/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}

const errors = [];
const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, acceptDownloads: true });
const page = await context.newPage();
const choosers = fileChoosers(page);
page.on("pageerror", (e) => errors.push(e.message));
const waitFor = async (test, ms = 20000) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await test()) return true;
    await page.waitForTimeout(50);
  }
  return false;
};

const withDemo = new URL(url);
withDemo.searchParams.set("demo", "");
await page.goto(withDemo.href);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });

const dialog = page.locator("dialog.export-window");
const tracks = dialog.locator('input[name="export-track"]');
const files = (value) => dialog.locator(`input[name="export-files"][value="${value}"]`);
const pageName = () => dialog.locator("#export-page-name").innerText();
const action = dialog.locator("#export-start");
const allPages = async () => Number(/\d+/.exec(await dialog.locator('label:has(input[name="export-pages"][value="all"])').innerText())?.[0] ?? 0);
const open = async (key) => {
  await page.locator("#score").focus();
  await page.keyboard.press(key);
  await dialog.waitFor({ state: "visible", timeout: 5000 });
};
const close = async () => {
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "detached", timeout: 3000 });
};

// ---- Ctrl+P and the preview -----------------------------------------------------------------

await open("Control+p");
const selected = () => dialog.locator('[role="tab"][aria-selected="true"]').innerText();
check("Ctrl+P opens it at Print", (await selected()).trim() === "Print", await selected());
check("the button that prints has the focus", await action.evaluate((b) => b === document.activeElement));
check("all four tracks, one score", (await tracks.count()) === 4 && (await tracks.evaluateAll((t) => t.every((x) => x.checked))) && (await files("one").isChecked()));
check("the pages are counted", await waitFor(async () => (await allPages()) > 1));
const scorePages = await allPages();
check("the first page shows", (await pageName()) === `Page 1 of ${scorePages}`, await pageName());
check("as a drawing", await waitFor(() => dialog.locator(".export-page img").evaluate((i) => i.complete && i.naturalWidth > 0)));
check("on A4", (await dialog.locator("#export-paper").innerText()) === "A4, portrait");
await dialog.locator("#export-next").click();
check("the next page", await waitFor(async () => (await pageName()) === `Page 2 of ${scorePages}`));

check("nothing about missing characters: the demo song has none", (await dialog.locator("#export-missing").count()) === 0);

// ---- Parts ----------------------------------------------------------------------------------

await tracks.nth(1).uncheck();
await tracks.nth(3).uncheck();
await files("both").check();
await waitFor(async () => /^Score/.test(await pageName()));
check("the score of two tracks and both parts", await waitFor(async () => (await allPages()) > 2));
const total = await allPages();
for (let k = 0; k < total; k++) if (await dialog.locator("#export-next").isEnabled()) await dialog.locator("#export-next").click();
check("the last page is the last part's", /^Bass, page (\d+) of \1$/.test(await pageName()), await pageName());
await files("parts").check();
check("only the parts are fewer pages", await waitFor(async () => (await allPages()) < total));
await tracks.nth(0).uncheck();
await tracks.nth(2).uncheck();
check("no track: nothing to print", await action.isDisabled());
await tracks.nth(2).check();
check("one track is a part", await waitFor(async () => /^Bass, page/.test(await pageName())), await pageName());

// ---- Printing -------------------------------------------------------------------------------

const partPages = await allPages();
/** What the print window would get, as Chromium's PDF; the window is answered afterwards. */
async function printed() {
  await page.evaluate(() => {
    window.askedToPrint = false;
    window.print = () => (window.askedToPrint = true);
  });
  await action.click();
  if (!(await waitFor(() => page.evaluate(() => window.askedToPrint)))) return null;
  const pdf = (await page.pdf({ preferCSSPageSize: true })).toString("latin1");
  await page.evaluate(() => window.dispatchEvent(new Event("afterprint")));
  return { pages: (pdf.match(/\/Type \/Page\b(?!s)/g) ?? []).length, boxes: [...new Set(pdf.match(/\/MediaBox \[[^\]]*\]/g))], pictures: /\/Subtype \/Image/.test(pdf) };
}
const all = await printed();
check("prints every page of the part, and no other", all?.pages === partPages, { all, partPages });
check("on A4 without scaling", all?.boxes.length === 1 && /594\.9\d* 841\.9|595\.\d* 841\.\d*|594\.\d* 84[12]/.test(all.boxes[0]), all?.boxes);
check("as lines and shapes, not as a picture", all?.pictures === false);
check("then the window closes", await waitFor(async () => !(await dialog.isVisible())));
check("and nothing of it stays in the page", (await page.locator("#print-pages").count()) === 0);

await open("Control+p");
check("the tracks are remembered", (await tracks.evaluateAll((t) => t.map((x) => x.checked).join())) === "false,false,true,false");
await waitFor(async () => (await allPages()) === partPages);
await dialog.locator("#export-pages-range").fill("99");
check("a page that isn't there", (await action.isDisabled()) && (await dialog.locator("#export-pages-range").getAttribute("aria-invalid")) === "true");
await dialog.locator("#export-pages-range").fill("2");
check("the preview shows only that page, with its own number", await waitFor(async () => (await pageName()).startsWith("Bass, page 2 of")), await pageName());
check("and has no other", (await dialog.locator("#export-next").isDisabled()) && (await dialog.locator("#export-previous").isDisabled()));
await dialog.locator("#export-pages-range").fill("2-");
await dialog.locator("#export-pages-range").fill("1, 2-x");
check("a range that can't be read keeps them", (await pageName()).startsWith("Bass, page 2 of"), await pageName());
await dialog.locator('input[name="export-pages"][value="all"]').check();
check("all pages again", await waitFor(async () => (await dialog.locator("#export-previous").isEnabled()) || (await dialog.locator("#export-next").isEnabled())));
await dialog.locator("#export-pages-range").fill("2");
const one = await printed();
check("prints only the pages asked for", one?.pages === 1, one);
await waitFor(async () => !(await dialog.isVisible()));

// ---- PDF files ------------------------------------------------------------------------------

await open("Control+p");
await dialog.locator("#export-format-print").focus();
await page.keyboard.press("ArrowDown");
check("the arrow keys go through the formats", (await selected()).trim() === "PDF", await selected());
await tracks.nth(0).check();
await files("both").check();
check("the button says how many files", (await action.innerText()) === "Save 3 PDF files…", await action.innerText());
const downloads = [];
page.on("download", (d) => downloads.push(d));
const state = dialog.locator("#export-state");
const done = async () => /Done/.test(await state.innerText().catch(() => ""));
await action.click();
// Files of an earlier run may be there.
await waitFor(async () => (await done()) || (await action.innerText().catch(() => "")) === "Replace");
if (!(await done())) await action.click();
check("writes them", await waitFor(done), await state.innerText().catch(() => null));
const names = await dialog.locator(".export-state li").allInnerTexts();
check("the score and a part per track", names.join("|") === "Demo.pdf|Demo - Guitar 1.pdf|Demo - Bass.pdf", names);
check("the browser gets them", await waitFor(() => downloads.length === 3), downloads.length);
if (downloads.length > 0) {
  const bytes = readFileSync(await downloads[0].path()).toString("latin1");
  check("a PDF with its fonts", bytes.startsWith("%PDF-") && /\/FontFile[23]/.test(bytes) && !/\/Subtype \/Image/.test(bytes));
}
await dialog.locator("#export-cancel").click();

await open("Control+p");
await dialog.locator("#export-format-pdf").click();
await action.click();
check("asks before it replaces files", await waitFor(async () => (await action.innerText()) === "Replace"));
check("and names them", (await dialog.locator(".export-state li").count()) === 3);
await page.keyboard.press("Escape");
check("Esc goes back to the choices", await waitFor(() => files("both").isVisible()));
await close();
await page.locator("#score").focus();
await page.keyboard.press("Control+p");
await dialog.waitFor({ state: "visible", timeout: 5000 });
await page.keyboard.press("Escape");
await page.keyboard.press("Control+p");
check("Ctrl+P right after Esc opens it again", await waitFor(() => dialog.isVisible(), 3000));
await dialog.locator("#export-format-pdf").click();
await close();

// ---- MusicXML and MIDI (#154, #155) ----------------------------------------------------------

/** Saves what is chosen and gives the first file as text; files of an earlier run are replaced. */
async function saved() {
  const before = downloads.length;
  await action.click();
  await waitFor(async () => (await done()) || (await action.innerText().catch(() => "")) === "Replace");
  if (!(await done())) await action.click();
  await waitFor(() => downloads.length > before);
  const names = await dialog.locator(".export-state li").allInnerTexts();
  const text = readFileSync(await downloads[before].path()).toString("latin1");
  await dialog.locator("#export-cancel").click();
  await dialog.waitFor({ state: "detached", timeout: 3000 });
  return { names, text };
}
await open("Control+p");
await dialog.locator("#export-format-musicxml").click();
for (let k = 0; k < (await tracks.count()); k++) await tracks.nth(k).check();
await files("one").check();
const issues = dialog.locator("#export-issues");
check("says what MusicXML can't hold of this song", await waitFor(async () => /^Written in another form: bars of single tracks/.test(await issues.innerText().catch(() => ""))));
for (let k = 0; k < 3; k++) await tracks.nth(k).uncheck();
check("and nothing for tracks that fit", await waitFor(async () => (await issues.count()) === 0));
await tracks.nth(0).check();
await tracks.nth(3).uncheck();
await dialog.locator('input[name="export-musicxml-staves"][value="tab"]').check();
const tabXml = await saved();
check("a MusicXML file with the tab only", tabXml.names.join() === "Demo - Guitar 1.musicxml" && /<sign>TAB<\/sign>/.test(tabXml.text) && !/<sign>G<\/sign>/.test(tabXml.text), tabXml.names);
await open("Control+p");
await dialog.locator("#export-format-musicxml").click();
check("its options are remembered", await dialog.locator('input[name="export-musicxml-staves"][value="tab"]').isChecked());
await dialog.locator("#export-musicxml-compressed").check();
const packed = await saved();
check("a compressed one", packed.names.join() === "Demo - Guitar 1.mxl" && packed.text.startsWith("PK"), packed.names);
await open("Control+p");
await dialog.locator("#export-format-gp").click();
check("Guitar Pro is marked as experimental", (await selected()).includes("experimental") && (await dialog.locator(".export-options .export-note").last().innerText()).includes("experimental"));
const gp = await saved();
check("a Guitar Pro file", gp.names.join() === "Demo - Guitar 1.gp" && gp.text.startsWith("PK") && gp.text.includes("Content/score.gpif"), gp.names);
await open("Control+p");
await dialog.locator("#export-format-midi").click();
check("MIDI says what it can't hold", (await dialog.locator(".export-options .export-note").innerText()).includes("Strings and frets"));
const midi = await saved();
check("a MIDI file", midi.names.join() === "Demo - Guitar 1.mid" && midi.text.startsWith("MThd"), midi.names);
await open("Control+p");
await dialog.locator("#export-format-pdf").click();
await tracks.nth(2).check();
await files("both").check();
await close();

// ---- From one format to another (#821) ------------------------------------------------------

/** What the chosen format can be asked, by the settings that are there. */
const settings = async () => ({ audio: await dialog.locator("#export-audio-type").count(), xml: await dialog.locator("#export-musicxml-compressed").count() });
for (const first of ["Control+Shift+E", "Control+p"]) {
  await open(first);
  for (const [format, audio, xml] of [["musicxml", 0, 1], ["audio", 1, 0], ["musicxml", 0, 1], ["midi", 0, 0], ["audio", 1, 0]]) {
    await dialog.locator(`#export-format-${format}`).click();
    const found = await settings();
    check(`${first}: ${format} has its own settings only`, found.audio === audio && found.xml === xml, found);
  }
  await dialog.locator("#export-format-pdf").click();
  await close();
}

// ---- The button, the page settings ----------------------------------------------------------

await page.locator("#print-export").click();
await dialog.waitFor({ state: "visible", timeout: 5000 });
check("the button opens it where it was left", (await selected()).trim() === "PDF", await selected());
check("with its files", await files("both").isChecked());
await dialog.locator("#export-page-style").click();
check("Page and style… opens that panel instead", (await waitFor(() => page.locator(".style-body").first().isVisible())) && !(await dialog.isVisible()));

await page.evaluate(() => (document.activeElement instanceof HTMLElement ? document.activeElement.blur() : undefined));
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
const kept = await page.evaluate(async () => (await (await fetch("api/song-data")).json()).print);
check("the choices are the song's data", kept?.format === "pdf" && kept.files === "both" && kept.without.length === 2, kept);

// ---- Opening what was written (#812): a page can't, the desktop app can ----------------------

for (const [many, buttons] of [[false, ["Open file", "Open folder"]], [true, ["Open folder"]]]) {
  await page.evaluate(() => {
    const { transport } = window.taktloft.app;
    window.openedExports = [];
    Object.defineProperty(transport, "opensExports", { value: true, configurable: true });
    transport.openExport = async (what) => void window.openedExports.push(what);
  });
  await open("Control+p");
  await dialog.locator("#export-format-midi").click();
  await files(many ? "both" : "one").check();
  await action.click();
  // Files of an earlier run may be there.
  await waitFor(async () => (await done()) || (await action.isVisible()));
  if (!(await done())) await action.click();
  check(`${many ? "several files" : "one file"} written`, await waitFor(done), await state.innerText().catch(() => ""));
  const shown = await dialog.locator("#export-open-file, #export-open-folder").allInnerTexts();
  check(`the buttons: ${buttons.join(", ")}`, shown.join() === buttons.join(), shown);
  for (const button of await dialog.locator("#export-open-file, #export-open-folder").all()) await button.click();
  const asked = await page.evaluate(() => window.openedExports);
  check("they open it, and the window stays", asked.join() === (many ? "folder" : "file,folder") && (await dialog.isVisible()), asked);
  await close();
}
await page.evaluate(() => {
  window.taktloft.app.transport.openExport = () => Promise.reject(new Error("no such file"));
});

// ---- Characters that can't be drawn (#756) --------------------------------------------------

async function openFile(name, path) {
  const chooser = choosers.next();
  await page.evaluate(() => window.taktloft.view.settled());
  await page.locator("#score").focus();
  await page.keyboard.press("Control+o");
  await (await chooser).setFiles(fileURLToPath(new URL(`../../docs/testing/${path}`, import.meta.url)));
  await page.waitForFunction((name) => document.querySelector('#song-tabs [role=tab][aria-selected="true"]')?.textContent.includes(name), name, { timeout: 10000 });
  await page.evaluate(() => window.taktloft.view.settled());
  await open("Control+p");
}
await openFile("clefs", "m06/files/clefs.tlft");
await dialog.locator("#export-format-musicxml").click();
// In one step: the note can go at any time.
const lost = async () => /octave signs where only tab is written/.test((await issues.allInnerTexts()).join());
await dialog.locator('input[name="export-musicxml-staves"][value="tab"]').check();
check("octave signs get lost in a file with the tab only", await waitFor(lost));
await dialog.locator('input[name="export-musicxml-staves"][value="standard"]').check();
check("but not with standard notation", await waitFor(async () => !(await lost())));
await close();

await openFile("letters", "m05/files/letters.tlft");
const missing = dialog.locator("#export-missing");
check("the characters without a glyph are named", await waitFor(async () => (await missing.count()) === 1 && /: 歌 and 海\.$/.test(await missing.innerText())));
check("and printing is still possible", await action.isEnabled());
await dialog.locator("#export-format-pdf").click();
check("for a PDF too", await missing.isVisible());
await dialog.locator("#export-format-midi").click();
check("not for a file without pages", (await missing.count()) === 0);
await close();

check("no page errors", errors.length === 0, errors);
await browser.close();
if (failed > 0) {
  console.log(`${failed} check(s) failed`);
  process.exit(1);
}
console.log("print and export: all checks passed");
