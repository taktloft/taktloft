// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The mix shown in every mock-up of #695: the demo song's four tracks, a reverb bus and the
// main output, while playing. Levels are percentages of the meter's height.

export const GUITAR = "rgb(200 80 60)";
export const DRUMS = "rgb(70 120 220)";
export const BUS = "rgb(150 120 230)";

export const channels = [
  {
    name: "Guitar 1",
    sub: "Guitar, 6 strings",
    icon: "guitar",
    color: GUITAR,
    fader: 74,
    db: "0.0",
    pan: -20,
    panText: "L 20",
    trim: "0.0",
    inserts: [
      { name: "Taktloft DI", on: true },
      { name: "Amp sim", on: true },
    ],
    sends: [
      { to: "Reverb", db: "−12.0", fill: 55 },
      { to: "Delay", db: "−18.0", fill: 35, pre: true },
    ],
    out: "Main",
    level: [64, 60],
    selected: true,
  },
  {
    name: "Guitar 2",
    sub: "Guitar, 6 strings",
    icon: "guitar",
    color: GUITAR,
    fader: 70,
    db: "−1.5",
    pan: 20,
    panText: "R 20",
    trim: "0.0",
    inserts: [{ name: "Taktloft DI", on: true }],
    sends: [{ to: "Reverb", db: "−15.0", fill: 45 }],
    out: "Main",
    level: [55, 58],
  },
  {
    name: "Bass",
    sub: "Bass, 4 strings",
    icon: "guitar",
    color: GUITAR,
    fader: 72,
    db: "−0.5",
    pan: 0,
    panText: "C",
    trim: "+2.0",
    inserts: [{ name: "Compressor", on: false }],
    sends: [],
    out: "Main",
    level: [0, 0],
    mute: true,
  },
  {
    name: "Drums",
    sub: "Bus · 4 kit outputs",
    icon: "drums",
    color: DRUMS,
    fader: 74,
    db: "0.0",
    pan: 0,
    panText: "C",
    trim: "0.0",
    inserts: [],
    sends: [{ to: "Reverb", db: "−20.0", fill: 30 }],
    out: "Main",
    level: [78, 74],
    bus: true,
  },
  {
    name: "Reverb",
    sub: "Bus",
    icon: "bus",
    color: BUS,
    fader: 66,
    db: "−4.0",
    pan: 0,
    panText: "C",
    trim: "0.0",
    inserts: [{ name: "Plate reverb", on: true }],
    sends: [],
    out: "Main",
    level: [38, 41],
    bus: true,
  },
  {
    name: "Delay",
    sub: "Bus",
    icon: "bus",
    color: BUS,
    fader: 62,
    db: "−6.0",
    pan: 0,
    panText: "C",
    trim: "0.0",
    inserts: [{ name: "Tape delay", on: true }],
    sends: [],
    out: "Main",
    level: [22, 25],
    bus: true,
  },
];

export const master = {
  name: "Main",
  sub: "Output",
  icon: "out",
  color: "var(--primary)",
  fader: 74,
  db: "0.0",
  pan: 0,
  panText: "C",
  trim: "0.0",
  inserts: [{ name: "Limiter", on: true }],
  sends: [],
  out: "Speakers",
  level: [82, 80],
};

const paths = {
  guitar: '<circle cx="8" cy="16" r="5"/><path d="M11.5 12.5 19 5M17.5 2.5l4 4"/>',
  drums: '<ellipse cx="12" cy="8" rx="8" ry="3"/><path d="M4 8v8c0 1.7 3.6 3 8 3s8-1.3 8-3V8"/>',
  bus: '<path d="M4 6h10M4 12h10M4 18h10M14 6v12M14 12h6"/>',
  out: '<path d="M11 5 6 9H2v6h4l5 4V5zM15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14"/>',
  power: '<path d="M12 2v10M18.4 6.6a9 9 0 1 1-12.8 0"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  chevron: '<path d="m6 9 6 6 6-6"/>',
  right: '<path d="m9 18 6-6-6-6"/>',
  grip: '<circle cx="9" cy="6" r="1"/><circle cx="15" cy="6" r="1"/><circle cx="9" cy="12" r="1"/><circle cx="15" cy="12" r="1"/><circle cx="9" cy="18" r="1"/><circle cx="15" cy="18" r="1"/>',
  phase: '<circle cx="12" cy="12" r="7"/><path d="M6 18 18 6"/>',
  arrow: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  sliders: '<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M1 14h6M9 8h6M17 16h6"/>',
  panel: '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18"/>',
  x: '<path d="M18 6 6 18M6 6l12 12"/>',
  rows: '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18M15 3v18M3 9h18M3 15h18"/>',
  columns: '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 3v18M15 3v18"/>',
};

/** A Lucide-style icon (1.75 px stroke, as in the rest of the app). */
export const icon = (name, cls = "icon") =>
  `<svg class="${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name]}</svg>`;

/** The app's pan knob (same markup and classes as the track overview's). */
export function knob(pan, text) {
  const angle = (pan / 100) * 135;
  return `<div class="track-pan"><div class="knob" role="slider" tabindex="0" aria-label="Pan" aria-valuenow="${pan}" title="Pan: ${text}"><svg viewBox="0 0 36 36" aria-hidden="true"><circle class="knob-track" cx="18" cy="18" r="15"></circle><circle class="knob-body" cx="18" cy="18" r="11"></circle><line class="knob-pointer" x1="18" y1="18" x2="18" y2="9" transform="rotate(${angle} 18 18)"></line></svg></div><span>${text}</span></div>`;
}

/** The app's mute and solo buttons. */
export const muteSolo = (c) =>
  `<button type="button" class="mix-toggle mute" aria-pressed="${!!c.mute}" aria-label="Mute">M</button><button type="button" class="mix-toggle solo" aria-pressed="${!!c.solo}" aria-label="Solo">S</button>`;

/** A vertical fader with its scale and a stereo meter, drawn with the app's slider look. */
export function vfader(c, { scale = true } = {}) {
  const marks = [
    ["+10", 100],
    ["0", 74],
    ["−10", 52],
    ["−30", 26],
    ["−∞", 0],
  ];
  const sc = scale
    ? `<div class="vf-scale" aria-hidden="true">${marks.map(([t, p]) => `<span style="bottom:${p}%">${t}</span>`).join("")}</div>`
    : "";
  const meter = c.level
    .map((l) => `<i style="--l:${l}%;--p:${Math.min(100, l + 6)}%"></i>`)
    .join("");
  return `<div class="vf${scale ? "" : " no-scale"}" style="--v:${c.fader}%;--track-color:${c.color}">${sc}<div class="vf-track" role="slider" tabindex="0" aria-label="Volume" aria-valuetext="${c.db} dB"><div class="vf-fill"></div><div class="vf-thumb"></div></div><div class="vm" aria-hidden="true">${meter}</div></div>`;
}
