// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid's modes, accents and ghost notes, visible velocity, and what the keys and the
// mouse do to a whole selection (#872, #369).
//   node scripts/drumgrid-modes.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const { page, check, drum, cellOf, undoInScore, until, box, scroller, finish } = await startDrumGrid();
await page.evaluate(() => window.taktloft.dock.api.getPanel("drumgrid").group.api.setSize({ height: 480 }));
await page.locator(".drumgrid-field select").selectOption("16");
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
await page.waitForTimeout(300);

/** A lane's hits in a bar as the engine has them: "step dynamic", with > or () for an accent or ghost. */
const engine = (piece, bar) => page.evaluate(async ([t, piece, bar]) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const grid = await api.drumGrid({ track: track.id, firstBar: 0, bars: 4, step: [1, 16] });
  return grid.hits.filter((h) => h.piece === piece && h.bar === bar).sort((a, b) => a.at[0] / a.at[1] - b.at[0] / b.at[1])
    .map((h) => `${h.step} ${h.dynamic}${h.accent ? ">" : ""}${h.ghost ? "()" : ""}`).join(", ");
}, [drum, piece, bar]);
/** The same as the tiles show it. */
const shown = (piece, bar) => page.evaluate(([piece, bar]) => [...document.querySelectorAll(`.drumgrid-cell[data-lane="p${piece}"][data-bar="${bar}"]`)]
  .flatMap((c) => [...c.querySelectorAll(".drum-diamond")].map((d) => `${c.dataset.step} ${d.dataset.dynamic}${d.dataset.accent === "true" ? ">" : ""}${d.dataset.ghost === "true" ? "()" : ""}`)).join(", "), [piece, bar]);
/** The engine has these hits, and the tiles show them. */
const is = async (name, piece, bar, want) =>
  check(name, await until(async () => (await engine(piece, bar)) === want && (await shown(piece, bar)) === want), { want, engine: await engine(piece, bar), shown: await shown(piece, bar) });
const mode = (key) => page.locator(`.drumgrid-modes button[data-mode="${key}"]`);
const pressed = async (key) => (await mode(key).getAttribute("aria-pressed")) === "true";
const middle = async (cell) => { const b = await box(cell); return [b.x + b.width / 2, b.y + b.height / 2]; };
/** Presses on the first tile, passes the others with one move each, lets go. */
async function drag(cells, { moves = 1, drop = true } = {}) {
  await page.mouse.move(...(await middle(cells[0])));
  await page.mouse.down();
  for (const cell of cells.slice(1)) await page.mouse.move(...(await middle(cell)), { steps: moves });
  if (drop) await page.mouse.up();
}
// The snare (p1) in bar 2 is emptied first; the hits before are the last undo's to bring back.
const [S, B] = ["p1", 1];
const tile = (step) => cellOf(S, B, step);
const before = await engine(1, B);
await drag([tile(0), tile(15)]);
await page.keyboard.press("Delete");
await is("the bar is empty", 1, B, "");
await page.keyboard.press("Escape");

// ---- Clicks: plain, Shift, Alt ----
await tile(0).click();
await tile(2).click({ modifiers: ["Shift"] });
await tile(4).click({ modifiers: ["Alt"] });
await is("click, Shift+click and Alt+click set a hit, an accent and a ghost note", 1, B, "0 mf, 2 f>, 4 p()");
const look = (step) => tile(step).evaluate((t) => {
  const style = getComputedStyle(t.querySelector(".drum-diamond"));
  return { size: parseFloat(style.width), fill: style.backgroundColor, ring: style.boxShadow, ground: getComputedStyle(t.closest(".drumgrid")).backgroundColor };
});
const [plain, accent, ghost] = [await look(0), await look(2), await look(4)];
check("the louder, the larger the diamond", accent.size > plain.size && plain.size > ghost.size, { plain, accent, ghost });
check("a ghost note is hollow, an accent has a ring", ghost.fill === ghost.ground && plain.fill !== plain.ground && accent.ring !== plain.ring, { plain, accent, ghost });
await page.waitForTimeout(600);
await tile(2).click({ modifiers: ["Shift"] });
await tile(4).click({ modifiers: ["Alt"] });
await is("again turns both back into normal hits", 1, B, "0 mf, 2 mf, 4 mf");
await tile(0).focus();
await page.keyboard.press("Alt+Enter");
await is("Alt+Enter: a ghost note", 1, B, "0 p(), 2 mf, 4 mf");
await page.keyboard.press("Shift+Enter");
await is("Shift+Enter makes it an accent", 1, B, "0 f>, 2 mf, 4 mf");
await page.keyboard.press("Shift+Enter");
await is("and again a normal hit", 1, B, "0 mf, 2 mf, 4 mf");

// ---- Level ----
await page.keyboard.press("8");
await is("8 sets the focused hit to fff", 1, B, "0 fff, 2 mf, 4 mf");
await tile(6).click();
await is("and new hits get it", 1, B, "0 fff, 2 mf, 4 mf, 6 fff");
await page.keyboard.press("Escape");
await page.locator('.drumgrid-levels button[data-level="mf"]').click();
await is("a level alone changes no hit without a selection", 1, B, "0 fff, 2 mf, 4 mf, 6 fff");

// ---- A selection ----
await drag([tile(0), tile(7)], { moves: 4 });
check("a drag in Single selects", (await page.locator(".drumgrid-selection").count()) === 1);
await page.keyboard.press("Enter");
await is("Enter fills the empty tiles and keeps the hits", 1, B, "0 fff, 1 mf, 2 mf, 3 mf, 4 mf, 5 mf, 6 fff, 7 mf");
await page.keyboard.press("PageDown");
await page.keyboard.press("PageDown");
await is("Page down makes every selected hit softer", 1, B, "0 f, 1 p, 2 p, 3 p, 4 p, 5 p, 6 f, 7 p");
await undoInScore();
await is("both presses are one undo step", 1, B, "0 fff, 1 mf, 2 mf, 3 mf, 4 mf, 5 mf, 6 fff, 7 mf");
await tile(3).hover();
await page.keyboard.down("Alt");
await page.mouse.wheel(0, -100);
await page.keyboard.up("Alt");
await is("Alt+wheel over the selection makes it louder", 1, B, "0 fff, 1 f, 2 f, 3 f, 4 f, 5 f, 6 fff, 7 f");
await undoInScore();
await is("one undo", 1, B, "0 fff, 1 mf, 2 mf, 3 mf, 4 mf, 5 mf, 6 fff, 7 mf");
await undoInScore();
await is("and one for the fill", 1, B, "0 fff, 2 mf, 4 mf, 6 fff");
await tile(0).focus();
await page.keyboard.press("Escape");

// ---- Alt+drag ----
const [x, y] = await middle(tile(2));
await page.mouse.move(x, y);
await page.keyboard.down("Alt");
await page.mouse.down();
await page.mouse.move(x, y + 30, { steps: 4 });
await page.mouse.up();
await page.keyboard.up("Alt");
await is("Alt+drag down makes a hit softer, and no ghost note", 1, B, "0 fff, 2 p, 4 mf, 6 fff");
await undoInScore();
await is("one undo", 1, B, "0 fff, 2 mf, 4 mf, 6 fff");

// ---- One turn of the wheel, whatever comes next ----
await tile(8).click();
await is("another hit", 1, B, "0 fff, 2 mf, 4 mf, 6 fff, 8 mf");
await page.evaluate(() => window.taktloft.view.canvas.focus());
await tile(8).hover();
await page.keyboard.down("Alt");
await page.mouse.wheel(0, -100);
await page.keyboard.down("Alt"); // a held key repeats
await page.mouse.wheel(0, -100);
await page.keyboard.up("Alt");
await page.keyboard.press("Control+z");
await page.waitForTimeout(600);
await is("undo right after the wheel, from the score, takes back the whole turn and only that", 1, B, "0 fff, 2 mf, 4 mf, 6 fff, 8 mf");
await undoInScore();
await is("the next undo takes the click back", 1, B, "0 fff, 2 mf, 4 mf, 6 fff");
await tile(2).focus();
await page.locator('.drumgrid-head[data-lane="p1"] .drumgrid-lane-name').click();
await page.keyboard.press("8");
await page.waitForTimeout(500);
await is("a digit on a lane name changes no hit", 1, B, "0 fff, 2 mf, 4 mf, 6 fff");
await page.keyboard.press("5");

// ---- Select ----
await tile(8).focus();
await page.keyboard.press("v");
check("V: Select", await pressed("select"));
await tile(0).click();
await tile(9).click();
await tile(12).click({ modifiers: ["Shift"] });
await page.waitForTimeout(300);
await is("clicks in Select never write", 1, B, "0 fff, 2 mf, 4 mf, 6 fff");
check("Shift+click selects up to the tile", (await page.locator(".drumgrid-selection").count()) === 1);

// ---- Paint ----
await page.keyboard.press("p");
check("P: Paint", await pressed("paint"));
await drag([tile(8), tile(15)]);
await is("a fast stroke skips no tile", 1, B, "0 fff, 2 mf, 4 mf, 6 fff, 8 mf, 9 mf, 10 mf, 11 mf, 12 mf, 13 mf, 14 mf, 15 mf");
await undoInScore();
await is("a stroke is one undo step", 1, B, "0 fff, 2 mf, 4 mf, 6 fff");
await drag([tile(1), tile(5)]);
await is("a stroke that starts on an empty tile keeps the hits it passes", 1, B, "0 fff, 1 mf, 2 mf, 3 mf, 4 mf, 5 mf, 6 fff");
await drag([tile(1), tile(5)]);
await is("one that starts on a hit clears", 1, B, "0 fff, 6 fff");
await page.keyboard.down("Alt");
await drag([tile(8), tile(10)]);
await page.keyboard.up("Alt");
await is("Alt paints ghost notes", 1, B, "0 fff, 6 fff, 8 p(), 9 p(), 10 p()");
await drag([tile(11), tile(15)], { drop: false });
check("a stroke shows as it goes", (await tile(14).getAttribute("aria-pressed")) === "true");
await page.keyboard.press("Escape");
await page.mouse.up();
await is("Esc takes it back", 1, B, "0 fff, 6 fff, 8 p(), 9 p(), 10 p()");
check("and the tiles show it", await until(async () => (await tile(14).getAttribute("aria-pressed")) === "false"));

// ---- Paint takes the lines the stroke crosses (#912) ----
{
  // The toms, three lanes one below the other in the next bar, emptied first.
  // By their place: a first hit gives a sound the kit lacks another key.
  const from = await page.locator(".drumgrid-head").evaluateAll((all) => {
    const tops = all.map((h) => h.getBoundingClientRect());
    return tops.findIndex((h, k) => k + 2 < tops.length && [1, 2].every((n) => Math.abs(tops[k + n].top - h.top - n * h.height) < 1));
  });
  /** What the tiles of each lane show in the bar. */
  const tiles = () => page.evaluate((from) => [...document.querySelectorAll(".drumgrid-head")].slice(from, from + 3).map((h) =>
    [...document.querySelectorAll(`.drumgrid-cell[data-lane="${h.dataset.lane}"][data-bar="2"]`)].flatMap((c) =>
      [...c.querySelectorAll(".drum-diamond")].map((d) => ({ step: c.dataset.step, kind: d.dataset.ghost === "true" ? "ghost" : d.dataset.accent === "true" ? "accent" : "plain" })))), from);
  const lanes = await page.locator(".drumgrid-head").evaluateAll((all, from) => all.slice(from, from + 3).map((h) => h.dataset.lane), from);
  const at = (row, step) => cellOf(lanes[row], 2, step);
  await at(0, 0).scrollIntoViewIfNeeded();
  await page.keyboard.press("v");
  await drag([at(0, 0), at(2, 15)]);
  await page.keyboard.press("Delete");
  await page.keyboard.press("Escape");
  await page.keyboard.press("p");
  const empty = " |  | ";
  const all = async () => (await tiles()).map((lane) => lane.map((h) => h.step).join(" ")).join(" | ");
  const now = async (name, want) => check(name, await until(async () => (await all()) === want), { want, is: await all() });
  await now("three empty lanes", empty);
  /** A place given as [lane, step], in tiles (0.5 is the middle), on the screen: the grid may have scrolled. */
  const where = (place) => page.evaluate(([from, row, step]) => {
    const [a, b] = [[0, 0], [1, 1]].map(([row, step]) => {
      const lane = document.querySelectorAll(".drumgrid-head")[from + row].dataset.lane;
      return document.querySelector(`.drumgrid-cell[data-lane="${lane}"][data-bar="2"][data-step="${step}"]`).getBoundingClientRect();
    });
    return [a.x + step * (b.x - a.x), a.y + row * (b.y - a.y)];
  }, [from, ...place]);
  /** A stroke through places. */
  async function paint(places, { moves = 1, keys = [], drop = true } = {}) {
    for (const k of keys) await page.keyboard.down(k);
    await page.mouse.move(...(await where(places[0])));
    await page.mouse.down();
    for (const p of places.slice(1)) await page.mouse.move(...(await where(p)), { steps: moves });
    if (drop) await page.mouse.up();
    for (const k of keys) await page.keyboard.up(k);
  }
  const down = [[0.3, 1.6], [2.5, 4.2]];
  for (const [name, moves] of [["fast", 1], ["slow", 25]]) {
    await paint(down, { moves });
    await now(`a ${name} diagonal gives one hit a line`, "1 2 | 3 | 4");
    await page.waitForTimeout(600);
    await paint(down, { moves });
    await now(`the same stroke clears them (${name})`, empty);
    await page.waitForTimeout(600);
  }
  await paint([[2.5, 4.2], [0.3, 1.6]], { moves: 5 });
  await now("up to the left too", "2 | 3 | 4");
  await undoInScore();
  await now("one undo", empty);
  await paint([[0.5, 4.5], [2.5, 4.5]]);
  await now("straight down sets every lane", "4 | 4 | 4");
  await undoInScore();
  await now("one undo for the lanes", empty);
  await paint([[0.5, 4.5], [1.5, 4.5]], { drop: false });
  await now("a lane shows its hit as soon as the stroke is in it", "4 | 4 | ");
  await page.mouse.move(...(await where([1.5, 5.5])));
  await now("which moves to the line crossed there", "4 | 5 | ");
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await now("Esc takes it back", empty);
  for (const key of ["Shift", "Alt"]) {
    await paint(down, { keys: [key] });
    await now(`with ${key} the same tiles`, "1 2 | 3 | 4");
    const want = key === "Alt" ? "ghost" : "accent";
    check(`all of them ${want}`, (await tiles()).flat().every((h) => h.kind === want), await tiles());
    await undoInScore();
    await now(`one undo (${key})`, empty);
  }
}

// ---- A held key ----
await tile(0).focus();
await page.keyboard.down("n");
check("N: Single", await pressed("single"));
await page.waitForTimeout(500);
await page.keyboard.up("n");
check("a held key goes back when it is let go", await pressed("paint"));
await page.keyboard.press("n");
check("a tapped one stays", await pressed("single"));

// ---- Quick clicks (#369) ----
const quick = await tile(1).evaluateHandle((t) => { t.dataset.same = "yes"; return t; });
const at = await Promise.all([1, 2, 3, 4, 5].map((s) => middle(tile(s))));
for (const p of at) await page.mouse.click(...p);
await is("clicks in a row on several tiles all count", 1, B, "0 fff, 1 mf, 2 mf, 3 mf, 4 mf, 5 mf, 6 fff, 8 p(), 9 p(), 10 p()");
check("the tiles are kept while the hits change", await quick.evaluate((t) => t.isConnected));
// Two single clicks (each a click of its own, not a double-click) without waiting for the reload.
await tile(1).evaluate((t) => {
  for (let k = 0; k < 2; k++) {
    t.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }));
    document.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }));
    t.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 1 }));
  }
});
await is("two clicks at once on a hit clear it and set it again", 1, B, "0 fff, 1 mf, 2 mf, 3 mf, 4 mf, 5 mf, 6 fff, 8 p(), 9 p(), 10 p()");

// ---- Names, tips, the first tile ----
await page.locator('.drumgrid-head[data-lane="p1"] .drumgrid-lane-name').click();
const heads = await page.evaluate(() => ["p1", "p0"].map((k) => getComputedStyle(document.querySelector(`.drumgrid-head[data-lane="${k}"]`)).backgroundColor));
check("a clicked lane name is highlighted", heads[0] !== heads[1], heads);
await tile(12).hover();
check("the tips name the page keys", await until(async () => /Page up \/ Page down/.test(await page.locator("#tip").textContent())), await page.locator("#tip").textContent());
const firstTile = await box(cellOf("p1", 0, 0));
const names = await box(page.locator('.drumgrid-head[data-lane="p1"]'));
check("there is room for a diamond on the song's first beat", firstTile.x - (names.x + names.width) >= 11, { firstTile, names });

for (let k = 0; k < 60 && (await engine(1, B)) !== before; k++) await undoInScore();
check("undo brings the bar back", (await engine(1, B)) === before, await engine(1, B));
await finish();
