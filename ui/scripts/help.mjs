// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Help links into the handbook (#597) in a real browser, against `tools/devserver --demo`: the
// instrument picker with no plugin installed names the handbook page "Install free instruments"
// and links to it, to the handbook of the app's version (`?version=1.2.3` stands in for a
// release; the development server is no release, so it opens `next`). `window.open` is
// recorded, not followed: nothing leaves the machine.
//
//   node scripts/help.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8331/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}

const errors = [];

/** Opens the demo song (with `search` as the query), the instrument picker of the first track,
 *  and clicks the help link. Returns what `window.open` was asked for. */
async function helpLink(search, locale = "en-US") {
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, locale });
  const page = await context.newPage();
  page.on("pageerror", (e) => errors.push(e.message));
  await page.addInitScript(() => {
    window.__opened = [];
    window.open = (...args) => {
      window.__opened.push(args);
      return null;
    };
  });
  await page.goto(`${url}?demo${search}`);
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
  await page.evaluate(() => window.taktloft.app.actions.selectTrack(0));
  await page.click('[data-tab="track"]');
  await page.waitForSelector("fieldset.sound");
  const section = page.locator("fieldset.sound");
  await section.locator('input[value="plugin"]').click();
  await page.waitForSelector(".sound-picker");
  const status = section.locator(".sound-status");
  const link = status.locator(".help-link");
  await link.waitFor({ timeout: 10000 }).catch(() => undefined);
  const result = {
    text: await status.innerText().catch(() => ""),
    link: await link.innerText().catch(() => ""),
    shown: await link.isVisible().catch(() => false),
  };
  if (result.shown) await link.click();
  result.opened = await page.evaluate(() => window.__opened);
  await context.close();
  return result;
}

const dev = await helpLink("");
check("the picker says no plugins are installed", /No instrument plugins found/.test(dev.text), dev.text);
check("the sentence no longer names the page in text", !/handbook page/.test(dev.text), dev.text);
check("a link to the page is there", dev.shown && dev.link === "How to install free instruments", dev.link);
check(
  "a build that is no release opens next",
  JSON.stringify(dev.opened) === JSON.stringify([["https://docs.taktloft.com/next/how-to/install-free-instruments/", "_blank", "noopener"]]),
  dev.opened,
);

const release = await helpLink("&version=1.2.3");
check(
  "a release opens the handbook of its version",
  release.opened?.[0]?.[0] === "https://docs.taktloft.com/v1.2.3/how-to/install-free-instruments/",
  release.opened,
);

const candidate = await helpLink("&version=1.3.0-rc1");
check("a release candidate opens its own", candidate.opened?.[0]?.[0] === "https://docs.taktloft.com/v1.3.0-rc1/how-to/install-free-instruments/", candidate.opened);

const placeholder = await helpLink("&version=0.0.0");
check("0.0.0 is no release", placeholder.opened?.[0]?.[0] === "https://docs.taktloft.com/next/how-to/install-free-instruments/", placeholder.opened);

const german = await helpLink("", "de-DE");
check("the link is in German too", german.shown && german.link === "So installierst du kostenlose Instrumente", german.link);

check("no script errors", errors.length === 0, errors);
await browser.close();
process.exit(failed === 0 ? 0 : 1);
