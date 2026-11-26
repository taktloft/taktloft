// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #99 mockups: sets the theme (?theme=light|dark), puts a screenshot of the app (demo
// song) behind the mockup panel, hides the explanatory callouts with ?callouts=0, and draws
// the icons (<i data-i="name"></i>; paths as in Lucide, ISC licence, plus two of our own).

const params = new URLSearchParams(location.search);
const theme = params.get("theme") ?? "light";
document.documentElement.dataset.theme = theme;
document.body.style.backgroundImage = `url("../current-window-${theme}.png")`;
if (params.get("callouts") === "0") for (const c of document.querySelectorAll(".callout")) c.remove();
// ?state=…: one page holds several states; elements with data-show="a b" appear only in those.
const state = params.get("state") ?? document.body.dataset.states.split(" ")[0];
document.body.dataset.state = state;
for (const el of document.querySelectorAll("[data-show]")) if (!el.dataset.show.split(" ").includes(state)) el.remove();

const ICONS = {
  search: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
  pin: '<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>',
  right: '<path d="m9 18 6-6-6-6"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  x: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
  note: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>',
  bar: '<path d="M2 7h20M2 12h20M2 17h20"/><path d="M6 5v14M18 5v14"/>',
  guitar:
    '<path d="m11.9 12.1 4.514-4.514"/><path d="M20.1 2.3a1 1 0 0 0-1.4 0l-1.114 1.114A2 2 0 0 0 17 4.828v1.344a2 2 0 0 1-.586 1.414A2 2 0 0 1 17.828 7h1.344a2 2 0 0 0 1.414-.586L21.7 5.3a1 1 0 0 0 0-1.4z"/><path d="m6 16 2 2"/><path d="M8.2 9.9C8.7 8.8 9.8 8 11 8c2.8 0 5 2.2 5 5 0 1.2-.8 2.3-1.9 2.8l-.9.4A2 2 0 0 0 12 18a4 4 0 0 1-4 4c-3.3 0-6-2.7-6-6a4 4 0 0 1 4-4 2 2 0 0 0 1.8-1.2z"/>',
  song: '<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><circle cx="10" cy="16" r="2"/><path d="M12 16v-5l3 1"/>',
  out: '<path d="M7 7h10v10"/><path d="M7 17 17 7"/>',
  history: '<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/><path d="M12 7v5l4 2"/>',
  minus: '<path d="M5 12h14"/>',
  plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
  sliders: '<path d="M4 21v-7M4 10V3M12 21v-9M12 8V3M20 21v-5M20 12V3M2 14h4M10 8h4M18 16h4"/>',
};

for (const el of document.querySelectorAll("i[data-i]")) {
  el.classList.add("ic");
  el.innerHTML = `<svg viewBox="0 0 24 24">${ICONS[el.dataset.i] ?? ""}</svg>`;
}
