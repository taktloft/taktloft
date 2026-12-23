// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The status bar (issue #723): at the bottom left the tip for where the pointer or the focus
// is (statustips.ts), at the bottom right the overview of the cursor or the selection
// (statusfields.ts). The engine is asked after the frame that shows a change, so typing
// never waits for the bar.

import "./statusbar.css";
import { onSetting, settingValue } from "../app/settings";
import { CURSOR_FIELDS, SELECTION_FIELDS } from "../app/statusbar";
import type { StatusInfo, Target } from "../bridge/api";
import { m } from "../i18n";
import { iconSvg } from "../icon";
import { nextFrame } from "../latency";
import { onShortcutsChanged, shortcutLabels } from "../shortcuts";
import { fitFields, type StatusField, statusFields } from "./statusfields";
import { FOCUS, HOVER, scoreContext, type TipContext, tipKey, tipParts, tipText } from "./statustips";

/** The room the tip keeps while the fields fight for the rest, in the bar's px. */
const TIP_ROOM = 200;
/** A message's largest share of the bar (statusbar.css). */
const MESSAGE_SHARE = 0.35;

export interface StatusBarHost {
  /** The cursor or the selection, as the engine takes it; null without a cursor. */
  target(): Target | null;
  statusBar(target: Target): Promise<StatusInfo>;
  /** After every edit, and after every move of the cursor or the selection. */
  onChange(listener: () => void): () => void;
  onTargetChange(listener: () => void): () => void;
  /** Escape in the list of all fields. */
  focusScore(): void;
}

export interface StatusBar {
  /** A panel window opened: the pointer and the focus there count too. */
  watch(document: Document): void;
}

function element<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, text?: string): HTMLElementTagNameMap[K] {
  const made = document.createElement(tag);
  made.className = className;
  if (text !== undefined) made.textContent = text;
  return made;
}

export function installStatusBar(host: StatusBarHost): StatusBar {
  const bar = document.getElementById("statusbar")!;
  const tip = document.getElementById("tip")!;
  const overview = document.getElementById("overview-fields")!;
  overview.setAttribute("aria-label", m.statusOverview());

  let info: StatusInfo | null = null;
  let fields: StatusField[] = [];
  let drawn = "";

  // ---- The tip -------------------------------------------------------------------------

  let hovered: TipContext | null = null;
  let focused: TipContext | null = null;
  let tipDrawn: string | null = null;

  function showTip(): void {
    const on = settingValue<boolean>("statusTips");
    const context = hovered ?? focused ?? scoreContext(info);
    const text = on ? tipText(context, (id) => tipKey(shortcutLabels(id))) : "";
    if (text === tipDrawn) return;
    tipDrawn = text;
    tip.dataset.context = text ? context : "";
    tip.replaceChildren();
    if (!text) {
      tip.removeAttribute("title");
      return;
    }
    const icon = element("span", "tip-icon");
    icon.innerHTML = iconSvg("lightbulb");
    const line = element("div", "tip-text");
    const parts = tipParts(text);
    for (const part of parts) line.append(part.key ? element("kbd", "tip-key", part.text) : part.text);
    tip.title = parts.map((p) => p.text).join("");
    tip.append(icon, line);
  }

  const closest = (target: EventTarget | null, table: ReadonlyArray<readonly [string, TipContext]>): TipContext | null => {
    if (!target || !("closest" in target)) return null;
    const at = target as Element;
    return table.find(([selector]) => at.closest(selector))?.[1] ?? null;
  };

  const watched = new WeakSet<Document>();
  function watch(doc: Document): void {
    if (watched.has(doc)) return;
    watched.add(doc);
    // The bar itself says nothing about where the work is.
    const inBar = (target: EventTarget | null) => !!target && "closest" in target && !!(target as Element).closest("#statusbar, .status-all");
    doc.addEventListener("pointerover", (event) => {
      if (inBar(event.target)) return;
      hovered = closest(event.target, HOVER);
      showTip();
    });
    doc.documentElement.addEventListener("pointerleave", () => {
      hovered = null;
      showTip();
    });
    doc.addEventListener("focusin", (event) => {
      if (inBar(event.target)) return;
      focused = closest(event.target, FOCUS);
      showTip();
    });
    // Focus that goes nowhere (its panel closed) leaves no focus tips behind.
    doc.addEventListener("focusout", (event) => {
      if (event.relatedTarget) return;
      focused = null;
      showTip();
    });
  }

  // ---- The overview --------------------------------------------------------------------

  const more = element("button", "status-more");
  more.type = "button";
  more.hidden = true;
  more.setAttribute("aria-expanded", "false");
  // The keys stay with the score.
  more.addEventListener("mousedown", (event) => event.preventDefault());
  let all: HTMLElement | null = null;

  function closeAll(): void {
    all?.remove();
    all = null;
    more.setAttribute("aria-expanded", "false");
  }

  /** Every field, above the bar: what a narrow bar has no room for. */
  function openAll(): void {
    closeAll();
    all = element("div", "status-all");
    all.setAttribute("role", "list");
    for (const field of fields) {
      const row = element("div", "status-all-row");
      row.setAttribute("role", "listitem");
      row.append(element("span", "status-caption", field.caption), element("span", "", field.value));
      all.append(row);
    }
    const rect = bar.getBoundingClientRect();
    const zoom = Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
    all.style.bottom = `${(window.innerHeight - rect.top + 4) / zoom}px`;
    all.style.maxHeight = `${Math.max(0, rect.top - 8) / zoom}px`;
    document.body.append(all);
    more.setAttribute("aria-expanded", "true");
  }

  more.addEventListener("click", () => (all ? closeAll() : openAll()));
  document.addEventListener("pointerdown", (event) => {
    const at = event.target as Node;
    if (all && !all.contains(at) && !more.contains(at)) closeAll();
  });
  document.addEventListener(
    "keydown",
    (event) => {
      if (!all || event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      closeAll();
      host.focusScore();
    },
    true,
  );

  const messages = ["status", "playback"].map((id) => document.getElementById(id)!);

  /** A message's width beside the tip and the fields: its own, up to its share of the bar. Not
   * as laid out now: fields still to be hidden squeeze it. */
  const messageWidth = (message: HTMLElement) => {
    const natural = message.hidden ? 0 : Math.min(message.scrollWidth, bar.clientWidth * MESSAGE_SHARE);
    return natural > 0 ? natural + 8 : 0;
  };

  /** Shows as many fields as the bar has room for, the rest behind "+n". */
  function fit(): void {
    const items = [...overview.querySelectorAll<HTMLElement>(".status-field")];
    for (const item of items) item.hidden = false;
    more.hidden = false;
    more.textContent = m.statusMore({ count: fields.length });
    const widths = items.map((item) => item.offsetWidth);
    const moreWidth = more.offsetWidth + 8;
    const mark = overview.querySelector<HTMLElement>(".status-selection");
    const taken = messages.reduce((sum, message) => sum + messageWidth(message), 0);
    const tipRoom = settingValue<boolean>("statusTips") ? TIP_ROOM : 0;
    const room = bar.clientWidth - taken - tipRoom - (mark?.offsetWidth ?? 0) - 24;
    const shown = fitFields(
      fields.map((f) => f.id),
      widths,
      room,
      moreWidth,
    );
    items.forEach((item, k) => (item.hidden = !shown[k]));
    const left = shown.filter((s) => !s).length;
    more.hidden = left === 0;
    more.textContent = m.statusMore({ count: left });
    more.title = m.statusShowAll();
    more.setAttribute("aria-label", m.statusShowAll());
    if (left === 0) closeAll();
    // A message that is cut off can still be read.
    for (const message of messages) message.title = message.scrollWidth > message.clientWidth ? (message.textContent ?? "") : "";
  }

  function showFields(): void {
    fields = info ? statusFields(info, (setting) => settingValue<boolean>(setting)) : [];
    const selected = !!info?.selection && fields.length > 0;
    const key = JSON.stringify([selected, fields]);
    if (key === drawn) return;
    drawn = key;
    overview.replaceChildren();
    if (selected) overview.append(element("div", "status-selection", m.statusGroupSelection()));
    for (const field of fields) {
      const item = element("div", "status-field");
      item.dataset.field = field.id;
      if (field.caption) item.append(element("span", "status-caption", field.caption), " ");
      item.append(element("span", "status-value", field.value));
      overview.append(item);
    }
    overview.append(more);
    fit();
    if (all) openAll();
  }

  // ---- Keeping up ----------------------------------------------------------------------

  let wanted = false;
  let running = false;
  async function update(): Promise<void> {
    wanted = true;
    if (running) return;
    running = true;
    while (wanted) {
      await nextFrame();
      wanted = false;
      const target = host.target();
      info = target ? await host.statusBar(target).catch(() => null) : null;
      showFields();
      showTip();
    }
    running = false;
  }

  host.onChange(() => void update());
  host.onTargetChange(() => void update());
  onSetting("statusTips", () => {
    showTip();
    fit();
  });
  for (const field of [...CURSOR_FIELDS, ...SELECTION_FIELDS]) onSetting(field.setting, () => showFields());
  onShortcutsChanged(() => {
    tipDrawn = null;
    showTip();
  });
  // The window, the interface size and the messages beside the tip change the room.
  const resized = new ResizeObserver(() => fit());
  resized.observe(bar);
  for (const message of messages) resized.observe(message);

  watch(document);
  showTip();
  void update();
  return { watch };
}
