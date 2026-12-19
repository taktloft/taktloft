// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The compact layout (#647) in a real browser: the switch at 720×540 layout px (the window
// divided by the interface size), the top bar and the bottom bar, a panel as the sheet (open,
// one at a time, a second tap, Esc, the close button, the panel's key), dragging the sheet's
// edge, the ⋯ menu, and the Desk coming back as it was. Needs `tools/devserver` with the demo
// song.
//
//   node scripts/compact.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
await context.addInitScript(() => {
  if (!sessionStorage.getItem("compact-test")) {
    localStorage.clear();
    sessionStorage.setItem("compact-test", "1");
  }
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await page.waitForTimeout(300);

const compact = () => page.evaluate(() => document.body.dataset.compact === "true");
const desk = () =>
  page.evaluate(() =>
    window.taktloft.dock.api.groups
      .filter((g) => g.api.location.type === "grid" && g.api.isVisible)
      .map((g) => g.panels.map((p) => p.id).join("+"))
      .sort()
      .join(" | "),
  );
const sheet = () =>
  page.evaluate(() => {
    const s = document.getElementById("panel-sheet");
    const panels = [...(s?.querySelectorAll(".sheet-body > .tl-panel") ?? [])].map((p) => p.dataset.panel);
    return { open: s ? !s.hidden : false, label: s?.getAttribute("aria-label"), panels: panels.join(), height: s?.getBoundingClientRect().height ?? 0 };
  });
const pressed = () =>
  page.evaluate(() => [...document.querySelectorAll('#rail button[aria-pressed="true"]')].map((b) => b.dataset.panel).join());
const focusIn = (selector) => page.evaluate((s) => !!document.activeElement?.closest(s), selector);
const resize = async (width, height) => {
  await page.setViewportSize({ width, height });
  await page.waitForTimeout(250);
};

// ---- The switch ---------------------------------------------------------------------------

const deskBefore = await desk();
check(!(await compact()) && deskBefore.includes("overview"), `a large window shows the Desk (${deskBefore})`);
await resize(720, 540);
check(!(await compact()), "720×540 at 100 % is still the Desk");
await resize(719, 540);
check(await compact(), "719 px wide is the compact layout");
await resize(1440, 900);
check(!(await compact()), "a larger window brings the Desk back");
// --ui-zoom is the interface size times 0.9 (settings.ts, UI_BASE).
await page.evaluate(() => document.documentElement.style.setProperty("--ui-zoom", "1.8"));
await page.waitForTimeout(250);
check(await compact(), "1440×900 at 200 % (720×450 layout px) is the compact layout");
await page.evaluate(() => document.documentElement.style.setProperty("--ui-zoom", "0.9"));
await page.waitForTimeout(250);
check(!(await compact()), "and back at 100 %");

await resize(800, 500);
check(await compact(), "800×500 is the compact layout");
const bars = await page.evaluate(() => ({
  play: !!document.getElementById("play")?.closest("#titlebar"),
  lcd: getComputedStyle(document.getElementById("compact-lcd")).display !== "none",
  status: getComputedStyle(document.getElementById("statusbar")).display,
  rail: document.getElementById("rail").getBoundingClientRect(),
  labels: [...document.querySelectorAll("#rail .rail-label")].map((l) => l.textContent).join(","),
  groups: window.taktloft.dock.api.groups.filter((g) => g.api.location.type === "grid" && g.api.isVisible).length,
}));
check(bars.play && bars.lcd, "play, stop, bar and time are in the top bar");
check(bars.status === "none", "the status bar steps aside");
check(Math.abs(bars.rail.bottom - 500) < 2 && bars.rail.width > 700, `the rail is a bar at the bottom (${Math.round(bars.rail.top)}–${Math.round(bars.rail.bottom)})`);
check(bars.labels.includes("Tracks") && bars.labels.includes("Edit"), `its buttons have labels (${bars.labels})`);
check(bars.groups === 1, `the score fills the dock (${bars.groups} visible group)`);

// ---- Sheets ---------------------------------------------------------------------------------

await page.click('#rail button[data-panel="overview"]');
await page.waitForTimeout(200);
let s = await sheet();
check(s.open && s.panels === "overview" && s.label === "Track overview", `a tap opens the panel as the sheet (${JSON.stringify(s)})`);
check((await pressed()) === "overview", "its button is on");
check(await focusIn("#panel-sheet"), "the focus is in the sheet");
await page.click('#rail button[data-panel="mixer"]');
await page.waitForTimeout(200);
s = await sheet();
check(s.open && s.panels === "mixer" && (await pressed()) === "mixer", `another tap swaps the sheet: one at a time (${s.panels})`);
await page.click('#rail button[data-panel="mixer"]');
await page.waitForTimeout(200);
check(!(await sheet()).open && (await pressed()) === "", "a second tap closes it");
check(await focusIn("#score"), "the focus goes back to the score");

await page.click('#rail button[data-panel="inspector"]');
await page.waitForTimeout(200);
check((await sheet()).panels === "inspector", "the Edit panel opens");
await page.evaluate(() => document.querySelector("#panel-sheet .tl-panel").focus());
await page.keyboard.press("Escape");
await page.waitForTimeout(200);
check(!(await sheet()).open, "Esc in the sheet closes it");

await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("F9");
await page.waitForTimeout(200);
check((await sheet()).panels === "overview", "the panel's key (F9) opens its sheet");
await page.keyboard.press("F9");
await page.waitForTimeout(200);
check(!(await sheet()).open, "and closes it again");

// The edge: dragged up the sheet grows, the arrow keys move it too.
await page.click('#rail button[data-panel="overview"]');
await page.waitForTimeout(200);
const before = (await sheet()).height;
const edge = await page.locator("#panel-sheet .sheet-edge").boundingBox();
await page.mouse.move(edge.x + edge.width / 3, edge.y + edge.height / 2);
await page.mouse.down();
await page.mouse.move(edge.x + edge.width / 3, edge.y + edge.height / 2 - 60, { steps: 4 });
await page.mouse.up();
const dragged = (await sheet()).height;
check(dragged > before + 40, `dragging the edge up makes the sheet higher (${Math.round(before)} → ${Math.round(dragged)})`);
await page.focus("#panel-sheet .sheet-edge");
await page.keyboard.press("ArrowDown");
await page.keyboard.press("ArrowDown");
const lowered = (await sheet()).height;
check(lowered < dragged - 10, `the arrow keys move it too (${Math.round(dragged)} → ${Math.round(lowered)})`);
const role = await page.evaluate(() => {
  const e = document.querySelector("#panel-sheet .sheet-edge");
  return `${e.getAttribute("role")} ${e.getAttribute("aria-valuenow")}`;
});
check(/^separator \d+$/.test(role), `the edge is a separator with its value (${role})`);
await page.click("#panel-sheet .sheet-close");
await page.waitForTimeout(200);
check(!(await sheet()).open, "the close button closes the sheet");

// A panel that isn't on the Desk opens in the sheet and doesn't stay on the Desk.
await page.click('#rail button[data-panel="automation"]');
await page.waitForTimeout(250);
check((await sheet()).panels === "automation", "a panel the Desk doesn't show opens too");
await page.click('#rail button[data-panel="automation"]');
await page.waitForTimeout(250);
check(!(await page.evaluate(() => !!window.taktloft.dock.api.getPanel("automation"))), "closed, it is gone again");

// ---- ⋯ ----------------------------------------------------------------------------------------

await page.click("#more");
await page.waitForTimeout(150);
const menu = await page.evaluate(() => ({
  open: !document.getElementById("more-menu").hidden,
  expanded: document.getElementById("more").getAttribute("aria-expanded"),
  loop: !!document.getElementById("loop")?.closest("#more-menu") && document.getElementById("loop").getClientRects().length > 0,
  speed: !!document.getElementById("speed")?.closest("#more-menu"),
  theme: !!document.getElementById("theme")?.closest("#more-menu"),
}));
check(menu.open && menu.expanded === "true", "⋯ opens its menu");
check(menu.loop && menu.speed && menu.theme, "loop, speed and the theme are in it");
await page.keyboard.press("Escape");
await page.waitForTimeout(150);
check(await page.evaluate(() => document.getElementById("more-menu").hidden), "Esc closes it");

// ---- Back to the Desk ---------------------------------------------------------------------

// The mixer shares the track overview's area, behind it: it stays behind.
await page.click('#rail button[data-panel="mixer"]');
await page.waitForTimeout(200);
await resize(1440, 900);
await page.waitForTimeout(300);
check(!(await compact()) && !(await sheet()).open, "a larger window closes the sheet and brings the Desk back");
const deskAfter = await desk();
check(deskAfter === deskBefore, `the Desk is as it was (${deskAfter})`);
const home = await page.evaluate(() => ({
  play: !!document.getElementById("play")?.closest("#transport"),
  transport: !!document.getElementById("transport")?.closest("#toolbar") && !document.getElementById("transport").closest("#more-menu"),
  overview: !!document.querySelector('.dv-groupview [data-panel="overview"]'),
}));
check(home.play && home.transport, "play and the transport row are back in their place");
check(home.overview, "the track overview is back in front in its area");

check(errors.length === 0, `no script errors${errors.length ? `: ${errors.join("; ")}` : ""}`);
await browser.close();
process.exit(failed ? 1 : 0);
