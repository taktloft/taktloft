// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The three mock-ups of #695 as markup for the mixer panel. render.mjs puts one into the real
// app in place of the console, with mixer.css, so the panel chrome, the theme tokens and the
// app's own widgets (buttons, knob, mute and solo) are the real ones.

import { channels, master, icon, knob, muteSolo, vfader } from "./data.mjs";

const name = (c) =>
  `<div class="ch-name" style="--track-color:${c.color}" title="${c.name}">${icon(c.icon, "ch-icon")}<span>${c.name}</span></div>`;

const insertRow = (i) =>
  `<div class="slot${i.on ? "" : " off"}" role="button" tabindex="0" title="${i.name}${i.on ? "" : " (bypassed)"}"><span class="dot"></span><span class="slot-name">${i.name}</span></div>`;

const addSlot = (label) => `<button type="button" class="slot add">${icon("plus")}<span>${label}</span></button>`;

const toolbar = (extra = "") => `<div class="mx-bar" role="toolbar" aria-label="Mixer">
  <button type="button" aria-pressed="false">${icon("sliders")}<span>Faders only</span></button>
  <span class="mx-sep"></span>
  <button type="button" class="mx-chip" aria-pressed="true">Input</button>
  <button type="button" class="mx-chip" aria-pressed="true">Inserts</button>
  <button type="button" class="mx-chip" aria-pressed="true">Sends</button>
  <button type="button" class="mx-chip" aria-pressed="true">Output</button>
  ${extra}
  <span class="mx-grow"></span>
  <button type="button">${icon("plus")}<span>Bus</span></button>
</div>`;

// ---- A: the same desk, made of Taktloft parts ------------------------------------------------

function stripA(c, master = false) {
  const sends = c.sends.map(
    (s) =>
      `<div class="sendA" title="Send to ${s.to}: ${s.db} dB"><span class="send-name">${icon("arrow")}${s.to}</span><span class="send-db">${s.db}</span><span class="send-bar" style="--f:${s.fill}%"></span></div>`,
  );
  return `<section class="sA${c.selected ? " selected" : ""}${master ? " master" : ""}" style="--track-color:${c.color}" aria-label="${c.name}">
  ${name(c)}
  <div class="sA-body">
    <div class="sec input"><span class="trim" title="Trim">Trim <b>${c.trim}</b></span><button type="button" class="phase" aria-pressed="false" title="Invert phase">${icon("phase")}</button></div>
    <div class="sec"><h3>Inserts</h3>${c.inserts.map(insertRow).join("")}${addSlot("Insert")}</div>
    ${master ? "" : `<div class="sec"><h3>Sends</h3>${sends.join("")}${addSlot("Send")}</div>`}
    <button type="button" class="route" title="Output">${icon("arrow")}<span>${c.out}</span>${icon("chevron")}</button>
  </div>
  <div class="pan-ms">${knob(c.pan, c.panText)}<div class="ms">${muteSolo(c)}</div></div>
  ${vfader(c)}
  <div class="db" role="textbox" tabindex="0" aria-label="Level">${c.db} dB</div>
</section>`;
}

export function mockA() {
  return `<div class="mx mA track-mix">${toolbar()}
  <div class="mA-row">
    <div class="mA-strips">${channels.map((c) => stripA(c)).join("")}
      <button type="button" class="ghost-strip" title="Add a bus">${icon("plus")}<span>Bus</span></button>
    </div>
    ${stripA(master, true)}
  </div>
</div>`;
}

// ---- B: slim strips, the selected channel in full beside them ------------------------------

function slimB(c, master = false) {
  const badges = [
    c.inserts.length ? `${c.inserts.length} FX` : "",
    c.sends.length ? `${c.sends.length} send${c.sends.length > 1 ? "s" : ""}` : "",
  ]
    .filter(Boolean)
    .map((b) => `<span class="badge">${b}</span>`)
    .join("");
  return `<section class="sB${c.selected ? " selected" : ""}${master ? " master" : ""}" style="--track-color:${c.color}" aria-label="${c.name}">
  ${name(c)}
  <div class="badges">${badges || '<span class="badge none">—</span>'}</div>
  ${knob(c.pan, c.panText)}
  <div class="ms">${muteSolo(c)}</div>
  ${vfader(c, { scale: false })}
  <div class="db" role="textbox" tabindex="0" aria-label="Level">${c.db}</div>
</section>`;
}

function detailB(c) {
  const inserts = c.inserts
    .map(
      (i) =>
        `<div class="row-item${i.on ? "" : " off"}">${icon("grip", "grip")}<button type="button" class="pwr" aria-pressed="${i.on}" title="${i.on ? "On" : "Bypassed"}">${icon("power")}</button><span class="ri-name">${i.name}</span><button type="button" class="quiet" title="Open">${icon("right")}</button></div>`,
    )
    .join("");
  const sends = c.sends
    .map(
      (s) =>
        `<div class="row-item sendB"><span class="ri-name">${icon("arrow")}${s.to}</span><input type="range" class="track-volume" min="0" max="100" value="${s.fill}" style="--fill:${s.fill}%" aria-label="Send level"><span class="num">${s.db}</span><button type="button" class="chip-btn" title="Post-fader">Post</button></div>`,
    )
    .join("");
  return `<aside class="dB" style="--track-color:${c.color}" aria-label="Channel ${c.name}">
  <header class="dB-head">${icon(c.icon, "ch-icon")}<div><b>${c.name}</b><small>${c.sub}</small></div><button type="button" class="quiet" title="Hide the channel column">${icon("panel")}</button></header>
  <h2>Input</h2>
  <div class="row-item"><span class="ri-label">Trim</span><input type="range" class="track-volume" min="0" max="100" value="50" style="--fill:50%" aria-label="Trim"><span class="num">${c.trim} dB</span></div>
  <div class="row-item"><span class="ri-label">Phase</span><button type="button" aria-pressed="false">${icon("phase")}<span>Normal</span></button></div>
  <div class="row-item"><span class="ri-label">Stereo</span><span class="seg"><button type="button" aria-pressed="true">L/R</button><button type="button" aria-pressed="false">M/S</button></span></div>
  <h2>Inserts</h2>${inserts}<button type="button" class="add-row">${icon("plus")}<span>Add insert</span></button>
  <h2>Sends</h2>${sends}<button type="button" class="add-row">${icon("plus")}<span>Add send</span></button>
  <h2>Output</h2>
  <button type="button" class="route wide">${icon("arrow")}<span>${c.out}</span>${icon("chevron")}</button>
</aside>`;
}

export function mockB() {
  const sel = channels.find((c) => c.selected);
  return `<div class="mx mB track-mix">
  ${detailB(sel)}
  <div class="mB-main">
    <div class="mx-bar" role="toolbar" aria-label="Mixer"><button type="button" class="mB-open" aria-pressed="true">${icon("panel")}<span>${sel.name}</span></button><span class="mx-grow"></span><button type="button">${icon("plus")}<span>Bus</span></button></div>
    <div class="mB-row"><div class="mB-strips">${channels.map((c) => slimB(c)).join("")}</div>${slimB(master, true)}</div>
  </div>
</div>`;
}

// ---- C: outside the box — the track overview is the mixer -----------------------------------

function rowC(c, { open = false, target = false, master = false } = {}) {
  const chips = (list) => list.join("");
  const ins = chips(
    c.inserts.map(
      (i) => `<button type="button" class="chip${i.on ? "" : " off"}" title="${i.name}"><span class="dot"></span>${i.name}</button>`,
    ),
  );
  const snd = chips(
    c.sends.map((s) => `<button type="button" class="chip sendC" title="Send to ${s.to}">${icon("arrow")}${s.to} <b>${s.db}</b></button>`),
  );
  const meter = Math.max(...c.level);
  return `<div class="rC${c.selected ? " selected" : ""}${target ? " target" : ""}${master ? " master" : ""}" style="--track-color:${c.color}" role="row" aria-label="${c.name}">
  <div class="rC-name">${c.bus && c.icon === "drums" ? `<button type="button" class="quiet disclose" title="Show the kit outputs">${icon("right")}</button>` : '<span class="disclose-gap"></span>'}${name(c)}</div>
  <div class="ms">${muteSolo(c)}</div>
  <div class="rC-level"><input type="range" class="track-volume" min="0" max="100" value="${c.fader}" style="--fill:${c.fader}%" aria-label="Volume"><span class="hmeter" style="--l:${meter}%"></span></div>
  <span class="num">${c.db}</span>
  ${knob(c.pan, c.panText)}
  <div class="rC-chips ins">${ins}<button type="button" class="chip add" title="Add an insert">${icon("plus")}</button></div>
  <div class="rC-chips snd">${snd}${master ? "" : `<button type="button" class="chip add" title="Add a send">${icon("plus")}</button>`}</div>
  <div class="rC-out"><button type="button" class="route">${icon("arrow")}<span>${c.out}</span>${icon("chevron")}</button></div>
  <button type="button" class="rC-more chip" title="Inserts and sends">${c.inserts.length + c.sends.length || "+"}</button>
</div>${
    open
      ? `<div class="rC-open" style="--track-color:${c.color}"><span>Trim <b>${c.trim} dB</b></span><button type="button" aria-pressed="false">${icon("phase")}<span>Phase</span></button><span class="seg"><button type="button" aria-pressed="true">L/R</button><button type="button" aria-pressed="false">M/S</button></span><span class="hint">Drag an insert to reorder it, or onto another track to copy it. Drag a send onto a bus to route it.</span></div>`
      : ""
  }`;
}

export function mockC() {
  const tracks = channels.filter((c) => !c.bus || c.icon === "drums");
  const buses = channels.filter((c) => c.bus && c.icon !== "drums");
  return `<div class="mx mC track-mix">${toolbar('<button type="button" class="mx-chip" aria-pressed="false">Meters on the bars</button>')}
  <div class="mC-table" role="table" aria-label="Mixer">
    <div class="rC head" role="row"><div class="rC-name">Track</div><div class="ms"></div><div class="rC-level">Level</div><span class="num"></span><div class="track-pan">Pan</div><div class="rC-chips ins">Inserts</div><div class="rC-chips snd">Sends</div><div class="rC-out">Output</div><span class="rC-more"></span></div>
    ${tracks.map((c, i) => rowC(c, { open: i === 0 })).join("")}
    <div class="rC-group">Buses</div>
    ${buses.map((c) => rowC(c, { target: true })).join("")}
    <div class="drag-ghost" aria-hidden="true">${icon("arrow")}Send from Bass</div>
    <div class="rC-foot">${rowC(master, { master: true })}</div>
  </div>
</div>`;
}

export const variants = { a: mockA, b: mockB, c: mockC };
