// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The message pop-ups (#715): one stack in the top right corner of the score that never moves
// the score, goes away by itself, waits while the pointer is on a message, stops for good once
// the user clicks into it (so its words can be copied), counts a repeated message up, holds
// three at most and keeps errors until they are closed. Needs `tools/devserver --demo`.
//
//   node scripts/messages.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const errors = [];
const address = new URL(url);
address.searchParams.set("demo", "");

const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
const page = await context.newPage();
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.bringToFront();

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

const say = (text, options) => page.evaluate(([t, o]) => void window.taktloft.app.actions.showMessage(t, o), [text, options]);
const texts = () => page.evaluate(() => [...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent));
const rows = () => page.locator(".message-stack .msg");
const closeAll = () => page.evaluate(() => document.querySelectorAll(".message-stack .msg-close").forEach((b) => b.click()));
const scoreBox = () =>
  page.evaluate(() => {
    const r = document.getElementById("score").getBoundingClientRect();
    return [r.x, r.y, r.width, r.height].map(Math.round);
  });

check((await page.locator("#message, #popup").count()) === 0, "the bar above the score and the old popup are gone");

// ---- Where it is: top right of the score, and the score doesn't move ----
const before = await scoreBox();
await say("4 bars copied", { kind: "ok", sticky: true });
await rows().first().waitFor({ timeout: 5000 });
const stack = await rows().first().boundingBox();
const after = await scoreBox();
check(JSON.stringify(before) === JSON.stringify(after), "the score doesn't move or resize when a message comes", [before, after]);
check(
  Math.abs(stack.x + stack.width - (before[0] + before[2] - 14)) <= 2 && Math.abs(stack.y - (before[1] + 14)) <= 2,
  "the stack sits in the score's top right corner",
  [stack, before],
);
check((await page.locator(".message-announcer").getAttribute("aria-live")) === "polite", "messages are announced through a live region that is on the page all the time");
check(await poll(async () => /4 bars copied/.test((await page.locator(".message-announcer").textContent()) ?? ""), { timeout: 2000 }), "and it says the message");
await closeAll();
check((await rows().count()) === 0, "the close button closes a message");

// ---- A real message: copying bars ----
await page.evaluate(() => {
  window.taktloft.editorApi.goTo(0, 0);
  window.taktloft.editorApi.selectBars(1, 1);
  document.getElementById("score").focus();
});
await page.keyboard.press("Control+c");
check(await poll(async () => (await texts()).some((t) => /copied/.test(t)), { timeout: 10000 }), "copying bars says so in the stack", await texts());
await closeAll();

// ---- It goes away by itself, after 4 s for a short text ----
await say("Select something first.");
const shown = Date.now();
check(await poll(async () => (await rows().count()) === 1, { timeout: 2000 }), "a message appears");
check(await poll(async () => (await rows().count()) === 0, { timeout: 8000 }), "and goes away by itself");
const lasted = Date.now() - shown;
check(lasted >= 3500 && lasted <= 6500, "after about 4 s", lasted);

// ---- Pointing at it holds the timer ----
await say("Held by the pointer.", { ms: 1500 });
await rows().first().hover();
await page.waitForTimeout(2500);
check((await rows().count()) === 1, "the pointer on a message holds its timer");
await page.mouse.move(5, 5);
check(await poll(async () => (await rows().count()) === 0, { timeout: 5000 }), "and it goes on when the pointer leaves");

// ---- Time runs only while the window is in front ----
await page.evaluate(() => {
  document.hasFocus = () => false;
});
await say("Not in front.", { ms: 1000 });
await page.waitForTimeout(2500);
check((await rows().count()) === 1, "the timer waits while the window isn't in front");
await page.evaluate(() => {
  delete document.hasFocus;
});
check(await poll(async () => (await rows().count()) === 0, { timeout: 5000 }), "and runs when it is");

// ---- Clicking in stops the timer for good; the words can be copied ----
await say("Can't open riff: the file is cut off", { ms: 1500 });
await page.locator(".message-stack .msg-text").first().click();
await page.mouse.move(5, 5);
await page.waitForTimeout(2500);
check((await rows().count()) === 1, "a click into a message stops its timer for good");
const footer = await page.locator(".message-stack .msg-footer").first().innerText();
check(/Timer stopped/.test(footer) && /Copy text/.test(footer), "it says so and offers Copy text", footer);
await page.locator(".message-stack .msg-text").first().dblclick();
await page.evaluate(() => {
  window.__prevented = null;
  window.addEventListener("keydown", (event) => {
    if (event.key === "c") window.__prevented = event.defaultPrevented;
  });
});
await page.keyboard.press("Control+c");
check((await page.evaluate(() => window.__prevented)) === false, "Ctrl+C in a message isn't taken by the score");
check((await texts()).length === 1, "and copies no bars", await texts());
await page.keyboard.press("Escape");
check((await rows().count()) === 0, "Escape closes it");
check(await page.evaluate(() => document.activeElement === document.getElementById("score")), "and gives the keyboard back to the score");

// ---- The same message again counts up; three at most ----
await say("Select something first.", { sticky: true });
await say("Select something first.", { sticky: true });
await say("Select something first.", { sticky: true });
check((await rows().count()) === 1, "the same message again doesn't stack");
check(/×3/.test((await page.locator(".message-stack .msg-count").first().textContent()) ?? ""), "it counts up: ×3");
await closeAll();
for (const n of [1, 2, 3, 4]) await say(`Message ${n}`, { sticky: true });
const kept = await texts();
check(kept.length === 3 && kept[0] === "Message 4", "at most three, the newest on top", kept);
await closeAll();

// ---- Errors stay until they are closed ----
await say("Can't save Demo: No space left on device", { kind: "error" });
await page.waitForTimeout(5000);
check((await rows().count()) === 1, "an error stays");
check(/Stays until you close it/.test(await page.locator(".message-stack .msg-footer").first().innerText()), "and says it stays");
await page.locator(".message-stack .msg-close").first().click();
check((await rows().count()) === 0, "until it is closed");

// ---- Work in progress turns into its result; a second one counts up ----
await page.evaluate(() => {
  const say = window.taktloft.app.actions.showMessage;
  for (let i = 0; i < 2; i++) {
    const saving = say("Saving Demo…", { busy: true });
    saving.update("Saved Demo", { kind: "ok", ms: 60000 });
  }
});
check(JSON.stringify(await texts()) === JSON.stringify(["Saved Demo×2"]), "saving turns into saved, and a second save counts up instead of standing twice", await texts());
check(/×2/.test((await page.locator(".message-stack .msg-count").first().textContent()) ?? ""), "×2");
await closeAll();

// ---- An error said while a dialog is open is still there when the dialog is gone ----
await page.evaluate(() => {
  const dialog = document.createElement("dialog");
  dialog.id = "test-dialog";
  dialog.textContent = "A dialog that closes itself";
  document.body.append(dialog);
  dialog.showModal();
  window.taktloft.app.actions.showMessage("Can't change the instrument: it failed", { kind: "error" });
});
await page.waitForTimeout(200);
check(await page.evaluate(() => !!document.querySelector("#test-dialog .message-stack")), "the stack moves into an open modal dialog");
await page.evaluate(() => document.getElementById("test-dialog").remove());
check(
  await poll(async () => (await page.locator(".message-stack .msg-text").count()) === 1 && (await page.locator(".message-stack .msg-text").isVisible()), { timeout: 2000 }),
  "an error said in a dialog that then goes away is still shown",
);
await closeAll();

check(errors.length === 0, `no errors on the page${errors.length ? `: ${errors.join("; ")}` : ""}`);
await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
