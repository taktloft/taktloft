// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #797, mock-up D: a grace note is a beat with a technique. The keys are really pressed in
// the app (demo song, bar 4) and the score is its own drawing. Added on top, because the app
// can't do it yet: the cursor on a grace note, its hammer-on slur and ghost brackets, the button
// and the choice of the place in the Note tab. Needs a built UI and `tools/devserver --demo`.
//
//   node technique.mjs [port=8321] [only=steps,panel,dark,small,large-200,small-80,tiny-320]

import path from "node:path";
import { launchBrowser } from "../../../../../ui/scripts/browser.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const arg = (name, usual) => process.argv.find((a) => a.startsWith(`${name}=`))?.slice(name.length + 1) ?? usual;
const url = `http://127.0.0.1:${arg("port", "8321")}/?demo`;
const only = arg("only", "").split(",").filter(Boolean);
const wanted = (name) => !only.length || only.includes(name);
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });

async function open({ size, ui, theme, zoom }) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: 1.5, colorScheme: theme ?? "light" });
  await context.addInitScript((percent) => {
    localStorage.clear();
    if (percent) {
      localStorage.setItem("uiSize", String(percent));
      localStorage.setItem("sizeUnit", "2");
    }
  }, ui);
  const page = await context.newPage();
  page.on("pageerror", (e) => console.log("page error:", e.message));
  await page.goto(url);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.system, null, { timeout: 60000 });
  await page.evaluate((z) => {
    const t = window.taktloft;
    t.app.actions.showTracks(null);
    t.dock.hide("overview");
    t.dock.hide("mixer");
    t.view.setZoom(z);
  }, zoom ?? 2);
  await page.waitForTimeout(500);
  const press = async (...keys) => {
    for (const key of keys) {
      await page.keyboard.press(key);
      await page.waitForTimeout(200);
    }
  };
  /** Bar 4 with the 8 on its third beat, and the cursor there. */
  const field = async (name) => (await page.locator(`#overview-fields [data-field="${name}"]`).textContent()) ?? "";
  const start = async () => {
    for (let round = 0; round < 6; round += 1) {
      await page.locator("#score").focus();
      for (let n = 0; n < 25; n += 1) await page.keyboard.press("Control+z");
      await page.waitForTimeout(400);
      await page.evaluate(() => window.taktloft.editorApi.goTo(0, 3));
      await page.waitForTimeout(350);
      for (let n = 0; n < 8 && !(await field("beat")).includes("3 of"); n += 1) await press((await field("beat")).includes("end") ? "ArrowLeft" : "ArrowRight");
      for (let n = 0; n < 8 && !/String\s*3/.test(await field("note")); n += 1) await press(/String\s*[12]/.test(await field("note")) ? "ArrowDown" : "ArrowUp");
      await press("8");
      await page.waitForTimeout(200);
      if (/4 of/.test(await field("bar")) && /3 of 5/.test(await field("beat")) && /3, fret 8/.test(await field("note"))) return;
    }
    throw new Error("the cursor didn't get to the 8");
  };
  const grace = () => page.evaluate(() => window.taktloft.editorApi.set({ beatEffects: { grace: "before" } }));
  return { context, page, press, start, grace };
}

/** Draws on the score what the app can't yet: `marks` = { string, note, slur, ghost, flags }. */
const draw = (page, marks) =>
  page.evaluate(async (m) => {
    const v = window.taktloft.view;
    v.x = Math.max(0, v.columnX(3) - 1);
    v.y = 0;
    if (m) v.cursor = null;
    v.requestDraw();
    await new Promise((r) => setTimeout(r, 350));
    document.querySelector("#mk-marks")?.remove();
    const c = v.columns.get(3);
    const r = v.canvas.getBoundingClientRect();
    const u = (v.scale * r.width) / v.canvas.clientWidth;
    const main = c.beats[2];
    const px = (x) => r.x + (v.columnX(3) + x - v.x) * u;
    const py = (y) => r.y + (y - v.y) * u;
    const y8 = c.notes[main.firstNote].yTab;
    if (m) {
      const box = document.createElement("div");
      box.id = "mk-marks";
      const ink = getComputedStyle(document.body).getPropertyValue("--text");
      const x = px(main.x - 1.13);
      const y = py(y8 + (m.down ?? 0) * 1.5);
      const line = `fill="none" stroke="${ink}" stroke-linecap="round"`;
      let svg = `<rect x="${x - 0.72 * u}" y="${y - 0.75 * u}" width="${1.44 * u}" height="${1.5 * u}" rx="3" fill="var(--primary)" fill-opacity=".16" stroke="var(--primary)" stroke-width="2"/>`;
      if (m.ghost) svg += `<path d="M${x - 0.42 * u} ${y - 0.5 * u}q${-0.34 * u} ${0.5 * u} 0 ${u}M${x + 0.42 * u} ${y - 0.5 * u}q${0.34 * u} ${0.5 * u} 0 ${u}" ${line} stroke-width="${0.11 * u}"/>`;
      if (m.slur) {
        const to = px(main.x);
        const top = y - 0.85 * u;
        svg += `<path d="M${x} ${top}Q${(x + to) / 2} ${top - 1.1 * u} ${to} ${top}" ${line} stroke-width="${0.13 * u}"/><text x="${(x + to) / 2}" y="${top - 0.95 * u}" text-anchor="middle" font-family="Noto Sans, Inter, sans-serif" font-weight="600" font-size="${1.05 * u}" fill="${ink}">${m.slur}</text>`;
      }
      box.innerHTML = `<svg style="position:fixed;inset:0;z-index:5;pointer-events:none" width="100%" height="100%">${svg}</svg>`;
      document.body.append(box);
    }
    return { x: r.x, y: py(y8 - 20), width: px(29.5) - r.x, height: 28.5 * u };
  }, marks);

/** The Note tab as it will be with the cursor on the grace note. */
const panel = (page) =>
  page.evaluate(async () => {
    if (document.body.hasAttribute("data-compact") || !document.querySelector(".note-tab")) window.taktloft.dock.show("inspector");
    await new Promise((r) => setTimeout(r, 700));
    const tab = document.querySelector(".note-tab");
    const button = (label) => [...tab.querySelectorAll("button")].find((b) => (b.getAttribute("aria-label") ?? "").startsWith(label));
    for (const b of tab.querySelectorAll('[data-group="durations"] button, [data-group="effects"] button')) b.setAttribute("aria-pressed", "false");
    button("Thirty-second note").setAttribute("aria-pressed", "true");
    button("Hammer-on").setAttribute("aria-pressed", "true");
    // The whammy bar has a section of its own further down: its button goes behind the arrow.
    const ghost = button("Ghost note");
    const grace = ghost.cloneNode(false);
    grace.setAttribute("aria-label", "Grace note");
    grace.setAttribute("aria-pressed", "true");
    grace.innerHTML = '<span style="font:30px/1 Bravura;position:relative;top:-.12em">\u{E560}</span>';
    ghost.after(grace);
    button("Whammy bar: dive").remove();
    const fold = document.createElement("details");
    fold.className = "edit-fold";
    fold.open = true;
    fold.innerHTML = `<summary><span>Grace note</span><span class="edit-fold-value">Before the beat</span></summary><div class="edit-fold-body"><div class="edit-fields"><label class="edit-row"><span>Plays</span><select><option>Before the beat</option><option>On the beat</option></select></label></div></div>`;
    const curves = tab.querySelector('details[data-section="note.curves"]');
    if (curves) curves.before(fold);
    else tab.append(fold);
    const field = (name, text) => {
      const value = document.querySelector(`#overview-fields [data-field="${name}"] .status-value`);
      if (value) value.textContent = text;
    };
    field("beat", "grace note before 3 of 5");
    field("note", "3, fret 5 (C4)");
    field("value", "Thirty-second note");
    const tip = document.querySelector("#tip .tip-text");
    if (tip) tip.innerHTML = '<kbd class="tip-key">0 … 9</kbd> type a fret · <kbd class="tip-key">+</kbd> <kbd class="tip-key">-</kbd> note value · <kbd class="tip-key">Shift+G</kbd> normal note again';
    if (document.body.hasAttribute("data-compact") || innerHeight < 700) grace.scrollIntoView({ block: "center" });
  });

const DESK = { size: [1440, 900] };
if (wanted("steps")) {
  const { context, page, press, start, grace } = await open(DESK);
  /** Title, keys, what happens; the keys pressed before; what is drawn on top. */
  const steps = [
    ["1", "", "The cursor is on the 8.", [], null],
    ["2", "Insert", "A beat in front of it, as today.", ["Insert"], null],
    ["3", "5", "Type its fret, as today.", ["Insert", "5"], null],
    ["4", "Shift+G", "<b>New:</b> it is a grace note. It gets small and takes no time in the bar. The cursor stays on it.", ["Insert", "5", "+", "+", "grace"], {}],
    ["5", "+", "One step shorter, like any note. Its flags will show it (not drawn here yet).", ["Insert", "5", "+", "+", "+", "grace"], {}],
    ["6", "H", "Hammer-on into the 8, because 5 is lower.", ["Insert", "5", "+", "+", "+", "h", "grace"], { slur: "H" }],
    ["", "9 instead of 5", "The same H is a pull-off, because 9 is higher.", ["Insert", "9", "+", "+", "+", "h", "grace"], { slur: "P" }],
    ["", "↓ 7 G", "On another string, as a ghost note.", ["Insert", "ArrowDown", "7", "+", "+", "+", "grace"], { down: 1, ghost: true }],
  ];
  const cards = [];
  for (const [n, key, text, keys, marks] of steps) {
    await start();
    for (const k of keys) await (k === "grace" ? grace() : press(k));
    await page.waitForTimeout(350);
    const clip = await draw(page, marks);
    cards.push({ n, key, text, image: (await page.screenshot({ clip })).toString("base64") });
  }
  await context.close();
  const sheet = await browser.newPage({ viewport: { width: 1500, height: 800 }, deviceScaleFactor: 1.5 });
  /** When the notes sound: the 2 before, the grace note, the 8; the line is the beat of the 8. */
  const time = (name, from, width, main) => `<text x="0" y="0" font-size="14" font-weight="600">${name}</text><rect x="0" y="10" width="${from - 3}" height="34" rx="5" fill="#d9cfcc"/><rect x="${from}" y="10" width="${width}" height="34" rx="5" fill="#b43a3a"/><rect x="${main}" y="10" width="${397 - main}" height="34" rx="5" fill="#d9cfcc"/><path d="M200 4V56" stroke="#2a2020" stroke-width="2" stroke-dasharray="4 3"/><text x="12" y="32" font-size="14">2</text><text x="${from + width / 2}" y="32" font-size="14" fill="#fff" text-anchor="middle">5</text><text x="${main + 12}" y="32" font-size="14">8</text>`;
  const when = `<figure><figcaption><span><b>When it plays</b>, chosen in the Note tab. The line is the beat of the 8.</span></figcaption><svg viewBox="-4 -18 408 190" width="100%" font-family="Noto Sans, Inter, sans-serif" fill="#2a2020">${time("Before the beat: right after the 2, which ends earlier", 168, 29, 200)}<g transform="translate(0 100)">${time("On the beat: the 8 follows right after it", 200, 29, 232)}</g></svg></figure>`;
  const card = (c) => `<figure><figcaption>${c.n ? `<i>${c.n}</i>` : ""}${c.key ? `<kbd>${c.key}</kbd>` : ""}<span>${c.text}</span></figcaption><img src="data:image/png;base64,${c.image}"></figure>`;
  await sheet.setContent(`<style>
    body { margin: 0; padding: 22px; font: 15px/1.4 "Noto Sans", Inter, sans-serif; color: #2a2020; background: #fbf5f3; }
    h2 { font-size: 17px; margin: 4px 0 10px; } h2:not(:first-child) { margin-top: 22px; }
    div { display: grid; grid-template-columns: repeat(3, 1fr); gap: 14px; }
    figure { margin: 0; padding: 10px; border: 1px solid #e3d6d2; border-radius: 10px; background: #fff; }
    figcaption { display: flex; align-items: baseline; gap: 8px; min-height: 64px; } img { width: 100%; display: block; }
    i { font-style: normal; font-weight: 700; color: #a52a2a; } kbd { flex: none; padding: 1px 8px; border: 1px solid #cbb; border-radius: 5px; background: #faf6f5; font: 600 14px "Noto Sans", sans-serif; }
  </style><h2>From a normal note to a grace note, with the usual keys</h2><div>${cards.slice(0, 6).map(card).join("")}</div>
  <h2>Everything else works as on any note</h2><div>${cards.slice(6).map(card).join("")}${when}</div>`);
  await sheet.screenshot({ path: path.join(here, "..", "d-steps.png"), fullPage: true });
  await sheet.close();
  console.log("d-steps");
}

const EDGES = {
  panel: DESK,
  dark: { ...DESK, theme: "dark" },
  small: { size: [800, 600], zoom: 1.4 },
  "large-200": { size: [960, 640], ui: 200, zoom: 1.4 },
  "small-80": { size: [560, 420], ui: 80, zoom: 1.2 },
  "tiny-320": { size: [320, 256], zoom: 1 },
};
for (const [name, shape] of Object.entries(EDGES).filter(([n]) => wanted(n))) {
  const { context, page, press, start, grace } = await open(shape);
  await start();
  await press("Insert", "5", "+", "+", "+", "h");
  await grace();
  await page.waitForTimeout(350);
  await draw(page, { slur: "H" });
  await panel(page);
  await page.waitForTimeout(250);
  // The panel may have moved or covered the score.
  if (shape.size[0] > 1000) await draw(page, { slur: "H" });
  else await page.evaluate(() => document.querySelector("#mk-marks")?.remove());
  await page.screenshot({ path: path.join(here, "..", `d-${name}.png`) });
  console.log(`d-${name}`);
  await context.close();
}
await browser.close();
