// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 3 (#146, #143, #150): page setup, the stylesheet, chord diagrams. A a panel of its own
// beside the live pages, B a window with a preview, C straight on the page. The switches are
// a draft of the list, from knowledge/guitar-pro-feature-gap.md.

const STYLE_CSS = `
  .s-root { height: 100%; box-sizing: border-box; display: flex; flex-direction: column; background: var(--panel); color: var(--text); overflow: hidden; font-size: 13px; }
  .s-top, .s-end { display: flex; gap: 8px; align-items: center; padding: 10px 12px; flex: none; }
  .s-end { border-top: 1px solid var(--line); padding: 8px 12px; }
  .s-top label { flex: 1; display: flex; align-items: center; gap: 6px; min-width: 0; height: 30px; padding: 0 8px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--bg2); color: var(--muted); }
  .s-top input { flex: 1; border: 0 !important; background: none !important; padding: 0 !important; outline: none; color: var(--text); font: inherit; min-width: 0; }
  .s-mid { flex: 1; min-height: 0; display: flex; }
  .s-nav { flex: none; width: 116px; padding: 2px 8px 8px; display: flex; flex-direction: column; gap: 2px; overflow: auto; border-right: 1px solid var(--line); box-sizing: border-box; }
  .s-nav button { justify-content: flex-start; background: none; height: 30px; padding: 0 8px; color: var(--muted); white-space: nowrap; flex: none; }
  .s-nav button.on { background: var(--pressed); color: var(--primary-text); font-weight: 600; }
  .s-body { flex: 1; min-width: 0; overflow: auto; padding: 2px 14px 14px; }
  .s-body h3 { margin: 14px 0 6px; font-size: 11px; font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--faint); }
  .s-body h3:first-child { margin-top: 4px; }
  .s-row { display: flex; align-items: center; gap: 10px; min-height: 32px; }
  .s-row > span:first-child { flex: 1; min-width: 0; }
  .s-row select { max-width: 62%; min-width: 0; }
  .s-row.changed > span:first-child::after { content: ""; display: inline-block; width: 6px; height: 6px; margin-left: 7px; border-radius: 50%; background: var(--primary); vertical-align: 2px; }
  .s-num { width: 62px; text-align: right; }
  .s-switch { position: relative; flex: none; width: 32px; height: 18px; border-radius: 9px; background: var(--border-strong); opacity: .75; }
  .s-switch::after { content: ""; position: absolute; left: 2px; top: 2px; width: 14px; height: 14px; border-radius: 50%; background: #fff; }
  .s-switch.on { background: var(--primary); opacity: 1; }
  .s-switch.on::after { left: 16px; }
  .s-margins { display: grid; grid-template: "t t t" auto "l p r" auto "b b b" auto / auto 74px auto; gap: 6px 8px; justify-content: center; justify-items: center; align-items: center; margin: 8px 0; }
  .s-margins .sheet { grid-area: p; width: 74px; height: 98px; border: 1px solid var(--border-strong); background: var(--page); position: relative; border-radius: 2px; }
  .s-margins .sheet::after { content: ""; position: absolute; inset: 9px; border: 1px dashed var(--primary-line); }
  .s-hf { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .s-pics { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .s-pics button { height: auto; flex-direction: column; gap: 5px; padding: 8px 4px; border: 1px solid var(--line); font-size: 12px; white-space: normal; line-height: 1.2; }
  .s-pics button.on { background: var(--pressed); border-color: var(--pressed-border); color: var(--primary-text); font-weight: 600; }
  .s-pics svg { display: block; }
  .s-range { flex: 1; max-width: 130px; min-width: 40px; }
  .s-chips { display: flex; flex-wrap: wrap; gap: 5px; margin-top: 6px; }
  .s-font { display: flex; align-items: center; gap: 10px; min-height: 36px; border-bottom: 1px solid var(--line); }
  .s-font > span:first-child { flex: 1; }
  .s-font button { height: 26px; font-size: 12px; }
  .s-prev { flex: 1.1; min-width: 0; position: relative; background: var(--bg3); overflow: hidden; display: flex; justify-content: center; padding-top: 16px; }
  .s-hot { position: absolute; border: 5px solid var(--primary); border-radius: 10px; background: color-mix(in srgb, var(--primary) 10%, transparent); }
  .s-bar { position: absolute; left: 50%; bottom: 14px; transform: translateX(-50%); display: flex; flex-wrap: wrap; justify-content: center; gap: 6px; align-items: center; width: max-content; max-width: calc(100% - 16px); box-sizing: border-box; padding: 6px; border: 1px solid var(--line); border-radius: 12px; background: var(--bg1); box-shadow: 0 8px 24px -6px rgb(0 0 0 / .4); zoom: var(--ui-zoom); font-size: 13px; color: var(--text); }
  .s-bar button { height: 28px; }
  .s-guide { position: absolute; border: 0 dashed var(--primary); }
  .s-grip { position: absolute; background: var(--primary); border-radius: 8px; border: 3px solid #fff; }
  .s-tag { position: absolute; padding: 4px 14px; border-radius: 10px; background: #221c1b; color: #fff; font: 600 24px Inter, sans-serif; white-space: nowrap; }
  .s-edit { display: grid; gap: 8px; padding: 6px; }
`;

const sel = (options, on = 0) => `<select>${options.map((o, i) => `<option ${i === on ? "selected" : ""}>${o}</option>`).join("")}</select>`;
const rowOf = (label, control, changed) => `<div class="s-row ${changed ? "changed" : ""}"><span>${label}</span>${control}</div>`;
const sw = (label, on = true, changed = false) => rowOf(label, `<span class="s-switch ${on ? "on" : ""}" role="switch"></span>`, changed);
const num = (v) => `<input class="s-num" type="text" value="${v}">`;
const seg = (items, on) => `<span class="mk-seg">${items.map((t, i) => `<button class="${i === on ? "on" : ""}">${t}</button>`).join("")}</span>`;
const range = (v, text) => `<input class="s-range" type="range" value="${v}"><span style="width:48px;text-align:right">${text}</span>`;
const font = (label, name, style = "") => `<div class="s-font"><span style="${style}">${label}</span><button>${name}</button></div>`;

const diagram = (x, y, s) => `<g transform="translate(${x} ${y}) scale(${s})"><path d="M0 0h12M0 5h12M0 10h12M0 15h12M0 0v15M4 0v15M8 0v15M12 0v15"/><circle cx="4" cy="7" r="1.6" fill="currentColor"/><circle cx="8" cy="12" r="1.6" fill="currentColor"/></g>`;
const staff = (y) => `<path d="M4 ${y}h64M4 ${y + 3}h64M4 ${y + 6}h64M4 ${y + 9}h64" stroke-width=".7"/>`;
const pic = (inner) => `<svg viewBox="0 0 72 56" width="72" height="56" fill="none" stroke="currentColor" stroke-width=".6">${inner}</svg>`;

const BODY = {
  Page: () => `<h3>Paper</h3>${rowOf("Size", sel(["A4", "Letter", "A3", "A5", "Legal", "Tabloid", "Own size…"]))}${rowOf("Orientation", seg(["Portrait", "Landscape"], 0))}
    <h3>Margins (mm)</h3><div class="s-margins"><span style="grid-area:t">${num(15)}</span><span style="grid-area:l">${num(15)}</span><div class="sheet"></div><span style="grid-area:r">${num(15)}</span><span style="grid-area:b">${num(15)}</span></div>
    <h3>Title block, on page 1</h3>${sw("Title and subtitle")}${sw("Artist")}${sw("Words and music")}${sw("Tuning and capo")}
    <h3>Size of the music</h3>${rowOf("Staff height", range(45, "7 mm"))}`,
  "Header, footer": () => {
    const f = (v, a) => `<input type="text" value="${v}" style="text-align:${a};width:100%">`;
    return `<h3>Header</h3><div class="s-hf">${f("{title}", "left")}${f("", "center")}${f("{artist}", "right")}</div>
    <h3>Footer</h3><div class="s-hf">${f("{copyright}", "left")}${f("{page}/{pages}", "center")}${f("", "right")}</div>
    <h3>Insert at the text cursor</h3><div class="s-chips">${["Title", "Subtitle", "Artist", "Album", "Words", "Music", "Tabbed by", "Copyright", "Page", "Pages"].map((t) => `<button class="mk-chip">${t}</button>`).join("")}</div>
    ${sw("No header on page 1")}`;
  },
  Spacing: () => `<h3>Distances</h3>${rowOf("Between systems", range(50, "10 mm"))}${rowOf("Between tracks", range(40, "8 mm"))}${rowOf("Notation to tab", range(35, "6 mm"))}
    <h3>Systems</h3>${rowOf("Bars per system", sel(["As many as fit", "2", "3", "4", "5", "6"]))}${sw("Stretch the last system", false)}${sw("Spread systems over the page", false)}${sw("Leave out empty staves", false)}
    ${rowOf("Track names", sel(["First system", "Every system", "Never"]))}`,
  "Text, fonts": () => `<h3>Fonts</h3>${rowOf("All texts", sel(["Noto Sans", "Noto Serif"]))}<h3>Styles</h3>${font("Title", "Noto Sans 24 bold ▾", "font-size:18px;font-weight:700")}${font("Artist, words, music", "Noto Sans 11 ▾")}${font("Section names", "Noto Sans 11 bold ▾", "font-weight:700;color:var(--primary-text)")}${font("Tempo", "Noto Sans 10 bold ▾", "font-weight:700")}${font("Free text", "Noto Sans 10 italic ▾", "font-style:italic")}${font("Lyrics", "Noto Sans 10 ▾")}${font("Chord names", "Noto Sans 11 bold ▾", "font-weight:700")}${font("Tab numbers", "Noto Sans 9 ▾")}${font("Header and footer", "Noto Sans 8 ▾", "font-size:11px")}`,
  Chords: () => `<h3>Where</h3><div class="s-pics"><button class="on">${pic(diagram(10, 4, 1.1) + diagram(42, 4, 1.1) + staff(34))}Above the score</button><button>${pic([4, 21, 38, 55].map((x) => diagram(x, 2, 0.9)).join("") + staff(26) + staff(42))}List on page 1</button><button>${pic([4, 21, 38, 55].map((x) => diagram(x, 1, 0.7)).join("") + diagram(10, 20, 0.9) + diagram(42, 20, 0.9) + staff(40))}Both</button></div>
    <h3>Size</h3>${rowOf("Above the score", seg(["S", "M", "L"], 1))}${rowOf("In the list", seg(["S", "M", "L"], 2), true)}
    <h3>Style</h3>${sw("Diagrams")}${sw("Chord names")}${sw("Finger numbers", false)}${sw("Open and muted strings (o, x)")}${rowOf("Frets shown", sel(["4", "5", "6"]))}${rowOf("Repeated chord", sel(["Every time", "Name only", "Leave out"], 1), true)}`,
  Notation: () => `<h3>Bars and signatures</h3>${rowOf("Bar numbers", sel(["Every bar", "Start of a system", "Every 5 bars", "None"], 1), true)}${sw("C for 4/4", false)}${sw("Courtesy signatures at a line's end")}${sw("Courtesy accidentals")}${sw("Section names in a frame", false)}
    <h3>Rhythm</h3>${sw("Rhythm in tab under standard notation")}${sw("Rests in tab")}${sw("Beams over rests", false)}${sw("Flat beams", false)}${sw("Triplet feel mark")}
    <h3>Marks above and below</h3>${sw("Tempo")}${sw("Dynamics", false, true)}${sw("Hairpins")}${sw("Free text")}${sw("Lyrics")}${sw("Pick strokes")}
    <h3>Techniques</h3>${sw("H and P over legato")}${sw("sl. over slides", false)}${sw("Real pitch of bends", false)}${sw("Real pitch of harmonics", false)}${rowOf("Palm mute, let ring", sel(["Text and line", "Text only"]))}${sw("Ghost notes in brackets")}${rowOf("Fretting hand", sel(["1 2 3 4 T", "1 2 3 4 P", "i m a c p"]))}${rowOf("Picking hand", sel(["p i m a c", "p i m a e", "T 1 2 3 4"]))}
    <h3>Tab</h3>${sw("TAB clef")}${sw("Tuning before the first system", false)}${sw("Notes held over a bar in brackets")}${sw("Stems in tab alone")}`,
};
const NAV = Object.keys(BODY);
const nav = (on) => `<div class="s-nav">${NAV.map((n) => `<button class="${n === on ? "on" : ""}">${n}</button>`).join("")}</div>`;
const search = (v = "") => `<label>${window.mk.ICONS.search}<input type="text" value="${v}" placeholder="Search page and style"></label>`;
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const FOUND = () => `<h3>Notation › Bars and signatures</h3>${rowOf("<b>Bar numb</b>ers", sel(["Start of a system"]), true)}<h3>Text, fonts › Styles</h3>${font("<b>Bar numb</b>ers", "Noto Sans 8 ▾")}`;

function room(keepEdit = false) {
  if (document.body.hasAttribute("data-compact")) return;
  for (const id of ["overview", "mixer", ...(keepEdit ? [] : ["inspector"])]) window.taktloft.dock.hide(id);
}

/** The live pages behind the panel. */
function livePages(dark, { extra = "", width, opts = {} } = {}) {
  const host = window.mk.$("#score").parentElement.getBoundingClientRect();
  window.mk.$("#page-view")?.setAttribute("aria-pressed", "true");
  const w = width ?? Math.min(780, Math.max(260, host.width - 48));
  return window.mk.overScore(`<div class="mk-pages vertical">${window.mk.paper(0, w, { dark, extra, ...opts })}${window.mk.paper(1, w, { dark })}</div>`);
}

const STATES = {
  async a(state, dark) {
    const cat = { page: "Page", notation: "Notation", chords: "Chords", search: "" }[state];
    room();
    window.taktloft.dock.show("settings", true);
    await pause(500);
    if (!document.body.hasAttribute("data-compact")) {
      window.taktloft.dock.moveTo("settings", "right");
      await pause(400);
      const small = innerWidth < 1000;
      window.taktloft.dock.api.getPanel("settings").group.api.setSize({ width: small ? 330 : 430 });
      await pause(500);
      for (const t of document.querySelectorAll(".dv-default-tab-content, .dv-tab *")) if (t.children.length === 0 && t.textContent === "Settings") t.textContent = "Page and style";
    }
    const host = window.mk.$(".settings");
    const w = host.getBoundingClientRect().width / window.mk.zoom();
    const h = host.getBoundingClientRect().height / window.mk.zoom();
    const narrow = w < 400;
    const low = h < 240;
    const pick = `<select style="max-width:130px">${NAV.map((n) => `<option ${n === cat ? "selected" : ""}>${n}</option>`).join("")}</select>`;
    const root = window.mk.el(`<div class="s-root mk-panel"><div class="s-top" ${low ? 'style="padding:4px 10px"' : ""}>${narrow ? pick : ""}${search(state === "search" ? "bar numb" : "")}${low ? `<button title="Defaults">⋯</button>` : ""}</div>
      <div class="s-mid">${narrow ? "" : nav(cat)}<div class="s-body">${state === "search" ? FOUND() : BODY[cat]()}</div></div>
      ${low ? "" : '<div class="s-end"><button>My default ▾</button><span class="mk-spacer"></span><button>Reset all</button></div>'}</div>`);
    host.replaceWith(root);
    livePages(dark);
  },

  async b(state, dark) {
    room(true);
    await pause(400);
    const cat = state === "page" ? "Page" : "Notation";
    const wide = innerWidth / window.mk.zoom() > 760;
    const mid = innerWidth / window.mk.zoom() > 440;
    const hot = state === "page" ? '<div class="s-hot" style="left:60px;top:54px;width:1170px;height:120px"></div>' : '<div class="s-hot" style="left:66px;top:250px;width:34px;height:40px"></div>';
    const l = window.mk.dialog(`<div class="s-root mk-panel"><div class="s-top"><b style="font-size:16px;white-space:nowrap">Page and style</b>${wide ? '<span class="mk-spacer"></span>' : ""}${mid ? `<span style="flex:0 1 ${wide ? 240 : 170}px;display:flex;min-width:0">${search()}</span>` : ""}${wide ? "" : `<span class="mk-spacer"></span>${seg(["Settings", "Preview"], 0)}`}</div>
      <div class="s-mid" style="border-top:1px solid var(--line)">${mid ? nav(cat) : ""}${wide ? `<div class="s-prev">${window.mk.paper(0, Math.min(440, Math.min(1080, innerWidth / window.mk.zoom() - 12) - 116 - (wide && innerWidth / window.mk.zoom() < 900 ? 300 : 340) - 28), { dark: false, extra: hot })}</div>` : ""}<div class="s-body" style="${wide ? `flex:0 0 ${innerWidth / window.mk.zoom() < 900 ? 300 : 340}px` : ""}">${mid ? "" : `<div class="s-row">${sel(NAV)}</div>`}${BODY[cat]()}</div></div>
      <div class="s-end"><button>My default ▾</button><span class="mk-spacer"></span><button>Cancel</button><button class="mk-primary">Apply</button></div></div>`, { width: 1080, height: 720 });
    l.querySelector(".s-root").style.width = "100%";
  },

  async c(state, dark) {
    room();
    await pause(500);
    const mk = window.mk;
    const low = innerWidth / mk.zoom() < 560;
    const extra = {
      tempo: '<div class="s-hot" id="hot" style="left:128px;top:196px;width:96px;height:38px"></div>',
      header: '<div class="s-hot" id="hot" style="left:60px;top:54px;width:1170px;height:120px"></div>',
      margins: `<div class="s-guide" style="left:70px;top:0;bottom:0;border-left-width:3px"></div><div class="s-guide" style="right:70px;top:0;bottom:0;border-left-width:3px"></div><div class="s-guide" style="top:64px;left:0;right:0;border-top-width:3px"></div>
        <div class="s-grip" style="left:61px;top:600px;width:18px;height:60px"></div><div class="s-grip" style="right:61px;top:600px;width:18px;height:60px"></div><div class="s-grip" style="left:610px;top:55px;width:60px;height:18px"></div>
        <div class="s-tag" style="left:92px;top:608px">15 mm</div><div class="s-guide" style="left:70px;right:70px;top:965px;border-top-width:3px"></div><div class="s-grip" id="hot" style="left:610px;top:956px;width:60px;height:18px"></div><div class="s-tag" style="left:690px;top:944px">Between systems: 12 mm</div>`,
    }[state];
    const cover = livePages(dark, { extra });
    cover.append(mk.el(`<div class="s-bar">${low ? "" : '<b style="padding:0 6px">Click anything on the page</b>'}<button>Paper: A4 ▾</button><button>Hidden (2) ▾</button>${low ? "" : "<button>All settings…</button><button>My default ▾</button>"}<button class="mk-primary">Done</button></div>`));
    const hot = cover.querySelector("#hot");
    await pause(100);
    if (state === "tempo") mk.pop(hot, `<div class="s-edit"><b>Tempo marks</b>${sw("Show")}${rowOf("Text", '<button style="height:26px">Noto Sans 10 bold ▾</button>')}${rowOf("Distance", range(40, "4 mm"))}<p class="mk-hint">For every tempo mark in the song.</p></div>`, { align: "left", width: 280 });
    if (state === "header") mk.pop(hot, `<div class="s-edit"><b>Title block</b><div class="s-chips" style="margin:0">${["Title ✓", "Subtitle", "Artist ✓", "Words", "Music", "Tuning", "Own text"].map((t) => `<button class="mk-chip ${t.includes("✓") ? "mk-on" : ""}">${t}</button>`).join("")}</div><p class="mk-hint">Click a text on the page to change it. Drag it to the left, middle or right.</p></div>`, { align: "left", width: 320 });
  },
};

window.mkShow = async (variant, state, dark) => {
  window.mk.style(STYLE_CSS);
  await STATES[variant](state, dark);
};
