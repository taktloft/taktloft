// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Builds one mockup of issue 95 from a real screenshot of the demo song (../raw/) and an overlay.
// URL: option-N.html?mode=screen|page&state=top|scrolled&theme=light|dark
// Geometry is in staff spaces (8 px each at 100 % zoom), taken from the engine's layout of the
// demo song (raw/geometry.json): a system is 117.5 spaces tall and has 4 tracks; the page view
// puts the systems 123.5 apart; everything starts 2 spaces below the top of the view.

const q = new URLSearchParams(location.search);
const mode = q.get("mode") ?? "screen";
const state = q.get("state") ?? "top";
const theme = q.get("theme") ?? "light";
document.documentElement.dataset.theme = theme;

const S = 8;
const MARGIN = 2;
const PITCH = 123.5;
const SCROLL = state === "scrolled" ? 50 : 0; // vertical scroll in spaces
const VIEW_H = 721;
// Track boundaries inside a system (in the blank gaps between the tracks' ink) and its end.
const B = [0, 41, 72, 98, 117.5];
// Staves of each track: [top of the notation staff, bottom of the tab staff] (spaces).
const STAVES = [
  [13.7, 35.4],
  [45.4, 65.2],
  [75.2, 92],
  [104.5, 108.5],
];

const TRACKS = [
  { name: "Guitar 1", short: "Gtr 1", kind: "Guitar", sub: "Guitar · 6 strings", icon: "guitar" },
  { name: "Guitar 2", short: "Gtr 2", kind: "Guitar", sub: "Guitar · 6 strings", icon: "guitar" },
  { name: "Bass", short: "Bass", kind: "Bass", sub: "Bass · 4 strings", icon: "guitar" },
  { name: "Drums", short: "Dr", kind: "Drums", sub: "Drums", icon: "drum" },
];

// Lucide 0.460.0 (ISC), as in ui/src/lucide.ts.
const ICONS = {
  guitar:
    '<path d="m11.9 12.1 4.514-4.514"/><path d="M20.1 2.3a1 1 0 0 0-1.4 0l-1.114 1.114A2 2 0 0 0 17 4.828v1.344a2 2 0 0 1-.586 1.414A2 2 0 0 1 17.828 7h1.344a2 2 0 0 0 1.414-.586L21.7 5.3a1 1 0 0 0 0-1.4z"/><path d="m6 16 2 2"/><path d="M8.2 9.9C8.7 8.8 9.8 8 11 8c2.8 0 5 2.2 5 5 0 1.2-.8 2.3-1.9 2.8l-.9.4A2 2 0 0 0 12 18a4 4 0 0 1-4 4c-3.3 0-6-2.7-6-6a4 4 0 0 1 4-4 2 2 0 0 0 1.8-1.2z"/><circle cx="11.5" cy="12.5" r=".5" fill="currentColor"/>',
  drum: '<path d="m2 2 8 8"/><path d="m22 2-8 8"/><ellipse cx="12" cy="9" rx="10" ry="5"/><path d="M7 13.4v7.9"/><path d="M12 14v8"/><path d="M17 13.4v7.9"/><path d="M2 9v8a10 5 0 0 0 20 0V9"/>',
};
export function icon(name, size) {
  return `<span class="ic" style="width:${size}px;height:${size}px"><svg viewBox="0 0 24 24">${ICONS[name]}</svg></span>`;
}

/** Image and stage for one option; `dy` shifts the score down (room the option adds). */
export function stage({ width, dy = 0, left = 0 }) {
  const el = document.getElementById("stage");
  el.style.width = width + left + "px";
  const suffix = width === 1280 ? "" : "-w" + width;
  const img = new Image();
  img.src = `../raw/${mode}-${state}-${theme}${suffix}.png`;
  img.style.left = left + "px";
  img.style.top = dy + "px";
  img.style.width = width + "px";
  el.append(img);
  document.title = `option ${document.body.dataset.opt}`;
  return el;
}

/**
 * The tracks in view: for every system (the horizontal view has one, the page view as many as
 * fit) and track, the band `top`..`bottom` in px of the view and the `first` flag of the first
 * track of a system. `dy` is the shift the option makes to the score.
 */
export function bands(dy = 0) {
  const out = [];
  const systems = mode === "page" ? 3 : 1;
  for (let s = 0; s < systems; s++) {
    const origin = (MARGIN + s * PITCH - SCROLL) * S + dy;
    for (let k = 0; k < 4; k++) {
      const top = origin + (k === 0 ? -MARGIN : B[k]) * S;
      const bottom = origin + (k === 3 ? B[4] + (PITCH - B[4]) : B[k + 1]) * S;
      if (bottom < -40 || top > VIEW_H + 40) continue;
      out.push({
        system: s,
        k,
        top,
        bottom,
        staffTop: origin + STAVES[k][0] * S,
        staffBottom: origin + STAVES[k][1] * S,
        t: TRACKS[k],
      });
    }
  }
  return out;
}

/** Where a sticky label of `band` sits: `inset` below the top of its visible part, but never
 * below its band's end (it is pushed up by the next track, like a sticky table header). */
export function sticky(band, height, inset) {
  const top = Math.max(band.top + inset, inset);
  return Math.min(top, band.bottom - height - inset);
}

export function el(tag, cls, html, style) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html) e.innerHTML = html;
  if (style) Object.assign(e.style, style);
  return e;
}
