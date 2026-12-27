// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #797: writing and editing grace notes. A a button and a group in the Note tab, B a card
// at the note, C typed into the score like text tab. The grace notes in the score are the app's
// own drawing (render.mjs wrote them); the marks, boxes and controls on top are the mock-up.

window.mk.style(`
  .g-row { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; margin: 5px 0; }
  .g-tile { display: inline-flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; min-width: 0; height: 44px; padding: 2px 4px; border: 1px solid transparent; border-radius: 6px; background: var(--bg2); color: var(--text); font-size: 10.5px; line-height: 1.15; white-space: nowrap; }
  .g-tile.on { background: var(--primary-soft); border-color: var(--primary-line); color: var(--primary-text); }
  .g-tile svg { flex: none; }
  .g-four { display: grid; grid-template-columns: repeat(auto-fit, minmax(58px, 1fr)); gap: 4px; }
  .g-label { margin: 7px 0 3px; color: var(--muted); font-size: 12px; }
  .g-group { margin: 6px 0 10px; padding: 8px 10px 10px; border: 1px solid var(--primary-line); border-radius: 8px; background: color-mix(in srgb, var(--primary-soft) 35%, transparent); }
  .g-group .m-h { margin-top: 0; color: var(--primary-text); }
  .g-group .mk-seg { display: flex; } .g-group .mk-seg button { flex: 1; }
  .g-btn { height: 28px; padding: 0 9px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg1); white-space: nowrap; }
  .g-tip { position: fixed; z-index: 950; padding: 5px 9px; border-radius: 6px; background: var(--text); color: var(--bg1); font: 12px/1.35 Inter, sans-serif; zoom: var(--ui-zoom, 1); white-space: nowrap; }
  .g-tip kbd { font: inherit; opacity: .75; margin-left: 6px; }
  .g-chain { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 8px 0 10px; }
  .g-fret { display: grid; place-items: center; width: 38px; height: 38px; box-sizing: border-box; border: 1px solid var(--border); border-radius: 8px; background: var(--bg2); font-size: 16px; font-weight: 600; }
  .g-fret.on { border: 2px solid var(--primary); background: var(--primary-soft); color: var(--primary-text); }
  .g-fret.main { width: 46px; height: 46px; border-style: dashed; background: none; font-size: 20px; }
  .g-link { height: 30px; min-width: 34px; padding: 0 6px; border-radius: 15px; border: 1px solid var(--line); background: var(--bg1); font-size: 12px; font-weight: 600; }
  .g-link.on { border-color: var(--primary); color: var(--primary-text); }
  .g-plus { width: 30px; height: 30px; padding: 0; border: 1px dashed var(--border-strong); border-radius: 50%; background: none; font-size: 16px; }
  .g-keys { display: flex; flex-wrap: wrap; align-items: center; gap: 5px 12px; }
  .g-keys button { display: inline-flex; align-items: center; gap: 5px; height: auto; min-width: 0; min-height: 0; padding: 0; background: none; color: var(--muted); font: inherit; white-space: nowrap; }
  .g-keys kbd { padding: 0 6px; border: 1px solid var(--line); border-radius: 4px; background: var(--bg1); color: var(--text); font: inherit; font-weight: 600; }
  #tip { flex: 1 0 auto; max-width: none; } .g-one .g-keys { flex-wrap: nowrap; }
  .g-strip { position: fixed; z-index: 30; left: 0; right: 0; bottom: 0; box-sizing: border-box; padding: 7px 10px; border-top: 1px solid var(--line); background: var(--bg1); font: 13px/1.5 Inter, sans-serif; zoom: var(--ui-zoom, 1); }
  .g-tape { position: absolute; padding: 2px 8px; border-radius: 6px; background: var(--primary); color: var(--on-primary); font: 600 15px/1.4 ui-monospace, monospace; letter-spacing: .08em; white-space: nowrap; transform: translate(-50%, -100%); zoom: var(--ui-zoom, 1); }
  .g-tape i { display: inline-block; width: 2px; height: 1em; margin-left: 2px; vertical-align: -2px; background: currentColor; }
`);

// "graceNoteAcciaccaturaStemUp"
const graceSign = (size = 24) => sign(0xe560, size);
const SLUR = '<svg width="30" height="17" viewBox="0 0 30 17" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M3 15Q15 7 27 15"/><text x="15" y="8" font-size="9" font-weight="700" text-anchor="middle" stroke="none" fill="currentColor">H</text></svg>';
const PULL = SLUR.replace(">H<", ">P<");
const SLIDE = '<svg width="26" height="17" viewBox="0 0 26 17" stroke="currentColor" stroke-width="1.8"><path d="M4 14 22 3"/></svg>';
const NONE = '<svg width="26" height="17" viewBox="0 0 26 17" stroke="currentColor" stroke-width="1.8"><path d="M8 9h10"/></svg>';
const TRANSITIONS = [["None", NONE], ["Slide", SLIDE], ["Hammer-on", SLUR], ["Pull-off", PULL]];
const transitions = (on) => `<div class="g-four">${TRANSITIONS.map(([t, s]) => `<button class="g-tile ${t === on ? "on" : ""}">${s}${t}</button>`).join("")}</div>`;
const lengths = (on) => TRANSITION_LENGTHS.map((c, i) => `<button class="g-tile" style="height:32px;width:36px" ${i === on ? "data-on" : ""}>${sign(c, 17)}</button>`).join("").replace('class="g-tile" style="height:32px;width:36px" data-on', 'class="g-tile on" style="height:32px;width:36px"');
const TRANSITION_LENGTHS = [0xe1d7, 0xe1d9, 0xe1db];

/** Bar 4 large enough to read, its second chord in the middle; where the notes are after it. */
async function bring() {
  const v = window.taktloft.view;
  const small = compact();
  v.setZoom(small ? 1.4 : 2.2);
  await wait(500);
  const note = () => {
    const c = v.columns.get(3);
    const beat = c.beats[1];
    return [v.columnX(3) + beat.x, c.notes[beat.firstNote + 2].yTab];
  };
  const [x, y] = note();
  const w = v.canvas.clientWidth;
  const h = v.canvas.clientHeight;
  // The scroll position is in staff spaces.
  v.x = Math.max(0, x - (w * 0.42) / v.scale);
  v.y = Math.max(0, y - (h * (small ? 0.42 : 0.5)) / v.scale);
  v.cursor = null;
  v.requestDraw();
  await wait(500);
  const o = overlay();
  const k = v.canvas.getBoundingClientRect().width / w;
  // A staff space, and the chord's note on the D string.
  return { o, u: v.scale * k, x: (x - v.x) * v.scale * k, y: (y - v.y) * v.scale * k };
}
/** How far left of its chord each grace note is, in staff spaces. */
const LEFT = [1.13, 2.21];
const box = (p, left, color = "var(--primary)", dash = "solid") => p.o.append(el(`<div style="position:absolute;box-sizing:border-box;left:${p.x - (left + 0.62) * p.u}px;top:${p.y - 0.78 * p.u}px;width:${1.24 * p.u}px;height:${1.56 * p.u}px;border:2px ${dash} ${color};border-radius:3px;background:color-mix(in srgb, ${color} 16%, transparent)"></div>`));
/** The slur over the tab numbers, as a hammer-on or pull-off is drawn everywhere else. */
const slur = (p, from, to, text) => p.o.append(el(`<svg style="position:absolute;left:0;top:0;overflow:visible" width="1" height="1"><path d="M${p.x - from * p.u} ${p.y - 0.8 * p.u}Q${p.x - ((from + to) / 2) * p.u} ${p.y - 1.75 * p.u} ${p.x - to * p.u} ${p.y - 0.8 * p.u}" fill="none" stroke="var(--text)" stroke-width="${0.13 * p.u}"/><text x="${p.x - ((from + to) / 2) * p.u}" y="${p.y - 1.75 * p.u}" text-anchor="middle" font-family="Noto Sans, sans-serif" font-weight="600" font-size="${1.05 * p.u}" fill="var(--text)">${text}</text></svg>`));
const slurs = (p, chain) => (chain ? (slur(p, LEFT[1], LEFT[0], "H"), slur(p, LEFT[0], 0, "P")) : slur(p, LEFT[0], 0, "H"));
/** An invisible point of the score, for what stands beside it. */
const anchorAt = (p, left, down) => {
  const a = el(`<div style="position:absolute;width:2px;height:2px;left:${p.x - left * p.u}px;top:${p.y + down * p.u}px"></div>`);
  p.o.append(a);
  return a;
};

const hints = (list) => `<span class="g-keys">${list.map(([k, t]) => `<button><kbd>${k}</kbd>${t}</button>`).join("")}</span>`;
/** The keys that work now: in the status bar, or in a strip where there is none. */
function keys(list) {
  const tip = $("#tip");
  if (!compact() && tip && tip.getBoundingClientRect().height > 10) {
    tip.innerHTML = "";
    tip.append(el(`<div class="g-one">${hints(list)}</div>`));
  } else {
    document.body.append(el(`<div class="g-strip">${hints(list)}</div>`));
  }
}

/** The button that every mock-up has, beside + Beat and − Beat. */
function button(on) {
  const plus = $$('[data-group="actions"] button', $(".note-tab"))[1];
  if (!plus) return null;
  const tile = plus.cloneNode(false);
  tile.innerHTML = `<span style="display:inline-flex;align-items:center;gap:1px">+${graceSign(17)}</span>`;
  plus.after(tile);
  plus.parentElement.style.gridTemplateColumns = "1.55fr 1.55fr repeat(5, minmax(0, 1fr))";
  if (on) {
    tile.style.background = "var(--primary-soft)";
    tile.style.color = "var(--primary-text)";
  }
  return tile;
}

const VARIANTS = {
  async a(state) {
    const p = await bring();
    if (state === "add") box(p, 0);
    else {
      slurs(p, false);
      box(p, LEFT[0]);
    }
    if (compact() || !$(".note-tab")) window.taktloft.dock.show("inspector");
    for (let n = 0; n < 40 && !$(".note-tab .tile-group, .note-tab [data-group]"); n += 1) await wait(100);
    const tab = $(".note-tab");
    const tile = button(state !== "add");
    if (state === "add") {
      const r = tile.getBoundingClientRect();
      const z = zoomOf();
      document.body.append(el(`<div class="g-tip" style="left:${r.left / z}px;top:${(r.bottom + 5) / z}px">Add a grace note before this note <kbd>Shift+G</kbd></div>`));
      tile.style.boxShadow = "inset 0 0 0 2px var(--primary-line)";
      return;
    }
    const crumb = tab.firstElementChild;
    crumb.append(document.createTextNode(" › Grace note"));
    const section = $('[data-group="actions"]', tab);
    section.after(el(`<div class="g-group"><div class="m-h">Grace note</div>
      ${seg(["Before the beat", "On the beat"], 0)}
      <div class="g-label">Into the next note</div>${transitions("Hammer-on")}
      <div class="g-row" style="margin-bottom:0"><button class="g-btn">+ Another</button><button class="g-btn">Remove</button></div></div>`));
    // The note value and the fret of the grace note are the usual ones.
    const values = $$('[data-group="durations"] button', tab);
    for (const b of values) b.setAttribute("aria-pressed", "false"), b.classList.remove("on", "active");
    values[4]?.setAttribute("aria-pressed", "true");
  },

  async b(state) {
    const p = await bring();
    if (!compact()) button(true);
    const chain = state === "chain";
    slurs(p, chain);
    box(p, LEFT[0]);
    const notes = chain
      ? '<button class="g-fret">2</button><button class="g-link">H</button><button class="g-fret on">4</button><button class="g-link on">P</button>'
      : '<button class="g-fret on">0</button><button class="g-link on">H</button>';
    const card = beside(
      anchorAt(p, 0, compact() ? 3 : 2.6),
      `<div style="padding:4px 8px 6px"><div class="g-row" style="justify-content:space-between;margin:0"><b>Grace notes</b><button class="g-btn" style="border:0;background:none">✕</button></div>
      <div class="g-chain"><button class="g-plus" title="Another one before">+</button>${notes}<span class="g-fret main">2</span></div>
      <div class="g-label" style="margin-top:0">From ${chain ? 4 : 0} to 2</div>${transitions(chain ? "Pull-off" : "Hammer-on")}
      <div class="g-row" style="margin-top:9px">${lengths(1)}<span style="flex:1"></span>${seg(["Before the beat", "On it"], 0)}</div>
      <div class="g-row" style="justify-content:space-between;margin-bottom:0"><span class="mk-hint">Type a fret, or drag a number up and down</span><button class="g-btn">Remove</button></div></div>`,
      350,
    );
    card.scrollTop = 0;
  },

  async c(state) {
    const p = await bring();
    if (!compact()) button(true);
    if (state === "typing") {
      slurs(p, false);
      box(p, LEFT[0], "var(--primary)", "dashed");
      p.o.append(el(`<div class="g-tape" style="left:${(p.x - LEFT[0] * p.u) / zoomOf()}px;top:${(p.y - 3 * p.u) / zoomOf()}px">0h<i></i></div>`));
      keys([["0 … 9", "fret"], ["H", "hammer-on or pull-off"], ["S", "slide"], ["O", "on the beat"], ["Enter", "done"], ["Esc", "cancel"]]);
      return;
    }
    slurs(p, state === "chain");
    box(p, LEFT[0]);
    keys([["0 … 9", "fret"], ["H", "hammer-on or pull-off"], ["S", "slide"], ["O", "on the beat"], ["+ −", "length"], ["Shift+G", "one more before"], ["Del", "remove"]]);
  },
};
window.mkShow = async (variant, state) => {
  await fontReady();
  await VARIANTS[variant](state);
};
