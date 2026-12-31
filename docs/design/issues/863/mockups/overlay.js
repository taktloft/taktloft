// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Issue #863, runs in the page: takes the app to the place of an undone change and draws the
// highlight of a mock-up over it. a: the place only; b: with a tag that names the change;
// c: with the list of steps that opens while Ctrl is held.

/* global window, document */
window.mock863 = {
  /** Selects three notes in bar `bar` of the first track and brings them into view. */
  async score(bar) {
    const view = window.taktloft.view;
    window.taktloft.editorApi.goTo(0, bar);
    await new Promise((r) => setTimeout(r, 500));
    const column = view.columns.get(bar);
    const beats = column.beats.filter((b) => b.staff === 0 && b.voice === 0 && b.noteCount > 0).slice(1, 4);
    const found = beats.flatMap((beat) =>
      column.notes.slice(beat.firstNote, beat.firstNote + beat.noteCount).map((note) => ({ beat, note })),
    );
    view.placeCursorOnStaff(0, bar, beats[0].id);
    view.selectNotes(found.map(({ beat, note }) => ({ id: note.id, pos: { column: bar, bar: column.bars[beat.bar].id, beat: beat.id }, staff: 0 })));
    // All of the selection in view: in a narrow window bar 14's start isn't enough.
    const middle = beats.reduce((sum, b) => sum + view.columnX(bar) + b.x, 0) / beats.length;
    if (innerWidth < 500) view.x = middle - view.widthInStaffSpaces / 2;
    view.requestDraw();
    await new Promise((r) => setTimeout(r, 300));
    const canvas = [...document.querySelectorAll("canvas")].sort((a, b) => b.clientWidth * b.clientHeight - a.clientWidth * a.clientHeight)[0];
    const r = canvas.getBoundingClientRect();
    const xs = beats.map((b) => r.x + (view.columnX(bar) + b.x - view.x) * view.scale);
    const ys = found.map(({ note }) => r.y + (view.columnY(bar) + note.yTab - view.y) * view.scale);
    return { x: Math.min(...xs) - 8, y: Math.min(...ys) - 8, right: Math.max(...xs) + 8, bottom: Math.max(...ys) + 8 };
  },
  /** Shows the volume fader of a place, focused, as after undoing a change made there. */
  async control(place) {
    const dock = window.taktloft.dock;
    if (place !== "header") {
      dock.show?.(place);
      dock.api.getPanel(place).api.setActive();
    }
    await new Promise((r) => setTimeout(r, 500));
    const root = { header: ".track-header-mix", overview: ".overview", mixer: ".channel-strip" }[place];
    const all = [...document.querySelectorAll(root)];
    const box = place === "overview" ? all[0] : all[Math.min(1, all.length - 1)];
    const fader = box.querySelector('.fader-block [role="slider"]:not(.knob), .fader-block input[type="range"], input.track-volume');
    fader.scrollIntoView({ block: "nearest", inline: "nearest" });
    fader.focus({ preventScroll: true });
    await new Promise((r) => setTimeout(r, 200));
    const r = fader.getBoundingClientRect();
    return { x: r.x, y: r.y, right: r.right, bottom: r.bottom, control: true };
  },
  draw(variant, at, text, icon) {
    const zoom = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
    const layer = document.createElement("div");
    layer.className = "m863";
    document.body.append(layer);
    if (at.control) {
      const ring = document.createElement("div");
      ring.className = "m863-ring";
      Object.assign(ring.style, { left: `${at.x - 6}px`, top: `${at.y - 6}px`, width: `${at.right - at.x + 12}px`, height: `${at.bottom - at.y + 12}px` });
      layer.append(ring);
    }
    if (variant === "a") return;
    const box = document.createElement("div");
    box.className = variant === "b" ? "m863-tag" : "m863-steps";
    box.style.zoom = zoom;
    if (variant === "b") {
      box.innerHTML = `${icon.undo}<span><b>Undone</b> ${text.what}</span>${text.from ? `<span class="m863-values"><s>${text.from}</s> → <b>${text.to}</b></span>` : ""}<button type="button">Redo <kbd>Ctrl+Y</kbd></button>`;
    } else {
      const rows = [
        ["Insert 2 bars", "Vocals · bar 9", "redo"],
        ["Volume −3.0 → 0.0 dB", "Mixer · Vocals", "redo"],
        [text.what, text.where, "now"],
        ["Tempo 128 → 132", "Automation · bar 5", ""],
        ["Palm mute on 6 notes", "Guitar 1 · bar 7", ""],
        ["Pan C → 15 R", "Track overview · Lead guitar", ""],
      ];
      box.innerHTML =
        `<header>${icon.undo}<b>Changes</b><span>hold <kbd>Ctrl</kbd>: <kbd>Z</kbd> back, <kbd>Y</kbd> forward</span></header><ol>` +
        rows.map(([what, where, state]) => `<li class="${state}"${state === "now" ? ' aria-current="step"' : ""}><span>${what}</span><small>${where}</small></li>`).join("") +
        "</ol>";
    }
    layer.append(box);
    // Below the place, above it if there is no room, and always inside the window.
    const w = innerWidth;
    const h = innerHeight;
    const r = box.getBoundingClientRect();
    let left;
    let top;
    if (variant === "b") {
      left = Math.min(Math.max(at.x, 6), w - r.width - 6);
      top = at.bottom + 14 + r.height > h ? at.y - r.height - 14 : at.bottom + 14;
    } else {
      // The list keeps clear of the place: on the side with more room.
      left = (at.x + at.right) / 2 > w / 2 ? 12 : w - r.width - 12;
      top = (at.y + at.bottom) / 2 > h / 2 ? 12 : h - r.height - 12;
    }
    Object.assign(box.style, { left: `${Math.max(left, 4) / zoom}px`, top: `${Math.max(top, 4) / zoom}px` });
    const b = box.getBoundingClientRect();
    return { inside: b.left >= 0 && b.top >= 0 && b.right <= w + 1 && b.bottom <= h + 1, covers: b.left < at.right && b.right > at.x && b.top < at.bottom && b.bottom > at.y };
  },
};
