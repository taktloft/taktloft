// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's Tuning section (#655, #197): a 6-string guitar becomes a 7-string with a
// low B in one click and every note stays on its own string; back again with the × on the
// lowest string; presets, a typed tuning, a note name typed into a string, strings numbered from
// the highest, the limit of 12 strings, and one Undo per change. Needs `tools/devserver --demo`.
//
// The inspection is held back by 0.7 s throughout, to catch results that arrive late (#664).
//
//   node scripts/tuning.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
let failed = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}

const page = await (await browser.newContext({ viewport: { width: 1400, height: 900 } })).newPage();
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
// The inspection answers late, as on a busy machine: one asked before a click can arrive after
// it, and the fields must not go back to the old tuning then (#664).
await page.route(/\/api\/inspect$/, async (route) => {
  const response = await route.fetch();
  await new Promise((r) => setTimeout(r, 700));
  await route.fulfill({ response });
});
const address = new URL(url);
address.searchParams.set("demo", "");
await page.goto(address.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.getByRole("tab", { name: "Track", exact: true }).first().click();

const section = page.locator(".tuning");
const rows = section.locator(".tuning-row");
const pitches = () => rows.locator("input[type=text]").evaluateAll((els) => els.map((e) => e.value));
/** The engine's tuning of the first track's staff. */
const tuning = async () => (await page.evaluate(() => window.taktloft.editorApi.inspectTrackBar(0, 0))).track.staves[0].tuning;
/** (string, fret) of the notes of the first beat of bar 1 on guitar 1, as the score shows them. */
const firstChord = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const c = v.columns.get(0);
    const beat = c.beats.filter((b) => b.staff === 0 && b.voice === 0).sort((a, b) => a.x - b.x)[0];
    return Array.from({ length: beat.noteCount }, (_, k) => `${c.notes[beat.firstNote + k].string}:${c.notes[beat.firstNote + k].fret}`).join(" ");
  });
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const strings = (n) => poll(async () => (await rows.count()) === n, { timeout: 5000 });
const undo = async () => {
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Control+z");
};

check(await strings(6), "a guitar shows six strings");
check((await pitches()).join(" ") === "E4 B3 G3 D3 A2 E2", "the highest string is on top, with its note name", await pitches());
check((await rows.locator("span:first-child").allTextContents()).join("") === "123456", "strings are numbered from the highest");
const original = await firstChord();
check(original === "0:0 1:2 2:2", "the first chord is on strings 0 to 2 of the engine (lowest first)", original);

// One click: a low string, and the notes stay where they are.
await section.getByRole("button", { name: /String below \(B1\)/ }).click();
check(await strings(7), "one click adds a string");
check((await pitches()).join(" ") === "E4 B3 G3 D3 A2 E2 B1", "the new string is a low B", await pitches());
check((await tuning()).join(" ") === "35 40 45 50 55 59 64", "the engine has B standard", await tuning());
await settle();
check((await firstChord()) === "1:0 2:2 3:2", "every note stays on its own string, at its fret", await firstChord());
check(
  (await page.locator("select").evaluateAll((els) => els.map((e) => e.selectedOptions[0]?.textContent))).some((t) => t?.startsWith("Standard (B E A D G B E")),
  "the preset menu says B standard",
);

// One Undo takes it back, with the notes.
await undo();
check(await strings(6), "undo removes the string again");
await settle();
check((await firstChord()) === original, "and the notes are where they were", await firstChord());

// A string added above changes no note; the lowest and the highest can be removed, the others not.
await section.getByRole("button", { name: /String above/ }).click();
check(await strings(7), "a string can be added above");
check((await tuning()).join(" ") === "40 45 50 55 59 64 69", "it is a fourth above the highest", await tuning());
await settle();
check((await firstChord()) === original, "no note moved");
check((await section.locator(".tuning-remove").count()) === 2, "only the lowest and the highest string have a ×");
await section.getByRole("button", { name: "Remove string 1" }).click();
await strings(6);
check((await tuning()).join(" ") === "40 45 50 55 59 64", "× on the highest string removes it", await tuning());

// A note name typed into a string, and the semitone buttons.
const lowest = rows.nth(5).locator("input[type=text]");
await lowest.fill("D2");
await lowest.press("Tab");
await poll(async () => (await tuning())[0] === 38, { timeout: 5000 });
check((await tuning())[0] === 38, "a note name typed into a string sets its pitch", await tuning());
await rows.nth(5).getByRole("button", { name: "Raise by a semitone" }).click();
await poll(async () => (await tuning())[0] === 39, { timeout: 5000 });
check((await tuning())[0] === 39, "+ raises it by a semitone", await tuning());
await lowest.fill("nonsense");
await lowest.press("Tab");
check((await lowest.inputValue()) === "D♯2", "something that isn't a note is put back", await lowest.inputValue());

// Presets: drop D on six strings, then the 7-string standard (the new string goes below).
const preset = section.locator("select").first();
const optionOf = async (text) => preset.locator("option", { hasText: text }).first().getAttribute("value");
await preset.selectOption(await optionOf("Drop D ("));
await poll(async () => (await tuning()).join(" ") === "38 45 50 55 59 64", { timeout: 5000 });
check((await tuning()).join(" ") === "38 45 50 55 59 64", "the Drop D preset", await tuning());
await preset.selectOption(await optionOf("Standard (B E A D G B E)"));
await strings(7);
check((await tuning()).join(" ") === "35 40 45 50 55 59 64", "the 7-string preset adds its string below", await tuning());

// A typed or pasted tuning, with and without octaves, and a mistake.
await preset.selectOption("custom");
const typed = section.locator(".tuning-typed input");
check(await typed.isVisible(), "Custom… shows the field for a typed tuning");
await typed.fill("E A D G B E");
await typed.press("Tab");
await strings(6);
check((await tuning()).join(" ") === "40 45 50 55 59 64", "a tuning without octaves: the string count follows", await tuning());
await preset.selectOption("custom");
await typed.fill("this is not a tuning");
await typed.press("Tab");
check(await section.locator(".edit-problem").isVisible(), "a mistake is explained");
check((await tuning()).join(" ") === "40 45 50 55 59 64", "and changes nothing");
await typed.fill("DADGAD");
await typed.press("Tab");
await poll(async () => (await tuning()).join(" ") === "38 45 50 55 57 62", { timeout: 5000 });
check((await tuning()).join(" ") === "38 45 50 55 57 62", "DADGAD typed as a word", await tuning());

// At most 12 strings.
await preset.selectOption(await optionOf("Standard (E A D G B E)"));
await poll(async () => (await tuning()).join(" ") === "40 45 50 55 59 64", { timeout: 5000 });
for (let n = 7; n <= 12; n++) {
  await section.getByRole("button", { name: /String below/ }).click();
  if (!(await strings(n))) check(false, `the ${n}th string appears`, await tuning());
}
check((await tuning()).length === 12, "twelve strings", await tuning());
check(await section.getByRole("button", { name: /String below/ }).isDisabled(), "no more can be added below");
check(await section.getByRole("button", { name: /String above/ }).isDisabled(), "or above");

check(errors.length === 0, "no script errors", errors);
await browser.close();
console.log(failed ? `${failed} check(s) failed` : "all checks passed");
process.exit(failed ? 1 : 0);
