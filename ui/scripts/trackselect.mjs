// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Selecting a track is never half done (#913): whatever selects it (the header's empty area, a
// click beside the music, the Song tab's track list, an automation lane, the cursor itself), the
// cursor, the selected track and the Edit panel's Track tab are on the same track, and a name
// typed there is that track's. The header's mixer (mute, volume) selects nothing. Needs
// `tools/devserver --demo`.
//
//   node scripts/trackselect.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const browser = await launchBrowser({
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
});

let failures = 0;
function check(ok, what, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failures++;
}

const page = await browser.newPage({ viewport: { width: 1500, height: 1000 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const withDemo = new URL(url);
withDemo.searchParams.set("demo", "");
await page.goto(withDemo.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => window.taktloft.dock.reset());
const settle = () => page.evaluate(() => window.taktloft.view.settled());

const state = () =>
  page.evaluate(() => {
    const t = window.taktloft;
    const field = (label) =>
      [...document.querySelectorAll('.inspector [data-section="track.info"] label, .inspector [data-section="track.info"] .edit-row')]
        .find((row) => row.textContent.trim().startsWith(label))
        ?.querySelector("input")?.value;
    return {
      cursor: t.editorApi.cursorAt()?.track,
      selected: t.app.state.selection.track,
      names: t.app.state.song.tracks.map((track) => track.name),
      tab: document.querySelector('.edit-tabs [aria-selected="true"]')?.getAttribute("data-tab"),
      heading: document.querySelector('.inspector-group[data-group="track"] h2')?.textContent,
      name: field("Name"),
      x: t.view.x,
      y: t.view.y,
      score: document.activeElement === t.view.canvas,
    };
  });

/** Every part is on `track`: the cursor, the selected track and, with the Track tab open, its
 * title and its name field. */
async function on(track, what) {
  await page
    .waitForFunction(
      (i) => {
        const t = window.taktloft;
        const heading = document.querySelector('.inspector-group[data-group="track"] h2');
        const input = document.querySelector('.inspector [data-section="track.info"] input');
        const name = t.app.state.song.tracks[i].name;
        return (
          t.editorApi.cursorAt()?.track === i &&
          t.app.state.selection.track === i &&
          (!heading || heading.textContent.includes(name)) &&
          (!input || input.value === name)
        );
      },
      track,
      { timeout: 10000 },
    )
    .catch(() => undefined);
  const s = await state();
  check(
    s.cursor === track && s.selected === track && (s.heading === undefined || (s.heading.includes(s.names[track]) && s.name === s.names[track])),
    what,
    { ...s, names: s.names[track] },
  );
}

const header = (track) => page.locator(`.track-header[data-track="${track}"]`).first();
/** A click on the empty area of a header, under its mixer. While a changed layout isn't drawn yet,
 * the headers are elsewhere for a moment, even out of the window: wait until it can be clicked. */
async function clickEmpty(track) {
  const place = await poll(() => page.evaluate((track) => {
    const header = document.querySelector(`.track-header[data-track="${track}"]`);
    const r = header?.getBoundingClientRect();
    const at = r && [r.x + r.width / 2, r.y + r.height - 3];
    return at && document.elementFromPoint(...at) === header ? at : null;
  }, track), { timeout: 10000, every: 20 });
  if (!place) throw new Error(`the header of track ${track} can't be clicked`);
  await page.mouse.click(...place);
}

await page.evaluate(() => window.taktloft.dock.show("inspector"));
await clickEmpty(1);
await on(1, "the empty area of a header selects its track, all of it");
let s = await state();
check(s.tab === "track" && s.score, "…shows the Track tab and leaves the keys with the score", { tab: s.tab, score: s.score });

// The mixer in another header only does its own job.
await header(2).locator(".track-header-mix button").first().click();
await on(1, "mute in another header selects nothing");
await page.locator(`.track-header[data-track="2"] .track-header-mix button`).first().click();
const slider = await header(2).locator('.track-header-mix input[type="range"]').first().boundingBox();
const cell = await header(2).boundingBox();
await page.mouse.move(slider.x + slider.width / 2, slider.y + slider.height / 2);
await page.mouse.down();
await page.mouse.move(cell.x + cell.width / 2, cell.y + cell.height - 3, { steps: 4 });
await page.mouse.up();
await on(1, "a volume slider let go beside it selects nothing");

// A name typed after a switch is the new track's.
await clickEmpty(2);
await on(2, "the empty area of another header switches all of it");
const before = (await state()).names;
const input = page.locator('.inspector [data-section="track.info"] input').first();
await input.fill("Renamed");
await input.press("Enter");
await settle();
await page.waitForFunction(() => window.taktloft.app.state.song.tracks[2].name === "Renamed", null, { timeout: 10000 }).catch(() => undefined);
s = await state();
check(
  s.names[2] === "Renamed" && s.names.every((n, i) => i === 2 || n === before[i]),
  "the name typed in the Track tab is the shown track's",
  s.names,
);

// Beside the music: left of the first bar, in the first track's row.
await page.evaluate(() => window.taktloft.view.canvas.focus());
const beside = await header(0).boundingBox();
const canvas = await page.evaluate(() => {
  const r = window.taktloft.view.canvas.getBoundingClientRect();
  return { x: r.left };
});
const at = await state();
await page.mouse.click(canvas.x + 2, beside.y + beside.height - 3);
await on(0, "a click beside the music selects that row's track, all of it");
s = await state();
check(s.x === at.x && s.y === at.y, "…and the view stays", { before: [at.x, at.y], after: [s.x, s.y] });

// The cursor moving to another track takes every setting with it, at once.
const moved = await page.evaluate(() => {
  const t = window.taktloft;
  t.editorApi.goTo(3, 0);
  return { cursor: t.editorApi.cursorAt()?.track, selected: t.app.state.selection.track };
});
check(moved.cursor === 3 && moved.selected === 3, "a cursor moved to another track selects it at once", moved);
await on(3, "…and the Track tab follows");

// An automation lane selects through the app: the cursor goes along, the view stays.
const view = await state();
await page.evaluate(() => window.taktloft.app.actions.selectTrack(1));
await on(1, "selecting a track from a panel puts the cursor on it");
s = await state();
check(s.x === view.x && s.y === view.y, "…without moving the view", { before: [view.x, view.y], after: [s.x, s.y] });

// The Song tab's track list.
await page.locator("#edit-tab-song").click();
const songTracks = page.locator('.inspector [data-section="song.tracks"]');
if ((await songTracks.getAttribute("open")) === null) await songTracks.locator("summary").click();
await songTracks.locator(".track").nth(2).click();
await on(2, "a track chosen in the Song tab's list is selected, all of it");
// Ctrl+click hides it again, with another one shown: it isn't chosen, so it stays hidden.
await songTracks.locator(".track").nth(0).click({ modifiers: ["Control"] });
await settle();
await on(0, "Ctrl+click shows a second track and selects it");
await songTracks.locator(".track").nth(0).click({ modifiers: ["Control"] });
await settle();
await page.waitForTimeout(500);
const hidden = await page.evaluate(() => window.taktloft.app.state.song.tracks.map((t) => t.shown));
check(hidden[0] === false && hidden[2] === true, "Ctrl+click on a shown track hides it", hidden);
await on(2, "…and the selection goes with the cursor to a shown track");

// Removing the cursor's track: the cursor goes to the track that takes its place.
await page.evaluate(() => window.taktloft.app.actions.showTracks(null));
await settle();
await on(2, "showing every track again keeps the cursor's");
await page.evaluate(async () => {
  const t = window.taktloft;
  const id = (await t.app.transport.overview()).tracks[t.editorApi.cursorAt().track].id;
  await t.editorApi.set({ removeTrack: id }, true);
});
await settle();
await on(2, "after the cursor's track is removed, everything is on the one in its place");

check(errors.length === 0, "no page errors", errors);
await browser.close();
if (failures) {
  console.log(`${failures} check(s) failed`);
  process.exit(1);
}
console.log("ok");
