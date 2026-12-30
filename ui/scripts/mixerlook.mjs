// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer's look (#695): full strips where every block fits and compact ones with the channel
// column where not, the buttons in the panel's header, text that can be read whatever colour a
// channel has, and the drum bus showing the drum grid's lanes. Needs `tools/devserver` with the
// demo song.
//
//   node scripts/mixerlook.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = new URL(process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/");
url.searchParams.set("demo", "");
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
const errors = [];
page.setDefaultTimeout(8000);
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(url.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const until = async (condition) => (await poll(async () => ((await condition().catch(() => false)) ? true : null), { timeout: 6000 })) === true;
const mixer = page.locator(".console.mixer");
const column = mixer.locator(".channel-column");
const viewIs = (view) => until(async () => (await mixer.getAttribute("data-view")) === view);
/** Sets the panel's height and waits until it holds: a resized window lays the dock out again a moment later. */
async function height(h) {
  let held = 0;
  await poll(async () => {
    held = (await page.evaluate((h) => {
      const { group } = window.taktloft.dock.api.getPanel("mixer");
      if (Math.abs(group.height - h) <= 1) return true;
      group.api.setSize({ height: h });
      return false;
    }, h)) ? held + 1 : 0;
    return held >= 3 ? true : null;
  }, { timeout: 3000 });
}
const editRouting = (source) => page.evaluate((source) => window.taktloft.app.inserts.editRouting(new Function("r", source)), source);

// ---- Full and compact strips --------------------------------------------------------------------

await page.evaluate(() => window.taktloft.dock.show("mixer", true));
await mixer.waitFor();
// The inserts (the guitars' amps) come in after the panel, and with them the height a strip needs.
await until(() => mixer.evaluate((e) => e.style.getPropertyValue("--rack-rows") === "2"));
check(await viewIs("compact"), "docked in a 1280×800 window the strips are compact");
check((await column.count()) === 1 && (await column.locator("header b").textContent()) === "Guitar 1", "with the cursor's track in the column beside them");
const toggle = page.locator(".mixer-head .view-toggle");
check((await toggle.getAttribute("aria-disabled")) === "true" && /room|high|tall/i.test(await toggle.getAttribute("title")), "the full strips button says why it does nothing", await toggle.getAttribute("title"));
await page.evaluate(() => window.taktloft.dock.api.getPanel("mixer").api.maximize());
check(await viewIs("full"), "with room for every block the strips are full by themselves");
check((await column.count()) === 0 && (await page.locator(".mixer-head .channel-toggle").count()) === 0, "without the column and its button");
const cut = () =>
  mixer.locator(".strip-body").evaluateAll((els) => els.filter((e) => e.scrollHeight > e.clientHeight + 1).map((e) => [e.scrollHeight, e.clientHeight]));
check((await cut()).length === 0, "a full strip never has to scroll", await cut());
// The tallest rack decides for all: a strip with more inserts needs a taller panel.
const smallest = async () => {
  await height(420);
  await viewIs("compact");
  for (let h = 420; h < 760; h += 10) {
    await height(h);
    if ((await mixer.getAttribute("data-view")) === "full") return h;
  }
  return null;
};
await page.evaluate(() => window.taktloft.dock.api.exitMaximizedGroup());
await page.setViewportSize({ width: 1280, height: 1100 });
await page.waitForTimeout(500);
const least = await smallest();
check(least !== null && (await cut()).length === 0, "at the smallest height for full strips nothing is cut off either", { least, cut: await cut() });
await height(least - 20);
check(await viewIs("compact"), "a little lower they are compact again");
await height(least + 20);
await viewIs("full");
check(await viewIs("full"), "a little higher full", { least, panel: await mixer.evaluate((e) => [e.clientHeight, e.style.cssText, window.taktloft.dock.api.getPanel("mixer").group.height]) });
await toggle.click();
check(await viewIs("compact"), "the button switches to compact strips where full ones fit");
await toggle.click();
check(await viewIs("full"), "and back");

// A block's name at the left folds it on every strip, which then need less height.
const railOf = (name) => mixer.locator(`.strip-rail .${name}`);
const blockTops = (selector) => mixer.locator(`.channel-strip ${selector}, .strip-rail .route-output`).evaluateAll((els) => [...new Set(els.map((e) => Math.round(e.getBoundingClientRect().top)))]);
await railOf("insert-names").click();
await railOf("send-names").click();
check((await mixer.locator(".channel-strip :is(.rack-add, .send-add):visible").count()) === 0, "a click on Inserts and Sends folds them on every strip");
check((await blockTops(".route-output")).length === 1, "the blocks below stay in line with their names", await blockTops(".route-output"));
await height(least - 40);
check(await viewIs("full"), "with folded blocks full strips fit in a lower panel");
check((await cut()).length === 0, "and nothing is cut off", await cut());
await railOf("insert-names").click({ force: true });
check((await railOf("insert-names").getAttribute("aria-disabled")) === "true" && (await viewIs("full")), "a block that has no room stays folded");
await height(least + 20);
await page.evaluate(() => window.taktloft.app.actions.focusScore());
await mixer.locator('.channel-strip[data-track="0"] .scribble').click({ button: "right" });
await page.locator(".route-menu button", { hasText: "＋ Inserts" }).click();
check(await until(async () => (await page.locator(".insert-popover").count()) === 1 && (await mixer.locator(".channel-strip .rack-add:visible").count()) > 0), "adding an insert from the menu unfolds them");
await page.keyboard.press("Escape");
await until(async () => (await page.locator(".insert-popover").count()) === 0);
await railOf("send-names").click();
check((await viewIs("full")) && (await mixer.locator(".channel-strip .send-add:visible").count()) > 0, "a second click unfolds a block");
await page.setViewportSize({ width: 1280, height: 800 });
await height(380);
await viewIs("compact");

// ---- The column ---------------------------------------------------------------------------------

const strip = (id) => mixer.locator(`.channel-strip[data-track="${id}"]`);
await strip(2).locator(".scribble").click();
check(await until(async () => (await column.locator("header b").textContent()) === "Bass"), "a click on a strip shows its channel in the column");
const order = await column.locator(".mix-block h3").evaluateAll((els) => els.map((e) => e.textContent));
check(order.join() === "Input,Inserts,Volume & pan,Sends,Output", "the blocks are in the order of the signal", order);
check((await column.locator(".flow path").count()) >= 1, "with a line that shows it");
await column.locator(".column-close").click();
check(await until(async () => (await column.count()) === 0), "× closes the column");
check(await page.evaluate(() => document.activeElement?.closest('.channel-strip[data-track="2"]') !== null), "and the focus goes to the channel's strip");
await page.locator(".mixer-head .channel-toggle").click();
check(await until(async () => (await column.count()) === 1), "the header's button opens it again");
await page.locator(".master-strip .scribble").click();
check(await until(async () => (await column.locator("header b").textContent()) === "Master"), "the master has a column too");

// ---- What a strip says and sets by itself ---------------------------------------------------------

await editRouting(`
  r.buses.push({ id: 1000001, name: "Band", db: 0, pan: 0, mute: false }, { id: 1000002, name: "Room", db: 0, pan: 0, mute: false, fx: true });
  r.sends = [...(r.sends ?? []), { from: 1, to: 1000002, key: null, db: -12, pre: false, group: false }];
`);
await strip(1000002).waitFor();
const cap = (s) => s.locator(".fader-thumb").evaluate((e) => [getComputedStyle(e, "::before").backgroundImage, getComputedStyle(e, "::after").backgroundColor].join());
const caps = [await cap(strip(1)), await cap(strip(1000001)), await cap(strip(1000002)), await cap(page.locator(".master-strip"))];
check(new Set(caps).size === 4, "track, bus, FX channel and master have fader caps of their own", caps);
check((await cap(strip(2))) === caps[0], "all tracks the same one");
const masterLine = () => page.locator(".master-strip .strip-name").evaluate((e) => getComputedStyle(e).borderTopColor);
const accent = await masterLine();
const primary = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--primary").trim());
check((await page.locator(".master-strip .strip-color input").inputValue()) === primary, "the master's colour field starts from the colour it shows", primary);
await page.locator('.master-strip .strip-color input').fill("#3fb8b0");
check(await until(async () => (await masterLine()) !== accent), "the master can have a colour of its own", accent);
await editRouting("r.styles = r.styles.filter((s) => s.id !== 999999);");
check(await until(async () => (await masterLine()) === accent), "without one it has the accent colour");
await strip(1).locator(".pan-readout").click();
await strip(1).locator(".pan-input").fill("30 L");
await page.keyboard.press("Enter");
const panIs = (pan) => until(() => page.evaluate((pan) => Math.abs(window.taktloft.app.state.mixer.tracks[1].pan - pan) < 0.001, pan));
check(await panIs(-0.3), "the number beside the pan knob can be typed");
// The input trim: like a fader in half and tenth decibels, or typed.
await strip(1).locator(".scribble").click();
const trim = column.locator('.input-stage [role="slider"]');
const trimIs = (text) => until(async () => (await trim.getAttribute("aria-valuetext")) === text);
await trim.focus();
await page.keyboard.press("ArrowUp");
await page.keyboard.press("ArrowUp");
check(await trimIs("+1.0 dB"), "two arrow presses turn the trim up by 1 dB, with one plus sign", await trim.getAttribute("aria-valuetext"));
await page.keyboard.press("Shift+ArrowDown");
check(await trimIs("+0.9 dB"), "Shift makes it a tenth", await trim.getAttribute("aria-valuetext"));
await trim.click({ button: "right" });
await page.locator(".value-editor input").fill("-6");
await page.keyboard.press("Enter");
check(await trimIs("−6.0 dB"), "a right-click on the trim types an exact value", await trim.getAttribute("aria-valuetext"));
check(await until(() => page.evaluate(() => JSON.parse(window.taktloft.app.inserts.state().routing).inputs?.find((i) => i.id === 1)?.db === -6)), "and the player has it");
for (const [name, field] of [["Pan", ".pan-input"], ["Volume fader", ".db-input"]]) {
  await strip(1).locator(".scribble").click({ button: "right" });
  await page.locator("dialog.route-menu").getByRole("button", { name, exact: true }).click();
  check(await until(() => strip(1).locator(field).evaluate((e) => e === document.activeElement)), `${name} in the channel's menu opens it`);
  await page.keyboard.press("Escape");
}
await strip(1).locator(".strip-color input").evaluate((e) => {
  e.value = "#123456";
  e.dispatchEvent(new Event("change", { bubbles: true }));
});
check(await until(() => strip(1).evaluate((e) => e.style.getPropertyValue("--track-color") === "#123456")), "the icon's field sets the channel's colour");
const folded = () => until(async () => (await mixer.locator(".drum-lane").count()) === 0);
const kit = mixer.locator(".drum-bus");
if ((await kit.locator(".strip-fold").getAttribute("aria-expanded")) === "false") await kit.locator(".strip-fold").click();
await mixer.locator(".drum-lane").first().waitFor();
await kit.locator(".mute").dblclick();
check((await mixer.locator(".drum-lane").count()) > 0, "a double click on a button doesn't fold the drums");
await kit.locator(".strip-foot").dblclick({ position: { x: 2, y: 2 } });
check(await folded(), "a double click on a free part of the strip does");
await page.evaluate(() => window.taktloft.dock.api.getPanel("mixer").api.maximize());
await viewIs("full");
const send = strip(1).locator(".send-pre");
check((await send.getAttribute("aria-pressed")) === "false", "a full strip shows that a send is after the fader");
await send.click();
check(await until(async () => (await send.getAttribute("aria-pressed")) === "true"), "P sends before it");
check((await page.locator("dialog.route-menu").count()) === 0, "without opening the menu");
const tags = await mixer.locator(".channel-strip").evaluateAll((els) => Object.fromEntries(els.map((e) => [e.dataset.track, e.querySelector(".strip-tag")?.textContent ?? ""])));
check(tags[1000001] === "BUS" && tags[1000002] === "FX" && tags[1] === "", "buses and FX channels say what they are", tags);
const spilled = await mixer.locator(".pan-ms, .send-row, .strip-name").evaluateAll((els) => els.filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => [e.className, e.scrollWidth, e.clientWidth]));
check(spilled.length === 0, "nothing sticks out of its row", spilled);
if (process.env.SHOT) await page.screenshot({ path: `${process.env.SHOT}-full.png` });
await page.evaluate(() => window.taktloft.dock.api.exitMaximizedGroup());
await viewIs("compact");
if (process.env.SHOT) await page.screenshot({ path: `${process.env.SHOT}-compact.png` });
await editRouting(`
  r.buses = r.buses.filter((b) => b.id < 1000001);
  r.sends = r.sends.filter((s) => s.to !== 1000002);
`);

// ---- The header ---------------------------------------------------------------------------------

const words = () => page.locator(".mixer-head > button > span:last-child").first().isVisible();
check(await words(), "the header's buttons have words where there is room");
for (const id of ["drumgrid", "automation", "instrument", "tuner"]) {
  await page.evaluate((id) => {
    const { dock } = window.taktloft;
    dock.show(id, false);
    dock.moveTo(id, "bottom");
  }, id);
}
await page.evaluate(() => window.taktloft.dock.show("mixer", true));
await page.setViewportSize({ width: 760, height: 800 });
check(await until(async () => !(await words())), "next to many tabs they are icons");
const reachable = await page.locator(".mixer-head > button").evaluateAll((els) =>
  els.map((e) => {
    const r = e.getBoundingClientRect();
    return e.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
  }),
);
check(reachable.length === 3 && reachable.every(Boolean), "that no tab covers", reachable);
await page.setViewportSize({ width: 1280, height: 800 });
await page.locator(".mixer-head .add-bus").click();
await page.locator("dialog.route-menu").waitFor();
check(true, "+ Bus opens the menu for a new bus");
await page.keyboard.press("Escape");

// ---- A narrow window: the column lies over the strips --------------------------------------------

const wide = page.viewportSize();
await page.setViewportSize({ width: 390, height: 700 });
await page.waitForTimeout(500);
// The phone layout shows one panel at a time.
await page.evaluate(() => window.taktloft.dock.show("mixer", true));
await page.waitForTimeout(500);
if ((await column.count()) === 0) await page.locator(".mixer-head .channel-toggle").click();
await page.locator('.console[data-column="sheet"] .channel-column').waitFor();
await column.locator(".column-close").focus();
let left = false;
for (let i = 0; i < 60 && !left; i++) {
  await page.keyboard.press("Tab");
  left = await page.evaluate(() => !document.activeElement?.closest(".channel-column"));
}
check(
  await page.evaluate(() => !!document.activeElement?.closest(".channel-strip") && !document.querySelector(".console.mixer .channel-column")),
  "Tab goes on from the column to the strips, and the column closes",
);
await page.setViewportSize(wide);
await page.waitForTimeout(500);
await page.evaluate(() => window.taktloft.dock.show("mixer", true));

// ---- Text can be read whatever colour a channel has ----------------------------------------------

await editRouting("r.styles = [{ id: 0, color: '#05051a' }, { id: 2, color: '#ffffd0' }]");
for (const theme of ["light", "dark", "paper"]) {
  await page.evaluate((t) => window.taktloft.settings.setSetting("theme", t), theme);
  await page.waitForTimeout(300);
  const least = await mixer.evaluate((root) => {
    const context = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    const ground = (el) => {
      const layers = [];
      for (let e = el; e; e = e.parentElement) layers.unshift(getComputedStyle(e).backgroundColor);
      context.fillStyle = "#fff";
      context.fillRect(0, 0, 1, 1);
      for (const layer of layers) {
        context.fillStyle = layer;
        context.fillRect(0, 0, 1, 1);
      }
    };
    const light = () => {
      const [r, g, b] = [...context.getImageData(0, 0, 1, 1).data].map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    return [...root.querySelectorAll(".scribble-name, .channel-icon, .mix-block h3, .db-readout, .mix-toggle, .rack-name, .meter-peak, .strip-badges span, .channel-column b, .channel-column small, output")]
      .filter((e) => e.getClientRects().length > 0)
      .map((e) => {
        ground(e);
        const under = light();
        context.fillStyle = getComputedStyle(e).color;
        context.fillRect(0, 0, 1, 1);
        const over = light();
        const contrast = (Math.max(under, over) + 0.05) / (Math.min(under, over) + 0.05);
        // An icon needs 3, text 4.5 (WCAG).
        return { what: `${e.className} ${e.textContent}`.trim(), contrast, enough: contrast >= (e.matches(".channel-icon") ? 3 : 4.5) };
      })
      .sort((a, b) => a.contrast - b.contrast);
  });
  check(least.length > 20 && least.every((c) => c.enough), `${theme}: names, icons and values can be read on very dark and very light channels`, least.filter((c) => !c.enough));
}

// ---- The drum bus shows the drum grid's lanes ----------------------------------------------------

const drums = await page.evaluate(() => window.taktloft.app.state.song.tracks.findIndex((t) => t.instrument === 1));
await strip(drums).locator(".strip-fold").click();
const channels = () => mixer.locator(".drum-lane .scribble-name").allTextContents();
await page.evaluate((t) => window.taktloft.editorApi.goTo(t, 0), drums);
/** The grid's lanes, top to bottom, and the strips beside each other. */
async function same(what) {
  await page.evaluate(() => window.taktloft.dock.show("drumgrid", false));
  await page.locator(".drumgrid-lane-name").first().waitFor();
  await page.waitForTimeout(400);
  const lanes = await page.locator(".drumgrid-lane-name").allTextContents();
  await page.evaluate(() => window.taktloft.dock.show("mixer", false));
  const ok = await until(async () => lanes.length > 0 && lanes.join() === (await channels()).join());
  const strips = await channels();
  check(ok, what, { lanes, strips });
  return lanes;
}
const first = await same("the drum bus has the drum grid's lanes, in their order");
const grid = async (work) => {
  await page.evaluate(() => window.taktloft.dock.show("drumgrid", false));
  await page.locator(".drumgrid-lane-name").first().waitFor();
  await work();
  await page.waitForTimeout(300);
};
await grid(async () => {
  await page.locator(".drumgrid button.drumgrid-add").click();
  await page.locator(".drumgrid-picker .drumgrid-search").fill("cowbell low");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
});
const added = await same("a lane added in the grid gets its strip");
check(added.length === first.length + 1, "one more than before", [first, added]);
await grid(async () => {
  await page.locator(".drumgrid-lane-name", { hasText: /^Snare$/ }).focus();
  await page.keyboard.press("Alt+ArrowUp");
  await page.locator(".drumgrid-lane-name", { hasText: /^Crash 2$/ }).focus();
  await page.keyboard.press("Alt+ArrowUp");
});
const moved = await same("a lane moved in the grid moves its strip");
check(moved.join() !== added.join() && [...moved].sort().join() === [...added].sort().join(), "to another place", moved);
await grid(async () => {
  const lane = page.locator(".drumgrid-head", { has: page.locator(".drumgrid-lane-name", { hasText: /^Cowbell/ }) });
  await lane.hover();
  await lane.locator(".drumgrid-hide").last().click();
});
const gone = await same("a lane removed from the grid loses its strip");
check(gone.length === first.length, "as many as at first", gone);
// The kit's sounds or the SoundFont's: the same drums, each with its own level.
await page.evaluate((t) => fetch(`api/sounds/set?track=${t}&kind=soundfont`, { method: "POST" }), drums);
await page.waitForTimeout(500);
await same("with the SoundFont the drum bus has the same lanes");

check(errors.length === 0, "no page errors", errors);
await browser.close();
console.log(failed ? `${failed} checks failed` : "all checks passed");
process.exit(failed ? 1 : 0);
