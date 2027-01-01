// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The panel shell in a real browser (M2 UI shell): docking to every edge (with the View menu
// and with the mouse), the score refusing tabs on its centre, resizing, the saved layout,
// reset, pop-out windows (the same Solid code that runs in the desktop app), theme in the
// pop-out, and the function keys. Needs `tools/devserver` with the demo song.
//
//   node scripts/panels.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
// A clean start on the first load only; reloads keep what the page saved.
await context.addInitScript(() => {
  if (!sessionStorage.getItem("panels-test")) {
    localStorage.clear();
    sessionStorage.setItem("panels-test", "1");
  }
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await page.waitForTimeout(500);
// The server keeps which tracks are shown between runs: start with all of them.
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));

const box = async (selector, p = page) => {
  const b = await p.locator(selector).first().boundingBox();
  return b;
};
const settle = (ms = 400) => page.waitForTimeout(ms);
const panelBox = (id) => box(`.tl-panel[data-panel="${id}"]`);

/** Opens the View menu with the keyboard and picks the item that matches `selector`. */
async function pickFromMenu(selector, p = page) {
  await p.locator("#view-menu-button").focus();
  await p.keyboard.press("Enter");
  await p.waitForSelector("#view-menu");
  for (let k = 0; k < 20; k++) {
    const match = await p.evaluate((s) => document.activeElement?.matches(s) ?? false, selector);
    if (match) break;
    await p.keyboard.press("ArrowDown");
  }
  await p.keyboard.press("Enter");
  await settle();
}

const savedLayout = () => page.evaluate(() => JSON.parse(localStorage.getItem("layout") ?? "null"));

// ---- 1. The default layout ------------------------------------------------------------------

let tracks = await panelBox("inspector");
let score = await panelBox("score");
check(tracks && score && tracks.x + tracks.width <= score.x + 2, "the Edit panel is left of the score (#350)");
check(
  await page.evaluate(() => {
    const top = (id) => window.taktloft.dock.api.getPanel(id).group.element.getBoundingClientRect().top;
    return Math.abs(top("inspector") - top("score")) < 3;
  }),
  "panel and score start at the same height",
);
check((await page.locator("#score").evaluate((c) => c.closest(".tl-panel")?.dataset.panel)) === "score", "the canvas is in the score panel");
check((await page.locator("#score").getAttribute("id")) === "score", "the canvas keeps its id");
check((await page.locator('.dv-tab:has-text("Edit")').count()) === 1, "the Edit panel has a tab");
check((await page.evaluate(() => window.taktloft.dock.api.getPanel("palette"))) === undefined, "there is no separate edit palette (issue #99)");
check(await page.evaluate(() => window.taktloft.dock.api.getPanel("score").group.header.hidden), "the score has no tab header");

// ---- The mixer panel ----------------------------------------------------------------------

{
  // The track overview is the tab to see at the bottom, the mixer is the second one (#350).
  check(
    await page.evaluate(() => {
      const api = window.taktloft.dock.api;
      const group = api.getPanel("overview").group;
      return group === api.getPanel("mixer").group && group.activePanel?.id === "overview";
    }),
    "the overview is the first tab at the bottom, with the mixer behind it",
  );
  await page.evaluate(() => window.taktloft.dock.show("mixer"));
  await settle();
  const mixer = await panelBox("mixer");
  score = await panelBox("score");
  check(mixer && mixer.y >= score.y + score.height - 2, "the mixer is at the bottom");
  const trackCount = await page.evaluate(() => window.taktloft.app.state.song.tracks.length);
  check((await page.locator(".channel-strip.track-strip").count()) === trackCount, `one strip per track (${trackCount})`);
  check((await page.locator(".channel-strip.master-strip").count()) === 1, "and a master strip");
  check((await page.locator(".meter:has(.meter-peak.quiet)").count()) === (await page.locator(".channel-strip").count()), "all strips start with a silent peak");
  const api = async () => (await (await page.request.get(new URL("api/mixer", url).href)).json());
  const strip = page.locator('.channel-strip[data-track="0"]');
  const fader = strip.getByRole("slider", { name: "Volume fader" });
  await fader.focus();
  await page.keyboard.press("End");
  await settle(200);
  check((await fader.getAttribute("aria-valuetext")) === "−∞ dB", "End puts the fader at minus infinity");
  check((await api()).tracks[0].volume === -100, "the engine has the silent end stop");
  await page.keyboard.press("Home");
  await settle(200);
  check((await fader.getAttribute("aria-valuetext")) === "+10.0 dB" && (await api()).tracks[0].volume === 10, "Home puts it at +10 dB");
  await page.keyboard.press("ArrowDown");
  await settle(200);
  check(Math.abs((await api()).tracks[0].volume - 9.5) < 0.01, "Arrow down is half a decibel");
  await page.keyboard.press("PageDown");
  await settle(200);
  check(Math.abs((await api()).tracks[0].volume - 6.5) < 0.01, "Page down is three decibels");
  await strip.locator(".db-readout").click();
  await page.keyboard.type("-60");
  await page.keyboard.press("Enter");
  await settle(200);
  check((await api()).tracks[0].volume === -60 && await strip.locator(".db-readout").innerText() === "−60.0 dB", "−60 dB is a finite gain");
  await strip.locator(".db-readout").click();
  await page.keyboard.type("-3.5");
  await page.keyboard.press("Enter");
  await settle(200);
  check(Math.abs((await api()).tracks[0].volume + 3.5) < 0.01, "a typed -3.5 dB is applied");
  check((await strip.locator(".db-readout").textContent()) === "−3.5 dB", "and shown");
  const knob = strip.getByRole("slider", { name: "Pan" });
  await knob.click({ button: "right" });
  await page.locator(".value-editor input").fill("30 L");
  await page.keyboard.press("Enter");
  await settle(200);
  check((await knob.getAttribute("aria-valuetext")) === "30 left" && Math.abs((await api()).tracks[0].pan + 0.3) < 0.001, "a right-click on the pan knob takes a typed value");
  await knob.focus();
  await page.keyboard.press("Delete");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await settle(200);
  check(Math.abs((await api()).tracks[0].pan - 0.1) < 0.01 && (await knob.getAttribute("aria-valuetext")) === "10 right", "the pan knob's arrow keys move it by 5 %");
  await page.keyboard.press("Delete");
  await settle(200);
  check((await api()).tracks[0].pan === 0, "Delete centres the knob");
  await strip.locator(".mix-toggle.mute").click();
  await strip.locator(".mix-toggle.solo").click();
  await settle(200);
  check(
    (await api()).tracks[0].mute === true && (await api()).tracks[0].solo === true &&
      (await strip.locator(".mix-toggle.mute").getAttribute("aria-pressed")) === "true",
    "M and S follow the engine",
  );
  await strip.locator(".mix-toggle.mute").click();
  await strip.locator(".mix-toggle.solo").click();
  await fader.dblclick();
  await settle(200);
  check((await api()).tracks[0].volume === 0 && (await api()).tracks[0].mute === false, "a double-click resets the fader; M and S are off again");
  await strip.locator(".scribble").click();
  check(await page.evaluate(() => window.taktloft.app.state.selection.track === 0), "the scribble strip selects the track");
}

// ---- Meters: fed by the engine's levels (here a made-up frame) ---------------------------------

{
  const count = await page.evaluate(() => window.taktloft.app.state.song.tracks.length);
  await page.evaluate((count) => window.taktloft.app.set("meters", { tracks: Array(count).fill([0.5, 0.25]), master: [0.7, 1.2] }), count);
  await settle(300);
  check((await page.locator(".mixer .meter-canvas").count()) === count + 1, "a meter per track and one for the master appear when levels arrive");
  check((await page.locator(".master-strip .clip-led.on").count()) === 1, "a master peak above full scale lights the clip LED");
  check((await page.locator(".track-strip .clip-led.on").count()) === 0, "and no track's");
  check((await page.locator(".track-strip .meter-peak").first().innerText()) === "−6.0", "the track reads sample peak in dBFS");
  check((await page.locator(".master-strip .meter-peak.hot").innerText()) === "+1.6", "the master reads the higher of its two sides");
  // The meter column draws something (not an empty canvas).
  const drawn = await page.locator(".track-strip .meter-canvas").first().evaluate((c) => {
    const data = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
    let lit = 0;
    for (let i = 3; i < data.length; i += 4) if (data[i] > 0) lit++;
    return lit;
  });
  check(drawn > 0, "the meter canvas is drawn");
  const clip = page.locator(".master-strip .clip-led");
  const lights = () => clip.locator("i").evaluateAll((els) => els.map((e) => e.classList.contains("on")).join());
  check((await lights()) === "false,true", "only the right side clips", await lights());
  await page.evaluate(() => window.taktloft.app.set("meters", "master", [1.1, 0]));
  check((await lights()) === "true,true", "both clips are held", await lights());
  await clip.click();
  check((await lights()) === "false,false" && (await clip.isDisabled()), "clicking the clip LED clears it", await lights());
  await page.evaluate(() => window.taktloft.app.set("meters", null));
  await settle(200);
  check(await page.locator(".master-strip .meter-peak").last().innerText() === "+1.6", "peak is held after playback");
  await page.waitForSelector(".master-strip .meter-peak.quiet", { timeout: 3000 });
  check(await page.locator(".master-strip .meter-peak").last().innerText() === "−∞", "peak returns to silence");
}

// ---- 2. Dock to every edge with the View menu -----------------------------------------------

await page.evaluate(() => window.taktloft.dock.focusPanel("inspector"));
await settle(200);
const focusedInPanel = () =>
  page.evaluate(() => document.activeElement?.closest?.('.tl-panel[data-panel="inspector"]') !== null && document.activeElement?.closest?.(".tl-panel") !== null);
check(await focusedInPanel(), "the Edit panel can have the focus");
const relative = async (edge) => {
  const t = await panelBox("inspector");
  const s = await panelBox("score");
  if (edge === "right") return t.x >= s.x + s.width - 2;
  if (edge === "left") return t.x + t.width <= s.x + 2;
  if (edge === "bottom") return t.y >= s.y + s.height - 2;
  return t.y + t.height <= s.y + 2;
};
for (const edge of ["left", "bottom", "top", "right"]) {
  await pickFromMenu(`[data-move="${edge}"]`);
  check(await relative(edge), `the View menu moves the panel to the ${edge}`);
  score = await panelBox("score");
  // 120 px: at 1280 × 800 with the Edit panel (300 px) on top and the mixer below, the Desk
  // layout's two-row header (title bar and transport, 79 px) leaves the score about 137 px.
  check(score.width > 300 && score.height > 120, `the score keeps its size with the panel at the ${edge} (${score.width.toFixed(0)} × ${score.height.toFixed(0)})`);
}
const canvasOk = await page.evaluate(() => {
  const c = document.getElementById("score");
  return c.clientWidth > 300 && window.taktloft.view.canvas === c;
});
check(canvasOk, "the canvas is the same element after the moves and has a size");

// A real drag: the tab onto the right edge of the score.
{
  await pickFromMenu('[data-move="left"]');
  const tab = await box('.dv-tab:has-text("Edit")');
  const s = await panelBox("score");
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(tab.x + tab.width / 2 + 20, tab.y + 20, { steps: 4 });
  await page.mouse.move(s.x + s.width - 30, s.y + s.height / 2, { steps: 12 });
  await page.waitForTimeout(250);
  await page.mouse.up();
  await settle();
  check(await relative("right"), "dragging the tab onto the score's right edge docks it there");
}

// ---- 3. Nothing is dropped onto the score's centre ------------------------------------------

{
  const before = await page.evaluate(() => window.taktloft.dock.api.groups.length);
  const tab = await box('.dv-tab:has-text("Edit")');
  const s = await panelBox("score");
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(tab.x + tab.width / 2 - 20, tab.y + 20, { steps: 4 });
  await page.mouse.move(s.x + s.width / 2, s.y + s.height / 2, { steps: 12 });
  await page.waitForTimeout(250);
  await page.mouse.up();
  await settle();
  const after = await page.evaluate(() => ({
    groups: window.taktloft.dock.api.groups.length,
    same: window.taktloft.dock.api.getPanel("inspector").group.id === window.taktloft.dock.api.getPanel("score").group.id,
  }));
  check(!after.same && after.groups === before, "dropping on the score's centre is refused (no tab)");
  check(await relative("right"), "the panel stays where it was");
}

// ---- 4. Resize ------------------------------------------------------------------------------

await pickFromMenu('[data-move="left"]');
{
  const t0 = await panelBox("inspector");
  const w0 = await page.evaluate(() => document.getElementById("score").clientWidth);
  const sashes = await page.locator(".dv-sash").all();
  let sash = null;
  for (const candidate of sashes) {
    const b = await candidate.boundingBox();
    if (b && b.width < 12 && b.height > 200 && Math.abs(b.x + b.width / 2 - (t0.x + t0.width)) < 8) sash = b;
  }
  check(sash !== null, "there is a sash between the panel and the score");
  if (sash) {
    await page.mouse.move(sash.x + sash.width / 2, sash.y + sash.height / 2);
    await page.mouse.down();
    await page.mouse.move(sash.x + sash.width / 2 + 40, sash.y + sash.height / 2, { steps: 5 });
    await page.mouse.move(sash.x + sash.width / 2 + 80, sash.y + sash.height / 2, { steps: 5 });
    await page.mouse.up();
    await settle();
    const t1 = await panelBox("inspector");
    const w1 = await page.evaluate(() => document.getElementById("score").clientWidth);
    check(Math.abs(t1.width - t0.width - 80) <= 6, `dragging the sash by 80 px widens the panel (${t0.width.toFixed(0)} -> ${t1.width.toFixed(0)})`);
    check(w1 < w0 - 60, `the canvas follows (${w0} -> ${w1} px)`);
  }
}

// ---- 5. The layout is remembered ------------------------------------------------------------

await settle(600);
const widthBefore = (await panelBox("inspector")).width;
check((await savedLayout())?.version === 4, "the layout is saved in localStorage");
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
await settle(600);
{
  const t = await panelBox("inspector");
  const s = await panelBox("score");
  check(t.x + t.width <= s.x + 2 && Math.abs(t.width - widthBefore) <= 2, "after a reload the panel is where and as wide as it was");
}

// ---- 6. Reset the layout --------------------------------------------------------------------

await pickFromMenu('[data-move="bottom"]');
await pickFromMenu('[data-action="reset"]');
await settle(600);
{
  const t = await panelBox("inspector");
  const s = await panelBox("score");
  // At the left of the score (#350), at its default width (300 px at the interface size 100 % = 0.9).
  const zoom = Number(await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")));
  check(Math.abs(t.width - 300 * zoom) <= 3 && t.x + t.width <= s.x + 2, `Reset layout brings the default back (${t.width.toFixed(0)} px wide)`);
  check((await page.evaluate(() => [...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | "))).includes("default places"), "a message says the layout was reset");
  check((await savedLayout()) !== null, "the layout key is written again");
}

// ---- 9. Keys: F9 hides and shows, Esc leaves, Ctrl+F6 cycles --------------------------------

await page.locator("#score").focus();
await page.keyboard.press("F6");
await settle(300);
check((await page.locator('.tl-panel[data-panel="inspector"]').count()) === 0, "F6 with the panel shown but not focused hides it (#962)");
await page.keyboard.press("F6");
await settle(300);
check(await focusedInPanel(), "F6 shows it and focuses it");
await page.keyboard.press("Escape");
check(await page.evaluate(() => document.activeElement?.id === "score"), "Esc in the panel returns to the score");
await page.evaluate(() => window.taktloft.dock.focusPanel("inspector"));
await settle(200);
await page.keyboard.press("F6");
await settle(300);
check((await page.locator('.tl-panel[data-panel="inspector"]').count()) === 0, "F6 with the panel focused hides it");
check(await page.evaluate(() => document.activeElement?.id === "score"), "the focus goes back to the score");
await page.keyboard.press("F2");
await settle(300);
check((await panelBox("inspector"))?.x <= (await panelBox("score")).x, "F2 shows it again where it was");
check(await focusedInPanel(), "and focuses it");
check(await page.evaluate(() => document.querySelector('.edit-tabs [aria-selected="true"]')?.dataset.tab === "note"), "on the Note tab");
await page.keyboard.press("Shift+F3");
await settle(200);
check(await page.evaluate(() => document.querySelector('.edit-tabs [aria-selected="true"]')?.dataset.tab === "track"), "Shift+F3 shows the Track tab");
await page.keyboard.press("Shift+F2");
await settle(200);
check(await page.evaluate(() => document.querySelector('.edit-tabs [aria-selected="true"]')?.dataset.tab === "bar"), "Shift+F2 the Bar tab");
await page.keyboard.press("Shift+F1");
await settle(200);
check(await page.evaluate(() => document.querySelector('.edit-tabs [aria-selected="true"]')?.dataset.tab === "note"), "Shift+F1 the Note tab");
await page.keyboard.press("Control+F6");
check(await page.evaluate(() => document.activeElement?.closest?.('.tl-panel[data-panel="overview"]') !== null), "Ctrl+F6 goes on to the track overview (the tab to see at the bottom)");
await page.keyboard.press("Control+F6");
check(await page.evaluate(() => document.activeElement?.id === "score"), "Ctrl+F6 goes on to the score");
await page.keyboard.press("Control+F6");
check(await focusedInPanel(), "Ctrl+F6 goes round to the first panel");
await page.keyboard.press("Control+Shift+F6");
check(await page.evaluate(() => document.activeElement?.id === "score"), "Ctrl+Shift+F6 goes back");


// ---- The GP8-like default layout and the inspector -------------------------------------------

await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);
{
  const inspector = await panelBox("inspector");
  const overview = await panelBox("overview");
  const score = await panelBox("score");
  const toolbar = await box("#toolbar");
  const dock = await box("#dock");
  check(inspector.x + inspector.width <= score.x + 2, "default layout: the Edit panel left (#350)");
  check(overview.y >= score.y + score.height - 2, "default layout: track overview bottom");
  check(toolbar.y + toolbar.height <= dock.y + 1, "default layout: toolbar above the dock");
  check(score.width >= 600, `the score is ${score.width.toFixed(0)} px wide at 1280x800 (at least 600)`);
  check(score.x - (inspector.x + inspector.width) < 140, "the score starts at the Edit panel's right (only the track names before it)");
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await page.locator(".note-tab .palette-group").first().waitFor({ timeout: 5000 }).catch(() => {});
  check((await page.locator(".note-tab .palette-group").count()) >= 4, "the Note tab shows its groups of edit tiles");

  // Tab: the track overview onto the Edit panel's group.
  const tab = await box('.dv-tab:has-text("Track overview")');
  const target = await page.evaluate(() => {
    const r = window.taktloft.dock.api.getPanel("inspector").group.element.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  });
  await page.mouse.move(tab.x + tab.width / 2, tab.y + tab.height / 2);
  await page.mouse.down();
  await page.mouse.move(tab.x + tab.width / 2 + 20, tab.y + 20, { steps: 4 });
  await page.mouse.move(target.x, target.y, { steps: 14 });
  await page.waitForTimeout(250);
  await page.mouse.up();
  await settle();
  const joined = await page.evaluate(() => {
    const api = window.taktloft.dock.api;
    const p = api.getPanel("overview");
    const i = api.getPanel("inspector");
    return { same: p.group.id === i.group.id, active: api.activePanel?.id, tabs: p.group.panels.length };
  });
  check(joined.same && joined.tabs === 2, "dropping the overview on the Edit panel's centre makes two tabs in one group");
  check(joined.active === "overview", "the dropped panel is the active tab");
}
await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);

// The function keys: show and focus, hide, show again, for each panel.
for (const [key, id] of [["F2", "inspector"], ["F6", "inspector"], ["F8", "mixer"]]) {
  await page.evaluate((id) => window.taktloft.dock.hide(id), id);
  await page.locator("#score").focus();
  await page.keyboard.press(key);
  await settle(300);
  const focused = await page.evaluate((id) => document.activeElement?.closest?.(".tl-panel")?.dataset.panel === id, id);
  check(focused, `${key} focuses the ${id}`);
  await page.keyboard.press(key);
  await settle(300);
  check((await page.locator(`.tl-panel[data-panel="${id}"]`).count()) === 0, `${key} again hides it`);
  await page.keyboard.press(key);
  await settle(300);
  check((await page.locator(`.tl-panel[data-panel="${id}"]`).count()) === 1, `${key} shows it again`);
}
// "Move to" with the keyboard, for each panel and each edge.
for (const id of ["inspector", "mixer"]) {
  await page.evaluate((id) => window.taktloft.dock.show(id, true), id);
  await settle(200);
  for (const edge of ["right", "top", "bottom", "left"]) {
    await pickFromMenu(`[data-move="${edge}"]`);
    const t = await panelBox(id);
    const s = await panelBox("score");
    const ok =
      edge === "right" ? t.x >= s.x + s.width - 2 :
      edge === "left" ? t.x + t.width <= s.x + 2 :
      edge === "bottom" ? t.y >= s.y + s.height - 2 : t.y + t.height <= s.y + 2;
    check(ok, `the View menu moves the ${id} to the ${edge}`);
  }
}
await page.evaluate(() => window.taktloft.dock.reset());
await settle(500);

// The track list in the inspector filters the score and picks the track.
{
  await page.click('.edit-tabs [data-tab="song"]');
  await page.locator('.tl-panel[data-panel="inspector"] .track').nth(2).click();
  await page.waitForFunction(() => window.taktloft.app.state.song.tracks.filter((t) => t.shown).length === 1, null, { timeout: 5000 });
  check(await page.evaluate(() => window.taktloft.app.state.selection.track === 2), "clicking a track in the inspector shows only it and selects it");
  await page.click('.edit-tabs [data-tab="track"]');
  check((await page.locator('.inspector-group[data-group="track"] h2').textContent()).includes("Bass"), "the Track tab is named after the track");
  await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
}

// A section registered from outside appears in its group, in order.
await page.evaluate(() => {
  const el = (id, text) => Object.assign(document.createElement("p"), { id, textContent: text });
  window.taktloft.registerSection({ id: "test.between", host: "inspector", group: "track", order: 15, title: () => "Test section", component: () => el("test-section", "hello") });
  window.taktloft.registerSection({ id: "test.note", host: "inspector", group: "note", order: 20, title: () => "Test", component: () => el("test-note", "q") });
});
await settle(300);
await page.click('.edit-tabs [data-tab="track"]');
{
  const order = await page.locator('.inspector-group[data-group="track"] > .inspector-section').evaluateAll((els) => els.map((e) => e.dataset.section));
  check(order.indexOf("test.between") === order.indexOf("track.info") + 1, `a registered section is placed by its order (${order.join(", ")})`);
  check((await page.locator("#test-section").count()) === 1, "and rendered");
  await page.click('.edit-tabs [data-tab="note"]');
  await settle(200);
  check((await page.locator('.inspector-group[data-group="note"] #test-note').count()) === 1, "a section of the note group shows in the Note tab");
}

// Resize the bottom sash: the faders get longer.
{
  // The mixer is the second tab at the bottom (#350).
  await page.evaluate(() => window.taktloft.dock.show("mixer"));
  await settle();
  const faderHeight = () => page.locator('.channel-strip[data-track="0"] .fader-input').evaluate((e) => e.getBoundingClientRect().height);
  const before = await faderHeight();
  const mixer = await panelBox("mixer");
  const sashes = await page.locator(".dv-sash").all();
  let sash = null;
  for (const c of sashes) {
    const b = await c.boundingBox();
    if (b && b.height < 12 && b.width > 200 && Math.abs(b.y + b.height / 2 - (mixer.y - 28)) < 40) sash = b;
  }
  check(sash !== null, "there is a sash above the mixer");
  if (sash) {
    await page.mouse.move(sash.x + sash.width / 2, sash.y + sash.height / 2);
    await page.mouse.down();
    await page.mouse.move(sash.x + sash.width / 2, sash.y + sash.height / 2 - 40, { steps: 5 });
    await page.mouse.move(sash.x + sash.width / 2, sash.y + sash.height / 2 - 80, { steps: 5 });
    await page.mouse.up();
    await settle();
    const after = await faderHeight();
    check(after > before + 40, `a taller mixer gives longer faders (${before.toFixed(0)} -> ${after.toFixed(0)} px)`);
  }
}

// The mixer in its own window: a fader moved there changes the engine.
{
  await page.evaluate(() => window.taktloft.dock.reset());
  await settle(400);
  const wait = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
  await page.evaluate(() => window.taktloft.dock.popout("mixer"));
  const mixPopup = await wait;
  check(mixPopup !== null, "the mixer opens in a separate window");
  if (mixPopup) {
    await mixPopup.waitForSelector(".channel-strip");
    const fader = mixPopup.locator('.channel-strip[data-track="0"]').getByRole("slider", { name: "Volume fader" });
    await fader.focus();
    await mixPopup.keyboard.press("End");
    await settle(300);
    const api = await (await page.request.get(new URL("api/mixer", url).href)).json();
    check(api.tracks[0].volume === -100, "a fader moved in the pop-out reaches the engine");
    await mixPopup.keyboard.press("Home");
    await mixPopup.locator('.channel-strip[data-track="0"] .db-readout').click();
    await mixPopup.keyboard.type("0");
    await mixPopup.keyboard.press("Enter");
    await settle(300);
    check(((await (await page.request.get(new URL("api/mixer", url).href)).json()).tracks[0].volume) === 0, "typing a level works in the pop-out too");
    await mixPopup.close();
    await settle(500);
  }
}

// A panel in a window of its own leaves an empty, hidden place in the grid; the focus layout
// must not show it when it ends (#531).
{
  await page.evaluate(() => window.taktloft.dock.reset());
  await settle(400);
  const emptyShown = () =>
    page.evaluate(
      () =>
        [...document.querySelectorAll(".dv-groupview")].filter((g) => {
          const r = g.getBoundingClientRect();
          return r.width > 0 && r.height > 0 && g.querySelectorAll(".dv-tab").length === 0;
        }).length,
    );
  const wait = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
  await page.evaluate(() => window.taktloft.dock.popout("inspector"));
  const popup = await wait;
  check(popup !== null, "the Edit panel opens in a window");
  if (popup) {
    await settle(500);
    check((await emptyShown()) === 0, "its old place is not shown while it is in the window");
    await page.locator("#score").focus();
    await page.keyboard.press("F7");
    await settle(400);
    await page.keyboard.press("F7");
    await settle(600);
    check((await emptyShown()) === 0, "back from the focus layout, no empty panel area appears (#531)");
    check((await page.locator('.tl-panel[data-panel="overview"]').isVisible()), "the panels that are docked come back");
    await popup.close();
    await settle(600);
    check(
      (await page.locator('.tl-panel[data-panel="inspector"]').isVisible()) && (await emptyShown()) === 0,
      "closing the window docks the Edit panel back into its place",
    );
  }
}

// Closing a window while the focus layout is on keeps the panel out of sight (#533).
{
  await page.evaluate(() => window.taktloft.dock.reset());
  await settle(400);
  const wait = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
  await page.evaluate(() => window.taktloft.dock.popout("inspector"));
  const popup = await wait;
  check(popup !== null, "the Edit panel opens in a window again");
  if (popup) {
    await settle(500);
    await page.locator("#score").focus();
    await page.keyboard.press("F7");
    await settle(400);
    await popup.close();
    await settle(700);
    const inspector = page.locator('.tl-panel[data-panel="inspector"]');
    check(
      (await page.evaluate(() => document.body.dataset.layout)) === "focus" && !(await inspector.isVisible()),
      "closing the window in the focus layout leaves the panel out of sight (#533)",
    );
    await page.keyboard.press("F7");
    await settle(600);
    check(await inspector.isVisible(), "back in the studio layout it is in its old place");
  }
}

// ---- 7. A pop-out window --------------------------------------------------------------------

{
  await page.evaluate(() => window.taktloft.dock.show("inspector", true));
  await settle(200);
  // The track list is on the Edit panel's Song tab.
  await page.click('.edit-tabs [data-tab="song"]');
  const popupPromise = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
  await pickFromMenu('[data-move="window"]');
  const popup = await popupPromise;
  check(popup !== null, "Separate window opens a window");
  if (popup) {
    await popup.waitForSelector(".track-list", { timeout: 10000 });
    check(true, "the track list is in the pop-out");
    check((await page.locator('.tl-panel[data-panel="inspector"]').count()) === 0, "and no longer in the main window");
    check(
      (await page.locator("#score").evaluate((c) => c.ownerDocument === document && c.closest(".tl-panel")?.dataset.panel === "score")) === true,
      "the score stays in the main window",
    );
    // Solid's events work in the other document.
    await popup.locator(".track").nth(1).click();
    await page.waitForFunction(() => window.taktloft.app.state.song.tracks.filter((t) => t.shown).length === 1, null, { timeout: 5000 });
    check(true, "a click in the pop-out reaches the app (the score shows one track)");
    await popup.locator(".track-list").evaluate((el) => el.focus());
    // Theme and size follow.
    const before = await popup.evaluate(() => document.documentElement.dataset.theme);
    await page.locator("#theme").click();
    await settle(200);
    const after = await popup.evaluate(() => document.documentElement.dataset.theme);
    const main = await page.evaluate(() => document.documentElement.dataset.theme);
    check(before !== after && after === main, `the pop-out follows the theme (${before} -> ${after})`);
    await page.locator("#theme").click();
    // The reload with the window open: the panel comes back docked where it was, and no
    // empty area is left where it had been.
    await settle(600);
    await page.reload();
    await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
    await settle(600);
    check(
      (await page.locator('.dv-floating-groups .tl-panel[data-panel="inspector"], .dv-resize-container .tl-panel[data-panel="inspector"]').count()) === 0 &&
        (await page.evaluate(() => window.taktloft.dock.api.getPanel("inspector")?.group.api.location.type)) === "grid",
      "after a reload with the window open, the panel comes back docked",
    );
    check(
      (await page.evaluate(() => window.taktloft.dock.api.groups.filter((g) => g.api.location.type === "grid" && g.panels.length === 0 && g.api.isVisible).length)) === 0,
      "and no empty group is left in the main window",
    );
    // Makes the inspector the panel used last, which the View menu's "Move to" acts on.
    await page.evaluate(() => window.taktloft.dock.moveTo("inspector", "right"));
    await settle();
    // And closing a pop-out docks the panel back.
    const second = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
    await pickFromMenu('[data-move="window"]');
    const popup2 = await second;
    if (popup2) {
      await popup2.waitForSelector(".track-list");
      for (let k = 0; k < 2; k++) {
        if (popup2.isClosed() || (await page.evaluate(() => window.taktloft.dock.api.getPanel("inspector") === undefined))) break;
        await popup2.keyboard.press("F6").catch(() => undefined);
        await settle(300);
      }
      check(await page.evaluate(() => window.taktloft.dock.api.getPanel("inspector") === undefined), "F6 in the pop-out hides the panel");
      await page.keyboard.press("F6");
      await settle(500);
      check((await page.locator('.tl-panel[data-panel="inspector"]').count()) === 1, "F6 in the main window shows it again");
      const popup3 = page.waitForEvent("popup", { timeout: 10000 }).catch(() => null);
      await pickFromMenu('[data-move="window"]');
      const p3 = await popup3;
      if (p3) {
        await p3.waitForSelector(".track-list");
        await p3.close();
        await settle(800);
        check((await page.locator('.tl-panel[data-panel="inspector"]').count()) === 1, "closing the window puts the panel back in the main window");
      } else {
        check(false, "the third window opened");
      }
    } else {
      check(false, "the second window opened");
    }
  }
}

await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
check(errors.length === 0, `no page errors${errors.length ? `: ${errors[0]}` : ""}`);
await browser.close();
console.log(failed === 0 ? "all checks passed" : `${failed} checks failed`);
process.exit(failed === 0 ? 0 : 1);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
