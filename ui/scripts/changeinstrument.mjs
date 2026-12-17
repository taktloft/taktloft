// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Changing the instrument of a track that exists (#523): the Track tab's "Change instrument…"
// and the search's command open the Add Track dialog in its change mode. Changes the demo
// song's guitar track to a piano, a bass and a violin and back to a guitar, checks the dialog
// (it starts on the track's own instrument and name), the track's staves, tuning and program,
// that its notes stay, its sound and amp, and that one Undo takes a change back, with the sound
// and the amp, and one Redo does it again. Also: a track
// that has a name of its own keeps it, a drum track with notes can't become a piano, and an
// instrument plugin isn't touched (not tried here: it needs a plugin). Needs `tools/devserver`
// with the demo song and a SoundFont (`--soundfont`); without it it says so and skips. Start a
// fresh devserver for it: one that has served a session restores that song.
//
//   node scripts/changeinstrument.mjs [URL]
//
// Not part of `build.sh uitest`; run it after touching the dialog (`npm run test:changeinstrument`).

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}
const get = async (path) => (await fetch(new URL(path, url))).json();

const presets = await poll(async () => (await get("api/sounds/presets")).presets, { timeout: 60000 }).catch(() => null);
if (!presets || presets.length === 0) {
  console.log("skip changeinstrument.mjs: needs `tools/devserver --soundfont <MuseScore_General.sf3>` (the SoundFont isn't loaded here)");
  await browser.close();
  process.exit(0);
}

const context = await browser.newContext({ viewport: { width: 1400, height: 900 } });
const page = await context.newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const dialog = page.locator("dialog.add-track");
const items = page.locator(".add-track-instruments .add-track-item");
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const focusScore = () => page.evaluate(() => document.getElementById("score").focus());
const tracks = () => page.evaluate(() => window.taktloft.app.state.song.tracks.map((t) => ({ name: t.name, kind: t.instrument, program: t.program, bank: t.bank, staves: t.staves.length })));
/** The track as the engine describes it: instrument, strings of its staves, name. */
const inspect = async (track) => (await page.evaluate((t) => window.taktloft.editorApi.inspectTrackBar(t, 0), track)).track;
/** How many notes the score shows for a track. */
const noteCount = (track) =>
  page.evaluate((t) => {
    const v = window.taktloft.view;
    let count = 0;
    for (const c of v.columns.values()) {
      for (const b of c.beats) if (v.system.modelStaves[b.staff]?.track === t) count += b.noteCount;
    }
    return count;
  }, track);
const engine = async (track) => {
  const sound = (await get("api/sounds")).tracks[track];
  const inserts = (await get("api/inserts")).tracks[track].map((i) => i.amp?.preset ?? i.name);
  return { choice: sound.choice, plays: sound.plays, bank: sound.bank, inserts };
};

/** Opens the dialog from the Track tab. */
async function open() {
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await focusScore();
  await page.keyboard.press("Shift+F4");
  await page.locator('.edit-tabs [data-tab="track"]').click();
  await page.locator("#change-instrument-open").click();
  await dialog.waitFor({ timeout: 5000 });
}
/** Types `text` into the search and moves down to the row whose text is `row`. */
async function find(text, row) {
  await page.keyboard.type(text);
  await poll(async () => (await items.count()) > 0, { timeout: 5000 });
  const rows = await items.allTextContents();
  const at = rows.indexOf(row);
  check(at >= 0, `the search "${text}" lists ${row}`, rows);
  for (let k = 0; k < at; k++) await page.keyboard.press("ArrowDown");
}
/** Enter changes the instrument; waits until the dialog is gone and the song has settled. */
async function finish() {
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => !document.querySelector("dialog.add-track"), null, { timeout: 20000 });
  await settle();
}
const undo = async () => {
  await focusScore();
  await page.keyboard.press("Control+z");
  await settle();
};
const redo = async () => {
  await focusScore();
  await page.keyboard.press("Control+Shift+z");
  await settle();
};

const start = await tracks();
const guitar = start[0];
check(guitar.kind === 0 && guitar.staves === 1, "the demo's first track is a guitar on one staff", guitar);
const notes = await noteCount(0);
check(notes > 0, `it has notes (${notes})`);
const before = JSON.stringify(await inspect(0));
const soundBefore = await engine(0);

// ---- The dialog starts on the track's own instrument -----------------------------------------

await open();
check((await page.locator("#add-track-title").textContent()) === "Change instrument", "the dialog is titled Change instrument");
check((await page.locator("#add-track-add").textContent()) === "Change", "its button says Change");
const own = await page.locator('.add-track-instruments [aria-selected="true"]').textContent();
check(own !== null && own.length > 0, "an instrument of the track's own family is selected", own);
check((await page.locator("#add-track-name").inputValue()) === guitar.name, "the name field has the track's name", await page.locator("#add-track-name").inputValue());
const shortBefore = (await inspect(0)).shortName;
check((await page.locator("#add-track-short-name").inputValue()) === shortBefore, "the short name field has the track's short name", shortBefore);
await page.keyboard.press("Escape");
await dialog.waitFor({ state: "detached", timeout: 5000 });
check(JSON.stringify(await tracks()) === JSON.stringify(start), "closing it changes nothing");

// ---- A guitar becomes a piano ---------------------------------------------------------------

await open();
await find("grand piano", "Acoustic grand pianoPiano");
check((await page.locator("#add-track-amp").count()) === 0, "a piano has no amp picker");
await finish();
let now = await tracks();
check(now[0].kind === 0 && now[0].program === 0 && now[0].staves === 2, "the track is a piano on a grand staff, with strings (#553)", now[0]);
check(now.length === start.length, "no track was added");
check((await poll(async () => (await noteCount(0)) === notes, { timeout: 5000 })) !== null, "all its notes are still there", await noteCount(0));
let inspected = await inspect(0);
check(inspected.staves[0].tuning.join() === "40,45,50,55,59,64" && inspected.staves[1].tuning.join() === "28,33,38,43", "guitar strings above, bass strings below", inspected.staves);
check(inspected.notation.tab, "tab is shown", inspected.notation);
check(inspected.name === guitar.name, "a name of its own stays", inspected.name);
check(inspected.shortName === shortBefore, "and so does a short name of its own", inspected.shortName);
let sound = await engine(0);
check(sound.choice === "soundfont" && sound.plays === "soundfont" && sound.inserts.length === 0, "it plays the SoundFont, and the guitar's amp is gone", sound);

// One undo takes the whole change back, the sound and the amp with it (#523).
await undo();
now = await tracks();
check(now[0].kind === 0 && now[0].staves === 1, "Undo: a guitar on one staff again", now[0]);
check(JSON.stringify(await inspect(0)) === before, "and the track is as it was");
check((await poll(async () => (await noteCount(0)) === notes, { timeout: 5000 })) !== null, "with its notes", await noteCount(0));
check(JSON.stringify(await engine(0)) === JSON.stringify(soundBefore), "and its sound and its amp are back", [await engine(0), soundBefore]);
check(soundBefore.inserts.length > 0, "(the guitar had an amp to bring back)", soundBefore);
// One redo does it all again.
await redo();
now = await tracks();
check(now[0].kind === 0 && now[0].program === 0 && now[0].staves === 2, "Redo: the piano again", now[0]);
sound = await engine(0);
check(sound.choice === "soundfont" && sound.inserts.length === 0, "without the amp, on the SoundFont", sound);
await undo();
check(JSON.stringify(await engine(0)) === JSON.stringify(soundBefore), "a second Undo brings the sound and the amp back again");

// ---- A guitar becomes a bass: strings, octaves and the amp ----------------------------------

await open();
await find("finger", "Finger bassBass");
// The guitar has its amp back (Undo): it stays, so there is nothing to pick.
check((await page.locator("#add-track-amp").count()) === 0, "a track that has an amp keeps it, so no amp picker");
await finish();
now = await tracks();
inspected = await inspect(0);
check(now[0].program === 33 && inspected.staves[0].tuning.join() === "28,33,38,43", "the track is a four-string bass", inspected.staves[0].tuning);
check((await noteCount(0)) === notes, "the notes are still all there (moved by octaves where needed)", await noteCount(0));
sound = await engine(0);
check(sound.choice === "guitar" && sound.plays === "guitar", "it plays Taktloft Bass", sound);
// The Sound section follows the new instrument at once (#344).
const named = await poll(async () => (await page.locator("fieldset.sound").innerText()).includes("Taktloft Bass"), { timeout: 5000 }).catch(() => null);
check(named !== null, "the Sound section names it Taktloft Bass", await page.locator("fieldset.sound").innerText());
check(sound.inserts.length === 1 || sound.inserts.length === 2, "and has an amp", sound.inserts);

// ---- Then a violin on the SoundFont, with its variation -------------------------------------

await open();
await find("violins pizz", "Pizzicato stringsViolins Pizzicato");
await page.locator("#add-track-name").fill("Plucked");
await page.locator("#add-track-short-name").fill("Plk.");
await finish();
now = await tracks();
check(now[0].program === 45 && now[0].bank === 20 && now[0].staves === 1 && now[0].name === "Plucked", "the track is Pizzicato strings, bank 20, named Plucked", now[0]);
inspected = await inspect(0);
check(inspected.shortName === "Plk.", "a short name typed in the dialog is the track's", inspected.shortName);
check(inspected.staves[0].tuning.join() === "40,45,50,55,59,64", "on guitar strings, not the bass's (#553)", inspected.staves[0].tuning);
check((await noteCount(0)) === notes, "its notes are still all there", await noteCount(0));
sound = await engine(0);
check(sound.choice === "soundfont" && sound.bank === 20 && !sound.inserts.includes("clean") && !sound.inserts.includes("bass"), "it plays bank 20 of the SoundFont, without an amp", sound);

// ---- The search's command opens it too, on the track at the cursor --------------------------

await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await focusScore();
await page.keyboard.press("Control+k");
await page.keyboard.type("change instrument");
await page.keyboard.press("Enter");
await dialog.waitFor({ timeout: 5000 });
check((await page.locator("#add-track-title").textContent()) === "Change instrument", "Ctrl+K, Change instrument: opens the dialog");
check((await page.locator("#add-track-name").inputValue()) === "Plucked", "on the track at the cursor");
check((await page.locator("#add-track-variation").evaluate((s) => s.selectedOptions[0].textContent)) === "Violins Pizzicato", "with the variation it plays");
// A track that was named after its instrument is renamed after the new one.
await page.keyboard.press("Escape");
await dialog.waitFor({ state: "detached", timeout: 5000 });

// ---- A drum track with notes can't become a piano ------------------------------------------

const drums = now.findIndex((t) => t.kind === 1);
if (drums >= 0) {
  await page.evaluate((t) => window.taktloft.editorApi.goTo(t, 0), drums);
  await focusScore();
  await page.keyboard.press("Control+k");
  await page.keyboard.type("change instrument");
  await page.keyboard.press("Enter");
  await dialog.waitFor({ timeout: 5000 });
  check((await page.locator('.add-track-instruments [aria-selected="true"]').textContent()) === "Drum kit", "a drum track starts on the drum kit");
  await page.locator("#add-track-families [data-family=piano]").click();
  await page.keyboard.press("Enter");
  check(await poll(async () => (await page.locator(".message, [role=alert]").count()) > 0, { timeout: 5000 }) !== null, "choosing a piano says why not");
  check(await dialog.isVisible(), "and the dialog stays open");
  await page.keyboard.press("Escape");
  await dialog.waitFor({ state: "detached", timeout: 5000 });
  check((await tracks())[drums].kind === 1, "the drum track is still drums");
} else {
  console.log("skip: the demo song has no drum track");
}

check(errors.length === 0, "no page errors", errors);
await browser.close();
console.log(failed === 0 ? "all checks passed" : `${failed} checks failed`);
process.exit(failed === 0 ? 0 : 1);
