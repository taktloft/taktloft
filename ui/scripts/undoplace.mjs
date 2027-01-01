// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Undo and redo go to what they changed (#863): notes are scrolled to and selected, a volume or
// pan is shown on the control that was used (the track names, the overview, the mixer, the Edit
// panel), whose panel comes back if it was closed; a tag says what was undone, unless the
// setting is off. Needs `tools/devserver` with the demo song.
//
//   node scripts/undoplace.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = new URL(process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/");
url.searchParams.set("demo", "");
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
await page.goto(url.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.waitForSelector(".track-header-mix input.track-volume");
// The message is off unless switched on.
const atFirst = await page.evaluate(() => window.taktloft.settings.SETTINGS.find((s) => s.id === "undoMessage").load());
await page.evaluate(() => window.taktloft.settings.setSetting("undoMessage", true));

let failed = 0;
function check(name, ok, detail) {
  if (!ok) failed++;
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
/** Waits until `read` (in the page) gives a value `want` accepts; the last value either way. */
async function until(read, want, arg) {
  let last;
  for (let i = 0; i < 80; i++) {
    last = await page.evaluate(read, arg);
    if (want(last)) break;
    await page.waitForTimeout(50);
  }
  return last;
}
check("the message is off at first", atFirst === false, atFirst);
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const goTo = (track, bar) =>
  page.evaluate(([t, b]) => {
    window.taktloft.editorApi.goTo(t, b);
    window.taktloft.view.canvas.focus();
  }, [track, bar]);
const mix = () => page.evaluate(() => JSON.parse(JSON.stringify(window.taktloft.app.state.mixer)));
const tag = () => page.evaluate(() => document.querySelector(".replay-tag")?.textContent ?? null);
const press = async (key) => {
  await page.keyboard.press(key);
  await settle();
};
/** Where the tag, the place and the window are. */
const tagInside = () =>
  page.evaluate(() => {
    const t = document.querySelector(".replay-tag")?.getBoundingClientRect();
    return t ? t.left >= 0 && t.top >= 0 && t.right <= innerWidth + 1 && t.bottom <= innerHeight + 1 : null;
  });
const score = () =>
  page.evaluate(() => {
    const { view } = window.taktloft;
    const box = view.placeBox();
    const canvas = view.canvas.getBoundingClientRect();
    return {
      at: window.taktloft.editorApi.cursorAt(),
      notes: view.selection?.notes?.length ?? null,
      seen: !!box && box.left >= canvas.left && box.right <= canvas.right && box.top >= canvas.top && box.bottom <= canvas.bottom,
      x: view.x,
      y: view.y,
      focused: document.activeElement === view.canvas,
    };
  });

// ---- Notes ---------------------------------------------------------------------------------
const tracks = await page.evaluate(() => window.taktloft.app.state.song.tracks.length);
await page.evaluate(() => {
  // A beat with a note in bar 3 of the first track.
  const { view } = window.taktloft;
  const column = view.columns.get(2);
  const beat = column.beats.find((b) => b.staff === 0 && b.noteCount > 0);
  view.setCursor(view.cursorOn(column, beat, column.notes[beat.firstNote].string));
  view.canvas.focus();
});
const fret = () =>
  page.evaluate(() => {
    const column = window.taktloft.view.columns.get(2);
    const beat = column.beats.find((b) => b.staff === 0 && b.noteCount > 0);
    return column.notes[beat.firstNote].fret;
  });
const before = await fret();
const typed = before === 7 ? 8 : 7;
await press(String(typed));
check("a typed fret changes the note", (await fret()) === typed);
await goTo(tracks - 1, 28);
await until(() => window.taktloft.editorApi.cursorAt()?.bar, (bar) => bar === 28);
await press("Control+z");
let text = await until(() => document.querySelector(".replay-tag")?.textContent ?? null, (t) => t !== null);
let place = await score();
check("Ctrl+Z takes the fret back", (await fret()) === before);
check("... goes to its track and bar", place.at?.track === 0 && place.at.bar === 2, place);
check("... scrolls there and selects the note", place.seen && place.notes === 1 && place.focused, place);
check("... and says what was undone, with both values", text?.includes("Undone changed note") && text.includes(`${typed} → ${before}`) && text.includes("Ctrl+Y"), text);
check("the tag is in the window", await tagInside());
await page.locator(".replay-back").click();
await settle();
text = await until(() => document.querySelector(".replay-tag")?.textContent ?? null, (t) => t?.includes("Redone") ?? false);
place = { ...place, now: await score() };
check("its button makes the change again", (await fret()) === typed && text?.includes("Redone"), text);
check("a place in view doesn't scroll", place.now.x === place.x && place.now.y === place.y, place);
await page.keyboard.press("ArrowRight");
check("the next key takes the tag away", (await tag()) === null);
await press("Control+z");

// ---- Volume and pan, where they were changed -------------------------------------------------
await page.evaluate(() => {
  for (const id of ["overview", "mixer"]) window.taktloft.dock.show(id);
});
const PLACES = {
  "the track names": { open: null, volume: '.track-header[data-track="1"] input.track-volume', pan: '.track-header[data-track="1"] .knob' },
  "the overview": { open: "overview", volume: '.ov-track[data-track="1"] input.track-volume', pan: '.ov-track[data-track="1"] .knob' },
  "the mixer": { open: "mixer", volume: '[data-panel="mixer"] .channel-strip[data-track="1"] .fader-input', pan: '[data-panel="mixer"] .channel-strip[data-track="1"] .knob' },
  "the Edit panel": { open: "inspector", volume: '[data-panel="inspector"] [data-track="1"] .fader-input', pan: '[data-panel="inspector"] [data-track="1"] .knob[aria-label="Pan"]' },
};
for (const [name, { open, ...controls }] of Object.entries(PLACES)) {
  await goTo(1, 4);
  if (open === "inspector") {
    await page.evaluate(() => window.taktloft.dock.show("inspector"));
    await page.locator('[data-panel="inspector"] [role="tab"]', { hasText: "Track" }).first().click();
  } else if (open) await page.evaluate((id) => window.taktloft.dock.show(id), open);
  for (const [field, selector] of Object.entries(controls)) {
    const control = page.locator(selector).first();
    await control.waitFor();
    await control.scrollIntoViewIfNeeded();
    // The tag of the undo before could lie over it.
    await page.keyboard.press("Escape");
    const old = (await mix()).tracks[1][field];
    // A drag: many changes, one step.
    const b = await control.boundingBox();
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await page.mouse.down();
    for (let k = 1; k <= 6; k++) await page.mouse.move(b.x + b.width / 2 - k * 2, b.y + b.height / 2 + k * 4);
    await page.mouse.up();
    const moved = (await mix()).tracks[1][field];
    check(`${name}: a drag moves the ${field}`, moved !== old, [old, moved]);
    // From another track, with the panel closed.
    await page.evaluate((id) => id && window.taktloft.dock.hide(id), open);
    await goTo(0, 12);
    await press("Control+z");
    const back = await until(([f]) => window.taktloft.app.state.mixer.tracks[1][f], (v) => v === old, [field]);
    check(`${name}: one Ctrl+Z takes the whole drag back`, back === old, [old, moved, back]);
    const focused = await until((s) => document.activeElement?.matches(s) ?? false, (v) => v, selector);
    check(`${name}: the ${field} control used has the focus`, focused, await page.evaluate(() => document.activeElement?.outerHTML.slice(0, 200)));
    text = await until(() => document.querySelector(".replay-tag")?.textContent ?? null, (t) => t !== null);
    check(`${name}: the tag names the ${field}`, text?.includes(`Undone ${field}`) && (await tagInside()), text);
    check(`${name}: a ring marks it`, await page.evaluate(() => document.querySelector(".replay-ring") !== null));
    // The keys go on from the control.
    await press("Control+y");
    const again = await until(([f]) => window.taktloft.app.state.mixer.tracks[1][f], (v) => v === moved, [field]);
    check(`${name}: Ctrl+Y works from the control`, again === moved, [moved, again]);
    await press("Control+z");
    await until(([f]) => window.taktloft.app.state.mixer.tracks[1][f], (v) => v === old, [field]);
  }
}

// ---- Mute stays, the master, and order among edits --------------------------------------------
await page.evaluate(() => window.taktloft.dock.show("mixer"));
const fader = page.locator('[data-panel="mixer"] .channel-strip[data-track="2"] .fader-input');
await fader.focus();
const { volume: start, mute: muted } = (await mix()).tracks[2];
for (let k = 0; k < 4; k++) await page.keyboard.press("ArrowDown");
await page.locator('[data-panel="mixer"] .channel-strip[data-track="2"] .mute').first().click();
const master = page.locator('[data-panel="mixer"] .master-strip .fader-input');
await master.focus();
const masterStart = (await mix()).master;
await page.keyboard.press("PageDown");
// At once, before the movement's rest is over.
await press("Control+z");
let now = await until(() => JSON.parse(JSON.stringify(window.taktloft.app.state.mixer)), (s) => s.master === masterStart);
check("the master's volume is a step too", now.master === masterStart && now.tracks[2].volume === start - 2, [start, now]);
text = await until(() => document.querySelector(".replay-tag")?.textContent ?? null, (t) => t?.includes("master") ?? false);
check("... and the tag says it", text?.includes("master"), text);
await press("Control+z");
now = await until(() => JSON.parse(JSON.stringify(window.taktloft.app.state.mixer)), (s) => s.tracks[2].volume === start);
check("four keys in a row are one step, and mute isn't taken back", now.tracks[2].volume === start && now.tracks[2].mute !== muted, [start, muted, now.tracks[2]]);


// ---- A field of the Edit panel ---------------------------------------------------------------
await page.evaluate(() => window.taktloft.dock.show("inspector"));
await page.locator('[data-panel="inspector"] [role="tab"]', { hasText: "Song" }).first().click();
const title = page.locator('[data-panel="inspector"] [data-section="song.info"] input').first();
await title.waitFor();
// Once the panel has read the song.
const oldTitle = await page.evaluate(() => window.taktloft.view.system.title);
await until(() => document.querySelector('[data-panel="inspector"] [data-section="song.info"] input').value, (v) => v === oldTitle);
await title.fill("Another title");
await page.keyboard.press("Enter");
await until(() => window.taktloft.view.system.title, (t) => t === "Another title");
await page.locator('[data-panel="inspector"] [role="tab"]', { hasText: "Bar" }).first().click();
// With bars selected before: the panel doesn't go on to the cursor's tab.
await page.evaluate(() => window.taktloft.view.selectBars(3, 4));
await page.waitForTimeout(400);
await press("Control+z");
await page.waitForTimeout(600);
const shown = await until(() => document.activeElement?.closest?.('[data-section="song.info"]') && document.activeElement.value, (v) => v === oldTitle);
check("undoing the title shows its field with the old title", shown === oldTitle, shown);
await press("Control+y");
check("... and Ctrl+Y redoes it from there", (await until(() => window.taktloft.view.system.title, (t) => t === "Another title")) === "Another title");
await press("Control+z");

// ---- A hidden track ---------------------------------------------------------------------------
await goTo(0, 2);
await press("r");
const others = Array.from({ length: tracks - 1 }, (_, k) => k + 1);
await page.evaluate((shown) => window.taktloft.app.actions.showTracks(shown), others);
await until(() => window.taktloft.app.state.song.tracks[0].shown, (v) => v === false);
await goTo(1, 20);
await press("Control+z");
await until(() => document.querySelector(".replay-tag") !== null, (v) => v);
place = await score();
check("a change in a hidden track shows it again", (await page.evaluate(() => window.taktloft.app.state.song.tracks[0].shown)) && place.at?.track === 0 && place.at.bar === 2 && place.notes > 0, place);

// ---- While the song plays (a playhead by hand: no audio device needed) ------------------------
await goTo(0, 2);
await press("r");
await goTo(0, 20);
await page.evaluate(() => window.taktloft.view.setPlayhead(window.taktloft.view.offsets[20] + 2, 20));
await press("Control+z");
place = await until(() => {
  const { view, editorApi } = window.taktloft;
  const box = view.placeBox();
  const canvas = view.canvas.getBoundingClientRect();
  return { bar: editorApi.cursorAt()?.bar, seen: !!box && box.left >= canvas.left && box.right <= canvas.right, following: view.following };
}, (v) => v.bar === 2 && v.seen);
check("while it plays, the view goes to the change and stops following the music", place.bar === 2 && place.seen && !place.following, place);
await page.evaluate(() => (window.taktloft.view.playhead = null));

// ---- A panel in a window of its own ---------------------------------------------------------
await page.evaluate(() => window.taktloft.dock.show("mixer"));
const [popup] = await Promise.all([page.waitForEvent("popup"), page.evaluate(() => window.taktloft.dock.popout("mixer"))]);
const far = popup.locator('.channel-strip[data-track="1"] .fader-input');
await far.waitFor();
const farOld = (await mix()).tracks[1].volume;
await far.focus();
await popup.keyboard.press("PageDown");
await until(() => window.taktloft.app.state.mixer.tracks[1].volume, (v) => v !== farOld);
await popup.keyboard.press("Control+z");
const farBack = await until(() => window.taktloft.app.state.mixer.tracks[1].volume, (v) => v === farOld);
await popup.locator(".replay-tag").waitFor({ timeout: 5000 }).catch(() => undefined);
const there = await popup.evaluate(() => {
  const place = document.activeElement.getBoundingClientRect();
  const box = document.querySelector(".replay-tag")?.getBoundingClientRect();
  return { control: document.activeElement.className, tag: box && box.left >= 0 && box.right <= innerWidth && box.top >= 0 && box.bottom <= innerHeight, styled: box && getComputedStyle(document.querySelector(".replay-tag")).position, place: place.width };
});
check("in a window of its own, Ctrl+Z works and the tag is there", farBack === farOld && there.control.includes("fader-input") && there.tag && there.styled === "fixed", [farOld, farBack, there]);
await popup.close();

// ---- What isn't about the score or the control in hand ----------------------------------------
await page.evaluate(() => window.taktloft.dock.show("mixer"));
const near = page.locator('.tl-panel[data-panel="mixer"] .channel-strip[data-track="1"] .fader-input');
await near.waitFor();
await near.focus();
await page.keyboard.press("PageDown");
await until(() => window.taktloft.app.state.mixer.tracks[1].volume, (v) => v !== farOld);
await goTo(0, 3);
await press("Control+Shift+ArrowRight");
const chosen = () => page.evaluate(() => JSON.stringify(window.taktloft.view.selection));
const mine = await chosen();
await press("Control+z");
const level = await until(() => window.taktloft.app.state.mixer.tracks[1].volume, (v) => v === farOld);
check("undoing a volume leaves the selection in the score", mine !== "null" && level === farOld && (await chosen()) === mine, [mine, await chosen(), level]);

await goTo(0, 3);
await near.focus();
await page.keyboard.press("Control+k");
await page.locator(".search-dialog input").fill("change instrument");
await page.keyboard.press("Enter");
await page.locator(".add-track-families .add-track-item").nth(3).click();
await page.locator(".add-track-instruments .add-track-item").nth(1).click();
await page.locator("#add-track-add").click();
await page.locator(".add-track").waitFor({ state: "detached" });
await settle();
await page.evaluate(() => window.taktloft.view.canvas.focus());
await press("Control+z");
const shownIn = await until(() => {
  const ring = document.querySelector(".replay-tag") && document.activeElement;
  return ring ? (ring.closest("[data-panel]")?.dataset.panel ?? "score") : null;
}, (v) => v !== null);
text = await tag();
check("an instrument changed by the search from the mixer isn't shown on the fader", shownIn !== "mixer" && /instrument/i.test(text ?? ""), [shownIn, text]);

// ---- The setting --------------------------------------------------------------------------
await page.evaluate(() => window.taktloft.settings.setSetting("undoMessage", false));
await goTo(3, 20);
await press("Control+y");
await until(() => document.querySelector(".replay-ring") !== null, (v) => v);
check("without the message the place is still marked", (await tag()) === null && (await page.evaluate(() => document.querySelector(".replay-ring") !== null)));

check("no page errors", errors.length === 0, errors);
await browser.close();
if (failed > 0) {
  console.error(`${failed} failed`);
  process.exit(1);
}
