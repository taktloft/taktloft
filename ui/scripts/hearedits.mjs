// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Hearing edits (#768): the speaker button and the setting are one, it is remembered, and the
// app is told. What then sounds is tested in Rust (`workspace`, `audition_tests.rs`): the
// status has meters only while the song plays. Needs `tools/devserver` with the demo song.
//
//   node scripts/hearedits.mjs [URL] [--shots DIR]

import { launchBrowser, poll, settingsTopic } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shotsAt = process.argv.indexOf("--shots");
const shots = shotsAt > 0 ? process.argv[shotsAt + 1] : null;
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: shots ? 2 : 1 });
const page = await context.newPage();
/** What the app was told: "1" or "0", in order. */
const told = [];
page.on("request", (r) => {
  const asked = new URL(r.url());
  if (asked.pathname.endsWith("/api/audition")) told.push(asked.searchParams.get("on"));
});
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

const ready = () => page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
const button = page.locator("#hear-toggle");
const box = page.locator("#hear-on");
const toldNow = async (value) => poll(() => told.at(-1) === value, 5000);

check(await button.isVisible(), "the speaker button is in the toolbar");
check(await box.isChecked(), "and on to start with");
check((await button.getAttribute("title")) === "Hear notes as you edit", "and says what it does");
check(await toldNow("1"), "the app is told at the start", told);
if (shots) await page.screenshot({ path: `${shots}/hearedits.png` });

await button.click();
check(!(await box.isChecked()), "the button switches it off");
check(await toldNow("0"), "and the app is told", told);

await page.reload();
await ready();
check(!(await box.isChecked()), "off is remembered");
check(await toldNow("0"), "and told again at the start", told);

await page.keyboard.press("Control+,");
await page.waitForSelector(".settings");
await settingsTopic(page, "playback");
const setting = page.locator("#setting-hearEdits");
check((await setting.isVisible()) && !(await setting.isChecked()), "the settings show it, off");
await setting.click();
check(await box.isChecked(), "switched on there, the button follows");
check(await toldNow("1"), "and the app is told", told);
if (shots) await page.screenshot({ path: `${shots}/hearedits-settings.png` });

check(errors.length === 0, "no errors on the page", errors);
await browser.close();
process.exit(failed ? 1 : 0);
