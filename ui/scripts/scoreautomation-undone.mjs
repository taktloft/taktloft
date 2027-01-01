// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Every edit of a curve on the score goes by the points the song has, not by those shown (#908).
// After an undo the score shows the old curve until it has read the song: each edit is made in that
// moment and once more after it, and both must give the same song, as one undo step.
//   node scripts/scoreautomation-undone.mjs [URL]

import { launchBrowser, poll } from "./browser.mjs";

const url = new URL(process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/");
url.searchParams.set("demo", "");
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
let failed = 0;
function check(name, ok, detail) {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` (${JSON.stringify(detail)})`}`);
  if (!ok) failed++;
}
await page.goto(url.href);
await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, { timeout: 60000 });

/** How long the readings of the song take, so that the curve is surely behind. */
let late = 0;
let reading = 0;
let lastRead = 0;
await page.route((u) => u.pathname.endsWith("/api/automation") && !u.search.includes("from="), async (route) => {
  reading++;
  if (late > 0) await new Promise((done) => setTimeout(done, late));
  const answer = await route.fetch().catch(() => null);
  if (answer) await route.fulfill({ response: answer }).catch(() => {});
  reading--;
  lastRead = Date.now();
});
const settle = () => page.evaluate(() => window.taktloft.view.settled());
const until = async (condition) => (await poll(async () => (await condition().catch(() => false)) === true, { timeout: 5000 })) !== null;
const quiet = () => until(async () => reading === 0 && Date.now() - lastRead > 200);
// Not through the page: that would be late too.
const data = async () => (await page.request.get(new URL("api/automation", url).href)).json();
const undo = async () => {
  await page.evaluate(() => window.taktloft.editorApi.run("undo"));
  await settle();
};
const track = (await data()).tracks[0];
const put = (points) => page.evaluate(([list, id]) =>
  window.taktloft.editorApi.setAutomation({ op: "put", target: "trackVolume", track: id, points: list }), [points, track]);
const points = async () => (await data()).lanes.find((l) => l.target === "trackVolume" && l.track === track)?.points ?? [];
let known = new Set();
async function song() {
  await settle();
  return (await points()).map((p) => `${known.has(p.id) ? p.id : "new"} ${p.bar}+${p.offset} ${p.value.toFixed(2)} ${p.shape}`).join("\n");
}

await put([{ bar: 0, offset: [1, 2], value: 0, shape: "linear" }, { bar: 1, offset: [1, 2], value: -12, shape: "sCurve" }, { bar: 2, offset: [1, 2], value: -6, shape: "linear" }]);
await page.evaluate(() => window.taktloft.view.canvas.focus());
await page.keyboard.press("Shift+A");
const lane = page.locator(".score-curve").first();
const circles = lane.locator("circle");
await until(async () => (await circles.count()) === 3);
await page.locator(".au-resolution").selectOption("16");
await quiet();
await page.waitForTimeout(500);
const [a, b, c] = await points();
known = new Set([a.id, b.id, c.id]);
const base = await song();
const shown = () => circles.evaluateAll((all) => all.map((e) => `${e.getAttribute("cx")},${e.getAttribute("cy")}`).join(" "));
const baseShown = await shown();
const frame = await lane.boundingBox();
/** Where the points of the start stand, on the screen. */
const spots = await circles.evaluateAll((all) => all.map((e) => {
  const r = e.getBoundingClientRect();
  return [r.x + r.width / 2, r.y + r.height / 2];
}));
const tool = (id) => page.locator(".score-tools select").first().selectOption(id);
async function stroke(from, to) {
  await page.mouse.move(...from);
  await page.mouse.down();
  await page.mouse.move((from[0] + to[0]) / 2, (from[1] + to[1]) / 2);
  await page.mouse.move(...to);
  await page.mouse.up();
}
/** Between the first two points and at a height of the lane. */
const between = (part, level) => [spots[0][0] + (spots[1][0] - spots[0][0]) * part, frame.y + frame.height * level];
/** The middle of a point as it shows now (-1: the last). Asked in one go, and again until it is
 * there: a redraw makes the points anew, and on a slow machine that comes between two questions. */
const middle = (index) => poll(() => page.evaluate((index) => {
  const r = [...document.querySelector(".score-curve")?.querySelectorAll("circle") ?? []].at(index)?.getBoundingClientRect();
  return r && r.width > 0 ? [r.x + r.width / 2, r.y + r.height / 2] : null;
}, index), { timeout: 5000, every: 10 });
/** The third point, which shows elsewhere (louder) after `before`. */
const third = () => middle(-1);

/** One step that changes two points, done and undone before each edit. */
const before = () => put([{ ...a, value: -20 }, { ...b, value: -30, shape: "step" }, { ...c, value: 3 }]);
const EDITS = {
  "a new point": { run: () => page.mouse.click(...between(0.5, 0.3)) },
  "dragging a point": { run: async () => stroke(await third(), [spots[2][0], frame.y + frame.height * 0.5]) },
  "erasing a point": { tool: "erase", run: async () => page.mouse.click(...(await third())) },
  "a line": { tool: "linear", run: () => stroke(between(0.2, 0.7), between(0.6, 0.2)) },
  "a wave": { tool: "sin", run: () => stroke(between(0.6, 0.2), between(0.2, 0.7)) },
  "erasing a stretch": { tool: "erase", run: () => stroke(between(0.8, 0.95), between(1.2, 0.95)) },
  "typing a value": { run: async () => {
    await circles.last().click({ button: "right" });
    const field = page.locator(".value-editor input");
    await field.fill("-9");
    await field.press("Enter");
  } },
};
async function run(edit, atOnce) {
  await tool(edit.tool ?? "pen");
  await before();
  await settle();
  await until(async () => (await shown()) !== baseShown);
  await quiet();
  const old = await shown();
  late = atOnce ? 500 : 0;
  await undo();
  if (!atOnce) {
    await until(async () => (await shown()) === baseShown);
    await quiet();
  } else if ((await shown()) !== old) check("the curve is behind", false);
  await edit.run();
  await page.waitForTimeout(50);
  const after = await song();
  late = 0;
  let back = after;
  if (after !== base) {
    await undo();
    back = await song();
  }
  check("one undo takes it back", back === base, back);
  await until(async () => (await shown()) === baseShown);
  await quiet();
  return after;
}
for (const [name, edit] of Object.entries(EDITS)) {
  const want = await run(edit, false);
  check(`${name} changes something`, want !== base);
  const is = await run(edit, true);
  check(`${name} right after an undo`, is === want, { want, is });
  if (process.env.SHOW) console.log(want);
}

// ---- A point the undo has just removed: nothing is written for it ----
await tool("pen");
await put([a, b, c, { bar: 1, offset: [0, 1], value: -40, shape: "linear" }].map(({ id, bar, offset, value, shape }) => ({ id, bar, offset, value, shape })));
await until(async () => (await circles.count()) === 4);
await quiet();
{
  const gone = await middle(1);
  late = 500;
  await undo();
  await stroke(gone, [gone[0], frame.y + frame.height * 0.3]);
  await page.waitForTimeout(50);
  check("dragging a point that is gone writes nothing", (await song()) === base, await song());
  late = 0;
  await until(async () => (await shown()) === baseShown);
  await quiet();
}

// ---- A bar deleted or inserted, and the undo: the edit stays in the bar it is made in ----
{
  /** The middle of a bar of the score as it is drawn now, at a height of the lane. */
  const inBar = (bar, level) => page.evaluate(([bar, level]) => {
    const view = window.taktloft.view;
    const canvas = view.canvas.getBoundingClientRect();
    const lane = document.querySelector(".score-curve").getBoundingClientRect();
    const x = (view.columnX(bar) + view.columns.get(bar).width / 2 - view.x) * view.scale;
    return [canvas.x + x, lane.y + lane.height * level];
  }, [bar, level]);
  /** The grid lines in the first three bars. The lane asks the engine for them after the score is
   * drawn; until they are there, a click goes by the grid of the layout before. */
  const grid = () => page.evaluate(() => {
    const view = window.taktloft.view;
    const end = (view.columnX(3) - view.x) * view.scale - 1;
    return [...document.querySelectorAll(".score-curve")[0].querySelectorAll(".au-grid")].map((e) => Number(e.getAttribute("x1"))).filter((x) => x < end).map((x) => x.toFixed(1)).join(" ");
  });
  const baseGrid = await grid();
  const last = async () => (await points()).at(-1).id;
  const edits = {
    "a new point": async () => page.mouse.click(...(await inBar(2, 0.3))),
    "dragging a point": async () => stroke(await third(), await inBar(1, 0.4)),
    "a line": async () => {
      await tool("linear");
      await stroke(await inBar(0, 0.6), await inBar(2, 0.2));
    },
  };
  const at = await last();
  for (const command of ["deleteBar", "insertBar"]) {
    for (const [name, edit] of Object.entries(edits)) {
      const once = async (behind) => {
        await tool("pen");
        await page.evaluate((id) => {
          window.taktloft.view.selectBars(0, 0);
          window.taktloft.editorApi.run(id);
        }, command);
        await settle();
        await until(async () => (await shown()) !== baseShown);
        await quiet();
        late = behind ? 500 : 0;
        await undo();
        await until(() => page.evaluate(() => [0, 1, 2].every((bar) => window.taktloft.view.columns.has(bar))));
        if (!behind) {
          await until(async () => (await shown()) === baseShown);
          await quiet();
        }
        check(`${command}: the grid is there`, await until(async () => (await grid()) === baseGrid));
        await edit();
        await page.waitForTimeout(50);
        const is = await song();
        late = 0;
        if (is !== base) await undo();
        check(`${command}: one undo takes it back`, (await song()) === base, await song());
        await until(async () => (await shown()) === baseShown);
        await quiet();
        return is;
      };
      const want = await once(false);
      const is = await once(true);
      check(`${name} right after undoing ${command}`, is === want && want !== base, { want, is });
    }
  }
  check("the points are still the same", (await last()) === at);
  await tool("pen");
}

// ---- Edits faster than the song answers ----
late = 300;
await page.mouse.click(...between(0.3, 0.3));
await page.mouse.click(...between(0.7, 0.3));
await song();
check("two points drawn quickly are both there", (await points()).length === 5, await song());
late = 0;
check("no page errors", errors.length === 0, errors);
await browser.close();
process.exit(failed ? 1 : 0);
