// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What drumgrid-undone-keys.mjs and -mouse.mjs share.
// Every edit of the drum grid goes by the hits the song has, not by those the grid shows (#901).
// After an undo the grid shows the old hits for a moment: each edit is made in that moment and once
// more when the grid has caught up, and both must give the same song, as one undo step.
// `--only=<part of a name>` takes a few, `--part 1/2` every other one; with SHOW=1 it prints what each edit changes.

import { startDrumGrid } from "./drumgrid-common.mjs";

export const g = await startDrumGrid();
const { page, check, drum, head, cellOf, undoInScore, until, box, scroller, settle, finish } = g;
await page.evaluate(() => window.taktloft.dock.api.getPanel("drumgrid").group.api.setSize({ height: 560 }));
await page.locator(".drumgrid-field select").selectOption("16");
await scroller.evaluate((e) => { e.scrollLeft = 0; e.scrollTop = 0; });
await page.waitForTimeout(300);

// The grid reads the song late, so that it is surely behind when the edit comes.
let late = 0;
await page.route((u) => u.pathname.endsWith("/api/drums"), async (route) => {
  if (late > 0) await new Promise((done) => setTimeout(done, late));
  await route.continue().catch(() => {});
});

/** The first bars' hits as the engine has them, and how their beats are divided. */
const song = () => page.evaluate(async (t) => {
  const api = window.taktloft.editorApi;
  const track = (await api.inspectTrackBar(t, 0)).track;
  const grid = await api.drumGrid({ track: track.id, firstBar: 0, bars: 2, step: [1, 16] });
  const hits = grid.hits.map((h) => `${grid.pieces[h.piece].midi}@${h.bar}+${((h.at[0] / h.at[1]) * 16).toFixed(2)} ${h.dynamic}${h.accent ? ">" : ""}${h.ghost ? "()" : ""} v${h.voice}`);
  return [...hits.sort(), ...grid.bars.map((b) => `beats ${b.division}`)].join("\n");
}, drum);
/** The song once the edits made so far are in it; `pause`: how long the grid collects them. */
async function songNow(pause = 0) {
  await settle();
  await page.waitForTimeout(pause);
  await settle();
  return song();
}
const ride = () => head("Ride").getAttribute("data-lane");
export const tile = async (step) => cellOf(await ride(), 0, step);
export const focus = async (step) => (await tile(step)).evaluate((e) => e.focus({ preventScroll: true }));
/** The ride's first tiles that show a hit. */
const shown = async () => page.evaluate((lane) => [...document.querySelectorAll(`.drumgrid-cell[data-lane="${lane}"][data-bar="0"]`)]
  .flatMap((c) => (c.getAttribute("aria-pressed") === "true" ? [c.dataset.step] : [])).join(" "), await ride());
export const middle = (r) => [r.x + r.width / 2, r.y + r.height / 2];
export const at = async (step) => middle(await box(await tile(step)));
export async function drag(from, to, keys = []) {
  for (const key of keys) await page.keyboard.down(key);
  await page.mouse.move(...from);
  await page.mouse.down();
  await page.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2);
  await page.mouse.move(...to);
  await page.mouse.up();
  for (const key of keys) await page.keyboard.up(key);
}
export const press = (...keys) => async () => { for (const key of keys) await page.keyboard.press(key); };

/** Runs the edits. `run`: the edit, with the ride's first eight tiles selected and the focus on the
 * first. `hit`: it starts on a hit the grid shows, so not when it shows none. `pause`: how long the
 * grid collects it. `undos`: its undo steps. `rest`: how long the grid
 * is still busy after it. `nothing`: it leaves the song as it was. */
export async function compare(EDITS) {
  const only = process.argv.find((a) => a.startsWith("--only="))?.slice(7);

  await page.locator("[data-velocity-lane]").click();
  // The ride's hits all this starts from: two of eight tiles.
  await focus(0);
  await press("Enter", ...Array(6).fill("ArrowRight"), "Enter")();
  const base = await songNow();
  check("two hits to start from", await until(async () => (await shown()) === "0 6"), await shown());

  /** Eight tiles selected, `before` done and undone; then the edit, at once or when the grid has
   * caught up. Answers the song it gives. */
  async function run(edit, before, atOnce) {
    await focus(0);
    await press("Escape", "n")();
    await page.locator(".drumgrid-scroll").evaluate((e) => e.focus({ preventScroll: true }));
    await page.keyboard.press("5");
    await focus(0);
    await press(...Array(7).fill("Shift+ArrowRight"), before)();
    await settle();
    const old = before === "Enter" ? "0 1 2 3 4 5 6 7" : "";
    await until(async () => (await shown()) === old);
    late = atOnce ? 250 : 0;
    await page.evaluate(() => window.taktloft.view.canvas.focus());
    await page.keyboard.press("Control+z");
    if (!atOnce) await until(async () => (await shown()) === "0 6");
    else if ((await shown()) !== old) check("the grid is behind", false, await shown());
    await focus(0);
    if (edit.mode) await page.keyboard.press(edit.mode);
    await edit.run();
    const after = await songNow(atOnce ? edit.pause : Math.min(edit.pause ?? 0, 450));
    late = 0;
    // As one undo step (or none).
    let back = after;
    for (let k = 0; k < (edit.undos ?? 1) && back !== base; k++) {
      await undoInScore();
      back = await song();
    }
    if (back !== base) {
      check("one undo takes it back", false, back.split("\n").filter((l) => !base.includes(l)));
      for (let k = 0; k < 5 && (await songNow()) !== base; k++) await undoInScore();
    }
    await until(async () => (await shown()) === "0 6");
    await page.waitForTimeout(edit.rest ?? 0);
    return after;
  }
  const parts = (a, b) => a.split("\n").filter((l) => !b.split("\n").includes(l));
  const [part, of] = (process.argv[process.argv.indexOf("--part") + 1 || Infinity] ?? "1/1").split("/").map(Number);
  for (const [k, [name, edit]] of Object.entries(EDITS).entries()) {
    if (k % of !== part - 1 || (only && !name.includes(only))) continue;
    const want = await run(edit, "Enter", false);
    if (!edit.nothing) check(`${name} changes something`, want !== base);
    for (const [before, what] of [["Enter", "hits that are gone"], ["Delete", "no hits"]]) {
      if (edit.hit && before === "Delete") continue;
      const is = await run(edit, before, true);
      check(`${name} while the grid shows ${what}`, is === want, { missing: parts(want, is), extra: parts(is, want) });
      if (process.env.SHOW) console.log("     ", parts(want, base).join(", ") || "-", "| gone:", parts(base, want).join(", ") || "-");
    }
  }
  await undoInScore();
  await undoInScore();
  await finish();
}
