// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Page and style (#143, #146, #150): the panel writes the song's stylesheet (one undo step per
// change) beside the live score, its search and Ctrl+K find the settings, dots mark what isn't
// the user's default; "Save as my default" keeps it for new songs, "Use my default", "Taktloft's
// defaults" and "Reset all" write one back. Dynamics (issue #135): Alt+Page up/down
// make a beat louder or softer, the score draws the mark, the switch "Dynamics" hides it. Tempo marks
// (issue #137): the Bar tab's tempo text is drawn with the mark, the switch "Tempo" hides them. Needs
// `tools/devserver`.
//
//   node scripts/stylesheet.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
page.on("pageerror", (e) => console.log("page error:", e.message));
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => localStorage.removeItem("stylesheetDefault"));

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const style = async () => (await page.evaluate(() => window.taktloft.editorApi.inspect()))?.stylesheet;
/** Waits until the stylesheet the engine reports passes `test`. */
const until = async (test) => {
  for (let i = 0; i < 40; i++) {
    const s = await style();
    if (s && test(s)) return s;
    await page.waitForTimeout(100);
  }
  return style();
};

await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await settle();
let s = await style();
check("a song starts with Taktloft's stylesheet", s?.paper === "a4" && s.barNumbers === true && s.hideTabRhythm === false, s);

// The panel opens from a button in the Edit panel's Song tab.
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Shift+F4");
const opener = page.locator("#open-page-style");
await opener.waitFor({ timeout: 5000 });
await opener.click();
const panel = page.locator(".page-style");
await panel.waitFor({ timeout: 5000 });
check("the Song tab's button opens Page and style", await panel.isVisible());
const subject = (id) => panel.locator(`.style-nav [data-subject="${id}"]`).click();
const setting = (key) => panel.locator(`[data-setting="${key}"]`);
const setOption = async (key, on) => {
  const box = setting(key).getByRole("switch");
  await poll(async () => (await box.isChecked()) !== on, { timeout: 5000 });
  await box.setChecked(on);
};
await subject("notation");

// Dynamics: drawn where they change, set from the keyboard, hidden by the stylesheet. The
// items of a column live on the GPU; their count stays: a drawn dynamic adds one.
// After an edit the first column is gone until the engine's update has drawn it again (the
// issue's -1): wait for it, don't read it at once.
const glyphCount = async () =>
  (await poll(() => page.evaluate(() => window.taktloft.view.columns.get(0)?.glyphCount || 0), { timeout: 10000 })) ?? -1;
const beatDynamic = async () => (await page.evaluate(() => window.taktloft.editorApi.inspect()))?.beats?.dynamic;
const plain = await glyphCount();
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Alt+PageUp");
await settle();
check("Alt+Page up makes the beat one step louder", (await beatDynamic()) === "f", await beatDynamic());
const marked = await glyphCount();
check("and the score draws the dynamic", marked > plain && marked <= plain + 2, { plain, marked });
await page.keyboard.press("Alt+PageDown");
await page.keyboard.press("Alt+PageDown");
await settle();
check("Alt+Page down makes it softer", (await beatDynamic()) === "mp", await beatDynamic());
await setOption("hideDynamics", false);
s = await until((x) => x.hideDynamics);
await settle();
check("Dynamics off hides them", s.hideDynamics === true && (await glyphCount()) === plain, await glyphCount());
await setOption("hideDynamics", true);
s = await until((x) => !x.hideDynamics);
await settle();
check("and shows them again", (await glyphCount()) > plain, await glyphCount());

// An answer about the time before a change must not put the switch back (#474): the panel's
// inspection takes a while here, so the one after an edit is still on its way when the switch is
// clicked, and comes before the next one is asked for (INSPECT_DELAY_MS). The switch's state is
// read in every frame until the answers have come.
await page.waitForTimeout(500);
await page.route("**/api/inspect", async (route) => {
  const response = await route.fetch();
  await new Promise((done) => setTimeout(done, 70));
  await route.fulfill({ response }).catch(() => {});
});
const asked = page.waitForRequest("**/api/inspect");
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Alt+PageUp");
await asked;
const wentBack = await setting("hideDynamics").getByRole("switch").evaluate(async (box) => {
  box.click();
  const end = performance.now() + 1200;
  while (performance.now() < end) {
    if (box.checked) return true;
    await new Promise((done) => requestAnimationFrame(done));
  }
  return false;
});
await page.unroute("**/api/inspect");
check("a switch never shows its old state after a change", !wentBack);
await setOption("hideDynamics", true);
await until((x) => !x.hideDynamics);
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Alt+PageDown");
await settle();

// Tempo marks: the demo song's tempo is drawn above bar 1; its text comes from the Bar tab.
const withTempo = await glyphCount();
await setOption("hideTempo", false);
s = await until((x) => x.hideTempo);
await settle();
const noTempo = await glyphCount();
check("Tempo off hides the tempo mark", s.hideTempo === true && noTempo < withTempo, { withTempo, noTempo });
await setOption("hideTempo", true);
s = await until((x) => !x.hideTempo);
await settle();
check("and shows it again", (await glyphCount()) === withTempo, await glyphCount());
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.keyboard.press("Shift+F2");
const tempoText = page.locator('[data-section="bar.fields"]').getByLabel("Tempo text");
await tempoText.waitFor({ timeout: 5000 });
await tempoText.fill("Allegro");
await tempoText.press("Enter");
await poll(async () => (await page.evaluate(() => window.taktloft.editorApi.inspect()))?.bar?.tempo?.text === "Allegro", { timeout: 5000 });
await settle();
const bar = (await page.evaluate(() => window.taktloft.editorApi.inspect()))?.bar;
check("the tempo text is set at the bar", bar?.tempo?.text === "Allegro" && bar.tempoChangeHere !== null, bar?.tempo);
const withText = await glyphCount();
check("and drawn with the mark", withText === withTempo + "Allegro ".trim().length, { withTempo, withText });
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Control+z");
await settle();
check("undo takes the text back", (await glyphCount()) === withTempo, await glyphCount());

const generation = await page.evaluate(() => window.taktloft.view.generation);
await setOption("hideTabRhythm", false);
s = await until((x) => x.hideTabRhythm);
check("a switch in the panel changes the song", s.hideTabRhythm === true, s);
await settle();
check("and the score is laid out again", (await page.evaluate(() => window.taktloft.view.generation)) !== generation);

// Pages: the subject says it needs them and shows them; the view is not the song's business.
await subject("page");
const dirtyBefore = await page.evaluate(() => window.taktloft.view.dirty);
await panel.locator(".style-pages button").click();
await page.waitForFunction(() => window.taktloft.view.mode === "pages" && window.taktloft.view.paper);
check("the page subjects offer the pages", (await panel.locator(".style-pages").count()) === 0 && dirtyBefore === (await page.evaluate(() => window.taktloft.view.dirty)));
const paper = () => page.evaluate(() => ({ width: window.taktloft.view.paper.width * window.taktloft.view.paper.spaceMm, height: window.taktloft.view.paper.height * window.taktloft.view.paper.spaceMm, pages: window.taktloft.view.paper.pages.length }));
const near = (a, b) => Math.abs(a - b) < 0.1;
check("an A4 page", near((await paper()).width, 210) && near((await paper()).height, 297), await paper());
await setting("paper").locator("select").selectOption("letter");
s = await until((x) => x.paper === "letter");
await settle();
check("the paper", s.paper === "letter" && near((await paper()).width, 215.9), await paper());
check("a dot marks what isn't my default", await poll(async () => (await setting("paper").locator(".style-dot").count()) === 1 && (await setting("landscape").locator(".style-dot").count()) === 0, { timeout: 5000 }));
await setting("landscape").getByRole("radio", { name: "Landscape" }).click();
s = await until((x) => x.landscape);
await settle();
check("landscape turns the page", near((await paper()).width, 279.4), await paper());
await setting("landscape").locator(".style-dot").click();
s = await until((x) => !x.landscape);
check("a click on the dot goes back to my default", s.landscape === false && s.paper === "letter", s);
await setting("paper").locator("select").selectOption("custom");
await setting("paper").getByLabel("Width").first().fill("150");
await setting("paper").getByLabel("Width").first().press("Enter");
s = await until((x) => x.paperWidth === 150);
await settle();
check("a size of my own", s.paper === "custom" && near((await paper()).width, 150), await paper());
await setting("paper").locator("select").selectOption("letter");
const margin = panel.getByLabel("Top margin");
await margin.fill("22");
await margin.press("Enter");
await margin.blur();
s = await until((x) => x.marginTop === 22);
check("a margin", s.marginTop === 22, s);
await margin.fill("900");
await margin.blur();
s = await until((x) => x.marginTop === 100);
check("a margin out of range is the largest one", s.marginTop === 100 && (await poll(async () => (await margin.inputValue()) === "100", { timeout: 5000 })), s.marginTop);
await panel.locator('[data-control="margins"] .style-dot').click({ timeout: 5000 });
s = await until((x) => x.marginTop === 15);
check("the dot of the margins puts them back", s.marginTop === 15, s.marginTop);
await margin.fill("22");
await margin.blur();
await until((x) => x.marginTop === 22);

await subject("header");
const header = panel.getByLabel("Header centre");
await header.fill("%TITLE% – ");
await panel.locator(".style-fields button", { hasText: "Artist" }).click();
s = await until((x) => x.headerCenter === "%TITLE% – %ARTIST%");
check("a header text, a field inserted at the text cursor", s.headerCenter === "%TITLE% – %ARTIST%", s);

await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Control+z");
await settle();
s = await until((x) => x.headerCenter === "");
check("undo takes back one setting", s.headerCenter === "" && s.marginTop === 22, s);

// Chord diagrams: where they stand, by the keyboard too, and how large.
await subject("chords");
const glyphsOfPage = () => page.evaluate(() => window.taktloft.view.paper.pages.length);
await setting("chordPlace").locator('[data-value="above"]').focus();
await page.keyboard.press("ArrowRight");
s = await until((x) => x.chordPlace === "list");
check("chord diagrams in a list on page 1", s.chordPlace === "list" && (await glyphsOfPage()) > 0, s.chordPlace);
check("the size above the score has nothing to change now", await poll(async () => (await setting("chordSize").getAttribute("data-idle")) === "true", { timeout: 5000 }));
await setting("chordListSize").getByRole("radio", { name: "Large" }).click();
s = await until((x) => x.chordListSize === "large");
check("large diagrams in the list", s.chordListSize === "large", s.chordListSize);

// Sliders: one step when let go, with the arrow keys as well.
await subject("text");
await setting("sizeTitle").locator("input").focus();
await page.keyboard.press("ArrowRight");
s = await until((x) => x.sizeTitle === 105);
check("a slider by the keyboard", s.sizeTitle === 105 && (await poll(async () => (await setting("sizeTitle").locator("output").textContent()) === "105 %", { timeout: 5000 })), s.sizeTitle);

// The search finds settings of every subject; so does Ctrl+K.
await panel.getByRole("searchbox").fill("bar numb");
check("the search finds settings of two subjects", (await panel.locator("h3").allTextContents()).join("|") === "Text, fonts › Sizes|Notation › Bars and signatures", await panel.locator("h3").allTextContents());
await setting("barNumbering").locator("select").selectOption("none");
s = await until((x) => !x.barNumbers);
check("no bar numbers", s.barNumbers === false && s.barNumbering === "every", s);
await panel.getByRole("searchbox").press("Escape");
check("Esc ends the search", (await panel.getByRole("searchbox").inputValue()) === "" && (await setting("sizeTitle").count()) === 1);
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Control+k");
await page.keyboard.type("cut c for");
await page.keyboard.press("Enter");
await poll(() => setting("commonTime").count(), { timeout: 5000 });
check(
  "Ctrl+K goes to a setting",
  await poll(() => page.evaluate(() => document.activeElement?.closest("[data-setting]")?.dataset.setting === "commonTime"), { timeout: 5000 }),
);

// The user's default: saved, given to a new song, written into another.
const myDefault = async (item) => {
  await panel.locator("#style-default").click();
  await page.locator(`#style-default-menu [data-item="${item}"]`).click();
};
await myDefault("save-default");
await page.waitForFunction(() => localStorage.getItem("stylesheetDefault") !== null, null, { timeout: 5000 }).catch(() => undefined);
const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("stylesheetDefault") ?? "null"));
check("Save as my default keeps the stylesheet", saved?.paper === "letter" && saved.hideTabRhythm === true, saved);
check("then nothing differs from it", await poll(async () => (await panel.locator(".style-dot").count()) === 0 && (await panel.locator("#style-reset-all").isDisabled()), { timeout: 5000 }));
await myDefault("factory");
s = await until((x) => x.paper === "a4" && !x.hideTabRhythm);
check("Taktloft's defaults", s.paper === "a4" && s.marginTop === 15 && s.hideTabRhythm === false, s);
await myDefault("use-default");
s = await until((x) => x.paper === "letter");
check("Use my default writes it into the song", s.paper === "letter" && s.marginTop === 22 && s.hideTabRhythm, s);

await setOption("sectionFrame", true);
await until((x) => x.sectionFrame);
await panel.locator("#style-reset-all").click();
s = await until((x) => !x.sectionFrame);
check("Reset all goes back to my default", s.sectionFrame === false && s.paper === "letter", s);

await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Control+n");
await page.waitForFunction(() => window.taktloft.app.state.song.tracks.length === 1, null, { timeout: 10000 });
await settle();
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
s = await until((x) => x.paper === "letter");
check("a new song starts with my default", s.paper === "letter" && s.hideTabRhythm === true && s.marginTop === 22, s);

await page.evaluate(() => localStorage.removeItem("stylesheetDefault"));
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);
