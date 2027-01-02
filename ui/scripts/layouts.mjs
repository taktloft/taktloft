// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The default layout, the new 100 % and the layouts Taktloft remembers (#350):
//  - a fresh profile has the Edit panel on the left, the track overview at the bottom with the
//    mixer as its second tab, the interface at 100 % = 0.9 and the score at 100 % = 6.4 px per
//    staff space;
//  - sizes and zooms an older version stored are converted once, so everything looks as before;
//  - "Save layout as my default" keeps the panels, the interface size and the zoom, new songs
//    start with them, "Reset layout" brings them back and "Forget my default layout" ends it;
//  - a song comes back in the layout it was left in: switching between open songs, and opening
//    the same file again after its tab was closed (kept per user, not in the song).
// Needs `tools/devserver`.
//
//   node scripts/layouts.mjs [URL]
//
// On Windows, CHROMIUM can name Edge (msedge.exe), the engine of WebView2.

import { resolve } from "node:path";
import { fileChoosers, launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const fixture = resolve(import.meta.dirname, "../../crates/io-gp/tests/alphatab/gp/drum-tabs.gp");
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}

const errors = [];

/** A fresh browser profile, `seed` in its localStorage on the first load only. */
async function open(seed = {}, query = "?demo") {
  const context = await browser.newContext({ viewport: { width: 1500, height: 950 } });
  await context.addInitScript((seed) => {
    if (!sessionStorage.getItem("layouts-test")) {
      localStorage.clear();
      for (const [key, value] of Object.entries(seed)) localStorage.setItem(key, value);
      sessionStorage.setItem("layouts-test", "1");
    }
  }, seed);
  const page = await context.newPage();
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto(`${url}${query}`);
  await ready(page);
  return page;
}

async function ready(page) {
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
  await page.waitForFunction(() => document.querySelectorAll("#song-tabs [role=tab]").length > 0, null, { timeout: 10000 });
  await page.waitForTimeout(500);
}

const uiZoom = (page) => page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom").trim());
const zoomText = (page) => page.locator("#zoom-level").textContent();
const place = (page, id) => page.evaluate((id) => window.taktloft.dock.placeOf(id), id);
const stored = (page, key) => page.evaluate((key) => localStorage.getItem(key), key);
const tabs = (page) =>
  page.evaluate(() =>
    [...document.querySelectorAll("#song-tabs [role=tab]")].map((t) => ({
      id: t.dataset.song,
      name: t.querySelector(".song-tab-name").textContent,
      active: t.getAttribute("aria-selected") === "true",
    })),
  );

/** Clicks + for a new song and returns the tabs once its tab is there (the click doesn't wait
 * for it: reading the tabs at once can miss it on a slow machine). */
async function newSongTabs(page) {
  const before = (await tabs(page)).length;
  await page.locator("#new-song").click();
  await page.waitForFunction((n) => document.querySelectorAll("#song-tabs [role=tab]").length > n, before, { timeout: 10000 });
  return tabs(page);
}

/** Waits until the song `id` is in front with its first page drawn, and the layout is settled. */
async function inFront(page, id) {
  await page.waitForFunction(
    (id) => document.querySelector("#song-tabs [aria-selected=true]")?.dataset.song === id && window.taktloft.view.system !== null,
    id,
    { timeout: 10000 },
  );
  await page.waitForTimeout(700);
}

/** Waits for `count` tabs; if they don't come, says what the window shows (the status, a message). */
async function waitTabs(page, count) {
  await page.waitForFunction((n) => document.querySelectorAll("#song-tabs [role=tab]").length === n, count, { timeout: 10000 }).catch(async (error) => {
    console.log("tabs:", JSON.stringify(await tabs(page)));
    console.log("status:", await page.locator("#status").textContent().catch(() => "?"));
    console.log("message:", await page.evaluate(() => [...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")).catch(() => "?"));
    throw error;
  });
}

/** The keys go to the score, as after a click on it. */
const focusScore = (page) => page.evaluate(() => document.getElementById("score").focus());

/** A menu entry of the View menu. */
async function viewMenu(page, action) {
  await page.locator("#view-menu-button").click();
  await page.locator(`#view-menu [data-action="${action}"]`).click();
  await page.waitForTimeout(300);
}

// ---- A fresh profile: the new default layout and the new 100 % -------------------------------------

{
  const page = await open();
  check((await place(page, "inspector")) === "left", "the Edit panel is on the left");
  check((await place(page, "overview")) === "bottom" && (await place(page, "mixer")) === "bottom", "the track overview and the mixer are at the bottom");
  const bottom = await page.evaluate(() => {
    const api = window.taktloft.dock.api;
    const group = api.getPanel("overview").group;
    return { tabs: group.panels.map((p) => p.id), active: group.activePanel?.id, sameGroup: api.getPanel("mixer").group === group };
  });
  check(bottom.sameGroup && bottom.tabs.join() === "overview,mixer", "the mixer is the second tab after the track overview", bottom);
  check(bottom.active === "overview", "the track overview is the tab to see", bottom);
  check((await uiZoom(page)) === "0.9", `the interface at 100 % is 0.9 of the unscaled size (${await uiZoom(page)})`);
  check((await zoomText(page)).trim() === "100 %", `the score starts at 100 % (${await zoomText(page)})`);
  check(Math.abs((await page.evaluate(() => window.taktloft.view.scale)) - 6.4) < 1e-9, "100 % is 6.4 px per staff space");
  check((await stored(page, "sizeUnit")) === "2", "the sizes are marked as being in the new unit");
  await page.context().close();
}

// ---- What an older version stored is converted once --------------------------------------------------

{
  // 90 % interface and 100 % score were the old choices closest to the new defaults.
  const page = await open({ uiSize: "90", scoreSize: "100" });
  check((await uiZoom(page)) === "0.9", `an old interface size of 90 % is the new 100 % (${await uiZoom(page)})`);
  check((await stored(page, "uiSize")) === "100", "and is stored as 100");
  // (The zoom of the song in front comes from the host's view of it, not from this setting.)
  check((await page.evaluate(() => window.taktloft.app.state.ui.scoreSize)) === 125, "an old score size of 100 % is the new 125 %");
  await page.reload();
  await ready(page);
  check((await stored(page, "uiSize")) === "100" && (await stored(page, "scoreSize")) === "125", "it is converted once, not on every start");
  await page.context().close();
}
{
  const page = await open({ uiSize: "100", scoreSize: "50" });
  check((await uiZoom(page)) === "0.99", `an old 100 % interface is now 110 % (${await uiZoom(page)})`);
  check((await page.evaluate(() => window.taktloft.app.state.ui.scoreSize)) === 63, "an old 50 % score is now 63 %");
  await page.context().close();
}
{
  // A zoom a song was left in by an older version (the host keeps it for the next session).
  // Written once the page is gone: an open page sends its own view every second, over this one.
  const page = await open();
  await page.context().close();
  const old = { mode: "horizontal", zoom: 1, x: -2, y: 0, cursor: null, tracks: null };
  await fetch(`${url}api/view-state`, { method: "POST", body: JSON.stringify(old) });
  const again = await open({}, "");
  check(Math.abs((await again.evaluate(() => window.taktloft.view.zoom)) - 1.25) < 1e-9, "a saved view of an older version comes back at the same size (100 % -> 125 %)");
  await again.evaluate(async (view) => fetch("/api/view-state", { method: "POST", body: JSON.stringify(view) }), { ...old, format: 2, zoom: 1.5 });
  await again.context().close();
  const newer = await open({}, "");
  check(Math.abs((await newer.evaluate(() => window.taktloft.view.zoom)) - 1.5) < 1e-9, "a saved view of this version is taken as it is");
  await newer.context().close();
}

// ---- The personal default -------------------------------------------------------------------------------

{
  const page = await open();
  const setSize = (percent) => page.evaluate((p) => window.taktloft.settings.setSetting("uiSize", p), percent);
  check((await page.locator('#view-menu-button').count()) === 1, "the View menu is there");
  await page.locator("#view-menu-button").click();
  check((await page.locator('#view-menu [data-action="save-default"]').count()) === 1, "the View menu offers to save the layout as the default");
  check((await page.locator('#view-menu [data-action="forget-default"]').count()) === 0, "but not to forget a default that isn't there");
  await page.keyboard.press("Escape");

  // A layout of one's own: the Edit panel on the right, a larger interface, the score zoomed.
  await page.evaluate(() => window.taktloft.dock.moveTo("inspector", "right"));
  await setSize(110);
  await page.evaluate(() => window.taktloft.view.setZoom(1.5));
  await page.waitForTimeout(500);
  await viewMenu(page, "save-default");
  const saved = JSON.parse((await stored(page, "layoutDefault")) ?? "null");
  check(saved !== null && saved.uiSize === 110 && Math.abs(saved.zoom - 1.5) < 1e-9 && saved.dock?.panels?.inspector, "the default keeps the panels, the interface size and the zoom", saved && { uiSize: saved.uiSize, zoom: saved.zoom });
  check((await stored(page, "scoreSize")) === "150", "and 150 % is the zoom songs start with");
  await page.locator("#view-menu-button").click();
  check((await page.locator('#view-menu [data-action="forget-default"]').count()) === 1, "the menu offers to forget it now");
  await page.keyboard.press("Escape");

  // Somewhere else, then "Reset layout" brings the default back.
  await page.evaluate(() => window.taktloft.dock.reset());
  await setSize(100);
  await page.evaluate(() => window.taktloft.view.setZoom(1));
  await page.waitForTimeout(300);
  check((await place(page, "inspector")) === "left" && (await uiZoom(page)) === "0.9", "(the layout was changed)");
  await viewMenu(page, "reset");
  check((await place(page, "inspector")) === "right", "Reset layout brings back the panels of the default");
  check((await uiZoom(page)) === "0.99", `and its interface size (${await uiZoom(page)})`);
  check((await zoomText(page)).trim() === "150 %", `and its zoom (${await zoomText(page)})`);

  // A new song starts with the default, whatever the window shows now.
  await page.evaluate(() => window.taktloft.dock.reset());
  await setSize(100);
  await page.waitForTimeout(300);
  const list = await newSongTabs(page);
  await inFront(page, list[list.length - 1].id);
  check((await place(page, "inspector")) === "right", "a new song starts with the panels of the default");
  check((await uiZoom(page)) === "0.99" && (await zoomText(page)).trim() === "150 %", `and its interface size and zoom (${await uiZoom(page)}, ${await zoomText(page)})`);

  // Forgetting it: Taktloft's own defaults.
  await viewMenu(page, "forget-default");
  check((await stored(page, "layoutDefault")) === null, "forgetting removes the default");
  check((await place(page, "inspector")) === "left" && (await uiZoom(page)) === "0.9" && (await zoomText(page)).trim() === "100 %", "and brings back the panels, size and zoom Taktloft starts with");
  const more = await newSongTabs(page);
  await inFront(page, more[more.length - 1].id);
  check((await place(page, "inspector")) === "left", "a new song stays with them");
  await page.context().close();
}

// ---- The layout of each song ------------------------------------------------------------------------------

{
  // Only the demo stays open (the sections before added songs to the server's window).
  const setup = await open();
  const all = await tabs(setup);
  await setup.evaluate(async ([keep, others]) => {
    await fetch(`/api/songs/switch?id=${keep}`, { method: "POST" });
    for (const id of others) await fetch(`/api/songs/close?id=${id}&discard=1`, { method: "POST" });
  }, [all[0].id, all.slice(1).map((t) => t.id)]);
  await setup.context().close();
  const page = await open();
  const choosers = fileChoosers(page);
  check((await tabs(page)).length === 1, "(one song is open)", await tabs(page));
  const demo = (await tabs(page))[0].id;
  // An untouched demo would give its tab to the file: change something in it.
  await page.evaluate(() => {
    const v = window.taktloft.view;
    v.setCursor(v.endSlot(v.columns.get(0), 0, 0, 0));
  });
  await focusScore(page);
  await page.keyboard.press("5");
  await page.waitForFunction(() => window.taktloft.view.dirty, null, { timeout: 5000 });
  await page.waitForTimeout(300);
  await focusScore(page);
  const chooser = choosers.next();
  await page.keyboard.press("Control+o");
  await (await chooser).setFiles(fixture);
  await waitTabs(page, 2);
  const file = (await tabs(page)).find((t) => t.id !== demo).id;
  await inFront(page, file);
  check((await place(page, "inspector")) === "left", "a song opened for the first time has the layout the window has");

  // Its own layout: the Edit panel on the right, the mixer and overview apart, zoomed.
  await page.evaluate(() => {
    window.taktloft.dock.moveTo("inspector", "right");
    window.taktloft.view.setZoom(2);
  });
  await page.waitForTimeout(800);
  const songs = JSON.parse((await stored(page, "songLayouts")) ?? "{}");
  const keys = Object.keys(songs);
  check(keys.length === 1 && keys[0].endsWith("drum-tabs.gp"), "the layout is kept by the song's file", keys);
  check(songs[keys[0]]?.dock?.panels?.inspector !== undefined, "with its panels");

  // The other song keeps its own layout while this one is open.
  await focusScore(page);
  await page.keyboard.press("Control+PageUp");
  await inFront(page, demo);
  check((await place(page, "inspector")) === "left", "switching back to the first song brings its layout back");
  await page.keyboard.press("Control+PageDown");
  await inFront(page, file);
  check((await place(page, "inspector")) === "right", "and to the second one, its own");

  // Closing the tab and opening the file again.
  await page.keyboard.press("Control+w");
  await inFront(page, demo);
  check((await tabs(page)).length === 1 && (await place(page, "inspector")) === "left", "closing the tab leaves the other song in its layout");
  await focusScore(page);
  const again = choosers.next();
  await page.keyboard.press("Control+o");
  await (await again).setFiles(fixture);
  await waitTabs(page, 2);
  await inFront(page, (await tabs(page)).find((t) => t.id !== demo).id);
  check((await place(page, "inspector")) === "right", "the file opened again has the layout it was left in");
  check(Math.abs((await page.evaluate(() => window.taktloft.view.zoom)) - 2) < 1e-9, "and its zoom", await page.evaluate(() => window.taktloft.view.zoom));

  // The focus layout is a choice of its own: switching songs doesn't end it.
  await page.keyboard.press("F7");
  await page.waitForTimeout(400);
  check(await page.evaluate(() => document.body.dataset.layout === "focus"), "(the focus layout is on)");
  await page.keyboard.press("Control+PageUp");
  await inFront(page, demo);
  check(await page.evaluate(() => document.body.dataset.layout === "focus"), "switching songs keeps the focus layout");
  await page.keyboard.press("F7");
  await page.waitForTimeout(400);
  check((await place(page, "inspector")) === "left", "and the panels of the song are there when it ends");

  // The songs are not in the song file's world: nothing of this is a setting of the song.
  const kept = JSON.parse((await stored(page, "songLayouts")) ?? "{}");
  check(Object.keys(kept).length === 1, "only songs with a file are kept", Object.keys(kept));
  await page.context().close();
}

// ---- The panel titles follow the language, not the layout that was saved (#694) ------------------------

{
  const page = await open({ language: "en" });
  // The panels' titles by id, sorted (a restored layout lists the panels in its own order).
  const titles = (page) =>
    page.evaluate(() => Object.fromEntries(window.taktloft.dock.api.panels.map((p) => [p.id, p.title]).sort(([a], [b]) => a.localeCompare(b))));
  /** Writes `title` over every panel title of a serialized layout. */
  const retitled = (dock, title) => ({ ...dock, panels: Object.fromEntries(Object.entries(dock.panels).map(([id, p]) => [id, { ...p, title }])) });
  const english = await titles(page);
  check(english.inspector === "Edit" && english.overview === "Track overview", "the panels are in English", english);

  // A window layout saved while the interface was German, started in English.
  const saved = JSON.parse(await stored(page, "layout"));
  saved.dock = retitled(saved.dock, "Bearbeiten");
  await page.evaluate((text) => localStorage.setItem("layout", text), JSON.stringify(saved));
  await page.reload();
  await ready(page);
  const restored = await titles(page);
  check(JSON.stringify(restored) === JSON.stringify(english), "a saved window layout with German titles shows the English ones", restored);
  const tab = await page.locator(".dv-tab", { hasText: "Track overview" }).count();
  check(tab > 0, "and the tabs show them", tab);

  // A layout applied later (a personal default, a song's): same.
  await page.evaluate((dock) => window.taktloft.dock.applyLayout(dock), retitled(await page.evaluate(() => window.taktloft.dock.layout()), "Spurübersicht"));
  await page.waitForTimeout(300);
  const applied = await titles(page);
  check(JSON.stringify(applied) === JSON.stringify(english), "a layout applied with German titles shows the English ones", applied);

  // And the other way round: German.
  await page.evaluate(() => localStorage.setItem("language", "de"));
  const german = JSON.parse(await stored(page, "layout"));
  german.dock = retitled(german.dock, "Overview");
  await page.evaluate((text) => localStorage.setItem("layout", text), JSON.stringify(german));
  await page.reload();
  await ready(page);
  const inGerman = await titles(page);
  check(inGerman.inspector === "Bearbeiten" && inGerman.overview === "Spurübersicht", "in German the titles are German", inGerman);
  await page.context().close();
}

check(errors.length === 0, "no script errors", errors);
console.log(failed === 0 ? "all checks passed" : `${failed} check(s) failed`);
await browser.close();
process.exit(failed === 0 ? 0 : 1);
