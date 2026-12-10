// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The stylesheet (issue #145): its section in the Edit panel's Song tab writes the song's
// stylesheet (one undo step per change), "Save as my default" keeps it for new songs, "Use my
// default" and "Taktloft's defaults" write it back. Dynamics (issue #135): Alt+Page up/down
// make a beat louder or softer, the score draws the mark, "Hide dynamics" hides it. Tempo marks
// (issue #137): the Bar tab's tempo text is drawn with the mark, "Hide tempo" hides them. Needs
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

// The section: Song tab, folded until opened.
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Shift+F4");
await page.waitForFunction(() => {
  const fold = document.querySelector('details[data-section="song.stylesheet"]');
  if (fold && !fold.open) fold.open = true;
  return fold?.open === true;
}, null, { timeout: 5000 });
const section = page.locator('details[data-section="song.stylesheet"]');
/** Ticks or unticks an option. After a change the box may show its old state for a moment
 * (#474), and a click then does nothing: wait until it shows the other state first. */
const setOption = async (label, on) => {
  const box = section.getByLabel(label);
  await poll(async () => (await box.isChecked()) !== on, { timeout: 5000 });
  await box.setChecked(on);
};
await section.locator("select").first().waitFor({ timeout: 5000 });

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
await setOption("Hide dynamics", true);
s = await until((x) => x.hideDynamics);
await settle();
check("Hide dynamics hides them", s.hideDynamics === true && (await glyphCount()) === plain, await glyphCount());
await setOption("Hide dynamics", false);
s = await until((x) => !x.hideDynamics);
await settle();
check("and shows them again", (await glyphCount()) > plain, await glyphCount());

// Tempo marks: the demo song's tempo is drawn above bar 1; its text comes from the Bar tab.
const withTempo = await glyphCount();
await setOption("Hide tempo", true);
s = await until((x) => x.hideTempo);
await settle();
const noTempo = await glyphCount();
check("Hide tempo hides the tempo mark", s.hideTempo === true && noTempo < withTempo, { withTempo, noTempo });
await setOption("Hide tempo", false);
s = await until((x) => !x.hideTempo);
await settle();
check("and shows it again", (await glyphCount()) === withTempo, await glyphCount());
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.click('.edit-tabs [data-tab="bar"]');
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
await page.keyboard.press("Shift+F4");
await section.locator("select").first().waitFor({ timeout: 5000 });

const generation = await page.evaluate(() => window.taktloft.view.generation);
await setOption("Hide rhythm in tab under standard notation", true);
s = await until((x) => x.hideTabRhythm);
check("a switch in the section changes the song", s.hideTabRhythm === true, s);
await settle();
check("and the score is laid out again", (await page.evaluate(() => window.taktloft.view.generation)) !== generation);

await section.locator("select").first().selectOption("letter");
s = await until((x) => x.paper === "letter");
check("the paper", s.paper === "letter", s);
const margin = section.getByLabel("Top margin (mm)");
await margin.fill("22");
await margin.press("Enter");
await margin.blur();
s = await until((x) => x.marginTop === 22);
check("a margin", s.marginTop === 22, s);
const header = section.getByLabel("Header centre");
await header.fill("%TITLE% – %ARTIST%");
await header.blur();
s = await until((x) => x.headerCenter === "%TITLE% – %ARTIST%");
check("a header text", s.headerCenter === "%TITLE% – %ARTIST%", s);

await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Control+z");
await settle();
s = await until((x) => x.headerCenter === "");
check("undo takes back one setting", s.headerCenter === "" && s.marginTop === 22, s);

// The user's default: saved, given to a new song, written into another.
await section.locator("#stylesheet-save-default").click();
await page.waitForFunction(() => localStorage.getItem("stylesheetDefault") !== null, null, { timeout: 5000 }).catch(() => undefined);
const saved = await page.evaluate(() => JSON.parse(localStorage.getItem("stylesheetDefault") ?? "null"));
check("Save as my default keeps the stylesheet", saved?.paper === "letter" && saved.hideTabRhythm === true, saved);
await section.locator("#stylesheet-reset").click();
s = await until((x) => x.paper === "a4" && !x.hideTabRhythm);
check("Taktloft's defaults", s.paper === "a4" && s.marginTop === 15 && s.hideTabRhythm === false, s);
await section.locator("#stylesheet-use-default").click();
s = await until((x) => x.paper === "letter");
check("Use my default writes it into the song", s.paper === "letter" && s.marginTop === 22 && s.hideTabRhythm, s);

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
