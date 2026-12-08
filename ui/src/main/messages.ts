// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The message bar under the transport row, and why a song couldn't be opened.

import type { OpenProblem } from "../bridge/transport";
import { m } from "../i18n";
import type { ScoreView } from "../view";
import { canvas, message, messageClose, messageText } from "./elements";

export function installMessages(view: ScoreView) {
  function showMessage(text: string): void {
    messageText.textContent = text;
    message.hidden = false;
    view.resize();
  }

  function hideMessage(): void {
    if (message.hidden) return;
    message.hidden = true;
    view.resize();
  }

  messageClose.addEventListener("click", () => {
    hideMessage();
    canvas.focus();
  });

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
