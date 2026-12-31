// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What edges.mjs runs in the page: which controls can't be reached, are cut off or covered.

/** The controls under `root` (a selector; the whole page when null) that can't be reached or
 * clicked, and how the page scrolls. Runs in the page. */
export function inspect(rootSelector) {
  const SELECTOR =
    'button, input:not([type="hidden"]), select, textarea, a[href], [role="tab"], [role="button"], [role="slider"], [role="menuitem"], [role="menuitemradio"], [role="menuitemcheckbox"], [role="checkbox"], [role="radio"], [role="switch"]';
  const root = rootSelector ? document.querySelector(rootSelector) : document.body;
  const vw = document.documentElement.clientWidth;
  const vh = document.documentElement.clientHeight;
  const name = (el) => {
    const label = el.getAttribute("aria-label") || el.getAttribute("title") || el.textContent?.trim().slice(0, 30) || "";
    const id = el.id ? `#${el.id}` : "";
    const cls = !id && typeof el.className === "string" && el.className ? `.${el.className.trim().split(/\s+/)[0]}` : "";
    return `${el.tagName.toLowerCase()}${id}${cls}${label ? ` "${label.replace(/\s+/g, " ")}"` : ""}`;
  };
  const shown = (el) => {
    if (el.getClientRects().length === 0) return false;
    const style = getComputedStyle(el);
    if (style.visibility === "hidden" || style.opacity === "0") return false;
    if (el.closest('[aria-hidden="true"], [inert], dialog:not([open])')) return false;
    // The content of a closed <details> is folded away (its summary stays).
    const fold = el.closest("details:not([open])");
    if (fold && !el.closest("summary")) return false;
    return true;
  };
  // Floating panels lie over the dock by design (they can be moved), and so does the compact
  // layout's sheet (it can be dragged lower or closed, #647): what they cover counts as
  // reachable. The track names beside the score and the drum grid move with their own camera
  // (a transform, no DOM scroll): they count as boxes that scroll.
  const floating = window.taktloft.dock.api.groups
    .filter((g) => g.api.location.type === "floating")
    // The whole floating box, with its resize handles (they lie a few pixels over its edges).
    .map((g) => g.element.closest(".dv-resize-container") ?? g.element.parentElement ?? g.element);
  const sheet = document.getElementById("panel-sheet");
  if (sheet && !sheet.hidden) floating.push(sheet);
  // So does the mixer's channel column in a narrow panel (#695): Esc, its button or going on to a
  // strip closes it.
  const column = document.querySelector('.console[data-column="sheet"] .channel-column');
  if (column) floating.push(column);
  // And the bar at the drum grid's selection (#888): Esc ends the selection.
  const bar = document.querySelector('.drumgrid-selection-bar[data-place="float"]');
  if (bar) floating.push(bar);
  const SCROLLS_WITH_SCORE = ".track-headers, .drumgrid";
  const problems = [];
  let controls = 0;
  for (const el of root ? root.querySelectorAll(SELECTOR) : []) {
    if (!shown(el)) continue;
    // Controls inside another control (a button in a tab) are checked with it.
    if (el.parentElement?.closest(SELECTOR) && el.parentElement.closest(SELECTOR) !== el) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) continue;
    controls++;
    // Walk out through the ancestors that clip. One that scrolls on an axis can bring the
    // control into its own box on that axis: from there on the control counts as being there
    // (its start at the box's start). One that doesn't scroll and cuts the control cuts it off.
    // [left, top, right, bottom] ends as the part that is visible now, for the click.
    let [x0, y0, x1, y1] = [r.left, r.top, r.right, r.bottom];
    let [left, top, right, bottom] = [r.left, r.top, r.right, r.bottom];
    let reachable = true;
    let cutBy = null;
    let inCamera = false;
    for (let a = el.parentElement; a && a !== document.documentElement; a = a.parentElement) {
      const s = getComputedStyle(a);
      const camera = a.matches(SCROLLS_WITH_SCORE);
      inCamera ||= camera;
      const clipX = camera || s.overflowX !== "visible";
      const clipY = camera || s.overflowY !== "visible";
      if (!clipX && !clipY) {
        if (s.position === "fixed") break;
        continue;
      }
      const ar = a.getBoundingClientRect();
      const scrollsX = camera || (/auto|scroll/.test(s.overflowX) && a.scrollWidth > a.clientWidth + 1);
      const scrollsY = camera || (/auto|scroll/.test(s.overflowY) && a.scrollHeight > a.clientHeight + 1);
      // Cut means less than half of it shows: a handle half over an edge (an automation point
      // at bar 1) can still be grabbed.
      const showsX = Math.min(x1, ar.right) - Math.max(x0, ar.left);
      const showsY = Math.min(y1, ar.bottom) - Math.max(y0, ar.top);
      // A box that scrolls brings in all of a control, also one that shows in part.
      if (clipX && scrollsX && (x0 < ar.left - 1 || x1 > ar.right + 1)) [x0, x1] = [ar.left, ar.left + Math.min(x1 - x0, ar.width)];
      else if (clipX && !scrollsX && showsX < (x1 - x0) / 2) {
        reachable = false;
        cutBy ??= name(a);
      }
      if (clipY && scrollsY && (y0 < ar.top - 1 || y1 > ar.bottom + 1)) [y0, y1] = [ar.top, ar.top + Math.min(y1 - y0, ar.height)];
      else if (clipY && !scrollsY && showsY < (y1 - y0) / 2) {
        reachable = false;
        cutBy ??= name(a);
      }
      if (clipX) [left, right] = [Math.max(left, ar.left), Math.min(right, ar.right)];
      if (clipY) [top, bottom] = [Math.max(top, ar.top), Math.min(bottom, ar.bottom)];
      // The message stack is in the browser's top layer: no ancestor above it clips it.
      if (a.matches(".message-stack")) break;
      // Nor does one clip a box with a fixed position (a menu that opens from the ⋯ menu); if
      // something did, the click below would miss the control.
      if (s.position === "fixed") break;
    }
    // The window: the page itself may scroll (checked on its own below).
    const pageScrollsX = document.documentElement.scrollWidth > vw + 1;
    const pageScrollsY = document.documentElement.scrollHeight > vh + 1;
    if ((x1 > vw + 1 || x0 < -1) && !pageScrollsX && !inCamera) {
      reachable = false;
      cutBy ??= "the window";
    }
    // A message in the stack that scrolls (the stack is higher than the window) is brought in by
    // scrolling the stack: the stack itself is checked to lie inside the window.
    const stack = el.closest(".message-stack");
    const inScrollingStack = !!stack && stack.scrollHeight > stack.clientHeight + 1;
    if ((y1 > vh + 1 || y0 < -1) && !pageScrollsY && !inCamera && !inScrollingStack) {
      reachable = false;
      cutBy ??= "the window";
    }
    [left, top, right, bottom] = [Math.max(left, 0), Math.max(top, 0), Math.min(right, vw), Math.min(bottom, vh)];
    if (!reachable) {
      problems.push(`${name(el)} is cut off by ${cutBy} with no way to scroll to it`);
      continue;
    }
    // In view (at least 4 px of it): the click at the middle of the visible part reaches it.
    if (right - left < 4 || bottom - top < 4) continue;
    const x = (left + right) / 2;
    const y = (top + bottom) / 2;
    const hit = document.elementFromPoint(x, y);
    // A label that belongs to the control counts as the control.
    const label = hit?.closest("label");
    if (hit && (el === hit || el.contains(hit) || hit.contains(el) || (label && (label.control === el || label.contains(el))))) continue;
    // A sash (the strip that resizes two areas) lies a few pixels over their edges by design.
    if (hit && (hit.closest(".dv-floating-titlebar, .dv-sash") || floating.some((f) => f.contains(hit) && !f.contains(el)))) continue;
    problems.push(`${name(el)} is covered by ${hit ? name(hit) : "nothing"} at its middle (${Math.round(x)},${Math.round(y)})`);
  }
  return {
    controls,
    problems,
    scrollWidth: document.documentElement.scrollWidth,
    scrollHeight: document.documentElement.scrollHeight,
    vw,
    vh,
  };
}
