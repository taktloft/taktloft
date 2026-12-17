// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel (issues #99 and #106): the tabs, the Note tab's tiles showing what the
// selected notes have (pressed, mixed), More and Less in place, the stroke tiles and their
// drawn marks (#140), the hairpin tiles (#136), the Track tab's notation and staves (#141), the tab following the cursor, F2 and Shift+F1…F4, and the focus
// layout's More… popover. Needs `tools/devserver` with the
// demo song (it edits the song: restart the devserver before other tests).
//
//   node scripts/editpanel.mjs [URL]

import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});
const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
await context.addInitScript(() => {
  if (!sessionStorage.getItem("editpanel-test")) {
    localStorage.clear();
    sessionStorage.setItem("editpanel-test", "1");
  }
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
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const inspect = () => page.evaluate(() => window.taktloft.editorApi.inspect());
const tab = () => page.evaluate(() => document.querySelector('.edit-tabs [aria-selected="true"]')?.dataset.tab);
const tile = (label) => page.locator(`.note-tab .palette-button[aria-label="${label}"]`);
/** Waits until a tile shows a state ("true", "false", "mixed"); the panel catches up when typing pauses. */
const shows = (label, state) =>
  page
    .waitForFunction(
      ([l, s]) => document.querySelector(`.note-tab .palette-button[aria-label="${l}"]`)?.getAttribute("aria-pressed") === s,
      [label, state],
      { timeout: 4000 },
    )
    .then(() => true, () => false);

// ---- The panel and its tabs -----------------------------------------------------------------

check((await page.locator(".dv-tab", { hasText: "Edit" }).count()) === 1, "the Edit panel is docked");
check((await page.locator('.edit-tabs [role="tab"]').count()) === 4, "with four tabs");
check(!(await page.evaluate(() => window.taktloft.dock.api.getPanel("palette"))), "and no edit palette beside it");

// The tabs stay at the panel's top while its content scrolls (#513). A spacer makes sure there is
// something to scroll, whatever the window size.
for (const id of ["note", "bar", "track", "song"]) {
  await page.click(`.edit-tabs [data-tab="${id}"]`);
  const pinned = await page.evaluate(async () => {
    const panel = document.querySelector(".inspector");
    const spacer = document.createElement("div");
    spacer.style.cssText = "height: 3000px; flex: none";
    panel.append(spacer);
    panel.scrollTop = panel.scrollHeight;
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const tabs = document.querySelector(".edit-tabs").getBoundingClientRect();
    const top = panel.getBoundingClientRect().top;
    const scrolled = panel.scrollTop;
    const hit = document.elementFromPoint(tabs.left + tabs.width / 2, tabs.top + tabs.height / 2);
    spacer.remove();
    panel.scrollTop = 0;
    return { scrolled, gap: Math.round(tabs.top - top), onTop: !!hit?.closest(".edit-tabs") };
  });
  check(pinned.scrolled > 500 && pinned.gap >= 0 && pinned.gap <= 8 && pinned.onTop, `the ${id} tab's tab bar stays at the top of the scrolled panel`, pinned);
}
await page.click('.edit-tabs [data-tab="note"]');
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.locator(".note-tab .palette-group").first().waitFor({ timeout: 5000 });
check((await tab()) === "note", "a note under the cursor: the Note tab");
check((await page.locator(".edit-crumbs").textContent()).startsWith("Guitar 1"), "the breadcrumb names the track", await page.locator(".edit-crumbs").textContent());

// A click on a track name beside the score moves the cursor there (#511): the Track tab,
// its breadcrumb and the next edit are about the clicked track.
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
await page.waitForFunction(() => document.querySelectorAll(".track-header").length >= 2, null, { timeout: 5000 });
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 1));
await page.locator(".track-header[data-track='1'] .track-header-name").first().click();
await page.waitForFunction(() => window.taktloft.editorApi.cursorAt()?.track === 1, null, { timeout: 4000 }).catch(() => undefined);
check((await page.evaluate(() => window.taktloft.editorApi.cursorAt()))?.track === 1, "a click on a track name moves the cursor to that track", await page.evaluate(() => window.taktloft.editorApi.cursorAt()));
check((await page.evaluate(() => window.taktloft.editorApi.cursorAt()))?.bar === 1, "in the bar it was in");
check((await tab()) === "track", "and opens the Track tab");
const trackName = () => page.evaluate(() => document.querySelector(".edit-fields input[type=text], .edit-fields input:not([type])")?.value);
await page.waitForFunction(() => (document.querySelector(".edit-fields input")?.value ?? "") === "Guitar 2", null, { timeout: 4000 }).catch(() => undefined);
check((await trackName()) === "Guitar 2", "the Track tab shows the clicked track's name", await trackName());
check((await inspect()).track?.name === "Guitar 2", "and an edit would go to it", (await inspect()).track?.name);
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.locator('.edit-tabs [data-tab="note"]').click();
await page.locator(".note-tab .palette-group").first().waitFor({ timeout: 5000 });

// A click on a track in the track overview switches the Edit panel completely (#526): the cursor,
// the Track tab's title and its fields (name, colour) are on the clicked track, the fields
// without waiting for typing to pause. The name opens the Track tab; a bar keeps the tab.
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
await page.locator(".ov-track").nth(1).waitFor({ timeout: 5000 });
const fieldName = () => page.evaluate(() => document.querySelector(".edit-fields input")?.value ?? "");
const trackTip = () => page.evaluate(() => document.querySelector('.edit-tabs [data-tab="track"]')?.title ?? "");
/** Waits (at most `ms`) until the Track tab's name field shows a name; how long it took, or null. */
/** "At once" is under 100 ms, below the 120 ms after which the inspection catches up when
 * typing pauses (INSPECT_DELAY_MS): a wall-clock limit. A loaded CI runner takes longer even
 * for what happens at once (#651), so with UITEST_TIMING=lenient (the CI shards) a slower
 * answer is a skip line, not a failure; it still must come. */
function atOnce(ms, what) {
  if (ms !== null && ms >= 100 && process.env.UITEST_TIMING === "lenient") {
    console.log(`skip the time limit of "${what}": ${ms.toFixed(0)} ms on this machine (UITEST_TIMING=lenient)`);
    return;
  }
  check(ms !== null && ms < 100, what, ms);
}

const fieldShows = (name, ms) =>
  page
    .evaluate(
      ([wanted, limit]) =>
        new Promise((resolve) => {
          const t0 = performance.now();
          const look = () => {
            if (document.querySelector(".edit-fields input")?.value === wanted) resolve(performance.now() - t0);
            else if (performance.now() - t0 > limit) resolve(null);
            else requestAnimationFrame(look);
          };
          look();
        }),
      [name, ms],
    );
await page.locator('.edit-tabs [data-tab="track"]').click();
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 2));
check((await fieldShows("Guitar 1", 4000)) !== null, "the Track tab starts on the first track");
await page.locator(".ov-track").nth(1).locator(".ov-cell").nth(3).click();
const cellMs = await fieldShows("Guitar 2", 4000);
check((await page.evaluate(() => window.taktloft.editorApi.cursorAt()))?.track === 1, "a click on a bar of another track in the overview moves the cursor there");
atOnce(cellMs, "and the Track tab's name field follows at once, not when typing pauses");
check((await trackTip()) === "Track: Guitar 2", "with its title on the same track", await trackTip());
check((await tab()) === "track", "a click on a bar leaves the Edit panel's tab alone");
await page.locator('.edit-tabs [data-tab="note"]').click();
await page.locator(".ov-head .ov-name").nth(2).click();
const nameMs = await fieldShows("Bass", 4000);
check((await tab()) === "track", "a click on a track's name in the overview opens the Track tab", await tab());
check((await page.evaluate(() => window.taktloft.editorApi.cursorAt()))?.track === 2, "and moves the cursor to that track");
check((await page.evaluate(() => window.taktloft.editorApi.cursorAt()))?.bar === 3, "in the bar it was in");
atOnce(nameMs, "the Track tab's name field is on that track at once");
check((await trackTip()) === "Track: Bass" && (await fieldName()) === "Bass", "title and fields agree", [await trackTip(), await fieldName()]);
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await page.locator('.edit-tabs [data-tab="note"]').click();
await page.locator(".note-tab .palette-group").first().waitFor({ timeout: 5000 });

// ---- What the note has ----------------------------------------------------------------------

const info = await inspect();
check(await shows("Dynamic mf", info.beats.dynamic === "mf" ? "true" : "false"), "the dynamic tile shows the beat's dynamic");
check(await shows("Palm mute", "false"), "palm mute is off");
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("p");
await settle();
check(await shows("Palm mute", "true"), "P: the palm mute tile is pressed");
await tile("Palm mute").click();
await settle();
check((await inspect()).notes.palmMute === false, "a click on the pressed tile takes it away");
check(await shows("Palm mute", "false"), "and the tile is no longer pressed");

// Two bars, palm mute on one note only: mixed; a click gives it to all.
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("p");
await settle();
await page.evaluate(() => window.taktloft.view.selectBars(0, 0));
await page.waitForFunction(() => document.querySelector('.edit-tabs [aria-selected="true"]')?.dataset.tab === "bar", null, { timeout: 4000 }).catch(() => undefined);
check((await tab()) === "bar", "whole bars selected: the panel follows to the Bar tab");
await page.click('.edit-tabs [data-tab="note"]');
check(await shows("Palm mute", "mixed"), "some of the notes palm-muted: the tile is mixed");
check((await page.locator(".edit-crumbs").textContent()).includes("beats"), "the breadcrumb counts the beats", await page.locator(".edit-crumbs").textContent());
// Different note values in the selection (#315): only the values it has light up, as mixed;
// the others, the dots and the tuplets it doesn't have stay off.
{
  const durations = (await inspect()).beats.durations;
  const values = { whole: "Whole note", half: "Half note", quarter: "Quarter note", eighth: "Eighth note", sixteenth: "Sixteenth note" };
  if (durations.length > 1) {
    for (const [value, label] of Object.entries(values)) {
      const have = durations.filter((d) => d.value === value).length;
      const want = have === 0 ? "false" : have === durations.length ? "true" : "mixed";
      check(await shows(label, want), `mixed durations: ${label} is ${want}`);
    }
    if (durations.every((d) => d.dots === 0)) check(await shows("Double dot", "false"), "mixed durations without dots: no dot tile lights up");
    if (durations.every((d) => !d.tuplet)) check(await shows("Quintuplet (5 in the time of 4)", "false"), "mixed durations without tuplets: no tuplet tile lights up");
  } else check(false, "the demo's first bar has different note values", durations);
}
await tile("Palm mute").click();
await settle();
check((await inspect()).notes.palmMute === true, "a click on a mixed tile gives it to all");
await page.keyboard.press("Control+z");
await settle();
await page.keyboard.press("Control+z");
await settle();

// ---- More and Less (#106) -------------------------------------------------------------------

await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await settle();
const more = page.locator('.note-tab .palette-group[data-group="effects"] .palette-button[aria-expanded]');
check((await more.getAttribute("aria-expanded")) === "false", "More… is closed at first");
const before = await page.locator('.note-tab .palette-group[data-group="effects"] .palette-button').count();
await more.click();
const after = await page.locator('.note-tab .palette-group[data-group="effects"] .palette-button').count();
check(after > before + 8 && (await more.getAttribute("aria-expanded")) === "true", `More… opens the other techniques in place (${before} -> ${after} tiles)`);
check((await more.getAttribute("aria-label")) === "Fewer techniques", "and becomes Less…");
check(await page.evaluate(() => localStorage.getItem("editMoreTechniques") === "true"), "Taktloft remembers it is open");
await tile("Staccato").click();
await settle();
check((await inspect()).notes.staccato === true, "a technique behind More works");
await page.keyboard.press("Control+z");
await settle();
await more.click();
check((await more.getAttribute("aria-expanded")) === "false", "Less… closes them");

// ---- Strokes (#140): pick strokes, brushes, arpeggios ---------------------------------------

{
  // The items of a column live on the GPU; their counts tell what the score draws.
  const counts = () => page.evaluate(() => {
    const c = window.taktloft.view.columns.get(0);
    return c ? [c.glyphCount, c.quadCount] : [-1, -1];
  });
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await settle();
  const [glyphs, quads] = await counts();
  for (const [label, name] of [["Down-stroke", "down"], ["Strum (brush) up", "brushUp"], ["Arpeggio down", "arpeggioDown"]]) {
    await tile(label).click();
    await settle();
    check((await inspect()).beats.stroke === name, `the ${label} tile sets the beat's stroke`, (await inspect()).beats.stroke);
    check(await shows(label, "true"), `and is pressed`);
    const [g, q] = await counts();
    if (name === "down") check(g === glyphs + 1, "a pick stroke draws its sign", { glyphs, g });
    // An arrow on the five-line staff and on the tab: two arrowheads and their lines.
    else check(g === glyphs + 2 && q > quads + 1, `${label}: an arrow on both staves`, { glyphs, g, quads, q });
  }
  await tile("Arpeggio down").click();
  await settle();
  check((await inspect()).beats.stroke === null, "a click on the pressed tile takes the stroke away");
  check((await counts())[0] === glyphs, "and its mark");
  for (let k = 0; k < 4; k++) {
    await page.keyboard.press("Control+z");
    await settle();
  }
}

// ---- Hairpins (#136): over the selected beats, drawn under the staff -------------------------

{
  const quads = () => page.evaluate(() => window.taktloft.view.columns.get(0)?.quadCount ?? -1);
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await settle();
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Shift+ArrowRight");
  await settle();
  const before = await quads();
  const label = "Crescendo (louder towards the next dynamic)";
  await tile(label).click();
  await settle();
  check((await inspect()).beats.hairpin === "crescendo", "the Crescendo tile gives the selected beats a hairpin", (await inspect()).beats);
  check(await shows(label, "true"), "and is pressed");
  check((await quads()) === before + 2, "the score draws the hairpin (two lines)", { before, after: await quads() });
  await tile(label).click();
  await settle();
  check((await inspect()).beats.hairpin === null, "a second click takes it away");
  check((await quads()) === before, "and its lines");
  for (let k = 0; k < 2; k++) {
    await page.keyboard.press("Control+z");
    await settle();
  }
}

// ---- The Track tab: notation and staves (#141) ----------------------------------------------

{
  const staves = () => page.evaluate(() => window.taktloft.view.system?.staves.length ?? -1);
  const changed = (before) =>
    page.waitForFunction((n) => (window.taktloft.view.system?.staves.length ?? -1) !== n, before, { timeout: 4000 }).then(() => true, () => false);
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Shift+F3");
  check((await tab()) === "track", "Shift+F3: the Track tab");
  const standard = page.locator('.edit-check:has-text("Standard notation") input');
  const tabBox = page.locator('.edit-check:has-text("Tab") input').last();
  await standard.waitFor({ timeout: 4000 }).catch(() => undefined);
  check((await standard.count()) === 1 && (await standard.isChecked()), "a guitar shows standard notation", await standard.count());
  check((await tabBox.isChecked()) && !(await tabBox.isDisabled()), "and tab");
  const before = await staves();
  await standard.uncheck();
  check(await changed(before), "unticking standard notation removes the five-line staff", [before, await staves()]);
  check((await inspect()).track.notation.standard === false, "the track keeps tab only");
  const tabDisabled = await page
    .waitForFunction(() => [...document.querySelectorAll(".edit-check")].find((c) => c.textContent === "Tab")?.querySelector("input")?.disabled, null, { timeout: 4000 })
    .then(() => true, () => false);
  check(tabDisabled, "the last notation can't be unticked");
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Control+z");
  check(await changed(before - 1), "undo brings the staff back");

  // A piano's grand staff: merged into one staff, then split again.
  const tracks = await page.evaluate(() => window.taktloft.app.state.song.tracks.length);
  await page.evaluate(() => window.taktloft.editorApi.set({ addTrack: { preset: "piano", name: "Keys" } }));
  await page.waitForFunction((n) => window.taktloft.app.state.song.tracks.length > n, tracks, { timeout: 4000 }).catch(() => undefined);
  const piano = await page.evaluate(() => window.taktloft.app.state.song.tracks.length - 1);
  check(piano === tracks, "a piano track is added", [tracks, piano]);
  // The Track tab's fields follow the cursor's track.
  await page.evaluate((t) => window.taktloft.editorApi.goTo(t, 0), piano);
  const select = page.locator('.edit-row:has-text("Staves") select');
  await select.waitFor({ timeout: 4000 }).catch(() => undefined);
  check((await select.count()) === 1 && (await select.inputValue()) === "grand", "a piano has a grand staff", await select.count());
  check((await standard.count()) === 1, "and standard notation and tab to choose, like a guitar (#553)", await standard.count());
  const grand = await staves();
  await select.selectOption("single");
  check(await changed(grand), "Single staff merges it into one", [grand, await staves()]);
  const single = await staves();
  await page.waitForFunction(() => document.querySelector(".edit-row select")?.value !== "grand", null, { timeout: 4000 }).catch(() => undefined);
  await select.selectOption("grand");
  check(await changed(single), "Grand staff splits it again");
  check((await staves()) === grand, "with a five-line and a tab staff for each hand again", [grand, await staves()]);
  for (let k = 0; k < 3; k++) {
    await page.evaluate(() => document.getElementById("score").focus());
    await page.keyboard.press("Control+z");
    await settle();
  }
  await page.waitForFunction((n) => window.taktloft.app.state.song.tracks.length === n, piano, { timeout: 4000 }).catch(() => undefined);
  check((await page.evaluate(() => window.taktloft.app.state.song.tracks.length)) === piano, "undo takes the piano away again");
  await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
  await page.evaluate(() => document.getElementById("score").focus());
  await page.keyboard.press("Shift+F1");
}

// ---- Details: only what matters --------------------------------------------------------------

check((await page.locator('.edit-details [role="group"][aria-label="Slide"]').count()) === 0, "no slide row without a slide");
await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("s");
await settle();
await page.locator('.edit-details [role="group"][aria-label="Slide"]').waitFor({ timeout: 4000 }).catch(() => undefined);
check((await page.locator('.edit-details [role="group"][aria-label="Slide"]').count()) === 1, "a slide shows its kind (shift or legato)");
await page.keyboard.press("Control+z");
await settle();

// ---- Keys -----------------------------------------------------------------------------------

await page.evaluate(() => document.getElementById("score").focus());
await page.keyboard.press("Shift+F4");
check((await tab()) === "song", "Shift+F4: the Song tab");
check(await page.evaluate(() => document.activeElement?.id === "score"), "and the score keeps the focus");
await page.keyboard.press("F2");
await settle();
check((await tab()) === "note", "F2: the Note tab");
check(await page.evaluate(() => document.activeElement?.closest(".tl-panel")?.dataset.panel === "inspector"), "with the focus in the panel");
await page.keyboard.press("F2");
check((await page.locator('.tl-panel[data-panel="inspector"]').count()) === 0, "F2 again hides it");
await page.keyboard.press("F2");
check((await page.locator('.tl-panel[data-panel="inspector"]').count()) === 1, "and shows it again");

// ---- The focus layout's More… ---------------------------------------------------------------

await page.click('#layout-switch [data-layout="focus"]');
await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
await settle();
const focusMore = page.locator(".focus-edit .palette-button[aria-expanded]");
check((await focusMore.count()) === 1, "the focus layout's edit bar has More…");
await focusMore.click();
await page.locator(".focus-note").waitFor({ timeout: 3000 }).catch(() => undefined);
check((await page.locator(".focus-note .note-tab .palette-group").count()) >= 4, "it opens the Note tab as a popover");
check((await page.evaluate(() => document.body.dataset.layout)) === "focus", "without leaving the focus layout");
await page.locator(".focus-note .palette-toolbar").first().focus();
await page.keyboard.press("Escape");
check((await page.locator(".focus-note").count()) === 0, "Esc closes it");
await page.click('#layout-switch [data-layout="desk"]');

check(errors.length === 0, `no errors on the page${errors.length ? `: ${errors.join("; ")}` : ""}`);
await browser.close();
console.log(failed === 0 ? "all passed" : `${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
