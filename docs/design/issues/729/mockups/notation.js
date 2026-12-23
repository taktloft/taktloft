// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 1 (#138, #139, #367): free text, free time and triplet feel, a strum's length.
// A "Rows": the panel's own rows and folds. B "Tiles": everything visible, with pictures.
// C "On the score": typed, dragged and clicked where it is drawn.

const FEELS = [
  ["triplet8th", "Triplet eighths"], ["triplet16th", "Triplet sixteenths"], ["dotted8th", "Dotted eighths"],
  ["dotted16th", "Dotted sixteenths"], ["scottish8th", "Scottish eighths"], ["scottish16th", "Scottish sixteenths"],
];
const LENGTHS = ["Natural", "1/64", "1/32", "1/16", "1/8", "1/4"];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const row = (label, control) => `<label class="edit-row"><span>${label}</span>${control}</label>`;
const select = (options, on = 0) => `<select>${options.map((o, i) => `<option ${i === on ? "selected" : ""}>${o}</option>`).join("")}</select>`;
const check = (label, on) => `<label class="edit-check"><input type="checkbox" ${on ? "checked" : ""}><span>${label}</span></label>`;

const CSS = `
  .mk-mark { position: absolute; white-space: nowrap; font: 600 11px "Noto Sans", sans-serif; color: var(--mk-ink); display: flex; align-items: center; gap: 2px; pointer-events: none; }
  .mk-mark.text { font-weight: 500; font-style: italic; font-size: 12.5px; }
  .mk-marks { position: absolute; inset: 0; overflow: hidden; z-index: 4; pointer-events: none; }
  .mk-marks > * { position: absolute; pointer-events: auto; }
  .mk-field { display: flex; align-items: center; gap: 6px; }
  .mk-group .palette-toolbar { grid-template-columns: repeat(var(--columns), minmax(0, 1fr)); }
  .mk-group .palette-button { padding: 0 2px; }
  .mk-lengths[data-off] .palette-button { opacity: .5; }
  .mk-chips { display: flex; flex-wrap: wrap; gap: 5px; margin-top: 7px; }
  .mk-group input[type=text] { width: 100%; box-sizing: border-box; height: 30px; padding: 0 8px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg2); color: var(--text); font: inherit; }
  .mk-group.feel .palette-button { height: 38px; }
  .mk-group.feel .wide { grid-column: span 2; }
  .mk-handle { position: absolute; width: 11px; height: 11px; margin: -6px; border-radius: 50%; background: var(--primary); border: 2px solid var(--bg1); box-shadow: 0 0 0 1px var(--primary); }
  .mk-read { position: absolute; padding: 3px 8px; border-radius: 6px; background: var(--text); color: var(--bg1); font: 600 12px Inter, sans-serif; white-space: nowrap; }
  .mk-suggest { display: grid; gap: 1px; }
  .mk-suggest > div { padding: 5px 10px; border-radius: 6px; display: flex; justify-content: space-between; gap: 14px; }
  .mk-suggest > .on { background: var(--pressed); color: var(--primary-text); }
  .mk-feels { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; padding: 4px; }
  .mk-feels button { height: 40px; padding: 0 4px; border: 1px solid var(--line); }
  .mk-feels button.on { background: var(--pressed); color: var(--primary-text); border-color: var(--primary-line); }
`;

/** Where things are in the score, in the app's own units: x of bars, y of the first staves. */
function marks(state) {
  const v = window.taktloft.view;
  const box = window.mk.overScore("", "mk-marks-host");
  box.className = "mk-marks";
  box.style.setProperty("--mk-ink", getComputedStyle(document.body).color);
  const canvas = v.canvas.getBoundingClientRect();
  const host = box.getBoundingClientRect();
  const s = v.scale * (canvas.width / v.canvas.clientWidth);
  const at = (bar) => canvas.x - host.x + v.offsets[bar] * s;
  const add = (html, x, y) => {
    const e = window.mk.el(html);
    e.style.left = `${x}px`;
    e.style.top = `${y + canvas.y - host.y - v.y * s}px`;
    box.append(e);
    return e;
  };
  // Beside the tempo mark, over the staff, and over a free bar.
  if (state !== "none") {
    add(`<div class="mk-mark">(${window.mk.feel("triplet8th", 20)})</div>`, at(0) + 110, 18);
    if (state !== "text") add(`<div class="mk-mark text">with distortion</div>`, at(1) + 30, 74);
    add(`<div class="mk-mark text">Free time</div>`, at(3) + 30, 74);
  }
  return { box, at, add, y: canvas.y, x: canvas.x };
}

/** The devserver remembers how far the score was scrolled: always from the top here. */
function scrollHome() {
  const v = window.taktloft.view;
  v.x = 0;
  v.y = 0;
  v.requestDraw();
}

async function cursorTo(bar) {
  await window.taktloft.editorApi.goTo(0, bar);
  await wait(500);
  scrollHome();
}

async function panel(tab) {
  if (document.body.hasAttribute("data-compact") || !window.mk.$(".inspector")) window.taktloft.dock.show("inspector");
  await wait(600);
  window.mk.$(`.edit-tabs [data-tab="${tab}"]`).click();
  await wait(500);
}

/** Room for the whole tab: the bottom panels step aside. */
async function tall() {
  if (innerWidth < 1000) return;
  for (const id of ["overview", "mixer"]) window.taktloft.dock.hide(id);
  await wait(400);
}

const reveal = (e, block = "center") => e.scrollIntoView({ block, inline: "center" });

const VARIANTS = {
  async a(state) {
    await panel(state);
    if (state === "note") {
      const tile = [...document.querySelectorAll('[data-group="strum"] .palette-button')][2];
      tile?.setAttribute("aria-pressed", "true");
      const details = window.mk.$(".edit-details") ?? window.mk.$('[data-section="note.whammy"]')?.parentElement;
      const fields = details.querySelector(":scope > .edit-fields");
      const strum = window.mk.el(row("Strum length", select(LENGTHS, 3)));
      fields.prepend(strum);
      const chord = details.querySelector('[data-section="note.chord"]');
      const fold = window.mk.el(`<details class="edit-fold" open><summary><span>Text</span><span class="edit-fold-value">with distortion</span></summary>
        <div class="edit-fold-body"><div class="edit-fields"><input type="text" value="with distortion"></div></div></details>`);
      if (chord) chord.before(fold);
      else details.append(fold);
      reveal(innerWidth < 1000 ? strum : fold);
    } else {
      const rows = [...document.querySelectorAll('[data-section="bar.fields"] .edit-fields > *')];
      const minor = rows.find((r) => r.textContent.startsWith("Key signature"));
      minor.before(window.mk.el(check("Free time (no meter)", true)));
      const section = rows.find((r) => r.textContent.startsWith("Section name"));
      section.before(window.mk.el(row("Text on beat 1", '<input type="text" value="with distortion">')));
      const feel = rows.find((r) => r.textContent.startsWith("Triplet feel")).querySelector("select");
      feel.selectedIndex = 1;
      feel.after(window.mk.el(`<span style="grid-column:2;color:var(--muted)">${window.mk.feel("triplet8th", 22)}</span>`));
    }
  },

  async b(state) {
    await panel(state);
    const group = (id, title, columns, body, aside = "") => window.mk.el(`<section class="palette-group mk-group ${id}"><h2><span>${title}</span>${aside}</h2><div class="palette-toolbar" style="--columns:${columns}">${body}</div></section>`);
    const tile = (html, on, cls = "") => `<button class="palette-button ${cls}" aria-pressed="${Boolean(on)}">${html}</button>`;
    if (state === "note") {
      const strum = window.mk.$('[data-group="strum"]');
      strum.querySelectorAll(".palette-button")[2].setAttribute("aria-pressed", "true");
      const dynamics = window.mk.$('[data-group="dynamics"]');
      const lengths = group("mk-lengths", "Strum length", 6, LENGTHS.map((l, i) => tile(`<span class="palette-text">${i ? l : "Nat."}</span>`, i === 3)).join(""));
      dynamics.before(lengths);
      const text = window.mk.el(`<section class="palette-group mk-group"><h2><span>Text</span></h2><input type="text" value="with distortion">
        <div class="mk-chips">${["let feedback", "clean", "N.C.", "a tempo"].map((t) => `<button class="mk-chip">${t}</button>`).join("")}</div></section>`);
      lengths.after(text);
      reveal(innerWidth < 1000 ? lengths : text);
    } else {
      const fields = window.mk.$('[data-section="bar.fields"]');
      const feel = group("feel", "Feel", 4, tile('<span class="palette-text">Straight</span>') + tile('<span class="palette-text">Free time</span>', false)
        + FEELS.map(([k], i) => tile(window.mk.feel(k, 25), i === 0, "wide")).join(""));
      const text = window.mk.el(`<section class="palette-group mk-group"><h2><span>Text on beat 1</span></h2><input type="text" value="with distortion"></section>`);
      for (const g of [feel, text]) g.style.margin = "0 10px 10px";
      fields.before(feel, text);
      [...document.querySelectorAll('[data-section="bar.fields"] .edit-row')].find((r) => r.textContent.startsWith("Triplet feel"))?.remove();
    }
  },

  async c(state) {
    const m = marks(state === "text" ? "text" : "all");
    const z = window.mk.zoom();
    const small = innerWidth < 1000;
    const bar = small ? 0 : 1;
    if (state === "text") {
      // Moved left where the window ends before the field does.
      const x = Math.min(m.at(bar) + (small ? 78 : 28), m.box.clientWidth - 160 * z);
      const top = small && innerHeight < 300 ? 8 : 68;
      const field = m.add(`<div class="mk-field" style="zoom:var(--ui-zoom,1)"><input type="text" value="with di" style="width:150px;height:26px;font-style:italic;box-shadow:0 0 0 2px var(--primary)"></div>`, x, top);
      field.style.left = `${x / z}px`;
      field.style.top = `${parseFloat(field.style.top) / z}px`;
      window.mk.pop(field.getBoundingClientRect(), `<div class="mk-suggest"><div class="on"><span>with <b>di</b>stortion</span><kbd>used 2×</kbd></div><div><span>with <b>di</b>stortion and delay</span></div></div>
        <div class="mk-sep"></div><div class="mk-hint" style="padding:3px 10px 4px"><b>Enter</b> keep · <b>Tab</b> next beat · <b>Esc</b> leave</div>`, { align: "left", width: 250 });
    } else if (state === "strum") {
      const x = m.at(1) + 4;
      m.box.append(window.mk.el(`<svg style="position:absolute;left:${x - 6}px;top:192px" width="12" height="60" fill="none" stroke="var(--primary)" stroke-width="2"><path d="M6 2V52M2 47l4 6 4-6"/></svg>`));
      m.add('<div class="mk-handle"></div>', x, 192 + 52);
      m.add('<div class="mk-read">Strum: 1/16</div>', x + 14, 192 + 64);
    } else {
      const a = m.at(0) + 39;
      m.add(`<div style="width:26px;height:36px;border:2px solid var(--primary);border-radius:5px"></div>`, a, 100);
      window.mk.pop({ left: m.box.getBoundingClientRect().x + a, right: 0, bottom: m.y + 140, top: m.y + 100 }, `
        <div style="display:flex;gap:6px;align-items:center;padding:4px"><b style="flex:1">Bar 1</b>${'<input type="text" value="4" style="width:38px;text-align:center"> / '}${select(["4", "8", "16"])}</div>
        <label style="display:flex;gap:8px;align-items:center;padding:4px 4px 8px"><input type="checkbox"> Free time (no meter)</label>
        <div class="mk-cap" style="padding:4px">Feel, from here on</div>
        <div class="mk-feels"><button>Straight</button>${FEELS.slice(0, 5).map(([k], i) => `<button class="${i === 0 ? "on" : ""}">${window.mk.feel(k, 23)}</button>`).join("")}</div>`, { align: "left", width: 270 });
    }
  },
};

window.mkShow = async (variant, state) => {
  window.mk.style(CSS);
  await tall();
  scrollHome();
  if (innerWidth >= 1000) await cursorTo(variant === "c" && state === "bar" ? 0 : 1);
  if (variant !== "c") marks("all");
  await VARIANTS[variant](state);
};
