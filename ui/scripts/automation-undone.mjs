// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Every edit of the automation panel goes by the points the song has, not by those the panel shows
// (#904). After an undo the panel shows the old points for a moment: each edit is made in that
// moment and once more when the panel has caught up, and both must give the same song, as one undo
// step. `--only=<part of a name>` takes a few; with SHOW=1 it prints what each edit gives.
//   node scripts/automation-undone.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = new URL(process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/");
url.searchParams.set("demo", "");
const only = process.argv.find((a) => a.startsWith("--only="))?.slice(7);
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
let failed = 0;
function check(name, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}
await page.goto(url.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });
await page.evaluate(() => window.taktloft.dock.toggle("automation"));
await page.waitForSelector(".au-table");

/** How long the panel's readings take, so that it is surely behind when the edit comes. */
let late = 0;
let reading = 0;
let lastRead = 0;
await page.route((u) => u.pathname.endsWith("/api/automation"), async (route) => {
  reading++;
  if (late > 0) await new Promise((done) => setTimeout(done, late));
  const answer = await route.fetch().catch(() => null);
  if (answer) await route.fulfill({ response: answer }).catch(() => {});
  reading--;
  lastRead = Date.now();
});
const data = () => page.evaluate(() => fetch(`api/automation${location.search}`).then((r) => r.json()));
/** Waits until the panel has read the song and draws it no more: its points are new elements then,
 * without the focus. */
const quiet = async () => {
  await poll(async () => reading === 0 && Date.now() - lastRead > 250, { timeout: 5000 });
};
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const until = async (condition) => (await poll(async () => (await condition().catch(() => false)) === true, { timeout: 5000 })) !== null;
const undo = async () => {
  await page.evaluate(() => window.taktloft.view.canvas.focus());
  await page.keyboard.press("Control+z");
  await settle();
};
const put = (points, target = "trackVolume") => page.evaluate(([list, to]) => fetch(`api/automation${location.search}`).then((r) => r.json()).then((d) =>
  window.taktloft.editorApi.setAutomation({ op: "put", target: to, track: d.tracks[0], points: list })), [points, target]);
const VOLUME = "trackVolume:0";
const pointsOf = (d, lane) => (lane === "tempo" ? d.tempo : (d.lanes.find((l) => l.target === "trackVolume")?.points ?? []));
/** The points as text; a new one's ID is left out. */
let known = new Set();
async function song() {
  await settle();
  const d = await data();
  return [
    ...pointsOf(d, VOLUME).map((p) => `${known.has(p.id) ? p.id : "new"} ${p.bar}+${p.offset} ${p.value.toFixed(2)} ${p.shape}`),
    ...d.tempo.map((t) => `tempo ${known.has(t.id) ? t.id : "new"} ${t.bar}+${t.offset} ${t.quartersPerMinute} ${t.ramp}`),
  ].join("\n");
}
/** The points a lane shows: their IDs and heights. */
const shown = () => page.evaluate(() => [...document.querySelectorAll(".au-lane [data-point]")].map((e) => `${e.dataset.id} ${JSON.stringify(e.getBoundingClientRect())}`).join("\n"));
const point = (lane, id) => page.locator(`.au-lane[data-lane="${lane}"] [data-point][data-id="${id}"]`);
const middle = (r) => [r.x + r.width / 2, r.y + r.height / 2];

// ---- What all this starts from: three points of volume, two of tempo ----
await put([{ bar: 0, offset: [0, 1], value: 0, shape: "linear" }, { bar: 2, offset: [0, 1], value: -12, shape: "linear" }, { bar: 6, offset: [0, 1], value: -6, shape: "linear" }]);
await until(async () => (await page.locator(`.au-lane[data-lane="${VOLUME}"] [data-point]`).count()) === 3);
{
  const lane = await page.locator('.au-lane[data-lane="tempo"] .au-svg').boundingBox();
  const at = middle(await point(VOLUME, pointsOf(await data(), VOLUME)[1].id).boundingBox());
  await page.mouse.click(at[0], lane.y + lane.height * 0.4);
}
await until(async () => (await page.locator('.au-lane[data-lane="tempo"] [data-point]').count()) === 2);
await page.waitForTimeout(300);
const start = await data();
const [a, b, c] = pointsOf(start, VOLUME);
const t = start.tempo[1];
known = new Set([a, b, c, ...start.tempo].map((p) => p.id));
const base = await song();
const baseShown = await shown();
const given = ({ id, bar, offset, value, shape }) => ({ id, bar, offset, value, shape });

/** What is done and undone before each edit: one step that changes several points. */
const VOLUME_BEFORE = () => put([
  { ...given(b), bar: 3, value: -30, shape: "step" },
  { ...given(c), value: -20 },
  { bar: 9, offset: [0, 1], value: -3, shape: "linear" },
]);
const TEMPO_BEFORE = async () => {
  await point("tempo", t.id).focus();
  await page.keyboard.press("ArrowUp");
};
const press = (lane, id, ...keys) => async () => {
  await point(lane, id).focus();
  for (const key of keys) await page.keyboard.press(key);
};
const field = (selector, text) => async () => {
  await press(VOLUME, b.id)();
  await point(VOLUME, b.id).click();
  await page.locator(selector).evaluate((e, value) => { e.value = value; e.dispatchEvent(new Event("change", { bubbles: true })); }, text);
};
async function dragBy(id, dx, dy) {
  const [x, y] = middle(await point(VOLUME, id).boundingBox());
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx / 2, y + dy / 2);
  await page.mouse.move(x + dx, y + dy);
  await page.mouse.up();
}
/** Where a bar is on the screen: the first two volume points are two bars apart. */
const perBar = (middle(await point(VOLUME, b.id).boundingBox())[0] - middle(await point(VOLUME, a.id).boundingBox())[0]) / 2;
const click = (lane, bar, level) => async () => {
  const r = await page.locator(`.au-lane[data-lane="${lane}"] .au-svg`).boundingBox();
  await page.mouse.click(r.x + bar * perBar + 1, r.y + r.height * level);
};

const EDITS = {
  "a point louder": { run: press(VOLUME, b.id, "ArrowUp") },
  "three times louder": { run: press(VOLUME, b.id, "ArrowUp", "ArrowUp", "ArrowUp"), undos: 3 },
  "a point later": { run: press(VOLUME, b.id, "ArrowRight") },
  "Delete": { run: async () => { await point(VOLUME, b.id).click(); await page.keyboard.press("Delete"); } },
  "a shape": { run: async () => { await point(VOLUME, b.id).click(); await page.getByRole("button", { name: "S-curve" }).click(); } },
  "the value's field": { run: field(".au-value", "-9") },
  "the bar's field": { run: field(".au-bar-field", "5") },
  "the beat's field": { run: field(".au-beat-field", "3") },
  "a new point": { run: click(VOLUME, 12, 0.5) },
  "a second point at the same place": { run: click(VOLUME, 2, 0.95) },
  "dragging louder": { run: () => dragBy(c.id, 0, -10) },
  "dragging later": { run: () => dragBy(c.id, perBar, 0) },
  "removing the lane": { run: () => page.locator(`.au-lane[data-lane="${VOLUME}"] .au-remove`).click() },
  "the tempo faster": { before: TEMPO_BEFORE, run: press("tempo", t.id, "ArrowUp") },
  "the tempo later": { before: TEMPO_BEFORE, run: press("tempo", t.id, "ArrowRight") },
  "a ramp": { before: TEMPO_BEFORE, run: async () => { await point("tempo", t.id).click(); await page.getByRole("button", { name: "Linear" }).click(); } },
  "Delete of a tempo": { before: TEMPO_BEFORE, run: async () => { await point("tempo", t.id).click(); await page.keyboard.press("Delete"); } },
  "a new tempo": { before: TEMPO_BEFORE, run: click("tempo", 12, 0.5) },
};
/** The points of the lane that aren't there at the start. */
const strange = async () => (await page.locator(".au-lane [data-point]").evaluateAll((es) => es.map((e) => e.dataset.id))).filter((id) => !known.has(id));

/** `before` done and undone; then the edit, at once or when the panel has caught up. */
async function run({ before = VOLUME_BEFORE, run: edit, undos = 1 }, atOnce) {
  await before();
  await settle();
  await until(async () => (await shown()) !== baseShown);
  await quiet();
  const old = await shown();
  late = atOnce ? 300 : 0;
  await undo();
  if (!atOnce) {
    await until(async () => (await shown()) === baseShown);
    await quiet();
  } else if ((await shown()) !== old) check("the panel is behind", false);
  await edit();
  // The edit asks the song itself, as late.
  await page.waitForTimeout(atOnce ? 100 : 0);
  const after = await song();
  late = 0;
  let back = after;
  for (let k = 0; k < undos && back !== base; k++) {
    await undo();
    back = await song();
  }
  if (back !== base) {
    check("one undo takes it back", false, back);
    for (let k = 0; k < 4 && (await song()) !== base; k++) await undo();
  }
  await until(async () => (await shown()) === baseShown);
  await quiet();
  return after;
}
for (const [name, edit] of Object.entries(EDITS)) {
  if (only && !name.includes(only)) continue;
  const want = await run(edit, false);
  check(`${name} changes something`, want !== base);
  const is = await run(edit, true);
  check(`${name} right after an undo`, is === want, { want, is });
  if (process.env.SHOW) console.log(want);
}

// ---- What an edit does to the points there: a click on a point's place adds a second one (a jump);
// Delete of all tempos keeps the one selected last ----
if (!only) {
  await click(VOLUME, 2, 0.95)();
  const jump = pointsOf((await settle(), await data()), VOLUME).filter((p) => p.bar === 2);
  check("a click where a point is keeps it and adds one", jump.length === 2 && jump.some((p) => p.id === b.id && p.value === b.value), jump);
  await undo();
  await until(async () => (await shown()) === baseShown);
  await quiet();
  await point("tempo", t.id).click();
  // The lane's name covers the left half of a point at the song's start.
  const first = await point("tempo", start.tempo[0].id).boundingBox();
  await page.keyboard.down("Shift");
  await page.mouse.click(first.x + first.width * 0.7, first.y + first.height / 2);
  await page.keyboard.up("Shift");
  await page.keyboard.press("Delete");
  await settle();
  const left = (await data()).tempo.map((x) => x.id);
  check("Delete of all tempos keeps the one selected last", left.join() === start.tempo[0].id, left);
  await undo();
  await until(async () => (await shown()) === baseShown);
  await quiet();
}

// ---- A point the undo has just removed: nothing is written for it ----
for (const [name, edit] of [["dragging", (id) => dragBy(id, 0, 10)], ["a key on", (id) => press(VOLUME, id, "ArrowUp")()]]) {
  if (only && !name.includes(only)) continue;
  await VOLUME_BEFORE();
  await until(async () => (await strange()).length === 1);
  await quiet();
  const [id] = await strange();
  late = 300;
  await undo();
  await edit(id);
  await page.waitForTimeout(100);
  check(`${name} a point that is gone writes nothing`, (await song()) === base, await song());
  late = 0;
  await until(async () => (await shown()) === baseShown);
  await quiet();
}
check("no page errors", errors.length === 0, errors);
await browser.close();
process.exit(failed ? 1 : 0);
