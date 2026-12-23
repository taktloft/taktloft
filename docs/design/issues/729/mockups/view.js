// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 2 (#144): one dropdown where the "Page view" switch is. A a list, B picture tiles, C one
// button for view and zoom, where zooming decides how the pages lie. R: what the views look
// like, the same for all three.

const VIEW_CSS = `
  .v-button { border: 1px solid transparent; }
  #toolbar .v-button.open { background: var(--bg3); color: var(--text); }
  .v-list { display: grid; min-width: 220px; }
  .v-item { display: grid; grid-template-columns: 16px 20px 1fr auto; gap: 8px; align-items: center; padding: 6px 10px; border-radius: 6px; white-space: nowrap; }
  .v-item.on { background: var(--pressed); color: var(--primary-text); }
  .v-item .icon { display: block; }
  .v-tiles { display: grid; grid-template-columns: repeat(6, 1fr); gap: 6px; padding: 4px; }
  .v-tile { grid-column: span 2; height: auto; flex-direction: column; gap: 5px; padding: 8px 4px 6px; border: 1px solid var(--line); font-size: 12px; min-width: 0; }
  .v-tile.half { grid-column: span 3; }
  .v-tile.on { background: var(--pressed); border-color: var(--pressed-border); color: var(--primary-text); font-weight: 600; }
  .v-thumb { position: relative; width: 74px; height: 50px; border-radius: 3px; background: var(--bg3); overflow: hidden; }
  .v-thumb i { position: absolute; background: var(--page); box-shadow: 0 0 0 1px var(--border); --l: var(--border-strong); background-image: repeating-linear-gradient(var(--l) 0 1px, transparent 1px 6px); background-origin: content-box; background-clip: content-box, border-box; padding: 4px; box-sizing: border-box; }
  .v-zoom { display: flex; align-items: center; gap: 8px; padding: 6px 8px; }
  .v-zoom input { flex: 1; min-width: 60px; }
  .v-row { display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px; padding: 4px; }
  .v-row .v-tile { grid-column: auto; }
`;

const MODES = {
  line: ["Horizontal line", "One line, scrolls sideways"],
  scroll: ["Continuous scroll", "Lines below each other, no pages"],
  vertical: ["Pages, one below the other", ""],
  horizontal: ["Pages, side by side", ""],
  grid: ["Pages, grid", ""],
};
const SHORT = { line: "Line", scroll: "Scroll", vertical: "Pages", horizontal: "Side by side", grid: "Grid" };

/** Little drawings of the views for the tiles. */
const THUMBS = {
  line: '<i style="left:-4px;right:-4px;top:16px;height:18px"></i>',
  scroll: '<i style="left:6px;right:6px;top:-3px;bottom:-3px"></i>',
  vertical: '<i style="left:25px;width:24px;top:4px;height:32px"></i><i style="left:25px;width:24px;top:40px;height:32px"></i>',
  horizontal: '<i style="left:9px;width:24px;top:9px;height:32px"></i><i style="left:37px;width:24px;top:9px;height:32px"></i><i style="left:65px;width:24px;top:9px;height:32px"></i>',
  grid: [0, 1, 2].flatMap((x) => [0, 1].map((y) => `<i style="padding:2px;left:${12 + x * 18}px;width:14px;top:${5 + y * 22}px;height:18px"></i>`)).join(""),
};
const tileOf = (key, on, cls = "", label = SHORT[key]) => `<button class="v-tile ${cls} ${key === on ? "on" : ""}"><span class="v-thumb">${THUMBS[key]}</span>${label}</button>`;

/** The dropdown takes the place of the "Page view" switch. */
function button(key, text) {
  const old = window.mk.$("#page-view");
  const compact = document.body.hasAttribute("data-compact");
  const narrow = innerWidth < 1200;
  const b = window.mk.el(`<button class="v-button open" aria-haspopup="menu">${window.mk.ICONS[key]}${narrow && !compact ? "" : `<span>${text}</span>`}${window.mk.ICONS.down}</button>`);
  old.replaceWith(b);
  return b;
}

/** The paper pages in the score's place, as a view arranges them. */
function pages(mode, dark, zoom) {
  for (const id of ["overview", "mixer"]) if (innerWidth > 1000) window.taktloft.dock.hide(id);
  return new Promise((done) => setTimeout(() => {
    const host = window.mk.$("#score").parentElement.getBoundingClientRect();
    const width = zoom ?? { vertical: Math.min(760, host.width - 60), horizontal: ((host.height - 40) * 1290) / 1824, grid: Math.min(400, (host.width - 60) / 2) }[mode];
    const list = Array.from({ length: window.mk.pageCount("full") }, (_, i) => window.mk.paper(i, width, { dark })).join("");
    window.mk.overScore(`<div class="mk-pages ${mode}">${list}</div>`);
    done();
  }, 500));
}

const HEAD = (t) => `<div class="mk-cap">${t}</div>`;

window.mkShow = async (variant, state, dark) => {
  const mk = window.mk;
  mk.style(VIEW_CSS);
  if (variant === "r") {
    button(state, SHORT[state]);
    mk.$(".v-button").classList.remove("open");
    mk.$("#zoom-level").textContent = { vertical: "Width", horizontal: "Page", grid: "55 %" }[state];
    await pages(state, dark);
    return;
  }
  const compact = document.body.hasAttribute("data-compact");
  if (compact) {
    mk.$("#more").click();
    await new Promise((r) => setTimeout(r, 300));
  }
  if (variant === "a") {
    const b = button("line", "Line");
    const item = (k, key = "") => `<div class="v-item ${k === "line" ? "on" : ""}"><span>${k === "line" ? "✓" : ""}</span>${mk.ICONS[k]}<span>${MODES[k][0]}</span><kbd>${key}</kbd></div>`;
    b.scrollIntoView({ block: "center" });
    mk.pop(b, `<div class="v-list">${item("line", "V")}${item("scroll")}<div class="mk-sep"></div>${item("vertical")}${item("horizontal")}${item("grid")}<div class="mk-sep"></div>
      <div class="v-item"><span></span><span></span><span>Page and style…</span></div></div>`);
  } else if (variant === "b") {
    const b = button("line", "Line");
    b.scrollIntoView({ block: "center" });
    mk.pop(b, `${HEAD("Screen")}<div class="v-tiles">${tileOf("line", "line", "half", "Horizontal line")}${tileOf("scroll", "line", "half", "Continuous scroll")}</div>
      ${HEAD("Paper")}<div class="v-tiles">${tileOf("vertical", "line", "", "Vertical")}${tileOf("horizontal", "line", "", "Horizontal")}${tileOf("grid", "line", "")}</div>
      <div class="mk-sep"></div><div class="v-item"><span></span><span></span><span>Page and style…</span></div>`, { width: 300 });
  } else {
    const zoomed = state === "zoomed";
    if (zoomed) await pages("grid", dark, 400);
    for (const id of ["#zoom-in", "#zoom-out", "#zoom-level"]) mk.$(id).remove();
    const b = button(zoomed ? "pages" : "line", zoomed ? "Pages · 55 %" : "Line · 100 %");
    b.scrollIntoView({ block: "center" });
    const on = zoomed ? "vertical" : "line";
    mk.pop(b, `<div class="v-row">${tileOf("line", on)}${tileOf("scroll", on)}${tileOf("vertical", on, "", "Pages")}</div>
      <div class="v-zoom"><button>−</button><input type="range" min="0" max="100" value="${zoomed ? 30 : 55}"><button>+</button><b style="width:44px;text-align:right">${zoomed ? "55 %" : "100 %"}</b></div>
      <div class="v-zoom" style="padding-top:0"><button class="mk-chip" style="flex:1">Page width</button><button class="mk-chip" style="flex:1">Whole page</button><button class="mk-chip" style="flex:1">All pages</button></div>
      <p class="mk-hint" style="padding:0 10px 6px">Pages lie side by side as soon as two fit.</p>`, { width: 300 });
  }
};
