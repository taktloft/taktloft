// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Without WebGL2 (a missing or broken graphics driver, #423) the rest of the app still starts:
// the desktop app on Linux first starts again with software rendering, else the score area
// says why it stays empty.

import { m } from "./i18n";
import { GlRenderer, NoRenderer, type Renderer } from "./renderer";
import type { Transport } from "./bridge/transport";

/** The score's renderer: WebGL2, or one that draws nothing while the notice explains why. */
export function scoreRenderer(canvas: HTMLCanvasElement, transport: Transport): Renderer {
  try {
    return new GlRenderer(canvas);
  } catch (error) {
    console.error(error);
  }
  void transport
    .softwareRendering()
    .catch(() => false)
    .then((restarting) => {
      if (restarting) return;
      const notice = document.getElementById("no-webgl")!;
      notice.textContent = m.noWebgl();
      notice.hidden = false;
    });
  return new NoRenderer();
}
