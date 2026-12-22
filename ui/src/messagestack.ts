// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The logic of the message pop-ups (#715): what the stack in the score's corner holds, how
// long each message stays and what pointing at, clicking into or repeating one does. No DOM
// here (messagestackview.ts draws it), so every rule can be tested.

export type MessageKind = "ok" | "info" | "warn" | "error";

export interface MessageOptions {
  kind?: MessageKind;
  /** Stays until it is closed. The default for errors and for messages with an action. */
  sticky?: boolean;
  /** Work that is running: no timer until `update` says how it ended. */
  busy?: boolean;
  /** How long it stays, in ms; by default the time the text needs to be read. */
  ms?: number;
  /** A button under the text (Download, …). */
  action?: { label: string; run: () => void };
}

/** The options of the usual kinds, so a call site reads `showMessage(text, asError)`. */
export const asDone: MessageOptions = { kind: "ok" };
/** A confirmation that is short whatever its text (layout saved or reset). */
export const asQuick: MessageOptions = { kind: "ok", ms: 4000 };
export const asWarning: MessageOptions = { kind: "warn" };
export const asError: MessageOptions = { kind: "error" };

export interface StackMessage {
  readonly id: number;
  text: string;
  kind: MessageKind;
  /** How often the same message came; shown as ×n. */
  count: number;
  /** The whole time, and the time left, in ms. */
  ms: number;
  left: number;
  sticky: boolean;
  busy: boolean;
  /** The pointer is on it: the timer waits. */
  hover: boolean;
  /** Clicked into or focused: the timer is off for good, so the text can be copied. */
  stopped: boolean;
  copied: boolean;
  action?: { label: string; run: () => void };
}

/** How many messages are stacked at most. */
export const STACK_LIMIT = 3;

const SHORT_MS = 4000;
const SHORT_CHARS = 40;
const LONG_MIN_MS = 6000;
const LONG_MAX_MS = 12000;
const MS_PER_CHAR = 70;

/** How long a text stays: 4 s for a short one, 6 to 12 s by length for a longer one. */
export function readingMs(text: string): number {
  if (text.length <= SHORT_CHARS) return SHORT_MS;
  return Math.min(LONG_MAX_MS, Math.max(LONG_MIN_MS, SHORT_MS + (text.length - SHORT_CHARS) * MS_PER_CHAR));
}

export class MessageStack {
  /** Newest first. */
  private items: StackMessage[] = [];
  private nextId = 1;

  constructor(
    private readonly changed: () => void,
    private readonly limit = STACK_LIMIT,
  ) {}

  get messages(): readonly StackMessage[] {
    return this.items;
  }

  /** Whether the timer of `message` runs: not for work in progress, a sticky message, one
   * the pointer is on or one the user stopped. */
  running(message: StackMessage): boolean {
    return !message.busy && !message.sticky && !message.hover && !message.stopped;
  }

  /** Shows a message and returns its id. The same text again counts up and starts over. */
  show(text: string, options: MessageOptions = {}): number {
    const kind = options.kind ?? "info";
    const busy = options.busy ?? false;
    const same = busy ? undefined : this.items.find((m) => !m.busy && m.text === text && m.kind === kind);
    let message: StackMessage;
    if (same) {
      this.items = this.items.filter((m) => m !== same);
      same.count += 1;
      same.left = same.ms;
      message = same;
    } else {
      const ms = options.ms ?? readingMs(text);
      message = {
        id: this.nextId++,
        text,
        kind,
        count: 1,
        ms,
        left: ms,
        sticky: options.sticky ?? (kind === "error" || options.action !== undefined),
        busy,
        hover: false,
        stopped: false,
        copied: false,
        action: options.action,
      };
    }
    this.items.unshift(message);
    this.trim();
    this.changed();
    return message.id;
  }

  /** Says how work that `show` started ended (or what it is doing now): the text and kind
   * change and the timer starts. If the user closed the message meanwhile, it comes back. */
  update(id: number, text: string, options: MessageOptions = {}): number {
    const message = this.items.find((m) => m.id === id);
    if (!message) return this.show(text, options);
    const kind = options.kind ?? "info";
    message.text = text;
    message.kind = kind;
    message.busy = options.busy ?? false;
    message.sticky = options.sticky ?? (kind === "error" || options.action !== undefined);
    message.ms = options.ms ?? readingMs(text);
    message.left = message.ms;
    message.action = options.action;
    message.copied = false;
    // The same message is already there (a second save): one message, counted up.
    const same = message.busy ? undefined : this.items.find((m) => m !== message && !m.busy && m.text === text && m.kind === kind);
    if (same) {
      this.items = this.items.filter((m) => m !== same);
      message.count += same.count;
      message.stopped ||= same.stopped;
    }
    this.items = this.items.filter((m) => m !== message);
    this.items.unshift(message);
    this.changed();
    return message.id;
  }

  close(id: number): void {
    const before = this.items.length;
    this.items = this.items.filter((m) => m.id !== id);
    if (this.items.length !== before) this.changed();
  }

  /** Closes the messages that go by themselves; with `keepStaying` those that stay (errors,
   * messages with an action, work in progress) and those the user is reading remain. */
  clear(keepStaying = false): void {
    const left = keepStaying ? this.items.filter((m) => this.holds(m)) : [];
    if (left.length === this.items.length) return;
    this.items = left;
    this.changed();
  }

  /** The pointer enters or leaves a message. */
  hover(id: number, on: boolean): void {
    const message = this.items.find((m) => m.id === id);
    if (!message || message.hover === on) return;
    message.hover = on;
    this.changed();
  }

  /** The user clicked into or focused a message: its timer is off for good. */
  stop(id: number): void {
    const message = this.items.find((m) => m.id === id);
    if (!message || message.stopped) return;
    message.stopped = true;
    this.changed();
  }

  copied(id: number): void {
    const message = this.items.find((m) => m.id === id);
    if (!message) return;
    message.copied = true;
    this.changed();
  }

  /** Lets `elapsed` ms pass; the messages whose time is up go. */
  tick(elapsed: number): void {
    let any = false;
    for (const message of this.items) {
      if (!this.running(message)) continue;
      message.left -= elapsed;
      any = true;
    }
    if (!any) return;
    this.items = this.items.filter((m) => m.left > 0 || !this.running(m));
    this.changed();
  }

  /** Over the limit, the oldest message that may go does: not the newest, and not one that
   * stays or that the user is reading or pointing at, unless all are such. */
  private trim(): void {
    while (this.items.length > this.limit) {
      let at = this.items.length - 1;
      while (at > 0 && this.holds(this.items[at])) at--;
      this.items.splice(at > 0 ? at : this.items.length - 1, 1);
    }
  }

  private holds(message: StackMessage | undefined): boolean {
    return message !== undefined && (message.sticky || message.stopped || message.busy || message.hover);
  }
}
