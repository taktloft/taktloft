// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The one place where the browser tests start Chromium (#451). The interface follows the
// browser's language (`navigator.language`) and the checks look for English labels, so the
// browser runs as `en-US` whatever the system's language is: every context (and page, which
// makes its own) gets `locale: "en-US"`, which sets `navigator.language` and the
// `Accept-Language` header. A script that wants another language passes its own `locale`.
//
//   import { launchBrowser } from "./browser.mjs";
//   const browser = await launchBrowser({ args: ["--use-angle=swiftshader"] });
//
// `CHROMIUM` names the browser binary (default `/usr/bin/chromium`). The scripts that start
// their own devserver find it with `devserverBinary()`. `UITEST_CPU_SLOWDOWN=4` runs every page
// four times slower (Chromium's CPU throttling), to find the races a slow CI runner hits (#651).

import { existsSync, statSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright-core";

export const TEST_LOCALE = "en-US";

/** `chromium.launch` with the test locale as the default of every new context and page. */
export async function launchBrowser(options = {}) {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM ?? "/usr/bin/chromium",
    ...options,
    args: [`--lang=${TEST_LOCALE}`, ...(options.args ?? [])],
  });
  // `newPage` makes its context through `newContext`, so this covers both.
  const newContext = browser.newContext.bind(browser);
  const slowdown = Number(process.env.UITEST_CPU_SLOWDOWN ?? 0);
  browser.newContext = async (contextOptions = {}) => {
    const context = await newContext({ locale: TEST_LOCALE, ...contextOptions });
    if (slowdown > 1) {
      context.on("page", (page) => {
        void context.newCDPSession(page).then((cdp) => cdp.send("Emulation.setCPUThrottlingRate", { rate: slowdown }));
      });
    }
    return context;
  };
  return browser;
}

/** The devserver binary for a script that starts its own: `DEVSERVER`, else the newer of
 * `target/release` and `target/debug` (`root` is the repository). */
export function devserverBinary(root) {
  if (process.env.DEVSERVER) return process.env.DEVSERVER;
  const found = ["release", "debug"]
    .flatMap((profile) => [join(root, "target", profile, "devserver"), join(root, "target", profile, "devserver.exe")])
    .filter(existsSync)
    .sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs);
  if (found.length === 0) throw new Error("no devserver binary: run `cargo build -p devserver` or set DEVSERVER");
  return found[0];
}

/** Polls `check` (sync or async) until it returns something truthy: that value, or `null` when
 * `timeout` ms pass. For a condition that needs a `fetch` or another `await`: Playwright's
 * `page.waitForFunction` takes the Promise of an async predicate for a truthy result at once
 * (even one that resolves to false), so it doesn't wait. */
export async function poll(check, { timeout = 10000, every = 100 } = {}) {
  const end = Date.now() + timeout;
  for (;;) {
    const value = await check();
    if (value) return value;
    if (Date.now() >= end) return null;
    await new Promise((done) => setTimeout(done, every));
  }
}

/** Tries to play on the devserver (with the song loaded) and says what is missing if it can't:
 * an audio device (a null sink will do) or a SoundFont. Returns `null` when playback works. */
export async function playerProblem(url) {
  const play = await fetch(new URL("api/play?bar=0&metronome=0&countIn=0", url), { method: "POST" });
  if (play.ok) {
    await fetch(new URL("api/pause", url), { method: "POST" });
    return null;
  }
  return `needs an audio device (a null sink will do) and a SoundFont; the devserver says: ${(await play.text()).trim()}`;
}

/** For a script that needs playback from here on: if `playerProblem` finds one, prints a skip
 * line, closes the browser and ends the script (exit code 1 if `failures` checks failed before). */
export async function needPlayer(url, browser, failures = 0) {
  const problem = await playerProblem(url);
  if (problem === null) return;
  console.log(`skip the rest of ${process.argv[1].split(/[\\/]/).pop()}: ${problem}`);
  await browser.close();
  process.exit(failures ? 1 : 0);
}

/** Dispatches a wheel event on the first element matching `selector` and returns how much
 * `scroller` (a selector) moved: [sideways, down] in CSS pixels (#604). `init` is the event's
 * deltaX, deltaY and shiftKey. */
export async function wheelMoves(page, selector, scroller, init) {
  return await page.evaluate(
    ([selector, scroller, init]) => {
      const box = document.querySelector(scroller);
      const [left, top] = [box.scrollLeft, box.scrollTop];
      document.querySelector(selector).dispatchEvent(new WheelEvent("wheel", { bubbles: true, cancelable: true, ...init }));
      return [box.scrollLeft - left, box.scrollTop - top];
    },
    [selector, scroller, init],
  );
}

/** The file choosers `page` opens, from now on (#684). Call it once, right after the page is
 * made, and take each chooser with `next()`:
 *
 *   const choosers = fileChoosers(page);
 *   …
 *   const chooser = choosers.next();
 *   await page.keyboard.press("Control+o");
 *   await (await chooser).setFiles(file);
 *
 * Not `page.waitForEvent("filechooser")` just before the action: Playwright switches the
 * page's file chooser interception on when the first listener is added, without waiting for
 * it, so on a slow page the action can open the chooser before the interception is on, and the
 * event never comes. */
export function fileChoosers(page) {
  const opened = [];
  const waiting = [];
  page.on("filechooser", (chooser) => {
    const next = waiting.shift();
    if (next) next(chooser);
    else opened.push(chooser);
  });
  return {
    /** The next chooser that opens (or one that opened since the last `next()`). */
    next(timeout = 30000) {
      const ready = opened.shift();
      if (ready) return Promise.resolve(ready);
      return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
          waiting.splice(waiting.indexOf(take), 1);
          reject(new Error(`no file chooser opened in ${timeout} ms`));
        }, timeout);
        const take = (chooser) => {
          clearTimeout(timer);
          resolve(chooser);
        };
        waiting.push(take);
      });
    },
  };
}

/** Shows a topic of the settings, which are open (the list at the left, or at the top when narrow). */
export async function settingsTopic(page, topic) {
  const list = page.locator(".settings .style-subject");
  await page.waitForSelector(".settings");
  await page.waitForTimeout(150); // the view takes the size of its place
  if (await list.count()) await list.selectOption(topic);
  else await page.locator(`.settings .style-nav [data-subject="${topic}"]`).click();
  await page.waitForTimeout(30);
}
