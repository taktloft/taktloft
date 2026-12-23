// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Mock-up A, "Columns": the same four tabs and sections, flowing into as many columns of one
// width as fit. A tall panel scrolls down, a short one (a strip) sideways, with the tabs on
// a rail at the side so that they take no height.

window.mkVariant = (blocks, css) => {
  const mk = window.mk;
  let tab = "note";
  const extra = `
    .a-flow { flex: 1; min-width: 0; min-height: 0; column-width: 250px; column-gap: 22px; column-rule: 1px solid var(--border); padding: 2px 10px 8px; }
    .a-flow.tall { overflow-y: auto; }
    .a-flow.short { column-fill: auto; overflow-x: auto; overflow-y: hidden; padding-top: 6px; }
    .a-flow .mk-block.big { break-inside: auto; }
    .a-flow h3 { break-after: avoid; }
    .a-flow label, .a-flow .palette-toolbar { break-inside: avoid; }`;
  mk.mount(blocks, css + extra, (root, width, height, zoom) => {
    const short = height < 360;
    const pick = (t) => {
      tab = t;
      mk.redraw();
    };
    if (mk.cramped(root, width, height, tab, pick, blocks)) return;
    const flow = mk.el("div", `a-flow ${short ? "short" : "tall"}`);
    if (tab === "note" || tab === "bar") flow.innerHTML = tab === "note" ? blocks.crumbs : "";
    for (const id of mk.ORDER[tab]) flow.append(mk.block(blocks, id));
    if (short) {
      const row = mk.el("div", "mk-row");
      row.append(mk.tabs(tab, pick, true), flow);
      root.append(row);
    } else {
      // Columns never stretch beyond a comfortable width.
      const columns = Math.max(1, Math.floor((width - 20) / 272));
      flow.style.maxWidth = `${columns * 340}px`;
      root.append(mk.tabs(tab, pick, false), flow);
    }
    for (const b of flow.querySelectorAll(".mk-block")) {
      if (b.getBoundingClientRect().height > (short ? height - 20 : height * 0.7) * zoom) b.classList.add("big");
    }
  });
};
