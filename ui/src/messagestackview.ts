// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The message pop-ups (#715) as the user sees them: one stack in the top right corner of the
// score (messagestack.ts holds the rules). It floats over the page, so the score never moves
// or resizes, and it takes no keyboard focus unless the user tabs or clicks into a message.
// One stack per window: the main window and each pop-out window say their own messages.

import { type IconName, iconSvg } from "./icon";
import { m } from "./i18n";
import { MessageStack, type MessageKind, type MessageOptions, type StackMessage } from "./messagestack";
import "./messagestack.css";

export interface StackHost {
  /** Where the score is, in the window's pixels. Null (or too small to count): the window's corner. */
  area?: () => DOMRect | null;
  /** Gives the keyboard back to the score when a message that had it is gone. */
  restoreFocus?: () => void;
}

/** What `show` hands back: work in progress says how it ended through it. */
export interface MessageHandle {
  update(text: string, options?: MessageOptions): void;
  close(): void;
}

export interface Messages {
  show(text: string, options?: MessageOptions): MessageHandle;
  /** Closes every message; with `keepStaying`, not those that stay until they are closed. */
  clear(keepStaying?: boolean): void;
}

/** The stack's width in CSS px at interface size 100 %, and its gap to the edges. */
const WIDTH = 320;
const GAP = 14;
/** A score narrower or lower than this, in px, is too small for the stack (panels squeeze it
 * at a large interface size): the window's corner carries it then. */
const MIN_WIDTH = 240;
const MIN_HEIGHT = 80;
const TICK_MS = 100;

const ICONS: Record<MessageKind, IconName> = { ok: "circle-check", info: "info", warn: "triangle-alert", error: "circle-x" };

interface Row {
  el: HTMLElement;
  icon: HTMLElement;
  text: HTMLElement;
  textNode: Text;
  count: HTMLElement;
  action: HTMLElement;
  actionButton: HTMLButtonElement;
  footer: HTMLElement;
  footerLabel: HTMLElement;
  copy: HTMLButtonElement;
  bar: HTMLElement;
  busy: HTMLElement;
  kind?: MessageKind;
}

/** How code that says something calls the stack: `page` is the window it should be said in
 * (the one in front when left out). The handle says how work in progress ended. */
export type ShowMessage = (text: string, options?: MessageOptions & { page?: Document }) => MessageHandle;

const stacks = new Map<Document, Messages>();

/** The stack of `page`'s window. The first call for a page makes it, with `host`. */
export function messagesOf(page: Document, host: StackHost = {}): Messages {
  let found = stacks.get(page);
  if (!found) {
    found = createStack(page, host);
    stacks.set(page, found);
    // A pop-out window that is closed takes its stack with it.
    page.defaultView?.addEventListener("pagehide", () => stacks.delete(page));
  }
  return found;
}

/** The stack of the window the user is in: `fallback` unless a pop-out window has the focus. */
export function messagesInFront(fallback: Document): Messages {
  for (const page of stacks.keys()) {
    if (page !== fallback && page.hasFocus()) return messagesOf(page);
  }
  return messagesOf(fallback);
}

function createStack(page: Document, host: StackHost): Messages {
  const win = page.defaultView as Window;
  const root = page.createElement("div");
  root.className = "message-stack";
  root.setAttribute("popover", "manual");
  // Screen readers announce a live region that is on the page before its text comes, and the
  // stack is only on the page while it holds messages: this one stays (and goes into an open
  // modal dialog with the stack, because the rest of the page is inert then).
  const announcer = page.createElement("div");
  announcer.className = "message-announcer";
  announcer.setAttribute("role", "status");
  announcer.setAttribute("aria-live", "polite");
  announcer.setAttribute("aria-atomic", "true");
  page.body?.append(announcer);
  const announced = new Map<number, string>();
  let announceTimer: number | undefined;
  const rows = new Map<number, Row>();
  let timer: number | undefined;
  let lastTick = 0;
  let observer: MutationObserver | undefined;
  let placed = "";
  const stack = new MessageStack(render);

  function element<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, parent?: HTMLElement): HTMLElementTagNameMap[K] {
    const el = page.createElement(tag);
    el.className = className;
    parent?.append(el);
    return el;
  }

  function button(className: string, label: string, parent: HTMLElement): HTMLButtonElement {
    const el = element("button", className, parent);
    el.type = "button";
    el.textContent = label;
    return el;
  }

  function create(message: StackMessage): Row {
    const el = element("div", "msg");
    el.tabIndex = 0;
    const main = element("div", "msg-main", el);
    const icon = element("span", "msg-icon", main);
    const text = element("div", "msg-text", main);
    text.id = `msg-text-${message.id}`;
    el.setAttribute("role", "group");
    el.setAttribute("aria-labelledby", text.id);
    const textNode = page.createTextNode("");
    text.append(textNode);
    const count = element("span", "msg-count", text);
    const close = element("button", "msg-close", main);
    close.type = "button";
    close.title = m.dismiss();
    close.setAttribute("aria-label", m.dismiss());
    close.innerHTML = iconSvg("x");
    const action = element("div", "msg-action", el);
    const actionButton = button("msg-action-button", "", action);
    const footer = element("div", "msg-footer", el);
    const footerLabel = element("span", "", footer);
    const copy = button("msg-copy", "", footer);
    const bar = element("div", "msg-bar", el);
    bar.setAttribute("aria-hidden", "true");
    const busy = element("div", "msg-busy", el);
    busy.setAttribute("aria-hidden", "true");

    const id = message.id;
    el.addEventListener("pointerenter", () => stack.hover(id, true));
    el.addEventListener("pointerleave", () => stack.hover(id, false));
    // Clicking into the text or tabbing to it: the user is reading or copying it.
    el.addEventListener("focusin", () => stack.stop(id));
    el.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      stack.close(id);
    });
    close.addEventListener("click", () => stack.close(id));
    actionButton.addEventListener("click", () => {
      const run = stack.messages.find((x) => x.id === id)?.action?.run;
      stack.close(id);
      run?.();
    });
    copy.addEventListener("click", () => {
      const text = stack.messages.find((x) => x.id === id)?.text;
      if (text === undefined) return;
      void copyText(win, page, text).then(() => stack.copied(id));
    });
    return { el, icon, text, textNode, count, action, actionButton, footer, footerLabel, copy, bar, busy };
  }

  function refresh(row: Row, message: StackMessage): void {
    if (row.kind !== message.kind) {
      row.kind = message.kind;
      row.el.dataset.kind = message.kind;
      row.icon.innerHTML = iconSvg(ICONS[message.kind]);
    }
    // The text node only changes when it must: a selection in it stays.
    if (row.textNode.nodeValue !== message.text) row.textNode.nodeValue = message.text;
    const repeated = message.count > 1;
    row.count.hidden = !repeated;
    if (repeated) row.count.textContent = `×${message.count}`;
    row.action.hidden = !message.action;
    if (message.action && row.actionButton.textContent !== message.action.label) row.actionButton.textContent = message.action.label;
    const stays = message.stopped || (message.sticky && !message.busy);
    row.footer.hidden = !stays;
    if (stays) {
      row.footerLabel.textContent = message.stopped ? m.messageTimerStopped() : m.messageStays();
      row.copy.textContent = message.copied ? m.messageCopied() : m.messageCopyText();
    }
    const timed = !message.busy && !message.sticky && !message.stopped;
    row.bar.hidden = !timed;
    row.busy.hidden = !message.busy;
    if (timed) row.bar.style.width = `${Math.max(0, Math.round((message.left / message.ms) * 100))}%`;
  }

  function render(): void {
    const list = stack.messages;
    for (const [id, row] of rows) {
      if (list.some((x) => x.id === id)) continue;
      const had = row.el.contains(page.activeElement);
      row.el.remove();
      rows.delete(id);
      if (had) host.restoreFocus?.();
    }
    if (list.length === 0) {
      stop();
      return;
    }
    attach();
    list.forEach((message, index) => {
      let row = rows.get(message.id);
      if (!row) {
        row = create(message);
        rows.set(message.id, row);
      }
      refresh(row, message);
      if (root.children[index] !== row.el) root.insertBefore(row.el, root.children[index] ?? null);
      // What is new, or said again, or ended (saving → saved), is announced.
      const heard = `${message.text}|${message.count}|${message.busy}`;
      if (announced.get(message.id) !== heard) {
        announced.set(message.id, heard);
        announce(message.text);
      }
    });
    for (const id of announced.keys()) if (!list.some((x) => x.id === id)) announced.delete(id);
    place();
    start();
  }

  /** Says `text` through the live region (emptied first, so the same text is read again). */
  function announce(text: string): void {
    announcer.textContent = "";
    win.clearTimeout(announceTimer);
    announceTimer = win.setTimeout(() => (announcer.textContent = text), 60);
  }

  /** The modal dialog that is open, if any: the stack goes into it, because a modal dialog
   * makes the rest of the page inert and the stack must stay readable and closable. */
  function parent(): HTMLElement {
    const dialogs = page.querySelectorAll<HTMLElement>("dialog:modal");
    return dialogs.item(dialogs.length - 1) ?? page.body;
  }

  function attach(): void {
    const to = parent();
    if (root.parentElement !== to) {
      hide();
      to.append(root);
    }
    if (announcer.parentElement !== to) to.append(announcer);
    if (typeof root.showPopover === "function" && !root.matches(":popover-open")) {
      try {
        root.showPopover();
      } catch {
        // Not attached yet, or already open: it is shown by its position then.
      }
    }
    if (!observer) {
      const watching = new (win as Window & typeof globalThis).MutationObserver(() => {
        if (stack.messages.length > 0) {
          attach();
          place();
        }
      });
      // A dialog opening or closing, or leaving the page with the stack inside it.
      watching.observe(page.body, { subtree: true, attributes: true, attributeFilter: ["open"] });
      watching.observe(page.body, { childList: true });
      observer = watching;
    }
  }

  function hide(): void {
    if (typeof root.hidePopover === "function" && root.matches(":popover-open")) {
      try {
        root.hidePopover();
      } catch {
        // Already gone.
      }
    }
  }

  function place(): void {
    const dialog = root.parentElement !== null && root.parentElement !== page.body;
    root.classList.toggle("in-dialog", dialog);
    const zoom = dialog
      ? Number(win.getComputedStyle(root.parentElement as Element).getPropertyValue("zoom")) || 1
      : Number(win.getComputedStyle(page.documentElement).getPropertyValue("--ui-zoom")) || 1;
    const view = { width: win.innerWidth, height: win.innerHeight };
    const area = dialog ? null : (host.area?.() ?? null);
    // The part of the score that is in the window (the page may be wider than the window).
    const left = area ? Math.max(0, area.left) : 0;
    const edge = area ? Math.min(view.width, area.right) : view.width;
    const box = area && edge - left >= MIN_WIDTH && area.height >= MIN_HEIGHT ? { top: Math.max(0, area.top), right: edge, width: edge - left } : { top: 0, right: view.width, width: view.width };
    // The stack's box starts at the corner of the score; its padding is the gap to the edges
    // (and room for the shadows), so a stack taller than the window scrolls inside its box.
    const pad = GAP / zoom;
    const width = Math.max(0, Math.min(WIDTH + 2 * pad, box.width / zoom));
    const top = box.top / zoom;
    const right = (view.width - box.right) / zoom;
    const room = Math.max(0, (view.height - box.top) / zoom);
    const key = [top, right, width, room, pad].map((v) => v.toFixed(1)).join(" ");
    if (key === placed) return;
    placed = key;
    root.style.top = `${top}px`;
    root.style.right = `${right}px`;
    root.style.width = `${width}px`;
    root.style.setProperty("--stack-room", `${room}px`);
    root.style.setProperty("--stack-pad", `${pad}px`);
  }

  function start(): void {
    if (timer !== undefined) return;
    lastTick = win.performance.now();
    win.addEventListener("resize", follow);
    timer = win.setInterval(() => {
      const now = win.performance.now();
      const elapsed = Math.min(now - lastTick, 4 * TICK_MS);
      lastTick = now;
      follow();
      // Time runs only while this window is in front.
      if (!page.hasFocus() || page.visibilityState !== "visible") return;
      stack.tick(elapsed);
    }, TICK_MS);
  }

  /** Keeps the stack on the page and at the score's corner: the window or a panel changed size,
   * or the dialog it was in is gone. */
  function follow(): void {
    if (stack.messages.length === 0) return;
    if (!root.isConnected) attach();
    place();
  }

  function stop(): void {
    if (timer !== undefined) win.clearInterval(timer);
    timer = undefined;
    win.removeEventListener("resize", follow);
    observer?.disconnect();
    observer = undefined;
    hide();
    root.remove();
    page.body?.append(announcer);
    placed = "";
  }

  return {
    show(text, options) {
      let id = stack.show(text, options);
      return {
        update: (next, change) => void (id = stack.update(id, next, change)),
        close: () => stack.close(id),
      };
    },
    clear: (keepStaying) => stack.clear(keepStaying),
  };
}

/** Puts `text` on the clipboard of `page`'s window. */
async function copyText(win: Window, page: Document, text: string): Promise<void> {
  try {
    await win.navigator.clipboard.writeText(text);
    return;
  } catch {
    // Not allowed here: fall back to the selection.
  }
  const field = page.createElement("textarea");
  field.value = text;
  field.style.position = "fixed";
  field.style.opacity = "0";
  page.body.append(field);
  field.select();
  try {
    page.execCommand("copy");
  } finally {
    field.remove();
  }
}
