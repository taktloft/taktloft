// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #726 mock-ups: what the three prototypes share. They replace the Edit panel's content
// with the harvested blocks (harvest.js) and lay them out again whenever the panel's size
// changes. Nothing here is wired to the song.

window.mk = {
  SCOPES: ["note", "bar", "track", "song"],
  NAMES: { note: "Note", bar: "Bar", track: "Track", song: "Song" },
  TITLES: {
    whammy: "Whammy bar", chord: "Chord", lyrics: "Lyrics", signature: "Signature and key", tempo: "Tempo",
    section: "Section", repeats: "Repeats and endings", marks: "Marks and jumps", groove: "Groove",
    meter: "Meter of this track", "track.info": "Track", "track.mix": "Level and pan", "track.sound": "Sound",
    "track.inserts": "Effects", "track.notation": "Notation", "track.tuning": "Tuning", "song.info": "Information",
    "song.tracks": "Tracks", "song.addTrack": "Add track", "song.master": "Master effects", page: "Page",
    headers: "Header and footer", notation: "Notation", actions: "Actions", durations: "Note values", voice: "Voice",
    strum: "Strum", dynamics: "Dynamics", effects: "Technique", pitch: "Pitch", details: "Bend", barActions: "Bar",
  },
  ORDER: {
    note: ["actions", "durations", "voice", "strum", "dynamics", "effects", "pitch", "details", "whammy", "chord", "lyrics"],
    bar: ["barActions", "signature", "tempo", "section", "repeats", "marks", "groove", "meter"],
    track: ["track.info", "track.mix", "track.sound", "track.inserts", "track.notation", "track.tuning"],
    song: ["song.info", "page", "headers", "notation", "song.tracks", "song.addTrack", "song.master"],
  },
  /** Groups that carry their own heading (the Note tab's tile groups). */
  TILES: ["actions", "durations", "voice", "strum", "dynamics", "effects", "pitch", "details", "barActions"],

  el(tag, cls, html) {
    const e = this.doc.createElement(tag);
    if (cls) e.className = cls;
    if (html !== undefined) e.innerHTML = html;
    return e;
  },

  /** The stylesheet section is one long list: cut it at its three headings. */
  prepare(blocks) {
    const holder = this.el("div", "", blocks.stylesheet);
    let at = null;
    for (const row of holder.querySelector(".stylesheet").children) {
      if (row.tagName === "H4") at = { Page: "page", "Header and footer": "headers", Notation: "notation" }[row.textContent];
      else if (at) blocks[at] = (blocks[at] ?? "") + row.outerHTML;
    }
    return blocks;
  },

  block(B, id, { title = true } = {}) {
    const s = this.el("section", "mk-block");
    s.dataset.b = id;
    if (title && !this.TILES.includes(id)) s.append(this.el("h3", "", this.TITLES[id] ?? id));
    const body = this.el("div", "mk-body section-body edit-fields", B[id] ?? "");
    if (this.TILES.includes(id)) body.className = "mk-body note-tab";
    s.append(body);
    return s;
  },

  tabs(active, pick, vertical) {
    const bar = this.el("div", `mk-tabs${vertical ? " mk-rail" : ""}`);
    for (const scope of this.SCOPES) {
      const b = this.el("button", scope === active ? "on" : "", this.NAMES[scope]);
      b.onclick = () => pick(scope);
      bar.append(b);
    }
    return bar;
  },

  /** Short and narrow (large interface sizes, zoom): a rail, and one column that scrolls. */
  cramped(root, width, height, tab, pick, blocks) {
    if (height >= 260 || width >= 560) return false;
    const row = this.el("div", "mk-row");
    const one = this.el("div", "mk-cramped");
    for (const id of this.ORDER[tab]) one.append(this.block(blocks, id));
    row.append(this.tabs(tab, pick, true), one);
    root.append(row);
    return true;
  },

  popover(anchor, content, title) {
    this.doc.querySelector(".mk-pop")?.remove();
    const pop = this.el("div", "mk-pop inspector");
    content.querySelector(":scope > h3")?.remove();
    content.querySelector(".palette-group > h2 > span:first-child")?.remove();
    if (title) pop.append(this.el("h3", "", title));
    pop.append(content);
    this.doc.body.append(pop);
    const a = anchor.getBoundingClientRect();
    const p = pop.getBoundingClientRect();
    const view = this.doc.defaultView;
    const below = a.bottom + 6 + p.height <= view.innerHeight;
    pop.style.left = `${Math.max(6, Math.min(a.left, view.innerWidth - p.width - 6))}px`;
    pop.style.top = `${Math.max(6, below ? a.bottom + 6 : a.top - p.height - 6)}px`;
  },

  mount(blocks, css, draw) {
    this.doc = document;
    const style = this.el("style", "", css);
    document.head.append(style);
    this.prepare(blocks);
    const host = document.querySelector(".inspector");
    host.classList.add("mk-host");
    let size = "";
    const run = () => {
      const r = host.getBoundingClientRect();
      const now = `${Math.round(r.width)}x${Math.round(r.height)}`;
      if (now === size || r.width === 0) return;
      size = now;
      document.querySelector(".mk-pop")?.remove();
      const root = this.el("div", "mk");
      host.replaceChildren(root);
      // Thresholds are in the app's own units: a panel at 200 % holds half as much.
      const zoom = Number(localStorage.getItem("uiSize") || 100) / 100;
      draw(root, r.width / zoom, r.height / zoom, zoom);
      root.dataset.size = now;
    };
    this.redraw = () => {
      size = "";
      run();
    };
    new ResizeObserver(run).observe(host);
    run();
  },
};
