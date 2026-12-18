// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// In-app updates (#252) in a real browser, against `tools/devserver --demo --fake-updates` (the
// update is pretended: version 0.9.0 is running, the official channel offers 1.0.0, the
// pre-release channel 1.1.0-rc.1, the download takes two seconds): the title bar's button
// appears by itself, its panel, the settings' Updates section with the pre-release channel, the
// download with progress and Cancel, that the downloaded update waits for the click on restart,
// that restarting with unsaved changes asks nothing and says what comes back, and the install.
// The restart itself, with the songs coming back, is `session.mjs`.
//
//   node scripts/updates.mjs [URL]     (without the flag the settings have no Updates section: it skips)

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8332/";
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
// The what's-new link opens the handbook: recorded, not followed.
await page.addInitScript(() => {
  window.__opened = [];
  window.open = (address) => {
    window.__opened.push(String(address));
    return null;
  };
});

const state = () => page.evaluate(async () => (await fetch("api/update")).json());
const waitFor = async (test, ms = 15000) => {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    if (await test()) return true;
    await page.waitForTimeout(100);
  }
  return false;
};
const text = (selector) => page.locator(selector).first().innerText();

await page.goto(`${url}?demo`);
await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });

if ((await page.evaluate(async () => (await fetch("api/update")).status)) === 404) {
  console.log("skip updates.mjs: needs `tools/devserver --demo --fake-updates` (the update is pretended); this server has none");
  await browser.close();
  process.exit(0);
}

// ---- It looks by itself, and says so only with a button ---------------------------------------

const button = page.locator("#update-button");
check("no button before there is something to do", !(await button.isVisible()));
check("the title bar's button appears once the first look found an update", await waitFor(() => button.isVisible()));
check("it says what it is", (await text("#update-button")) === "Update available", await text("#update-button"));
check("the look was for the official channel", (await state()).version === "1.0.0", await state());

await button.click();
const popover = page.locator("#update-popover");
check("the button opens a panel", await popover.isVisible());
check("it names the version, not a pre-release", (await popover.innerText()).includes("Taktloft 1.0.0 is available.") && !(await popover.innerText()).includes("pre-release"), await popover.innerText());
check("it offers Download update and What's new", (await popover.locator("#update-install").isVisible()) && (await popover.getByText("What's new").isVisible()));
await popover.getByText("What's new").click();
check("What's new opens the handbook page of that version", (await page.evaluate(() => window.__opened)).at(-1) === "https://docs.taktloft.com/v1.0.0/whats-new/", await page.evaluate(() => window.__opened));
await page.keyboard.press("Escape");
check("Escape closes the panel", !(await popover.isVisible()));

// ---- The settings: the pre-release channel ----------------------------------------------------

await page.click("#settings");
await page.waitForSelector(".settings");
const section = page.locator('.settings-section[data-section="updates"]');
check("the settings have an Updates section", (await section.locator("h2").textContent()) === "Updates");
const automatic = section.locator('[data-setting-control="checkUpdates"]');
const prereleases = section.locator('[data-setting-control="prereleases"]');
check("looking by itself is on", await automatic.isChecked());
check("pre-releases are off", !(await prereleases.isChecked()));
check("the section shows the offer", (await section.innerText()).includes("Taktloft 1.0.0 is available."), await section.innerText());

await prereleases.check();
check("turning pre-releases on looks at once and offers the release candidate", await waitFor(async () => (await state()).version === "1.1.0-rc.1"));
check("the panel says it is a pre-release", await waitFor(async () => (await section.innerText()).includes("Taktloft 1.1.0-rc.1 (pre-release) is available.")), await section.innerText());
await page.waitForTimeout(500);
await prereleases.uncheck();
check("turning them off goes back to the official release", await waitFor(async () => (await state()).version === "1.0.0"));
await page.click("#settings");

// ---- Download: progress, Cancel ---------------------------------------------------------------

await button.click();
await popover.locator("#update-install").click();
check("the download shows progress", await waitFor(() => popover.locator("progress").isVisible(), 5000));
// The size is unknown until the first chunk (#607): a bar without a value, no percentage.
check("an unknown size shows no percentage", !(await popover.innerText()).includes("%") && (await popover.locator("progress").getAttribute("value")) === null, await popover.innerText());
check("then a percentage and sizes", await waitFor(async () => /Downloading Taktloft 1\.0\.0: \d+ % \(\d+ of 70 MB\)/.test(await popover.innerText()), 5000), await popover.innerText());
await popover.locator("#update-cancel").click();
check("Cancel stops it and the update stays on offer", await waitFor(async () => (await state()).phase === "available", 5000), await state());
check("and offers it again", await waitFor(() => popover.locator("#update-install").isVisible(), 5000));

// ---- Downloaded: it waits for the user; unsaved changes are no reason to ask (#661) ------------------

await page.keyboard.press("Escape");
await page.click("canvas", { position: { x: 400, y: 200 } });
await page.keyboard.press("Control+Insert");
await page.waitForTimeout(1500);
await button.click();
check("the offer says Download update, not restart", (await popover.locator("#update-install").innerText()) === "Download update", await popover.innerText());
await popover.locator("#update-install").click();
check("the download finishes", await waitFor(async () => (await state()).phase === "ready", 8000), await state());
await page.waitForTimeout(2500);
check("and then nothing restarts by itself", (await state()).phase === "ready" && !(await page.$("dialog#unsaved")), await state());
check("the button says to restart", (await text("#update-button")) === "Restart to update", await text("#update-button"));
if (!(await popover.isVisible())) await button.click();
check("the panel says what comes back", (await popover.innerText()).includes("After the restart these come back:"), await popover.innerText());
// The panel sits in the toolbar, which doesn't wrap text: its sentences have to (they were cut off).
check("its sentences wrap instead of being cut off", await popover.locator(".update-text").evaluateAll((all) => all.every((p) => p.scrollWidth <= p.clientWidth)));
check("it lists the song with its unsaved changes kept", await waitFor(async () => (await popover.locator('.update-songs li[data-dirty="true"]').count()) === 1 && (await popover.innerText()).includes("unsaved changes kept"), 4000), await popover.innerText());
check("the button names the result", (await popover.locator("#update-restart").innerText()) === "Restart and reopen 1 song", await popover.locator("#update-restart").innerText());
check("saving first is on offer", await popover.locator("#update-save").isVisible());
check("so is What's new", await popover.getByText("What's new").isVisible());

await popover.locator("#update-restart").click();
check("Restart installs without asking about unsaved changes", await waitFor(async () => (await state()).phase === "installing", 5000), await state());
check("no question about unsaved changes came up", !(await page.$("dialog#unsaved")));
if (!(await popover.isVisible())) await button.click();
check("the panel says Taktloft restarts by itself and opens the songs again", (await popover.innerText()).includes("restarts by itself and opens your songs again"), await popover.innerText());

check("no script errors", errors.length === 0, errors);
await browser.close();
process.exit(failed === 0 ? 0 : 1);
