// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 5 (#202): the tuner. A a panel with a row per string, B a window with the headstock,
// C a card in the toolbar that opens, listens to one strum and goes away when all is in tune.

window.mk.style(`
  .u-root { --ok: var(--success); --off: var(--warning); height: 100%; box-sizing: border-box; display: flex; flex-direction: column; background: var(--panel); color: var(--text); white-space: normal; overflow: auto; padding: 8px 12px; }
  .u-top { flex: none; display: flex; align-items: center; flex-wrap: wrap; gap: 6px 10px; min-height: 30px; }
  .u-in { display: flex; align-items: center; gap: 7px; min-width: 0; flex: 1 1 200px; }
  .u-in select { flex: 1; min-width: 0; }
  .u-in .m-level { width: 60px; flex: none; }
  .u-rows { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(200px, 100%), 1fr)); gap: 0 18px; margin: 6px 0; }
  .u-row { display: grid; grid-template-columns: 34px minmax(0, 1fr) 76px; align-items: center; gap: 10px; min-height: 42px; border-bottom: 1px solid var(--line); }
  .u-row b { font-size: 17px; } .u-row b small { font-size: 10px; font-weight: 500; color: var(--muted); }
  .u-track { position: relative; height: 18px; border-radius: 9px; background: linear-gradient(90deg, transparent 44%, color-mix(in srgb, var(--ok) 30%, transparent) 44% 56%, transparent 56%), var(--bg3); }
  .u-track::before { content: ""; position: absolute; left: 50%; top: -3px; bottom: -3px; width: 1px; background: var(--border-strong); }
  .u-track i { position: absolute; top: -2px; width: 8px; height: 22px; margin-left: -4px; border-radius: 4px; background: var(--off); }
  .ok .u-track i { background: var(--ok); }
  .u-say { font-variant-numeric: tabular-nums; font-weight: 600; text-align: right; white-space: nowrap; }
  .ok .u-say { color: var(--ok); }
  .u-idle { opacity: .45; } .u-idle i { display: none; }
  .u-root.low .u-top { display: none; } .u-root.low { position: relative; padding: 2px 44px 2px 10px; }
  .u-more { position: absolute; right: 8px; bottom: 12px; width: 30px; height: 28px; padding: 0; } .u-root.low .mk-hint { display: none; }
  .u-root.low .u-rows { grid-template-columns: 1fr 1fr; margin: 0; gap: 0 12px; } .u-root.low .u-row { min-height: 27px; grid-template-columns: 16px minmax(0, 1fr) 40px; gap: 5px; }
  .u-root.low .u-row small, .u-root.low .u-word { display: none; } .u-root.low .u-row b { font-size: 14px; }
  .u-cols { display: flex; justify-content: center; gap: 8px; padding: 2px 6px 4px; }
  .u-col { flex: 0 1 46px; display: grid; justify-items: center; gap: 5px; }
  .u-col .v { position: relative; width: 26px; height: var(--v, 104px); border-radius: 8px; background: linear-gradient(transparent 43%, color-mix(in srgb, var(--ok) 30%, transparent) 43% 57%, transparent 57%), var(--bg3); }
  .u-col .v i { position: absolute; left: -3px; right: -3px; height: 8px; margin-top: -4px; border-radius: 4px; background: var(--off); }
  .u-col.ok .v i { background: var(--ok); } .u-col b { font-size: 16px; } .u-col .u-say { font-size: 12px; }
  .u-card { --ok: var(--success); --off: var(--warning); padding: 8px 10px !important; box-shadow: 0 0 0 2px var(--primary-line), 0 12px 32px -8px rgb(0 0 0 / .4) !important; }
`);

/** The strings from high to low, with how far each is off in cents. */
const GUITAR = [["E", 4, -1], ["B", 3, 21], ["G", 3, 0], ["D", 3, 2], ["A", 2, -14], ["E", 2, -3]];
const BASS = [["G", 2, 1], ["D", 2, 0], ["A", 1, -2], ["E", 1, 2]];
const good = (c) => Math.abs(c) <= 3;
const cents = (c) => (c > 0 ? `+${c}` : c < 0 ? `−${-c}` : "0");
/** What to do, in a sign and a word, so it doesn't hang on the colour. */
const say = (c, word = true) => (good(c) ? `${cents(c)} ✓` : `${cents(c)} ${c < 0 ? "↑" : "↓"}${word ? `<span class="u-word"> ${c < 0 ? "up" : "down"}</span>` : ""}`);
const input = (open = false) => `<div class="u-in">${ICON.mic}${sel(["USB interface, input 1"], 0, open ? 'style="box-shadow:0 0 0 2px var(--primary)"' : "")}<span class="m-level" ${open ? 'style="background:var(--bg3)"' : ""}></span></div>`;

/** In a very low panel only the strings stay; input and pitch go behind one button. */
function lowRoom(root) {
  if (root.clientHeight >= 160) return;
  root.classList.add("low");
  root.append(el('<button class="u-more" title="Input and pitch">⋯</button>'));
}

/** The headstock with a peg per string; low strings at the left, as seen from the front. */
function headstock(w, h, only) {
  const peg = ([name, octave, c], i) => {
    const left = i >= 3;
    const y = left ? 60 + (i - 3) * 78 : 216 - i * 78;
    const on = only === undefined || only === i;
    const color = !on ? "var(--border-strong)" : good(c) ? "var(--ok)" : "var(--off)";
    const x = left ? 116 : 304;
    const px = left ? 62 : 358;
    const tx = left ? 26 : 394;
    const nut = 171 + (5 - i) * 15.6;
    return `<path d="M${x + (left ? 40 : -40)} ${y} L${nut} 300 V330" fill="none" stroke="${on ? color : "var(--border-strong)"}" stroke-width="${1 + i * 0.35}"/>
      <rect x="${left ? 84 : 316}" y="${y - 5}" width="20" height="10" fill="var(--border-strong)"/>
      <circle cx="${x + (left ? 40 : -40)}" cy="${y}" r="8" fill="var(--bg1)" stroke="var(--border-strong)" stroke-width="2"/>
      <circle cx="${px}" cy="${y}" r="25" fill="${on ? color : "var(--bg2)"}" stroke="${on ? color : "var(--border)"}"/>
      <text x="${px}" y="${y + 7}" font-size="20" font-weight="700" text-anchor="middle" fill="${on ? "var(--bg1)" : "var(--faint)"}">${name}<tspan font-size="11">${octave}</tspan></text>
      ${on ? `<text x="${tx}" y="${y - 2}" font-size="14" font-weight="700" text-anchor="${left ? "end" : "start"}" fill="var(--text)">${cents(c)}</text><text x="${tx}" y="${y + 17}" font-size="16" font-weight="700" text-anchor="${left ? "end" : "start"}" fill="${good(c) ? "var(--ok)" : "var(--text)"}">${good(c) ? "✓" : c < 0 ? "↑" : "↓"}</text>` : ""}`;
  };
  return `<svg width="${w}" height="${h}" viewBox="-20 14 460 316" font-family="Inter, sans-serif">
    <path d="M165 330 V290 L104 250 V40 Q104 22 122 24 L186 34 Q210 24 234 34 L298 24 Q316 22 316 40 V250 L255 290 V330Z" fill="var(--bg3)" stroke="var(--border)" stroke-width="1.5"/>
    <rect x="164" y="298" width="92" height="6" fill="var(--text)" rx="2"/>${GUITAR.map(peg).join("")}</svg>`;
}

/** One string, large: a needle over an arc from 50 cents too low to 50 too high. */
function dial([name, octave, c], w = 300) {
  const at = (v, r) => {
    const a = ((v / 50) * 62 * Math.PI) / 180;
    return [150 + r * Math.sin(a), 150 - r * Math.cos(a)];
  };
  const arc = (from, to, color, width) => `<path d="M${at(from, 128).join(" ")} A128 128 0 0 1 ${at(to, 128).join(" ")}" fill="none" stroke="${color}" stroke-width="${width}" stroke-linecap="round"/>`;
  const [nx, ny] = at(c, 112);
  return `<svg width="${w}" viewBox="10 4 280 160" style="max-width:100%" font-family="Inter, sans-serif">${arc(-50, 50, "var(--bg3)", 12)}${arc(-4, 4, "var(--ok)", 12)}
    <path d="M150 152 L${nx} ${ny}" stroke="var(--off)" stroke-width="5" stroke-linecap="round"/><circle cx="150" cy="152" r="7" fill="var(--off)"/>
    <text x="40" y="150" font-size="13" fill="var(--muted)" text-anchor="middle">too low</text><text x="258" y="150" font-size="13" fill="var(--muted)" text-anchor="middle">too high</text>
    <text x="203" y="112" font-size="40" font-weight="700" fill="var(--text)" text-anchor="middle">${name}<tspan font-size="18">${octave}</tspan></text></svg>`;
}

const VARIANTS = {
  async a(state) {
    const wide = innerWidth >= 1000;
    const idle = state === "input";
    const root = await borrow("mixer", "Tuner", `<div class="u-root"><div class="u-top"><b>Guitar 1</b><span style="color:var(--muted)">Standard tuning</span>${input(idle)}</div>
      <div class="u-rows">${GUITAR.map(([n, o, c]) => `<div class="u-row ${good(c) ? "ok" : ""} ${idle ? "u-idle" : ""}"><b>${n}<small>${o}</small></b><span class="u-track"><i style="left:${50 + c}%"></i></span><span class="u-say">${idle ? "" : say(c)}</span></div>`).join("")}</div>
      ${idle ? '<p class="mk-hint">Nothing heard yet. Play a string: the bar beside the input must move. If it doesn\'t, choose another input or check the cable.</p>' : '<p class="mk-hint">Strum all strings at once, or play one. A = 440 Hz <button class="mk-chip" style="margin-left:4px">change</button></p>'}</div>`,
    wide ? { edge: "right", height: 340 } : { height: 240 });
    lowRoom(root);
    if (idle) {
      const s = $("select", root);
      const r = s.getBoundingClientRect();
      window.mk.pop(r, `<div class="n-list">${["No input", "System default (Microphone)", "USB interface, input 1", "USB interface, input 2"].map((t, i) => `<button style="display:block;width:100%;text-align:left;background:${i === 2 ? "var(--pressed)" : "none"};height:30px;padding:0 10px">${t}</button>`).join("")}</div>`, { align: "left", width: r.width / zoomOf() });
    }
  },

  async b(state) {
    const only = state === "one" ? 4 : undefined;
    const root = await borrow("settings", "Tuner", `<div class="u-root"><div class="u-top"><b>Guitar 1</b><span style="color:var(--muted)">Standard tuning</span>${input()}</div><div class="u-pic" style="flex:1;min-height:0;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:8px"></div></div>`);
    lowRoom(root);
    const pic = $(".u-pic", root);
    const h = pic.clientHeight;
    const w = pic.clientWidth;
    const line = `<div style="font-size:16px;font-weight:600;text-align:center">A is 14 cents too low: tighten it a little</div>`;
    if (root.classList.contains("low")) {
      pic.style.flexDirection = "row";
      pic.innerHTML = `${dial(GUITAR[4], 130)}<div style="display:grid;gap:4px"><b style="font-size:15px">A, tighten ↑</b><span style="display:flex;gap:7px;font-weight:600">${[...GUITAR].reverse().map(([n, , c]) => `<span style="color:var(${good(c) ? "--ok" : "--text"})">${n}${good(c) ? "✓" : c < 0 ? "↑" : "↓"}</span>`).join("")}</span></div>`;
    } else if (state === "one") {
      pic.innerHTML = `${headstock(Math.min(w, 420), Math.max(150, h - 250), only)}${dial(GUITAR[4], 290)}${line}`;
    } else if (h < 260) pic.innerHTML = headstock(w, h - 4);
    else pic.innerHTML = `${headstock(Math.min(w, 500), h - 60)}${line}`;
  },

  async c(state) {
    const bass = state === "bass";
    await window.taktloft.editorApi.goTo(bass ? 2 : 0, 0);
    await wait(500);
    scrollHome();
    const list = [...(bass ? BASS : GUITAR)].reverse();
    let button = $("#more");
    if (!compact()) {
      button = el(`<button class="p-btn" style="display:inline-flex;align-items:center;gap:6px;background:var(--pressed);color:var(--primary-text)">${ICON.mic} Tune</button>`);
      $(".practice-group").append(button);
    }
    const low = room().h < 330;
    const p = window.mk.pop(button, `<div style="display:flex;align-items:center;gap:8px;padding:0 2px 6px"><b>${bass ? "Bass" : "Guitar 1"}</b><span class="mk-hint">${bass ? "In tune" : "Strum all strings once"}</span><span class="mk-spacer"></span><button style="width:28px;min-width:28px;height:26px;padding:0;background:none" title="Input and pitch">⋯</button></div>
      <div class="u-cols" style="--v:${low ? 70 : 104}px">${list.map(([n, , c]) => `<div class="u-col ${good(c) ? "ok" : ""}"><span class="u-say">${say(c, false)}</span><span class="v"><i style="top:${50 - c}%"></i></span><b>${n}</b></div>`).join("")}</div>
      <div style="text-align:center;padding:4px 0 2px;font-weight:600;${bass ? "color:var(--ok)" : ""}">${bass ? "✓ All in tune. This closes by itself." : "Tighten A, loosen B"}</div>`, { width: bass ? 270 : 344, align: compact() ? "right" : "left" });
    p.classList.add("u-card");
  },
};

window.mkShow = async (variant, state) => {
  scrollHome();
  await VARIANTS[variant](state);
};
