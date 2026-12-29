// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Selecting with the mouse (issue #104): a drag that starts on a note selects (the note stays),
// the rubber band covers the whole height of the staves it selects, Alt+drag selects only the
// notes inside the rectangle, and a note effect (P) then changes only those notes. A double-click
// on a beat selects its bar on its track, and Ctrl+Shift+C copies the bars on all tracks, hidden
// ones too, as does Ctrl+C on a selection dragged in the track overview (#471).
// Needs `tools/devserver` with the demo song.
//
//   node scripts/selection.mjs [URL]
//   SHOTS=<dir> node scripts/selection.mjs [URL]   (also writes the screenshots of the issue)
//
// Real mouse drags and key presses go through Chromium (Playwright).

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.env.SHOTS;
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const context = await browser.newContext({
  viewport: { width: 1500, height: 950 },
  deviceScaleFactor: shots ? 2 : 1,
  permissions: ["clipboard-read", "clipboard-write"],
});
const page = await context.newPage();
page.on("console", (msg) => msg.type() === "error" && console.log("console error:", msg.text()));
page.on("pageerror", (e) => console.log("page error:", e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

const settle = () => page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
const at = async (x, y) => {
  const box = await page.locator("#score").boundingBox();
  return [box.x + x, box.y + y];
};
const inspect = () => page.evaluate(() => window.taktloft.editorApi.inspect());

/** The notes of the first guitar (model staff 0) in the columns in view, with their tab place
 * in CSS pixels of the canvas. */
const notes = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const system = v.system;
    const tab = system.staves[system.modelStaves[0].tab];
    const out = [];
    const [from, to] = v.visibleColumns();
    for (let c = from; c <= to; c++) {
      const column = v.columns.get(c);
      if (!column) continue;
      for (const beat of column.beats) {
        if (beat.staff !== 0) continue;
        for (let k = 0; k < beat.noteCount; k++) {
          const n = column.notes[beat.firstNote + k];
          out.push({
            id: n.id.join(","),
            string: n.string,
            fret: n.fret,
            column: c,
            x: (v.columnX(c) + beat.x - v.x) * v.scale,
            y: (v.columnY(c) + n.yTab - v.y) * v.scale,
          });
        }
      }
    }
    return { notes: out, line: tab.lineSpacing * v.scale };
  });

const shot = async (name, clip) => {
  if (!shots) return;
  const box = await page.locator("#score").boundingBox();
  await page.screenshot({ path: `${shots}/${name}.png`, clip: { x: box.x + clip.x, y: box.y + clip.y, width: clip.width, height: clip.height } });
};

// A string with several notes in one bar, and other notes in the same beats' range.
let { notes: all, line } = await notes();
const byPlace = new Map();
for (const n of all) {
  const key = `${n.column}/${n.string}`;
  byPlace.set(key, [...(byPlace.get(key) ?? []), n]);
}
const [, row] = [...byPlace.entries()]
  .filter(([, list]) => list.length >= 2)
  .find(([, list]) => {
    const [x0, x1] = [Math.min(...list.map((n) => n.x)), Math.max(...list.map((n) => n.x))];
    return all.some((n) => n.string !== list[0].string && n.x >= x0 && n.x <= x1);
  });
const left = Math.min(...row.map((n) => n.x)) - line * 0.6;
const right = Math.max(...row.map((n) => n.x)) + line * 0.6;
const y = row[0].y;
const before = JSON.stringify(all.map((n) => [n.id, n.string, n.fret]));
const region = { x: Math.max(0, left - 60), y: Math.max(0, y - 22 * line), width: right - left + 120, height: 28 * line };

// ---- A drag that starts on a note selects; the band has the staves' height --------------------
const start = row[0];
await page.mouse.move(...(await at(start.x, start.y)));
await page.mouse.down();
await page.mouse.move(...(await at((start.x + right) / 2, y + line * 0.3)), { steps: 4 });
await page.mouse.move(...(await at(right, y + line * 0.3)), { steps: 4 });
const band = await page.evaluate(() => {
  const v = window.taktloft.view;
  if (!v.band) return null;
  const area = v.bandArea(v.band);
  const extent = area?.staves && v.stavesExtent(area.staves, 0);
  const system = v.system;
  const model = system.modelStaves[0];
  const drawn = [model.standard, model.tab].filter((k) => k >= 0).map((k) => system.staves[k]);
  const top = Math.min(...drawn.map((s) => s.top));
  const bottom = Math.max(...drawn.map((s) => s.top + (s.lines - 1) * s.lineSpacing));
  return { free: v.band.free, staves: area?.staves, extent, top, bottom, drawn: drawn.length };
});
await page.waitForTimeout(100);
await shot("track-height-band", region);
await page.mouse.up();
await settle();
check("while dragging, the band is not free and touches the first guitar only", band && !band.free && band.staves?.[0] === 0 && band.staves?.[1] === 0, band);
check(
  "the band covers the whole height of the track's staves (notation and tab)",
  band?.extent && band.extent[0] <= band.top && band.extent[1] >= band.bottom && band.drawn === 2,
  band,
);
({ notes: all } = await notes());
check("a drag that starts on a note does not move it", JSON.stringify(all.map((n) => [n.id, n.string, n.fret])) === before);
let selection = await page.evaluate(() => {
  const s = window.taktloft.view.selection;
  return s && { notes: s.notes, staves: s.staves };
});
check("the drag selected whole beats on the first guitar", selection && selection.notes === null && selection.staves[0] === 0 && selection.staves[1] === 0, selection);
await page.keyboard.press("Escape");
await settle();
check("Escape clears the selection", (await page.evaluate(() => window.taktloft.view.selection)) === null);

// ---- Alt+drag selects only the notes inside -------------------------------------------------
const wanted = all.filter((n) => n.string === start.string && n.column === start.column && n.x >= left && n.x <= right);
await page.mouse.move(...(await at(left, y - line * 0.4)));
await page.keyboard.down("Alt");
await page.mouse.down();
await page.mouse.move(...(await at((left + right) / 2, y + line * 0.4)), { steps: 4 });
await page.mouse.move(...(await at(right, y + line * 0.4)), { steps: 4 });
const free = await page.evaluate(() => window.taktloft.view.band?.free);
await page.waitForTimeout(100);
await shot("alt-drag-notes", region);
await page.mouse.up();
await page.keyboard.up("Alt");
await settle();
check("Alt+drag draws a free rectangle", free === true);
selection = await page.evaluate(() => window.taktloft.view.selection?.notes?.map((n) => n.id.join(",")) ?? null);
check(
  "Alt+drag selects exactly the notes inside the rectangle",
  selection && selection.length === wanted.length && wanted.every((n) => selection.includes(n.id)),
  { selection, wanted: wanted.map((n) => n.id) },
);
await page.waitForTimeout(100);
await shot("selected-notes", region);

// ---- P toggles palm mute on the selected notes only ---------------------------------------
await page.keyboard.press("p");
await settle();
let info = await inspect();
check("P palm-mutes the selected notes", info?.notes?.palmMute === true && info.notes.count === wanted.length, info?.notes);
// The same beats without the note filter: only some of their notes are palm-muted.
await page.evaluate(() => {
  const v = window.taktloft.view;
  const s = v.selection;
  v.selectRange(s.anchor, s.focus, s.staves);
});
info = await inspect();
check("the other notes of those beats stay as they were", info?.notes?.palmMute === "mixed" && info.notes.count > wanted.length, info?.notes);
await page.keyboard.press("Control+z");
await settle();

// ---- Alt+click and Shift+Alt+click ------------------------------------------------------------
await page.keyboard.press("Escape");
// Undo may give the notes new IDs: find the same places again.
({ notes: all } = await notes());
const again = (n) => all.find((k) => k.column === n.column && k.string === n.string && Math.abs(k.x - n.x) < 1) ?? n;
row[0] = again(row[0]);
row[1] = again(row[1]);
console.log("row", row[0].id, row[1].id);
await page.keyboard.down("Alt");
await page.mouse.click(...(await at(row[0].x, row[0].y)));
await page.keyboard.up("Alt");
selection = await page.evaluate(() => window.taktloft.view.selection?.notes?.map((n) => n.id.join(",")) ?? null);
check("Alt+click selects one note", selection?.length === 1 && selection[0] === row[0].id, selection);
await page.keyboard.down("Shift");
await page.keyboard.down("Alt");
await page.mouse.click(...(await at(row[1].x, row[1].y)));
selection = await page.evaluate(() => window.taktloft.view.selection?.notes?.map((n) => n.id.join(",")) ?? null);
check("Shift+Alt+click adds a note", selection?.length === 2 && selection.includes(row[1].id), selection);
await page.mouse.click(...(await at(row[0].x, row[0].y)));
await page.keyboard.up("Alt");
await page.keyboard.up("Shift");
selection = await page.evaluate(() => window.taktloft.view.selection?.notes?.map((n) => n.id.join(",")) ?? null);
check("Shift+Alt+click on a selected note takes it out", selection?.length === 1 && selection[0] === row[1].id, selection);

// ---- AltGr (Ctrl+Alt) does not select single notes --------------------------------------------
await page.keyboard.press("Escape");
// Start above the first staff, off any note (Ctrl on a note would move it).
const above = await page.evaluate(() => {
  const v = window.taktloft.view;
  return (v.columnY(v.visibleColumns()[0]) + v.columnStaves(v.visibleColumns()[0])[0].top - 3.5 - v.y) * v.scale;
});
await page.mouse.move(...(await at(left, above)));
await page.keyboard.down("Control");
await page.keyboard.down("Alt");
await page.mouse.down();
await page.mouse.move(...(await at(right, y + line * 0.4)), { steps: 6 });
await page.mouse.up();
await page.keyboard.up("Alt");
await page.keyboard.up("Control");
selection = await page.evaluate(() => {
  const s = window.taktloft.view.selection;
  return s ? { notes: s.notes } : null;
});
check("Ctrl+Alt (AltGr) drag selects beats, not single notes", selection !== null && selection.notes === null, selection);

// A drag that reaches the right edge of the view scrolls it along (#327); the band stays
// anchored where the drag started, so the selection grows over the bars scrolled in.
await page.keyboard.press("Escape");
await page.evaluate(() => window.taktloft.view.scrollTo(-2, 0));
await settle();
const scroll = await page.evaluate(() => ({ x: window.taktloft.view.x, width: window.taktloft.view.canvas.clientWidth }));
const firstRow = (await notes()).notes[0];
await page.mouse.move(...(await at(firstRow.x, firstRow.y)));
await page.mouse.down();
await page.mouse.move(...(await at(scroll.width / 2, firstRow.y)), { steps: 4 });
await page.mouse.move(...(await at(scroll.width + 20, firstRow.y)), { steps: 4 });
await page.waitForTimeout(800);
const scrolled = await page.evaluate(() => ({ x: window.taktloft.view.x, band: window.taktloft.view.band }));
await page.mouse.up();
await settle();
check("a drag held beyond the right edge scrolls the view", scrolled.x > scroll.x + 10, { before: scroll.x, after: scrolled.x });
check("the band stays anchored where the drag started", scrolled.band && scrolled.band.x0 < 0, scrolled.band);
selection = await page.evaluate(() => {
  const s = window.taktloft.view.selection;
  return s ? { from: Math.min(s.anchor.column, s.focus.column), to: Math.max(s.anchor.column, s.focus.column) } : null;
});
const lastVisible = await page.evaluate(() => window.taktloft.view.visibleColumns()[1]);
check("the selection starts where the drag started and reaches the bars scrolled in", selection?.from === firstRow.column && selection.to > firstRow.column + 1 && selection.to <= lastVisible, { selection, lastVisible, start: firstRow.column });
// A drag that starts near the left edge doesn't scroll back to the start.
await page.evaluate(() => window.taktloft.view.scrollTo(40, 0));
await page.mouse.move(...(await at(10, firstRow.y)));
await page.mouse.down();
await page.mouse.move(...(await at(200, firstRow.y)), { steps: 6 });
await page.mouse.move(...(await at(20, firstRow.y)), { steps: 2 });
await page.waitForTimeout(300);
const kept = await page.evaluate(() => window.taktloft.view.x);
await page.mouse.up();
check("a drag back towards the left edge, not beyond where it started, does not scroll", Math.abs(kept - 40) < 0.01, kept);

// ---- Double-click selects the bar; Ctrl+Shift+C copies all tracks (#471) -------------------------
await page.keyboard.press("Escape");
await page.evaluate(() => window.taktloft.view.scrollTo(-2, 0));
await settle();
const [firstVisible, lastVisible2] = await page.evaluate(() => window.taktloft.view.visibleColumns());
const src = firstVisible + 1;
const dst = firstVisible + 3;
check("two bars to copy between are in view", dst <= lastVisible2, { firstVisible, lastVisible2 });

/** What every model staff has in a bar: its beats (voice, rest, notes) as text. */
const barContent = (column) =>
  page.evaluate((column) => {
    const v = window.taktloft.view;
    const c = v.columns.get(column);
    return v.system.modelStaves.map((_, staff) =>
      c.beats
        .filter((b) => b.staff === staff)
        .sort((a, b) => a.voice - b.voice || a.x - b.x)
        .map((b) => {
          const notes = Array.from({ length: b.noteCount }, (_, k) => `${c.notes[b.firstNote + k].string}:${c.notes[b.firstNote + k].fret}`);
          return `${b.voice}${b.rest ? "r" : ""}[${notes.sort().join(",")}]`;
        })
        .join(" "),
    );
  }, column);
/** The page place of a bar's first beat on a model staff (the middle of its notation staff;
 * the tab of the bass is below the canvas). */
const firstBeat = (column, staff) =>
  page.evaluate(
    ([column, staff]) => {
      const v = window.taktloft.view;
      const model = v.system.modelStaves[staff];
      const drawn = v.system.staves[model.standard >= 0 ? model.standard : model.tab];
      const beat = v.columns.get(column).beats.filter((b) => b.staff === staff && b.voice === 0).sort((a, b) => a.x - b.x)[0];
      return { x: (v.offsets[column] + beat.x - v.x) * v.scale, y: (drawn.top + ((drawn.lines - 1) / 2) * drawn.lineSpacing - v.y) * v.scale };
    },
    [column, staff],
  );
const dblclickBeat = async (column, staff) => {
  const spot = await firstBeat(column, staff);
  await page.mouse.dblclick(...(await at(spot.x, spot.y)));
  await settle();
};
const clickBeat = async (column, staff) => {
  const spot = await firstBeat(column, staff);
  await page.mouse.click(...(await at(spot.x, spot.y)));
  await settle();
};
const pasteAt = async (column) => {
  await clickBeat(column, 0);
  await page.keyboard.press("Control+v");
  await page.waitForTimeout(400);
  await settle();
};
const copied = () => page.waitForFunction(() => /copied/.test([...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")), null, { timeout: 10000 });

// The target bars are cleared first, so that every track of the source differs from them.
await page.evaluate(([a, b]) => window.taktloft.view.selectTrackBars(a, b, 0, 3), [dst, dst + 1]);
await page.keyboard.press("Delete");
await settle();
const sourceBar = await barContent(src);
const targetBar = await barContent(dst);
check("the target bar is empty on every track, the source is not", sourceBar.every((text, staff) => text !== targetBar[staff]), { sourceBar, targetBar });

await dblclickBeat(src, 1);
let chosen = await page.evaluate(() => {
  const v = window.taktloft.view;
  const s = v.selection;
  return { bars: v.selectedTrackBars(), wholeBars: s?.wholeBars, notes: s?.notes ?? null };
});
check(
  "double-click on a beat selects its bar on its track (the second guitar)",
  chosen.bars?.bars[0] === src && chosen.bars.bars[1] === src && chosen.bars.tracks[0] === 1 && chosen.bars.tracks[1] === 1 && chosen.wholeBars && chosen.notes === null,
  chosen,
);
check("the double-click added no note", JSON.stringify(await barContent(src)) === JSON.stringify(sourceBar));
await page.waitForTimeout(100);
await shot("double-click-bar", { x: 0, y: 0, width: 1400, height: 520 });

// Ctrl+Shift+C: all tracks, although only one is selected.
await page.keyboard.press("Control+Shift+C");
await copied();
check("Ctrl+Shift+C says it copied the bar", /1 bar/.test(await page.evaluate(() => [...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | "))), await page.evaluate(() => [...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")));
await pasteAt(dst);
let pasted = await barContent(dst);
check("pasted at the first staff, the bar has every track's content", JSON.stringify(pasted) === JSON.stringify(sourceBar), { pasted, sourceBar });
await page.keyboard.press("Control+z");
await settle();
check("undo takes the paste back on every track", JSON.stringify(await barContent(dst)) === JSON.stringify(targetBar));

// Ctrl+C with the same selection copies one track only.
await dblclickBeat(src, 1);
await page.keyboard.press("Control+c");
await copied();
await pasteAt(dst);
pasted = await barContent(dst);
check(
  "Ctrl+C on the same selection pastes the one track only",
  pasted[0] === sourceBar[1] && pasted[1] === targetBar[1] && pasted[2] === targetBar[2] && pasted[3] === targetBar[3],
  { pasted, targetBar },
);
await page.keyboard.press("Control+z");
await settle();

// Without a selection: the cursor's bar on all tracks.
await page.keyboard.press("Escape");
await clickBeat(src, 2);
check("a click leaves no selection", (await page.evaluate(() => window.taktloft.view.selection)) === null);
await page.keyboard.press("Control+Shift+C");
await copied();
await pasteAt(dst);
pasted = await barContent(dst);
check("with no selection Ctrl+Shift+C copies the cursor's bar on all tracks", JSON.stringify(pasted) === JSON.stringify(sourceBar), { pasted, sourceBar });
await page.keyboard.press("Control+z");
await settle();

// Several bars selected on two tracks: the bars of the selection, on all tracks.
await page.evaluate(([a, b]) => window.taktloft.view.selectTrackBars(a, b, 0, 1), [src, src + 1]);
await page.keyboard.press("Control+Shift+C");
await page.waitForFunction(() => /2 bars copied/.test([...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")), null, { timeout: 10000 }).then(
  () => check("two selected bars are copied as two bars", true),
  () => check("two selected bars are copied as two bars", false, "no '2 bars copied' message"),
);
await pasteAt(dst);
const pastedTwo = [...(await barContent(dst)), ...(await barContent(dst + 1))];
const expectedTwo = [...sourceBar, ...(await barContent(src + 1))];
check("all four tracks of both bars come back", JSON.stringify(pastedTwo) === JSON.stringify(expectedTwo), { pastedTwo, expectedTwo });
await page.keyboard.press("Control+z");
await settle();
await page.keyboard.press("Control+z");
await settle();
await page.keyboard.press("Escape");

// ---- Hidden tracks are copied, cut and pasted too (#471) ----------------------------------------
const hide = async (tracks) => {
  await page.evaluate((list) => window.taktloft.view.showTracks(list), tracks);
  await settle();
  await page.waitForFunction(([a, b]) => window.taktloft.view.columns.has(a) && window.taktloft.view.columns.has(b), [src, dst + 1], { timeout: 10000 });
  await settle();
};
const dragOverview = (bar, first, last) => page.evaluate(([bar, first, last]) => window.taktloft.editorApi.selectTrackBars(bar, bar, first, last), [bar, first, last]);
// The target bar starts empty on every track, so that a paste shows on each.
await page.evaluate(([a, b]) => window.taktloft.view.selectTrackBars(a, b, 0, 3), [dst, dst + 1]);
await page.keyboard.press("Delete");
await settle();

// A drag in the track overview over tracks 0 to 3, with only the first two shown: Ctrl+C takes all
// four, Ctrl+V puts them on all four, shown or not.
await hide([0, 1]);
await dragOverview(src, 0, 3);
let picked = await page.evaluate(() => ({ staves: window.taktloft.view.selection?.staves, tracks: window.taktloft.view.selectedTrackBars()?.tracks }));
check(
  "the overview drag highlights the two shown staves, and counts all four tracks",
  picked.staves?.join() === "0,1" && picked.tracks?.join() === "0,3",
  picked,
);
// The selection names the tracks' staves by ID, so a new layout (here the bass shown as well)
// keeps it whole.
await hide([0, 1, 2]);
picked = await page.evaluate(() => ({ staves: window.taktloft.view.selection?.staves, tracks: window.taktloft.view.selectedTrackBars()?.tracks }));
check("after the bass is shown too, the selection still covers all four tracks", picked.tracks?.join() === "0,3", picked);
await page.keyboard.press("Control+c");
await page.waitForTimeout(400);
await pasteAt(dst);
await hide(null);
pasted = await barContent(dst);
check("Ctrl+C on an overview selection copies the hidden tracks too, Ctrl+V pastes them", JSON.stringify(pasted) === JSON.stringify(sourceBar), { pasted, sourceBar });
await page.keyboard.press("Control+z");
await settle();
// The undo's columns come in as the view asks for them: wait for the bar to show it.
const undone = await poll(async () => JSON.stringify(await barContent(dst).catch(() => null)) === JSON.stringify(targetBar), { timeout: 10000 });
check("one undo takes the paste back on all four", undone !== null, { now: await barContent(dst).catch(() => null), targetBar });

// Ctrl+Shift+C with only the first track shown.
await hide([0]);
await dblclickBeat(src, 0);
await page.keyboard.press("Control+Shift+C");
await page.waitForTimeout(400);
await pasteAt(dst);
await hide(null);
pasted = await barContent(dst);
check("Ctrl+Shift+C copies the hidden tracks, Ctrl+V pastes them", JSON.stringify(pasted) === JSON.stringify(sourceBar), { pasted, sourceBar });
await page.keyboard.press("Control+z");
await settle();

// Ctrl+X on an overview selection cuts the hidden tracks too.
const cutBar = src + 1;
const cutContent = await barContent(cutBar);
await hide([0, 1]);
await dragOverview(cutBar, 0, 3);
await page.keyboard.press("Control+x");
await page.waitForTimeout(500);
await settle();
await hide(null);
const afterCut = await barContent(cutBar);
check("Ctrl+X clears all four tracks of the bar, the hidden ones too", afterCut.every((text) => !text.includes(":")), afterCut);
await hide([0, 1]);
await pasteAt(dst);
await hide(null);
pasted = await barContent(dst);
check("and what it cut pastes onto all four tracks", JSON.stringify(pasted) === JSON.stringify(cutContent), { pasted, cutContent });
await page.keyboard.press("Control+z");
await page.keyboard.press("Control+z");
await settle();
check("two undos bring the cut bar back", JSON.stringify(await barContent(cutBar)) === JSON.stringify(cutContent));
await page.keyboard.press("Control+z");
await settle();
await page.keyboard.press("Escape");

const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed}/${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
