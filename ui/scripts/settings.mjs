// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings (issues #96, #93) in a real browser: a panel that is closed by default and opens
// floating with the gear and with Ctrl+,; the language (switching it reloads the interface and
// is remembered); the theme and the accent colour; and the keyboard shortcuts: rebinding a
// command (the new key works, the old one doesn't, the tooltip shows the new key), a conflict,
// AltGr and Alt+letter refused, reset, and the dialog over the start page.
//
//   node scripts/settings.mjs [URL]
//
// Needs `tools/devserver` with the demo song (a fresh one: the test edits the song). With
// SHOTS=<dir> it also writes the screenshots of docs/design/issues/96 and 93 there.

import { readFileSync } from "node:fs";
import { launchBrowser, settingsTopic } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const shots = process.env.SHOTS;
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: shots ? 2 : 1 });
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}

async function ready() {
  await page.waitForFunction(() => window.taktloft?.ready, null, { timeout: 30000 });
}

async function focusScore() {
  await page.evaluate(() => window.taktloft.app.actions.focusScore());
}

const visible = () => page.evaluate(() => window.taktloft.dock.isVisible("settings"));
const floating = () => page.evaluate(() => window.taktloft.dock.placeOf("settings"));
const loopOn = () => page.evaluate(() => window.taktloft.view.looping);

await page.goto(demoUrl(url));
await ready();
await page.evaluate(() => localStorage.clear());
await page.reload();
await ready();

// ---- The panel ----------------------------------------------------------------------------

check("closed by default", !(await visible()));
check("the gear says it is closed", (await page.getAttribute("#settings", "aria-expanded")) === "false");
await page.click("#settings");
await page.waitForSelector(".settings");
check("the gear opens the settings", await visible());
check("floating over the window", (await floating()) === "float", await floating());
check("the gear says it is open", (await page.getAttribute("#settings", "aria-expanded")) === "true");
const topicNames = () => page.$$eval(".settings .style-nav button", (bs) => bs.map((b) => b.textContent));
const headings = () => page.$$eval(".settings .settings-section h3", (hs) => hs.map((h) => h.textContent));
// The panel is narrow for its first frames, and then its topics are a list at the top.
await page.waitForSelector(".settings .style-nav");
check("the topics", (await topicNames()).join("|") === "General|Appearance|Audio|Playback|Notation|Status bar|Instruments|Shortcuts", await topicNames());
check("General first", (await headings()).join("|") === "Language|Undo and redo", await headings());
check("the focus is in the settings", await page.evaluate(() => document.activeElement?.closest(".settings") !== null));
await page.click("#settings");
check("the gear closes them", !(await visible()));

await focusScore();
await page.keyboard.press("Control+Comma");
await page.waitForSelector(".settings");
check("Ctrl+, opens them", await visible());
check("Ctrl+, focuses them", await page.evaluate(() => document.activeElement?.closest(".settings") !== null));
await page.keyboard.press("Control+Comma");
check("Ctrl+, again closes them", !(await visible()));
await page.click("#view-menu-button");
const views = await page.$$eval('[role="menuitemcheckbox"][data-panel="settings"]', (items) => items.map((i) => i.textContent));
check("the View menu lists them, with the key", views.length === 1 && views[0].includes("Ctrl+,"), views);
await page.keyboard.press("Escape");

// ---- Topics and the search (#745) ----------------------------------------------------------

await page.click("#settings");
await page.waitForSelector(".settings");
const size = () => page.evaluate(() => {
  const box = window.taktloft.dock.api.getPanel("settings").group.element.closest(".dv-resize-container").getBoundingClientRect();
  const zoom = Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom"));
  return { width: Math.round(box.width / zoom), height: Math.round(box.height / zoom), right: box.right, bottom: box.bottom };
});
const first = await size();
check("first opened at 760 × 640", Math.abs(first.width - 760) <= 2 && Math.abs(first.height - 640) <= 2, first);
const everything = [];
for (const topic of ["general", "appearance", "audio", "playback", "notation", "statusbar", "instruments", "shortcuts"]) {
  await settingsTopic(page, topic);
  everything.push(...(await page.$$eval(".settings [data-setting]", (rows) => rows.map((row) => row.dataset.setting))));
}
const listed = await page.evaluate(() => window.taktloft.settings.SETTINGS.map((s) => s.id));
// The devserver runs on this machine, so its system is the page's.
const hidden = ["checkUpdates", "prereleases", ...(process.platform === "win32" ? [] : ["outputDriver"])];
check("every setting is in a topic (updates only in the installed app, the driver on Windows)", listed.filter((id) => !hidden.includes(id)).join() === everything.join(), everything);
await page.focus('.settings .style-nav [data-subject="general"]');
await page.keyboard.press("ArrowDown");
await page.keyboard.press("Enter");
check("the arrow keys and Enter choose a topic", (await headings()).join("|") === "Interface|Score", await headings());
check("the chosen topic says so", (await page.getAttribute('.settings [data-subject="appearance"]', "aria-pressed")) === "true");
await page.keyboard.press("End");
check("End goes to the last topic", (await page.evaluate(() => document.activeElement?.dataset.subject)) === "shortcuts");
await page.fill(".settings .style-search input", "metronome");
check("the search shows settings of every topic", (await headings()).includes("Playback › Metronome") && (await page.isVisible("#setting-metronomeVolume")), await headings());
await page.fill(".settings .style-search input", "undo");
check("and shortcuts", (await headings()).includes("Shortcuts › Keyboard shortcuts") && (await page.$$eval(".shortcut-row", (rows) => rows.length)) < 5);
await page.fill(".settings .style-search input", "xyzzy");
check("nothing found is said", (await page.textContent(".settings [role=status]")).includes("xyzzy"));
await page.keyboard.press("Escape");
check("Esc clears the search and keeps the settings open", (await visible()) && (await page.inputValue(".settings .style-search input")) === "");
// A size the user gave them stays, also after a restart.
const corner = await size();
await page.mouse.move(corner.right + 2, corner.bottom + 2);
await page.mouse.down();
await page.mouse.move(corner.right - 78, corner.bottom - 58, { steps: 5 });
await page.mouse.up();
const own = await size();
check("they can be resized", own.width < first.width - 40, own);
await page.click("#settings");
await page.waitForTimeout(1000); // the layout is saved
await page.reload();
await ready();
await page.click("#settings");
await page.waitForSelector(".settings");
const again = await size();
check("and open at that size again", Math.abs(again.width - own.width) <= 2 && Math.abs(again.height - own.height) <= 2, { own, again });
await page.evaluate(() => localStorage.removeItem("floatSizes"));
await page.click("#settings");
await page.setViewportSize({ width: 640, height: 480 });
// The window hears of its size a little later, and then changes to the small layout or back.
await page.waitForFunction(() => document.body.dataset.compact === "true");
await page.click("#settings");
await page.waitForSelector(".settings");
const box = await page.evaluate(() => document.querySelector(".settings").getBoundingClientRect().toJSON());
check("a small window: as large as fits", box.left >= 0 && box.right <= 640 && box.bottom <= 480, box);
await page.click("#settings");
await page.setViewportSize({ width: 1440, height: 900 });
await page.waitForFunction(() => !document.body.dataset.compact);
await page.waitForTimeout(200);

// They dock like any panel.
await page.evaluate(() => window.taktloft.dock.show("settings", true));
await page.evaluate(() => window.taktloft.dock.moveTo("settings", "right"));
check("they can be docked", (await floating()) === "right", await floating());
await page.evaluate(() => window.taktloft.dock.api.getPanel("settings").group.api.setSize({ width: 300 }));
await page.waitForSelector(".settings .style-subject");
check("docked narrow the topics are a list at the top", (await page.$$(".settings .style-nav")).length === 0);
await page.selectOption(".settings .style-subject", "playback");
check("which changes the topic", (await headings()).join("|") === "While editing|Metronome|Count-in|Speed", await headings());
await page.evaluate(() => window.taktloft.dock.moveTo("settings", "float"));
check("and float again", (await floating()) === "float");

// A smaller app window: the settings stay inside it (#772), and get their size back.
const floatBox = () =>
  page.evaluate(() => {
    const box = document.querySelector(".settings").closest(".dv-resize-container").getBoundingClientRect();
    const dock = document.getElementById("workspace").getBoundingClientRect();
    return { inside: box.left >= dock.left - 1 && box.top >= dock.top - 1 && box.right <= dock.right + 1 && box.bottom <= dock.bottom + 1, width: Math.round(box.width), height: Math.round(box.height), dock: Math.round(dock.width) };
  });
async function floatWhen(test) {
  const until = Date.now() + 5000;
  let now = await floatBox();
  while (!test(now) && Date.now() < until) {
    await page.waitForTimeout(50);
    now = await floatBox();
  }
  return now;
}
const roomy = page.viewportSize();
const large = await floatBox();
await page.setViewportSize({ width: 720, height: 620 });
const small = await floatWhen((f) => f.inside && f.dock <= 720);
check("a smaller window keeps all of them inside", small.inside && small.dock <= 720 && small.height < large.height, [large, small]);
await page.setViewportSize(roomy);
const restored = await floatWhen((f) => f.width === large.width && f.height === large.height);
check("a larger one gives them their size back", restored.inside && restored.width === large.width && restored.height === large.height, [large, restored]);

// ---- Appearance ---------------------------------------------------------------------------

const root = (name) => page.evaluate((n) => document.documentElement.style.getPropertyValue(n), name);
const red = await root("--primary");
await settingsTopic(page, "appearance");
await page.click('[data-accent="blue"]');
check("the accent colour still works", (await root("--primary")) !== red);
check("and is remembered", (await page.evaluate(() => localStorage.getItem("accent"))) === "blue");
await page.click('[data-accent="red"]');
await page.selectOption("#setting-theme", "dark");
check("the theme: dark", (await page.evaluate(() => window.taktloft.app.state.ui.theme)) === "dark");
check("remembered", (await page.evaluate(() => localStorage.getItem("theme"))) === "dark");
if (shots) {
  await page.locator(".dv-resize-container").first().screenshot({ path: `${shots}/96/settings-dark.png` });
}
await page.selectOption("#setting-theme", "paper");
check("the theme: paper", (await page.evaluate(() => window.taktloft.app.state.ui.theme)) === "paper");
check(
  "paper: dark interface, light score panel",
  await page.evaluate(() => {
    const lum = (el) => {
      const [r, g, b] = getComputedStyle(el).backgroundColor.match(/\d+/g).map(Number);
      return (r + g + b) / 3;
    };
    return lum(document.body) < 80 && lum(document.querySelector('.tl-panel[data-panel="score"]')) > 200;
  }),
);
await page.evaluate(() => document.getElementById("theme").click());
check("the button goes on to light", (await page.evaluate(() => window.taktloft.app.state.ui.theme)) === "light");
await page.selectOption("#setting-theme", "light");
check("the theme: light", (await page.evaluate(() => window.taktloft.app.state.ui.theme)) === "light");
if (shots) {
  // The whole window: the settings float over the score.
  await page.screenshot({ path: `${shots}/96/settings-light.png` });
}
await page.selectOption("#setting-theme", "system");
check("the theme follows the system again", (await page.evaluate(() => localStorage.getItem("theme"))) === null);
await page.selectOption("#setting-uiSize", "110");
// 100 % is 0.9 of the unscaled size (#350): 110 % is 0.99.
check("the interface size", (await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom").trim())) === "0.99");
await page.selectOption("#setting-uiSize", "100");

// ---- Playback -----------------------------------------------------------------------------

await settingsTopic(page, "playback");
await page.locator("#setting-metronomeVolume").fill("-12");
await page.check("#setting-metronome");
check("the metronome: the transport bar follows", await page.isChecked("#metronome"));
await page.uncheck("#setting-metronome");
await page.selectOption("#setting-countIn", "2");
await page.locator("#setting-speed").fill("75");
check("the speed: the transport bar follows", (await page.textContent("#speed .practice-percent")) === "75 %");
await page.click("#metronome-more");
check("the metronome's settings have its volume", (await page.inputValue("#metronome-volume")) === "-12");
await page.click("#count-in-more");
check("and the count-in", (await page.getAttribute('#count-in [data-value="2"]', "aria-checked")) === "true");
await page.keyboard.press("Escape");
await page.selectOption("#setting-countIn", "0");
await page.locator("#setting-speed").fill("100");

// ---- Keyboard shortcuts --------------------------------------------------------------------

await settingsTopic(page, "shortcuts");
const row = (id) => page.locator(`.shortcut-row[data-command="${id}"]`);
const keysOfRow = (id) => row(id).locator(".shortcut-key").evaluateAll((bs) => bs.map((b) => b.dataset.key));
const commands = await page.$$eval(".shortcut-row", (rows) => rows.length);
const keymapCount = await page.evaluate(() => window.taktloft.settings.shortcutCommands().length);
check("every command of keymap.json is listed", commands === keymapCount, { commands, keymapCount });
check("grouped by context", (await page.$$eval(".shortcut-group h4", (hs) => hs.length)) === 6);

await page.fill("#shortcut-search", "loop");
const found = await page.$$eval(".shortcut-row", (rows) => rows.map((r) => r.dataset.command));
check("search by name", found.includes("loop") && found.length < 5, found);
await page.fill("#shortcut-search", "ctrl+s");
const byKey = await page.$$eval(".shortcut-row", (rows) => rows.map((r) => r.dataset.command));
check("search by key", byKey.includes("save") && byKey.includes("saveAs"), byKey);
await page.fill("#shortcut-search", "loop");

// The loop: L becomes Shift+J (free).
check("loop has L", JSON.stringify(await keysOfRow("loop")) === '["L"]');
await row("loop").locator(".shortcut-key").click();
check("recording", (await row("loop").locator(".shortcut-key").getAttribute("data-recording")) === "true");
await page.keyboard.press("Shift+KeyJ");
check("rebound to Shift+J", JSON.stringify(await keysOfRow("loop")) === '["Shift+J"]', await keysOfRow("loop"));
check("stored", (await page.evaluate(() => localStorage.getItem("shortcuts"))) === '{"loop":["Shift+J"]}');
check("marked as changed", (await row("loop").getAttribute("data-customized")) === "true");
check("the loop tooltip names the new key", (await page.getAttribute("#loop", "title")).includes("(Shift+J)"), await page.getAttribute("#loop", "title"));

await focusScore();
const before = await loopOn();
await page.keyboard.press("l");
check("the old key does nothing", (await loopOn()) === before);
await page.keyboard.press("Shift+KeyJ");
await page.waitForFunction((b) => window.taktloft.view.looping !== b, before, { timeout: 3000 }).catch(() => undefined);
check("the new key loops", (await loopOn()) !== before);
await page.keyboard.press("Shift+KeyJ");

// A second key, then a conflict: T is the tie's.
await page.evaluate(() => window.taktloft.dock.show("settings", true));
await row("loop").locator(".shortcut-add").click();
await page.keyboard.press("KeyT");
await page.waitForSelector(".shortcut-conflict");
const conflictText = await page.textContent(".shortcut-conflict p");
check("a conflict is shown", conflictText.includes("T") && conflictText.includes("Tie"), conflictText);
if (shots) {
  await page.locator(".dv-resize-container").first().screenshot({ path: `${shots}/96/shortcut-conflict.png` });
}
await page.click("#shortcut-conflict-cancel");
check("cancel keeps both", JSON.stringify(await keysOfRow("loop")) === '["Shift+J"]');
await page.fill("#shortcut-search", "");
check("the tie keeps T", JSON.stringify(await keysOfRow("tie")) === '["T"]');
await row("loop").locator(".shortcut-add").click();
await page.keyboard.press("KeyT");
await page.click("#shortcut-reassign");
check("reassign: the loop gets T", JSON.stringify(await keysOfRow("loop")) === '["Shift+J","T"]', await keysOfRow("loop"));
check("and the tie loses it", JSON.stringify(await keysOfRow("tie")) === "[]", await keysOfRow("tie"));
// The Edit panel's Note tab shows its tiles once there is a cursor.
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.waitForSelector('.note-tab .palette-button[aria-label^="Tie the note"]', { timeout: 5000 }).catch(() => undefined);
const tieTitle = await page.evaluate(() => [...document.querySelectorAll(".palette-button")].find((b) => b.getAttribute("aria-label")?.startsWith("Tie the note"))?.title);
check("the Note tab's tie tile shows no key", tieTitle?.endsWith("tie it") === true, tieTitle);

// AltGr (Ctrl+Alt) and Alt with a letter are refused.
await row("loop").locator('.shortcut-key[data-key="T"]').click();
await page.keyboard.press("Control+Alt+KeyQ");
const altGr = await page.textContent(".shortcut-status");
check("Ctrl+Alt (AltGr) is refused", altGr.includes("AltGr"), altGr);
await page.keyboard.press("Alt+KeyQ");
const altLetter = await page.textContent(".shortcut-status");
check("Alt with a letter is refused", altLetter.includes("Alt only"), altLetter);
check("still recording", (await row("loop").locator('.shortcut-key[data-key="T"]').getAttribute("data-recording")) === "true");
await page.keyboard.press("Escape");
check("Esc cancels", JSON.stringify(await keysOfRow("loop")) === '["Shift+J","T"]');
check("Esc doesn't leave the settings", await visible());
// Backspace removes the key.
await row("loop").locator('.shortcut-key[data-key="T"]').click();
await page.keyboard.press("Backspace");
check("Backspace removes a key", JSON.stringify(await keysOfRow("loop")) === '["Shift+J"]', await keysOfRow("loop"));
// A digit is for frets: taken by a fixed command.
await row("loop").locator(".shortcut-add").click();
await page.keyboard.press("Digit5");
const digit = await page.textContent(".shortcut-status");
check("a fret digit can't be taken", digit.includes("can't be changed"), digit);
await page.keyboard.press("Escape");

// A panel key: the mixer on Ctrl+Shift+F8 instead of F8.
await row("panelMixer").locator(".shortcut-key").first().click();
await page.keyboard.press("Control+Shift+F8");
check("the mixer key changes", JSON.stringify(await keysOfRow("panelMixer")) === '["Ctrl+Shift+F8","Ctrl+Shift+M"]', await keysOfRow("panelMixer"));
await page.evaluate(() => window.taktloft.dock.hide("mixer"));
await focusScore();
await page.keyboard.press("F8");
check("F8 no longer shows the mixer", !(await page.evaluate(() => window.taktloft.dock.isVisible("mixer"))));
await page.keyboard.press("Control+Shift+F8");
check("Ctrl+Shift+F8 does", await page.evaluate(() => window.taktloft.dock.isVisible("mixer")));
const railTitle = await page.getAttribute('#rail [data-panel="mixer"]', "title");
check("the rail's tooltip shows it", railTitle.includes("Ctrl+Shift+F8"), railTitle);

// Remembered after a reload; reset one; reset all.
await page.reload();
await ready();
await page.evaluate(() => window.taktloft.dock.show("settings", true));
await settingsTopic(page, "shortcuts");
await page.waitForSelector(".shortcut-row");
check("the keys are remembered", JSON.stringify(await keysOfRow("loop")) === '["Shift+J"]');
await focusScore();
const before2 = await loopOn();
await page.keyboard.press("Shift+KeyJ");
await page.waitForFunction((b) => window.taktloft.view.looping !== b, before2, { timeout: 3000 }).catch(() => undefined);
check("and work after the reload", (await loopOn()) !== before2);
await page.keyboard.press("Shift+KeyJ");
await page.evaluate(() => window.taktloft.dock.show("settings", true));
await row("loop").locator(".shortcut-reset").click();
check("reset one", JSON.stringify(await keysOfRow("loop")) === '["L"]');
check("the tooltip has L again", (await page.getAttribute("#loop", "title")).includes("(L)"));
await page.click("#shortcuts-reset-all");
check("reset all", (await page.evaluate(() => localStorage.getItem("shortcuts"))) === null && JSON.stringify(await keysOfRow("tie")) === '["T"]');
check("the mixer has F8 again", JSON.stringify(await keysOfRow("panelMixer")) === '["F8","Ctrl+Shift+M"]');

// Export and import.
const exported = await page.evaluate(() => JSON.stringify({ taktloftShortcuts: 1, keys: { loop: ["Shift+J"], undo: ["Ctrl+Alt+Z", "Ctrl+Z"] } }));
await page.setInputFiles('.shortcut-tools input[type="file"]', { name: "keys.json", mimeType: "application/json", buffer: Buffer.from(exported) });
await page.waitForFunction(() => localStorage.getItem("shortcuts") !== null);
check("import: keys of a file", JSON.stringify(await keysOfRow("loop")) === '["Shift+J"]');
check("import drops keys that break the rules", JSON.stringify(await keysOfRow("undo")) === '["Ctrl+Z"]', await keysOfRow("undo"));
await page.click("#shortcuts-reset-all");

// focusSetting: the search over all settings will use it.
await page.evaluate(() => window.taktloft.dock.hide("settings"));
await page.evaluate(() => window.taktloft.settings.focusSetting("scoreSize"));
await page.waitForFunction(() => document.activeElement?.id === "setting-scoreSize", null, { timeout: 3000 }).catch(() => undefined);
check("focusSetting opens the settings at a setting", (await page.evaluate(() => document.activeElement?.id)) === "setting-scoreSize");
check("in its topic", (await headings()).join("|") === "Interface|Score", await headings());
await page.evaluate(() => window.taktloft.settings.focusSetting("shortcuts"));
await page.waitForFunction(() => document.activeElement?.id === "shortcut-search", null, { timeout: 3000 }).catch(() => undefined);
check("or at the shortcuts", (await page.evaluate(() => document.activeElement?.id)) === "shortcut-search");
check("every setting is listed for the search", (await page.evaluate(() => window.taktloft.settings.SETTINGS.map((s) => s.id).join(","))) === "language,checkUpdates,prereleases,undoMessage,theme,accent,uiSize,scoreSize,trackHeaders,outputDevice,outputDriver,outputBuffer,inputDevice,tunerReference,tunerOneString,hearEdits,metronome,metronomeVolume,beatLights,countIn,silentCountIn,countdown,speed,checkBars,checkNotes,statusTips,statusTrack,statusBar,statusBeat,statusNote,statusValue,statusVoice,statusFill,statusBars,statusBeats,statusNotes,statusTracks,statusRange,statusLength,leftHanded,fretNumbers");

// ---- Language (#93) -------------------------------------------------------------------------

check("English by default (the browser's language)", (await page.getAttribute("#loop", "title")).startsWith("Loop"));
await settingsTopic(page, "general");
await page.selectOption("#setting-language", "de");
await page.waitForSelector("#language-apply");
check("a change asks to reload", await page.isVisible("#language-apply"));
if (shots) {
  await page.locator('.setting[data-setting="language"]').screenshot({ path: `${shots}/93/language.png` });
}
await Promise.all([page.waitForEvent("load"), page.click("#language-apply")]);
await ready();
const german = await page.getAttribute("#loop", "title");
// The German tooltip from the catalogue, up to its key: the text may change (#615), the language stays.
const germanLoop = JSON.parse(readFileSync(new URL("../messages/de.json", import.meta.url), "utf8")).loopTooltip.split("{")[0];
check("German after switching", german.startsWith(germanLoop), german);
check("the page says so", (await page.getAttribute("html", "lang")) === "de");
await page.reload();
await ready();
check("remembered after a reload", (await page.getAttribute("#loop", "title")).startsWith(germanLoop));
await page.evaluate(() => window.taktloft.dock.show("settings", true));
await page.waitForSelector(".settings");
check("the settings in German", (await topicNames()).join("|") === "Allgemein|Darstellung|Audio|Wiedergabe|Notation|Statusleiste|Instrumente|Tastenkürzel", await topicNames());
check("keys in German names", (await page.getAttribute("#save-as", "title")).includes("Strg+Umschalt+S"));
if (shots) {
  await page.locator('.setting[data-setting="language"]').screenshot({ path: `${shots}/93/language-de.png` });
}
await page.selectOption("#setting-language", "system");
await Promise.all([page.waitForEvent("load"), page.click("#language-apply")]);
await ready();
check("back to the system's language", (await page.getAttribute("#loop", "title")).startsWith("Loop"));

// ---- The start page: the settings as a dialog -------------------------------------------------

await page.evaluate(() => window.taktloft.dock.hide("settings"));
await page.evaluate(() => {
  document.body.dataset.landing = "true";
});
await page.click("#settings");
await page.waitForSelector("#settings-dialog[open]");
check("on the start page the gear opens a dialog", await page.isVisible("#settings-dialog .settings"));
await page.keyboard.press("Escape");
await page.waitForSelector("#settings-dialog", { state: "detached", timeout: 3000 }).catch(() => undefined);
check("Esc closes it", (await page.$("#settings-dialog")) === null);
await page.keyboard.press("Control+Comma");
check("Ctrl+, opens it there too", (await page.$("#settings-dialog[open]")) !== null);
await page.keyboard.press("Escape");
await page.evaluate(() => {
  document.body.dataset.landing = "false";
});

check("no script errors", errors.length === 0, errors);
await browser.close();
const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed}/${results.length} passed`);
process.exit(failed ? 1 : 0);
