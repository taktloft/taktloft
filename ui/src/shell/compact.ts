// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The compact layout (#647): when the window is too small for the interface size (room.ts),
// the Desk makes way for one top bar (logo, song name, play and stop, bar and time, ⋯ for
// everything else, the gear), the score over the whole window, and the rail as a bar with
// labels at the bottom; a panel opens as the sheet over the score (sheet.ts, dock.ts). A larger
// window brings the Desk back as it was. Also sets `data-width` on the body: the toolbar's rules
// for narrow windows look at layout px, not at the window (a media query would).

import "./compact.css";
import { UI_BASE } from "../app/settings";
import { m } from "../i18n";
import { setIconButton } from "../icon";
import type { Dock } from "./docktypes";
import { roomOf } from "./room";

/** What moves where in the compact layout: [element id, the id of its compact parent]. */
const MOVES = [
  ["play", "compact-play"],
  ["stop", "compact-play"],
  ["song-tabs-holder", "more-menu"],
  ["transport", "more-menu"],
  ["theme", "more-menu"],
] as const;

/** The interface size as a factor (1 = 100 %, 2 = 200 %): --ui-zoom is that times UI_BASE. */
function uiSize(): number {
  return (Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || UI_BASE) / UI_BASE;
}

export interface CompactHooks {
  /** After a switch: the score's size changed. */
  resize(): void;
  /** The focus was in a part that went away. */
  focusScore(): void;
  /** Puts the bar and time display into `holder`; returns the function that takes it away. */
  showLcd(holder: HTMLElement): () => void;
}

/** Switches between the Desk and the compact layout as the window and the interface size
 *  change. */
export function installCompactLayout(dock: Dock, hooks: CompactHooks): void {
  const body = document.body;
  const more = document.getElementById("more") as HTMLButtonElement;
  const menu = document.getElementById("more-menu") as HTMLElement;
  const workspace = document.getElementById("workspace");
  const homes = new Map<string, Comment>();
  const lcdHolder = document.getElementById("compact-lcd");
  let hideLcd: (() => void) | null = null;
  setIconButton(more, "ellipsis", m.compactMore());
  more.setAttribute("aria-haspopup", "true");
  more.setAttribute("aria-controls", "more-menu");
  menu.setAttribute("aria-label", m.compactMore());

  const setMenu = (open: boolean) => {
    menu.hidden = !open;
    more.setAttribute("aria-expanded", String(open));
  };
  setMenu(false);
  more.addEventListener("click", () => setMenu(menu.hasAttribute("hidden")));
  // Esc in the menu or on its button closes it.
  menu.parentElement?.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.defaultPrevented || menu.hidden) return;
    event.preventDefault();
    setMenu(false);
    more.focus();
  });
  // A click on the score or the bottom bar closes the menu (one in a menu it opened doesn't).
  workspace?.addEventListener("pointerdown", () => setMenu(false));
  // So does a choice in it that leads elsewhere: to a panel, or back to the score.
  workspace?.addEventListener("focusin", () => setMenu(false));

  function move(on: boolean): void {
    for (const [id, to] of MOVES) {
      const element = document.getElementById(id);
      const parent = document.getElementById(to);
      if (!element || !parent) continue;
      if (on) {
        const home = document.createComment(id);
        element.replaceWith(home);
        homes.set(id, home);
        parent.append(element);
      } else {
        homes.get(id)?.replaceWith(element);
        homes.delete(id);
      }
    }
  }

  let compact = false;
  const update = () => {
    const room = roomOf(window.innerWidth, window.innerHeight, uiSize());
    body.dataset.width = room.widthClass;
    body.toggleAttribute("data-tight", room.tight);
    if (room.compact === compact) return;
    compact = room.compact;
    setMenu(false);
    move(compact);
    hideLcd?.();
    hideLcd = compact && lcdHolder ? hooks.showLcd(lcdHolder) : null;
    if (compact) body.dataset.compact = "true";
    else delete body.dataset.compact;
    dock.setCompact(compact);
    // The focus was in a panel that stepped aside (or came back hidden behind nothing).
    const active = document.activeElement as HTMLElement | null;
    if (active && active !== body && active.getClientRects().length === 0) hooks.focusScore();
    requestAnimationFrame(() => hooks.resize());
  };
  window.addEventListener("resize", update);
  // The interface size is a style on the root (settings.ts sets --ui-zoom).
  new MutationObserver(update).observe(document.documentElement, { attributes: true, attributeFilter: ["style"] });
  update();
}
