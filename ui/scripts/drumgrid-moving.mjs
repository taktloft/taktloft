// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Moving, copying and repeating hits in the drum grid, the fast keys and the drum letters (#879).
//   node scripts/drumgrid-moving.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const { page, check, drum, cellOf, undoInScore, until, box, scroller, finish } = await startDrumGrid();
await page.evaluate(() => window.taktloft.dock.api.getPanel("drumgrid").group.api.setSize({ height: 560 }));
await page.locator(".drumgrid-field select").selectOption("16");
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
await page.waitForTimeout(300);

// Bar 1 (the song's first) is emptied: every hit there is the test's.
const B = 0;
/** All hits of the first two bars as the engine has them: "midi@bar.step dynamic". */
const engine = () => page.evaluate(async (t) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const grid = await api.drumGrid({ track: track.id, firstBar: 0, bars: 1, step: [1, 48] });
  return grid.hits.map((h) => `${grid.pieces[h.piece].midi}@${(h.at[0] / h.at[1]) * 16}${h.dynamic === "mf" ? "" : " " + h.dynamic}${h.accent ? ">" : ""}${h.ghost ? "()" : ""}`)
    .map((s) => s.replace(/\.(\d\d)\d+/, ".$1")).sort().join(", ");
}, drum);
/** The same as the diamonds stand on the tiles. */
const shown = () => page.evaluate((B) => [...document.querySelectorAll(`.drumgrid-cell[data-bar="${B}"]`)].flatMap((c) => {
  const midi = document.querySelector(`.drumgrid-head[data-lane="${c.dataset.lane}"] .drumgrid-lane-midi`).textContent.trim();
  const cells = [...c.parentElement.querySelectorAll(`.drumgrid-cell[data-lane="${c.dataset.lane}"]`)];
  const all = cells.reduce((sum, x) => sum + x.offsetWidth, 0);
  const left = cells.slice(0, cells.indexOf(c)).reduce((sum, x) => sum + x.offsetWidth, 0);
  return [...c.querySelectorAll(".drum-diamond")].map((d) => {
    const at = ((left + (parseFloat(d.style.left) / 100) * c.offsetWidth) / all) * 16;
    return { midi, at: Math.round(at * 10) / 10 };
  });
}).map((h) => `${h.midi}@${h.at}`).sort().join(", "), B);
const rounded = (s) => s.split(", ").filter(Boolean).map((h) => h.replace(/ .*/, "").replace(/@(.*)/, (_, n) => `@${Math.round(Number(n) * 10) / 10}`)).sort().join(", ");
const is = async (name, want) =>
  check(name, await until(async () => (await engine()) === want && (await shown()) === rounded(want)), { want, engine: await engine(), shown: await shown() });
const seen = async (name, want) => check(name, await until(async () => (await shown()) === want), { want, shown: await shown() });

/** The tile of a sound (its General MIDI number) and step in the bar. */
let lanes = {};
const tile = (midi, step, bar = B) => cellOf(lanes[midi], bar, step);
const middle = async (cell) => { const b = await box(cell); return [b.x + b.width / 2, b.y + b.height / 2]; };
async function drag(from, to, { drop = true, steps = 6 } = {}) {
  await page.mouse.move(...(await middle(from)));
  await page.mouse.down();
  await page.mouse.move(...(await middle(to)), { steps });
  if (drop) await page.mouse.up();
}
const before = await engine();
await page.locator(".drumgrid-cell").first().focus();
await page.keyboard.press("v");
await page.keyboard.press("Control+a");
await page.keyboard.press("Delete");
await until(async () => (await engine()) === "");
await page.keyboard.press("Escape");
await page.keyboard.press("n");
await is("the song's drums are cleared", "");
// The lanes now: those that were there for their hits alone are gone.
lanes = await page.evaluate(() => Object.fromEntries([...document.querySelectorAll(".drumgrid-head")].map((h) => [h.querySelector(".drumgrid-lane-midi").textContent.trim(), h.dataset.lane])));
const order = await page.evaluate(() => [...document.querySelectorAll(".drumgrid-lane-midi")].map((x) => x.textContent.trim()));
const [top, bottom] = [order[0], order.at(-1)];

// ---- Drum letters ----
await tile(38, 0).focus();
await page.keyboard.press("k");
check("the first hit leaves the focus in the grid", await page.evaluate(() => document.activeElement.classList.contains("drumgrid-cell")));
await page.keyboard.press("h");
await page.keyboard.press("ArrowRight");
await page.keyboard.press("Shift+S");
await page.keyboard.press("ArrowRight");
await page.keyboard.press("Alt+s");
await is("letters enter hits at the focused time, Shift an accent, Alt a ghost note", "35@0, 38@1 f>, 38@2 p(), 42@0");
await page.keyboard.press("s");
await is("again clears the hit", "35@0, 38@1 f>, 42@0");
const badges = await page.locator(".drumgrid-letter").allTextContents();
check("the lane names show the letters", ["C", "R", "H", "S", "K"].every((x) => badges.includes(x)) && new Set(badges).size === badges.length, badges);
await undoInScore();
await undoInScore();
await undoInScore();
await is("each is one undo step", "35@0, 42@0");
await undoInScore();
await undoInScore();
await is("and all are taken back", "");

// ---- Ctrl+arrows ----
const at = () => page.evaluate(() => { const d = document.activeElement.dataset; return `${d.lane} ${d.bar} ${d.step}`; });
await tile(38, 3).focus();
await page.keyboard.press("Control+ArrowRight");
check("Ctrl+→: the same time in the next bar", (await at()) === `${lanes[38]} 1 3`, await at());
await page.keyboard.press("Control+ArrowLeft");
check("Ctrl+←: back", (await at()) === `${lanes[38]} 0 3`, await at());
await page.keyboard.press("Control+ArrowDown");
check("Ctrl+↓: the next category", (await at()) === `${lanes[35]} 0 3`, await at());
await page.keyboard.press("Control+ArrowUp");
await page.keyboard.press("Control+ArrowUp");
const tom = await at();
check("Ctrl+↑: the ones before, at their first lane", await page.evaluate((lane) => document.querySelector(`.drumgrid-head[data-lane="${lane}"]`).matches('[data-group="toms"] .drumgrid-head:first-of-type, [data-group="toms"] .drumgrid-head:nth-child(2)'), tom.split(" ")[0]), tom);

// ---- Alt+arrows on one hit ----
await tile(38, 0).focus();
await page.keyboard.press("s");
await is("one hit", "38@0");
await page.keyboard.down("Alt");
for (let k = 0; k < 3; k++) await page.keyboard.press("ArrowRight");
await page.keyboard.press("ArrowDown");
await seen("Alt+arrows show the hit where it goes", "35@3");
check("nothing is written while Alt is held", (await engine()) === "38@0", await engine());
await page.keyboard.up("Alt");
await is("and it is there when Alt is let go", "35@3");
check("the focus went along", (await at()) === `${lanes[35]} 0 3`, await at());
await undoInScore();
await is("as one undo step", "38@0");
await tile(38, 0).focus();
await page.keyboard.down("Alt");
await page.keyboard.press("ArrowLeft");
await page.keyboard.press("ArrowRight");
await page.keyboard.press("Escape");
await page.keyboard.up("Alt");
await is("not past the song's start, and Esc takes it back", "38@0");

await page.keyboard.down("Alt");
for (let k = 0; k < 4; k++) await page.keyboard.press("ArrowRight");
await tile(38, 4).hover();
await page.mouse.wheel(0, -100);
await page.keyboard.up("Alt");
await is("the wheel during Alt+arrows ends the move and changes the moved hit", "38@4 f");
await page.waitForTimeout(500);
await undoInScore();
await undoInScore();
await is("two steps: the move and the velocity", "38@0");

// ---- Dragging a selection ----
await tile(38, 2).click();
await tile(35, 1).click();
await is("a pattern", "35@1, 38@0, 38@2");
await drag(tile(38, 0), tile(35, 3));
const selection = page.locator(".drumgrid-selection");
check("it is selected", (await selection.count()) === 1);
await tile(38, 1).hover();
check("the pointer says it can be moved", (await page.locator('.drumgrid-canvas[data-grab="move"]').count()) === 1);
check("the tip names the drags", await until(async () => /Ctrl\+drag to copy/.test(await page.locator("#tip").textContent())), await page.locator("#tip").textContent());
await drag(tile(38, 1), tile(38, 5), { drop: false });
await seen("a drag shows the hits where they land", "35@5, 38@4, 38@6");
check("nothing is written yet", (await engine()) === "35@1, 38@0, 38@2", await engine());
await page.keyboard.down("Control");
await seen("Ctrl makes it a copy", "35@1, 35@5, 38@0, 38@2, 38@4, 38@6");
await page.keyboard.up("Control");
await seen("until it is let go", "35@5, 38@4, 38@6");
await page.keyboard.press("Escape");
await page.mouse.up();
await is("Esc takes the drag back", "35@1, 38@0, 38@2");
await drag(tile(38, 1), tile(38, 5));
await is("dropped, they are moved", "35@5, 38@4, 38@6");
await undoInScore();
await is("one undo", "35@1, 38@0, 38@2");
await page.keyboard.press("Control+Shift+z");
await is("redo", "35@5, 38@4, 38@6");
await undoInScore();
await drag(tile(38, 0), tile(35, 3));
await page.keyboard.down("Control");
await drag(tile(38, 1), tile(38, 5));
await page.keyboard.up("Control");
await is("Ctrl+drag copies", "35@1, 35@5, 38@0, 38@2, 38@4, 38@6");
await undoInScore();

// ---- To the edges ----
await is("the pattern again", "35@1, 38@0, 38@2");
await tile(38, 0).focus();
await page.keyboard.press("Escape");
await drag(tile(38, 0), tile(38, 3));
await drag(tile(38, 2), tile(top, 0));
await is("a drag past the first bar's start stays in the song", `35@1, ${top}@0, ${top}@2`.split(", ").sort().join(", "));
await undoInScore();

// ---- Repeat ----
await drag(tile(38, 0), tile(35, 3));
await page.keyboard.press("Control+d");
await is("Ctrl+D repeats the selection after itself", "35@1, 35@5, 38@0, 38@2, 38@4, 38@6");
await page.keyboard.press("Control+d");
await is("and the repeat again", "35@1, 35@5, 35@9, 38@0, 38@10, 38@2, 38@4, 38@6, 38@8");
await undoInScore();
await undoInScore();
await is("each one undo", "35@1, 38@0, 38@2");
await drag(tile(38, 0), tile(35, 3));
await tile(38, 4).click({ position: { x: 2, y: 8 } });
await is("a click on the tile right after the selection counts", "35@1, 38@0, 38@2, 38@4");
await undoInScore();
await drag(tile(38, 0), tile(35, 3));
const edge = await box(page.locator(".drumgrid-selection-edge"));
await page.mouse.move(edge.x + edge.width / 2, edge.y + edge.height / 2);
await page.mouse.down();
await page.mouse.move(...(await middle(tile(35, 8))), { steps: 5 });
await page.mouse.up();
await is("dragging the edge repeats it up to the pointer", "35@1, 35@5, 38@0, 38@2, 38@4, 38@6, 38@8");
await undoInScore();

// ---- Velocity, accents and replaced hits ----
await tile(38, 0).focus();
await page.keyboard.press("Escape");
await tile(38, 0).focus();
await page.keyboard.press("Shift+Enter");
await is("an accent", "35@1, 38@0 f>, 38@2");
await page.keyboard.press("Alt+ArrowRight");
await page.keyboard.press("Alt+ArrowRight");
await is("a moved hit keeps its velocity and replaces the one it lands on", "35@1, 38@2 f>");
await undoInScore();
await undoInScore();
await is("two gestures, two undos", "35@1, 38@0 f>, 38@2");
await undoInScore();

// ---- Triplets ----
await tile(38, 4).focus();
await page.keyboard.press("t");
await until(async () => (await page.locator(`.drumgrid-cell[data-lane="${lanes[38]}"][data-bar="${B}"]`).count()) === 15);
for (const s of [4, 5, 6]) await tile(42, s).click();
await is("a triplet beat", "35@1, 38@0, 38@2, 42@4, 42@5.33, 42@6.66");
await drag(tile(42, 4), tile(42, 6));
await drag(tile(42, 4), tile(42, 7));
await is("moved by a beat it stays a triplet", "35@1, 38@0, 38@2, 42@10.66, 42@8, 42@9.33");
await undoInScore();
await is("one undo brings it back", "35@1, 38@0, 38@2, 42@4, 42@5.33, 42@6.66");
await page.keyboard.press("Escape");
// The bar has 15 tiles: beat 4 starts at the twelfth.
await tile(42, 11).click();
await is("a hit after it", "35@1, 38@0, 38@2, 42@12, 42@4, 42@5.33, 42@6.66");
await drag(tile(42, 4), tile(42, 6));
await drag(tile(42, 4), tile(42, 7));
await is("the triplet moves next to it", "35@1, 38@0, 38@2, 42@10.66, 42@12, 42@8, 42@9.33");
await page.keyboard.press("Delete");
await is("and only the triplet is selected then", "35@1, 38@0, 38@2, 42@12");
await undoInScore();
await undoInScore();
await undoInScore();
await is("back again", "35@1, 38@0, 38@2, 42@4, 42@5.33, 42@6.66");
await page.locator(".drumgrid-field select").selectOption("16");
const other = 35; // it has the second one already
for (const s of [0, 2, 3]) await tile(other, s).click();
const four = [0, 1, 2, 3].map((s) => `${other}@${s}`);
const all = ["38@0", "38@2", "42@4", "42@5.33", "42@6.66", ...four].sort().join(", ");
await is("four sixteenths before it", all);
await page.keyboard.press("Escape");
await drag(tile(other, 0), tile(other, 3));
await drag(tile(other, 0), tile(other, 4));
await page.waitForTimeout(400);
await is("four hits don't fit into three triplets: none is lost", all);

for (let k = 0; k < 80 && (await engine()) !== before; k++) await undoInScore();
check("undo brings the song back", (await engine()) === before, { bottom });
await finish();
