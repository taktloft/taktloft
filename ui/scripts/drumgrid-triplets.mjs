// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Triplet beats (issue #338, point 8): selecting a beat in the ruler, T, the bracket (dashed
// while empty), the shading, switching back with its note, undo, the refusal, the menu, tiles that
// display overlapping hits, and the arrows across bar lines.
//
//   node scripts/drumgrid-triplets.mjs [URL]

import { startDrumGrid } from "./drumgrid-common.mjs";

const { page, check, settle, goTo, drum, undoInScore, until, finish } = await startDrumGrid();

// ---- Triplet beats, the whole grid in triplets, tiles over several notes (#338, point 8) ----
{
  const stepSelect = page.locator(".drumgrid-field select");
  await stepSelect.selectOption("16");
  await page.keyboard.press("Escape");
  /** The drum track's grid from the engine, bar 4 (index 3). */
  const bar4 = () =>
    page.evaluate(async (t) => {
      const api = window.taktloft.editorApi;
      const track = (await api.inspectTrackBar(t, 0)).track;
      const g = await api.drumGrid({ track: track.id, firstBar: 3, bars: 1, step: [1, 16] });
      return { track: track.id, bar: g.bars[0].id, division: g.bars[0].division, hits: g.hits.map((h) => ({ at: h.at, piece: h.piece })) };
    }, drum);
  // Beat 3 of bar 4 emptied (every sound), so it can be switched with nothing in it.
  {
    const g = await bar4();
    const inBeat3 = g.hits.filter((h) => h.at[0] / h.at[1] >= 0.5 && h.at[0] / h.at[1] < 0.75);
    await page.evaluate(
      ([g, hits]) =>
        window.taktloft.editorApi.editDrumHits((write) => write({
          track: g.track,
          step: [1, 16],
          hits: hits.map((h) => ({ bar: g.bar, index: Math.round((16 * h.at[0]) / h.at[1]), piece: h.piece, hit: null, span: [1, 16] })),
        })),
      [g, inBeat3],
    );
    await settle();
    await page.waitForTimeout(500);
  }
  await goTo(drum, 3);
  await page.waitForTimeout(300);
  // Switched and filled at once: the fill goes by the triplet, which is only the session's (#901).
  {
    const before = (await bar4()).hits.length;
    const first = page.locator('.drumgrid-cell[data-bar="3"][data-step="8"]').first();
    await first.focus();
    for (const key of ["Shift+ArrowRight", "Shift+ArrowRight", "Shift+ArrowRight", "t", "Enter"]) await page.keyboard.press(key);
    await settle();
    const now = await bar4();
    check("T and Enter at once fill the triplet's three tiles", now.hits.length === before + 3 && now.division[2] === 3, now);
    await undoInScore();
    await until(async () => (await bar4()).hits.length === before);
    await first.focus();
    await page.keyboard.press("t");
    await page.keyboard.press("Escape");
    await settle();
    await page.waitForTimeout(400);
  }
  const ruler = page.locator('.drumgrid-ruler[data-bar="3"]');
  const beat3 = ruler.locator('.drumgrid-beat-number[data-beat="2"]');
  await beat3.click({ position: { x: 12, y: 6 } });
  await page.waitForTimeout(200);
  check("a click in the ruler selects the beat: its number is marked", (await ruler.locator('.drumgrid-beat-number.sel[data-beat="2"]').count()) === 1);
  check("and a selection over its tiles", (await page.locator(".drumgrid-selection").count()) === 1);
  const snareLane = await page.locator(".drumgrid-head", { has: page.locator(".drumgrid-lane-name", { hasText: /^Snare$/ }) }).getAttribute("data-lane");
  const tiles = (beatSelector) => page.locator(`.drumgrid-cell[data-lane="${snareLane}"][data-bar="3"]${beatSelector}`);
  await page.keyboard.press("t");
  await page.waitForFunction(() => document.querySelector('.drumgrid-ruler[data-bar="3"] .drumgrid-tri-bracket') !== null, null, { timeout: 5000 }).catch(() => {});
  const bracket = ruler.locator(".drumgrid-tri-bracket");
  check("T makes the empty beat a triplet: a bracket with 3 over it", (await bracket.count()) === 1 && (await bracket.textContent()) === "3");
  check("dashed while the beat is empty (this session only)", (await bracket.getAttribute("class")).includes("session"));
  check("the hint says so", ((await page.locator(".drumgrid-hint").textContent()) ?? "").includes("this session"));
  check("the beat has three tiles, shaded as triplet tiles", (await tiles('[data-triplet="true"]').count()) === 3);
  const widths = await tiles("").evaluateAll((cells) => cells.map((c) => Math.round(c.getBoundingClientRect().width)));
  check("the beat keeps its width: three triplet tiles as wide as four straight ones", Math.abs(widths[8] * 3 - widths[0] * 4) <= 3, widths);
  check("the toolbar's Triplet is pressed", (await page.locator(".drumgrid-triplet").getAttribute("aria-pressed")) === "true");
  check("nothing was written yet", (await bar4()).division[2] === 0);
  // Hits on the triplet's second and third tiles.
  for (const k of [9, 10]) {
    const tile = page.locator(`.drumgrid-cell[data-lane="${snareLane}"][data-bar="3"][data-step="${k}"]`);
    await tile.click();
    await settle();
    await page.waitForFunction((sel) => document.querySelector(sel)?.getAttribute("aria-pressed") === "true", `.drumgrid-cell[data-lane="${snareLane}"][data-bar="3"][data-step="${k}"]`, { timeout: 5000 }).catch(() => {});
  }
  check("hits on triplet tiles are written as a triplet", (await bar4()).division[2] === 3, (await bar4()).division);
  check("the bracket is solid now", !(await bracket.getAttribute("class")).includes("session"));
  // Back to straight with T: the hits move to the nearest 16th, with a note; undo restores it.
  await page.locator(`.drumgrid-cell[data-lane="${snareLane}"][data-bar="3"][data-step="9"]`).focus();
  await page.keyboard.press("t");
  await page.waitForFunction(() => document.querySelector('.drumgrid-ruler[data-bar="3"] .drumgrid-tri-bracket') === null, null, { timeout: 5000 }).catch(() => {});
  const note = page.locator(".message-stack .msg-text").first();
  check("T switches it back to straight", (await bracket.count()) === 0 && (await tiles('[data-triplet="true"]').count()) === 0);
  check("a note says that hits moved", (await note.count()) === 1 && /Hits moved to the nearest straight step: 2\./.test(await note.textContent()), await page.locator(".message-stack .msg-text").allTextContents());
  const g = await bar4();
  const snarePiece = Number(snareLane.slice(1));
  const snares = g.hits.filter((h) => h.piece === snarePiece && h.at[0] / h.at[1] >= 0.5 && h.at[0] / h.at[1] < 0.75).map((h) => h.at.join("/"));
  check("they stand on the 16ths nearest to them", snares.join() === "9/16,11/16", snares);
  await undoInScore();
  await page.waitForFunction(() => document.querySelector('.drumgrid-ruler[data-bar="3"] .drumgrid-tri-bracket') !== null, null, { timeout: 5000 }).catch(() => {});
  check("undo restores the triplet", (await bar4()).division[2] === 3 && (await bracket.count()) === 1, [(await bar4()).division, await bracket.count()]);
  // A whole-grid triplet view; then 1/8: two hits on one eighth refuse the switch.
  // The grid keeps its scroll position in pixels when the step changes, and the undo scrolled
  // to the score's cursor at the end of bar 4 (#642): with narrower steps bar 4 would lie left
  // of the view, where no tiles are made. Bring it back into view after each switch.
  const showBar4 = async (stepId) => {
    await stepSelect.selectOption(stepId);
    await page.waitForTimeout(300);
    await goTo(drum, 3);
    await page.waitForSelector(`.drumgrid-cell[data-lane="${snareLane}"][data-bar="3"]`, { timeout: 5000 });
    await page.waitForTimeout(200);
  };
  await showBar4("12");
  check("in 1/12 the triplet beat stays a triplet, beats with straight notes stay straight", (await tiles('[data-triplet="true"]').count()) >= 3 && (await tiles('[data-triplet="false"]').count()) > 0);
  await showBar4("8");
  await page.locator(`.drumgrid-cell[data-lane="${snareLane}"][data-bar="3"][data-step="5"]`).focus();
  await page.keyboard.press("t");
  await page.waitForTimeout(600);
  check("a switch that puts two hits on one tile is refused, with a note", (await bar4()).division[2] === 3 && /same step/.test((await note.textContent()) ?? ""), await page.locator(".message-stack .msg-text").allTextContents());
  // The menu: from the toolbar and as the context menu; 16th triplets.
  await page.locator(".drumgrid-triplet").click();
  const items = page.locator(".drumgrid-menu [role=menuitemradio]");
  check("Triplet opens a menu: eighth triplets, 16th triplets, straight", (await items.count()) === 3);
  check("the beat's division is checked", (await page.locator('.drumgrid-menu [aria-checked="true"]').getAttribute("data-id")) === "3");
  await page.keyboard.press("Escape");
  await beat3.click({ position: { x: 12, y: 6 }, button: "right" });
  check("a right-click on the ruler opens it too", (await items.count()) === 3);
  await page.locator('.drumgrid-menu [data-id="6"]').click();
  await page.waitForFunction(() => document.querySelector('.drumgrid-ruler[data-bar="3"] .drumgrid-tri-bracket')?.textContent === "6", null, { timeout: 5000 }).catch(() => {});
  check("16th triplets: a 6 over the beat and six tiles", (await bracket.textContent()) === "6" && (await tiles('[data-triplet="true"]').count()) === 6);
  // Notes finer than the view: 16ths on a 1/8 grid keep their diamonds; clearing the tile clears them.
  await stepSelect.selectOption("16");
  await page.waitForTimeout(400);
  const hat = await bar4();
  const sixteenth = page.locator(`.drumgrid-cell[data-lane="${snareLane}"][data-bar="3"][data-step="1"]`);
  await sixteenth.click();
  await settle();
  await page.waitForTimeout(400);
  await stepSelect.selectOption("8");
  await page.waitForTimeout(500);
  const first = page.locator(`.drumgrid-cell[data-lane="${snareLane}"][data-bar="3"][data-step="0"]`);
  const hadBeat1 = hat.hits.some((h) => h.piece === snarePiece && h.at[0] === 0);
  const offsets = await first.locator(".drum-diamond").evaluateAll((els) => els.map((el) => el.style.left));
  check("each hit keeps its position on a coarse grid", offsets.join() === (hadBeat1 ? "0%,50%" : "50%"), offsets);
  check("no numbers cover the diamonds", (await first.textContent()).trim() === "");
  await first.click();
  await settle();
  await page.waitForTimeout(500);
  const left = (await bar4()).hits.filter((h) => h.piece === snarePiece && h.at[0] / h.at[1] < 0.125);
  check("clearing it clears every note under it", left.length === 0 && (await first.getAttribute("aria-pressed")) === "false", left);
  await stepSelect.selectOption("16");
  await page.waitForTimeout(300);
}
// The arrows move in the grid, across bar lines too.
await page.locator('.drumgrid-cell[data-lane="p1"][data-bar="1"]').last().focus();
await page.keyboard.press("ArrowRight");
await page.waitForTimeout(150);
const focused = await page.evaluate(() => {
  const e = document.activeElement;
  return e?.classList.contains("drumgrid-cell") ? [e.dataset.bar, e.dataset.step] : null;
});
check("Right from a bar's last step goes to the next bar's first", focused?.[0] === "2" && focused?.[1] === "0", focused);
await page.keyboard.press("Escape");

await finish();
