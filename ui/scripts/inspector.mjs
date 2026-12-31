// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The editor's JSON API and the panels that use it (editor core step 4): the inspector's data
// and writes through `window.taktloft.editorApi`, the track operations, and the drum grid
// panel with velocity. Needs `tools/devserver` with the demo song.
//
//   node scripts/inspector.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const page = await browser.newPage({ viewport: { width: 1500, height: 950 } });
page.on("pageerror", (e) => console.log("page error:", e.message));
await page.goto(demoUrl(url));
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

const results = [];
function check(name, ok, detail) {
  results.push({ name, ok });
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
}
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const inspect = () => page.evaluate(() => window.taktloft.editorApi.inspect());
const set = (changes) => page.evaluate((c) => window.taktloft.editorApi.set(c), changes);
/** Opens a folded group of the Edit panel (whammy, chord, lyrics, groove). */
const openFold = (id) =>
  page.waitForFunction((section) => {
    const fold = document.querySelector(`details[data-section="${section}"]`);
    if (fold && !fold.open) fold.open = true;
    return fold?.open === true;
  }, id, { timeout: 5000 });
const key = async (combo) => {
  await page.keyboard.press(combo);
  await settle();
};

// The cursor on the first beat of the first guitar's first bar.
await page.evaluate(() => {
  const v = window.taktloft.view;
  const target = v.beatsWithNotes()[0];
  v.setCursor(v.cursorOn(v.columns.get(target.column), target.beat, target.note.string));
});
let info = await inspect();
check("inspect names the track and the bar", info?.track?.name === "Guitar 1" && info.bar.index === 0, info?.track?.name);
check("inspect reports the beat's duration", typeof info.beats.duration.value === "string", info.beats);

await set({ duration: { value: "eighth", dots: 1, tuplet: null } });
info = await inspect();
check("a duration change from the inspector API", info.beats.duration.value === "eighth" && info.beats.duration.dots === 1, info.beats.duration);
await set({ dynamic: "ff" });
check("a dynamic change", (await inspect()).beats.dynamic === "ff");
await key("Control+z");
await key("Control+z");
info = await inspect();
check("undo takes both back, one step each", info.beats.dynamic !== "ff" && info.beats.duration.dots === 0, info.beats);

await set({ noteEffects: { palmMute: true } });
check("a note effect", (await inspect()).notes.palmMute === true);
await key("Control+z");

// Bend presets and the whammy bar through the inspector's selects.
{
  await openFold("note.curves");
  const notes = page.locator(".note-tab .edit-details");
  const bendKind = notes.locator('select[data-field="bend"]');
  await bendKind.waitFor({ timeout: 3000 });
  check("a note without a bend shows 'None'", (await bendKind.inputValue()) === "none");
  check("and offers no size yet", (await notes.locator('select[data-field="bend-amount"]').count()) === 0);
  await bendKind.selectOption("bendRelease");
  await settle();
  let preset = (await inspect()).notes.bendPreset;
  check("choosing a bend type sets the preset, a whole tone", preset?.kind === "bendRelease" && preset.amount === 100, preset);
  const amount = notes.locator('select[data-field="bend-amount"]');
  await amount.waitFor({ timeout: 3000 });
  await amount.selectOption("150");
  await settle();
  preset = (await inspect()).notes.bendPreset;
  check("the size select changes the amount to 1½ tones", preset?.kind === "bendRelease" && preset.amount === 150, preset);
  check("the selects show it", (await bendKind.inputValue()) === "bendRelease" && (await amount.inputValue()) === "150");
  check("the full-bend checkbox is on too", (await inspect()).notes.bend === true);
  await bendKind.selectOption("none");
  await settle();
  check("None removes the bend", (await inspect()).notes.bendPreset === null);
  await key("Control+z");
  await key("Control+z");
  await key("Control+z");
  check("undo takes the bend steps back", (await inspect()).notes.bendPreset === null);

  const whammyKind = page.locator('[data-section="note.curves"] select[data-field="whammy"]');
  await whammyKind.waitFor({ timeout: 3000 });
  await whammyKind.selectOption("dip");
  await settle();
  let whammy = (await inspect()).beats.whammy;
  check("a whammy-bar dip of a whole tone", whammy?.kind === "dip" && whammy.amount === 100, whammy);
  await page.locator('[data-section="note.curves"] select[data-field="whammy-amount"]').selectOption("200");
  await settle();
  whammy = (await inspect()).beats.whammy;
  check("its size changed to 2 tones", whammy?.kind === "dip" && whammy.amount === 200, whammy);
  await set({ beatEffects: { whammy: null } });
  check("cleared again", (await inspect()).beats.whammy === null);
  await key("Control+z");
  await key("Control+z");
  await key("Control+z");
  check("undo takes the whammy steps back", (await inspect()).beats.whammy === null);
}

// Chord diagrams: the demo's first guitar writes E5 over its first beat.
{
  await openFold("note.chord");
  const beatsSection = page.locator('[data-section="note.chord"]');
  const chordsOf = async () => (await inspect()).chords;
  let before = await chordsOf();
  info = await inspect();
  check("the staff lists its chords", before?.length === 3 && before[0].name === "E5", before);
  check("a chord has a diagram", before[0].showDiagram && before[0].frets.join() === "0,2,2,,,", before[0]);
  check("the first beat shows the first chord", info.beats.chord === before[0].id, info.beats.chord);
  const choose = beatsSection.locator(".chord-fields > .edit-row select");
  await choose.waitFor({ timeout: 5000 });
  check("the inspector's choice shows it", (await choose.inputValue()) === before[0].id);
  check("and its editor is open", (await beatsSection.locator(".chord-editor").count()) === 1);

  // The next beat has the same notes: C names them E5 again, which is not added twice.
  await page.evaluate(() => document.getElementById("score").focus());
  await key("ArrowRight");
  check("the next beat has no chord", (await inspect()).beats.chord === null);
  await key("c");
  info = await inspect();
  check("C puts the chord of the notes on the beat", info.beats.chord === before[0].id, info.beats.chord);
  check("without adding a second E5", (await chordsOf()).length === 3);
  await key("Control+z");
  check("undo takes it off again", (await inspect()).beats.chord === null);

  // Choosing "no chord" and a chord from the select, then editing one with the editor.
  await key("ArrowLeft");
  await set({ chord: null });
  check("no chord", (await inspect()).beats.chord === null);
  await set({ chord: before[1].id });
  check("another chord from the list", (await inspect()).beats.chord === before[1].id);
  await key("Control+z");
  await key("Control+z");
  check("undone, the first chord is back", (await inspect()).beats.chord === before[0].id);

  await beatsSection.locator(".chord-blank").click();
  await settle();
  // The editor now shows the new, nameless chord (the sections catch up when typing pauses).
  await page.waitForFunction(() => document.querySelector(".chord-editor input[type=text]")?.value === "", null, { timeout: 5000 });
  let chords = await chordsOf();
  check("a new empty chord is added to the list", chords.length === 4 && chords.at(-1).name === "", chords.length);
  const name = beatsSection.locator(".chord-editor input[type=text]").first();
  await name.fill("Am7");
  await name.press("Enter");
  await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect().then((i) => i.chords.at(-1).name === "Am7")), { timeout: 5000 });
  chords = await chordsOf();
  check("the editor names it", chords.at(-1).name === "Am7", chords.at(-1));
  const frets = beatsSection.locator(".chord-fret");
  await frets.nth(1).waitFor({ timeout: 5000 });
  for (const [string, text] of [[1, "0"], [2, "2"], [3, "0"], [4, "1"], [5, "0"]]) {
    const box = beatsSection.locator(".chord-fret").nth(string);
    await box.fill(text);
    await box.press("Enter");
  }
  // The saves run one after the other; wait for the last one.
  await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect().then((i) => i.chords.at(-1).frets.join() === ",0,2,0,1,0")), { timeout: 5000 });
  chords = await chordsOf();
  check("a fret per string, x for the lowest", chords.at(-1).frets.join() === ",0,2,0,1,0", chords.at(-1).frets);
  await beatsSection.locator(".chord-editor .edit-check input").check();
  await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect().then((i) => i.chords.at(-1).showDiagram)), { timeout: 5000 });
  check("the diagram is shown", (await chordsOf()).at(-1).showDiagram === true);
  // Fingers per string: index on the fourth string, thumb on the highest.
  const fingers = beatsSection.locator(".chord-finger");
  check("a finger selector per string", (await fingers.count()) === 6, await fingers.count());
  await fingers.nth(4).selectOption("1");
  await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect().then((i) => i.chords.at(-1).fingers[4] === 1)), { timeout: 5000 });
  await fingers.nth(5).selectOption("0");
  await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect().then((i) => i.chords.at(-1).fingers[5] === 0)), { timeout: 5000 });
  chords = await chordsOf();
  check("a finger per string, T for the thumb", chords.at(-1).fingers.join() === ",,,,1,0", chords.at(-1).fingers);
  check("the fingers keep the frets", chords.at(-1).frets.join() === ",0,2,0,1,0");
  await fingers.nth(4).selectOption("");
  await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect().then((i) => i.chords.at(-1).fingers[4] == null)), { timeout: 5000 });
  check("none takes a finger off", (await chordsOf()).at(-1).fingers.join() === ",,,,,0");
  await page.evaluate(() => window.taktloft.view.settled());
  await beatsSection.locator(".chord-delete").click();
  await settle();
  check("deleting removes the chord and takes it off the beat", (await chordsOf()).length === 3 && (await inspect()).beats.chord === null);
  await page.evaluate(() => document.getElementById("score").focus());
  // add, name, 5 frets, show, 3 fingers, delete: twelve steps.
  for (let k = 0; k < 12; k++) await key("Control+z");
  chords = await chordsOf();
  check("undo takes everything back", chords.length === 3 && (await inspect()).beats.chord === before[0].id, chords.length);
}

// Lyrics: the syllable of the beat on the chosen line, and a text spread over the beats from here.
{
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await page.evaluate(() => document.getElementById("score").focus());
  await openFold("note.lyrics");
  const beatsSection = page.locator('[data-section="note.lyrics"]');
  const syllable = beatsSection.locator(".lyric-syllable");
  await syllable.waitFor({ timeout: 5000 });
  await page.waitForFunction(() => !document.querySelector(".lyric-syllable").disabled, null, { timeout: 5000 });
  const lyricsOf = async () => (await inspect()).beats.lyrics;
  check("a beat with a note has no syllable yet", (await lyricsOf()).join("") === "", await lyricsOf());
  await syllable.fill("Hi-");
  await syllable.press("Enter");
  await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect(true).then((i) => i.beats.lyrics[0] === "Hi-")), { timeout: 5000 });
  check("typing in the inspector sets the syllable", (await lyricsOf())[0] === "Hi-", { lyrics: await lyricsOf(), field: await syllable.inputValue(), disabled: await syllable.isDisabled() });
  await beatsSection.locator(".lyric-text").fill("lo there");
  await beatsSection.locator(".lyrics-spread").click();
  await settle();
  // The cursor ends on the last beat that got a syllable.
  await poll(() => page.evaluate(() => window.taktloft.editorApi.inspect(true).then((i) => i.beats.lyrics[0] === "there")), { timeout: 5000 });
  check("a pasted text starts on this beat and the cursor ends on its last syllable", (await lyricsOf())[0] === "there");
  await page.evaluate(() => document.getElementById("score").focus());
  await key("ArrowLeft");
  check("the one before it has the first word", (await lyricsOf())[0] === "lo", await lyricsOf());
  await key("Control+z");
  await key("Control+z");
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  check("undo takes both steps back", (await lyricsOf()).join("") === "", await lyricsOf());
}

// A selection of two bars: values that differ are "mixed".
await page.evaluate(() => window.taktloft.view.selectBars(0, 1));
info = await inspect();
check("a selection inspects as many beats", info.beats.count > 1, info.beats?.count);
await set({ keySignature: { value: { accidentals: 3, minor: false }, scope: "bar" } });
check("a key signature for the bar", (await inspect()).bar.keySignature.accidentals === 3);
await key("Control+z");

await set({ tempo: { beatsPerMinute: 77, beatUnit: [1, 4], ramp: false } });
check("a tempo change at the bar", (await inspect()).bar.tempo.beatsPerMinute === 77);
await set({ tempo: null });
check("removing it", (await inspect()).bar.tempoChangeHere === null);
await key("Control+z");
await key("Control+z");

// The panels. The inspector follows the cursor once typing pauses (120 ms, then idle time).
await page.locator('[data-section="bar.fields"]').waitFor({ timeout: 3000 }).catch(() => {});
check("selected bars show the Edit panel's Bar tab", (await page.locator('.inspector-group[data-group="bar"]').count()) === 1);
check("with the bar's fields", (await page.locator('[data-section="bar.fields"]').count()) === 1);
// The other sections fill in a moment after the fields.
const countIs = async (selector, n) => (await poll(async () => (await page.locator(selector).count()) === n, { timeout: 5000 })) !== null;
check("and the bar actions", await countIs('[data-section="bar.actions"] .palette-button', 3));
await page.click('.staff-tile[data-field="time"]');
check("the time signature has presets", (await page.locator('.edit-popover [data-field="time-presets"] button').count()) >= 8);
await page.keyboard.press("Escape");

// Repeats, endings, navigation marks and jumps through the bar section's controls.
{
  const bar = page.locator('[data-section="bar.fields"]');
  const barInfo = async () => (await inspect()).bar;
  await bar.getByRole("button", { name: "Segno", exact: true }).click();
  await settle();
  check("the Segno button sets the mark", (await barInfo()).targets.join() === "segno", (await barInfo()).targets);
  // The section follows once the inspector refreshes (after typing pauses).
  const pressed = await bar
    .locator('button[aria-pressed="true"][aria-label="Segno"]')
    .waitFor({ timeout: 2000 })
    .then(() => true, () => false);
  check("and shows it pressed", pressed);
  await bar.getByRole("button", { name: "Played on pass 2" }).click();
  await settle();
  check("an ending on pass 2", (await barInfo()).alternateEndings === 2, (await barInfo()).alternateEndings);
  await bar.locator('.palette-group[data-group="signs"] .palette-button[aria-haspopup]').click();
  await page.locator(".edit-popover").getByRole("button", { name: "D.S. al Coda", exact: true }).click();
  await settle();
  check("a jump from the box of all signs", (await barInfo()).jumps.join() === "dalSegnoAlCoda", (await barInfo()).jumps);
  await bar.getByRole("button", { name: "Repeat end" }).click();
  await settle();
  const times = bar.getByRole("spinbutton", { name: "Played (times)" });
  await times.fill("4");
  await times.press("Enter");
  await times.blur();
  await settle();
  check("a repeat played four times", (await barInfo()).repeatEnd === 4, (await barInfo()).repeatEnd);
  await times.fill("99");
  await times.blur();
  await settle();
  check("more than the limit is clamped", (await barInfo()).repeatEnd === 32, (await barInfo()).repeatEnd);
  for (let k = 0; k < 6; k++) await key("Control+z");
  const back = await barInfo();
  check("undo takes all of it back", back.targets.length === 0 && back.jumps.length === 0 && back.alternateEndings === 0 && back.repeatEnd === null, back);
}

// The groove of the cursor's section: the Groove group, its controls and undo.
{
  await openFold("bar.groove");
  const groove = page.locator('.inspector-section[data-section="bar.groove"]');
  const barInfo = async () => (await inspect()).bar;
  await groove.waitFor({ timeout: 3000 });
  check("the inspector has a Groove group", (await groove.count()) === 1);
  const info = await barInfo();
  check("the cursor's section has no groove yet", info.groove === null && info.grooveSection?.firstBar === 0, info.grooveSection);
  // Controls follow the engine's data once typing pauses; wait for what a step shows.
  const shows = (selector, value) =>
    page
      .waitForFunction(([s, v]) => document.querySelector(`.inspector-section[data-section="bar.groove"] ${s}`)?.value === v, [selector, value], { timeout: 4000 })
      .then(() => true, () => false);
  // An answer from before the change must not put the box back while the engine still works on
  // the change (#885). So the box is ticked while an inspection is on its way, and the change
  // waits until that answer has been shown. The first arrow key ends the selection, which
  // shows the Note tab; Shift+F2 is the Bar tab.
  const barTab = async () => {
    await page.evaluate(() => document.getElementById("score").focus());
    await key("ArrowRight");
    await page.locator('[data-section="note.tiles"]').waitFor({ timeout: 3000 });
    await key("Shift+F2");
    await page.evaluate(() => document.getElementById("score").focus());
    await openFold("bar.groove");
    await groove.getByLabel("Give the section a groove").waitFor({ timeout: 3000 });
    await page.waitForTimeout(500);
  };
  await barTab();
  // Nor may an answer from between two changes, or for a cursor that moves meanwhile: the
  // changes take long here, so the groove's is made while the one before it isn't done (it is
  // sent after that one).
  const pickup = page.getByLabel("Pickup bar", { exact: true });
  for (const meanwhile of ["another change", "a cursor move"]) {
    const two = meanwhile === "another change";
    let sent = 0;
    await page.route("**/api/inspect/set", async (route) => {
      sent++;
      await new Promise((done) => setTimeout(done, two ? 700 : 1200));
      await route.continue().catch(() => {});
    });
    if (two) await pickup.click();
    await groove.getByLabel("Give the section a groove").evaluate((box) => {
      box.click();
      window.wentBack = false;
      const watch = () => {
        window.wentBack ||= !box.checked || !box.isConnected;
        window.watching = requestAnimationFrame(watch);
      };
      watch();
      document.getElementById("score").focus();
    });
    await page.waitForTimeout(200);
    if (!two) await page.keyboard.press("ArrowRight");
    await page.waitForTimeout(2000);
    const back = await page.evaluate(() => (cancelAnimationFrame(window.watching), window.wentBack));
    await page.unroute("**/api/inspect/set");
    check(`a ticked box stays ticked, with ${meanwhile} meanwhile`, !back && sent === (two ? 2 : 1) && (await barInfo()).groove !== null, { back, sent });
    for (let k = 0; k < (two ? 2 : 1); k++) await key("Control+z");
    await groove.locator("select").first().waitFor({ state: "detached", timeout: 3000 }).catch(() => {});
    // The undo selected the bar (#863).
    await barTab();
  }
  let answered;
  const shown = new Promise((done) => (answered = done));
  await page.route("**/api/inspect", async (route) => {
    const response = await route.fetch();
    await new Promise((done) => setTimeout(done, 200));
    await route.fulfill({ response }).catch(() => {});
    setTimeout(answered, 300);
  });
  await page.route("**/api/inspect/set", async (route) => {
    await shown;
    await route.continue().catch(() => {});
  });
  const asked = page.waitForRequest("**/api/inspect");
  await page.keyboard.press("ArrowRight");
  await asked;
  const wentBack = await groove.getByLabel("Give the section a groove").evaluate(async (box) => {
    box.click();
    const end = performance.now() + 1500;
    while (performance.now() < end) {
      if (!box.checked || !box.isConnected) return true;
      await new Promise((done) => requestAnimationFrame(done));
    }
    return false;
  });
  await page.unroute("**/api/inspect");
  await page.unroute("**/api/inspect/set");
  check("a ticked box stays ticked while the change is made", !wentBack);
  await settle();
  check("switching it on gives the triplet swing", (await barInfo()).groove?.swingPermille === 667 && (await barInfo()).groove.grid === "eighth", (await barInfo()).groove);
  check("the controls appear", await shows("select", "eighth"));
  await groove.locator("select").first().selectOption("sixteenth");
  await settle();
  check("the grid is switched to sixteenths", (await barInfo()).groove?.grid === "sixteenth", (await barInfo()).groove);
  check("and the control shows it", await shows("select", "sixteenth"));
  const swing = groove.getByRole("spinbutton", { name: /^Swing/ }).or(groove.locator('input[data-field="groove-swing"]'));
  await swing.fill("58");
  await swing.blur();
  await settle();
  check("a swing of 58 % is stored as 580 per mille", (await barInfo()).groove?.swingPermille === 580, (await barInfo()).groove);
  await swing.fill("90");
  await swing.blur();
  await settle();
  check("more than 75 % is clamped", (await barInfo()).groove?.swingPermille === 750, (await barInfo()).groove);
  check("the slider shows it", await shows('input[data-field="groove-swing-slider"]', "75"));
  const amountNumber = groove.locator('input[data-field="groove-amount"]');
  check("the amount is off without a template", await amountNumber.isDisabled());
  await groove.locator("select").nth(1).selectOption("hipHop");
  await settle();
  check("a template is chosen", (await barInfo()).groove?.template === "hipHop", (await barInfo()).groove);
  check(
    "and the amount is on",
    await page
      .waitForFunction(() => document.querySelector('input[data-field="groove-amount"]')?.disabled === false, null, { timeout: 4000 })
      .then(() => true, () => false),
  );
  await amountNumber.fill("60");
  await amountNumber.blur();
  await settle();
  check("an amount of 60 %", (await barInfo()).groove?.amount === 60, (await barInfo()).groove);
  // The bar's own triplet feel is replaced: the bar section says so.
  await set({ bar: { tripletFeel: "triplet8th" } });
  const hint = page.locator('[data-section="bar.fields"] [data-field="groove-overrides"]');
  await hint.waitFor({ timeout: 4000 }).catch(() => {});
  check("a hint says the groove replaces the triplet feel", (await hint.count()) === 1);
  // Undo: triplet feel, amount, template, swing (twice), grid, on.
  for (let k = 0; k < 6; k++) await key("Control+z");
  check("undo takes the groove's steps back one by one", (await barInfo()).groove?.swingPermille === 667 && (await barInfo()).groove.grid === "eighth" && (await barInfo()).groove.template === null, (await barInfo()).groove);
  await key("Control+z");
  check("and finally the groove itself", (await barInfo()).groove === null && (await barInfo()).tripletFeel === "none", await barInfo());
}

// Tracks.
const tracks = () => page.evaluate(() => window.taktloft.app.state.song.tracks.map((t) => t.name));
const before = await tracks();
await set({ track: { name: "Lead" } });
check("renaming the track", (await tracks())[0] === "Lead", await tracks());
await key("Control+z");
await set({ addTrack: { preset: "bass", name: "Extra" } });
check("adding a track", (await tracks()).length === before.length + 1 && (await tracks()).at(-1) === "Extra");
await key("Control+z");
check("undo removes it", (await tracks()).length === before.length);
await set({ tuning: { staff: (await inspect()).track.staves[0].id, strings: (await inspect()).track.staves[0].tuning.map((n) => n - 2), keep: "pitches" } });
check("a new tuning that keeps the pitches", (await inspect()).track.staves[0].tuning[0] === 38);
await key("Control+z");

// The drum grid. The tuning and its undo made the view anew: wait until its columns are back.
await page.waitForFunction(() => window.taktloft.view.allColumnsAt > 0 && window.taktloft.view.columns.get(0), null, { timeout: 30000 });
const staff = await page.evaluate(() => window.taktloft.view.system.modelStaves.findIndex((s) => s.instrument === 1));
await page.evaluate((staff) => {
  const v = window.taktloft.view;
  v.setCursor(v.endSlot(v.columns.get(0), staff, 0));
}, staff);
await page.waitForSelector(".drumgrid-cell", { timeout: 10000 }).catch(async (e) => {
  await page.screenshot({ path: process.env.FAIL_SHOT ?? "/tmp/inspector-fail.png" });
  throw e;
});
check("the drum grid comes up on a drum staff", (await page.locator('.tl-panel[data-panel="drumgrid"]').count()) === 1);
const cell = page.locator('.drumgrid-cell[aria-pressed="false"][data-bar="0"][data-step="5"]').first();
const lane = await cell.getAttribute("data-lane");
const countBeats = () => page.evaluate((staff) => window.taktloft.view.columns.get(0).beats.filter((b) => b.staff === staff).reduce((n, b) => n + b.noteCount, 0), staff);
const beatsBefore = await countBeats();
// One click sets the hit (#675).
await cell.click();
await settle();
await page.waitForFunction((p) => document.querySelector(`.drumgrid-cell[data-lane="${p}"][data-step="5"]`)?.getAttribute("aria-pressed") === "true", lane, { timeout: 5000 });
check("clicking a cell sets a hit: the staff has one more note", (await countBeats()) === beatsBefore + 1, [beatsBefore, await countBeats()]);
const hit = page.locator(`.drumgrid-cell[data-lane="${lane}"][data-bar="0"][data-step="5"]`);
// A hit's title reads "<lane>: <dynamic>", with ", accent" after it for one.
const dynamicOf = (title) => title?.replace(/^.*?: /, "").replace(/, accent$/, "");
check("at mf", dynamicOf(await hit.getAttribute("title")) === "mf");
await hit.click({ modifiers: ["Shift"] });
await page.waitForFunction((p) => document.querySelector(`.drumgrid-cell[data-lane="${p}"][data-step="5"]`)?.getAttribute("data-accent") === "true", lane, { timeout: 5000 });
check("shift+click: loud with accent", dynamicOf(await hit.getAttribute("title")) === "f" && (await hit.getAttribute("data-accent")) === "true");
await hit.focus();
await page.keyboard.press("PageUp");
await page.waitForFunction((p) => document.querySelector(`.drumgrid-cell[data-lane="${p}"][data-step="5"]`)?.getAttribute("title")?.replace(/^.*?: /, "").replace(/, accent$/, "") === "ff", lane, { timeout: 5000 });
check("PageUp makes it louder", dynamicOf(await hit.getAttribute("title")) === "ff");
await key("Control+z").catch(() => undefined);
await page.locator(`.drumgrid-cell[data-lane="${lane}"][data-bar="0"][data-step="5"]`).focus();
await page.keyboard.press("ArrowRight");
check("arrow keys move between cells", (await page.evaluate(() => document.activeElement?.getAttribute("data-step"))) === "6");
await page.keyboard.press("Escape");
check("Escape goes back to the score", await page.evaluate(() => document.activeElement?.id === "score"));
await page.locator(`.drumgrid-cell[data-lane="${lane}"][data-bar="0"][data-step="5"]`).click();
await page.waitForFunction((p) => document.querySelector(`.drumgrid-cell[data-lane="${p}"][data-step="5"]`)?.getAttribute("aria-pressed") === "false", lane, { timeout: 5000 });
check("clicking a set cell clears it", true);

// Polymeter: an own meter for a track (plan §9, M3-5). A new empty track, 7/8 over two 4/4 bars.
{
  await set({ addTrack: { preset: "electricGuitar", name: "Poly" } });
  await settle();
  const trackIndex = (await page.evaluate(() => window.taktloft.app.state.song.tracks.length)) - 1;
  await page.evaluate((t) => window.taktloft.editorApi.goTo(t, 0), trackIndex);
  // From the Note tab: that the Bar tab comes shows that the panel has seen the selection.
  await page.click('.edit-tabs [data-tab="note"]');
  await page.evaluate(() => window.taktloft.view.selectBars(0, 1));
  await settle();
  await openFold("bar.meter");
  const own = page.locator('[data-field="meter"]');
  await own.locator('[data-field="meter-create"]').waitFor({ timeout: 5000 });
  check("a track without its own meter offers to make one over the selected bars", (await own.locator('[data-field="meter-create"]').innerText()).includes("1") && (await own.locator('[data-field="meter-create"]').isEnabled()));
  await own.locator('[data-field="meter-numerator"]').fill("7");
  await own.locator('[data-field="meter-numerator"]').dispatchEvent("change");
  await own.locator('[data-field="meter-denominator"]').selectOption("8");
  await own.locator('[data-field="meter-create"]').click();
  // The selection goes with the new bars: the panel follows the cursor to the Note tab.
  await page.waitForFunction(() => document.querySelector('.edit-tabs [aria-selected="true"]')?.dataset.tab === "note", null, { timeout: 5000 });
  check("with the selection gone, the Edit panel follows the cursor to the Note tab", true);
  await page.click('.edit-tabs [data-tab="bar"]');
  await openFold("bar.meter");
  await own.locator('[data-field="meter-own"]').waitFor({ timeout: 5000 });
  await settle();
  let meter = (await inspect()).meter;
  check("7/8 over two 4/4 bars: two 7/8 bars and a short 2/8", JSON.stringify(meter.region?.signatures) === "[[7,8],[7,8],[2,8]]" && meter.local, meter);
  check("the region covers bars 1 and 2, the cursor is in its first local bar", meter.region.firstBar === 0 && meter.region.lastBar === 1 && meter.region.index === 0, meter.region);
  // Typing a note goes into the local bar.
  await page.evaluate(() => document.getElementById("score")?.focus());
  await page.keyboard.press("3");
  await settle();
  await page.waitForTimeout(700);
  info = await inspect();
  check("a note typed in the local bar lands in it", info.beats?.count === 1 && info.meter.local && info.meter.region.index === 0, info.beats);
  // Arrow keys walk through the local bars (bar lines that aren't the master ones).
  await page.keyboard.press("Control+ArrowRight");
  await settle();
  check("Ctrl+Right goes to the next local bar, not the next master bar", (await inspect()).meter.region?.index === 1, (await inspect()).meter.region);
  await page.keyboard.press("Control+ArrowRight");
  await settle();
  check("and on to the short last bar", (await inspect()).meter.region?.index === 2);
  await page.keyboard.press("Control+ArrowRight");
  await settle();
  check("and out of the region into the next master bar", (await inspect()).meter.local === false && (await inspect()).bar.index === 2, (await inspect()).bar);
  await page.keyboard.press("Control+ArrowLeft");
  await settle();
  check("Ctrl+Left comes back to the last local bar", (await inspect()).meter.region?.index === 2);
  // The local time signature: 5/8 for the bar and the ones after it.
  await page.keyboard.press("Control+ArrowLeft");
  await page.keyboard.press("Control+ArrowLeft");
  await settle();
  await own.locator('[data-field="meter-local-numerator"]').fill("5");
  await own.locator('[data-field="meter-local-numerator"]').dispatchEvent("change");
  await page.waitForFunction(() => document.querySelector('[data-field="meter"] [data-field="meter-own"]')?.textContent?.includes("of 4"), null, { timeout: 5000 });
  await settle();
  meter = (await inspect()).meter;
  check("a new local time signature refills the region", JSON.stringify(meter.region.signatures) === "[[5,8],[5,8],[5,8],[1,8]]" && meter.region.problem === null, meter.region);
  // The master bar changes under it: the totals stop matching, and the fix mends them.
  await set({ timeSignature: { value: [3, 4], scope: "bar" } });
  await own.locator('[data-field="meter-problem"]').waitFor({ timeout: 5000 });
  check("totals that don't match are a problem", (await own.locator('[data-field="meter-problem"]').getAttribute("data-kind")) === "lengthMismatch");
  await own.locator('[data-field="meter-fix"]').click();
  await page.waitForFunction(() => document.querySelector('[data-field="meter-problem"]') === null, null, { timeout: 5000 });
  check("the fix makes them match again", (await inspect()).meter.region.problem === null);
  await key("Control+z");
  check("undo brings the problem back", (await inspect()).meter.region?.problem?.kind === "lengthMismatch");
  await key("Control+z");
  // Back to the shared meter: the note goes back to the master bar.
  await own.locator('[data-field="meter-remove"]').click();
  await own.locator('[data-field="meter-shared"]').waitFor({ timeout: 5000 });
  await settle();
  info = await inspect();
  check("taking the meter back leaves the shared bars, with the note", info.meter.region === null && info.bar.index === 0 && info.beats?.count === 1, [info.meter, info.beats]);
  await key("Control+z");
  check("undo puts the own meter back", (await inspect()).meter.local === true);
  await key("Control+z");
  await key("Control+z");
  // Back on the first guitar's first note for what follows.
  await page.evaluate(() => {
    const v = window.taktloft.view;
    const target = v.beatsWithNotes()[0];
    v.setCursor(v.cursorOn(v.columns.get(target.column), target.beat, target.note.string));
  });
}

// Speed: an inspector write on one bar.
const timing = await page.evaluate(async () => {
  const times = [];
  for (let k = 0; k < 20; k++) {
    const started = performance.now();
    await window.taktloft.editorApi.set({ dynamic: k % 2 ? "mf" : "f" });
    times.push(performance.now() - started);
  }
  times.sort((a, b) => a - b);
  return { p50: times[10], p99: times[19], engineMicros: window.taktloft.view.lastTimings.total };
});
console.log("inspector write round trip (ms):", JSON.stringify(timing));
check("an inspector write on one bar takes the engine under 8 ms", timing.engineMicros < 8000, timing);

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
