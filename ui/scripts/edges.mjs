// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The interface at its edges (#629, #627): every panel and the main dialogs, through a matrix of
// window sizes × interface sizes, checked by bounding boxes (no pixel diffs). For each case:
//   - the page doesn't scroll sideways or down (the score and the panels scroll inside);
//   - no control (button, field, tab, link, slider) is cut off by a box that can't scroll to it,
//     or lies outside the window with no way to scroll it in;
//   - every control in view gets the click at its middle (nothing lies over it);
//   - a dialog fits in the window, or scrolls inside.
// Browser zoom is a smaller viewport in CSS px: Z % zoom of a W×H window is W/Z × H/Z. The
// smallest case is the WCAG reflow case, 1280×1024 at 400 % = 320×256, a stress test for a
// desktop app: there only reachability and overlap count, not the page's own scrolling.
// Windows too small for the interface size show the compact layout (#647): its panels open as
// the sheet over the score, and its ⋯ menu is checked like a dialog.
// Known problems are listed in KNOWN with their issue; anything else fails. Needs
// `tools/devserver --demo --fake-updates` (without the flag the update panel is skipped).
//
//   node scripts/edges.mjs [URL] [--only 800x600@200] [--shots DIR]

import { mkdirSync } from "node:fs";
import { launchBrowser } from "./browser.mjs";

const url = process.argv.find((a) => a.startsWith("http")) ?? "http://127.0.0.1:8317/";
const arg = (name) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : null);
const shots = arg("--shots");
const only = arg("--only");
if (shots) mkdirSync(shots, { recursive: true });

// [width, height, interface sizes, what it stands for, stress test]
const WINDOWS = [
  [320, 256, [80, 100], "1280×1024 at 400 % zoom (WCAG reflow)", true],
  [640, 480, [80, 100, 200], "a small window, or 1280×960 at 200 % zoom", false],
  [800, 600, [80, 100, 200], "a small window", false],
  [1024, 614, [100, 200], "a 1280×768 laptop at 125 % OS scaling", false],
  [1920, 1080, [80, 200], "full HD", false],
  [2560, 1440, [200], "a large screen", false],
];
const PANELS = ["overview", "mixer", "automation", "inspector", "drumgrid", "instrument", "tuner", "settings"];

// Known problems, each with its issue: { where: case and panel ("800x600@200 mixer"), what: the
// failure message }, both regular expressions. They are reported as "known", not failed; one
// that no longer happens is reported too, so the entry can go.
// A whole case is listed while its layout is broken throughout; narrow the entry as it gets fixed.
const KNOWN = [];

const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
let failed = 0;
let known = 0;
const knownSeen = new Set();
function check(ok, where, what) {
  if (ok) {
    console.log(`ok   ${where}: ${what}`);
    return;
  }
  const k = KNOWN.findIndex((e) => e.where.test(where) && e.what.test(what));
  if (k >= 0) {
    known++;
    knownSeen.add(k);
    console.log(`known ${where}: ${what} (${KNOWN[k].issue})`);
    return;
  }
  failed++;
  console.log(`FAIL ${where}: ${what}`);
}

/** A name as long as one can be. */
const LONG_PRESET = "Rehearsal copy for the second guitar, with chord diagrams";

/** A fresh page with the demo song and nothing remembered but the interface size and presets of
 *  page and style. */
async function open(width, height, size) {
  const context = await browser.newContext({ viewport: { width, height } });
  await context.addInitScript(([p, name]) => {
    if (!sessionStorage.getItem("edges-test")) {
      localStorage.clear();
      localStorage.setItem("uiSize", String(p));
      localStorage.setItem("sizeUnit", "2");
      const presets = [name, ...Array.from({ length: 15 }, (_, k) => `Preset ${k + 1}`)];
      localStorage.setItem("stylesheetPresets", JSON.stringify(presets.map((n) => ({ name: n, style: {} }))));
      sessionStorage.setItem("edges-test", "1");
    }
  }, [size, LONG_PRESET]);
  const page = await context.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const address = new URL(url);
  address.searchParams.set("demo", "");
  await page.goto(address.href);
  await page.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.columns.get(0), null, { timeout: 30000 });
  await page.waitForTimeout(300);
  return { page, errors };
}

/** Waits until a panel that was shown has its place and size: a floating one gets them a few
 * drawn frames later, which takes a slow machine longer than any fixed time. What still changes
 * after five seconds is checked as it is. */
async function settle(page) {
  await page.waitForTimeout(250);
  await page.evaluate(async () => {
    const boxes = () =>
      [...document.querySelectorAll(".dv-groupview, .dv-tabs-container")].map((el) => Object.values(el.getBoundingClientRect().toJSON()).join()).join(";");
    const start = performance.now();
    let last = boxes();
    for (let same = 0; same < 5 && performance.now() - start < 5000; ) {
      await new Promise(requestAnimationFrame);
      const now = boxes();
      same = now === last ? same + 1 : 0;
      last = now;
    }
  });
}

/** The controls under `root` (a selector; the whole page when null) that can't be reached or
 * clicked, and how the page scrolls. Runs in the page. */
function inspect(rootSelector) {
  const SELECTOR =
    'button, input:not([type="hidden"]), select, textarea, a[href], [role="tab"], [role="button"], [role="slider"], [role="menuitem"], [role="menuitemradio"], [role="menuitemcheckbox"], [role="checkbox"], [role="radio"], [role="switch"]';
  const root = rootSelector ? document.querySelector(rootSelector) : document.body;
  const vw = document.documentElement.clientWidth;
  const vh = document.documentElement.clientHeight;
  const name = (el) => {
    const label = el.getAttribute("aria-label") || el.getAttribute("title") || el.textContent?.trim().slice(0, 30) || "";
    const id = el.id ? `#${el.id}` : "";
    const cls = !id && typeof el.className === "string" && el.className ? `.${el.className.trim().split(/\s+/)[0]}` : "";
    return `${el.tagName.toLowerCase()}${id}${cls}${label ? ` "${label.replace(/\s+/g, " ")}"` : ""}`;
  };
  const shown = (el) => {
    if (el.getClientRects().length === 0) return false;
    const style = getComputedStyle(el);
    if (style.visibility === "hidden" || style.opacity === "0") return false;
    if (el.closest('[aria-hidden="true"], [inert], dialog:not([open])')) return false;
    // The content of a closed <details> is folded away (its summary stays).
    const fold = el.closest("details:not([open])");
    if (fold && !el.closest("summary")) return false;
    return true;
  };
  // Floating panels lie over the dock by design (they can be moved), and so does the compact
  // layout's sheet (it can be dragged lower or closed, #647): what they cover counts as
  // reachable. The track names beside the score and the drum grid move with their own camera
  // (a transform, no DOM scroll): they count as boxes that scroll.
  const floating = window.taktloft.dock.api.groups
    .filter((g) => g.api.location.type === "floating")
    // The whole floating box, with its resize handles (they lie a few pixels over its edges).
    .map((g) => g.element.closest(".dv-resize-container") ?? g.element.parentElement ?? g.element);
  const sheet = document.getElementById("panel-sheet");
  if (sheet && !sheet.hidden) floating.push(sheet);
  // So does the mixer's channel column in a narrow panel (#695): Esc, its button or going on to a
  // strip closes it.
  const column = document.querySelector('.console[data-column="sheet"] .channel-column');
  if (column) floating.push(column);
  const SCROLLS_WITH_SCORE = ".track-headers, .drumgrid";
  const problems = [];
  let controls = 0;
  for (const el of root ? root.querySelectorAll(SELECTOR) : []) {
    if (!shown(el)) continue;
    // Controls inside another control (a button in a tab) are checked with it.
    if (el.parentElement?.closest(SELECTOR) && el.parentElement.closest(SELECTOR) !== el) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) continue;
    controls++;
    // Walk out through the ancestors that clip. One that scrolls on an axis can bring the
    // control into its own box on that axis: from there on the control counts as being there
    // (its start at the box's start). One that doesn't scroll and cuts the control cuts it off.
    // [left, top, right, bottom] ends as the part that is visible now, for the click.
    let [x0, y0, x1, y1] = [r.left, r.top, r.right, r.bottom];
    let [left, top, right, bottom] = [r.left, r.top, r.right, r.bottom];
    let reachable = true;
    let cutBy = null;
    let inCamera = false;
    for (let a = el.parentElement; a && a !== document.documentElement; a = a.parentElement) {
      const s = getComputedStyle(a);
      const camera = a.matches(SCROLLS_WITH_SCORE);
      inCamera ||= camera;
      const clipX = camera || s.overflowX !== "visible";
      const clipY = camera || s.overflowY !== "visible";
      if (!clipX && !clipY) {
        if (s.position === "fixed") break;
        continue;
      }
      const ar = a.getBoundingClientRect();
      const scrollsX = camera || (/auto|scroll/.test(s.overflowX) && a.scrollWidth > a.clientWidth + 1);
      const scrollsY = camera || (/auto|scroll/.test(s.overflowY) && a.scrollHeight > a.clientHeight + 1);
      // Cut means less than half of it shows: a handle half over an edge (an automation point
      // at bar 1) can still be grabbed.
      const showsX = Math.min(x1, ar.right) - Math.max(x0, ar.left);
      const showsY = Math.min(y1, ar.bottom) - Math.max(y0, ar.top);
      // A box that scrolls brings in all of a control, also one that shows in part.
      if (clipX && scrollsX && (x0 < ar.left - 1 || x1 > ar.right + 1)) [x0, x1] = [ar.left, ar.left + Math.min(x1 - x0, ar.width)];
      else if (clipX && !scrollsX && showsX < (x1 - x0) / 2) {
        reachable = false;
        cutBy ??= name(a);
      }
      if (clipY && scrollsY && (y0 < ar.top - 1 || y1 > ar.bottom + 1)) [y0, y1] = [ar.top, ar.top + Math.min(y1 - y0, ar.height)];
      else if (clipY && !scrollsY && showsY < (y1 - y0) / 2) {
        reachable = false;
        cutBy ??= name(a);
      }
      if (clipX) [left, right] = [Math.max(left, ar.left), Math.min(right, ar.right)];
      if (clipY) [top, bottom] = [Math.max(top, ar.top), Math.min(bottom, ar.bottom)];
      // The message stack is in the browser's top layer: no ancestor above it clips it.
      if (a.matches(".message-stack")) break;
      // Nor does one clip a box with a fixed position (a menu that opens from the ⋯ menu); if
      // something did, the click below would miss the control.
      if (s.position === "fixed") break;
    }
    // The window: the page itself may scroll (checked on its own below).
    const pageScrollsX = document.documentElement.scrollWidth > vw + 1;
    const pageScrollsY = document.documentElement.scrollHeight > vh + 1;
    if ((x1 > vw + 1 || x0 < -1) && !pageScrollsX && !inCamera) {
      reachable = false;
      cutBy ??= "the window";
    }
    // A message in the stack that scrolls (the stack is higher than the window) is brought in by
    // scrolling the stack: the stack itself is checked to lie inside the window.
    const stack = el.closest(".message-stack");
    const inScrollingStack = !!stack && stack.scrollHeight > stack.clientHeight + 1;
    if ((y1 > vh + 1 || y0 < -1) && !pageScrollsY && !inCamera && !inScrollingStack) {
      reachable = false;
      cutBy ??= "the window";
    }
    [left, top, right, bottom] = [Math.max(left, 0), Math.max(top, 0), Math.min(right, vw), Math.min(bottom, vh)];
    if (!reachable) {
      problems.push(`${name(el)} is cut off by ${cutBy} with no way to scroll to it`);
      continue;
    }
    // In view (at least 4 px of it): the click at the middle of the visible part reaches it.
    if (right - left < 4 || bottom - top < 4) continue;
    const x = (left + right) / 2;
    const y = (top + bottom) / 2;
    const hit = document.elementFromPoint(x, y);
    // A label that belongs to the control counts as the control.
    const label = hit?.closest("label");
    if (hit && (el === hit || el.contains(hit) || hit.contains(el) || (label && (label.control === el || label.contains(el))))) continue;
    // A sash (the strip that resizes two areas) lies a few pixels over their edges by design.
    if (hit && (hit.closest(".dv-floating-titlebar, .dv-sash") || floating.some((f) => f.contains(hit) && !f.contains(el)))) continue;
    problems.push(`${name(el)} is covered by ${hit ? name(hit) : "nothing"} at its middle (${Math.round(x)},${Math.round(y)})`);
  }
  return {
    controls,
    problems,
    scrollWidth: document.documentElement.scrollWidth,
    scrollHeight: document.documentElement.scrollHeight,
    vw,
    vh,
  };
}

/** Checks `rootSelector` (null: the whole page) in this case and reports. */
async function checkPart(page, where, rootSelector, stress) {
  const m = await page.evaluate(inspect, rootSelector);
  if (!stress) {
    check(m.scrollWidth <= m.vw + 1, where, `the page doesn't scroll sideways (${m.scrollWidth} <= ${m.vw})`);
    check(m.scrollHeight <= m.vh + 1, where, `the page doesn't scroll down (${m.scrollHeight} <= ${m.vh})`);
  }
  check(m.controls > 0, where, `has controls to check (${m.controls})`);
  // One line per problem, at most ten, so a broken layout doesn't flood the log.
  for (const p of m.problems.slice(0, 10)) check(false, where, p);
  if (m.problems.length > 10) check(false, where, `and ${m.problems.length - 10} more problems like these`);
  if (m.problems.length === 0) check(true, where, `every control can be reached and clicked (${m.controls})`);
}

/** Opens a dialog with `openIt`, checks it fits (or scrolls) and its controls, then closes it. */
async function checkDialog(page, where, selector, openIt) {
  try {
    await openIt();
    await page.locator(selector).waitFor({ state: "visible", timeout: 5000 });
  } catch {
    check(false, where, `the dialog ${selector} opens`);
    return;
  }
  const fit = await page.evaluate((s) => {
    const d = document.querySelector(s);
    const r = d.getBoundingClientRect();
    const scrolls = d.scrollHeight > d.clientHeight + 1 || d.scrollWidth > d.clientWidth + 1;
    const style = getComputedStyle(d);
    return {
      inside: r.left >= -1 && r.top >= -1 && r.right <= innerWidth + 1 && r.bottom <= innerHeight + 1,
      scrollable: scrolls && /auto|scroll/.test(style.overflowY + style.overflowX),
      box: [r.left, r.top, r.right, r.bottom].map(Math.round).join(","),
    };
  }, selector);
  check(fit.inside, where, `the dialog is inside the window (${fit.box})`);
  if (shots) await page.screenshot({ path: `${shots}/${where.replace(/[^\w@-]+/g, "_")}.png` });
  await checkPart(page, where, selector, true);
  await page.keyboard.press("Escape");
  await page.locator(selector).waitFor({ state: "hidden", timeout: 3000 }).catch(() => undefined);
}

/** Brings the pretended update to "downloaded" once: the server keeps it, so the pages after the
 * first one start with it. False where the server has no pretend updates. */
let updateReady = null;
async function prepareUpdate(page) {
  if (updateReady !== null) return updateReady;
  updateReady = false;
  if ((await page.evaluate(async () => (await fetch("api/update")).status)) === 404) return false;
  try {
    await page.locator("#update-button").waitFor({ state: "visible", timeout: 20000 });
    await page.click("#update-button");
    await page.click("#update-install");
    await page.locator("#update-restart").waitFor({ state: "visible", timeout: 20000 });
    await page.keyboard.press("Escape");
    updateReady = true;
  } catch {
    check(false, "update panel", "the pretend update can be downloaded");
  }
  return updateReady;
}

let cases = 0;
for (const [width, height, sizes, what, stress] of WINDOWS) {
  for (const size of sizes) {
    const label = `${width}x${height}@${size}`;
    if (only && only !== label) continue;
    cases++;
    console.log(`-- ${label}: ${what}, interface size ${size} %${stress ? " (stress test: reach and overlap only)" : ""}`);
    const { page, errors } = await open(width, height, size);
    // A strum and a text at the cursor: the Note tab shows its strum sliders (#367) and the field
    // for texts has one to offer (#138).
    // On a beat: the first bars can be on their way again just after the start.
    await page.waitForFunction(() => window.taktloft.editorApi.goTo(0, 0) && window.taktloft.view.cursor?.beat, null, { timeout: 30000 });
    await page.evaluate(() => window.taktloft.editorApi.set({ beatEffects: { stroke: "brushDown", text: "with distortion" } }, true));
    await checkPart(page, `${label} default layout`, null, stress);
    if (shots) await page.screenshot({ path: `${shots}/${label}.png` });

    for (const id of PANELS) {
      const was = await page.evaluate((p) => window.taktloft.dock.isVisible(p), id);
      await page.evaluate((p) => window.taktloft.dock.show(p, true), id);
      await settle(page);
      const where = `${label} ${id}`;
      const visible = await page.evaluate((p) => window.taktloft.dock.isVisible(p), id);
      check(visible, where, "the panel shows");
      if (visible) {
        await checkPart(page, where, null, stress);
        if (shots) await page.screenshot({ path: `${shots}/${label}-${id}.png` });
        // The mixer's channel column, over or beside the strips (#695).
        const channel = page.locator(".mixer-head .channel-toggle");
        if (id === "mixer" && (await channel.count()) > 0) {
          const open = (await channel.getAttribute("aria-pressed")) === "true";
          await channel.click({ timeout: 3000 });
          await settle(page);
          check((await page.locator(".channel-column").count()) === (open ? 0 : 1), `${where} column`, "its button opens and closes it");
          await checkPart(page, `${where} column ${open ? "closed" : "open"}`, null, stress);
          if (shots) await page.screenshot({ path: `${shots}/${label}-${id}-column.png` });
          await channel.click({ timeout: 3000 });
        }
      }
      if (!was) await page.evaluate((p) => window.taktloft.dock.hide(p), id);
      await page.waitForTimeout(100);
    }

    // The Edit panel's Tuning section (#655): the Track tab with the preset menu, a row at each
    // end that adds a string, and the field for a typed tuning showing its error.
    {
      const where = `${label} tuning`;
      const was = await page.evaluate(() => window.taktloft.dock.isVisible("inspector"));
      await page.evaluate(() => window.taktloft.dock.show("inspector", true));
      await settle(page);
      try {
        // A DOM click: at the smallest sizes the toolbar can cover the tabs (checked above).
        await page.getByRole("tab", { name: "Track", exact: true }).first().evaluate((el) => el.click());
        // In a strip (#726) the section is one line that opens a box with its controls: once it has
        // been drawn in full and found too tall.
        await settle(page);
        const line = page.locator('.edit-line[data-section="track.tuning"] > button').first();
        const boxed = (await line.count()) > 0;
        if (boxed) await line.evaluate((el) => el.click());
        await page.locator(".tuning select").first().selectOption("custom", { timeout: 3000 });
        const typed = page.locator(".tuning-typed input");
        await typed.fill("not a tuning");
        await typed.evaluate((el) => el.dispatchEvent(new Event("change", { bubbles: true })));
        await page.locator(".tuning .edit-problem").waitFor({ timeout: 3000 });
        // From the top: a control that scrolls under the panel's sticky tab bar counts as covered.
        await page.evaluate(() => {
          document.querySelector(".edit-tabs-bar").closest(".inspector").scrollTop = 0;
        });
        await checkPart(page, where, boxed ? ".edit-popover" : null, stress || boxed);
        if (shots) await page.screenshot({ path: `${shots}/${label}-tuning.png` });
      } catch (e) {
        check(false, where, `the Tuning section opens: ${String(e).split("\n")[0]}`);
      }
      // The box, if one is open, before the panel behind it changes.
      if ((await page.locator(".edit-popover").count()) > 0) await page.locator(".edit-popover").press("Escape");
      if (!was) await page.evaluate(() => window.taktloft.dock.hide("inspector"));
      await page.getByRole("tab", { name: "Note", exact: true }).first().evaluate((el) => el.click()).catch(() => undefined);
    }

    // The boxes of the Edit panel's tiles (#205): every sign with its name, any tuplet (#181), the
    // time signature, the key and the clefs.
    {
      const was = await page.evaluate(() => window.taktloft.dock.isVisible("inspector"));
      await page.evaluate(() => window.taktloft.dock.show("inspector", true));
      await settle(page);
      for (const [tab, name, selector] of [
        ["Note", "note values", '[data-group="durations"] [aria-haspopup]:last-child'],
        ["Note", "any tuplet", '[data-group="durations"] [aria-label^="Any tuplet"]'],
        ["Note", "techniques", '[data-group="effects"] [aria-haspopup]'],
        ["Note", "marks", '[data-group="marks"] [aria-haspopup]'],
        ["Bar", "time", '.staff-tile[data-field="time"]'],
        ["Bar", "key", '.staff-tile[data-field="key"]'],
        ["Bar", "clef", '.staff-tile[data-field="clef"]'],
        ["Bar", "signs and jumps", '[data-group="signs"] [aria-haspopup]'],
      ]) {
        await checkDialog(page, `${label} box ${name}`, ".edit-popover", async () => {
          const button = page.getByRole("tab", { name: tab, exact: true }).first();
          if ((await button.getAttribute("aria-selected")) !== "true") {
            await button.evaluate((el) => el.click());
            // The sections settle: see the tuning below.
            await settle(page);
          }
          await page.locator(selector).first().evaluate((el) => el.click(), null, { timeout: 5000 });
        });
      }
      if (!was) await page.evaluate(() => window.taktloft.dock.hide("inspector"));
      await page.getByRole("tab", { name: "Note", exact: true }).first().evaluate((el) => el.click()).catch(() => undefined);
    }

    // The Edit panel follows its size (#726): every tab as a strip (docked at the top) and
    // floating large. The compact layout has neither; its sheet is checked above.
    if (!(await page.evaluate(() => "compact" in document.body.dataset))) {
      for (const [place, edge] of [["strip", "top"], ["floating", "float"]]) {
        await page.evaluate((to) => {
          window.taktloft.dock.moveTo("inspector", to);
          window.taktloft.dock.show("inspector", true);
          if (to === "float")
            window.taktloft.dock.api
              .getPanel("inspector")
              .group.api.setSize({ width: Math.min(900, Math.round(innerWidth * 0.8)), height: Math.min(640, Math.round(innerHeight * 0.6)) });
        }, edge);
        for (const tab of ["Note", "Bar", "Track", "Song"]) {
          await page.getByRole("tab", { name: tab, exact: true }).first().evaluate((el) => el.click());
          await settle(page);
          await checkPart(page, `${label} edit ${place} ${tab}`, ".inspector", true);
          if (shots) await page.screenshot({ path: `${shots}/${label}-edit-${place}-${tab}.png` });
        }
        // The Note tab of a piano has more: its pedal and fingers (#238).
        const piano = await page.evaluate(async () => {
          const { app, editorApi } = window.taktloft;
          const has = () => app.state.song.tracks.findIndex((track) => track.name === "Keys");
          if (has() < 0) await editorApi.set({ addTrack: { preset: "piano", name: "Keys" } });
          editorApi.goTo(has(), 0);
          return has();
        });
        await page.getByRole("tab", { name: "Note", exact: true }).first().evaluate((el) => el.click());
        await settle(page);
        // Once the panel has read the new track.
        await page.locator('[data-group="fingering"]').first().waitFor({ state: "attached", timeout: 5000 }).catch(() => undefined);
        check(piano > 0 && (await page.locator('[data-group="fingering"]').count()) > 0, `${label} edit ${place} piano`, "the fingers are there");
        await checkPart(page, `${label} edit ${place} piano`, ".inspector", true);
        if (shots) await page.screenshot({ path: `${shots}/${label}-edit-${place}-piano.png` });
        await page.evaluate(() => window.taktloft.editorApi.goTo(0, 0));
        await page.getByRole("tab", { name: "Note", exact: true }).first().evaluate((el) => el.click());
      }
      await page.evaluate(() => {
        window.taktloft.dock.moveTo("inspector", "left");
      });
      await page.waitForTimeout(100);
    }

    // The dialogs: print and export at each of its formats, and the Add Track dialog (from
    // the search).
    for (const [what, open] of [
      ["print", () => page.keyboard.press("Control+p")],
      ["audio export", () => page.keyboard.press("Control+Shift+E")],
      ["PDF export", async () => {
        await page.keyboard.press("Control+p");
        await page.locator("#export-format-pdf").evaluate((tab) => tab.click());
        await page.locator('input[name="export-files"][value="both"]').check();
      }],
      ["MusicXML export", async () => {
        await page.keyboard.press("Control+p");
        await page.locator("#export-format-musicxml").evaluate((tab) => tab.click());
        await page.locator("#export-issues").waitFor({ state: "attached", timeout: 5000 });
      }],
    ]) {
      await page.evaluate(() => document.getElementById("score").focus());
      await checkDialog(page, `${label} ${what}`, "dialog.export-window", open);
    }
    await page.evaluate(() => document.getElementById("score").focus());
    await checkDialog(page, `${label} add track`, "dialog.add-track", async () => {
      await page.keyboard.press("Shift+F4");
      await page.locator("#add-track-open").click({ timeout: 3000 });
    });
    // The field for a text on the score (#138), at the last beat in the window.
    await checkDialog(page, `${label} text on the score`, ".text-entry", async () => {
      await page.evaluate(() => {
        const { view, editorApi } = window.taktloft;
        const bar = view.columnAt(view.x + (view.canvas.clientWidth - 40) / view.scale);
        editorApi.goTo(0, Math.max(1, bar));
        document.getElementById("score").focus();
      });
      await page.keyboard.press("Shift+X");
      await page.locator('.text-entry [role="option"]').first().waitFor({ timeout: 3000 });
    });
    // The tag at the place of an undone change (#863): a note, and a fader of the closed mixer.
    for (const what of ["note", "fader"]) {
      const where = `${label} undo tag ${what}`;
      try {
        await page.evaluate(async (what) => {
          const { view, editorApi, app, dock } = window.taktloft;
          if (what === "note") {
            editorApi.goTo(0, 1);
            const column = view.columns.get(1);
            const beat = column.beats.find((b) => b.staff === 0 && b.noteCount > 0);
            view.setCursor(view.cursorOn(column, beat, column.notes[beat.firstNote].string));
            await view.type((column.notes[beat.firstNote].fret + 1) % 9, performance.now());
          } else {
            dock.hide("mixer");
            app.actions.setMix(1, { volume: app.state.mixer.tracks[1].volume === -7 ? -8 : -7 });
          }
          editorApi.goTo(0, 30);
          view.canvas.focus();
        }, what);
        await page.keyboard.press("Control+z");
        await page.locator(".replay-tag").waitFor({ timeout: 5000 });
        const box = await page.evaluate((what) => {
          const rect = (r) => [r.left, r.top, r.right, r.bottom];
          const tag = rect(document.querySelector(".replay-tag").getBoundingClientRect());
          const place = rect(what === "note" ? window.taktloft.view.placeBox() : document.activeElement.getBoundingClientRect());
          if (what === "fader") {
            // The part of it that shows in the mixer.
            const room = rect(document.activeElement.closest("[data-panel]").getBoundingClientRect());
            for (const k of [0, 1]) place[k] = Math.max(place[k], room[k]);
            for (const k of [2, 3]) place[k] = Math.min(place[k], room[k]);
          }
          return { tag, place, control: document.activeElement.getAttribute("role") };
        }, what);
        const [a, b] = [box.tag, box.place];
        if (what === "note") {
          const over = await page.evaluate(([x, y]) => document.elementFromPoint(x, y)?.id, [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2]);
          check(over === "score", where, `nothing lies over the note (${over})`);
        }
        check(a[0] >= -1 && a[1] >= -1 && a[2] <= width + 1 && a[3] <= height + 1, where, `the tag is inside the window (${JSON.stringify(a.map(Math.round))})`);
        check(a[0] >= b[2] || a[2] <= b[0] || a[1] >= b[3] || a[3] <= b[1], where, `it doesn't cover the place (${JSON.stringify(b.map(Math.round))})`);
        if (what === "fader") check(box.control === "slider", where, "the fader has the focus");
        if (shots) await page.screenshot({ path: `${shots}/${label}-undo-${what}.png` });
        await page.locator(".replay-back").click({ timeout: 3000, trial: true });
      } catch (e) {
        check(false, where, `the tag shows: ${String(e).split("\n")[0]}`);
      }
      await page.evaluate(() => window.taktloft.dock.hide("mixer"));
      await page.evaluate(() => document.getElementById("score").focus());
      await page.keyboard.press("ArrowRight");
    }
    // The status bar's list of all fields (#723), there where a long message leaves them no
    // room. The compact layout has no status bar.
    if (await page.isVisible("#statusbar")) {
      await page.evaluate(() => (document.getElementById("status").textContent = "A message long enough to take its share of the status bar"));
      await page.waitForTimeout(200);
      if (await page.isVisible(".status-more")) {
        // Text only, so not checkDialog: it has to fit the window, or scroll inside.
        await page.click(".status-more", { timeout: 3000 });
        const box = await page.locator(".status-all").boundingBox();
        check(!!box && box.x >= -1 && box.y >= -1 && box.x + box.width <= width + 1 && box.y + box.height <= height + 1, `${label} status fields`, `the list is inside the window (${JSON.stringify(box)})`);
        if (shots) await page.screenshot({ path: `${shots}/${label}-status-fields.png` });
        await page.keyboard.press("Escape");
      }
      await page.evaluate(() => (document.getElementById("status").textContent = ""));
    }
    // The view dropdown and the zoom's menu (#144), and the speed button's (#746): in the toolbar, or in the compact ⋯ menu.
    for (const [what, button] of [["view dropdown", "#view-mode"], ["zoom menu", "#zoom-level"], ["practice menu", "#speed"]]) {
      await checkDialog(page, `${label} ${what}`, button === "#speed" ? "#practice-menu" : `${button}-menu`, async () => {
        if (!(await page.isVisible(button))) await page.click("#more", { timeout: 3000 });
        await page.locator(button).scrollIntoViewIfNeeded({ timeout: 3000 });
        await page.click(button, { timeout: 3000 });
      });
      if (await page.isVisible("#more-menu")) await page.click("#more", { timeout: 3000 });
    }
    // Page and style (#146): every subject, also as a narrow, low and floating panel.
    {
      await page.evaluate(() => window.taktloft.dock.show("pagestyle", true));
      await settle(page);
      for (const subject of ["page", "header", "spacing", "text", "chords", "notation"]) {
        const list = page.locator(".style-subject");
        if (await list.count()) await list.selectOption(subject);
        else await page.locator(`.style-nav [data-subject="${subject}"]`).evaluate((el) => el.click());
        await page.waitForTimeout(80);
        await checkPart(page, `${label} page and style: ${subject}`, ".page-style", stress);
        if (shots) await page.screenshot({ path: `${shots}/${label}-style-${subject}.png` });
      }
      // The menu with many presets and a long name (#787), and the row that asks for a name.
      const more = (await page.locator("#style-default").count()) ? "#style-default" : "#style-more";
      await checkDialog(page, `${label} page and style: presets`, `${more}-menu`, () => page.click(more, { timeout: 3000 }));
      await page.click(more, { timeout: 3000 });
      await page.locator(`${more}-menu [data-item="save-preset"]`).click({ timeout: 3000 });
      await page.fill("#style-preset-name", LONG_PRESET);
      await page.keyboard.press("Enter");
      await checkPart(page, `${label} page and style: replace a preset`, ".style-name", stress);
      if (shots) await page.screenshot({ path: `${shots}/${label}-style-name.png` });
      await page.click("#style-preset-cancel", { timeout: 3000 });
      await page.evaluate(() => window.taktloft.dock.hide("pagestyle"));
      await page.waitForTimeout(100);
    }
    // The settings (#745): every topic and a search, in the panel and in the start page's dialog.
    const topics = await page.evaluate(() => window.taktloft.settings.SETTING_TOPICS.map((t) => t.id));
    await page.evaluate(() => window.taktloft.dock.show("settings", true));
    await settle(page);
    for (const topic of topics) {
      await page.evaluate((id) => window.taktloft.settings.showTopic(id), topic);
      await page.waitForTimeout(80);
      await checkPart(page, `${label} settings: ${topic}`, ".settings", stress);
      if (shots) await page.screenshot({ path: `${shots}/${label}-settings-${topic}.png` });
    }
    await page.fill(".settings .style-search input", "speed");
    await page.waitForTimeout(80);
    await checkPart(page, `${label} settings: search`, ".settings", stress);
    if (shots) await page.screenshot({ path: `${shots}/${label}-settings-search.png` });
    await page.fill(".settings .style-search input", "");
    await page.evaluate(() => window.taktloft.dock.hide("settings"));
    await page.waitForTimeout(100);
    // The compact layout's ⋯ menu (#647): the rest of the toolbar, every control reachable.
    if (await page.evaluate(() => document.body.dataset.compact === "true")) {
      await checkDialog(page, `${label} compact menu`, "#more-menu", () => page.click("#more", { timeout: 3000 }));
    }
    // The title bar's update panel with a downloaded update, listing a song with unsaved
    // changes (#661): its restart and save buttons have to be reachable.
    if (await prepareUpdate(page)) {
      await page.evaluate(() => document.getElementById("score").focus());
      await page.keyboard.press("Control+Insert");
      await checkDialog(page, `${label} update panel`, "#update-popover", async () => {
        await page.click("#update-button", { timeout: 3000 });
        await page.locator('#update-popover .update-songs li[data-dirty="true"]').waitFor({ state: "visible", timeout: 5000 });
      });
      // The demo song is the server's, and the next cases use it: the edit is undone.
      await page.evaluate(() => document.getElementById("score").focus());
      await page.keyboard.press("Control+z");
      await page.waitForTimeout(300);
    }
    // The message pop-ups (#715): three messages (one long) in the score's corner must leave the
    // score where it is and fit the window with every control reachable; then over a modal
    // dialog, where they stay readable and closable.
    {
      const where = `${label} messages`;
      const scoreBox = () =>
        page.evaluate(() => {
          const r = document.getElementById("score").getBoundingClientRect();
          return [r.x, r.y, r.width, r.height].map(Math.round).join(",");
        });
      const before = await scoreBox();
      await page.evaluate(() => {
        const say = window.taktloft.app.actions.showMessage;
        say("4 bars copied", { kind: "ok", sticky: true });
        say("The system clipboard is not available. Paste works in this window only.", { kind: "warn", sticky: true });
        say("Left out because they are no longer installed: Surge XT. The song keeps their settings for when they are back.", { kind: "warn", sticky: true });
      });
      await page.waitForFunction(() => document.querySelectorAll(".message-stack .msg").length === 3, null, { timeout: 3000 }).catch(() => undefined);
      await page.waitForTimeout(150);
      const inside = () =>
        page.evaluate(() => {
          const r = document.querySelector(".message-stack")?.getBoundingClientRect();
          return !!r && r.left >= -1 && r.top >= -1 && r.right <= innerWidth + 1 && r.bottom <= innerHeight + 1;
        });
      check((await scoreBox()) === before, where, "the score doesn't move or resize");
      check(await inside(), where, "the stack is inside the window");
      await checkPart(page, where, ".message-stack", true);
      if (shots) await page.screenshot({ path: `${shots}/${label}-messages.png` });
      await page.evaluate(() => document.getElementById("score").focus());
      await page.keyboard.press("Control+Shift+E");
      await page.locator("dialog.export-window").waitFor({ state: "visible", timeout: 5000 }).catch(() => undefined);
      await page.waitForTimeout(150);
      const inDialog = await page.evaluate(() => !!document.querySelector("dialog.export-window .message-stack"));
      check(inDialog, `${where} over a dialog`, "the stack moves into the modal dialog");
      check(await inside(), `${where} over a dialog`, "the stack is inside the window");
      await checkPart(page, `${where} over a dialog`, ".message-stack", true);
      await page.keyboard.press("Escape");
      await page.locator("dialog.export-window").waitFor({ state: "hidden", timeout: 3000 }).catch(() => undefined);
      await page.waitForTimeout(150);
      check(await page.evaluate(() => document.querySelector(".message-stack")?.parentElement === document.body), where, "and back into the page when the dialog closes");
      await page.evaluate(() => document.querySelectorAll(".message-stack .msg-close").forEach((button) => button.click()));
    }
    // The start page and its settings dialog (#settings-dialog).
    await page.evaluate(() => {
      document.body.dataset.landing = "true";
    });
    for (const topic of topics) {
      await page.evaluate((id) => window.taktloft.settings.showTopic(id), topic);
      await checkDialog(page, `${label} settings dialog ${topic}`, "#settings-dialog[open]", () => page.click("#settings", { timeout: 3000 }));
    }
    await page.evaluate(() => {
      document.body.dataset.landing = "false";
    });

    check(errors.length === 0, label, `no script errors${errors.length ? `: ${errors.join("; ")}` : ""}`);
    await page.context().close();
  }
}

for (const [i, e] of KNOWN.entries()) {
  if (!only && !knownSeen.has(i)) console.log(`note: the known problem ${e.issue} (${e.where} / ${e.what}) didn't happen: remove it from KNOWN`);
}
await browser.close();
console.log(`${cases} cases: ${failed ? `${failed} check(s) failed` : "all checks passed"}${known ? `, ${known} known problems` : ""}`);
process.exit(failed || cases === 0 ? 1 : 0);
