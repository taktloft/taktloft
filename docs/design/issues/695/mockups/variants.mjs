// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer of #695 as the owner chose it (2026-12-20): one toggle switches between full
// strips (mock-up A) and compact strips with the selected channel in a detail column (mock-up B).
// render.mjs puts the markup into the real app in place of the console, with mixer.css, so the
// panel chrome, the theme tokens and the app's own widgets are the real ones.

import { channels, master, icon, knob, muteSolo, vfader } from "./data.mjs";

const all = [...channels, master];

const name = (c) =>
  `<div class="ch-name" style="--track-color:${c.color}" title="${c.name}">${icon(c.icon, "ch-icon")}<span>${c.name}</span></div>`;

/** The toolbar: one toggle between the two views replaces #680's section buttons. */
const toolbar = (full, extra = "") => `<div class="mx-bar" role="toolbar" aria-label="Mixer">
  <button type="button" class="view-toggle" aria-pressed="${full}" title="Full strips: inserts, sends and output on every strip (Ctrl+Shift+M)">${icon(full ? "rows" : "columns")}<span>Full strips</span></button>
  ${extra}
  <span class="mx-grow"></span>
  <button type="button">${icon("plus")}<span>Bus</span></button>
</div>`;

// ---- Full strips (A): every section in its own block, the blocks lined up across strips ----

const slot = (i) =>
  `<div class="slot${i.on ? "" : " off"}" role="button" tabindex="0" title="${i.name}${i.on ? "" : " (bypassed)"}"><span class="dot"></span><span class="slot-name">${i.name}</span></div>`;
const sendSlot = (s) =>
  `<div class="slot mx-send" role="button" tabindex="0" title="Send to ${s.to}: ${s.db} dB"><span class="slot-name">${s.to}</span><span class="slot-db">${s.db}</span><span class="slot-bar" style="--f:${s.fill}%"></span></div>`;
const addSlot = (label) => `<button type="button" class="slot add">${icon("plus")}<span>${label}</span></button>`;
const blank = '<div class="slot blank" aria-hidden="true"></div>';

/** A list block: its rows, one "+" row, then blank rows so every strip has `rows` rows. */
function listBlock(title, items, render, add, rows) {
  const body = [...items.map(render), add ? addSlot(add) : ""].filter(Boolean);
  while (body.length < rows) body.push(blank);
  return `<div class="blk list"><h3>${title}</h3>${body.join("")}</div>`;
}

function fullStrip(c, rows, isMaster = false) {
  return `<section class="sF${c.selected ? " selected" : ""}${isMaster ? " master" : ""}" style="--track-color:${c.color}" aria-label="${c.name}">
  <div class="sF-name">${name(c)}</div>
  <div class="sF-sections">
    <div class="blk input"><h3>Input</h3><div class="input-row"><span>Trim <b>${c.trim}</b></span><button type="button" class="phase" aria-pressed="false" title="Invert the phase">${icon("phase")}</button></div></div>
    ${listBlock("Inserts", c.inserts, slot, "Insert", rows.inserts)}
    ${isMaster ? `<div class="blk list empty"><h3>Sends</h3>${Array(rows.sends).fill(blank).join("")}</div>` : listBlock("Sends", c.sends, sendSlot, "Send", rows.sends)}
    <div class="blk"><h3>Output</h3><button type="button" class="route">${icon("arrow")}<span>${c.out}</span>${icon("chevron")}</button></div>
  </div>
  <div class="blk fader-blk">
    <div class="pan-ms">${knob(c.pan, c.panText)}<div class="ms">${muteSolo(c)}</div></div>
    ${vfader(c)}
    <div class="db" role="textbox" tabindex="0" aria-label="Level">${c.db} dB</div>
  </div>
</section>`;
}

export function full() {
  const rows = {
    inserts: Math.max(...all.map((c) => c.inserts.length)) + 1,
    sends: Math.max(...channels.map((c) => c.sends.length)) + 1,
  };
  return `<div class="mx mF track-mix">${toolbar(true)}
  <div class="mF-row">
    <div class="mF-strips">${channels.map((c) => fullStrip(c, rows)).join("")}
      <button type="button" class="ghost-strip" title="Add a bus">${icon("plus")}<span>Bus</span></button>
    </div>
    ${fullStrip(master, rows, true)}
  </div>
</div>`;
}

// ---- Compact strips (B): slim strips, the selected channel in full in a column -------------

function slim(c, isMaster = false) {
  const badges = [
    c.inserts.length ? `${c.inserts.length} FX` : "",
    c.sends.length ? `${c.sends.length} send${c.sends.length > 1 ? "s" : ""}` : "",
  ]
    .filter(Boolean)
    .map((b) => `<span class="badge">${b}</span>`)
    .join("");
  return `<section class="sB${c.selected ? " selected" : ""}${isMaster ? " master" : ""}" style="--track-color:${c.color}" aria-label="${c.name}">
  <div class="sB-name">${name(c)}</div>
  <div class="badges">${badges || '<span class="badge none">—</span>'}</div>
  <div class="blk fader-blk">
    <div class="sB-pan">${knob(c.pan, c.panText)}</div>
    <div class="ms">${muteSolo(c)}</div>
    ${vfader(c, { scale: false })}
    <div class="db" role="textbox" tabindex="0" aria-label="Level">${c.db}</div>
  </div>
</section>`;
}

function detail(c) {
  const inserts = c.inserts
    .map(
      (i) =>
        `<div class="d-row d-insert${i.on ? "" : " off"}">${icon("grip", "grip")}<button type="button" class="pwr" aria-pressed="${i.on}" title="${i.on ? "On: click to bypass" : "Bypassed: click to turn on"}">${icon("power")}</button><span class="d-name">${i.name}</span><button type="button" class="quiet" title="Open the plug-in">${icon("right")}</button></div>`,
    )
    .join("");
  const sends = c.sends
    .map(
      (s) =>
        `<div class="d-send"><span class="d-name">${icon("arrow")}${s.to}</span><span class="d-value">${s.db} dB</span><input type="range" class="track-volume" min="0" max="100" value="${s.fill}" style="--fill:${s.fill}%" aria-label="Send level to ${s.to}"><span class="seg" role="group" aria-label="Where the send takes the signal"><button type="button" aria-pressed="true">Pre</button><button type="button" aria-pressed="false">Post</button></span></div>`,
    )
    .join("");
  return `<aside class="dB" style="--track-color:${c.color}" aria-label="Channel ${c.name}">
  <header class="dB-head">${icon(c.icon, "ch-icon")}<div><b>${c.name}</b><small>${c.sub}</small></div></header>
  <div class="blk"><h3>Input</h3>
    <div class="d-grid">
      <span class="d-label">Trim</span><input type="range" class="track-volume" min="0" max="100" value="50" style="--fill:50%" aria-label="Trim"><span class="d-value">${c.trim} dB</span>
      <span class="d-label">Phase</span><button type="button" class="d-phase" aria-pressed="false">${icon("phase")}<span>Invert</span></button><span></span>
    </div>
  </div>
  <div class="blk"><h3>Inserts</h3>${inserts}<button type="button" class="add-row">${icon("plus")}<span>Add insert</span></button></div>
  <div class="blk"><h3>Sends</h3>${sends}<button type="button" class="add-row">${icon("plus")}<span>Add send</span></button></div>
  <div class="blk"><h3>Output</h3><button type="button" class="route wide">${icon("arrow")}<span>${c.out}</span>${icon("chevron")}</button></div>
</aside>`;
}

export function compact() {
  const sel = channels.find((c) => c.selected);
  return `<div class="mx mB track-mix">${toolbar(false, `<button type="button" class="mB-open" title="Show ${sel.name}'s inserts, sends and output">${icon("panel")}<span>${sel.name}</span></button>`)}
  <div class="mB-body">
    ${detail(sel)}
    <div class="mB-row"><div class="mB-strips">${channels.map((c) => slim(c)).join("")}</div>${slim(master, true)}</div>
  </div>
</div>`;
}

export const variants = { full, compact };
