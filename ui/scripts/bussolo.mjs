// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { launchBrowser, poll } from "./browser.mjs";
import assert from "node:assert/strict";
const browser = await launchBrowser({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
try {
  const height = 2100;
  const pg = await browser.newPage({ colorScheme: "light", viewport: { width: 1840, height }, deviceScaleFactor: 1 });
  const errors = [];
  pg.setDefaultTimeout(5000);
  pg.on("pageerror", (e) => {
    console.log("PAGEERROR", e.message);
    errors.push(e.message);
  });
  const loc = (v) => pg.locator(v);
  const wait = (n) => pg.waitForTimeout(n);
  await pg.addInitScript(() => localStorage.setItem("language", "de"));
  await pg.goto(process.argv[2] ?? "http://127.0.0.1:8317/");
  await pg.waitForFunction(() => window.taktloft?.ready && window.taktloft.view.allColumnsAt > 0, null, {
    timeout: 25000,
  });
  await pg.evaluate(() => window.taktloft.dock.show("mixer"));
  // Until the height holds and the strips have followed it: a resized window lays the dock out
  // again a moment later.
  const layout = () =>
    pg.evaluate(() => {
      const { group } = window.taktloft.dock.api.getPanel("mixer");
      const console = document.querySelector(".console.mixer");
      return { height: group.height, view: console?.dataset.view, inside: console?.clientHeight, rows: console?.style.getPropertyValue("--rack-rows") };
    });
  let held = 0;
  const ready = await poll(async () => {
    const now = await layout();
    if (now.height < 990) await pg.evaluate(() => window.taktloft.dock.api.getPanel("mixer").group.api.setSize({ height: 1000 }));
    held = now.height >= 990 && now.view === "full" ? held + 1 : 0;
    return held >= 3 ? true : null;
  });
  assert.ok(ready, `a mixer 1000 px high shows full strips: ${JSON.stringify(await layout())}`);

  const strip = (i) => loc(".track-strip").nth(i);
  // Full strips show every part of a channel; compact ones only the fader's (#695).
  const full = loc(".mixer-head .view-toggle");
  const sections = [".input-stage", ".insert-rack", ".send-rack", ".route-output"];
  async function visible(shown) {
    for (const cls of sections)
      assert.equal(await loc(".channel-strip " + cls).count(), shown ? await loc(".channel-strip").count() : 0, cls);
    const rects = await loc(".fader-row").evaluateAll((nodes) => nodes.map((el) => el.getBoundingClientRect().top));
    assert.ok(Math.max(...rects) - Math.min(...rects) < 1, JSON.stringify(rects));
  }
  const fader = () =>
    strip(0)
      .locator(".fader-row")
      .evaluate((e) => e.clientHeight);
  const tall = await fader();
  await visible(true);
  await full.click();
  await loc(".channel-strip .insert-rack").first().waitFor({ state: "detached" });
  await visible(false);
  assert.ok((await fader()) > tall + 100);
  await pg.reload();
  await pg.waitForFunction(() => window.taktloft?.ready);
  await pg.evaluate(() => window.taktloft.dock.show("mixer"));
  await wait(450);
  await visible(false);
  await full.click();
  await loc(".channel-strip .insert-rack").first().waitFor();
  await visible(true);
  await strip(0).locator(".rack-more").click();
  await wait(100);
  assert.deepEqual(await loc(".insert-popover button").allTextContents(), ["Kette laden", "Kette speichern"]);
  await pg.keyboard.press("Escape");
  console.log("Full and compact strips, size, persistence OK");
  const drums = loc(".drum-bus");
  const drumS = drums.locator(".solo");
  const ch = (id) => loc('.channel-strip[data-track="' + id + '"] .solo');
  const header = (id) => loc('.track-header[data-track="' + id + '"] .solo');
  const child = loc(".drum-lane");
  const kick = loc('.drum-lane[aria-label="Bassdrum"] .solo');
  const snare = loc('.drum-lane[aria-label="Snare"] .solo');
  async function state(button, expected) {
    await button.waitFor({ state: "attached" });
    await pg.waitForFunction(
      ([e, v]) => e?.getAttribute("aria-pressed") === String(!!v) && e?.getAttribute("data-solo") === v,
      [await button.elementHandle(), expected],
      { timeout: 3000 },
    );
  }
  await drums.locator(".strip-fold").click();
  await child.first().waitFor();
  const count = await child.count();
  assert.ok(count > 3);
  await kick.click();
  await state(kick, "direct");
  await state(drumS, "source");
  await state(header(3), "source");
  await state(snare, null);
  await snare.click();
  await state(snare, "direct");
  await kick.click();
  await state(kick, null);
  await state(drumS, "source");
  await drumS.click();
  await state(drumS, "direct");
  await state(kick, "bus");
  assert.equal(await loc('.drum-lane .solo[aria-pressed="true"]').count(), count);
  await header(3).click();
  await state(snare, "direct");
  await state(drumS, "source");
  await state(kick, null);
  await snare.click();
  await state(drumS, null);
  await state(header(3), null);
  await drums.locator(".strip-fold").click();
  await wait(250);
  await drumS.click();
  await state(drumS, "direct");
  await drums.locator(".strip-fold").click();
  await state(kick, "bus");
  await drumS.click();
  await state(kick, null);
  console.log("Drums, master/child solo, folding and preserved additive solos passed");
  const bus = 1000000,
    parent = bus + 1,
    fx = bus + 2;
  await pg.evaluate(
    async ([bus, parent, fx]) => {
      const a = window.taktloft.app;
      await a.inserts.editRouting((r) => {
        for (const id of [bus, parent, fx])
          r.buses.push({ id, name: "Bus " + id, db: 0, pan: 0, mute: false, fx: id === fx });
        for (const [from, to] of [
          [0, bus],
          [1, bus],
          [bus, parent],
          [2, parent],
          [0, fx],
        ])
          r.sends.push({ from, to, key: null, db: 0, group: to !== fx });
      });
    },
    [bus, parent, fx],
  );
  await ch(0).click();
  await state(ch(bus), "source");
  await state(ch(parent), "source");
  await state(ch(fx), null);
  await state(ch(1), null);
  await state(ch(2), null);
  await ch(bus).click();
  await state(ch(1), "bus");
  await state(header(1), "bus");
  await state(ch(2), null);
  await ch(parent).click();
  await state(ch(2), "bus");
  await ch(bus).click();
  await state(ch(1), "bus");
  await state(ch(0), "direct");
  await ch(parent).click();
  await state(ch(2), null);
  await state(ch(1), null);
  await state(ch(bus), "source");
  await ch(0).click();
  await state(ch(parent), null);
  assert.equal(await loc('.channel-strip .solo[aria-pressed="true"]').count(), 0);
  console.log("Nested buses, unrelated tracks, FX sends and solo release passed");
  // Alt replaces all explicit solos, including hidden returns and parents.
  const exclusive = async (button, target) => {
    await button.click({ modifiers: ["Alt"] });
    await pg.waitForFunction(
      async (target) => {
        const app = window.taktloft.app;
        const mixer = await app.transport.mixer();
        const routing = JSON.parse((await app.transport.inserts()).routing);
        const direct = [
          ...mixer.tracks.flatMap((t, i) => (t.solo ? [i] : [])),
          ...routing.buses.filter((b) => b.solo).map((b) => b.id),
        ];
        return (
          direct.length === 1 &&
          direct[0] === target &&
          document.querySelectorAll('.channel-strip .solo[data-solo="direct"]').length === 1
        );
      },
      target,
      { timeout: 4000 },
    );
    await state(button, "direct");
  };
  const kickId = Number(await kick.evaluate((e) => e.closest(".channel-strip").dataset.track));
  await kick.click();
  await state(kick, "direct");
  await snare.click();
  await state(snare, "direct");
  await ch(1).click();
  await ch(fx).click();
  await state(ch(fx), "direct");
  await exclusive(kick, kickId);
  await state(drumS, "source");
  await state(snare, null);
  await state(ch(1), null);
  await state(ch(fx), null);
  await drums.locator(".strip-fold").click();
  await exclusive(header(0), 0);
  await state(drumS, null);
  await state(ch(bus), "source");
  await state(ch(1), null);
  await ch(2).click();
  await state(ch(2), "direct");
  await exclusive(ch(bus), bus);
  await state(ch(0), "bus");
  await state(ch(1), "bus");
  await state(ch(2), null);
  await exclusive(ch(1), 1);
  await state(ch(0), null);
  await state(ch(bus), "source");
  await exclusive(ch(1), 1);
  await ch(1).click();
  await state(ch(parent), null);
  console.log("Exclusive solo, repeated Alt, header, hidden channels and buses passed");
  assert.deepEqual(errors, []);
  await pg.close();
} finally {
  await browser.close();
}
