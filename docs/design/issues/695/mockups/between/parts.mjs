// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Three directions between a hardware desk and the plain look (#695, owner 2026-12-29):
//   d  "Desk"   one calm surface per strip, section names once at the left, real fader caps;
//   e  "Lanes"  the meter is the fader's lane, a solid plate in the channel's colour;
//   f  "Stage"  channels on a stage: across is pan, up is volume, lines are sends.
// `d` and `e` share this markup and differ in d.css and e.css. All show what #680 had and the
// plain look lost: caps by kind of channel, the pan as a number, what a strip is, the colour
// field, pre/post on the strip and the marked 0 dB.

import { channels, icon, MARKS, master, panText, place, selected, tag, text } from "./data.mjs";

const all = [...channels, master];

export const knob = (value, range, label, value2) =>
  `<div class="knob dial" role="slider" tabindex="0" aria-label="${label}" title="${label}: ${value2}"><svg viewBox="0 0 36 36" aria-hidden="true"><path class="dial-track" pathLength="270" d="M7.4 28.6A15 15 0 1 1 28.6 28.6"/><path class="dial-arc" pathLength="270" d="M7.4 28.6A15 15 0 1 1 28.6 28.6" stroke-dasharray="0 ${135 + Math.min(0, (value / range) * 135)} ${Math.abs((value / range) * 135)} 400"/><circle class="dial-body" cx="18" cy="18" r="11"/><line class="dial-pointer" x1="18" y1="15" x2="18" y2="8.5" transform="rotate(${(value / range) * 135} 18 18)"/></svg></div>`;
const ms = (c) =>
  c.kind === "master"
    ? ""
    : `<div class="ms"><button type="button" class="mix-toggle mute" aria-pressed="${!!c.mute}" aria-label="Mute">M</button><button type="button" class="mix-toggle solo" aria-pressed="false" aria-label="Solo">S</button></div>`;
const pan = (c) =>
  c.kind === "master"
    ? '<div class="pan"></div>'
    : `<div class="pan">${knob(c.pan, 100, "Pan", panText(c.pan))}<button type="button" class="num pan-num" title="Pan: click to type a value">${panText(c.pan)}</button></div>`;

export function fader(c) {
  const marks = MARKS.map(
    ([db, p]) => `<span class="${db === 0 ? "unity" : ""} ${[5, -5, -40].includes(db) ? "minor" : ""}" style="bottom:${p}%"><b>${db <= -100 ? "−∞" : (db > 0 ? "+" : "") + String(db).replace("-", "−")}</b></span>`,
  ).join("");
  const bars = c.level.map((l) => `<i style="--l:${place(l)}%;--h:${l <= -100 ? -5 : place(l + 2.5)}%"></i>`).join("");
  const peak = Math.max(...c.level) + 2.5;
  return `<div class="fader-area"><div class="lane">
    <div class="marks" aria-hidden="true">${marks}</div>
    <div class="groove" role="slider" tabindex="0" aria-label="Volume" aria-valuetext="${text(c.db)} dB" style="--v:${place(c.db)}%"><div class="cap"></div></div>
    <div class="bars" aria-hidden="true"><span class="peak${peak >= 0 ? " hot" : ""}" title="Highest level">${peak < -90 ? "−∞" : text(peak)}</span>${bars}</div>
  </div></div>`;
}

const insert = (i) =>
  `<div class="row insert${i.on ? "" : " off"}" title="${i.name}: click opens it, the lamp switches it on and off"><button type="button" class="lamp" aria-pressed="${i.on}" aria-label="${i.name} on"></button><span>${i.name}</span></div>`;
const send = (s) =>
  `<div class="row send" style="--f:${place(s.db)}%"><button type="button" class="tap${s.pre ? " pre" : ""}" title="${s.pre ? "Before" : "After"} the fader: click to change">P</button><span>${s.to}</span><b class="num">${text(s.db)}</b></div>`;
const add = (what) => `<button type="button" class="row add" title="Add ${what}" aria-label="Add ${what}">${icon("plus")}</button>`;

function strip(c, rows, full) {
  const isMaster = c.kind === "master";
  const pad = (n, max) => `<div class="row blank"></div>`.repeat(Math.max(0, max - n));
  const sections = full
    ? `<div class="sec s-input"><div class="input">${knob(c.trim, 18, "Input trim", text(c.trim) + " dB")}<span class="num">${text(c.trim)}</span><button type="button" class="phase" title="Invert the phase">${icon("phase")}</button></div></div>
       <div class="sec s-inserts">${c.inserts.map(insert).join("")}${add("insert")}${pad(c.inserts.length, rows.inserts)}</div>
       <div class="sec s-sends">${isMaster ? pad(-1, rows.sends) : c.sends.map(send).join("") + add("send") + pad(c.sends.length, rows.sends)}</div>
       <div class="sec s-output">${isMaster ? '<div class="row blank"></div>' : `<button type="button" class="route">${icon("arrow")}<span>${c.out}</span>${icon("chevron")}</button>`}</div>`
    : `<div class="sec s-badges">${c.inserts.length ? `<span>${c.inserts.length} FX</span>` : ""}${c.sends.length ? `<span>${c.sends.length} send${c.sends.length > 1 ? "s" : ""}</span>` : ""}</div>`;
  return `<section class="strip k-${c.kind}${c.selected ? " selected" : ""}${c.mute ? " muted" : ""}" style="--c:${c.color}" aria-label="${c.name}">
    <div class="plate"><button type="button" class="swatch" title="Colour of ${c.name}">${icon(c.icon)}</button><span class="name">${c.name}</span>${tag(c) ? `<small class="tag">${tag(c)}</small>` : ""}</div>
    ${sections}
    <div class="sec s-mix">${pan(c)}${ms(c)}</div>
    ${fader(c)}
    <button type="button" class="num db" title="Volume: click to type a value">${text(c.db)}<i> dB</i></button>
  </section>`;
}

export function column(c = selected) {
  const range = (v, label) => `<input type="range" class="track-volume" min="0" max="100" value="${v}" style="--fill:${v}%" aria-label="${label}">`;
  return `<aside class="column" style="--c:${c.color}" aria-label="Channel ${c.name}">
    <header><button type="button" class="swatch" title="Colour of ${c.name}">${icon(c.icon)}</button><div><b>${c.name}</b><small>${c.about}</small></div><button type="button" class="quiet" title="Hide">${icon("x")}</button></header>
    <h3>Input</h3><div class="c-line">${knob(c.trim, 18, "Input trim", text(c.trim))}<span class="num">${text(c.trim)} dB</span><button type="button" class="phase wide">${icon("phase")}<span>Invert</span></button></div>
    <h3>Inserts ${add("insert")}</h3>${c.inserts.map(insert).join("")}
    <h3>Volume &amp; pan</h3><div class="c-line">${pan(c)}${ms(c)}<button type="button" class="num db">${text(c.db)}<i> dB</i></button></div>
    <h3>Sends ${add("send")}</h3>${c.sends.map((s) => `<div class="c-send"><span>${icon("arrow")}${s.to}</span><button type="button" class="tap${s.pre ? " pre" : ""}">${s.pre ? "PRE" : "POST"}</button><b class="num">${text(s.db)}</b>${range(place(s.db), "Send to " + s.to)}</div>`).join("")}
    <h3>Output</h3><button type="button" class="route">${icon("arrow")}<span>${c.out}</span>${icon("chevron")}</button>
  </aside>`;
}

export function strips(skin, full, withColumn) {
  const rows = {
    inserts: Math.max(...all.map((c) => c.inserts.length)),
    sends: Math.max(...all.map((c) => c.sends.length)),
  };
  const rail =
    full && skin === "d"
      ? `<div class="rail" aria-hidden="true"><div class="plate"></div><div class="sec s-input"><h3>Input</h3></div><div class="sec s-inserts"><h3>Inserts</h3>${'<div class="row blank"></div>'.repeat(rows.inserts)}</div><div class="sec s-sends"><h3>Sends</h3>${'<div class="row blank"></div>'.repeat(rows.sends)}</div><div class="sec s-output"><h3>Output</h3></div><div class="sec s-mix"><h3>Pan</h3></div></div>`
      : "";
  return `<div class="mx2 skin-${skin} track-mix ${full ? "full" : "compact"}">${withColumn ? column() : ""}${rail}<div class="strips">${channels.map((c) => strip(c, rows, full)).join("")}</div>${strip(master, rows, full)}</div>`;
}

// ---- f: the stage ---------------------------------------------------------------------------

export function stage(withColumn) {
  const onStage = channels.filter((c) => c.kind !== "drum");
  const x = (c) => 50 + c.pan * 0.46;
  // Channels at the same place stand side by side; a thin line leads to where they belong.
  const at = new Map();
  const taken = [];
  for (const c of onStage) {
    const y = 8 + place(c.db) * 0.84;
    let px = x(c);
    for (const step of [0, 7.5, -7.5, 15, -15, 22.5, -22.5, 30, -30, 37.5, -37.5]) {
      px = x(c) + step;
      if (!taken.some(([a, b]) => Math.abs(a - px) < 7.4 && Math.abs(b - y) < 24)) break;
    }
    taken.push([px, y]);
    at.set(c.name, [px, y]);
  }
  const lines = selected.sends
    .map((s) => {
      const [a, b] = at.get(selected.name);
      const [u, v] = at.get(s.to);
      return `<line class="${s.pre ? "pre" : ""}" x1="${a}%" y1="${100 - b}%" x2="${u}%" y2="${100 - v}%"/>`;
    })
    .join("");
  const labels = selected.sends
    .map((s) => {
      const [a, b] = at.get(selected.name);
      const [u, v] = at.get(s.to);
      // In the gap before the channel it goes to, where no other channel stands.
      const t = 1 - 7.5 / Math.max(15, Math.abs(u - a));
      return `<button type="button" class="wire num" style="left:${a + (u - a) * t}%;bottom:${b + (v - b) * t}%" title="Send to ${s.to}: drag to change">${text(s.db)}</button>`;
    })
    .join("");
  const homes = onStage
    .map((c) => {
      const [a, b] = at.get(c.name);
      return Math.abs(a - x(c)) > 1 ? `<line class="home" x1="${a}%" y1="${100 - b}%" x2="${x(c)}%" y2="${100 - b}%"/>` : "";
    })
    .join("");
  const pucks = onStage
    .map((c) => {
      const [a, b] = at.get(c.name);
      const level = place(Math.max(...c.level));
      return `<div class="puck k-${c.kind}${c.selected ? " selected" : ""}${c.mute ? " muted" : ""}" tabindex="0" style="left:${a}%;bottom:${b}%;--c:${c.color}" title="${c.name}: ${text(c.db)} dB, pan ${panText(c.pan)}">
        <div class="ring"><svg viewBox="0 0 48 48" aria-hidden="true"><circle class="ring-track" cx="24" cy="24" r="21"/><circle class="ring-level" cx="24" cy="24" r="21" pathLength="100" stroke-dasharray="${level} 200" transform="rotate(-90 24 24)"/></svg><span class="disc">${icon(c.icon)}</span></div>
        <span class="puck-name">${c.name}${c.mute ? " · M" : ""}</span><span class="puck-num num">${text(c.db)}</span>${c.selected ? ms(c) : ""}</div>`;
    })
    .join("");
  const grid = MARKS.filter(([db]) => ![5, -5, -40].includes(db))
    .map(([db, p]) => `<i class="${db === 0 ? "unity" : ""}" style="bottom:${8 + p * 0.84}%"><b>${db <= -100 ? "−∞" : (db > 0 ? "+" : "") + String(db).replace("-", "−")}</b></i>`)
    .join("");
  return `<div class="mx2 skin-f skin-d track-mix compact">${withColumn ? column() : ""}<div class="stage"><div class="floor">${grid}<em style="left:8%">L</em><em style="left:50%">C</em><em style="left:94%">R</em><svg class="wires" aria-hidden="true">${homes}${lines}</svg>${labels}${pucks}</div></div>${strip(master, { inserts: 0, sends: 0 }, false)}</div>`;
}
