// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Grace notes as a technique of a note (#797): Insert, Shift+G, a fret, the note value and effects
// with their usual keys, when it plays, and a click on one. Needs `tools/devserver --demo`.
//
//   node scripts/graces.mjs [URL] [--shots DIR]

import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.argv.includes("--shots") ? process.argv[process.argv.indexOf("--shots") + 1] : null;
if (shots) mkdirSync(shots, { recursive: true });
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: shots ? 2 : 1 });
const results = [];
function check(name, ok, detail) {
  results.push(ok);
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
page.on("pageerror", (e) => check(`page error: ${e.message}`, false));
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
const shot = async (name) => shots && (await page.waitForTimeout(400), await page.screenshot({ path: join(shots, `${name}.png`) }));

const settled = () => page.evaluate(() => window.taktloft.view.settled());
const goTo = async (bar) => {
  await page.evaluate((b) => window.taktloft.editorApi.goTo(0, b), bar);
  await settled();
  await page.locator("#score").focus();
};
const press = async (...keys) => {
  for (const key of keys) await page.keyboard.press(key);
  await settled();
};
const inspect = async () => {
  await settled();
  return page.evaluate(() => window.taktloft.editorApi.inspect(true));
};
/** The guitar's beats in a bar, left to right; whether the cursor is on each, and its frets. */
const beats = (bar) =>
  page.evaluate((bar) => {
    const { view } = window.taktloft;
    const column = view.columns.get(bar);
    return column.beats
      .filter((b) => b.staff === 0 && b.voice === 0)
      .sort((a, b) => a.x - b.x)
      .map((b) => ({
        x: b.x,
        here: b.id.join() === view.cursor?.beat?.join(),
        frets: column.notes.slice(b.firstNote, b.firstNote + b.noteCount).map((n) => n.fret),
      }));
  }, bar);
const status = () => page.locator('.status-field[data-field="beat"]').innerText();

// ---- Insert, Shift+G, a fret -----------------------------------------------------------------
const BAR = 2;
await goTo(BAR);
const before = await beats(BAR);
await press("Insert", "Shift+G");
let now = await beats(BAR);
check("the bar has one beat more, in front", now.length === before.length + 1 && now[0].here, now);
check("it is a grace note before the beat", (await inspect()).beats.grace === "before");
check("a sixteenth or shorter", ["sixteenth", "thirtySecond"].includes((await inspect()).beats.duration.value));
check("the status bar says so", await poll(async () => (await status()).includes(`grace note before 1 of ${before.length}`)), await status());
const tips = page.locator("#statusbar");
check("and how to undo it", await poll(async () => (await tips.innerText()).includes("normal note again")), await tips.innerText());
await press("7");
now = await beats(BAR);
check("a fret is typed onto it", now[0].frets.join() === "7" && now[0].here, now[0]);
await press("ArrowDown", "9");
now = await beats(BAR);
check("and one on another string", now[0].frets.length === 2, now[0]);
await press("Delete", "ArrowUp");

// ---- Its note value and effects --------------------------------------------------------------
await press("-");
check("- makes it longer", (await inspect()).beats.duration.value === "eighth", (await inspect()).beats.duration);
await press("+", "+");
check("+ makes it shorter", (await inspect()).beats.duration.value === "thirtySecond", (await inspect()).beats.duration);
await press("-", "g", "h");
let info = await inspect();
check("ghost note and hammer-on", info.notes.ghost === true && info.notes.hammerPull === true, info.notes);
await press("g");

// ---- The Note tab ----------------------------------------------------------------------------
await page.click('.edit-tabs [data-tab="note"]');
const tile = page.getByRole("button", { name: "Grace note", exact: true });
check("its tile is pressed", await poll(async () => (await tile.getAttribute("aria-pressed")) === "true"));
const plays = page.locator('[data-section="note.grace"] select');
const plain = async () => (await plays.inputValue()) === "none";
await page.locator('[data-section="note.grace"] > summary').click();
await plays.waitFor();
await shot("grace-note");
await plays.selectOption({ label: "On the beat" });
check("it can play on the beat", await poll(async () => (await inspect()).beats.grace === "on"));
check("the status bar says that too", await poll(async () => (await status()).includes("grace note on 1 of")), await status());
await tile.click();
check("the tile makes it a normal note", await poll(async () => (await inspect()).beats.grace === null));
check("and its group says None", await poll(plain));
await plays.selectOption({ label: "Before the beat" });
check("the group makes it a grace note again", await poll(async () => (await inspect()).beats.grace === "before"));

// ---- The cursor and a click ------------------------------------------------------------------
await page.locator("#score").focus();
await press("ArrowRight");
now = await beats(BAR);
check("→ goes on to its beat", now[1].here, now);
check("which is no grace note", await poll(plain));
const place = await page.evaluate((bar) => {
  const { view } = window.taktloft;
  const column = view.columns.get(bar);
  const beat = column.beats.filter((b) => b.staff === 0 && b.voice === 0).sort((a, b) => a.x - b.x)[0];
  const box = document.querySelector("#score").getBoundingClientRect();
  const x = view.offsets[bar] + beat.x;
  return [box.left + (x - view.x) * view.scale, box.top + (column.notes[beat.firstNote].yTab - view.y) * view.scale];
}, BAR);
await page.mouse.click(...place);
await settled();
check("a click on its small number goes to it", (await beats(BAR))[0].here, place);
await shot("clicked");
await press("ArrowRight");
await press("ArrowLeft");
check("← goes back to it", (await beats(BAR))[0].here);

// ---- Before the bar line ---------------------------------------------------------------------
await goTo(BAR + 1);
const last = (await beats(BAR + 1)).length;
for (let k = 1; k < last; k++) await press("ArrowRight");
await press("Alt+Insert", "Shift+G", "5");
now = await beats(BAR + 1);
check("after the last note it stands before the bar line", now.length === last + 1 && now[last].here, now);
check("as the status bar says", await poll(async () => (await status()).includes("before the bar line")), await status());
await shot("bar-line");

// ---- Undo ------------------------------------------------------------------------------------
await press("Control+z", "Control+z", "Control+z");
check("three steps back: the bar as it was", (await beats(BAR + 1)).length === last, await beats(BAR + 1));

await browser.close();
const failed = results.filter((ok) => !ok).length;
console.log(failed ? `${failed} of ${results.length} checks failed` : `all ${results.length} checks passed`);
process.exit(failed ? 1 : 0);
