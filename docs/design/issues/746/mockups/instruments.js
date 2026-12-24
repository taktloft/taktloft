// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 4 (#192): the instrument views. A one wide panel under the score that shows the track's
// instrument, B a narrow upright one beside the score, C a small one at the cursor.

window.mk.style(`
  .i-root { height: 100%; box-sizing: border-box; display: flex; flex-direction: column; background: var(--panel); color: var(--text); white-space: normal; overflow: hidden; }
  .i-bar { flex: none; display: flex; align-items: center; gap: 8px; padding: 6px 12px; flex-wrap: wrap; }
  .i-bar b { white-space: nowrap; }
  .i-bar label { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; }
  .i-main { flex: 1; min-height: 0; padding: 0 12px 10px; display: flex; justify-content: center; }
  .i-main svg, .i-lens svg { display: block; }
  .i-svg text { font-family: Inter, sans-serif; }
  .i-chips { display: flex; gap: 5px; flex-wrap: wrap; }
  .i-lens { padding: 8px; box-shadow: 0 0 0 2px var(--primary), 0 12px 32px -8px rgb(0 0 0 / .4) !important; }
  .i-root.low { flex-direction: row-reverse; align-items: center; }
  .i-root.low .i-bar { padding: 0 8px 0 0; }
  .i-root.low .i-main { width: 0; height: 100%; padding: 0 0 0 8px; box-sizing: border-box; }
`);

const NAMES = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
const nameOf = (midi) => NAMES[midi % 12];
const SIX = [64, 59, 55, 50, 45, 40];
const EIGHT = [...SIX, 35, 30];

/** A note on an instrument: filled is what the cursor's beat has, dashed is where the mouse is. */
const spot = (x, y, r, text, kind = "on") => kind === "on"
  ? `<circle cx="${x}" cy="${y}" r="${r}" fill="var(--primary)"/><text x="${x}" y="${y + r * 0.36}" font-size="${r}" font-weight="700" text-anchor="middle" fill="var(--on-primary)">${text}</text>`
  : `<circle cx="${x}" cy="${y}" r="${r}" fill="var(--bg1)" stroke="var(--primary)" stroke-width="1.6" stroke-dasharray="3 2.5"/><text x="${x}" y="${y + r * 0.36}" font-size="${r}" font-weight="700" text-anchor="middle" fill="var(--primary-text)">${text}</text>`;

/** The neck. `on` and `hover` are [string from the top, fret]. Upright: the nut on top, the low
 *  string at the left. Left-handed: the nut on the right (upright: the low string at the right). */
function neck({ w, h, tuning = SIX, from = 0, to = 15, on = [], hover = [], left = false, upright = false, names = true }) {
  const n = tuning.length;
  // Drawn lying down; upright swaps the axes.
  const [L, T] = upright ? [h, w] : [w, h];
  const open = 38;
  const pad = upright ? 14 : 12;
  const foot = upright ? 24 : 18;
  const count = to - from;
  // Frets get closer up the neck, a little less than on a real one.
  const place = (f) => 1 - 0.975 ** (f - from);
  const x = (f) => open + ((L - open - 6) * place(f)) / place(to);
  const mid = (f) => (f <= from ? open / 2 : (x(f - 1) + x(f)) / 2);
  const gap = (T - pad - foot) / (n - 1);
  const y = (s) => pad + s * gap;
  const r = Math.min(11, gap * 0.47);
  const put = (a, b) => {
    if (upright) return [left ? foot + (b - pad) : T - foot - (b - pad) + (foot - pad) - 4, a];
    return [left ? L - a : a, b];
  };
  const seg2 = (a1, b1, a2, b2, color, width) => {
    const [x1, y1] = put(a1, b1);
    const [x2, y2] = put(a2, b2);
    return `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${color}" stroke-width="${width}"/>`;
  };
  let out = "";
  const [bx1, by1] = put(open, pad - 5);
  const [bx2, by2] = put(L - 6, T - foot + 5);
  out += `<rect x="${Math.min(bx1, bx2)}" y="${Math.min(by1, by2)}" width="${Math.abs(bx2 - bx1)}" height="${Math.abs(by2 - by1)}" fill="var(--bg3)" rx="3"/>`;
  for (let f = from + 1; f <= to; f++) {
    if ([3, 5, 7, 9, 15, 17, 19, 21].includes(f)) {
      const [cx, cy] = put(mid(f), (pad + T - foot) / 2);
      out += `<circle cx="${cx}" cy="${cy}" r="${Math.min(6, gap / 3)}" fill="var(--bg1)"/>`;
    }
    if (f === 12) for (const d of [-1, 1]) {
      const [cx, cy] = put(mid(f), (pad + T - foot) / 2 + d * gap);
      out += `<circle cx="${cx}" cy="${cy}" r="${Math.min(6, gap / 3)}" fill="var(--bg1)"/>`;
    }
  }
  for (let f = from; f <= to; f++) out += seg2(x(f), pad - 5, x(f), T - foot + 5, f === 0 ? "var(--text)" : "var(--border-strong)", f === 0 ? 4 : 1.2);
  tuning.forEach((_, s) => (out += seg2(open, y(s), L - 6, y(s), "var(--muted)", 0.8 + s * 0.32)));
  const every = count > 12 && L < 700;
  for (let f = from + 1; f <= to; f++) {
    if (every && ![3, 5, 7, 9, 12, 15].includes(f)) continue;
    const [tx, ty] = put(mid(f), T - 3);
    out += upright
      ? `<text x="${left ? 8 : 8}" y="${ty + 4}" font-size="10.5" text-anchor="middle" fill="var(--faint)">${f}</text>`
      : `<text x="${tx}" y="${ty}" font-size="10.5" text-anchor="middle" fill="var(--faint)">${f}</text>`;
  }
  const label = (s, f) => (names ? nameOf(tuning[s] + f) : f);
  const taken = new Set([...on, ...hover].filter(([, f]) => f <= from).map(([s]) => s));
  tuning.forEach((m, s) => {
    if (taken.has(s)) return;
    const [tx, ty] = put(open / 2, y(s));
    out += `<text x="${tx}" y="${ty + 4}" font-size="${Math.min(11, gap * 0.9)}" text-anchor="middle" fill="var(--muted)">${nameOf(m)}</text>`;
  });
  for (const [list, kind] of [[on, "on"], [hover, "hover"]]) for (const [s, f] of list) out += spot(...put(mid(f), y(s)), r, label(s, f), kind);
  return `<svg class="i-svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${out}</svg>`;
}

function keys({ w, h, low = 36, high = 84, on = [], hover = [] }) {
  const black = (m) => [1, 3, 6, 8, 10].includes(m % 12);
  const whites = [];
  for (let m = low; m <= high; m++) if (!black(m)) whites.push(m);
  const k = w / whites.length;
  const at = (m) => (black(m) ? (whites.indexOf(m - 1) + 1) * k : (whites.indexOf(m) + 0.5) * k);
  let out = "";
  const paint = (m, plain) => (on.includes(m) ? "var(--primary)" : plain);
  for (const m of whites) {
    out += `<rect x="${at(m) - k / 2 + 0.5}" y="1" width="${k - 1}" height="${h - 2}" rx="3" fill="${paint(m, "#fff")}" stroke="#8d8785" stroke-width=".8"/>`;
    if (on.includes(m) || m % 12 === 0) out += `<text x="${at(m)}" y="${h - 9}" font-size="${Math.min(12, k * 0.5)}" font-weight="600" text-anchor="middle" fill="${on.includes(m) ? "var(--on-primary)" : "#7d7573"}">${nameOf(m)}${m % 12 === 0 ? m / 12 - 1 : ""}</text>`;
  }
  for (let m = low; m <= high; m++) if (black(m)) out += `<rect x="${at(m) - k * 0.31}" y="1" width="${k * 0.62}" height="${h * 0.61}" rx="2" fill="${paint(m, "#2a2524")}"/>`;
  for (const m of hover) out += spot(at(m), h * (black(m) ? 0.48 : 0.78), Math.min(11, k * 0.42), nameOf(m), "hover");
  return `<svg class="i-svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${out}</svg>`;
}

/** The drum kit from the drummer's seat, in a box of 520 × 200. */
function kit({ w, h, on = ["Hi-hat", "Kick"], hover = "Snare" }) {
  const parts = [
    ["Crash", 120, 42, 40, 1], ["Hi-hat", 52, 104, 34, 1], ["Tom 1", 214, 52, 32], ["Tom 2", 292, 52, 32], ["Snare", 136, 138, 38], ["Kick", 250, 146, 48], ["Floor tom", 366, 138, 42],
    ["Ride", 404, 46, 42, 1], ["Crash 2", 480, 108, 34, 1],
  ];
  const draw = ([name, x, y, r, metal]) => {
    const lit = on.includes(name);
    const over = name === hover;
    const ink = lit ? "var(--on-primary)" : over ? "var(--primary-text)" : "var(--text)";
    const words = name.split(" ").length > 1 && r < 36 ? name.split(" ") : [name];
    return `<circle cx="${x}" cy="${y}" r="${r}" fill="${lit ? "var(--primary)" : metal ? "var(--bg3)" : "var(--bg2)"}" stroke="${over ? "var(--primary)" : "var(--border-strong)"}" stroke-width="${over ? 2.4 : metal ? 1 : 3}" ${over ? 'stroke-dasharray="4 3"' : ""}/>
      ${metal && !lit ? `<circle cx="${x}" cy="${y}" r="${r * 0.62}" fill="none" stroke="var(--border)"/>` : ""}
      ${words.map((t, i) => `<text x="${x}" y="${y + 4 + (i - (words.length - 1) / 2) * 13}" font-size="12" font-weight="600" text-anchor="middle" fill="${ink}">${t}</text>`).join("")}`;
  };
  return `<svg class="i-svg" width="${w}" height="${h}" viewBox="0 0 520 200">${parts.map(draw).join("")}</svg>`;
}

const small = () => innerWidth < 1000;
/** The beat the cursor is on: G5 in bar 5, or E5 in bar 1 where the window shows no more. */
const chord = () => (small() ? { on: [[3, 2], [4, 2], [5, 0]], keys: [40, 47, 52] } : { on: [[3, 5], [4, 5], [5, 3]], keys: [43, 50, 55] });

async function cursorTo(track) {
  await window.taktloft.editorApi.goTo(track, small() ? 0 : 4);
  await wait(500);
  scrollHome();
  await wait(200);
}

/** In a very low panel the options go behind one button at the side. */
function squeeze(root) {
  if (root.clientHeight > 150) return;
  root.classList.add("low");
  $(".i-bar", root).innerHTML = '<button style="width:30px;padding:0" title="Options">⋯</button>';
}

const sizeOf = (e) => {
  const s = getComputedStyle(e);
  return [e.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight), e.clientHeight - parseFloat(s.paddingTop) - parseFloat(s.paddingBottom)];
};
const which = (state) => ({ keyboard: 1, drums: 2 })[state] ?? 0;

const VARIANTS = {
  async a(state) {
    const drums = state === "drums";
    const left = state === "left";
    await cursorTo(drums ? 3 : 0);
    const title = ["Fretboard", "Keyboard", "Drum kit"][which(state)];
    const tight = room().w < 420;
    const root = await borrow("drumgrid", title, `<div class="i-root"><div class="i-bar">${tight ? "" : `<b>${drums ? "Drums" : left ? "Guitar, 8 strings" : "Guitar 1"}</b>`}
      ${drums ? '<span class="i-chips"><span style="color:var(--muted)">Hi-hat:</span><button class="mk-chip mk-on">closed</button><button class="mk-chip">open</button><button class="mk-chip">pedal</button></span>' : seg(["Fretboard", "Keyboard"], which(state))}
      <span class="mk-spacer"></span>${!drums && which(state) === 0 && !tight ? `<label>Left-handed ${sw(left)}</label>${seg(["Notes", "Frets"], 0)}` : ""}</div><div class="i-main"></div></div>`, { height: 262 });
    squeeze(root);
    const main = $(".i-main", root);
    const [w, h] = sizeOf(main);
    const c = chord();
    if (drums) main.innerHTML = kit({ w, h });
    else if (state === "keyboard") main.innerHTML = keys({ w, h: Math.min(h, 170), low: 36, high: w < 500 ? 60 : 84, on: c.keys, hover: [59] });
    else main.innerHTML = neck({ w, h: Math.min(h, 200), left, tuning: left ? EIGHT : SIX, to: w < 420 ? 7 : w < 700 ? 12 : w < 1000 ? 17 : 24, on: c.on, hover: [[1, 5]] });
  },

  async b(state) {
    const drums = state === "drums";
    await cursorTo(drums ? 3 : 0);
    const title = ["Fretboard", "Keyboard", "Drum kit"][which(state)];
    const root = await borrow("drumgrid", title, `<div class="i-root"><div class="i-bar"><b>${drums ? "Drums" : "Guitar 1"}</b><span class="mk-spacer"></span><button style="width:30px;padding:0" title="Options">⋯</button></div><div class="i-main"></div></div>`, { edge: "right", height: drums ? 300 : 210 });
    squeeze(root);
    const main = $(".i-main", root);
    const [w, h] = sizeOf(main);
    const c = chord();
    const lying = h < 260 || w > h;
    if (drums) main.innerHTML = kit({ w, h: Math.min(h, 160) });
    else if (state === "keyboard") {
      const k = keys({ w: Math.min(h, 640), h: Math.min(w, 150), low: 36, high: 72, on: c.keys, hover: [59] });
      main.style.position = "relative";
      main.innerHTML = `<div style="position:absolute;left:12px;top:${Math.min(h, 640)}px;transform-origin:0 0;transform:rotate(-90deg)">${k}</div>`;
    } else if (lying) main.innerHTML = neck({ w, h, to: w < 420 ? 5 : 9, on: c.on, hover: [[1, 5]] });
    else main.innerHTML = neck({ w, h: Math.min(h, 640), upright: true, to: 12, on: c.on, hover: [[1, 5]] });
  },

  async c(state) {
    const drums = state === "drums";
    await cursorTo(drums ? 3 : 0);
    if (drums) {
      await tall("overview", "mixer", "drumgrid");
      scrollHome();
      await wait(300);
    }
    const s = score();
    const n = small() ? 0 : 4;
    const x = s.bar(n, window.taktloft.view.columns.get(n)?.beats[0]?.x ?? 4);
    const z = zoomOf();
    const width = Math.min(drums ? 400 : 390, room().w - 24);
    const c = chord();
    const low = room().h < 330;
    const from = c.on.some(([, f]) => f === 0) ? 0 : 2;
    const picture = drums ? kit({ w: width - 18, h: low ? 105 : 150 }) : neck({ w: width - 18, h: low ? 110 : 140, from, to: from + 6, on: c.on, hover: [[1, 5]] });
    const y = drums ? s.r.y + 330 : s.r.y + (low ? 40 : 255);
    const top = Math.min(y, innerHeight - (low ? 165 : 215) * z);
    const p = window.mk.pop({ left: x - 60 * z, right: x, top, bottom: top }, `${picture}<div class="mk-hint" style="padding:6px 4px 0"><b>Click</b> adds or removes · ${drums || low ? "" : "<b>Wheel</b> along the neck · "}<b>Enter</b> next beat</div>`, { width, align: "left", cls: "i-lens" });
    p.style.overflow = "hidden";
  },
};

window.mkShow = async (variant, state) => {
  scrollHome();
  await VARIANTS[variant](state);
};
