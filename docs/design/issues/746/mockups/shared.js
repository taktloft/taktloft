// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #746 mock-ups: what the five sets share on top of M05's `window.mk` (common.js):
// controls in the app's own look, music symbols, and putting a mock-up into a panel.

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const $ = (q, from = document) => from.querySelector(q);
const $$ = (q, from = document) => [...from.querySelectorAll(q)];
const el = (html) => window.mk.el(html);
const zoomOf = () => window.mk.zoom();
/** The window's size in the interface's own units. */
const room = () => ({ w: innerWidth / zoomOf(), h: innerHeight / zoomOf() });
const compact = () => document.body.hasAttribute("data-compact");

const sel = (options, on = 0, extra = "") => `<select ${extra}>${options.map((o, i) => `<option ${i === on ? "selected" : ""}>${o}</option>`).join("")}</select>`;
const seg = (items, on, cls = "") => `<span class="mk-seg ${cls}">${items.map((t, i) => `<button class="${i === on ? "on" : ""}">${t}</button>`).join("")}</span>`;
const sw = (on = true) => `<input type="checkbox" role="switch" class="style-switch" ${on ? "checked" : ""}>`;
/** A row: name, control, and a hint below. */
const row = (label, control, hint = "") => `<div class="m-row"><span>${label}</span>${control}${hint ? `<p class="mk-hint">${hint}</p>` : ""}</div>`;
const range = (value, text, max = 100) => `<span class="m-range"><input type="range" max="${max}" value="${value}"><output>${text}</output></span>`;
/** A character of the music font. */
const glyph = (code, size = 20, up = 0) => `<span class="m-glyph" style="font-size:${size}px;top:${-up}em">${String.fromCodePoint(code)}</span>`;

const pen = (inner) => `<svg class="icon" viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${inner}</svg>`;
const ICON = {
  globe: pen('<circle cx="12" cy="12" r="10"/><path d="M2 12h20M12 2a15 15 0 0 1 0 20 15 15 0 0 1 0-20"/>'),
  look: pen('<circle cx="13.5" cy="6.5" r=".8"/><circle cx="17.5" cy="10.5" r=".8"/><circle cx="8.5" cy="7.5" r=".8"/><circle cx="6.5" cy="12.5" r=".8"/><path d="M12 2a10 10 0 0 0 0 20c1.7 0 2.4-1.7 1.3-2.9-1-1.2-.2-3.1 1.5-3.100H17a5 5 0 0 0 5-5c0-5-4.5-9-10-9Z"/>'),
  sound: pen('<path d="M11 5 6 9H2v6h4l5 4zM15.5 8.500a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14"/>'),
  score: pen('<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>'),
  keys: pen('<rect x="2" y="5" width="20" height="14" rx="2"/><path d="M6 9h.01M10 9h.01M14 9h.01M18 9h.01M6 13h.01M18 13h.01M9 13h6"/>'),
  mic: pen('<rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10a7 7 0 0 0 14 0M12 17v5"/>'),
  play: pen('<path d="m7 4 13 8-13 8z" fill="currentColor"/>'),
  target: pen('<path d="M12 2v6M9 6l3 3 3-3"/><circle cx="12" cy="16" r="5"/>'),
};

window.mk.style(`
  .m-row { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 2px 12px; min-height: 32px; padding: 2px 0; }
  .m-row > .mk-hint { grid-column: 1 / -1; font-size: 11.5px; margin-bottom: 5px; }
  .m-row > select { max-width: 230px; min-width: 0; }
  .m-range { display: inline-flex; align-items: center; gap: 8px; }
  .m-range input { width: 110px; min-width: 50px; accent-color: var(--primary); }
  .m-range output { min-width: 44px; text-align: right; color: var(--muted); font-variant-numeric: tabular-nums; }
  .m-glyph { font-family: Bravura; line-height: 1; position: relative; display: inline-block; white-space: nowrap; }
  .m-h { margin: 14px 0 4px; font-size: 11px; font-weight: 600; letter-spacing: .05em; text-transform: uppercase; color: var(--muted); }
  .m-h:first-child { margin-top: 4px; }
  .m-level { display: block; height: 6px; border-radius: 3px; background: linear-gradient(90deg, var(--success) 58%, var(--bg3) 58%); }
  .style-switch { position: relative; flex: none; width: 32px !important; height: 18px !important; margin: 0; border: 0; border-radius: 9px; background: var(--border-strong); appearance: none; }
  .style-switch::after { content: ""; position: absolute; left: 2px; top: 2px; width: 14px; height: 14px; border-radius: 50%; background: #fff; }
  .style-switch:checked { background: var(--primary); }
  .style-switch:checked::after { left: 16px; }
  .icon { flex: none; }
`);

/** Puts a mock-up into the place of a panel's content. */
function into(content, html) {
  const fresh = el(html);
  content.style.display = "none";
  content.after(fresh);
  return fresh;
}

/** The panels below the score step aside. */
async function tall(...ids) {
  for (const id of ids.length ? ids : ["overview", "mixer"]) window.taktloft.dock.hide(id);
  await wait(400);
}

/** The score from its beginning: the devserver remembers how far it was scrolled. */
function scrollHome() {
  const v = window.taktloft.view;
  v.x = 0;
  v.y = 0;
  v.requestDraw();
}

const measure = document.createElement("canvas").getContext("2d");
/** A music symbol (Bravura) as a drawing cut to its own outline, so it sits in the middle. */
function sign(codes, size = 22) {
  const text = [codes].flat().map((c) => String.fromCodePoint(c)).join("");
  measure.font = "100px Bravura";
  const b = measure.measureText(text);
  const [x, y] = [-b.actualBoundingBoxLeft - 2, -b.actualBoundingBoxAscent - 2];
  const [w, h] = [b.actualBoundingBoxRight + b.actualBoundingBoxLeft + 4, b.actualBoundingBoxAscent + b.actualBoundingBoxDescent + 4];
  return `<svg class="m-sign" viewBox="${x} ${y} ${w} ${h}" width="${(w * size) / 100}" height="${(h * size) / 100}"><text font-family="Bravura" font-size="100" fill="currentColor">${text}</text></svg>`;
}
/** Resolves when the music font can be measured. */
const fontReady = () => document.fonts.load("100px Bravura", "\uE050");

/** Keeps a popover beside an anchor and inside the window. */
function beside(anchor, html, width) {
  const z = zoomOf();
  const a = anchor.getBoundingClientRect();
  const p = el(`<div class="mk-pop" style="width:${Math.min(width, innerWidth / z - 12)}px">${html}</div>`);
  document.body.append(p);
  const r = p.getBoundingClientRect();
  const right = a.right + 6 + r.width < innerWidth;
  const top = Math.max(6, Math.min(right ? a.top - 8 : a.bottom + 4, innerHeight - r.height - 6));
  p.style.left = `${Math.max(6, right ? a.right + 6 : Math.min(a.left, innerWidth - r.width - 6)) / z}px`;
  p.style.top = `${top / z}px`;
  p.style.maxHeight = `${(innerHeight - top - 6) / z}px`;
  return p;
}

/** A panel of its own for a mock-up: borrows the place and tab of one that exists. */
async function borrow(id, title, html, { height, edge } = {}) {
  const dock = window.taktloft.dock;
  // In a small window a panel is a sheet; the settings' is the one without a tab of its own.
  dock.show(compact() ? "settings" : id);
  await wait(600);
  let content;
  if (compact()) {
    content = $(".settings").parentElement;
  } else {
    if (edge) dock.moveTo(id, edge);
    await wait(200);
    const group = dock.api.getPanel(id).group;
    if (height) group.api.setSize(edge === "right" ? { width: height } : { height });
    await wait(500);
    const tab = $(".dv-active-tab .dv-default-tab-content", group.element);
    if (tab) tab.textContent = title;
    content = $(".tl-panel", group.element);
  }
  for (const c of content.children) c.style.display = "none";
  const root = el(html);
  content.append(root);
  document.activeElement?.blur();
  return root;
}

/** Where things are in the score, in window pixels: the x of a bar, and the canvas. */
function score() {
  const v = window.taktloft.view;
  const r = v.canvas.getBoundingClientRect();
  const s = v.scale * (r.width / v.canvas.clientWidth);
  return { r, bar: (n, inside = 0) => r.x + (v.offsets[n] + inside) * s, s };
}

/** Over the score, cut to it: window pixels, measured from the score's corner. */
function overlay() {
  const { r } = score();
  const host = $("#score").parentElement;
  const h = host.getBoundingClientRect();
  const o = el(`<div style="position:absolute;overflow:hidden;pointer-events:none;z-index:4;left:${r.x - h.x}px;top:${r.y - h.y}px;width:${r.width}px;height:${r.height}px"></div>`);
  host.append(o);
  return o;
}
