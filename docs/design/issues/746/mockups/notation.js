// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 2 (#205, #728 and M06's notation issues): the Edit panel with real music symbols.
// A everything visible as small signs, B one row per topic with the rest behind an arrow,
// C the panel shows only what the selection has, and new signs are typed at the cursor, D is B
// with more signs in view: the most used first, only the rare ones behind the arrow.

window.mk.style(`
  .n-root { container-type: inline-size; padding: 0 10px 14px; color: var(--text); }
  .inspector:not([data-shape="column"]) .n-root { flex: 1; min-width: 0; height: 100%; box-sizing: border-box; overflow: auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(min(225px, 100%), 1fr)); gap: 0 16px; align-content: start; }
  .inspector:not([data-shape="column"]) .n-root > .edit-crumbs { grid-column: 1 / -1; }
  .inspector:not([data-shape="column"]) .n-d > .n-tiles { grid-column: 1 / -1; }
  .n-group { padding-top: 9px; }
  .n-group > h2 { display: flex; justify-content: space-between; margin: 0 0 5px; font-size: 11px; font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--faint); }
  .n-tiles { display: grid; grid-template-columns: repeat(var(--n, 7), minmax(0, 1fr)); gap: 4px; }
  .n-tiles button, .n-with > button { white-space: nowrap; display: flex; align-items: center; justify-content: center; min-width: 0; height: 30px; padding: 0 2px; border: 1px solid transparent; border-radius: 6px; background: var(--bg2); color: var(--text); font-size: 12px; overflow: hidden; }
  .n-tiles button.on { border-color: var(--primary-line); background: var(--primary-soft); color: var(--primary-text); }
  .n-tiles button.more { background: none; color: var(--muted); }
  .n-tiles button.more.open { background: var(--pressed); color: var(--primary-text); }
  .n-tiles button.tall { height: 46px; }
  .n-tiles .icon { width: 15px; height: 15px; }
  .n-word { font: italic 600 11.5px "Noto Sans", Inter, sans-serif; letter-spacing: -.02em; white-space: nowrap; }
  .n-pair { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .n-list { display: grid; grid-template-columns: 1fr 1fr; gap: 2px; }
  @media (max-width: 380px) { .n-tiles button { font-size: 11px; letter-spacing: -.03em; } .n-list { grid-template-columns: 1fr; } }
  .n-list button { display: flex; align-items: center; gap: 8px; height: 32px; min-width: 0; padding: 0 8px 0 0; background: none; font-size: 12.5px; text-align: left; justify-content: flex-start; white-space: nowrap; }
  .n-list button > span:first-child { flex: none; width: 38px; display: flex; justify-content: center; }
  .n-list button.on { background: var(--pressed); color: var(--primary-text); }
  .n-line { display: flex; align-items: center; gap: 6px; padding: 4px 8px; flex-wrap: wrap; }
  .n-line input, .n-root input:not([type="checkbox"]) { box-sizing: border-box; height: 28px; min-width: 0; padding: 0 6px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg2); color: var(--text); font: inherit; }
  .n-two { width: 44px; text-align: center; }
  .n-f { display: flex; align-items: center; gap: 6px; min-height: 32px; }
  .n-f > span:first-child { flex: 0 0 74px; color: var(--muted); }
  .n-f > input[type="text"] { flex: 1; }
  .n-f > input.n-two { flex: 0 0 52px; }
  .n-f > select { flex: 1; min-width: 0; }
  .n-check { display: flex; align-items: center; gap: 7px; min-height: 26px; }
  .n-check input { accent-color: var(--primary); width: 15px; height: 15px; margin: 0; }
  .n-fold { display: flex; justify-content: space-between; padding: 7px 0; border-top: 1px solid var(--line); font-weight: 500; }
  .n-fold b { font-weight: 500; } .n-fold b::before { content: "▸ "; color: var(--muted); } .n-fold span { color: var(--muted); }
  .n-staff { position: relative; display: flex; align-items: center; justify-content: center; gap: 5px; width: 100%; height: 100%; background: repeating-linear-gradient(var(--border-strong) 0 1px, transparent 1px 6px) center / 100% 25px no-repeat; }
  .n-has { display: grid; gap: 4px; }
  .n-has > div { display: flex; align-items: center; gap: 9px; min-height: 34px; padding: 0 4px 0 8px; border-radius: 7px; background: var(--bg2); }
  .n-has > div > .s { flex: 0 0 34px; display: flex; justify-content: center; }
  .n-has > div > .t { flex: 1; min-width: 0; }
  .n-has select { height: 26px; }
  .n-x { width: 24px; min-width: 24px; height: 24px; padding: 0; background: none; color: var(--muted); }
  .n-add { display: flex; align-items: center; gap: 8px; width: 100%; height: 36px; margin-top: 10px; padding: 0 10px; border: 1px dashed var(--border-strong); border-radius: 8px; background: none; color: var(--muted); font: inherit; }
  .n-add kbd, .n-key { margin-left: auto; padding: 0 5px; border: 1px solid var(--border); border-bottom-width: 2px; border-radius: 4px; font: 500 10.5px/16px Inter; color: var(--muted); }
  .n-find { display: flex; align-items: center; gap: 7px; padding: 4px 8px 8px; border-bottom: 1px solid var(--line); margin-bottom: 4px; }
  .n-find input { flex: 1; border: 0 !important; background: none !important; font-size: 15px !important; outline: 0; }
  .n-find + .n-list { grid-template-columns: 1fr; }
`);

const line = (inner, w = 24, h = 18) => `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">${inner}</svg>`;
const word = (t) => `<span class="n-word">${t}</span>`;
const small = (t, x, y, size = 8) => `<text x="${x}" y="${y}" font-size="${size}" font-family="Noto Sans" font-weight="600" text-anchor="middle" fill="currentColor" stroke="none">${t}</text>`;
const S = {
  whole: () => sign(0xe1d2, 24), half: () => sign(0xe1d3, 22), quarter: () => sign(0xe1d5, 22), eighth: () => sign(0xe1d7, 22),
  n16: () => sign(0xe1d9, 22), n32: () => sign(0xe1db, 20), n64: () => sign(0xe1dd, 17),
  dot: () => sign(0xe1e7, 44), dots: () => sign([0xe1e7, 0xe1e7], 38), rest: () => sign(0xe4e5, 22),
  tie: () => line('<path d="M3 7c5 7 13 7 18 0"/>'), slash: () => sign(0xe101, 24),
  t: (n) => line(`<path d="M2 12V7h5M22 12V7h-5"/>${small(n, 12, 11, 11)}`),
  own: () => line(`<path d="M2 12V7h3M26 12V7h-3"/>${small("7:4", 14, 11, 10)}`, 28),
  nest: () => line(`<path d="M2 7V3h8M26 7V3h-8"/>${small("5", 14, 6.5, 8)}<path d="M7 16v-4h4M21 16v-4h-4"/>${small("3", 14, 15.5, 8)}`, 28),
  down: () => sign(0xe610, 28), up: () => sign(0xe612, 28),
  brushDown: () => line('<path d="M12 2v14M8 12l4 4 4-4"/>'), brushUp: () => line('<path d="M12 16V2M8 6l4-4 4 4"/>'),
  arpDown: () => line('<path d="M12 1c-4 2 4 3 0 5s4 3 0 5v4M9 13l3 3 3-3"/>'), arpUp: () => line('<path d="M12 17c-4-2 4-3 0-5s4-3 0-5V3M9 5l3-3 3 3"/>'),
  rasg: () => word("rasg."), dyn: (c) => sign(c, 20),
  cresc: () => line('<path d="M22 4 2 9l20 5"/>'), dim: () => line('<path d="M2 4l20 5-20 5"/>'),
  pm: () => word("P.M."), ring: () => `<span class="n-word" style="font-size:10px">let ring</span>`, stop: () => line('<path d="M2 9h12M17 5v8" stroke-dasharray="3 3"/><path d="M17 4v10"/>'),
  dead: () => sign(0xe0a9, 34), ghost: () => `<span style="font:600 13px Noto Sans">(5)</span>`,
  hp: () => line(`<path d="M3 15c5-7 13-7 18 0"/>${small("H", 12, 7, 9)}`), slide: () => line('<path d="M4 14 20 4"/>'), legSlide: () => line('<path d="M5 16 19 9M4 7c5-6 11-6 16-1"/>'),
  legato: () => line('<path d="M2 13c7-10 17-10 24 0"/><circle cx="4" cy="16" r="1" fill="currentColor"/><circle cx="14" cy="16" r="1" fill="currentColor"/><circle cx="24" cy="16" r="1" fill="currentColor"/>', 28),
  bend: () => line(`<path d="M4 16c8 0 11-4 11-11M12 8l3-4 3 4"/>${small("1", 21, 10, 9)}`), pre: () => line(`<path d="M9 16V4M6 7l3-4 3 4"/>${small("1", 17, 10, 9)}`), release: () => line('<path d="M3 4c9 0 13 4 13 11M13 12l3 4 3-4"/>'),
  vib: () => sign([0xeab2, 0xeab2], 46), wide: () => sign([0xeab3, 0xeab3], 40),
  accent: () => sign(0xe4a0, 32), heavy: () => sign(0xe4ac, 30), stacc: () => sign(0xe4a2, 48), ten: () => sign(0xe4a4, 26),
  harm: () => sign(0xe0db, 32), pinch: () => word("P.H."), art: () => word("A.H."), trem: () => sign(0xe222, 22), trill: () => sign(0xe566, 22), tap: () => word("T"),
  whammy: () => line('<path d="M3 4h4l5 10 5-10h4"/>'), dip: () => line('<path d="M3 4h6l3 8 3-8h6"/>'), quarterW: () => line(`<path d="M2 5h4l3 6 3-6h2"/>${small("¼", 20, 10, 10)}`),
  scrape: () => line('<path d="M3 4l3 3-3 1 4 2-2 2 5 1-1 2 5 0"/><path d="M12 6l9 7M17 13h4v-4"/>'), golpe: () => sign(0xe842, 40), golpeT: () => line(`<rect x="5" y="3" width="12" height="12"/>${small("p", 11, 12, 9)}`),
  fermata: () => sign(0xe4c0, 24), fShort: () => sign(0xe4c4, 24), fLong: () => sign(0xe4c6, 24),
  va: () => sign(0xe511, 22), vb: () => sign(0xe51c, 22), ma: () => sign(0xe515, 22), mb: () => sign(0xe51d, 20),
  rs: () => sign(0xe040, 19), re: () => sign(0xe041, 19), dbl: () => sign(0xe031, 19), sim1: () => sign(0xe500, 24), sim2: () => sign(0xe501, 24),
  segno: () => sign(0xe047, 18), segno2: () => sign(0xe04a, 18) , coda: () => sign(0xe048, 17), coda2: () => sign(0xe049, 17), fine: () => word("Fine"), jump: () => word("D.C."),
  g: () => sign(0xe050, 18), g8: () => sign(0xe052, 17), f: () => sign(0xe062, 20), f8: () => sign(0xe064, 18), c: () => sign(0xe05c, 18), c4: () => sign(0xe05c, 18),
  sharp: () => sign(0xe262, 20), time: () => `<span style="display:grid;justify-items:center">${sign([0xe081, 0xe082], 21)}${sign(0xe088, 21)}</span>`,
  common: () => `<span style="display:grid;justify-items:center">${sign(0xe084, 21)}${sign(0xe084, 21)}</span>`,
  s1: () => word("S↑"),
};
const icon = { copy: pen('<rect x="8" y="8" width="13" height="13" rx="2"/><path d="M4 16V5a2 2 0 0 1 2-2h11"/>'), cut: pen('<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M20 4 8.5 15.500M14 14l6 6M8.5 8.5 12 12"/>'), paste: pen('<rect x="5" y="4" width="14" height="17" rx="2"/><path d="M9 2h6v4H9z"/>') };

const MORE = '<button class="more">▾</button>';
const tiles = (n, list, on = [], cls = "") => `<div class="n-tiles" style="--n:${n}">${list.map((k) => (k.startsWith("<") ? k : `<button class="${on.includes(k) ? "on" : ""} ${cls}">${S[k]()}</button>`)).join("")}</div>`;
const raw = (html, cls = "", span = 1) => `<button class="${cls}" ${span > 1 ? `style="grid-column:span ${span}"` : ""}>${html}</button>`;
const group = (title, body, id = "") => `<section class="n-group" data-id="${id}"><h2>${title}</h2>${body}</section>`;
const fold = (name, value = "") => `<div class="n-fold"><b>${name}</b><span>${value}</span></div>`;
const check = (label, on) => `<label class="n-check"><input type="checkbox" ${on ? "checked" : ""}>${label}</label>`;
const named = (list, on) => `<div class="n-list">${list.map(([k, name]) => `<button class="${k === on ? "on" : ""}"><span>${S[k]()}</span>${name}</button>`).join("")}</div>`;
const DYN = [0xe520, 0xe52c, 0xe52d, 0xe522, 0xe52f].map((c, i) => raw(S.dyn(c), i === 2 ? "on" : ""));
const DYN_ALL = [0xe52a, 0xe52b, 0xe520, 0xe52c, 0xe52d, 0xe522, 0xe52f, 0xe530].map((c, i) => raw(S.dyn(c), i === 4 ? "on" : ""));
const voices = `<div class="n-tiles" style="--n:4">${[1, 2, 3, 4].map((n) => raw(n, n === 1 ? "on" : "")).join("")}</div>`;
const actions = tiles(6, [raw("+ Beat"), raw("− Beat"), raw(icon.copy), raw(icon.cut), raw(icon.paste), MORE]);
const pitch = tiles(6, ["Str ↑", "Str ↓", "½ ↑", "½ ↓", "8 ↑", "8 ↓"].map((t) => raw(t)));
const crumbs = (level) => `<p class="edit-crumbs"><b>Guitar 1</b> › Bar 1${level === "note" ? " › Voice 1" : ""}</p>`;
const barActions = tiles(3, ["Insert", "Delete", "Dupl."].map((t) => raw(t)));
const two = (value) => `<input class="n-two" type="text" value="${value}">`;
const tempo = `<div class="n-f"><span>Tempo</span><input class="n-two" type="text" value="112"><input type="text" placeholder="e.g. Allegro"></div>
  <div class="n-f"><span>Section</span><input class="n-two" type="text" value="A"><input type="text" value="Intro"></div>`;
/** The bar's signatures as they look on the staff. */
const signatures = (cls = "", timeFirst = false) => {
  const list = [S.g8(), S.sharp(), timeFirst ? S.common() : S.time()].map((s, i) => `<button class="tall ${cls && i === 2 ? cls : ""}" title="${["Clef", "Key signature", "Time signature"][i]}"><span class="n-staff">${s}</span></button>`);
  return `<div class="n-tiles" style="--n:3">${(timeFirst ? list.reverse() : list).join("")}</div>`;
};
/** D's techniques, the most used by a guitarist writing tab first; 13 fit beside the arrow. */
const USED = [["pm", "Palm mute"], ["hp", "Hammer-on, pull-off"], ["slide", "Slide"], ["bend", "Bend"], ["vib", "Vibrato"], ["ring", "Let ring"], ["dead", "Dead note"],
  ["ghost", "Ghost note"], ["harm", "Harmonic"], ["pinch", "Pinch harmonic"], ["tap", "Tapping"], ["trem", "Tremolo picking"], ["whammy", "Whammy bar"],
  ["legSlide", "Legato slide"], ["release", "Bend release"], ["pre", "Pre-bend"], ["wide", "Wide vibrato"], ["art", "Artificial harmonic"], ["legato", "Legato slur"], ["stop", "Ring break"], ["dip", "Whammy dip"],
  ["quarterW", "Whammy, quarter tone"], ["scrape", "Pick scrape"], ["golpe", "Golpe, finger"], ["golpeT", "Golpe, thumb"]];

async function panel(tab, html) {
  if (compact() || !$(".inspector")) window.taktloft.dock.show("inspector");
  await wait(600);
  $(`.edit-tabs [data-tab="${tab}"]`).click();
  await wait(400);
  for (const g of $$(".inspector > .inspector-group")) g.style.display = "none";
  const root = el(`<div class="n-root">${html}</div>`);
  $(".inspector").append(root);
  return root;
}

const VARIANTS = {
  async a(state) {
    if (state === "note") {
      await panel("note", `${crumbs("note")}${actions}
        ${group("Note values", tiles(8, ["whole", "half", "quarter", "eighth", "n16", "n32", "n64", "rest", "dot", "dots", raw(S.t(3)), raw(S.t(5)), raw(S.t(7)), "own", "nest", "tie"], ["eighth"]))}
        <div class="n-pair">${group("Voice", voices)}${group("Slash, fermata", tiles(4, ["slash", "fermata", "fShort", "fLong"]))}</div>
        ${group("Dynamics", tiles(8, [...DYN_ALL, raw(S.cresc(), "", 2), raw(S.dim(), "", 2), "va", "vb", "ma", "mb"]))}
        ${group("Technique", tiles(6, ["pm", "ring", "stop", "dead", "ghost", "tap", "hp", "slide", "legSlide", "legato", "bend", "pre", "release", "vib", "wide", "whammy", "dip", "quarterW", "accent", "heavy", "stacc", "ten", "trill", "trem", "harm", "pinch", "art", "scrape", "golpe", "golpeT"], ["pm"]))}
        ${group("Strum", tiles(7, ["down", "up", "brushDown", "brushUp", "arpDown", "arpUp", "rasg"]))}
        ${group("Pitch", pitch)}<div style="height:10px"></div>
        ${fold("Bend and whammy", "None")}${fold("Text")}${fold("Chord", "E5")}${fold("Lyrics")}`);
    } else {
      await panel("bar", `${crumbs("bar")}${barActions}
        ${group("Clef", tiles(6, ["g", "g8", "f", "f8", raw(`${S.c()}<small>3</small>`), raw(`${S.c()}<small>4</small>`)], ["g8"], "tall"))}
        ${group("Time and key", `<div class="n-f"><span>Time</span>${two(12)} / ${sel(["8"], 0, 'style="flex:1"')}<button class="n-x" title="Presets">▾</button></div><div class="n-f"><span>Key</span>${sel(["G (1♯)"])}${check("Minor", true)}</div>
          <div class="n-f"><span>Reaches</span>${sel(["up to the next change"])}</div><div class="n-pair">${check("Free time")}${check("Pickup bar")}</div>`)}
        ${group("Repeats", tiles(8, ["rs", "re", "dbl", "sim1", "sim2", "segno", "coda", "fine"]) + `<div style="height:4px"></div>` + tiles(8, [1, 2, 3, 4, 5, 6, 7, 8].map((n) => raw(`${n}.`))))}
        <div class="n-f"><span>Jump</span>${sel(["None"])}</div>
        ${group("Tempo and section", tempo)}
        <div class="n-f"><span>Feel</span>${sel(["None"])}</div><div class="n-f"><span>Text</span><input type="text"></div>${fold("Groove")}${fold("Meter of this track")}`);
    }
  },

  async b(state) {
    if (state !== "bar") {
      const root = await panel("note", `${crumbs("note")}${actions}
        ${group("Note values", tiles(7, ["half", "quarter", "eighth", "n16", "n32", "rest", MORE], ["eighth"]) + '<div style="height:4px"></div>' + tiles(7, ["dot", raw(S.t(3)), raw(S.t(5)), "own", "tie", "slash", MORE]), "values")}
        ${group("Technique", tiles(7, ["pm", "ring", "hp", "slide", "bend", "vib", MORE], ["pm"]), "technique")}
        ${group("Dynamics", tiles(7, [...DYN, raw(S.cresc()), MORE]))}
        ${group("Marks", tiles(7, ["accent", "stacc", "fermata", "va", "vb", "trill", MORE]))}
        <div class="n-pair">${group("Strum", tiles(4, ["down", "up", "brushDown", MORE]))}${group("Voice", voices)}</div>
        ${group("Pitch", pitch)}<div style="height:10px"></div>
        ${fold("Bend and whammy", "None")}${fold("Text")}${fold("Chord", "E5")}${fold("Lyrics")}`);
      if (state === "tuplet") {
        const own = $$('[data-id="values"] button', root)[10];
        own.classList.add("on");
        beside(own, `<div class="mk-cap">Tuplet</div><div class="n-line">${two(7)} notes in the time of ${two(4)}</div>
          <div class="n-line">${["3:2", "5:4", "6:4", "7:4", "9:8"].map((t) => `<button class="mk-chip">${t}</button>`).join("")}</div>
          <div class="n-line">${check("Inside the tuplet that is there (nested)", true)}</div><div class="n-line" style="justify-content:center">
          <svg width="190" height="48" fill="none" stroke="currentColor" stroke-width="1.4"><path d="M8 14V6h78M104 6h78v8M32 32v-6h38M88 26h38v6"/><text x="95" y="11" font-size="13" font-weight="600" text-anchor="middle" fill="currentColor" stroke="none">5</text><text x="79" y="31" font-size="12" font-weight="600" text-anchor="middle" fill="currentColor" stroke="none">7:4</text></svg></div>`, 270);
        return;
      }
      const more = $('[data-id="technique"] .more', root);
      more.classList.add("open");
      $(".inspector").scrollTop = 0;
      if (room().h < 700) more.scrollIntoView({ block: "center" });
      beside(more, `<div class="mk-cap">Technique</div>${named([["pm", "Palm mute"], ["ring", "Let ring"], ["dead", "Dead note"], ["ghost", "Ghost note"], ["hp", "Hammer-on, pull-off"], ["legato", "Legato slur"], ["slide", "Slide"], ["legSlide", "Legato slide"], ["bend", "Bend"], ["pre", "Pre-bend"], ["vib", "Vibrato"], ["wide", "Wide vibrato"], ["whammy", "Whammy bar"], ["quarterW", "Whammy, quarter tone"], ["harm", "Harmonic"], ["pinch", "Pinch harmonic"], ["trem", "Tremolo picking"], ["tap", "Tapping"], ["scrape", "Pick scrape"], ["golpe", "Golpe, finger"], ["golpeT", "Golpe, thumb"]], "pm")}`, 400);
    } else {
      const root = await panel("bar", `${crumbs("bar")}${barActions}
        ${group("Clef, key, time", signatures("on"), "sig")}
        ${check("Pickup bar", false)}
        ${group("Repeats", tiles(7, ["rs", "re", raw("1."), raw("2."), "sim1", "sim2", MORE]))}
        ${group("Signs and jumps", tiles(7, ["segno", "coda", "fine", raw(word("D.C."), "", 1), raw(word("D.S."), "", 1), "dbl", MORE]))}
        ${group("Tempo and section", tempo)}<div style="height:8px"></div>
        ${fold("Triplet feel, groove", "None")}${fold("Text on beat 1")}${fold("Meter of this track")}`);
      const time = $$('[data-id="sig"] button', root)[2];
      if (room().h < 700) time.scrollIntoView({ block: "center" });
      beside(time, `<div class="mk-cap">Time signature</div><div class="n-line">${two(12)} / ${sel(["4", "8", "16"], 1, 'style="width:64px"')}</div>
        <div class="n-line">${["4/4", "3/4", "6/8", "12/8", "5/4", "7/8"].map((t) => `<button class="mk-chip">${t}</button>`).join("")}</div>
        <div class="n-line">${check("Free time (no meter)")}</div><div class="mk-sep"></div><div class="n-line">Reaches ${sel(["up to the next change", "only this bar"], 0, 'style="flex:1"')}</div>`, 270);
    }
  },

  async d(state) {
    if (state === "bar") {
      await panel("bar", `${crumbs("bar")}${barActions}
        ${group("Time, key, clef", signatures("", true))}
        ${check("Pickup bar", false)}
        ${group("Repeats", tiles(8, ["rs", "re", raw("1."), raw("2."), raw("3."), "sim1", "sim2", MORE]))}
        ${group("Section, tempo, feel", tempo.split("\n").reverse().join("") + `<div class="n-f"><span>Feel</span>${sel(["None"])}</div>`)}
        ${group("Signs and jumps", tiles(7, ["dbl", "segno", "coda", raw(word("D.S.")), raw(word("D.C.")), "fine", MORE]))}<div style="height:8px"></div>
        ${fold("Text on beat 1")}${fold("Groove")}${fold("Meter of this track")}`);
      return;
    }
    const root = await panel("note", `${crumbs("note")}${actions}
      ${group("Note values", tiles(8, ["whole", "half", "quarter", "eighth", "n16", "n32", "rest", "dot", "tie", raw(S.t(3)), raw(S.t(6)), raw(S.t(5)), "dots", "own", "slash", MORE], ["eighth"]))}
      ${group("Technique", tiles(7, [...USED.slice(0, 13).map(([k]) => k), MORE], ["pm"]), "technique")}
      ${group("Strum", tiles(7, ["down", "up", "brushDown", "brushUp", "arpDown", "arpUp", MORE]))}
      ${group("Marks", tiles(8, ["accent", "stacc", "cresc", "dim", "fermata", "va", "trill", MORE]))}
      ${group("Dynamics", tiles(8, DYN_ALL))}
      ${group("Voice", voices)}
      ${group("Pitch", pitch)}<div style="height:10px"></div>
      ${fold("Bend and whammy", "None")}${fold("Text")}${fold("Chord", "E5")}${fold("Lyrics")}`);
    root.classList.add("n-d");
    $(".inspector").scrollTop = 0;
    if (state === "note") return;
    const more = $('[data-id="technique"] .more', root);
    more.classList.add("open");
    if (room().h < 700) more.scrollIntoView({ block: "center" });
    beside(more, `<div class="mk-cap">Technique</div>${named(USED.slice(0, 13), "pm")}<div class="mk-sep"></div>${named(USED.slice(13))}`, 400);
  },

  async c(state) {
    const has = (s, name, extra = "") => `<div><span class="s">${s}</span><span class="t">${name}</span>${extra}<button class="n-x">${window.mk.ICONS.x}</button></div>`;
    const add = `<button class="n-add">+ Add a sign… <kbd>/</kbd></button>`;
    if (state === "note") {
      await panel("note", `${crumbs("note")}${actions}
        ${group("Note values", tiles(7, ["whole", "half", "quarter", "eighth", "n16", "n32", "rest", "dot", "dots", raw(S.t(3)), raw(S.t(5)), "own", "tie", "slash"], ["eighth"]))}
        ${group("This chord has", `<div class="n-has">${has(S.dyn(0xe52d), "mezzo forte")}${has(S.pm(), "Palm mute")}${has(S.fermata(), "Fermata", sel(["short", "medium", "long"], 1))}${has(line('<path d="M6 2h12M6 6h12M6 10h12M6 14h12M6 2v14M10 2v14M14 2v14M18 2v14"/>'), "Chord E5")}</div>`)}
        ${add}`);
    } else {
      await panel("bar", `${crumbs("bar")}${barActions}
        ${group("This bar has", `<div class="n-has">${has(S.g8(), "Treble clef, 8 lower")}${has(S.sharp(), "E minor", sel(["1♯"]))}${has(S.time().replace("grid", "grid;zoom:.8"), "Time", `${two(12)} / ${sel(["8"])}`)}${has(S.quarter(), "Tempo", two(112))}${has("<b>A</b>", "Intro")}</div>`)}
        ${add}`);
    }
    const v = window.taktloft.view.canvas.getBoundingClientRect();
    const z = zoomOf();
    const list = state === "note"
      ? named([["golpe", "Golpe, finger"], ["golpeT", "Golpe, thumb"], ["ghost", "Ghost note"]], "golpe")
      : named([["sim1", "Repeat the bar before"], ["sim2", "Repeat the two bars before"], ["re", "Repeat end"], ["rs", "Repeat start"]], "sim1");
    const x = Math.min(v.x + 90 * z, innerWidth - 300 * z);
    const top = room().h < 330 ? 50 : Math.min(v.y + 215, innerHeight - 260 * z);
    const p = beside({ getBoundingClientRect: () => ({ left: x, right: innerWidth, top, bottom: top }) }, `<div class="n-find">${window.mk.ICONS.search}<input value="${state === "note" ? "go" : "rep"}"><span class="n-key">Esc</span></div>${list}
      <div class="mk-hint" style="padding:6px 8px 2px"><b>Enter</b> adds it · <b>↑ ↓</b> choose</div>`, 280);
    p.style.boxShadow = "0 0 0 2px var(--primary), 0 12px 32px -8px rgb(0 0 0 / .4)";
  },
};

window.mkShow = async (variant, state) => {
  await fontReady();
  scrollHome();
  if (innerWidth >= 1000) await tall();
  await VARIANTS[variant](state);
};
