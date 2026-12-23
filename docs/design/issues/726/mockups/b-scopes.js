// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Mock-up B, "Tabs open out": narrow, it is today's panel. With more width the tabs turn into
// columns side by side (two, then all four). A short strip turns into a ribbon: groups in a
// row with their names below, as many rows of tiles as the height takes, and what doesn't fit
// behind a button that opens it in place.

window.mkVariant = (blocks, css) => {
  const mk = window.mk;
  let tab = "note";
  let other = "track";
  const extra = `
    .b-one { flex: 1; min-height: 0; overflow-y: auto; padding: 2px 10px 8px; }
    .b-cols { flex: 1; min-height: 0; display: grid; grid-auto-flow: column; }
    .mk-scope { display: flex; flex-direction: column; min-width: 0; min-height: 0; border-right: 1px solid var(--border); }
    .mk-scope > h2 { margin: 0; padding: 7px 10px 6px; color: var(--text); border-bottom: 1px solid var(--border); }
    .mk-scope > h2 span { margin-left: 6px; font-weight: 500; color: var(--faint); text-transform: none; letter-spacing: 0; }
    .mk-scope > .mk-tabs { grid-template-columns: 1fr 1fr; }
    .mk-scope > .mk-tabs button:not(.keep) { display: none; }
    .b-scroll { flex: 1; min-height: 0; overflow-y: auto; padding: 8px 10px; }
    .b-fold > summary { cursor: pointer; font-weight: 600; padding: 5px 0; border-top: 1px solid var(--border); }
    .b-fold > .mk-block > h3 { display: none; }
    .ribbon { flex: 1; min-width: 0; display: flex; gap: 0; overflow: hidden; padding: 4px 0 2px; }
    .r-group { flex: none; display: flex; flex-direction: column; justify-content: space-between; padding: 0 8px; border-right: 1px solid var(--border); }
    .r-group > .r-body { flex: 1; min-height: 0; }
    .r-caption { font-size: 10px; text-align: center; color: var(--faint); text-transform: uppercase; letter-spacing: .05em; white-space: nowrap; }
    .r-group .palette-group h2 { display: none; }
    .r-group .palette-toolbar { grid-template-columns: repeat(var(--n), var(--w)) !important; }
    .r-group .palette-button { height: 28px; grid-column: auto !important; }
    .r-group .mk-block { padding: 0; }
    .r-fields { display: flex; flex-direction: column; flex-wrap: wrap; align-content: flex-start; column-gap: 12px; height: 100%; }
    .r-fields > * { width: 232px; margin: 0 0 3px !important; }
    .r-fields .edit-row { column-gap: 6px; grid-template-columns: 82px minmax(0, 1fr); }
    .r-fields select, .r-fields input[type="text"], .r-fields input[type="number"] { height: 25px; padding-block: 1px; }
    .r-more { flex: 1; display: flex; flex-direction: column; flex-wrap: wrap; align-content: flex-start; gap: 3px; padding: 0 8px; min-width: 0; }
    .r-more button { height: 28px; padding: 0 9px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg2); color: var(--text); font-size: 12px; white-space: nowrap; }`;

  const scope = (id, sub, tabs) => {
    const col = mk.el("div", "mk-scope");
    col.dataset.scope = id;
    col.append(tabs ?? mk.el("h2", "", `${mk.NAMES[id]}<span>${sub}</span>`));
    const scroll = mk.el("div", "b-scroll");
    const folded = ["whammy", "chord", "lyrics", "groove", "meter", "page", "headers", "song.master", "track.inserts"];
    for (const b of mk.ORDER[id]) {
      if (!folded.includes(b)) {
        scroll.append(mk.block(blocks, b));
        continue;
      }
      const d = mk.el("details", "b-fold", `<summary>${mk.TITLES[b]}</summary>`);
      d.append(mk.block(blocks, b));
      scroll.append(d);
    }
    col.append(scroll);
    return col;
  };

  const SUBS = { note: "Guitar 1 · Bar 1", bar: "1 · Intro", track: "Guitar 1", song: "Demo" };

  /** The ribbon's groups per tab: [block, caption, tile width, most rows]. */
  const RIBBON = {
    note: [["actions", "Actions", 44, 3], ["durations", "Note values", 32, 2], ["voice", "Voice", 30, 3], ["strum", "Strum", 58, 3],
      ["dynamics", "Dynamics", 32, 3], ["effects", "Technique", 68, 4], ["pitch", "Pitch", 82, 3]],
    bar: [["barActions", "Bar", 60, 3], ["signature", "Signature and key"], ["tempo", "Tempo"], ["section", "Section"], ["repeats", "Repeats"]],
    track: [["track.info", "Track"], ["track.sound", "Sound"], ["track.notation", "Notation"]],
    song: [["song.info", "Information"], ["notation", "Notation"]],
  };

  const ribbon = (height) => {
    const rib = mk.el("div", "ribbon");
    for (const [id, caption, w, most] of RIBBON[tab]) {
      const group = mk.el("div", "r-group");
      group.dataset.b = id;
      const body = mk.el("div", "r-body");
      if (w) {
        body.append(mk.block(blocks, id));
        body.querySelector("h2")?.remove();
        const buttons = body.querySelectorAll(".palette-button");
        const rows = Math.max(1, Math.min(most, Math.floor((height - 24) / 32)));
        group.style.setProperty("--n", Math.ceil(buttons.length / rows));
        group.style.setProperty("--w", `${w}px`);
      } else {
        const fields = mk.el("div", "r-fields edit-fields", blocks[id] ?? "");
        fields.querySelectorAll(".hint, p").forEach((p) => p.remove());
        if (fields.firstElementChild?.matches(".edit-fields")) fields.innerHTML = fields.firstElementChild.innerHTML;
        body.append(fields);
      }
      group.append(body, mk.el("div", "r-caption", caption));
      rib.append(group);
    }
    return rib;
  };

  mk.mount(blocks, css + extra, (root, width, height) => {
    const pick = (t) => {
      tab = t;
      mk.redraw();
    };
    if (mk.cramped(root, width, height, tab, pick, blocks)) return;
    if (height < 340 && width >= 560) {
      const row = mk.el("div", "mk-row");
      const rib = ribbon(height - 8);
      row.append(mk.tabs(tab, pick, true), rib);
      root.append(row);
      // A wrapped column of fields is as wide as its columns.
      for (const f of rib.querySelectorAll(".r-fields")) {
        const last = Math.max(...[...f.children].map((c) => c.getBoundingClientRect().right));
        // Measured in screen pixels; the interface size scales what a style's pixel is.
        const scale = f.firstElementChild.getBoundingClientRect().width / f.firstElementChild.offsetWidth || 1;
        f.style.width = `${Math.ceil((last - f.getBoundingClientRect().left) / scale) + 2}px`;
      }
      // What doesn't fit, and what never is a ribbon group, opens from a button.
      const more = mk.el("div", "r-more");
      const hidden = mk.ORDER[tab].filter((id) => !rib.querySelector(`[data-b="${id}"]`));
      rib.append(more);
      const buttonFor = (id) => {
        const b = mk.el("button", "", `${mk.TITLES[id]} ▾`);
        b.dataset.more = id;
        b.onclick = () => mk.popover(b, mk.block(blocks, id), mk.TITLES[id]);
        return b;
      };
      hidden.forEach((id) => more.append(buttonFor(id)));
      const overflows = () => [...more.children].some((c) => c.getBoundingClientRect().right > rib.getBoundingClientRect().right - 2);
      const groups = [...rib.querySelectorAll(".r-group")];
      while (overflows() && groups.length > 1) {
        const last = groups.pop();
        last.remove();
        more.prepend(buttonFor(last.dataset.b));
      }
    } else if (width >= 1000) {
      const cols = mk.el("div", "b-cols");
      cols.style.gridTemplateColumns = "minmax(0, 1.2fr) repeat(3, minmax(0, 1fr))";
      for (const id of mk.SCOPES) cols.append(scope(id, SUBS[id]));
      root.append(cols);
    } else if (width >= 560) {
      const cols = mk.el("div", "b-cols");
      cols.style.gridTemplateColumns = "repeat(2, minmax(0, 1fr))";
      const half = (now, ids, set) => {
        const tabs = mk.tabs(now, set, false);
        for (const b of tabs.children) b.classList.toggle("keep", ids.some((i) => mk.NAMES[i] === b.textContent));
        return scope(now, "", tabs);
      };
      const set = (t) => {
        if (t === "note" || t === "bar") tab = t;
        else other = t;
        mk.redraw();
      };
      cols.append(half(tab === "bar" ? "bar" : "note", ["note", "bar"], set), half(other, ["track", "song"], set));
      root.append(cols);
    } else {
      const one = mk.el("div", "b-one");
      if (tab === "note") one.innerHTML = blocks.crumbs;
      for (const id of mk.ORDER[tab]) one.append(mk.block(blocks, id));
      root.append(mk.tabs(tab, pick, false), one);
    }
  });
};
