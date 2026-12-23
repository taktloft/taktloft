// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #726 mock-ups: takes the Edit panel's real content apart into named blocks of HTML,
// so that the three prototypes (a-columns.js, b-scopes.js, c-detail.js) can lay the same
// controls out again. Runs in the app's page, once per tab (render.mjs switches the tabs).

window.mkHarvest = (tab) => {
  const root = document.querySelector(".inspector");
  for (const d of root.querySelectorAll("details")) d.open = true;
  // A clone keeps attributes, not what was typed or chosen.
  for (const i of root.querySelectorAll("input")) {
    if (i.type === "checkbox" || i.type === "radio") i.toggleAttribute("checked", i.checked);
    else i.setAttribute("value", i.value);
  }
  for (const s of root.querySelectorAll("select")) [...s.options].forEach((o) => o.toggleAttribute("selected", o.selected));
  for (const t of root.querySelectorAll("textarea")) t.textContent = t.value;

  const blocks = {};
  const add = (id, el) => {
    if (el) blocks[id] = (blocks[id] ?? "") + el.outerHTML;
  };
  const body = (id) => root.querySelector(`[data-section="${id}"] > .section-body`);
  if (tab === "note") {
    add("crumbs", root.querySelector(".edit-crumbs"));
    for (const g of root.querySelectorAll(".note-tab .palette-group")) {
      const copy = g.cloneNode(true);
      // Whammy bar, chord and lyrics fold inside Details: blocks of their own here.
      for (const fold of copy.querySelectorAll("details.edit-fold")) {
        blocks[fold.dataset.section.slice(5)] = fold.querySelector(".edit-fold-body").innerHTML;
        fold.remove();
      }
      add(g.dataset.group, copy);
    }
  }
  if (tab === "bar") {
    add("barActions", root.querySelector('[data-section="bar.actions"] .palette-group'));
    const fields = root.querySelector('[data-section="bar.fields"] .edit-fields');
    // The bar's rows by subject.
    let at = "signature";
    for (const row of fields?.children ?? []) {
      if (row.matches(".edit-bar-title")) continue;
      const text = row.textContent;
      if (/^Tempo/.test(text)) at = "tempo";
      else if (/^Section/.test(text)) at = "section";
      else if (/^Repeat start/.test(text)) at = "repeats";
      else if (/^Marks/.test(text)) at = "marks";
      add(at, row);
    }
    add("groove", body("bar.groove")?.firstElementChild);
    add("meter", body("bar.meter")?.firstElementChild);
  }
  if (tab === "track") {
    for (const s of ["info", "mix", "sound", "inserts", "notation", "tuning"]) add(`track.${s}`, body(`track.${s}`));
  }
  if (tab === "song") {
    for (const s of ["info", "tracks", "addTrack", "master"]) add(`song.${s}`, body(`song.${s}`));
    add("stylesheet", body("song.stylesheet"));
  }
  return blocks;
};
