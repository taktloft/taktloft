// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Editing in the score (plan M2 editor core): keyboard entry, mouse, selection, clipboard,
// bars (→ past the end of the song appends one, #467), undo, and the keystroke latency. Needs
// `tools/devserver` with the demo song.
//
//   node scripts/editing.mjs [URL]
//
// Real key events and mouse input go through Chromium (Playwright), the same pipeline the
// app's users have.

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const context = await browser.newContext({
  viewport: { width: 1500, height: 950 },
  permissions: ["clipboard-read", "clipboard-write"],
});
const page = await context.newPage();
page.on("console", (msg) => msg.type() === "error" && console.log("console error:", msg.text()));
page.on("request", (r) => process.env.TRACE && r.url().includes("api/edit") && console.log("edit request", r.postDataBuffer()?.length, r.postDataBuffer()?.[1]));
page.on("pageerror", (e) => console.log("page error:", e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}

/** Waits for the queued edits and the frame after them. */
const settle = () => page.evaluate(() => window.taktloft.view.enqueue(() => null, 0));
async function key(combo) {
  await page.keyboard.press(combo);
  await settle();
}
/** The canvas can move (panels, scrollbars): ask again each time. */
const at = async (x, y) => {
  const box = await page.locator("#score").boundingBox();
  return [box.x + x, box.y + y];
};

/**
 * What the first guitar staff has in a bar: its beats left to right, voice 0 unless given. An
 * edit that moves the staves drops the bars, and the view loads them again after the edit: a
 * bar that isn't here yet is loaded first.
 */
const beats = (column, voice = 0, staff = 0) =>
  page.evaluate(
    async ([column, voice, staff]) => {
      const v = window.taktloft.view;
      await v.ensureColumn(column);
      const c = v.columns.get(column);
      if (!c) return null;
      return c.beats
        .filter((b) => b.staff === staff && b.voice === voice)
        .sort((a, b) => a.x - b.x)
        .map((b) => ({
          rest: b.rest,
          notes: Array.from({ length: b.noteCount }, (_, k) => ({ string: c.notes[b.firstNote + k].string, fret: c.notes[b.firstNote + k].fret })),
        }));
    },
    [column, voice, staff],
  );
const cursor = () =>
  page.evaluate(() => {
    const v = window.taktloft.view;
    const c = v.cursor;
    return c && { column: c.column, voice: c.voice, string: c.string, endSlot: c.beat === null, staff: c.staff };
  });
const bars = () => page.evaluate(() => window.taktloft.view.system.masterBars.length);
/** Page coordinates of a beat's string on the tab staff of model staff 0 in a column. */
const where = (column, index, string) =>
  page.evaluate(
    ([column, index, string]) => {
      const v = window.taktloft.view;
      const system = v.system;
      const tab = system.staves[system.modelStaves[0].tab];
      const c = v.columns.get(column);
      const list = c.beats.filter((b) => b.staff === 0 && b.voice === 0).sort((a, b) => a.x - b.x);
      const beat = list[index];
      const line = tab.lines - 1 - string;
      return { x: (v.offsets[column] + beat.x - v.x) * v.scale, y: (tab.top + line * tab.lineSpacing - v.y) * v.scale };
    },
    [column, index, string],
  );

// Click the first note of the first guitar's tab staff, as the keyboard test does.
const first = await page.evaluate(() => {
  const v = window.taktloft.view;
  const system = v.system;
  const tab = system.staves[system.modelStaves[0].tab];
  const column = v.columns.get(0);
  const beat = column.beats.find((b) => b.staff === 0 && b.noteCount > 0 && b.voice === 0);
  const note = column.notes[beat.firstNote];
  return {
    x: (v.offsets[0] + beat.x - v.x) * v.scale,
    y: (tab.top + (tab.lines - 1 - note.string) * tab.lineSpacing - v.y) * v.scale,
    string: note.string,
  };
});
await page.mouse.click(...(await at(first.x, first.y)));
const barsBefore = await bars();

// ---- Bars, end slot, typing ----------------------------------------------------------------
await key("Control+Insert");
check("Ctrl+Insert adds a bar", (await bars()) === barsBefore + 1);
let c = await cursor();
check("the cursor is at the end slot of the new bar", c?.endSlot === true && c.column === 0, c);
await page.keyboard.press("0");
await settle();
await page.waitForTimeout(700);
// The cursor stays on the beat it made; the right arrow goes on to the end slot.
await key("ArrowRight");
await page.keyboard.press("3");
await settle();
await page.waitForTimeout(700);
await key("ArrowRight");
await page.keyboard.press("5");
await settle();
let list = await beats(0);
check("typing 0 3 5 at the end slot makes three beats", list?.length === 3, list);
check("with those frets", list?.map((b) => b.notes[0]?.fret).join() === "0,3,5", list);
c = await cursor();
check("the cursor stays on the new beat", c?.endSlot === false, c);

// ---- Two-digit frets at an end slot ----------------------------------------------------------
await page.waitForTimeout(700);
await key("End");
await page.keyboard.press("1");
await page.keyboard.press("2");
await settle();
list = await beats(0);
check("1 2 quickly at the end slot makes one beat with fret 12", list?.length === 4 && list[3].notes[0]?.fret === 12, list);

// ---- Rests, dots, ties, voices ---------------------------------------------------------------
await key("End");
await key("r");
list = await beats(0);
check("R at the end slot adds a rest", list?.length === 5 && list[4].rest === true, list);
await key(".");
await key("Shift+T");
check("dot and triplet keep the beat", (await beats(0))?.length === 5);
await key("t");
await key("Control+2");
c = await cursor();
check("Ctrl+2 edits voice 2 (end slot)", c?.voice === 1 && c.endSlot === true, c);
await page.keyboard.press("7");
await settle();
list = await beats(0, 1);
check("typing in voice 2 starts it", list?.length === 1 && list[0].notes[0]?.fret === 7, list);
await key("Control+1");
await key("Control+z");
await key("Control+z");

// ---- Delete on a rest deletes the beat (#468) ----------------------------------------------------
// A note, Delete: a rest; Delete again: the beat is gone. Backspace shares the binding. Each is one
// undo step.
for (const del of ["Delete", "Backspace"]) {
  await page.waitForTimeout(700);
  await key("End");
  const before = (await beats(0)).length;
  await page.keyboard.press("9");
  await settle();
  list = await beats(0);
  check(`${del}: typing 9 at the end slot adds a note beat`, list?.length === before + 1 && list.at(-1).notes[0]?.fret === 9, list);
  await page.waitForTimeout(700);
  await key(del);
  list = await beats(0);
  check(`${del} on a note makes the beat a rest`, list?.length === before + 1 && list.at(-1).rest === true, list);
  await key(del);
  list = await beats(0);
  check(`${del} on the rest deletes the beat`, list?.length === before, list);
  c = await cursor();
  check(`${del}: the cursor is on the end slot, as after Shift+Delete`, c?.endSlot === true, c);
  await key("Control+z");
  list = await beats(0);
  check(`${del}: one undo brings the rest back`, list?.length === before + 1 && list.at(-1).rest === true, list);
  await key("Control+z");
  list = await beats(0);
  check(`${del}: one more brings the note back`, list?.length === before + 1 && list.at(-1).notes[0]?.fret === 9, list);
  await key("Control+z");
  check(`${del}: and one more removes the typed beat`, (await beats(0))?.length === before);
}

// ---- Selection, copy and paste --------------------------------------------------------------------
const start = await where(0, 0, first.string);
await page.mouse.click(...(await at(start.x, start.y)));
await key("Shift+ArrowRight");
await key("Shift+ArrowRight");
const selection = await page.evaluate(() => {
  const s = window.taktloft.view.selection;
  return s && { staves: s.staves, whole: s.wholeBars };
});
check("Shift+Right twice selects", selection?.staves?.length === 2, selection);
const original = await beats(1);
await key("Control+c");
await page.waitForFunction(() => /copied/.test([...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")), null, { timeout: 10000 });
const clip = await page.evaluate(() => navigator.clipboard.readText()).catch(() => "");
check("Ctrl+C puts ASCII tab on the system clipboard", clip.includes("|") || clip.includes("-"), clip.slice(0, 40));
const xml = await page.evaluate(async () => {
  const type = "web application/vnd.recordare.musicxml+xml";
  const [item] = await navigator.clipboard.read();
  return item.types.includes(type) ? await (await item.getType(type)).text() : item.types.join();
});
check("and MusicXML beside it", xml.includes("<score-partwise") && xml.includes("<fret>"), xml.slice(0, 80));
await key("Control+ArrowRight");
await key("Home");
await key("Control+v");
await page.waitForTimeout(500);
await settle();
console.log("after paste message:", await page.evaluate(() => [...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")));
const pasted = await beats(1);
const source = await beats(0);
check(
  "Ctrl+V overwrites with the copied frets",
  pasted && source && pasted.slice(0, 3).map((b) => b.notes.map((n) => n.fret).join("/")).join() === source.slice(0, 3).map((b) => b.notes.map((n) => n.fret).join("/")).join(),
  { original: original?.slice(0, 3), pasted: pasted?.slice(0, 3), source: source?.slice(0, 3), clip },
);
await key("Control+z");
check("Ctrl+Z restores the bar", JSON.stringify(await beats(1)) === JSON.stringify(original));
// A notation program's notes as text.
await page.evaluate((text) => navigator.clipboard.writeText(text), xml);
await page.mouse.click(...(await at(start.x, start.y)));
await key("Control+ArrowRight");
await key("Home");
await key("Control+v");
await page.waitForTimeout(500);
await settle();
const frets = (bar) => bar?.slice(0, 3).map((b) => b.notes.map((n) => n.fret).join("/")).join();
check("MusicXML text on the clipboard is pasted", frets(await beats(1)) === frets(source), { pasted: frets(await beats(1)), source: frets(source) });
await key("Control+z");

// ---- Mouse: double click and drag ---------------------------------------------------------------
const string = 5 > first.string ? first.string + 1 : first.string - 1;
const spot = await where(0, 1, string);
await page.mouse.dblclick(...(await at(spot.x, spot.y)));
await settle();
list = await beats(0);
const barPick = await page.evaluate(() => {
  const v = window.taktloft.view;
  const s = v.selection;
  return s && { bars: v.selectedTrackBars(), whole: s.wholeBars };
});
check(
  "double click on a beat selects its bar on its track (#471)",
  barPick?.whole && barPick.bars.bars.join() === "0,0" && barPick.bars.tracks.join() === "0,0",
  barPick,
);
check("and adds no note", list?.length === 4 && list[1].notes.length === 1, list);
await key("Escape");
// In an empty bar (the end slot), a double click still adds a note.
await key("Control+Insert");
const empty = await page.evaluate(
  ([string]) => {
    const v = window.taktloft.view;
    const system = v.system;
    const tab = system.staves[system.modelStaves[0].tab];
    return { x: (v.offsets[0] + (v.offsets[1] - v.offsets[0]) / 2 - v.x) * v.scale, y: (tab.top + (tab.lines - 1 - string) * tab.lineSpacing - v.y) * v.scale };
  },
  [string],
);
check("Ctrl+Insert made an empty bar", (await beats(0))?.length === 0);
await page.mouse.dblclick(...(await at(empty.x, empty.y)));
await settle();
list = await beats(0);
check("double click in an empty bar adds a note", list?.length === 1 && list[0].notes.length === 1 && list[0].notes[0].string === string, list);
await key("Control+z");
await key("Control+z");
check("two undos take the note and the bar away", (await bars()) === barsBefore + 1 && (await beats(0))?.length === 4);
list = await beats(0);
const note = list[3].notes[0];
const other = note.string === 0 ? 1 : note.string - 1;
const from = await where(0, 3, note.string);
const to = await where(0, 3, other);
await page.waitForTimeout(600);
// A plain drag on a note selects (issue #104); Ctrl+drag moves the note.
await page.mouse.move(...(await at(from.x, from.y)));
await page.keyboard.down("Control");
await page.mouse.down();
await page.mouse.move(...(await at((from.x + to.x) / 2, (from.y + to.y) / 2)), { steps: 4 });
await page.mouse.move(...(await at(to.x, to.y)), { steps: 4 });
await page.mouse.up();
await page.keyboard.up("Control");
await settle();
list = await beats(0);
console.log("message:", await page.evaluate(() => [...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")));
check("Ctrl+dragging a note to another string moves it", list?.[3]?.notes.some((n) => n.string === other) && !list[3].notes.some((n) => n.string === note.string && n.fret === note.fret), { note, other, now: list?.[3] });
await key("Control+z");
await key("Control+z");

// ---- Rubber band ---------------------------------------------------------------------------------
const band = await page.evaluate(() => {
  const v = window.taktloft.view;
  const s = v.system;
  const a = s.staves.find((k) => k.model === 0);
  const b = [...s.staves].reverse().find((k) => k.model === 1);
  return {
    x0: (v.offsets[1] + 0.2 - v.x) * v.scale,
    x1: (v.offsets[2] - 0.2 - v.x) * v.scale,
    y0: (a.top - 2.5 - v.y) * v.scale,
    y1: (b.top + (b.lines - 1) * b.lineSpacing - v.y) * v.scale,
  };
});
await page.mouse.move(...(await at(band.x0, band.y0)));
await page.mouse.down();
await page.mouse.move(...(await at(band.x1, band.y1)), { steps: 6 });
await page.mouse.up();
const picked = await page.evaluate(() => window.taktloft.view.selection?.staves);
check("rubber band over two staves selects both", picked && picked[1] - picked[0] >= 1, picked);

// ---- Bars: duplicate and delete ------------------------------------------------------------------
await page.evaluate(() => window.taktloft.view.selectBars(1, 1));
const n = await bars();
await key("Control+d");
check("Ctrl+D duplicates the selected bar", (await bars()) === n + 1);
await key("Control+z");
check("undo takes the copy away", (await bars()) === n);
await page.evaluate(() => window.taktloft.view.selectBars(1, 1));
await key("Control+Delete");
check("Ctrl+Delete deletes the bar", (await bars()) === n - 1, await page.evaluate(() => [...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")));
await key("Control+z");
check("undo brings it back", (await bars()) === n);

// ---- Lyrics: typing syllables and pasting a text ---------------------------------------------------
{
  const lyricsAt = async () => (await page.evaluate(() => window.taktloft.editorApi.inspect(true))).beats;
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await page.evaluate(() => document.getElementById("score").focus());
  check("a beat with a note is sung", (await lyricsAt()).sung === true);
  await key("Shift+L");
  const entry = page.locator(".lyrics-entry");
  check("Shift+L opens the lyrics entry", await entry.isVisible());
  await page.locator("#lyrics-line").selectOption({ value: "1" });
  const input = page.locator("#lyrics-input");
  await input.waitFor({ state: "visible" });
  await input.pressSequentially("Hel");
  await input.press("-");
  await settle();
  await page.waitForFunction(() => document.getElementById("lyrics-input").value === "", null, { timeout: 5000 });
  check("a hyphen commits the syllable and moves on", true);
  await input.pressSequentially("lo");
  await input.press(" ");
  await settle();
  await input.pressSequentially("world");
  await input.press("Enter");
  await settle();
  check("Enter leaves the entry", !(await entry.isVisible()));
  const typed = [];
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  for (let k = 0; k < 3; k++) {
    typed.push((await lyricsAt()).lyrics?.[1]);
    await key("ArrowRight");
  }
  check("the syllables are on the first three beats, line 2", typed.join("|") === "Hel-|lo|world", [typed, await lyricsAt()]);
  // Backspace on an empty field goes back; the beat's own syllable is shown.
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await page.evaluate(() => document.getElementById("score").focus());
  await key("ArrowRight");
  await key("Shift+L");
  await page.waitForFunction(() => document.getElementById("lyrics-input").value === "lo", null, { timeout: 5000 });
  check("the entry shows the syllable already there", true);
  await input.press("Shift+Tab");
  await page.waitForFunction(() => document.getElementById("lyrics-input").value === "Hel-", null, { timeout: 5000 });
  check("Shift+Tab goes back to the previous note", true);
  await page.locator("#lyrics-paste-toggle").click();
  await page.locator("#lyrics-paste-text").fill("la-la-la oh yeah");
  await page.locator("#lyrics-spread").click();
  await settle();
  // The cursor ends on the beat that got the last syllable.
  const spread = await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect(true).then((i) => i.beats.lyrics[1] === "yeah")), { timeout: 5000 });
  check("pasted text is spread from the cursor on", spread === true, (await lyricsAt()).lyrics);
  await input.press("Escape");
  check("Escape leaves", !(await entry.isVisible()));
  await page.evaluate(() => document.getElementById("score").focus());
  // Three typed syllables and one paste: four undo steps (the commit before leaving wrote the last one).
  for (let k = 0; k < 4; k++) await key("Control+z");
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  check("undo takes the lyrics back", (await lyricsAt()).lyrics.every((l) => l === ""), (await lyricsAt()).lyrics);
}

// ---- Paste special ------------------------------------------------------------------------------
{
  /** The tab beats of a model staff's bar: rest or the frets, left to right. */
  const tabBeats = (column, model) =>
    page.evaluate(
      ([column, model]) => {
        const v = window.taktloft.view;
        const c = v.columns.get(column);
        return c.beats
          .filter((b) => b.staff === model && b.voice === 0)
          .sort((a, b) => a.x - b.x)
          .map((b) => (b.rest ? "r" : Array.from({ length: b.noteCount }, (_, k) => c.notes[b.firstNote + k].fret).join("/")));
      },
      [column, model],
    );
  /** Copies one bar of one track (only its staff when `alone`). */
  const copyBar = async (track, bar, alone = true) => {
    await page.evaluate(([t, b, alone]) => {
      const api = window.taktloft.editorApi;
      api.goTo(t, b);
      api.selectBars(b + 1, b + 1);
      const view = window.taktloft.view;
      if (alone) view.selection.staves = [t, t];
      document.querySelectorAll(".message-stack .msg-close").forEach((button) => button.click());
    }, [track, bar, alone]);
    await key("Control+c");
    await page.waitForFunction(() => /copied/.test([...document.querySelectorAll(".message-stack .msg-text")].map((e) => e.textContent).join(" | ")), null, { timeout: 10000 });
  };
  const dialog = page.locator("dialog.paste-special[open]");
  const openDialog = async () => {
    await key("Control+Shift+M");
    await dialog.waitFor({ timeout: 5000 });
  };
  const goTo = (track, bar) => page.evaluate(([t, b]) => window.taktloft.editorApi.goTo(t, b), [track, bar]);
  // The bar of guitar 1 with the dotted rhythm and a rest (five beats), and the bars around it.
  const dottedBar = await page.evaluate(() => {
    const v = window.taktloft.view;
    for (let c = 1; c < 24; c++) {
      const list = v.columns.get(c)?.beats.filter((b) => b.staff === 0 && b.voice === 0) ?? [];
      if (list.length === 5 && list.some((b) => b.rest)) return c;
    }
    return -1;
  });
  check("the demo's dotted bar is there", dottedBar > 0, dottedBar);
  const source = await tabBeats(dottedBar, 0);

  // Rhythm only: the dotted bar's rhythm onto the eight eighths before it.
  await copyBar(0, dottedBar);
  const target = dottedBar - 1;
  const targetBefore = await tabBeats(target, 0);
  await goTo(0, target);
  await openDialog();
  check("Ctrl+Shift+M opens the paste special dialog", (await dialog.count()) === 1);
  check("the dialog's first field has the focus", await page.evaluate(() => document.activeElement?.id === "paste-special-what"));
  await page.selectOption("#paste-special-what", "1");
  check("with rhythm only the mode is off", await page.locator("input[name=paste-mode]").first().isDisabled());
  await key("Enter");
  await page.waitForTimeout(300);
  await settle();
  check("Enter pastes and closes the dialog", (await dialog.count()) === 0);
  const rhythmOnly = await tabBeats(target, 0);
  // Four beats of the clip sound: the first four notes of the target go onto them.
  const wanted = [targetBefore[0], targetBefore[1], "r", targetBefore[2], targetBefore[3]];
  check("rhythm only: the clip's beats, the target's notes", JSON.stringify(rhythmOnly) === JSON.stringify(wanted), { source, targetBefore, rhythmOnly });
  await key("Control+z");
  check("Ctrl+Z takes rhythm only back in one step", JSON.stringify(await tabBeats(target, 0)) === JSON.stringify(targetBefore));
  await goTo(0, target);
  await openDialog();
  check("the dialog remembers what you chose", (await page.inputValue("#paste-special-what")) === "1");
  await key("Escape");
  check("Esc cancels the dialog", (await dialog.count()) === 0);
  check("Esc in the dialog changes nothing", JSON.stringify(await tabBeats(target, 0)) === JSON.stringify(targetBefore));

  // Fan-out: the dotted bar into guitar 1 and guitar 2 in the bar after it, one undo step.
  await copyBar(0, dottedBar);
  const after = dottedBar + 1;
  const guitar1Before = await tabBeats(after, 0);
  const guitar2Before = await tabBeats(after, 1);
  await goTo(0, after);
  await openDialog();
  await page.selectOption("#paste-special-what", "0");
  await page.locator(".paste-special-tracks input[type=checkbox]").nth(1).check();
  await key("Enter");
  await page.waitForTimeout(300);
  await settle();
  const one = await tabBeats(after, 0);
  const two = await tabBeats(after, 1);
  check("fan-out pastes into both guitars", JSON.stringify(one) === JSON.stringify(source) && JSON.stringify(two) === JSON.stringify(source), { source, one, two });
  await key("Control+z");
  check("one undo takes both back", JSON.stringify(await tabBeats(after, 1)) === JSON.stringify(guitar2Before) && JSON.stringify(await tabBeats(after, 0)) === JSON.stringify(guitar1Before));

  // Fill: the dotted bar over four bars, the fifth stays.
  await copyBar(0, dottedBar);
  const first = dottedBar + 1;
  const fifth = await tabBeats(first + 4, 0);
  await goTo(0, first);
  await openDialog();
  await page.selectOption("#paste-special-what", "0");
  await page.fill("#paste-special-fill", "4");
  await key("Enter");
  await page.waitForTimeout(300);
  await settle();
  const filled = await Promise.all([0, 1, 2, 3].map((k) => tabBeats(first + k, 0)));
  check("fill 4 bars repeats the clip", filled.every((b) => JSON.stringify(b) === JSON.stringify(source)), filled);
  check("the fill stops at its fourth bar", JSON.stringify(await tabBeats(first + 4, 0)) === JSON.stringify(fifth));
  await key("Control+z");

  // Drums: the dialog lists the pieces of a drum clip.
  await copyBar(3, dottedBar);
  await goTo(3, dottedBar);
  await openDialog();
  const rows = await page.locator(".paste-special-piece").count();
  check("a drum clip shows its pieces", rows >= 3 && (await page.locator(".paste-special-drums").isVisible()), rows);
  check("a drum clip hides the string options", !(await page.locator(".paste-special-strings").isVisible()));
  check("the remap offers the kit's other pieces", (await page.locator(".paste-special-remap").first().locator("option").count()) >= 4);
  await key("Escape");
  check("a melodic clip shows the string options", await (async () => {
    await copyBar(0, dottedBar);
    await goTo(0, target);
    await openDialog();
    const shown = (await page.locator(".paste-special-strings").isVisible()) && !(await page.locator(".paste-special-drums").isVisible());
    await key("Escape");
    return shown;
  })());
}

// ---- → past the end of the song appends a bar (#467) ---------------------------------------------
{
  await page.evaluate(() => document.getElementById("score").focus());
  /** The cursor (no selection) on beat `index` of the first guitar's voice 1 in the last bar
   * (-1: its last beat) or the song's first bar. The demo's last bar is full. */
  const place = (last, index) =>
    page.evaluate(
      async ([last, index]) => {
        const v = window.taktloft.view;
        const column = last ? v.system.masterBars.length - 1 : 0;
        await v.ensureColumn(column);
        const c = v.columns.get(column);
        const list = v.voiceBeats(c, 0, 0);
        v.clearSelection();
        v.setCursor(v.cursorOn(c, list.at(index).beat, v.cursor?.string ?? 0));
      },
      [last, index],
    );
  const count = await bars();
  const appended = async (name, n = count + 1) => {
    const c = await cursor();
    check(name, (await bars()) === n && c?.column === n - 1 && c.endSlot, { bars: await bars(), count, cursor: c });
  };
  await place(true, -1);
  await key("ArrowRight");
  await appended("→ at the last beat of a full last bar appends a bar; the cursor at its end slot");
  await key("Control+z");
  check("one undo removes the appended bar", (await bars()) === count);
  await place(true, -1);
  await key("Control+ArrowRight");
  await appended("Ctrl+→ at the last beat appends a bar");
  await key("Control+z");
  await place(true, 0);
  await key("Control+ArrowRight");
  await appended("Ctrl+→ elsewhere in the last bar appends a bar too");
  await key("Control+z");
  for (const combo of ["Shift+ArrowRight", "Control+Shift+ArrowRight"]) {
    await place(true, -1);
    await key(combo);
    check(`${combo.replace("Control", "Ctrl").replace("ArrowRight", "→")} at the last beat adds no bar`, (await bars()) === count);
  }
  // A held key (auto-repeated key events) adds no bar.
  await place(true, -1);
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "ArrowRight", code: "ArrowRight", windowsVirtualKeyCode: 39, autoRepeat: true });
  await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key: "ArrowRight", code: "ArrowRight", windowsVirtualKeyCode: 39 });
  await settle();
  check("a held → adds no bar", (await bars()) === count);
  // A last bar that isn't full: → goes to its end slot first, the next → appends.
  await place(true, -1);
  await key("ArrowRight");
  await page.keyboard.press("5");
  await settle();
  await key("ArrowRight");
  let c = await cursor();
  check("→ from the last beat of a last bar that isn't full: its end slot, no bar", (await bars()) === count + 1 && c?.column === count && c.endSlot, c);
  await key("ArrowRight");
  await appended("a second → at that end slot appends a bar", count + 2);
  await key("Control+z");
  await place(true, 0);
  await key("Control+ArrowRight");
  await appended("Ctrl+→ in a last bar that isn't full appends a bar", count + 2);
  for (let k = 0; k < 3; k++) await key("Control+z");
  check("undo takes the bars and the beat back", (await bars()) === count, await bars());
  for (const combo of ["ArrowLeft", "Control+ArrowLeft"]) {
    await place(false, 0);
    await key(combo);
    c = await cursor();
    check(`${combo.replace("Control", "Ctrl").replace("ArrowLeft", "←")} at the first beat of the song adds no bar`, (await bars()) === count && c?.column === 0, c);
  }
}

// ---- Keystroke latency ----------------------------------------------------------------------------
const latency = await page.evaluate(async () => {
  const v = window.taktloft.view;
  v.latency.clear();
  const target = v.beatsWithNotes()[0];
  v.setCursor(v.cursorOn(v.columns.get(target.column), target.beat, target.note.string));
  for (let k = 0; k < 60; k++) {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: String(k % 10), code: `Digit${k % 10}` }));
    await v.enqueue(() => null, 0);
    await new Promise((r) => requestAnimationFrame(() => r()));
  }
  return { frame: v.latency.stats("frame"), response: v.latency.stats("response"), engine: v.latency.stats("engine") };
});
console.log("latency (ms): frame", JSON.stringify(latency.frame), "response", JSON.stringify(latency.response));
// The frame time of a software renderer in a VM is one 60 Hz tick or more: only the
// engine round trip is a check; the frame numbers are printed for the record.
if (latency.response.p99 >= 8) console.log("WARN keystroke to engine answer p99 is", latency.response.p99, "ms (budget 8 ms; a busy VM may exceed it)");
// Only the median is a check: the tail depends on what else the machine does. A shared CI
// runner (the Windows job runs a debug build) is no measure of speed: with UITEST_TIMING=lenient
// a slower median is a skip line, not a failure (#652).
if (latency.response.p50 >= 25 && process.env.UITEST_TIMING === "lenient") {
  console.log(`skip the time limit of "keystroke to engine answer median under 25 ms": ${latency.response.p50} ms on this machine (UITEST_TIMING=lenient)`);
} else {
  check("keystroke to engine answer median under 25 ms", latency.response.p50 < 25, latency.response);
}

const failed = results.filter((r) => !r.ok).length;
console.log(`${results.length - failed} of ${results.length} passed`);
await browser.close();
process.exit(failed ? 1 : 0);

/** The demo song opens at start (`?demo`) instead of the start page. */
function demoUrl(address) {
  const withDemo = new URL(address);
  withDemo.searchParams.set("demo", "");
  return withDemo.href;
}
