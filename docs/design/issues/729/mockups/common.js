// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #729 mock-ups: what the four sets share. Layers over the real app (at the interface
// size), menus, dialogs, icons, and paper pages made of pictures of the demo song's real score
// (`window.mkScores`, taken by render.mjs). Nothing here is wired to the song.

const svg = (inner, w = 24, extra = "") =>
  `<svg class="icon" viewBox="0 0 24 24" width="${w}" height="${w}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" ${extra}>${inner}</svg>`;

window.mk = {
  zoom: () => Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1,
  $: (q) => document.querySelector(q),
  el(html) {
    const t = document.createElement("template");
    t.innerHTML = html.trim();
    return t.content.firstElementChild;
  },
  style(css) {
    document.head.append(this.el(`<style>${css}</style>`));
  },

  ICONS: {
    line: svg('<path d="M2 9h20M2 15h20"/><path d="M7 9v6M13 9v6M19 9v6"/>', 18),
    scroll: svg('<path d="M4 4h16M4 9h16M4 14h16M4 19h16"/>', 18),
    vertical: svg('<rect x="6" y="2" width="12" height="9" rx="1"/><rect x="6" y="14" width="12" height="9" rx="1"/>', 18),
    horizontal: svg('<rect x="1.5" y="5" width="9" height="13" rx="1"/><rect x="13.5" y="5" width="9" height="13" rx="1"/>', 18),
    grid: svg('<rect x="3" y="2" width="7" height="9" rx="1"/><rect x="14" y="2" width="7" height="9" rx="1"/><rect x="3" y="14" width="7" height="9" rx="1"/><rect x="14" y="14" width="7" height="9" rx="1"/>', 18),
    pages: svg('<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v5h6"/>', 18),
    down: svg('<path d="m6 9 6 6 6-6"/>', 14),
    right: svg('<path d="m9 18 6-6-6-6"/>', 14),
    x: svg('<path d="M18 6 6 18M6 6l12 12"/>', 16),
    search: svg('<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>', 16),
    print: svg('<path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2"/><path d="M6 9V3h12v6"/><rect x="6" y="14" width="12" height="8" rx="1"/>', 18),
    export: svg('<path d="M12 15V3M7 8l5-5 5 5"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>', 18),
    audio: svg('<path d="M3 10v4M7.5 6v12M12 3v18M16.5 7v10M21 10v4"/>', 18),
    midi: svg('<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M8 4v9M12.5 4v9M17 4v9M8 13v7M17 13v7"/>', 18),
    notes: svg('<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>', 18),
    guitar: svg('<path d="m12 12 7-7M17 3l4 4"/><circle cx="8.5" cy="15.5" r="6"/><circle cx="8.5" cy="15.5" r="1.5"/>', 18),
    file: svg('<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v5h6"/><path d="M8 13h8M8 17h5"/>', 18),
    drop: svg('<path d="M12 3v12M7 10l5 5 5-5"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>', 40),
  },

  /** A layer over everything, in the interface's own units. */
  layer(html, cls = "") {
    const l = this.el(`<div class="mk-layer ${cls}">${html}</div>`);
    document.body.append(l);
    return l;
  },

  /** A menu or popover at a control, kept inside the window (it scrolls when it must). */
  pop(anchor, html, { width, align = "right", cls = "", above = false } = {}) {
    const z = this.zoom();
    const a = anchor.getBoundingClientRect ? anchor.getBoundingClientRect() : anchor;
    const p = this.el(`<div class="mk-pop ${cls}">${html}</div>`);
    if (width) p.style.width = `${Math.min(width, innerWidth / z - 12)}px`;
    document.body.append(p);
    const r = p.getBoundingClientRect();
    const below = innerHeight - a.bottom - 10;
    let top = a.bottom + 4;
    if (above) top = Math.max(6, a.top - r.height - 6);
    else if (r.height > below) top = Math.max(6, innerHeight - r.height - 6);
    const left = align === "right" ? a.right - r.width : a.left;
    p.style.left = `${Math.max(6, Math.min(left, innerWidth - r.width - 6)) / z}px`;
    p.style.top = `${top / z}px`;
    p.style.maxHeight = `${(innerHeight - top - 6) / z}px`;
    return p;
  },

  dialog(html, { width, height, cls = "" }) {
    const z = this.zoom();
    const w = Math.min(width, innerWidth / z - 12);
    const h = height ? `height:${Math.min(height, innerHeight / z - 12)}px;` : "";
    const l = this.layer(`<div class="mk-dialog ${cls}" style="width:${w}px;${h}max-height:${innerHeight / z - 12}px">${html}</div>`, "mk-backdrop");
    l.dataset.narrow = String(w < 560);
    l.dataset.short = String(innerHeight / z < 480);
    return l;
  },

  /** Covers the score with something (the paper pages). */
  overScore(html, cls = "") {
    const host = this.$("#score").parentElement;
    const cover = this.el(`<div class="mk-over ${cls}">${html}</div>`);
    host.append(cover);
    return cover;
  },

  PAGE: { w: 1290, h: 1824 },
  pageCount: (kind) => Math.ceil(window.mkScores[kind].count / (kind === "part" ? 4 : 2)),
  /** One paper page, `width` px wide. `kind`: "full" (all tracks) or "part" (Guitar 1). */
  paper(n, width, { kind = "full", dark = false, title = {}, extra = "", landscape = false } = {}) {
    const s = window.mkScores[`${kind}${dark ? "-dark" : ""}`];
    // A part has the larger staff: fewer picture pixels over the same paper.
    const k = 1150 / s.width;
    const per = kind === "part" ? 4 : 2;
    const rows = [];
    for (let i = n * per; i < Math.min(s.count, (n + 1) * per); i++) {
      rows.push(`<div class="mk-system" style="height:${s.pitch * k}px;background:url(${s.img}) 0 ${-(s.top + i * s.pitch) * k}px / ${s.full * k}px auto"></div>`);
    }
    const t = { title: "Demo", artist: "Taktloft", left: kind === "part" ? "Guitar 1" : "", ...title };
    const head = n === 0 ? `<div class="mk-title"><b>${t.title}</b><span>${t.left}</span><span>${t.artist}</span></div>` : `<div class="mk-running"><span>${t.title}</span><span>${t.artist}</span></div>`;
    const h = landscape ? 900 : this.PAGE.h;
    return `<div class="mk-paper${dark ? " dark" : ""}" style="zoom:${width / this.PAGE.w};height:${h}px" data-page="${n + 1}">${head}<div class="mk-systems">${rows.join("")}</div><div class="mk-foot">${n + 1}/${this.pageCount(kind)}</div>${extra}</div>`;
  },

  /** The mark of a triplet feel or a groove: a pair of notes = how it is played. */
  feel(kind, height = 22) {
    const head = (x) => `<ellipse cx="${x}" cy="25" rx="4.2" ry="3" transform="rotate(-20 ${x} 25)" fill="currentColor" stroke="none"/><path d="M${x + 3.6} 24V7"/>`;
    const dot = (x) => `<circle cx="${x + 7.5}" cy="25" r="1.3" fill="currentColor" stroke="none"/>`;
    const beam = (a, b, y) => `<path d="M${a} ${y}H${b}" stroke-width="3"/>`;
    const pair = (x, beams) => head(x) + head(x + 14) + Array.from({ length: beams }, (_, i) => beam(x + 3, x + 18.2, 8 + i * 4.5)).join("");
    const three = (x) => `<path d="M${x - 2} 4V1h7M${x + 14} 1h7v3" stroke-width="1"/><text x="${x + 9.5}" y="5" font-size="8" font-style="italic" text-anchor="middle" fill="currentColor" stroke="none">3</text>`;
    const flag = (x, n) => Array.from({ length: n }, (_, i) => `<path d="M${x + 3.6} ${7 + i * 4.5}c1 4 6 4 4 9" />`).join("");
    const right = {
      triplet8th: head(46) + head(60) + flag(60, 1) + three(46),
      triplet16th: pair(46, 1) + beam(56, 64.2, 12.5) + three(46),
      dotted8th: pair(46, 1) + dot(46) + beam(57, 64.2, 12.5),
      dotted16th: pair(46, 2) + dot(46) + beam(57, 64.2, 17),
      scottish8th: pair(46, 1) + dot(60) + beam(49, 56, 12.5),
      scottish16th: pair(46, 2) + dot(60) + beam(49, 56, 17),
    }[kind];
    const left = pair(6, kind.endsWith("16th") ? 2 : 1);
    return `<svg class="mk-feel" viewBox="0 0 76 30" height="${height}" width="${(height * 76) / 30}" fill="none" stroke="currentColor" stroke-width="1.3">${left}<path d="M32 17h7M32 21h7"/>${right}</svg>`;
  },
};
