// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Copied notes on the system clipboard (#155): ASCII tab as the text, and MusicXML beside it for
// programs that take notes. A page may only add formats of its own with the prefix "web "; where
// it can't do that (WebKitGTK, Firefox), the text goes alone.

import type { CopyResult } from "./contract";

const MUSICXML = "web application/vnd.recordare.musicxml+xml";

export async function writeNotes({ text, musicxml }: Pick<CopyResult, "text" | "musicxml">): Promise<void> {
  if (musicxml && typeof ClipboardItem !== "undefined" && ClipboardItem.supports?.(MUSICXML)) {
    const blob = (type: string, content: string) => new Blob([content], { type });
    try {
      await navigator.clipboard.write([new ClipboardItem({ "text/plain": blob("text/plain", text), [MUSICXML]: blob(MUSICXML, musicxml) })]);
      return;
    } catch {
      // Not allowed or not understood: the text alone.
    }
  }
  await navigator.clipboard.writeText(text);
}

/** The clipboard's MusicXML, if it was put there with `writeNotes`, by this window or another. */
export async function readMusicXml(): Promise<string | undefined> {
  try {
    for (const item of await navigator.clipboard.read()) {
      if (item.types.includes(MUSICXML)) return await (await item.getType(MUSICXML)).text();
    }
  } catch {
    // Not allowed, or the browser can't.
  }
  return undefined;
}
