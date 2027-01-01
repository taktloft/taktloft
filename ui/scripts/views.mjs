// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The views of the score (#143, #144): the dropdown's five views, V, the zooms for pages;
// clicking, editing, playing and scrolling on pages; the page texts; and that every song comes
// back in its own view, also after a restart, without counting as changed. Starts its own
// `tools/devserver` (on the port given, default 8471) with folders of its own.
//
//   node scripts/views.mjs [PORT] [--shots DIR]

import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { devserverBinary, launchBrowser, playerProblem, poll } from "./browser.mjs";

const port = Number(process.argv.find((a) => /^\d+$/.test(a)) ?? 8471);
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const root = resolve(import.meta.dirname, "../..");
const devserver = devserverBinary(root);
const work = mkdtempSync(join(tmpdir(), "taktloft-views-"));
const url = `http://127.0.0.1:${port}/`;

let server;
process.on("exit", () => {
  server?.kill("SIGKILL");
  rmSync(work, { recursive: true, force: true });
});
async function start() {
  const soundfont = process.env.TAKTLOFT_SOUNDFONT ?? join(root, "apps/desktop/sounds/MuseScore_General.sf3");
  const folders = [...(existsSync(soundfont) ? ["--soundfont", soundfont] : []), "--session-dir", join(work, "session"), "--save-dir", join(work, "saved")];
  server = spawn(devserver, ["--port", String(port), "--ui", join(root, "ui/dist"), "--test-song", ...folders], { cwd: root, stdio: "ignore" });
  const up = await poll(async () => (await fetch(`${url}api/songs`).catch(() => null))?.ok, { timeout: 15000 });
  if (!up) throw new Error("the devserver didn't start");
}

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

await start();
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--autoplay-policy=no-user-gesture-required"],
});
const context = await browser.newContext({ viewport: { width: 1500, height: 1000 }, acceptDownloads: true });
const page = await context.newPage();
page.on("pageerror", (e) => check(false, "no script error", e.message));
const load = async (query = "") => {
  await page.goto(url + query);
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
};
const settle = async () => {
  await page.evaluate(() => window.taktloft.view.settled());
  await page.waitForTimeout(250);
};
const info = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    return { mode: v.mode, zoom: v.zoom, x: v.x, y: v.y, dirty: v.dirty, scale: v.scale, wide: v.canvas.clientWidth, high: v.canvas.clientHeight, paper: v.paper && { width: v.paper.width, height: v.paper.height, pages: v.paper.pages } };
  });
const choose = async (mode) => {
  await page.locator("#view-mode").click();
  await page.locator(`#view-mode-menu [data-item="${mode}"]`).click();
  await page.waitForFunction((m) => window.taktloft.view.mode === m && (m === "horizontal" || window.taktloft.view.systems.length > 0), mode);
  await settle();
  if (shots) await page.screenshot({ path: `${shots}/view-${mode}.png` });
};
const zoomTo = async (item) => {
  await page.locator("#zoom-level").click();
  await page.locator(`#zoom-level-menu [data-item="${item}"]`).click();
  await settle();
};

// ---- The dropdown ----------------------------------------------------------------------------
await load("?demo");
await settle();
let now = await info();
check(now.mode === "horizontal", "a new song opens as the horizontal line", now.mode);
await page.locator("#view-mode").focus();
await page.keyboard.press("Enter");
const menu = page.locator("#view-mode-menu");
check((await menu.locator('[role="menuitemradio"]').count()) === 5, "the dropdown has five views");
check((await menu.locator('[aria-checked="true"]').textContent()).includes("Horizontal line"), "the current one is checked");
await page.keyboard.press("ArrowDown");
await page.keyboard.press("Enter");
await page.waitForFunction(() => window.taktloft.view.mode === "page");
check(true, "the arrow keys and Enter choose");
await page.locator("#view-mode").click();
await page.keyboard.press("Escape");
check((await menu.count()) === 0 && (await page.evaluate(() => document.activeElement.id)) === "view-mode", "Esc closes it and the button has the focus");

await choose("pages");
now = await info();
const pages = now.paper.pages;
check(pages.length > 2 && pages.every((p, k) => k === 0 || (p.x === pages[0].x && p.y > pages[k - 1].y + now.paper.height)), "pages one below the other", pages.length);
check(now.dirty === false, "another view doesn't change the song");
check(!(await page.locator(".track-headers").isVisible()), "no column of track names beside the pages");
const inPages = await page.evaluate(() => {
  const v = window.taktloft.view;
  return v.systems.every((s, k) => {
    const page = v.paper.pages.find((p) => k < p.end);
    const [top, left] = [v.systemTop(k), v.systemLeft(k)];
    return top >= page.y && top + v.systemHeight(k) <= page.y + v.paper.height && left >= page.x && left + s.width <= page.x + v.paper.width + 0.01;
  });
});
check(inPages, "every system is on its page");

await choose("spread");
now = await info();
check(now.paper.pages.every((p, k) => k === 0 || (p.y === now.paper.pages[0].y && p.x > now.paper.pages[k - 1].x + now.paper.width)), "pages side by side");
check(now.paper.height * now.scale <= now.high, "with the whole page in view", [now.paper.height * now.scale, now.high]);
await page.mouse.move(900, 400);
await page.mouse.wheel(0, 400);
await page.waitForTimeout(200);
check((await info()).x > now.x, "the wheel goes along the pages side by side");

await choose("grid");
now = await info();
check(now.paper.pages[1].y === now.paper.pages[0].y && now.paper.pages.some((p) => p.y > now.paper.pages[0].y), "pages in a grid", now.paper.pages);
await page.mouse.move(900, 400);
await page.mouse.wheel(0, 400);
await page.waitForTimeout(200);
check((await info()).y > now.y, "the wheel goes down the grid");

// Opening a panel beside fitted pages fits them again; a zoom set by hand stays.
await choose("pages");
const inView = async () => {
  const v = await info();
  return v.paper.width * v.scale <= v.wide;
};
const besides = (show) =>
  page.evaluate((on) => (on ? window.taktloft.dock.show("pagestyle", true) : window.taktloft.dock.hide("pagestyle")), show);
await page.setViewportSize({ width: 1100, height: 900 });
await page.waitForTimeout(300);
const wideZoom = (await info()).zoom;
check(await page.locator("#view-mode svg").first().isVisible(), "the view dropdown keeps its icon in a window with little room");
await besides(true);
await page.waitForTimeout(300);
check((await info()).zoom < wideZoom && (await inView()), "a panel beside fitted pages makes them smaller", await info());
await besides(false);
await page.waitForTimeout(300);
check(Math.abs((await info()).zoom - wideZoom) < 1e-6, "and they get their size back without it", [(await info()).zoom, wideZoom]);
// Turned paper is fitted again too, and back.
const turn = async (landscape) => {
  await page.evaluate((on) => window.taktloft.editorApi.set({ stylesheet: { landscape: on } }), landscape);
  await settle();
};
await turn(true);
check((await info()).zoom < wideZoom && (await inView()), "landscape pages are fitted into the window", await info());
await turn(false);
check(Math.abs((await info()).zoom - wideZoom) < 1e-6, "and portrait ones again", [(await info()).zoom, wideZoom]);
await page.evaluate(() => window.taktloft.view.setZoom(1.3));
await turn(true);
check(Math.abs((await info()).zoom - 1.3) < 1e-6, "turning the paper leaves a zoom set by hand", (await info()).zoom);
await turn(false);
await besides(true);
await page.waitForTimeout(300);
check(Math.abs((await info()).zoom - 1.3) < 1e-6, "a zoom set by hand stays", (await info()).zoom);
await besides(false);
await page.evaluate(() => window.taktloft.view.setZoom(1));
await page.setViewportSize({ width: 1500, height: 1000 });
await choose("grid");

await choose("horizontal");
now = await info();
check(Math.abs(now.zoom - 1) < 1e-6 && now.paper === null, "the line has the zoom it had before the pages were fitted", now.zoom);
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("v");
await page.waitForFunction(() => window.taktloft.view.mode === "grid");
await settle();
await page.keyboard.press("v");
await page.waitForFunction(() => window.taktloft.view.mode === "horizontal");
check(true, "V switches between the line and the view used last");

// ---- Working on pages ------------------------------------------------------------------------
await choose("pages");
await zoomTo("width");
now = await info();
check(Math.abs((now.paper.width * now.scale) / now.wide - 1) < 0.1, "the zoom Page width", [now.paper.width * now.scale, now.wide]);
await zoomTo("page");
now = await info();
check(now.paper.height * now.scale <= now.high && now.paper.height * now.scale > now.high * 0.8, "the zoom Whole page", [now.paper.height * now.scale, now.high]);
await zoomTo("100");

/** Brings a beat of the first system of page `k` into view and says where it is. */
const beatOn = (k) =>
  page.evaluate(async (at) => {
    const v = window.taktloft.view;
    const system = at === 0 ? 0 : v.paper.pages[at - 1].end;
    const bar = v.systems[system].first;
    await v.ensureColumn(bar);
    v.scrollTo(v.paper.pages[at].x - 2, v.systemTop(system) - 4);
    const beat = v.columns.get(bar).beats.find((b) => b.staff === 0 && b.voice === 0);
    const staff = v.stavesOf(system)[v.system.modelStaves[0].tab];
    const box = v.canvas.getBoundingClientRect();
    return { bar, x: box.x + (v.columnX(bar) + beat.x - v.x) * v.scale, y: box.y + (v.systemTop(system) + staff.top + staff.lineSpacing - v.y) * v.scale };
  }, k);
const target = await beatOn(1);
await page.waitForTimeout(200);
await page.mouse.click(target.x, target.y);
await settle();
let cursor = await page.evaluate(() => ({ column: window.taktloft.view.cursor.column, string: window.taktloft.view.cursor.string }));
check(cursor.column === target.bar && cursor.string === 4, "a click on page 2 puts the cursor there", { cursor, target });
await page.keyboard.press("9");
await settle();
const fret = () => page.evaluate(() => window.taktloft.editorApi.inspect().then((i) => i.notes?.fret ?? null));
check((await info()).dirty, "typing on a page edits the song", await fret());
await page.keyboard.press("Control+z");
await settle();
await page.evaluate((bar) => window.taktloft.editorApi.goTo(0, bar), target.bar);
await choose("horizontal");
const inSight = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const [x, y] = [(v.columnX(v.cursor.column) - v.x) * v.scale, (v.columnY(v.cursor.column) - v.y) * v.scale];
    return x > -5 && x < v.canvas.clientWidth && y > -v.canvas.clientHeight && y < v.canvas.clientHeight;
  });
for (const mode of ["page", "pages", "spread", "grid", "horizontal"]) {
  if (mode !== "horizontal") await choose(mode);
  else await choose("horizontal");
  check(await inSight(), `the cursor's bar stays in sight: ${mode}`);
}

// The title, the footer and the page number are on the page, from the song's information.
await choose("pages");
const texts = () => page.evaluate(() => [0, 1].map((k) => window.taktloft.view.renderer.hasColumn(0x40000000 | k)));
check((await poll(async () => (await texts()).every(Boolean), { timeout: 5000 })) !== null, "pages have their texts", await texts());

// Playing: the playhead goes on from page to page, and the view follows it.
const noPlayer = await playerProblem(url);
if (noPlayer) console.log(`skip playback (${noPlayer})`);
else {
  const last = await page.evaluate(() => {
    const v = window.taktloft.view;
    const system = v.paper.pages[0].end - 1;
    return v.systems[system].end - 1;
  });
  await page.evaluate((bar) => window.taktloft.editorApi.goTo(0, bar), last);
  await settle();
  await page.evaluate(() => document.getElementById("score").focus());
  const before = (await info()).y;
  await page.keyboard.press("Space");
  const followed = await poll(async () => (await info()).y > before + 10, { timeout: 12000 });
  await page.keyboard.press("Space");
  check(followed, "playing goes on to the next page");
}

// ---- Each song its own view ------------------------------------------------------------------
const save = async (name) => {
  page.once("dialog", (dialog) => void dialog.accept(name));
  const download = page.waitForEvent("download");
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Control+Shift+s");
  await download;
  await page.waitForFunction((n) => document.getElementById("title").textContent.includes(n) || [...document.querySelectorAll("#song-tabs [role=tab]")].some((t) => t.textContent.includes(n)), name, { timeout: 5000 });
};
await choose("grid");
await save("first");
await page.keyboard.press("Control+n");
await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length === 2);
await settle();
check((await info()).mode === "horizontal", "a new song starts as the line, whatever the last one used", (await info()).mode);
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.keyboard.press("5");
await settle();
await choose("page");
await save("second");
check((await info()).mode === "page", "Save as keeps the view");
const tab = (name) => page.locator("#song-tabs [role=tab]", { hasText: name });
await tab("first").click();
await page.waitForFunction(() => window.taktloft.view.mode === "grid", null, { timeout: 5000 }).catch(() => undefined);
await settle();
check((await info()).mode === "grid", "the first song still has its grid", (await info()).mode);
await tab("second").click();
await page.waitForFunction(() => window.taktloft.view.mode === "page", null, { timeout: 5000 }).catch(() => undefined);
check((await info()).mode === "page", "and the second its continuous scroll", (await info()).mode);
await settle();

// Closed, the program ended, started again, opened from the recent files.
for (let i = 0; i < 2; i++) {
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Control+w");
  await settle();
}
check((await page.locator("#song-tabs [role=tab]").count()) === 0, "both songs close without a question");
const gone = new Promise((done) => server.once("exit", done));
server.kill("SIGKILL");
await gone;
await start();
await load();
for (const [name, mode] of [["first", "grid"], ["second", "page"]]) {
  await page.locator(".recent-open", { hasText: name }).first().click();
  const back = await poll(async () => (await info()).mode === mode && (await tab(name).count()) === 1, { timeout: 8000 });
  check(back, `after a restart "${name}" opens in its view`, await info());
  await settle();
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Control+w");
  await page.locator(".recent-open").first().waitFor({ timeout: 5000 });
}

// ---- Where a song was left (#206) ------------------------------------------------------------

// The demo song, saved, has bars enough to scroll and tracks to hide.
await load("?demo");
await settle();
await save("long");
const place = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    return { mode: v.mode, zoom: v.zoom, x: v.x, y: v.y, bar: v.cursor?.column, string: v.cursor?.string, tracks: v.shown, beat: v.cursor?.beat && JSON.stringify(v.cursor.beat) };
  });
const leaveAt = async (bar, tracks, zoom) => {
  await page.evaluate((shown) => window.taktloft.app.actions.showTracks(shown), tracks);
  await page.evaluate(([bar, zoom]) => {
    window.taktloft.view.setZoom(zoom);
    return window.taktloft.view.ensureColumn(bar);
  }, [bar, zoom]);
  await page.evaluate((bar) => {
    const v = window.taktloft.view;
    v.placeCursor(bar, v.columns.get(bar).beats[1].id);
    v.setCursor({ ...v.cursor, string: 2 });
  }, bar);
  // The zoom cuts the systems again a moment later (a timer), which moves the view: on a slow
  // machine that is after `settle`.
  await page.waitForFunction(() => {
    const v = window.taktloft.view;
    return !v.isPage || Math.abs(v.requestWidth() - v.pageWidth) < 0.5;
  });
  await settle();
  return place();
};
const same = (a, b) => Object.keys(a).every((k) => (typeof a[k] === "number" ? Math.abs(a[k] - b[k]) < 0.02 : JSON.stringify(a[k]) === JSON.stringify(b[k])));
const closeAndOpen = async (restart) => {
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Control+w");
  await page.locator(".recent-open").first().waitFor({ timeout: 5000 });
  if (restart) {
    await settle(); // What the start page asked for has come.
    const ended = new Promise((done) => server.once("exit", done));
    server.kill("SIGKILL");
    await ended;
    await start();
    await load();
  }
  await page.locator(".recent-open", { hasText: "long" }).first().click();
  await poll(async () => (await tab("long").count()) === 1, { timeout: 8000 });
  // Its tab is there before its place: the status line says when it is all there.
  await poll(async () => (await page.locator("#status").textContent()).startsWith("Opened"), { timeout: 8000 });
  await settle();
  return place();
};
let left = await leaveAt(20, [0, 2], 1.3);
check(left.x > 50 && left.bar === 20 && left.tracks?.join() === "0,2", "the song was scrolled to bar 21, with two tracks", left);
let back = await closeAndOpen(false);
check(same(left, back), "closed and opened again: the same tracks, place and cursor", { left, back });
check((await info()).dirty === false, "that doesn't change the song");
back = await closeAndOpen(true);
check(same(left, back), "also after Taktloft was started again", { left, back });
await choose("page");
left = await leaveAt(28, null, 1);
check(left.y > 10 && left.mode === "page", "the continuous scroll, further down", left);
back = await closeAndOpen(true);
check(same(left, back), "opens there again", { left, back });

// A relayout asks the engine for the whole view, which takes a while. What moves the view
// meanwhile wins: a song's place that comes back, or the wheel (#895). The answer waits here.
const during = async (move, asked = "during") => {
  await page.route("**/api/view*", async (route) => {
    const response = await route.fetch();
    await new Promise((done) => setTimeout(done, 400));
    await route.fulfill({ response }).catch(() => {});
  });
  const places = await page.evaluate(
    async ([move, asked, state]) => {
      const v = window.taktloft.view;
      const act = async () => (move === "wheel" ? v.scrollBy(0, 30) : await v.restoreView(state));
      v.scrollTo(0, 0);
      if (asked === "after") await act();
      const relayout = v.refresh();
      await new Promise((done) => setTimeout(done, 200));
      if (asked === "during") await act();
      const moved = v.y;
      await relayout;
      return { moved, after: v.y };
    },
    [move, asked, await page.evaluate(() => window.taktloft.view.viewState())],
  );
  await page.unroute("**/api/view*");
  await settle();
  return places;
};
for (const mode of ["page", "pages", "spread", "grid"]) {
  await choose(mode);
  for (const [move, asked, what] of [
    ["restore", "during", "a place that comes back while the systems are cut again stays"],
    ["restore", "after", "and one that came back just before"],
    ["wheel", "during", "scrolling while the systems are cut again isn't undone"],
  ]) {
    // In the middle of a system: a relayout alone would go to the top of one. Large enough to
    // have something to scroll to.
    await page.evaluate((y) => {
      const v = window.taktloft.view;
      v.setZoom(1);
      v.scrollTo(0, y);
    }, left.y - 6);
    const places = await during(move, asked);
    check(places.moved > 10 && Math.abs(places.after - places.moved) < 0.02, `${mode}: ${what}`, places);
  }
}

// Systems that get lower keep the bar in view, also with the view far down in one.
await choose("page");
const rooms = await page.evaluate(async () => {
  const v = window.taktloft.view;
  const room = v.trackRoom;
  const relayout = async (px) => {
    v.setTrackRoom(px);
    await new Promise((done) => setTimeout(done, 400));
    await v.settled();
  };
  await relayout(400);
  const k = v.systemOf(12);
  const high = v.systemHeight(k);
  v.scrollTo(0, v.systemTop(k) + 0.8 * high);
  const [bar] = v.visibleColumns();
  await relayout(0);
  const after = { bar: v.visibleColumns()[0], high: v.systemHeight(v.systemOf(bar)) };
  await relayout(room);
  return { bar, high, after };
});
check(rooms.after.high < rooms.high / 2 && rooms.after.bar === rooms.bar, "lower systems keep the bar in view", rooms);

console.log(failed ? `${failed} failed` : "all passed");
await browser.close();
process.exit(failed ? 1 : 0);
