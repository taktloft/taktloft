// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Mock-up C, "Detail follows space": no tabs. Four lanes, Note, Bar, Track and Song, are
// always there. Each setting has up to three forms: a chip with its value (a click opens its
// controls in place), its most used tiles, and its full controls. Every setting starts as a
// chip; then, in order of use, each takes the next larger form that still fits without
// scrolling.

window.mkVariant = (blocks, css) => {
  const mk = window.mk;
  const extra = `
    .c { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden auto; }
    .lane { display: flex; align-items: flex-start; gap: 8px; padding: 3px 10px; border-bottom: 1px solid var(--border); }
    .lane-name { flex: none; width: 76px; padding-top: 4px; font-size: 11px; font-weight: 700; letter-spacing: .06em; text-transform: uppercase; }
    .lane-name small { display: block; font-weight: 500; letter-spacing: 0; text-transform: none; color: var(--faint); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .lane-items { flex: 1; min-width: 0; display: flex; flex-wrap: wrap; align-items: flex-start; gap: 4px 6px; }
    .c.stack .lane { flex-direction: column; gap: 4px; padding-block: 6px; }
    .c.stack .lane-name { width: 100%; padding: 0; }
    .c.stack .lane-name small { display: inline; margin-left: 6px; }
    .c.stack .lane-items { flex: none; width: 100%; }
    .c.mini .lane-name { width: 46px; }
    .c.mini .lane-name small { display: none; }
    .chip { height: 27px; padding: 0 8px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg2); color: var(--text); font-size: 12px; white-space: nowrap; max-width: 100%; overflow: hidden; }
    .chip em { font-style: normal; color: var(--muted); margin-right: 5px; }
    .chip b { font-weight: 600; }
    .item .palette-group h2 { display: none; }
    .item.as-tiles .palette-toolbar { grid-template-columns: repeat(var(--n), var(--w)) !important; }
    .item.as-tiles .palette-button { height: 27px; grid-column: auto !important; }
    .item .mk-block { padding: 0; }
    .item.as-full { width: 290px; padding: 4px 8px 8px; border: 1px solid var(--border); border-radius: var(--radius); box-sizing: border-box; }
    .item.as-full > .mk-block > h3 { margin: 2px 0 6px; }
    .item.as-full .palette-group h2 { display: flex; margin-bottom: 4px; }
    .c.stack .item.as-full { width: 100%; }`;

  // [block, label, value, rank, tiles: [how many, tile width]]; the demo song's first beat.
  const LANES = {
    note: ["Guitar 1 · beat 1", [["durations", "Value", "♪ 8th", 1, [7, 28]], ["dynamics", "Dynamic", "𝆐𝆑 mf", 3, [8, 30]],
      ["effects", "Technique", "none", 2, [8, 66]], ["voice", "Voice", "1", 6, [4, 26]], ["strum", "Strum", "none", 9],
      ["pitch", "Pitch", "2 2 0", 10], ["actions", "Beat", "+ −", 8, [5, 52]], ["details", "Bend", "none", 14],
      ["whammy", "Whammy", "none", 30], ["chord", "Chord", "E5", 12], ["lyrics", "Lyrics", "none", 31]]],
    bar: ["1 of 33", [["signature", "Time · key", "4/4 · E minor", 4], ["tempo", "Tempo", "112", 5], ["section", "Section", "A Intro", 15],
      ["repeats", "Repeats", "none", 16], ["marks", "Marks", "none", 17], ["groove", "Groove", "none", 32],
      ["meter", "Meter", "song's", 33], ["barActions", "Bar", "insert…", 11, [3, 56]]]],
    track: ["Guitar 1", [["track.mix", "Level", "0.0 dB · centre", 7], ["track.sound", "Sound", "Taktloft Guitar", 13],
      ["track.tuning", "Tuning", "E A D G B E", 18], ["track.notation", "Notation", "Staff + Tab", 19],
      ["track.inserts", "Effects", "none", 20], ["track.info", "Track", "Guitar 1", 21]]],
    song: ["Demo", [["song.info", "Title", "Demo · Taktloft", 22], ["page", "Page", "A4 · 15 mm", 23],
      ["headers", "Header, footer", "© · page", 24], ["notation", "Shown", "bar numbers", 25], ["song.tracks", "Tracks", "4", 26],
      ["song.master", "Master", "no effects", 27], ["song.addTrack", "Track", "Add…", 28]]],
  };

  const form = (item, kind) => {
    const [id, label, value, , tiles] = item.spec;
    item.kind = kind;
    item.node.removeAttribute("style");
    item.node.className = `item ${kind}`;
    if (kind === "as-chip") {
      const b = mk.el("button", "chip", `<em>${label}</em><b>${value}</b>`);
      b.onclick = () => mk.popover(b, mk.block(blocks, id), mk.TITLES[id] ?? label);
      item.node.replaceChildren(b);
      return;
    }
    const block = mk.block(blocks, id);
    if (kind === "as-tiles") {
      block.querySelector("h2")?.remove();
      block.querySelectorAll(".palette-toolbar").forEach((t, i) => i > 0 && t.remove());
      [...block.querySelectorAll(".palette-button")].slice(tiles[0]).forEach((b) => b.remove());
      item.node.style.setProperty("--n", tiles[0]);
      item.node.style.setProperty("--w", `${tiles[1]}px`);
      const more = mk.el("button", "chip", "▾");
      more.title = label;
      more.onclick = () => mk.popover(more, mk.block(blocks, id), label);
      item.node.style.display = "flex";
      item.node.style.gap = "3px";
      item.node.replaceChildren(block, more);
      return;
    }
    item.node.replaceChildren(block);
  };

  mk.mount(blocks, css + extra, (root, width) => {
    const c = mk.el("div", `c${width < 420 ? " stack" : width < 700 ? " mini" : ""}`);
    root.append(c);
    const items = [];
    for (const scope of mk.SCOPES) {
      const [context, specs] = LANES[scope];
      const lane = mk.el("div", "lane");
      lane.dataset.scope = scope;
      const list = mk.el("div", "lane-items");
      lane.append(mk.el("div", "lane-name", `${mk.NAMES[scope]}<small>${context}</small>`), list);
      for (const spec of specs) {
        const item = { spec, node: mk.el("div", "item") };
        list.append(item.node);
        form(item, "as-chip");
        items.push(item);
      }
      c.append(lane);
    }
    // The most used never hide: a narrow column keeps the note's controls as today (and
    // scrolls), anywhere else note value, technique and dynamic are at least tiles.
    for (const item of items) {
      const rank = item.spec[3];
      if (width < 420 && items.indexOf(item) < LANES.note[1].length && rank <= 10) form(item, "as-full");
      else if (rank <= 3) form(item, "as-tiles");
    }
    const fits = () => c.scrollHeight <= c.clientHeight + 1 && c.scrollWidth <= c.clientWidth + 1;
    const ranked = [...items].sort((a, b) => a.spec[3] - b.spec[3]);
    for (const kind of ["as-tiles", "as-full"]) {
      if (width < 420) break;
      for (const item of ranked) {
        if ((kind === "as-tiles" && !item.spec[4]) || item.kind === "as-full" || item.kind === kind) continue;
        const before = item.kind;
        form(item, kind);
        if (!fits()) {
          form(item, before);
        }
      }
    }
  });
};
