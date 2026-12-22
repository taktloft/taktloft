// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The message pop-ups of the main window (#715), and why a song couldn't be opened.

import type { OpenProblem } from "../bridge/transport";
import { m } from "../i18n";
import { messagesInFront, messagesOf, type ShowMessage } from "../messagestackview";
import { canvas } from "./elements";

/** Where the stack goes: the score's top right corner, or the window's while the start page
 * covers the score. */
function scoreArea(): DOMRect | null {
  const landing = document.getElementById("landing");
  if (landing && !landing.hidden) return null;
  return canvas.getBoundingClientRect();
}

export function installMessages() {
  const messages = messagesOf(document, { area: scoreArea, restoreFocus: () => canvas.focus() });

  /** Says it in the window the user is in, or in `options.page`. */
  const showMessage: ShowMessage = (text, options) =>
    (options?.page ? messagesOf(options.page) : messagesInFront(document)).show(text, options);

  /** Closes the messages that go by themselves (a song came to the front); errors stay. */
  function hideMessage(): void {
    messages.clear(true);
  }

  return { showMessage, hideMessage };
}

export function problemText(problem: OpenProblem): string {
  switch (problem.kind) {
    case "unreadable":
      return m.openUnreadable({ name: problem.name, detail: problem.detail });
    case "newer":
      return m.newerFormat({ name: problem.name });
    default:
      return m.openUnsupported({ name: problem.name, detail: problem.detail });
  }
}
