// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The continuous scroll (one of the five views, views.mjs) in a real browser (ADR 0004): switches views, resizes, clicks, plays and checks
// the playhead moves from system to system. Needs `tools/devserver` with a song of a few dozen
// bars (and a SoundFont for the playback part). Screenshots go to the directory given with
// --shots (default: none).
//
//   node scripts/pageview.mjs [URL] [--shots DIR]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8326/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--autoplay-policy=no-user-gesture-required"],
});
const page = await browser.newPage({ viewport: { width: 1200, height: 800 } });
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}
const shot = async (name) => {
  if (shots) await page.screenshot({ path: `${shots}/${name}.png` });
};
const view = (fn, arg) => page.evaluate(fn, arg);
const settle = async () => {
  await page.waitForTimeout(500);
  await view(() => window.taktloft.view.enqueue(() => null, 0));
  await page.waitForTimeout(200);
};

await view(() => window.taktloft.view.setMode("page"));
await settle();
const info = () =>
  view(() => {
    const v = window.taktloft.view;
    return {
      page: v.isPage,
      systems: v.systems.length,
      first: v.systems.map((s) => [s.first, s.end]),
      width: v.systems[0]?.width,
      columns: v.columns.size,
      cursor: v.cursor?.column ?? null,
      y: v.y,
      scale: v.scale,
      canvasWidth: v.canvas.clientWidth,
    };
  });

let state = await info();
check(state.page, "the continuous scroll");
check(state.systems > 1, `several systems (${state.systems})`);
check(state.first[0][0] === 0 && state.first.every((s, k) => k === 0 || s[0] === state.first[k - 1][1]), "systems follow each other");
const staffSpaces = state.canvasWidth / state.scale;
check(state.width <= staffSpaces, `system fits the view (${state.width.toFixed(1)} <= ${staffSpaces.toFixed(1)})`);
await shot("page-1200");

// Resize: systems are cut again for the new width.
const before = state.systems;
await page.setViewportSize({ width: 700, height: 800 });
await page.waitForTimeout(800);
await settle();
state = await info();
check(state.systems > before, `a narrower view makes more systems (${before} -> ${state.systems})`);
check(state.width <= state.canvasWidth / state.scale, "still fits after resize");
await shot("page-700");
await page.setViewportSize({ width: 1200, height: 800 });
await page.waitForTimeout(800);
await settle();

// Click a note in the first system and one in the second.
async function clickBeat(systemIndex) {
  const where = await view((k) => {
    const v = window.taktloft.view;
    const s = v.systems[k];
    for (let c = s.first; c < s.end; c++) {
      const col = v.columns.get(c);
      if (!col) continue;
      for (const beat of col.beats) {
        const model = v.system.modelStaves[beat.staff];
        if (model.instrument !== 0 || beat.noteCount === 0 || beat.voice !== 0) continue;
        const staff = v.stavesOf(k)[model.tab >= 0 ? model.tab : model.standard];
        const worldX = v.columnX(c) + beat.x;
        const worldY = v.systemTop(k) + staff.top + (staff.lines - 1) * staff.lineSpacing / 2;
        return { column: c, x: (worldX - v.x) * v.scale, y: (worldY - v.y) * v.scale };
      }
    }
    return null;
  }, systemIndex);
  if (!where) return null;
  const box = await page.locator("#score").boundingBox();
  await page.mouse.click(box.x + where.x, box.y + where.y);
  await page.waitForTimeout(100);
  return { ...where, cursor: await view(() => window.taktloft.view.cursor?.column) };
}
let click = await clickBeat(0);
check(click && click.cursor === click.column, `click in system 0 puts the cursor on bar ${click?.column}`);
await view(() => window.taktloft.view.scrollTo(0, window.taktloft.view.systemTop(1) - 2));
await settle();
click = await clickBeat(1);
check(click && click.cursor === click.column, `click in system 1 puts the cursor on bar ${click?.column}`);
await shot("page-cursor");

// Arrow keys carry the cursor into the next system.
const last = state.first[1][1] - 1;
await view((c) => {
  const v = window.taktloft.view;
  const col = v.columns.get(c);
  const beat = col.beats.find((b) => b.voice === 0);
  v.setCursor({ staff: beat.staff, column: c, beat: beat.id, string: 0 });
}, last);
await page.keyboard.press("Control+ArrowRight");
await settle();
check((await info()).cursor === last + 1, "Ctrl+Right moves the cursor into the next system");

// Toggle with V: horizontal and back. Chosen in the dropdown, so that V knows it.
await view(() => window.taktloft.app.actions.setViewMode("page"));
await page.locator("#score").focus();
await page.keyboard.press("v");
await settle();
state = await info();
check(!state.page && state.systems === 0, "V switches to the horizontal view");
await shot("horizontal");
await page.keyboard.press("v");
await settle();
state = await info();
check(state.page && state.systems > 1, "V switches back to the page view");

// Each line is as high as its music needs (#167): the first has a tempo mark, a section and a
// chord diagram, others have none.
const lines = await view(() => window.taktloft.view.systems.map((s) => ({ top: s.top, height: s.height, staffTops: s.staffTops })));
check(new Set(lines.map((l) => l.height.toFixed(1))).size > 1, `lines have their own heights (${lines.map((l) => l.height.toFixed(0)).join(", ")})`);
check(
  lines.every((l, k) => (k === 0 || l.top >= lines[k - 1].top + lines[k - 1].height) && l.staffTops.every((t, i) => t > (l.staffTops[i - 1] ?? 0) && t < l.height)),
  "lines and staves are below each other",
);
// A very high note makes its line higher; the staff being edited stays where it is on the screen.
const edited = () =>
  view(() => {
    const v = window.taktloft.view;
    const c = v.cursor.column;
    const k = v.systemOf(c);
    const tab = v.columnStaves(c)[v.system.modelStaves[v.cursor.staff].tab];
    return { y: v.columnY(c) + tab.top - v.y, height: v.systemHeight(k) };
  });
await view((c) => {
  const v = window.taktloft.view;
  const beat = v.columns.get(c).beats.find((b) => b.voice === 0 && b.staff === 0);
  v.setCursor({ staff: 0, column: c, bar: v.system.masterBars[c], voice: 0, beat: beat.id, string: 5 });
  v.scrollTo(0, v.systemTop(1) + 3);
}, state.first[1][0]);
await settle();
const calm = await edited();
await page.keyboard.type("24");
await settle();
const high = await edited();
check(high.height > calm.height + 1, `a high note makes its line higher (${calm.height.toFixed(1)} -> ${high.height.toFixed(1)})`);
check(Math.abs(high.y - calm.y) < 0.01, `the staff being edited stays in place (${calm.y.toFixed(2)} -> ${high.y.toFixed(2)})`);
await page.keyboard.press("Control+z");
await settle();
if (Math.abs((await edited()).height - calm.height) > 0.01) await page.keyboard.press("Control+z");
await settle();
const undone = await edited();
check(Math.abs(undone.height - calm.height) < 0.01 && Math.abs(undone.y - calm.y) < 0.01, "undo makes the line as high as before");

// A drag that reaches the bottom edge scrolls the page view down (#327); the selection starts
// where the drag started, in a system scrolled out of view.
await view(() => window.taktloft.view.scrollTo(0, 0));
await settle();
const startAt = await view(() => {
  const v = window.taktloft.view;
  const system = v.systems[0];
  for (let c = system.first; c < system.end; c++) {
    const col = v.columns.get(c);
    const beat = col?.beats.find((b) => b.voice === 0 && v.system.modelStaves[b.staff].instrument === 0);
    if (!beat) continue;
    const model = v.system.modelStaves[beat.staff];
    const staff = v.stavesOf(0)[model.tab >= 0 ? model.tab : model.standard];
    const worldY = v.systemTop(0) + staff.top + ((staff.lines - 1) * staff.lineSpacing) / 2;
    return { column: c, x: (v.columnX(c) + beat.x - v.x) * v.scale, y: (worldY - v.y) * v.scale, height: v.canvas.clientHeight };
  }
  return null;
});
if (startAt) {
  const box = await page.locator("#score").boundingBox();
  await page.mouse.move(box.x + startAt.x, box.y + startAt.y);
  await page.mouse.down();
  await page.mouse.move(box.x + startAt.x + 40, box.y + startAt.height / 2, { steps: 4 });
  await page.mouse.move(box.x + startAt.x + 40, box.y + startAt.height + 30, { steps: 4 });
  await page.waitForTimeout(800);
  const dragY = await view(() => window.taktloft.view.y);
  await page.mouse.up();
  await settle();
  const selected = await view(() => {
    const s = window.taktloft.view.selection;
    return s ? [Math.min(s.anchor.column, s.focus.column), Math.max(s.anchor.column, s.focus.column)] : null;
  });
  check(dragY > 5, `a drag held below the bottom edge scrolls the page view down (y ${dragY.toFixed(1)})`);
  check(selected && selected[0] === startAt.column && selected[1] >= state.first[1][0], `the selection starts where the drag started and goes on in a later system (${selected})`);
} else {
  check(false, "a beat to start a drag on in system 0");
}

// Playback across systems.
const play = await view(async () => {
  const response = await fetch("api/play?bar=0&speed=2&metronome=0&countIn=0", { method: "POST" });
  return response.ok;
});
if (play) {
  await view(() => document.getElementById("play").click());
  await page.waitForTimeout(100);
  const seen = new Set();
  let moved = 0;
  let previous = -1;
  // Up to 24 s: a cold audio device (a PulseAudio sink that sat idle) can take a few seconds
  // to start, and the song only has to get through a second system.
  for (let k = 0; k < 160 && !(seen.size > 1 && moved > 3 && (!shots || k > 20)); k++) {
    await page.waitForTimeout(150);
    const at = await view(() => {
      const v = window.taktloft.view;
      return v.playhead === null ? null : { x: v.playhead, bar: v.playheadBar, y: v.y };
    });
    if (!at) continue;
    seen.add(await view((bar) => window.taktloft.view.systemOf(bar), at.bar));
    if (at.x > previous) moved++;
    previous = at.x;
    if (k === 20) await shot("page-playing");
  }
  check(seen.size > 1, `the playhead went through ${seen.size} systems`);
  check(moved > 3, "the playhead moves right inside a system");
  await view(() => document.getElementById("play").click());
} else {
  console.log("skip playback (no player in this server)");
}

// #560: the cursor of an empty bar is where its first note appears, also in the bar that opens a
// system. The first system's bar has the clef and time signature in front of it. The first note
// goes a little right of the cursor when it needs room on its left (the lowest string's note
// has ledger lines: 0.3 staff spaces), as the empty bar can't know it; it never goes left.
await page.locator("#new-song").click();
await page.waitForFunction(() => window.taktloft.app.state.song.tracks.length === 1, null, { timeout: 15000 });
await settle();
await view(() => window.taktloft.app.actions.setViewMode("page"));
await page.waitForFunction(() => window.taktloft.view.isPage && window.taktloft.view.systems.length > 1 && window.taktloft.view.columns.get(0), null, { timeout: 15000 });
await settle();
await page.evaluate(() => document.getElementById("score").focus());
for (const k of [0, 1]) {
  const column = await view((k) => window.taktloft.view.systems[k].first, k);
  await view((k) => window.taktloft.view.scrollTo(0, window.taktloft.view.systemTop(k)), k);
  await settle();
  await view((column) => {
    const v = window.taktloft.view;
    v.setCursor(v.endSlot(v.columns.get(column), 0, 0, 0));
  }, column);
  await settle();
  const empty = await view((column) => {
    const v = window.taktloft.view;
    const c = v.columns.get(column);
    return { x: v.cursorX(c, v.cursor), start: c.bars[0].start, beat: v.cursor.beat, column: v.cursor.column };
  }, column);
  const header = k === 0 ? 4 : 1;
  check(empty.beat === null && empty.column === column && empty.x === empty.start && empty.x > header, `an empty bar at the start of system ${k} has its cursor after what stands in front of it (${empty.x.toFixed(2)})`);
  await page.keyboard.press("Digit0");
  await settle();
  const note = await view(() => window.taktloft.view.cursorBeat()?.beat.x ?? null);
  check(note !== null && note >= empty.x - 0.01 && note - empty.x < 0.4, `the first note of system ${k} appears where the cursor was (${note?.toFixed(2)} for ${empty.x.toFixed(2)})`);
}

await browser.close();
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
