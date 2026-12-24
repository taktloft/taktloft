// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 3 (#198, #199, #201): speed, speed trainer, count-in, visual metronome, countdown.
// A one button in the toolbar, B a panel of its own, C on the loop in the score.

window.mk.style(`
  .p-pop { padding: 8px 12px 10px; }
  .p-speed { display: flex; align-items: center; gap: 8px; }
  .p-speed b, .p-speed > span { white-space: nowrap; }
  .p-speed b { font-size: 24px; font-variant-numeric: tabular-nums; line-height: 1.1; }
  .p-step { width: 34px; min-width: 34px; height: 30px; padding: 0; border: 1px solid var(--border); border-radius: 7px; background: var(--bg2); font-size: 16px; }
  .p-wide { width: 100%; margin: 8px 0 2px; accent-color: var(--primary); }
  .p-scale { display: flex; justify-content: space-between; color: var(--faint); font-size: 11px; }
  .p-line { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; min-height: 32px; }
  .p-line input[type="text"], .p-n { box-sizing: border-box; width: 42px; height: 28px; padding: 0; border: 1px solid var(--border); border-radius: 6px; background: var(--bg2); color: var(--text); font: inherit; text-align: center; }
  .p-head { display: flex; align-items: center; justify-content: space-between; margin: 10px 0 2px; padding-top: 8px; border-top: 1px solid var(--line); font-weight: 600; }
  .p-btn { display: inline-flex; align-items: center; gap: 7px; height: 30px; padding: 0 10px; border-radius: 7px; background: var(--bg2); font-weight: 600; white-space: nowrap; }
  .p-btn.on { background: var(--primary-soft); color: var(--primary-text); box-shadow: inset 0 0 0 1px var(--primary-line); }
  .p-dots { display: inline-flex; align-items: center; gap: 5px; }
  .p-dots i { width: 9px; height: 9px; border-radius: 50%; background: var(--border); }
  .p-dots i.on { background: var(--primary); box-shadow: 0 0 0 4px var(--primary-soft); }
  .p-dots.big { gap: 12px; } .p-dots.big i { width: 26px; height: 26px; } .p-dots.big i.on { box-shadow: 0 0 0 7px var(--primary-soft); }
  .p-count { position: absolute; left: 50%; top: 45%; transform: translate(-50%, -50%); width: 190px; height: 190px; border-radius: 50%; display: grid; place-content: center; justify-items: center; background: color-mix(in srgb, var(--bg1) 92%, transparent); border: 1px solid var(--line); box-shadow: 0 12px 40px -8px rgb(0 0 0 / .4); zoom: var(--ui-zoom, 1); color: var(--primary-text); }
  .p-count b { font-size: 104px; line-height: 1; font-variant-numeric: tabular-nums; } .p-count span { font-size: 12px; color: var(--muted); }
  .p-panel { height: 100%; box-sizing: border-box; overflow: auto; display: grid; grid-template-columns: repeat(auto-fit, minmax(min(275px, 100%), 1fr)); gap: 4px 26px; align-content: start; padding: 10px 16px; background: var(--panel); white-space: normal; }
  .p-panel .p-n { width: 36px; }
  .p-panel .p-line { gap: 5px; }
  .p-panel h3 { margin: 4px 0 6px; font-size: 11px; font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--muted); display: flex; justify-content: space-between; align-items: center; }
  .p-card { position: fixed; z-index: 20; right: 16px; bottom: 82px; width: 300px; padding: 12px 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--bg1); box-shadow: 0 8px 24px -6px rgb(0 0 0 / .4); color: var(--text); font-size: 13px; }
  .p-loop { position: absolute; border: solid var(--primary); border-width: 0 2px; background: color-mix(in srgb, var(--primary) 9%, transparent); }
  .p-strip { position: absolute; z-index: 2; display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; box-sizing: border-box; padding: 6px 10px; border: 1px solid var(--primary-line); border-radius: 10px; background: var(--bg1); box-shadow: 0 6px 18px -6px rgb(0 0 0 / .35); color: var(--text); font-size: 13px; zoom: var(--ui-zoom, 1); pointer-events: auto; }
  .p-val { padding: 2px 7px; border-radius: 6px; background: var(--primary-soft); color: var(--primary-text); font-weight: 600; font-variant-numeric: tabular-nums; border-bottom: 1px dashed var(--primary); }
  #practice-group .p-btn { margin-left: 2px; }
`);

const minus = (big) => `<button class="p-step">−</button>${big}<button class="p-step">+</button>`;
const nr = (v) => `<input class="p-n" type="text" value="${v}">`;
const dots = (on, cls = "") => `<span class="p-dots ${cls}">${[0, 1, 2, 3].map((i) => `<i class="${i === on ? "on" : ""}"></i>`).join("")}</span>`;
const chips = (list, on) => list.map((t) => `<button class="mk-chip ${t === on ? "mk-on" : ""}" ${t === on ? 'style="border-color:var(--primary-line);background:var(--primary-soft)"' : ""}>${t}</button>`).join("");
/** The trainer as stairs: 60 to 100 % in steps of 5, the ones done, and the one playing. */
const stairs = (at, w = 300, h = 74) => {
  const n = 9;
  const b = w / n;
  const bars = Array.from({ length: n }, (_, i) => {
    const t = h * 0.12 + ((h * 0.88 - 16) * i) / (n - 1);
    return `<rect x="${i * b + 1.5}" y="${h - 14 - t}" width="${b - 3}" height="${t}" rx="3" fill="${i === at ? "var(--primary)" : i < at ? "var(--primary-line)" : "var(--bg3)"}"/>
      <text x="${(i + 0.5) * b}" y="${h - 2}" font-size="10" text-anchor="middle" fill="var(${i === at ? "--primary-text" : "--muted"})" font-weight="${i === at ? 700 : 400}">${60 + i * 5}</text>`;
  }).join("");
  return `<svg viewBox="0 0 ${w} ${h}" width="100%" style="max-width:${w}px;display:block;margin:4px 0">${bars}</svg>`;
};
const speed = (value, bpm) => `<div class="p-speed">${minus(`<b>${value} %</b>`)}<span style="flex:1;color:var(--muted)">${bpm} BPM</span>${seg(["%", "BPM"], 0)}</div>
  <input class="p-wide" type="range" min="10" max="300" value="${value}"><div class="p-scale"><span>10 %</span><span>300 %</span></div>`;
const trainer = '<div class="p-line">From ' + nr(60) + " to " + nr(100) + ' %</div><div class="p-line">' + nr(5) + " % faster every " + nr(2) + " times</div>";
const countIn = `<div class="p-line">${seg(["Off", "1", "2", "3", "4"], 2)} bars</div><label class="p-line"><input type="checkbox"> Silent (only shown)</label>`;
const shows = `<div class="m-row"><span>Click, volume</span>${range(70, "0 dB")}</div><div class="m-row"><span>Beat lights</span>${sw()}</div><div class="m-row"><span>Countdown in large numbers</span>${sw()}</div>`;

async function focus() {
  document.dispatchEvent(new KeyboardEvent("keydown", { key: "F7", code: "F7", bubbles: true }));
  await wait(700);
}
/** Bars 2 to 4 as the loop, from the top to the end of the score. */
function loop(o) {
  $("#loop").setAttribute("aria-pressed", "true");
  $("#loop").classList.add("on");
  if (compact() && $(".p-panel")) return [0, 0];
  const s = score();
  const [a, b] = [s.bar(1) - s.r.x, Math.min(s.bar(4) - s.r.x, s.r.width + 4)];
  o.append(el(`<div class="p-loop" style="left:${a}px;width:${b - a}px;top:0;bottom:0"></div>`));
  return [a, b];
}
const playhead = (o, x) => o.append(el(`<div style="position:absolute;left:${x}px;top:0;bottom:0;width:2px;background:var(--playhead)"></div>`));
const playing = () => ($("#play").innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/></svg>');
const countdown = (o, n) => o.append(el(`<div class="p-count" ${room().h < 330 ? 'style="scale:.6"' : ""}><b>${n}</b><span>bar 2 of 2</span></div>`));

const VARIANTS = {
  async a(state) {
    if (state === "focus") await focus();
    const group = $(".practice-group");
    for (const c of [$("#metronome-volume"), $("#count-in").closest("label"), $("#speed")]) c.style.display = "none";
    const live = state !== "open";
    const button = el(`<button class="p-btn on">${live ? "70 %" : "60 %"} ${live ? '<small style="font-weight:500">step 3 of 9</small>' : ""} ${window.mk.ICONS.down}</button>`);
    group.append(button);
    $("#loop").classList.add("on");
    $("#loop").setAttribute("aria-pressed", "true");
    if (!live) loop(overlay());
    if (live) {
      playing();
      button.after(el(`<span style="padding:0 10px">${dots(state === "focus" ? 2 : 1)}</span>`));
      const o = overlay();
      const [x] = loop(o);
      if (state === "playing") countdown(o, 2);
      else playhead(o, x + 130);
      return;
    }
    const at = compact() ? $("#more") : button;
    const html = `<div class="p-pop">${speed(60, 67)}
      <div class="p-head"><span>Speed trainer</span>${sw()}</div>${trainer}${stairs(-1)}<p class="mk-hint">With the loop, bars 2–4: 18 times, about 2½ minutes.</p>
      <div class="p-head"><span>Count-in</span></div>${countIn}
      <div class="p-head"><span>Metronome</span></div>${shows}</div>`;
    window.mk.pop(at, html, { width: 350, align: compact() ? "right" : "left" });
  },

  async b(state) {
    const live = state !== "open";
    const at = live ? 2 : -1;
    $("#count-in").closest("label").style.display = "none";
    $("#speed").innerHTML = `<option>${live ? 70 : 60} %</option>`;
    const speedNow = live ? speed(70, 78) : speed(60, 67);
    if (state === "focus") {
      await focus();
      document.body.append(el(`<div class="p-card"><div class="p-speed">${minus("<b>70 %</b>")}<span style="flex:1;color:var(--muted)">78 BPM</span><button class="p-step" title="Close">×</button></div>
        <div style="display:flex;justify-content:center;padding:14px 0 10px">${dots(2, "big")}</div>${stairs(at, 270)}<p class="mk-hint">Second time of 2, then 75 %.</p></div>`));
      if (room().h < 500) $(".p-card").style.display = "none";
    } else {
      if (!compact() && innerWidth >= 1000) window.taktloft.dock.hide("overview");
      await borrow("mixer", "Practice", `<div class="p-panel">
        <div><h3>Speed</h3>${speedNow}<div class="p-line" style="margin-top:6px">${chips(["50 %", "75 %", "90 %", "100 %"])}</div></div>
        <div><h3>Speed trainer ${sw()}</h3><div class="p-line">${nr(60)} to ${nr(100)} %, +${nr(5)} every ${nr(2)}×</div>${stairs(at)}<p class="mk-hint">${live ? "Second time of 2, then 75 %." : "With the loop, bars 2–4: 18 times, about 2½ minutes."}</p></div>
        <div><h3>Count-in</h3>${countIn}</div>
        <div><h3>Metronome</h3>${live ? `<div style="padding:12px 8px 16px">${dots(1, "big")}</div>` : ""}${shows}</div></div>`, { height: 268 });
    }
    if (live) playing();
    const o = overlay();
    const [x] = loop(o);
    if (live) playhead(o, x + (state === "focus" ? 130 : 60));
  },

  async c(state) {
    if (state === "focus") await focus();
    const live = state !== "open";
    for (const c of [$("#count-in").closest("label"), $("#speed")]) c.style.display = "none";
    if (live) playing();
    const o = overlay();
    const [a, b] = loop(o);
    const z = zoomOf();
    const narrow = b - a < 420 * z;
    const width = Math.min(Math.max((b - a) / z - 8, 300), score().r.width / z - 12);
    const v = (t) => `<span class="p-val">${t}</span>`;
    const strip = el(`<div class="p-strip" style="width:${width}px">${live
      ? `<b>70 %</b><span style="color:var(--muted)">78 BPM</span>${dots(2)}<span style="flex:1"></span><span style="color:var(--muted)">step 3 of 9, 2nd time</span>`
      : width < 420 ? `${v("60 %")} to ${v("100 %")}, ${v("+5")} every ${v("2×")}`
      : `Bars 2–4 from ${v("60 %")} to ${v("100 %")}, ${v("+5")} every ${v("2×")}<span style="flex:1"></span>count-in ${v("1 bar")}`}
      <div style="flex:1 0 100%;${room().h < 330 ? "display:none" : ""}">${stairs(live ? 2 : -1, width - 22, 46)}</div></div>`);
    o.append(strip);
    strip.style.left = `${Math.max(6, Math.min(a + 4, score().r.width - width * z - 6)) / z}px`;
    strip.style.top = "6px";
    if (!live) {
      for (const x of [a, b]) o.append(el(`<div style="position:absolute;left:${x - 5}px;top:${innerWidth < 1000 ? "70%" : "300px"};width:12px;height:34px;border-radius:6px;background:var(--primary);border:2px solid var(--bg1);box-sizing:border-box"></div>`));
      if (!narrow || innerWidth >= 1000) {
        const r = strip.getBoundingClientRect();
        window.mk.pop({ left: r.x + 250, right: r.x + 250, top: r.y, bottom: r.y + 26 }, `<div class="mk-cap">Speed at the end</div><div style="padding:2px 10px 8px">${speed(100, 112)}</div>`, { width: 350, align: "left" });
      }
    } else if (state === "playing") {
      // The count-in stands in the bar before the loop.
      const beats = [1, 2, 3, 4].map((n) => `<span style="${n === 3 ? "transform:scale(1.5)" : n === 4 ? "opacity:.3" : ""}">${n}</span>`);
      o.append(el(`<div class="p-strip" style="left:${(a * 0.2) / z}px;top:${150 / z}px;gap:20px;font-size:26px;font-weight:700;color:var(--primary-text);padding:4px 18px">${beats.join("")}</div>`));
    } else playhead(o, a + 130);
  },
};

window.mkShow = async (variant, state) => {
  await fontReady();
  scrollHome();
  await wait(200);
  await VARIANTS[variant](state);
};
