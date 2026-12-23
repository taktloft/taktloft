// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 4 (#151, #152, #149, and where #154, #155, #161 go): print, PDF, parts, other formats.
// A one Export window, B a menu with small dialogs, C a table of who gets what. I: how files
// of other programs are opened, the same for all three.

const OUT_CSS = `
  .o-head { display: flex; align-items: center; gap: 10px; padding: 12px 16px; border-bottom: 1px solid var(--line); flex: none; }
  .o-head b { font-size: 16px; }
  .o-mid { flex: 1; min-height: 0; display: flex; }
  .o-nav { flex: none; width: 168px; padding: 8px; box-sizing: border-box; display: flex; flex-direction: column; gap: 2px; border-right: 1px solid var(--line); overflow: auto; }
  .o-nav button { justify-content: flex-start; gap: 9px; background: none; color: var(--muted); height: 34px; padding: 0 9px; flex: none; }
  .o-nav button.on { background: var(--pressed); color: var(--primary-text); font-weight: 600; }
  .o-badge { padding: 1px 6px; border-radius: 8px; background: var(--bg3); color: var(--muted); font-size: 10.5px; font-weight: 600; }
  .o-body { flex: 1 1 280px; min-width: 0; overflow: auto; padding: 4px 16px 14px; }
  .o-body h3 { margin: 14px 0 6px; font-size: 11px; font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--faint); }
  .o-line { display: flex; align-items: center; gap: 9px; min-height: 29px; }
  .o-line .icon { color: var(--muted); }
  .o-line.off { color: var(--faint); }
  .o-prev { flex: 1 1 300px; min-width: 0; background: var(--bg3); border-left: 1px solid var(--line); overflow: hidden; display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 14px 10px 8px; }
  .o-prev .fit { flex: 1; min-height: 0; overflow: hidden; display: flex; }
  .o-foot { display: flex; align-items: center; gap: 8px; padding: 10px 16px; border-top: 1px solid var(--line); flex: none; }
  .o-foot .mk-hint { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .o-menu .v { display: grid; grid-template-columns: 22px 1fr auto; gap: 8px; align-items: center; padding: 6px 10px; border-radius: 6px; white-space: nowrap; }
  .o-menu .v.on { background: var(--pressed); color: var(--primary-text); }
  .o-table { border-collapse: collapse; width: 100%; min-width: 470px; }
  .o-table th { font-weight: 600; font-size: 12px; padding: 6px 4px; color: var(--muted); position: sticky; top: 0; background: var(--bg1); z-index: 1; }
  .o-table td { text-align: center; padding: 0; border-top: 1px solid var(--line); height: 34px; }
  .o-table :is(td, th):first-child { text-align: left; padding: 0 12px 0 16px; font-weight: 600; white-space: nowrap; position: sticky; left: 0; background: var(--bg1); z-index: 2; }
  .o-table input { vertical-align: middle; }
  .o-none { color: var(--faint); }
  .o-drop { position: absolute; inset: 14px; border: 2px dashed var(--primary); border-radius: 14px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; background: color-mix(in srgb, var(--bg1) 92%, transparent); color: var(--text); font-size: 15px; text-align: center; }
  .o-drop svg { color: var(--primary); }
  .o-toast { position: absolute; right: 16px; bottom: 44px; width: 380px; max-width: calc(100% - 32px); box-sizing: border-box; padding: 12px 14px; border: 1px solid var(--line); border-left: 4px solid var(--primary); border-radius: 10px; background: var(--bg1); box-shadow: 0 12px 32px -8px rgb(0 0 0 / .4); display: grid; gap: 6px; }
  [data-short="true"] .o-head { padding: 6px 12px; }
  [data-short="true"] .o-foot { padding: 6px 12px; }
`;

const FORMATS = [["print", "Print", "print"], ["pdf", "PDF", "file"], ["audio", "Audio", "audio"], ["midi", "MIDI", "midi"], ["xml", "MusicXML", "notes"], ["gp", "Guitar Pro", "guitar"]];
const TRACKS = [["Guitar 1", true], ["Guitar 2", true], ["Bass", true], ["Drums", true]];
const pick = (options, on = 0) => `<select>${options.map((o, i) => `<option ${i === on ? "selected" : ""}>${o}</option>`).join("")}</select>`;
const radio = (name, items, on) => items.map((t, i) => `<label class="o-line"><input type="radio" name="${name}" ${i === on ? "checked" : ""}> ${t}</label>`).join("");
const box = (t, on) => `<label class="o-line"><input type="checkbox" ${on ? "checked" : ""}> ${t}</label>`;
const tracks = () => `<h3>Tracks</h3>${TRACKS.map(([t, on]) => box(t, on)).join("")}`;
const field = (label, control) => `<div class="o-line"><span style="flex:1">${label}</span>${control}</div>`;

const OPTIONS = {
  pdf: () => `${tracks()}<h3>Files</h3>${radio("files", ["One file with all of them", "One file per track", "Both: the full score and every part"], 2)}
    <h3>Pages</h3>${field("Paper", "<span>A4, portrait</span>")}<div class="o-line"><button class="mk-chip">Page and style…</button></div>`,
  print: () => `${tracks()}<h3>Prints</h3>${radio("files", ["The score with all of them", "Every track on its own", "Both"], 0)}
    <h3>Pages</h3>${radio("pages", [`All (${window.mk.pageCount("full")})`, 'Pages <input type="text" value="1-2" style="width:70px">'], 0)}<div class="o-line"><button class="mk-chip">Page and style…</button></div>`,
  audio: () => `<h3>Format</h3>${field("File type", pick(["WAV", "FLAC", "MP3", "Ogg Vorbis"]))}${field("Quality", pick(["16-bit (CD)", "24-bit", "32-bit float"], 1))}
    <h3>What</h3>${radio("range", ["The whole song", "The selected bars (nothing is selected)", "The loop (looping is off)"], 0)}<h3>Files</h3>${radio("files", ["One file: the mix", "One file per track"], 0)}${box("Metronome")}${box("Count-in")}`,
  gp: () => `<h3>Guitar Pro 7 and 8 <span class="o-badge">Experimental</span></h3><p style="margin:4px 0 8px">Writes a <b>.gp</b> file for band members who use Guitar Pro.</p>
    <p class="mk-hint">The format isn't documented, so check the file in Guitar Pro before you pass it on. Keep the song itself as a Taktloft file.</p>
    <h3>Doesn't fit into a .gp file</h3><div class="o-line">Automation of plugins</div><div class="o-line">Grooves with their own swing amount</div>`,
};
const NOTE = { pdf: "Writes 5 files into a folder you choose", print: "Opens the system's print window", audio: "", gp: "Writes Demo.gp" };
const GO = { pdf: "Save 5 PDFs…", print: "Print…", audio: "Export…", gp: "Save…" };

const paperPreview = (h, part) => `<div class="fit">${window.mk.paper(0, (h * 1290) / 1824, { kind: part ? "part" : "full" })}</div><div style="display:flex;align-items:center;gap:10px"><button>‹</button><span>${part ? `Guitar 1, page 1 of ${window.mk.pageCount("part")}` : `Score, page 1 of ${window.mk.pageCount("full")}`}</span><button>›</button></div>`;

function exportButton() {
  const compact = document.body.hasAttribute("data-compact");
  const old = window.mk.$("#export-audio");
  const b = window.mk.el(`<button title="Print and export">${window.mk.ICONS.export}</button>`);
  if (!compact) b.style.background = "var(--bg3)";
  old.replaceWith(b);
  return b;
}

const SHOW = {
  a(state) {
    const mk = window.mk;
    exportButton();
    const z = mk.zoom();
    const w = innerWidth / z;
    const h = Math.min(640, innerHeight / z - 12);
    const paper = (state === "pdf" || state === "print") && w > 760;
    const nav = w > 480;
    const list = FORMATS.map(([k, t, i]) => `<button class="${k === state ? "on" : ""}">${mk.ICONS[i]}<span>${t}</span></button>${k === "pdf" || k === "audio" ? '<div class="mk-sep"></div>' : ""}`).join("");
    mk.dialog(`<div class="o-head"><b>Print and export</b><span class="mk-spacer"></span>${nav ? "" : pick(FORMATS.map((f) => f[1]), FORMATS.findIndex((f) => f[0] === state))}<button title="Close" style="padding:0;background:none">${mk.ICONS.x}</button></div>
      <div class="o-mid">${nav ? `<div class="o-nav">${list}</div>` : ""}<div class="o-body">${OPTIONS[state]()}</div>${paper ? `<div class="o-prev">${paperPreview(h - 180, state === "pdf")}</div>` : ""}</div>
      <div class="o-foot">${w > 480 ? `<span class="mk-hint">${NOTE[state]}</span>` : ""}<span class="mk-spacer"></span><button>Cancel</button><button class="mk-primary">${GO[state]}</button></div>`, { width: 920, height: 640 });
  },

  async b(state) {
    const mk = window.mk;
    if (document.body.hasAttribute("data-compact")) {
      mk.$("#more").click();
      await new Promise((r) => setTimeout(r, 300));
    }
    const b = exportButton();
    if (state === "menu") {
      const v = (i, t, key = "", on = false) => `<div class="v ${on ? "on" : ""}">${mk.ICONS[i]}<span>${t}</span><kbd>${key}</kbd></div>`;
      mk.pop(b, `<div class="o-menu">${v("print", "Print…", "Ctrl+P", true)}${v("file", "PDF…")}<div class="mk-sep"></div>${v("audio", "Audio…", "Ctrl+Shift+E")}<div class="mk-sep"></div>${v("midi", "MIDI…")}${v("notes", "MusicXML…")}${v("guitar", "Guitar Pro 7/8…", '<span class="o-badge">Experimental</span>')}</div>`, { align: "left", width: 290 });
      return;
    }
    mk.dialog(`<div class="o-head"><b>Export PDF</b></div><div class="o-body">${OPTIONS.pdf()}</div><div class="o-foot"><span class="mk-spacer"></span><button>Cancel</button><button class="mk-primary">Save 5 PDFs…</button></div>`, { width: 390 });
  },

  c(state) {
    const mk = window.mk;
    const b = exportButton();
    if (state === "again") {
      mk.pop(b, `<div style="display:grid;gap:8px;padding:8px"><b>Same as last time?</b><div>4 PDFs (parts), 1 PDF (score), the mix as MP3<br><span class="mk-hint">into Demo for the band, on 23 December</span></div><div style="display:flex;gap:8px"><button class="mk-primary">Write 6 files</button><button>Change…</button></div></div>`, { align: "left", width: 320 });
      return;
    }
    const cols = [["Print", "print"], ["PDF", "file"], ["Audio", "audio"], ["MIDI", "midi"], ["MusicXML", "notes"], ["Guitar Pro", "guitar"]];
    const on = { "Whole song": [0, 1, 1, 0, 0, 0], "Guitar 1": [0, 1, 0, 0, 0, null], "Guitar 2": [0, 1, 0, 0, 0, null], Bass: [0, 1, 0, 0, 0, null], Drums: [0, 1, 0, 0, 0, null] };
    const w = innerWidth / mk.zoom();
    mk.dialog(`<div class="o-head"><b>Who gets what?</b>${w > 560 ? '<span class="mk-hint">Tick what you need. A column\'s or a row\'s name ticks all of it.</span>' : ""}</div>
      <div style="flex:1;min-height:0;overflow:auto"><table class="o-table"><tr><th></th>${cols.map(([t, i]) => `<th><div style="display:grid;justify-items:center;gap:3px">${mk.ICONS[i]}<span>${t}</span></div></th>`).join("")}</tr>
      ${Object.entries(on).map(([t, cells]) => `<tr><td>${t}</td>${cells.map((c) => (c === null ? '<td class="o-none">–</td>' : `<td><input type="checkbox" ${c ? "checked" : ""}></td>`)).join("")}</tr>`).join("")}
      <tr><td style="font-weight:400;color:var(--muted)">Settings</td><td class="o-none">A4</td><td class="mk-on">A4 ▾</td><td class="mk-on">MP3 ▾</td><td class="o-none">▾</td><td class="o-none">▾</td><td class="o-none"><span class="o-badge">Experimental</span></td></tr></table></div>
      <div class="o-foot">${w > 480 ? '<span class="mk-hint">Folder: Demo for the band</span><button class="mk-chip">Change…</button>' : ""}<span class="mk-spacer"></span><button>Cancel</button><button class="mk-primary">Write 6 files</button></div>`, { width: 720 });
  },

  i(state) {
    const mk = window.mk;
    if (state === "drop") {
      mk.overScore(`<div class="o-drop">${mk.ICONS.drop}<b>Drop a song to open it</b><span style="color:var(--muted)">Taktloft · Guitar Pro · TuxGuitar · MuseScore · MusicXML · MIDI</span></div>`).style.background = "none";
      return;
    }
    mk.layer(`<div class="o-toast"><b>Opened as a new song: demo.mid</b><span>MIDI has no strings and frets, so Taktloft chose them from each track's tuning.</span><div style="display:flex;gap:8px"><button class="mk-chip">What was left out (2)</button><button class="mk-chip">Tunings…</button></div></div>`);
  },
};

window.mkShow = async (variant, state) => {
  window.mk.style(OUT_CSS);
  await SHOW[variant](state);
};
