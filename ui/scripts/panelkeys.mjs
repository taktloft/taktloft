// SPDX-FileCopyrightText: 2027 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The panel keys (#962): Ctrl+Shift+letter and the F key of every panel open it and, pressed
// again, close it, with the focus in the panel or in the score; no default key has two meanings;
// A is the accent and Shift+A the automation curves over the score.
//
//   node scripts/panelkeys.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok ? "" : ` ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
};
await page.goto(url);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.cursor !== null, null, { timeout: 30000 });

const visible = (id) => page.evaluate((id) => window.taktloft.dock.isVisible(id), id);
const becomes = (id, want) =>
  page.waitForFunction(([id, want]) => window.taktloft.dock.isVisible(id) === want, [id, want], { timeout: 3000 }).then(() => true, () => false);
const focusScore = () => page.evaluate(() => window.taktloft.app.actions.focusScore());
const scoreFocused = () => page.evaluate(() => document.activeElement?.id === "score");

const KEYS = {
  inspector: ["Control+Shift+E", "F6"],
  mixer: ["Control+Shift+M", "F8"],
  overview: ["Control+Shift+O", "F9"],
  instrument: ["Control+Shift+F", "F3"],
  automation: ["Control+Shift+A", "F4"],
  tuner: ["Control+Shift+U", "F10"],
  drumgrid: ["Control+Shift+D"],
  pagestyle: ["Control+Shift+P"],
};
const ids = await page.evaluate(() => [...document.querySelectorAll("#rail [data-panel]")].map((b) => b.dataset.panel));
check("every panel of the rail has a key here", ids.every((id) => id in KEYS), ids);

for (const [id, keys] of Object.entries(KEYS)) {
  for (const key of keys) {
    await page.evaluate((id) => window.taktloft.dock.hide(id), id);
    await focusScore();
    await page.keyboard.press(key);
    check(`${key} opens ${id}`, await becomes(id, true));
    await page.keyboard.press(key);
    check(`${key} closes it again, from inside`, await becomes(id, false));
    check("the focus is in the score", await scoreFocused());
    await page.evaluate((id) => window.taktloft.dock.show(id, false), id);
    await focusScore();
    await page.keyboard.press(key);
    check(`${key} closes it from the score, too`, await becomes(id, false));
  }
}

// The focus in another panel stays there when a panel is closed beside it.
await page.evaluate(() => {
  window.taktloft.dock.show("mixer", false);
  window.taktloft.dock.show("inspector", true);
});
const held = await page.evaluateHandle(() => document.activeElement);
await page.keyboard.press("Control+Shift+M");
await becomes("mixer", false);
check(
  "closing the mixer leaves the focus in the Edit panel",
  await page.evaluate((el) => document.activeElement === el && el.closest(".tl-panel")?.dataset.panel === "inspector", held),
);

// Also when the closed panel is in a window of its own.
await page.evaluate(() => window.taktloft.dock.show("tuner", false));
const popup = page.waitForEvent("popup", { timeout: 10000 });
await page.evaluate(() => window.taktloft.dock.popout("tuner"));
await popup;
await becomes("tuner", true);
await page.evaluate(() => window.taktloft.dock.show("inspector", true));
await page.bringToFront();
const kept = await page.evaluateHandle(() => document.activeElement);
await page.keyboard.press("Control+Shift+U");
check("Ctrl+Shift+U closes the tuner's window", await becomes("tuner", false));
check(
  "and the focus stays in the Edit panel",
  await page.evaluate((el) => document.activeElement === el && el.closest(".tl-panel")?.dataset.panel === "inspector", kept),
);

// Open behind another tab: the first press brings it to the front, only the second closes it.
for (const key of KEYS.mixer) {
  await page.evaluate(() => {
    const { dock } = window.taktloft;
    dock.show("overview", false);
    dock.show("mixer", false);
    dock.show("overview", false);
  });
  await focusScore();
  const behind = await page.evaluate(() => {
    const { api } = window.taktloft.dock;
    return api.getPanel("mixer")?.group === api.getPanel("overview")?.group && !window.taktloft.dock.isVisible("mixer");
  });
  check("the mixer is in a tab behind the track overview", behind);
  await page.keyboard.press(key);
  check(`${key} brings it to the front`, await becomes("mixer", true));
  await page.keyboard.press(key);
  check(`${key} again closes it`, (await becomes("mixer", false)) && (await page.evaluate(() => !window.taktloft.dock.api.getPanel("mixer"))));
}

// From a cell of the drum grid: Ctrl+Shift+A isn't its "select all".
await page.evaluate(() => window.taktloft.dock.show("drumgrid", true));
const cell = page.locator(".drumgrid-cell").first();
if (await cell.count()) await cell.focus();
await page.keyboard.press("Control+Shift+A");
check("Ctrl+Shift+A works in the drum grid", await becomes("automation", true));
await page.evaluate(() => window.taktloft.dock.hide("automation"));

// The commands that made room.
await focusScore();
await page.keyboard.press("Control+B");
await page.waitForTimeout(400);
check("Ctrl+B opens Paste special", await page.locator("dialog.paste-special").isVisible());
await page.keyboard.press("Escape");

// Shift+A shows the curves, A doesn't.
const curves = () => page.evaluate(() => document.body.classList.contains("score-automation"));
await focusScore();
await page.keyboard.press("a");
await page.waitForTimeout(200);
check("A doesn't show the curves", !(await curves()));
await page.keyboard.press("Control+z");
await page.keyboard.press("Shift+A");
await page.waitForTimeout(200);
check("Shift+A shows them", await curves());
await page.keyboard.press("Shift+A");
await page.waitForTimeout(200);
check("and hides them", !(await curves()));

// A key with Ctrl works for the curves, too.
await page.evaluate(() => localStorage.setItem("shortcuts", JSON.stringify({ scoreAutomation: ["Ctrl+Shift+L"] })));
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.cursor !== null, null, { timeout: 30000 });
await focusScore();
await page.keyboard.press("Control+Shift+L");
await page.waitForTimeout(200);
check("a changed key with Ctrl shows the curves", await curves());
await page.keyboard.press("Escape");
await page.evaluate(() => localStorage.removeItem("shortcuts"));

const twice = await page.evaluate(() => {
  const seen = new Map();
  for (const c of window.taktloft.settings.shortcutCommands()) {
    if ((c.context !== "score" && c.context !== "panels") || c.id === "panelLeave") continue;
    for (const key of c.defaults) seen.set(key, [...(seen.get(key) ?? []), c.id]);
  }
  return [...seen].filter(([, ids]) => ids.length > 1);
});
check("no default key has two meanings", twice.length === 0, twice);

await browser.close();
if (failed) {
  console.error(`${failed} checks failed`);
  process.exit(1);
}
