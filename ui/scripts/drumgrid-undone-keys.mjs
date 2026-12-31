// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid's keys right after an undo go by the hits the song has (#901).
//   node scripts/drumgrid-undone-keys.mjs [URL]

import { compare, press } from "./drumgrid-undone.mjs";

/** Where the grid shows no hit to move, it is read first: that is late here. */
const SLOW = 800;
await compare({
  "a level key": { run: press("7") },
  "Page up": { pause: 450, run: press("PageUp", "PageUp") },
  "Page down": { pause: 450, run: press("PageDown") },
  "Enter": { run: press("Enter") },
  "Shift+Enter": { run: press("Shift+Enter") },
  "Alt+Enter": { run: press("Alt+Enter") },
  "Delete": { run: press("Delete") },
  "cut": { run: press("Control+x") },
  "cut and paste": { nothing: true, run: press("Control+x", "Control+v"), undos: 2 },
  "copy and paste elsewhere": { run: press("Control+c", "Escape", "Control+ArrowRight", "Control+v") },
  "Alt+arrow right": { pause: SLOW, run: press("Alt+ArrowRight") },
  "Alt+arrow down": { pause: SLOW, run: press("Alt+ArrowDown") },
  "Ctrl+D": { pause: SLOW, run: press("Control+d") },
  "T": { rest: 500, run: press("Escape", ...Array(6).fill("ArrowRight"), "t") },
  "a drum's letter": { run: press("Escape", "ArrowRight", "r") },
});
