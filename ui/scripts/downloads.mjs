// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Free instruments to download (#383) in a real browser, against `tools/devserver
// --fake-downloads` (the download is pretended: three seconds of progress, no files): the
// question at the first start (Download with progress and Cancel, Not now, Don't ask again),
// the instrument picker's "Surge XT (not installed)", and the settings' Download and Remove,
// with the warning when another copy of the plugin is installed (#510).
//
//   node scripts/downloads.mjs [URL]     (without the flag the devserver offers nothing: it skips)

import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { launchBrowser, settingsTopic } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8327/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(what, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : `: ${JSON.stringify(detail)}`}`);
  if (!ok) failed++;
}

const errors = [];
const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
const page = await context.newPage();
page.on("pageerror", (e) => errors.push(e.message));

const api = (path, method = "GET") =>
  page.evaluate(
    async ([path, method]) => {
      const r = await fetch(path, { method });
      return r.json();
    },
    [path, method],
  );
const offer = async () => (await api("api/downloads")).offers.find((o) => o.id === "surge-xt");
const waitFor = async (test, ms = 8000) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await test()) return true;
    await page.waitForTimeout(100);
  }
  return false;
};

async function open() {
  await page.goto(demoUrl(url));
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
}

// ---- The first start ------------------------------------------------------------------------

await open();
const first = await offer();
if (first === undefined) {
  // Without the flag the devserver offers nothing to download.
  console.log("skip downloads.mjs: needs `tools/devserver --demo --fake-downloads` (the download is pretended); this server offers none");
  await browser.close();
  process.exit(0);
}
check("the devserver offers Surge XT", first !== undefined && !first.installed && first.ask, first);
const dialog = page.locator("dialog#download-offer");
await dialog.waitFor({ state: "visible", timeout: 10000 }).catch(() => undefined);
check("the first start asks", await dialog.isVisible());
const question = await dialog.locator(".download-question").innerText().catch(() => "");
check("it names Surge XT and its size", /Surge XT/.test(question) && /\d+ MB/.test(question), question);
check("Download is the default", await page.evaluate(() => document.activeElement?.classList.contains("download-yes")));
check(
  "three answers",
  (await dialog.locator(".dialog-buttons button").allInnerTexts()).join("|") === "Download|Not now|Don't ask again",
  await dialog.locator(".dialog-buttons button").allInnerTexts(),
);

// Not now: not again while the app runs.
await dialog.locator(".download-later").click();
check("Not now closes it", !(await dialog.isVisible()));
check("and isn't asked again in this run", (await offer()).ask === false);
await open();
await page.waitForTimeout(800);
check("a reload doesn't ask again", !(await dialog.isVisible()));

// Download, then Cancel: nothing is kept.
await api("api/downloads/answer?id=surge-xt&answer=ask", "POST");
await open();
await dialog.waitFor({ state: "visible", timeout: 10000 }).catch(() => undefined);
await dialog.locator(".download-yes").click();
check("Download shows the progress", await waitFor(() => dialog.locator("progress").isVisible()));
check("with a text", /Surge XT/.test(await dialog.locator(".download-text").first().innerText()));
await page.waitForTimeout(500);
check("the bar moves", (await dialog.locator("progress").evaluate((p) => p.value)) > 0);
check("Close waits while it downloads", await dialog.locator(".download-close").isDisabled());
await dialog.locator(".download-cancel").click();
check("Cancel stops it", await waitFor(async () => (await offer()).state === "cancelled"));
check(
  "and says nothing was kept",
  await waitFor(async () => /cancelled/i.test(await dialog.locator(".download-progress").innerText())),
);
check("nothing is installed", (await offer()).installed === false);
await dialog.locator(".download-close").click();
check("Close ends the dialog", !(await dialog.isVisible()));

// ---- The instrument picker ------------------------------------------------------------------

await page.evaluate(() => window.taktloft.app.actions.selectTrack(0));
// The Sound section is in the Edit panel's Track tab.
await page.click('[data-tab="track"]');
await page.waitForSelector("fieldset.sound");
const section = page.locator("fieldset.sound");
await section.locator('input[value="plugin"]').click();
await page.waitForSelector(".sound-picker");
const entry = section.locator(".download-offer");
await entry.waitFor({ timeout: 5000 }).catch(() => undefined);
check("the picker lists Surge XT as not installed", /Surge XT \(not installed\)/.test(await entry.innerText().catch(() => "")));
check(
  "no \"No instrument plugins found\" next to it",
  !/No instrument plugins found/.test(await section.locator(".sound-status").innerText()),
  await section.locator(".sound-status").innerText(),
);
await section.locator(".picker-search").fill("dexed");
check("the search filters it", (await entry.count()) === 0);
await section.locator(".picker-search").fill("surge");
check("and finds it", (await entry.count()) === 1);
await entry.click();
check("choosing it downloads it", await waitFor(() => section.locator(".download-entry progress").isVisible()));
check("until it is installed", await waitFor(async () => (await offer()).installed, 10000));
check("then it is no longer offered as missing", await waitFor(async () => (await entry.count()) === 0));
await page.keyboard.press("Escape");

// ---- The settings ---------------------------------------------------------------------------

await page.click("#settings");
await page.waitForSelector(".settings");
await settingsTopic(page, "instruments");
const row = page.locator('[data-download-setting="surge-xt"]');
await row.waitFor({ timeout: 5000 }).catch(() => undefined);
check("the settings list the free instruments", (await page.locator('.settings-section[data-section="instruments"] h3').textContent()) === "Free instruments");
check("Surge XT installed, with its version", /Installed \(version 1\.3\.4\)/.test(await row.innerText()), await row.innerText());
await row.locator(".download-remove").click();
check("Remove takes it away", await waitFor(async () => !(await offer()).installed));
check("and the row says so", await waitFor(async () => /Not installed/.test(await row.innerText())));
check("no warning while it is not installed", (await row.locator("[data-download-warning]").count()) === 0);
// Another copy of the plugin, which the user installed (#510): in the fake download folder,
// outside Surge XT's own folder in it.
const other = join(tmpdir(), "taktloft-fake-plugins", "Elsewhere", "Surge XT.clap");
mkdirSync(dirname(other), { recursive: true });
writeFileSync(other, "another version");
await row.locator(".download-start").click();
check("Download in the settings shows the progress", await waitFor(() => row.locator("progress").isVisible()));
check("and installs it", await waitFor(async () => (await offer()).installed, 10000));
const warning = row.locator("[data-download-warning]");
check("another copy gets a warning", await waitFor(async () => (await warning.count()) === 1));
const warned = await warning.innerText().catch(() => "");
check("it names the other copy and says the versions may differ", warned.includes("Elsewhere") && /versions differ/.test(warned) && /left yours as it is/.test(warned), warned);
check("the offers list it", ((await offer()).others ?? []).length === 1, await offer());
check("and the other copy is untouched", readFileSync(other, "utf8") === "another version");
await row.locator(".download-remove").click();
await waitFor(async () => !(await offer()).installed);
check("Remove leaves the other copy alone", existsSync(other));
check("and the warning goes with the install", await waitFor(async () => (await warning.count()) === 0));
rmSync(dirname(other), { recursive: true, force: true });
await page.click("#settings");

// ---- Don't ask again --------------------------------------------------------------------------

await api("api/downloads/answer?id=surge-xt&answer=ask", "POST");
await open();
await dialog.waitFor({ state: "visible", timeout: 10000 }).catch(() => undefined);
await dialog.locator(".download-never").click();
check("Don't ask again is remembered", (await offer()).ask === false);
await open();
await page.waitForTimeout(800);
check("and not asked again", !(await dialog.isVisible()));

check("no page errors", errors.length === 0, errors);
await browser.close();
console.log(failed === 0 ? "all checks passed" : `${failed} check(s) failed`);
process.exit(failed === 0 ? 0 : 1);

function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
