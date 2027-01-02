// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The search (issue #99): Ctrl+K and the title bar open it; bars, sections and lyrics to go to,
// commands with their keys, settings of the Edit panel and the preferences, panels, tracks and
// handbook pages (#990); the prefixes; Enter does it; Esc gives the focus back; the recent list. Needs
// `tools/devserver` with the demo song.
//
//   node scripts/search.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
await context.addInitScript(() => {
  if (!sessionStorage.getItem("search-test")) {
    localStorage.clear();
    sessionStorage.setItem("search-test", "1");
  }
  // What the handbook's results open, instead of opening it.
  window.__opened = [];
  window.open = (...args) => {
    window.__opened.push(args[0]);
    return null;
  };
});
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}
const results = () => page.evaluate(() => [...document.querySelectorAll(".search-result")].map((e) => e.dataset.key));
const groups = () => page.evaluate(() => [...document.querySelectorAll(".search-group")].map((e) => e.textContent));
const open = async (query) => {
  await page.locator("#score").focus();
  await page.keyboard.press("Control+k");
  await page.locator("#search-input").waitFor({ timeout: 3000 });
  if (query) await page.keyboard.type(query);
  await page.waitForTimeout(250);
};
const cursor = () => page.evaluate(() => window.taktloft.editorApi.cursorAt());

check((await page.locator("#search-open #title").textContent()) !== "", "the title bar shows the song's title in the search field");
check((await page.locator("#search-key").textContent()) === "Ctrl+K", "with its key", await page.locator("#search-key").textContent());

// A new title in the Edit panel's song info shows in the search field at once (#303), also
// when the song has unsaved changes already (the mark doesn't change then).
const shownTitle = () => page.locator("#search-open #title").textContent();
for (const title of ["Renamed once", "Renamed twice"]) {
  await page.evaluate((t) => window.taktloft.editorApi.set({ song: { title: t } }), title);
  await page.waitForTimeout(200);
  check((await shownTitle()).includes(title), `a new title (${title}) shows in the search field`, await shownTitle());
}
await page.locator("#score").focus();
await page.keyboard.press("Control+z");
await page.waitForTimeout(300);
check((await shownTitle()).includes("Renamed once"), "undo shows the title before", await shownTitle());
await page.keyboard.press("Control+z");
await page.waitForTimeout(300);

// Go to a bar.
await open("4");
check((await results())[0] === "bar:4", "a number finds that bar", await results());
await page.keyboard.press("Enter");
await page.waitForTimeout(300);
check((await page.locator(".search-dialog").count()) === 0, "Enter closes the search");
check((await cursor())?.bar === 3, "and puts the cursor in bar 4", await cursor());
check(await page.evaluate(() => document.activeElement?.id === "score"), "the score has the focus");

// Go to a page: only where there are pages (#808).
await open("page 2");
check(!(await results()).some((k) => k.startsWith("page:")), "no pages in a view without them", await results());
await page.keyboard.press("Escape");
const showAs = async (mode) => {
  await page.evaluate((m) => window.taktloft.app.actions.setViewMode(m), mode);
  await page.evaluate(() => window.taktloft.view.settled());
};
const modeBefore = await page.evaluate(() => window.taktloft.view.mode);
await showAs("pages");
const pageCount = await page.evaluate(() => window.taktloft.view.paper.pages.length);
await open("2");
check((await results()).slice(0, 2).join() === "bar:2,page:2", "a number finds the bar, then the page", await results());
await page.keyboard.press("Escape");
await open(`page ${pageCount + 1}`);
check(!(await results()).some((k) => k.startsWith("page:")), "a page that isn't there isn't offered", await results());
await page.keyboard.press("Escape");
for (const n of [pageCount, 1, 2]) {
  await open(`page ${n}`);
  check((await results())[0] === `page:${n}`, `page ${n} is found`, await results());
  await page.keyboard.press("Enter");
  await page.evaluate(() => window.taktloft.view.settled());
  await page.waitForTimeout(300);
  const at = await page.evaluate((k) => {
    const { view } = window.taktloft;
    const top = view.paper.pages[k].y - view.y;
    return { top, atEnd: view.y + view.canvas.clientHeight / view.scale >= view.contentHeight() - 0.1, first: view.systems[view.paper.pages[k - 1]?.end ?? 0].first };
  }, n - 1);
  check((at.top >= 0 && at.top < 5) || at.atEnd, `page ${n} is at the top of the view`, at);
  check((await cursor())?.bar === at.first, `the cursor is in the first bar of page ${n}`, { cursor: await cursor(), at });
}
await showAs(modeBefore);

// Lyrics.
await open("stairs");
const lyrics = (await results()).find((k) => k.startsWith("lyrics:"));
check(lyrics === "lyrics:0:2:0", "words of the lyrics find their bar", await results());
check((await groups()).includes("Lyrics"), "in a Lyrics group");
await page.click(`.search-result[data-key="${lyrics}"]`);
await page.waitForTimeout(300);
check((await cursor())?.bar === 2 && (await cursor())?.track === 0, "a click goes there", await cursor());

// Commands, with their keys.
await open(">loop");
const keys = await page.locator('.search-result[data-key="command:loop"] .search-result-keys').textContent().catch(() => null);
check(keys === "L", "> lists commands, with their keys", keys);
check((await results()).every((k) => k.startsWith("command:")), "and only commands", await results());
await page.keyboard.press("Escape");
check((await page.locator(".search-dialog").count()) === 0, "Esc closes it");
check(await page.evaluate(() => document.activeElement?.id === "score"), "and the focus goes back where it was");

// A setting of the Edit panel: its tab opens and the control gets the focus.
await open("@time sig");
check((await results())[0] === "setting:timeSignature", "@ finds a setting", await results());
await page.keyboard.press("Enter");
await page.waitForTimeout(500);
check(await page.evaluate(() => document.querySelector('.edit-tabs [aria-selected="true"]')?.dataset.tab === "bar"), "Enter shows the Edit panel's Bar tab");
check(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")?.startsWith("Time signature") === true), "and focuses the time signature");

// Synonyms: swing finds the groove, which is folded.
await open("swing");
check((await results()).includes("setting:groove"), "a synonym finds a setting (swing: Groove)", await results());
await page.click('.search-result[data-key="setting:groove"]');
await page.waitForTimeout(500);
check(await page.evaluate(() => document.querySelector('details[data-section="bar.groove"]')?.open === true), "and opens its folded group");

// A preference.
await open("@theme");
check((await results()).includes("preference:theme"), "preferences are found too", await results());
await page.click('.search-result[data-key="preference:theme"]');
await page.waitForFunction(() => document.activeElement?.id === "setting-theme", null, { timeout: 3000 }).catch(() => undefined);
check(await page.evaluate(() => document.activeElement?.id === "setting-theme"), "Enter opens the settings at it");
await page.evaluate(() => window.taktloft.dock.hide("settings"));

// Tracks and panels; Tab jumps to the next group.
await open("#bass");
check((await results())[0] === "track:2", "# finds a track", await results());
await page.keyboard.press("Enter");
await page.waitForTimeout(300);
check((await cursor())?.track === 2, "Enter puts the cursor on it", await cursor());
await open("mix");
const before = await page.evaluate(() => document.querySelector('.search-result[aria-selected="true"]')?.dataset.key);
await page.keyboard.press("Tab");
const after = await page.evaluate(() => document.querySelector('.search-result[aria-selected="true"]')?.dataset.key);
check(before !== after && after?.split(":")[0] !== before?.split(":")[0], `Tab jumps to the next group (${before} -> ${after})`);
await page.keyboard.press("Escape");

// The recent list.
await open("");
const recent = await results();
check((await groups())[0] === "Recent" && recent[0] === "track:2", "without a query: what was chosen lately, newest first", recent);
check((await groups()).includes("Panels"), "and the panels");
await page.keyboard.press("Escape");

// Handbook pages and their sections (#990), from the app's own index.
const outside = [];
page.on("request", (r) => {
  if (!r.url().startsWith(new URL(url).origin) && r.url().startsWith("http")) outside.push(r.url());
});
await open("copy lyrics");
check((await groups()).includes("Handbook"), "a section's heading finds it, in a Handbook group", await groups());
const section = "handbook:how-to/lyrics#copy-lyrics";
check((await results()).includes(section), "with its page and anchor", await results());
await page.click(`.search-result[data-key="${section}"]`);
const opened = () => page.evaluate(() => window.__opened);
check(
  (await opened()).join() === "https://docs.taktloft.com/next/how-to/lyrics/#copy-lyrics",
  "choosing it opens that section of the handbook",
  await opened(),
);
check(await page.evaluate(() => document.activeElement?.id === "score"), "and the focus stays where it was");
await open("?");
check(
  (await results()).length > 0 && (await results()).every((k) => k.startsWith("handbook:")),
  "? lists handbook pages only",
  await results(),
);
await page.keyboard.type("copy");
await page.waitForTimeout(100);
check((await results()).length > 6 && (await results()).includes(section), "? shows more than six matches", await results());
await page.fill("#search-input", "?write lyrics");
await page.waitForTimeout(100);
check((await results())[0] === "handbook:how-to/lyrics", "? finds a page by its title", await results());
await page.keyboard.press("Enter");
check((await opened()).at(-1) === "https://docs.taktloft.com/next/how-to/lyrics/", "Enter opens it", await opened());
check(outside.length === 0, "the results came without a request to another server", outside);

// The chips set the prefix.
await page.click("#search-open");
await page.locator("#search-input").waitFor();
await page.click('.search-chips button:has-text("Tracks")');
check((await page.inputValue("#search-input")) === "#", "a chip puts its prefix into the field");
await page.click('.search-chips button:has-text("Handbook")');
check((await page.inputValue("#search-input")) === "?", "the Handbook chip narrows to the handbook");
await page.keyboard.press("Escape");

// In German: the German headings, and the German page.
await page.evaluate(() => localStorage.setItem("language", "de"));
await page.reload();
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await open("?songtext kopieren");
check((await groups()).join() === "Handbuch", "in German the group is Handbuch", await groups());
await page.keyboard.press("Enter");
check(
  (await opened()).join() === "https://docs.taktloft.com/next/de/how-to/lyrics/#songtext-kopieren",
  "and opens the German section",
  await opened(),
);

check(errors.length === 0, `no errors on the page${errors.length ? `: ${errors.join("; ")}` : ""}`);
await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
