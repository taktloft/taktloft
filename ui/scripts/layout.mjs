// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Desk and focus layouts, the track overview and the accent colour in a real browser: the layout switch,
// F7, the View menu entry, a panel key leaving the focus layout, the choice surviving a
// reload, the focus layout's track switcher and edit bar, the icon rail, the accent presets
// and a custom colour (with the WCAG checks of theme.ts), the theme button and the transport's
// display. Needs `tools/devserver` with the demo song.
//
//   node scripts/layout.mjs [URL]

import { launchBrowser, settingsTopic } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
// A clean start on the first load only; reloads keep what the page saved.
await context.addInitScript(() => {
  if (!sessionStorage.getItem("layout-test")) {
    localStorage.clear();
    sessionStorage.setItem("layout-test", "1");
  }
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));

const layout = () => page.evaluate(() => document.body.dataset.layout);
const visibleGroups = () =>
  page.evaluate(() => window.taktloft.dock.api.groups.filter((g) => g.api.location.type === "grid" && g.api.isVisible).length);
const shownTracks = () =>
  page.evaluate(() => window.taktloft.app.state.song.tracks.filter((t) => t.shown).map((t) => t.name).join());

// ---- The layouts ----------------------------------------------------------------------------

check((await layout()) === "desk", "starts in the Desk layout");
const deskGroups = await visibleGroups();
check(deskGroups > 1, `the Desk shows the panels (${deskGroups} groups)`);

// Focus | Desk | Studio; Studio is reserved for the recording mode (#537) and does nothing yet.
check(
  (await page.locator("#layout-switch button").evaluateAll((b) => b.map((e) => e.dataset.layout).join())) === "focus,desk,studio",
  "the switch shows Focus, Desk and Studio, in that order",
);
const studioButton = page.locator('#layout-switch [data-layout="studio"]');
check((await studioButton.getAttribute("aria-disabled")) === "true", "Studio is disabled");
check(/later/i.test((await studioButton.getAttribute("title")) ?? ""), "its tooltip hints at the future");
await studioButton.click({ force: true });
check((await layout()) === "desk", "clicking Studio changes nothing");
check((await studioButton.getAttribute("aria-checked")) === "false", "and doesn't select it");
await page.click('#layout-switch [data-layout="focus"]');
check((await layout()) === "focus", "the switch turns on the focus layout");
check((await visibleGroups()) === 1, "only the score is left");
check(await page.locator(".focus-edit").isVisible(), "the edit bar floats over the score");
check(await page.locator(".focus-tracks").isVisible(), "the track switcher floats over the score");
check(!(await page.locator("#rail").isVisible()), "the rail steps aside");
check(await page.locator("#play").isVisible(), "play stays");
check(!(await page.locator("#save").isVisible()), "saving steps aside");

await page.locator("#score").focus();
await page.keyboard.press("F7");
check((await layout()) === "desk", "F7 goes back to the Desk");
check((await visibleGroups()) === deskGroups, "every panel is back where it was");
await page.keyboard.press("F7");
check((await layout()) === "focus", "F7 turns on the focus layout");
await page.keyboard.press("F8");
check((await layout()) === "desk", "a panel key (F8) goes back to the Desk");
check(await page.evaluate(() => window.taktloft.dock.isVisible("mixer")), "and shows its panel");

await page.click('#layout-switch [data-layout="focus"]');
await page.waitForTimeout(400);
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
check((await layout()) === "focus", "the focus layout is remembered");
check((await visibleGroups()) === 1, "and the panels stay aside after a reload");

// Before #537 the full layout was saved as "studio": it opens as the Desk.
await page.evaluate(() => localStorage.setItem("layoutMode", "studio"));
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
check((await layout()) === "desk", 'a remembered "studio" opens the Desk');
await page.click('#layout-switch [data-layout="focus"]');
await page.waitForTimeout(400);

await page.click("#view-menu-button");
check((await page.locator('[data-action="focus-layout"]').getAttribute("aria-checked")) === "true", "the View menu ticks the focus layout");
await page.click('[data-action="focus-layout"]');
check((await layout()) === "desk", "the View menu goes back to the Desk");

// ---- The focus layout's floating bars --------------------------------------------------------

await page.keyboard.press("F7");
await page.locator(".focus-track", { hasText: "Bass" }).click();
await page.waitForFunction(() => window.taktloft.app.state.song.tracks.filter((t) => t.shown).length === 1, null, { timeout: 5000 });
check((await shownTracks()) === "Bass", "the track switcher shows only the bass");
await page.locator(".focus-track", { hasText: "All tracks" }).click();
await page.waitForFunction(() => window.taktloft.app.state.song.tracks.every((t) => t.shown), null, { timeout: 5000 });
check(true, "and every track again");

// The edit bar runs the palette's commands: a quarter on the first note.
await page.evaluate(() => {
  const v = window.taktloft.view;
  const first = v.beatsWithNotes()[0];
  v.setCursor(v.cursorOn(v.columns.get(first.column), first.beat, first.note.string));
});
// Counts the edits that reach the score (independent of what earlier tests left to undo).
await page.evaluate(() => {
  window.layoutEdits = 0;
  window.taktloft.editorApi.onChange(() => window.layoutEdits++);
});
await page.locator('.focus-edit [aria-label="Quarter note"]').click();
await page.waitForFunction(() => window.layoutEdits > 0, null, { timeout: 5000 }).catch(() => undefined);
check(await page.evaluate(() => window.layoutEdits > 0), "the edit bar's quarter note edits the score");
check(await page.evaluate(() => document.activeElement?.id === "score"), "and the keys stay with the score");
await page.keyboard.press("Control+z");
await page.keyboard.press("F7");

// ---- The rail --------------------------------------------------------------------------------

await page.click('#rail [data-panel="inspector"]');
check(!(await page.evaluate(() => window.taktloft.dock.api.getPanel("inspector") !== undefined)), "the rail hides the inspector");
check((await page.locator('#rail [data-panel="inspector"]').getAttribute("aria-pressed")) === "false", "and its button is off");
await page.click('#rail [data-panel="inspector"]');
check(await page.evaluate(() => window.taktloft.dock.isVisible("inspector")), "the rail shows it again");

// ---- The track overview ----------------------------------------------------------------------

await page.click('#rail [data-panel="overview"]');
await page.waitForSelector(".overview .ov-track");
const overview = await page.evaluate(() => fetch("api/overview").then((r) => r.json()));
check((await page.locator(".ov-track").count()) === overview.tracks.length, "the overview has a row per track");
const tiles = await page.evaluate(() => [...document.querySelectorAll(".ov-track")].map((r) => r.querySelectorAll(".ov-cell.filled").length));
check(tiles.join() === overview.tracks.map((t) => [...t.filled].filter((c) => c === "1").length).join(), "a tile for every bar a track plays");
{
  const cells = page.locator('.ov-track[data-track="3"] .ov-cells');
  const box = await cells.boundingBox();
  const head = await page.evaluate(() => document.querySelector(".ov-head").getBoundingClientRect().width);
  check(box.x + box.width > (await page.evaluate(() => document.querySelector(".overview").getBoundingClientRect().right)) - 12, `the grid stretches to the panel (${head.toFixed(0)} px heads)`);
  // The middle of bar 10's tile.
  const tile = await page.locator('.ov-track[data-track="3"] .ov-cell').nth(9).boundingBox();
  await page.mouse.click(tile.x + tile.width / 2, tile.y + tile.height / 2);
  await page.waitForFunction(() => window.taktloft.editorApi.cursorAt()?.bar === 9, null, { timeout: 5000 }).catch(() => undefined);
  const at = await page.evaluate(() => window.taktloft.editorApi.cursorAt());
  check(at?.track === 3 && at?.bar === 9, `a click on a bar puts the cursor there (${JSON.stringify(at)})`);
  check((await page.locator(".ov-cursor").count()) === 1, "and outlines it");
}
// Each track keeps its own colour (the demo's guitars and drums differ), whatever the accent.
const tileColours = await page.evaluate(() =>
  [0, 3].map((t) => getComputedStyle(document.querySelector(`.ov-track[data-track="${t}"] .ov-cell.filled`), "::before").backgroundColor),
);
check(tileColours[0] !== tileColours[1], `each track's tiles are in its own colour (${tileColours.join(" / ")})`);
await page.evaluate(() => {
  window.taktloft.app.set("playback", "status", { state: "playing", bar: 12, offset: 0, x: null });
  window.taktloft.app.set("meters", { tracks: [[0.5,0.5],[0.3,0.3],[0.7,0.7],[0.9,0.9]], rms:[[0.2,0.2],[0.1,0.1],[0.4,0.4],[0.2,0.2]], master: [0.6, 0.6] });
});
check((await page.locator(".ov-playing").count()) === 1, "a line marks the bar that plays");
check((await page.locator(".ov-head .track-meter").first().getAttribute("style")).includes("--level"), "each track has a level meter");
// A poll that falls between two audio blocks reads silence: the small meters of the overview
// and the track headers fall from the last peak then, they don't empty (#720).
const meterFills = await page.evaluate(() => {
  const read = () => [...document.querySelectorAll(".track-mix .track-meter")].map((el) => parseFloat(el.style.getPropertyValue("--level")));
  const feed = (peak) => window.taktloft.app.set("meters", { tracks: [peak, peak, peak, peak], master: [peak, peak] });
  feed(0.9);
  const lit = read();
  feed(0);
  const gap = read();
  feed(1);
  return { lit, gap, louder: read() };
});
check(meterFills.lit.length > 4, `the overview and the track headers have small meters (${meterFills.lit.length})`);
check(
  meterFills.gap.every((fill, i) => fill > meterFills.lit[i] - 5),
  `a reading of silence between two peaks doesn't empty them (${meterFills.lit[0]} -> ${meterFills.gap[0]} %)`,
);
check(meterFills.louder.every((fill, i) => fill > meterFills.gap[i]), "a louder peak shows at once");
await page.evaluate(() => window.taktloft.app.set("meters", { tracks: [0, 0, 0, 0], master: [0, 0] }));
const fell = await page
  .waitForFunction(() => [...document.querySelectorAll(".track-mix .track-meter")].every((el) => parseFloat(el.style.getPropertyValue("--level")) === 0), null, { timeout: 8000 })
  .then(() => true)
  .catch(() => false);
check(fell, "and in silence they fall to empty");
await page.evaluate(() => {
  window.taktloft.app.set("playback", "status", { state: "stopped" });
  window.taktloft.app.set("meters", null);
});
await page.keyboard.press("F9");

// ---- Accent colour and theme -----------------------------------------------------------------

const root = (name) => page.evaluate((n) => document.documentElement.style.getPropertyValue(n), name);
const red = await root("--primary");
check(red !== "", "the accent is applied on start");
await page.click("#settings");
await settingsTopic(page, "appearance");
check((await page.locator('[data-accent="red"]').getAttribute("aria-checked")) === "true", "red is the default accent");
await page.click('[data-accent="blue"]');
check((await root("--primary")) !== red, "blue changes the colours at once");
check((await page.evaluate(() => localStorage.getItem("accent"))) === "blue", "and is remembered");
await page.keyboard.press("ArrowRight");
check((await page.evaluate(() => localStorage.getItem("accent"))) === "purple", "the arrow keys move between the presets");
for (const pick of ["#ffe14d", "#00e5ff", "#808080", "#000000", "#ffffff"]) {
  await page.locator("#accent-picker").evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event("input", { bubbles: true }));
  }, pick);
  const worst = await page.evaluate(() => {
    const css = (n) => document.documentElement.style.getPropertyValue(n);
    const lum = (hex) => {
      const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
      return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    };
    const ratio = (a, b) => {
      const [x, y] = [lum(css(a)), lum(css(b))].sort((p, q) => q - p);
      return (x + 0.05) / (y + 0.05);
    };
    return Math.min(ratio("--on-primary", "--primary") / 4.5, ratio("--primary-text", "--bg1") / 4.5, ratio("--text", "--primary-soft") / 4.5, ratio("--primary", "--bg1") / 3);
  });
  check(worst >= 1, `custom accent ${pick}: text and controls stay readable (${worst.toFixed(2)})`);
}
check((await page.evaluate(() => localStorage.getItem("accent"))) === "#ffffff", "a custom colour is remembered");
// Every corner of the colour space, both themes: theme.ts's nine WCAG pairs.
const sweep = await page.evaluate(() => {
  const { tokens, contrastChecks, oklchHex } = window.taktloft.theme;
  let checks = 0;
  const failures = [];
  for (let h = 0; h < 360; h += 5)
    for (const l of [0.1, 0.3, 0.5, 0.7, 0.9, 0.98])
      for (const c of [0, 0.03, 0.08, 0.15, 0.25])
        for (const theme of ["dark", "light"]) {
          const pick = oklchHex(l, c, h);
          for (const k of contrastChecks(tokens(pick, theme))) {
            checks++;
            if (k.ratio < k.minimum) failures.push(`${pick} ${theme} ${k.name} ${k.ratio.toFixed(2)}`);
          }
        }
  return { checks, failures };
});
check(sweep.failures.length === 0, `${sweep.checks} contrast checks over the colour space pass${sweep.failures.length ? `: ${sweep.failures.slice(0, 5).join("; ")}` : ""}`);
await page.keyboard.press("Escape");

const theme = () => page.evaluate(() => document.documentElement.dataset.theme);
const before = await theme();
check(before === "dark", "the app opens dark on a fresh profile");
await page.click("#theme");
check((await theme()) !== before, "the theme button switches the theme");
check(await page.evaluate(() => window.taktloft.view.renderer.theme.name === (document.documentElement.dataset.theme === "paper" ? "light" : document.documentElement.dataset.theme)), "the score follows");

// ---- The transport's display -----------------------------------------------------------------

await page.waitForFunction(() => /\d/.test(document.querySelector(".lcd-tempo b")?.textContent ?? ""), null, { timeout: 5000 }).catch(() => undefined);
check(/^\d+$/.test(await page.locator(".lcd-tempo b").textContent()), "the display shows the tempo");
check(/minor|major/.test(await page.locator(".lcd-key b").textContent()), "and the key");

// ---- The track names beside the score (#95) --------------------------------------------------

await page.click('#layout-switch [data-layout="desk"]');
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
await page.waitForTimeout(500);
await page.evaluate(() => { const v = window.taktloft.view; v.scrollTo(v.x, 0); v.requestDraw(); });
await page.waitForTimeout(300);
const headers = () => page.evaluate(() => [...document.querySelectorAll(".track-header")].map((cell) => ({
  track: Number(cell.dataset.track),
  top: cell.getBoundingClientRect().top,
  bottom: cell.getBoundingClientRect().bottom,
  label: cell.querySelector(".track-header-label").getBoundingClientRect().top,
  name: cell.querySelector(".track-header-name")?.textContent ?? "",
})).sort((a, b) => a.top - b.top));
const scoreTop = await page.evaluate(() => document.getElementById("score").getBoundingClientRect().top);
const names = await headers();
check(names.length >= 2 && names[0].name === "Guitar 1" && names[1].name === "Guitar 2", `the column names the tracks (${names.map((h) => h.name).join(", ")})`);
const canvasLeft = await page.evaluate(() => {
  const canvas = document.getElementById("score").getBoundingClientRect();
  const column = document.querySelector(".track-headers").getBoundingClientRect();
  return Math.round(canvas.left - column.right);
});
check(Math.abs(canvasLeft) <= 1, "the score starts right of the column");
// Scroll down until a track's top is out of the view while its bottom is still in it (where
// that happens depends on the zoom: the scale was 8 px per staff space, now 6.4, #350).
let scrolled = [];
let cut;
for (const y of [20, 30, 40, 50, 60, 75, 90]) {
  await page.evaluate((y) => { const v = window.taktloft.view; v.scrollTo(v.x + 150, y); v.requestDraw(); }, y);
  await page.waitForTimeout(250);
  scrolled = await headers();
  cut = scrolled.find((h) => h.top < scoreTop && h.bottom > scoreTop + 60);
  if (cut) break;
}
check(cut !== undefined && Math.abs(cut.label - scoreTop - 6) <= 1, `a track whose top is scrolled out keeps its name at the top (${cut?.name})`);
check(scrolled.every((h) => h.label <= h.bottom - 66), "no name leaves its track");
// Under each name the track's mixer, as in the track overview (#571).
check((await page.locator(".track-header .track-header-mix .mix-toggle.mute").count()) === (await page.locator(".track-header").count()), "every name has its controls");
await page.locator(".track-header[data-track='0'] .mix-toggle.mute").first().click();
await page.waitForTimeout(300);
check(await page.evaluate(() => window.taktloft.app.state.mixer.tracks[0]?.mute === true), "M under a name mutes the track");
check((await page.locator('.ov-track[data-track="0"] .mix-toggle.mute').getAttribute("aria-pressed")) === "true", "and the track overview shows it");
await page.locator(".track-header[data-track='0'] .mix-toggle.mute").first().click();
await page.waitForTimeout(300);
await page.locator(".track-header[data-track='0'] .track-volume").first().dblclick();
await page.waitForTimeout(200);
check(await page.evaluate(() => window.taktloft.app.state.mixer.tracks[0]?.volume === 0), "a double-click on the volume sets 0 dB");
await page.locator(".track-header[data-track='0'] .track-volume").first().click({ button: "right" });
await page.waitForTimeout(200);
check((await page.locator(".value-editor").count()) === 1, "a right-click on the volume opens the window to type it");
await page.keyboard.press("Escape");
await page.waitForTimeout(200);
// The wheel over the names scrolls the score up and down, also in the horizontal view where
// the wheel over the score scrolls sideways; Shift inverts it (#604).
const wheelOver = async (shift = false) => {
  const box = await page.locator(".track-headers").boundingBox();
  await page.mouse.move(box.x + 20, box.y + box.height / 2);
  const before = await page.evaluate(() => [window.taktloft.view.x, window.taktloft.view.y]);
  if (shift) await page.keyboard.down("Shift");
  await page.mouse.wheel(0, 300);
  if (shift) await page.keyboard.up("Shift");
  await page.waitForTimeout(300);
  const after = await page.evaluate(() => [window.taktloft.view.x, window.taktloft.view.y]);
  return [after[0] - before[0], after[1] - before[1]];
};
// A low window, so that the horizontal view has room to scroll down.
await page.setViewportSize({ width: 1440, height: 420 });
await page.waitForTimeout(400);
await page.evaluate(() => { const v = window.taktloft.view; v.scrollTo(0, 0); v.requestDraw(); });
const [noSideways, downHere] = await wheelOver();
check(downHere > 0 && noSideways === 0, `the wheel over the names scrolls the horizontal view up and down (${noSideways}, ${downHere})`);
await page.evaluate(() => { const v = window.taktloft.view; v.scrollTo(0, 0); v.requestDraw(); });
const [sideways, noDown] = await wheelOver(true);
check(sideways > 0 && noDown === 0, `Shift+wheel over the names scrolls it sideways (${sideways}, ${noDown})`);
await page.setViewportSize({ width: 1440, height: 900 });
await page.waitForTimeout(400);
await page.evaluate(() => window.taktloft.view.setMode("page"));
await page.waitForTimeout(600);
const [, down] = await wheelOver();
check(down > 0, `and the page view down (${down})`);
await page.evaluate(() => window.taktloft.view.setMode("horizontal"));
await page.waitForTimeout(600);
// A track too short for its name and controls gets room below it, at any zoom.
await page.evaluate(() => window.taktloft.view.setZoom(0.5));
await page.waitForTimeout(800);
const zoomedOut = await headers();
check(zoomedOut.length >= 2 && zoomedOut.every((h) => h.bottom - h.top >= 66 + 12 - 1), `zoomed out, every track has room for its controls (${zoomedOut.map((h) => Math.round(h.bottom - h.top)).join(", ")})`);
await page.evaluate(() => window.taktloft.view.setZoom(1));
await page.waitForTimeout(800);
// The focus layout shows the same column: names and controls.
await page.click('#layout-switch [data-layout="focus"]');
await page.waitForTimeout(500);
check((await page.locator(".track-header-name").first().isVisible()) && (await page.locator(".track-header .mix-toggle.solo").first().isVisible()), "the focus layout shows the names and controls");
await page.click('#layout-switch [data-layout="desk"]');
await page.waitForTimeout(500);
await page.click("#view-menu-button");
await page.click('[data-action="track-headers"]');
await page.waitForTimeout(200);
check((await page.locator(".track-header").count()) === 0, "the View menu hides the names");
check(await page.evaluate(() => localStorage.getItem("trackHeaders") === "false"), "and it is remembered");
await page.click("#view-menu-button");
await page.click('[data-action="track-headers"]');
await page.waitForTimeout(200);
check((await page.locator(".track-header").count()) > 0, "and shows them again");
// A rebuilt layout makes a new score panel (#410): the names go with it, and the switch still works.
await page.evaluate(() => window.taktloft.dock.reset());
await page.waitForTimeout(800);
const inPanel = () => page.evaluate(() => document.getElementById("score").parentElement.contains(document.querySelector(".track-headers")));
check((await page.locator(".track-header").count()) > 0 && (await inPanel()), "the names are still beside the score after the layout is reset");
await page.click("#view-menu-button");
await page.click('[data-action="track-headers"]');
await page.waitForTimeout(200);
check((await page.locator(".track-header").count()) === 0, "and the View menu still hides them");
await page.click("#view-menu-button");
await page.click('[data-action="track-headers"]');
await page.waitForTimeout(200);
check((await page.locator(".track-header").count()) > 0 && (await inPanel()), "and shows them again");

check(errors.length === 0, `no errors on the page${errors.length ? `: ${errors.join("; ")}` : ""}`);
await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
