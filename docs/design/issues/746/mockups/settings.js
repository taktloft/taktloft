// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Set 1 (#745, #203): the settings. A a list of topics like Page and style, B tabs along the
// top, C the search with the settings in it. The rows that exist are the app's own, moved.

window.mk.style(`
  .page-style .settings-section { padding: 0; border: 0; }
  .page-style .settings-section > h2 { display: none; }
  .page-style .style-nav { width: 118px; }
  .t-tabs { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 2px; padding: 6px 8px 0; border-bottom: 1px solid var(--line); flex: none; }
  .page-style .t-tabs button { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px; height: 48px; min-width: 0; padding: 0; background: none; border: 0; border-bottom: 2px solid transparent; border-radius: 6px 6px 0 0; color: var(--muted); font-size: 11.5px; white-space: nowrap; }
  .page-style .t-tabs button.on { color: var(--primary-text); border-color: var(--primary); font-weight: 600; background: var(--primary-soft); }
  .page-style[data-low="true"] .t-tabs { padding-top: 0; }
  .page-style[data-low="true"] .t-tabs button { height: 28px; }
  .page-style[data-low="true"] .t-tabs button .icon { display: none; }
  .page-style .accent-custom { position: relative; display: block; width: 32px; height: 32px; border-radius: 9px; overflow: hidden; background: conic-gradient(#d33, #db3, #3b5, #3bd, #36d, #b3d, #d33); }
  .page-style .accent-swatch { position: relative; width: 32px; min-width: 32px; height: 32px; padding: 0; border: 0; border-radius: 9px; }
  .page-style .accent-swatch[aria-checked="true"] { box-shadow: 0 0 0 2px var(--panel), 0 0 0 4px var(--text); }
  .c-list { overflow: auto; padding: 4px 14px 10px; }
  .c-list .m-row { padding: 3px 8px; margin: 0 -8px; border-radius: 7px; }
  .c-list .m-row.on { background: var(--primary-soft); }
  .c-list .m-row small { color: var(--faint); margin-left: 8px; font-size: 11.5px; }
  .c-list .setting { min-height: 32px; }
  .c-key { height: 26px; padding: 0 9px; border: 1px solid var(--border); border-radius: 6px; background: var(--bg2); font-size: 12px; }
  .c-key.wait { border-color: var(--primary); color: var(--primary-text); box-shadow: 0 0 0 2px var(--primary-soft); }
`);

const test = '<button style="height:30px">Play a test sound</button>';
const AUDIO = () => `<h3 class="m-h">Output</h3>
  ${row("Device", sel(["System default (Headphones)", "USB interface, outputs 1–2", "Speakers"], 1))}
  ${row("Driver", sel(["WASAPI, shared", "WASAPI, exclusive"]))}
  ${row("Buffer size", sel(["64 samples (1.3 ms)", "128 samples (2.7 ms)", "256 samples (5.3 ms)", "512 samples (10.7 ms)"], 2), "Smaller reacts faster, larger avoids crackling.")}
  ${row("", test)}
  <h3 class="m-h">Input</h3>
  ${row("Device", sel(["None", "USB interface, input 1", "Microphone"], 1), "The tuner listens to it. Nothing is recorded.")}
  ${row("Level", '<span class="m-level" style="width:150px"></span>')}`;
const NOTATION = () => `<h3 class="m-h">Warn about</h3>${row("Bars that are too full or too short", sw())}${row("Notes the instrument can't play", sw(), "Marked in the score, never changed.")}`;

/** The app's own section, taken out of the long list. */
const real = (id) => $(`.settings-section[data-section="${id}"]`);
const heading = (text) => el(`<h3 class="m-h">${text}</h3>`);

async function panel(state) {
  if (state === "start") {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: ",", ctrlKey: true, bubbles: true }));
    await wait(500);
    if (!$("#settings-dialog")) $$("button").find((b) => /settings/i.test(b.title + b.ariaLabel))?.click();
    await wait(500);
    $("#settings-dialog").style.overflow = "hidden";
    return $("#settings-dialog .settings");
  }
  const dock = window.taktloft.dock;
  dock.show("settings");
  await wait(500);
  if (state === "docked") {
    dock.moveTo("settings", "right");
    await wait(300);
    dock.api.getPanel("settings").group.api.setSize({ width: 300 });
    await wait(400);
  }
  return $(".settings");
}

function shell(content, html) {
  const box = content.getBoundingClientRect();
  const w = box.width / zoomOf();
  const h = box.height / zoomOf();
  const p = into(content, `<div class="page-style" style="height:100%" data-narrow="${w < 420}" data-low="${h < 330}">${html(w < 420, h < 330)}</div>`);
  if (content.closest("#settings-dialog")) p.style.height = "560px";
  document.activeElement?.blur();
  return p;
}

const TOPICS = ["General", "Appearance", "Audio", "Playback", "Notation", "Status bar", "Instruments", "Shortcuts"];

const VARIANTS = {
  async a(state) {
    const on = state === "shortcuts" ? "Shortcuts" : state === "start" ? "General" : state === "checks" ? "Notation" : "Audio";
    const p = shell(await panel(state), (narrow) => `
      <div class="style-top">${narrow ? sel(TOPICS, TOPICS.indexOf(on), 'class="style-subject"') : ""}
        <label class="style-search">${window.mk.ICONS.search}<input type="search" placeholder="Search settings"></label></div>
      <div class="style-middle">${narrow ? "" : `<nav class="style-nav">${TOPICS.map((t) => `<button aria-pressed="${t === on}">${t}</button>`).join("")}</nav>`}
        <div class="style-body"></div></div>`);
    const body = $(".style-body", p);
    if (on === "Shortcuts") body.append(real("shortcuts"));
    else if (on === "General") {
      body.append(heading("Language"), real("general"), heading("Updates"), el(`<div>${row("Check for updates automatically", sw(), "Taktloft only tells you. Nothing is installed until you say so.")}${row("Also offer pre-releases", sw(false))}</div>`));
    } else body.innerHTML = on === "Notation" ? NOTATION() : AUDIO();
  },

  async b(state) {
    const on = state === "shortcuts" ? 4 : state === "start" ? 1 : state === "checks" ? 3 : 2;
    const tabs = [["General", "globe"], ["Look", "look"], ["Sound", "sound"], ["Score", "score"], ["Keys", "keys"]];
    const p = shell(await panel(state), () => `<div class="t-tabs">${tabs.map(([t, i], n) => `<button class="${n === on ? "on" : ""}">${ICON[i]}<span>${t}</span></button>`).join("")}</div>
      <div class="style-body" style="padding-top:8px"></div>`);
    const body = $(".style-body", p);
    // Two rows of Appearance are about the score.
    const own = ["scoreSize", "trackHeaders"].map((id) => $(`[data-setting="${id}"]`));
    for (const r of own) r.remove();
    if (on === 4) body.append(real("shortcuts"));
    else if (on === 3) {
      body.innerHTML = NOTATION();
      const section = el('<section class="settings-section"></section>');
      section.append(...own);
      body.append(heading("Score"), section);
    } else if (on === 1) body.append(heading("Appearance"), real("appearance"), heading("Status bar"), real("statusbar"));
    else {
      body.innerHTML = AUDIO();
      body.append(heading("Playback"), real("playback"));
    }
  },

  async c(state) {
    if (state !== "start") await panel(state);
    else await panel("start");
    const look = real("appearance");
    const theme = $('[data-setting="theme"]', look);
    const size = $('[data-setting="uiSize"]', look);
    for (const s of [theme, size]) $(".setting-hint", s)?.remove();
    const typed = { open: "", start: "", typed: "buf", shortcuts: "palm" }[state];
    const small = room().h < 330;
    const at = (label, where, control, cls = "", hint = "") => row(`${label}<small>${where}</small>`, control, hint).replace("m-row", `m-row ${cls}`);
    const body = {
      typed: `<div class="search-group" style="padding-left:0">Settings</div>${at("<b>Buf</b>fer size", "Audio", sel(["256 samples (5.3 ms)"]), "on", "Smaller reacts faster, larger avoids crackling.")}
        <div class="search-group" style="padding-left:0">Close to it</div>${at("Output device", "Audio", sel(["USB interface, outputs 1–2"]))}${at("Driver", "Audio", sel(["WASAPI, shared"]))}${at("Input device", "Audio", sel(["USB interface, input 1"]))}`,
      shortcuts: `<div class="search-group" style="padding-left:0">Shortcuts</div>${at("<b>Palm</b> mute", "Note", '<button class="c-key wait">Press the new key…</button>', "on", "Esc keeps P. If the key is taken, Taktloft says by what.")}`,
    }[state];
    $("#settings-dialog")?.close();
    if (state !== "start") window.taktloft.dock.hide("settings");
    const layer = el(`<div class="search-backdrop" style="${small ? "padding-top:8px" : ""}"><div class="search-dialog" style="font-size:13px;max-height:calc(100vh / var(--ui-zoom) - ${small ? 16 : 96}px);width:min(640px, calc(100vw / var(--ui-zoom) - 20px))">
      <div class="search-field">${window.mk.ICONS.search}<input value="${typed}" placeholder="Search settings, or choose a topic"><kbd>Esc</kbd></div>
      <div class="search-chips" style="${small ? "flex-wrap:nowrap;overflow-x:auto" : ""}">${["Often used", ...TOPICS].map((t, i) => `<button style="flex:none" aria-pressed="${!typed && i === 0}">${t}</button>`).join("")}</div>
      <div class="c-list">${body ?? ""}</div>
      ${small ? "" : `<p class="search-help">${state === "shortcuts" ? "Every command is found here, with its key." : "↑ ↓ choose a row · ← → change it · a topic shows all of its settings"}</p>`}</div></div>`);
    document.body.append(layer);
    if (!body) {
      const list = $(".c-list", layer);
      list.append(theme, size, el(`<div>${at("Output device", "", sel(["USB interface, outputs 1–2"]))}${at("Buffer size", "", sel(["256 samples (5.3 ms)"]))}${at("Metronome volume", "", range(70, "0 dB"))}${at("Count-in", "", sel(["One bar"]))}${at("Language", "", sel(["System default (English)"]))}</div>`));
    }
    layer.querySelector("input").blur();
  },
};

window.mkShow = async (variant, state) => {
  if (state !== "start") scrollHome();
  await VARIANTS[variant](state);
};
