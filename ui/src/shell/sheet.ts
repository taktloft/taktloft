// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The sheet of the compact layout (#647): one panel over the lower part of the score. Its top
// edge can be dragged (or moved with the arrow keys) higher or lower; the close button, Esc in
// the panel and a second tap on the panel's button in the bottom bar close it. Not modal: the
// score above it still takes clicks and keys. dock.ts puts the panel's element in and takes
// it back out.

import { m } from "../i18n";
import { iconSvg } from "../icon";
import { clampShare, SHEET_DEFAULT, sheetShare } from "./room";

const SHARE_KEY = "sheetShare";

export interface PanelSheet {
  /** Where the panel puts buttons of its own (`PanelHandle.header`). */
  actions: HTMLElement;
  /** Shows `content` (a panel's element) in the sheet, named `title`. */
  show(content: HTMLElement, title: string): void;
  hide(): void;
}

function loadShare(): number {
  try {
    const stored = localStorage.getItem(SHARE_KEY);
    return stored === null ? SHEET_DEFAULT : clampShare(Number(stored));
  } catch {
    return SHEET_DEFAULT;
  }
}

/** The sheet inside `host` (the dock); `close` is called by its close button. */
export function createSheet(host: HTMLElement, close: () => void): PanelSheet {
  const sheet = document.createElement("section");
  sheet.id = "panel-sheet";
  sheet.setAttribute("role", "dialog");
  sheet.setAttribute("aria-modal", "false");
  sheet.hidden = true;
  const head = document.createElement("div");
  head.className = "sheet-head";
  const edge = document.createElement("div");
  edge.className = "sheet-edge";
  const aria = { role: "separator", "aria-orientation": "horizontal", "aria-valuemin": "20", "aria-valuemax": "100" };
  for (const [name, value] of Object.entries(aria)) edge.setAttribute(name, value);
  edge.tabIndex = 0;
  const closeButton = document.createElement("button");
  closeButton.type = "button";
  closeButton.className = "sheet-close";
  closeButton.innerHTML = iconSvg("x");
  closeButton.addEventListener("click", close);
  const actions = document.createElement("div");
  actions.className = "sheet-actions";
  head.append(edge, actions, closeButton);
  const body = document.createElement("div");
  body.className = "sheet-body";
  sheet.append(head, body);
  host.append(sheet);

  let share = loadShare();
  const apply = () => {
    sheet.style.height = `${Math.round(share * 1000) / 10}%`;
    edge.setAttribute("aria-valuenow", String(Math.round(share * 100)));
  };
  const setShare = (next: number) => {
    share = clampShare(next);
    apply();
    try {
      localStorage.setItem(SHARE_KEY, String(share));
    } catch {
      // Only a preference.
    }
  };
  apply();

  edge.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    edge.setPointerCapture(event.pointerId);
    const drag = new AbortController();
    const { signal } = drag;
    const move = (e: PointerEvent) => {
      const r = host.getBoundingClientRect();
      setShare(sheetShare(e.clientY, r.top, r.bottom));
    };
    edge.addEventListener("pointermove", move, { signal });
    edge.addEventListener("pointerup", () => drag.abort(), { signal });
    edge.addEventListener("pointercancel", () => drag.abort(), { signal });
  });
  edge.addEventListener("keydown", (event) => {
    const step = { ArrowUp: 0.05, ArrowDown: -0.05, PageUp: 0.2, PageDown: -0.2 }[event.key];
    if (step !== undefined) setShare(share + step);
    else if (event.key === "Home") setShare(1);
    else if (event.key === "End") setShare(0);
    else return;
    event.preventDefault();
  });

  return {
    actions,
    show(content, title) {
      body.replaceChildren(content);
      sheet.setAttribute("aria-label", title);
      edge.setAttribute("aria-label", m.sheetEdge({ panel: title }));
      edge.title = m.sheetEdge({ panel: title });
      closeButton.setAttribute("aria-label", m.sheetClose({ panel: title }));
      closeButton.title = m.sheetClose({ panel: title });
      sheet.hidden = false;
    },
    hide() {
      sheet.hidden = true;
      body.replaceChildren();
    },
  };
}
