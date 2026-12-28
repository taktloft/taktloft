// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The instrument panel (#192): the fretboard, the keyboard and the drum kit follow the cursor and
// the playback, a click enters a note or takes it away as one undo step, left-handed mirrors the
// neck and is remembered, and following the music asks the engine for nothing and leaves the
// score's layout alone. Needs `tools/devserver` with the demo song.
//
//   node scripts/instrument.mjs [URL]

import { launchBrowser, needPlayer, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
// With the scrollbars people have, which Playwright hides otherwise.
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"], ignoreDefaultArgs: ["--hide-scrollbars"] });
let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
let asked = 0;
page.on("request", (r) => {
  if (r.url().endsWith("/api/instrument")) asked++;
});
const address = new URL(url);
address.searchParams.set("demo", "");
const ready = () => page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.goto(address.href);
await ready();

const panel = page.locator(".instrument");
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const goTo = (track, bar) => page.evaluate(([t, b]) => window.taktloft.editorApi.goTo(t, b), [track, bar]);
const settle = () => page.evaluate(() => window.taktloft.view.settled());
/** The notes on the neck as `own:G` or `other:G`, sorted. */
const spots = () =>
  panel.locator(".instrument-neck .spot:not([data-kind=hover])").evaluateAll((all) => all.map((s) => `${s.dataset.kind}:${s.textContent.trim()}`).sort());
const keys = () => panel.locator(".instrument-keys rect[data-kind]").evaluateAll((all) => all.map((k) => `${k.dataset.kind}:${k.dataset.midi}`).sort());
const pads = () => panel.locator(".instrument-kit .pad[data-kind]").evaluateAll((all) => all.map((p) => `${p.dataset.kind}:${p.dataset.pad}`).sort());
/** Waits until `read` gives `wanted`, and checks it. */
async function shows(read, wanted, what) {
  await poll(async () => same(await read(), wanted), { timeout: 10000 });
  const now = await read();
  check(same(now, wanted), what, now);
}
const undo = async () => {
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Control+z");
  await settle();
};
/** Where fret `fret` (0: the nut) of string `string` (0: the lowest) is in the window. */
const place = (string, fret) =>
  page.evaluate(
    ([string, fret]) => {
      const svg = document.querySelector(".instrument-neck");
      const middle = (e) => {
        const b = e.getBoundingClientRect();
        return [b.x + b.width / 2, b.y + b.height / 2];
      };
      const wires = [...svg.querySelectorAll(".nut, .wire")].map((w) => middle(w)[0]);
      const y = middle(svg.querySelectorAll(".string")[string])[1];
      const outside = wires[0] < wires[1] ? -19 : 19;
      return [fret === 0 ? wires[0] + outside : (wires[fret - 1] + wires[fret]) / 2, y];
    },
    [string, fret],
  );
const clickFret = async (string, fret) => {
  await page.mouse.click(...(await place(string, fret)));
  await settle();
};
const clickPad = async (pad) => {
  await panel.locator(`.pad[data-pad="${pad}"] .skin`).click();
  await settle();
};
const title = () => page.locator(".dv-tab", { hasText: /Fretboard|Keyboard|Drum kit/ }).count();

// ---- Closed, it does nothing --------------------------------------------------------------------

await goTo(0, 4);
await page.waitForTimeout(500);
check(asked === 0 && (await panel.count()) === 0, "closed, it asks for nothing", asked);

// ---- The fretboard ------------------------------------------------------------------------------

await page.keyboard.press("F3");
await panel.waitFor({ timeout: 10000 });
await shows(spots, ["own:D", "own:G", "own:G"], "F3 opens it: the fretboard with the chord at the cursor");
check((await title()) === 1, "its tab says what it shows", await title());
check((await panel.locator(".wire").count()) === 24, "24 frets");

const hover = await place(4, 5);
await page.mouse.move(...hover);
await page.locator(".spot[data-kind=hover]").waitFor({ timeout: 5000 });
check((await page.locator(".spot[data-kind=hover]").textContent()).trim() === "E", "the note under the mouse is dashed, with its name");

await clickFret(4, 5);
await shows(spots, ["own:D", "own:E", "own:G", "own:G"], "a click enters the note at the cursor's beat");
check(await page.evaluate(() => document.activeElement === document.getElementById("score")), "the keys go to the score again");
await clickFret(4, 7);
await shows(spots, ["own:D", "own:F♯", "own:G", "own:G"], "another fret of that string replaces it");
await clickFret(4, 7);
await shows(spots, ["own:D", "own:G", "own:G"], "a click on a filled note takes it away");
for (let i = 0; i < 2; i++) await undo();
await shows(spots, ["own:D", "own:E", "own:G", "own:G"], "each click is one undo step");
await undo();
await shows(spots, ["own:D", "own:G", "own:G"], "undone, the chord is as it was");

await panel.getByRole("radio", { name: "Frets" }).click();
await shows(spots, ["own:3", "own:5", "own:5"], "the notes can say their fret");
await panel.getByRole("radio", { name: "Notes" }).click();

// ---- Left-handed --------------------------------------------------------------------------------

const nutAt = () => page.evaluate(() => {
  const svg = document.querySelector(".instrument-neck").getBoundingClientRect();
  return (document.querySelector(".nut").getBoundingClientRect().x - svg.x) / svg.width;
});
check((await nutAt()) < 0.1, "the nut is at the left");
await panel.getByRole("switch", { name: "Left-handed" }).click();
await poll(async () => (await nutAt()) > 0.9);
check((await nutAt()) > 0.9, "left-handed: at the right", await nutAt());
await clickFret(5, 0);
await shows(spots, ["own:D", "own:E", "own:G", "own:G"], "a click finds the open string there");
await undo();
await shows(spots, ["own:D", "own:G", "own:G"], "and Undo takes it away");
await page.reload();
await ready();
await goTo(0, 4);
await panel.waitFor({ timeout: 10000 });
await shows(spots, ["own:D", "own:G", "own:G"], "after a reload the panel is there");
check((await nutAt()) > 0.9, "and still left-handed", await nutAt());
await panel.getByRole("switch", { name: "Left-handed" }).click();

// ---- The keyboard -------------------------------------------------------------------------------

await panel.getByRole("radio", { name: "Keyboard" }).click();
await shows(keys, ["own:43", "own:50", "own:55"], "the keyboard shows the same notes");
const clickKey = async (midi) => {
  const box = await panel.locator(`rect[data-midi="${midi}"]`).boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height - 6);
  await settle();
};
await clickKey(64);
await shows(keys, ["own:43", "own:50", "own:55", "own:64"], "a key enters its note on a free string");
await clickKey(64);
await shows(keys, ["own:43", "own:50", "own:55"], "and takes it away");
for (let i = 0; i < 2; i++) await undo();
await clickKey(38);
check(await page.getByText("free string").first().waitFor({ timeout: 5000 }).then(() => true, () => false), "a key no free string has says so");
await shows(keys, ["own:43", "own:50", "own:55"], "a note no free string has isn't entered");
await panel.getByRole("radio", { name: "Fretboard" }).click();

// ---- The drum kit -------------------------------------------------------------------------------

await goTo(3, 4);
await shows(pads, ["other:kick", "own:hihat"], "on the drum track it is the kit, with the other voice's kick lighter");
check((await page.evaluate(() => window.taktloft.dock.isVisible("drumgrid"))) === false, "the drum grid doesn't come up over it");
await clickPad("snare");
await shows(pads, ["other:kick", "own:hihat", "own:snare"], "a click on a drum enters its hit");
await panel.getByRole("radio", { name: "side stick" }).click();
await settle();
await page.waitForFunction(() => document.querySelector('.pad[data-pad="snare"]')?.textContent.includes("side stick"), null, { timeout: 10000 });
await shows(pads, ["other:kick", "own:hihat", "own:snare"], "a chip gives the hit another sound, which the kit gets");
await clickPad("kick");
await shows(pads, ["own:hihat", "own:snare"], "the other voice's hit goes with a click too");
for (let i = 0; i < 3; i++) await undo();
await shows(pads, ["other:kick", "own:hihat"], "three undo steps take it all back");

// ---- Low and narrow -----------------------------------------------------------------------------

await goTo(0, 4);
await shows(spots, ["own:D", "own:G", "own:G"], "back on the guitar");
await page.setViewportSize({ width: 320, height: 256 });
// The window hears of its size a little later, and then puts the open panels away.
await page.waitForFunction(() => document.body.dataset.compact === "true", null, { timeout: 10000 });
await page.evaluate(() => window.taktloft.dock.show("instrument", false));
const options = page.locator("#instrument-options");
await options.waitFor({ timeout: 10000 });
await options.click();
await page.locator('#instrument-options-menu [data-item="keyboard"]').click();
await panel.locator(".instrument-keys").waitFor({ timeout: 10000 });
check(true, "in a very small window the options are behind one button");

await options.click();
await page.locator('#instrument-options-menu [data-item="fretboard"]').click();
await page.setViewportSize({ width: 1400, height: 900 });
await page.waitForFunction(() => !document.body.dataset.compact, null, { timeout: 10000 });
await panel.locator(".instrument-neck").waitFor({ timeout: 10000 });

// ---- Playing ------------------------------------------------------------------------------------

await needPlayer(url, browser, failed);
await page.evaluate(() => {
  const view = window.taktloft.view;
  window.layouts = { system: view.system, score: document.getElementById("score").getBoundingClientRect().width };
  window.seen = new Set();
  new MutationObserver(() => {
    window.seen.add([...document.querySelectorAll(".instrument-neck .spot")].map((s) => s.textContent.trim()).join(" "));
  }).observe(document.querySelector(".instrument-main"), { childList: true, subtree: true });
});
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Space");
await page.waitForFunction(() => window.taktloft.app.state.playback.status.state === "playing", null, { timeout: 20000 });
asked = 0;
await page.waitForFunction(() => window.taktloft.app.state.playback.status.bar >= 6, null, { timeout: 30000 });
const seen = await page.evaluate(() => [...window.seen]);
check(seen.length >= 2, "the neck shows what sounds", seen);
check(asked <= 1, "without asking the engine for every beat", asked);
check(await page.evaluate(() => window.layouts.system === window.taktloft.view.system), "and the score isn't laid out again");
const undoable = await page.evaluate(() => window.taktloft.view.canUndo);
await clickFret(5, 12);
check((await page.evaluate(() => window.taktloft.view.canUndo)) === undoable, "a click while it plays enters nothing");
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Space");
await page.waitForFunction(() => !window.taktloft.app.state.playback.playing, null, { timeout: 20000 });

// ---- Scrollbars (#824) ----------------------------------------------------------------------

/** Gives the panel many sizes: where its scrollbars change while its size doesn't, and where one is
 * there although the drawing isn't at its least size. */
const scrollbars = (drawing, least) =>
  page.evaluate(
    async ([drawing, least]) => {
      const root = document.querySelector(".instrument");
      const main = root.querySelector(".instrument-main");
      const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
      const before = root.getAttribute("style") ?? "";
      const wrong = [];
      let bars = 0;
      for (const width of [420, 700, 1200, 1900]) {
        for (let height = 90; height <= 420; height += 11) {
          root.style.cssText = `${before};position:fixed;left:0;top:0;width:${width}px;height:${height}px`;
          for (let i = 0; i < 3; i++) await frame();
          const seen = new Set();
          for (let i = 0; i < 4; i++) {
            await frame();
            seen.add([main.offsetWidth > main.clientWidth, main.offsetHeight > main.clientHeight].join());
          }
          const svg = main.querySelector(drawing);
          const size = { width: svg.width.baseVal.value, height: svg.height.baseVal.value };
          const [beside, below] = [...seen][0].split(",").map((s) => s === "true");
          if (beside || below) bars++;
          const needless = (below && size.width > least.width + 0.5) || (beside && size.height > least.height + 0.5);
          if (seen.size > 1 || needless) wrong.push(`${width}x${height}: ${[...seen].join(" / ")}`);
        }
      }
      root.style.cssText = before;
      return { wrong, bars };
    },
    [drawing, least],
  );
const showKeys = async (on) => {
  await goTo(0, 4);
  await panel.locator(`[data-choice="${on ? "keyboard" : "fretboard"}"]`).click();
};
const whites = () => panel.locator(".instrument-keys rect.white").count();
for (const [name, drawing, show, least] of [
  ["fretboard", ".instrument-neck", () => showKeys(false), async () => ({ width: 24 * 36, height: 92 })],
  ["keyboard", ".instrument-keys", () => showKeys(true), async () => ({ width: (await whites()) * 18, height: 60 })],
  ["drum kit", ".instrument-kit", () => goTo(3, 4), async () => ({ width: 520 * 0.62, height: 200 * 0.62 })],
]) {
  await show();
  await panel.locator(drawing).waitFor();
  const { wrong, bars } = await scrollbars(drawing, await least());
  check(wrong.length === 0 && bars > 0, `the ${name}'s scrollbars stand still and are there only when needed`, { bars, wrong: wrong.slice(0, 6) });
}

check(errors.length === 0, "no script errors", errors);
await browser.close();
if (failed > 0) {
  console.log(`${failed} check(s) failed`);
  process.exit(1);
}
console.log("instrument.mjs: all checks passed");
