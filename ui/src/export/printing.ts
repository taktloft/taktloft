// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Printing (#151): the pages are the engine's drawings (SVG, so they print as sharp as the
// printer can), put into this page only while it prints; everything else is hidden from the
// printer. WebView2 and browsers take the paper from `@page`; for WebKitGTK the desktop app
// gives it to the system's print window (`Transport.printWindow`).

import type { Transport } from "../bridge/transport";
import type { SheetPage } from "./preview";

/** The pages are this much lower than the paper: rounding must not push the end of a page onto
 *  a sheet of its own. Every page has a margin there. */
const SLACK_PX = 1;

function printStyle(width: number, height: number): string {
  return `
    @page { size: ${width}mm ${height}mm; margin: 0; }
    @media screen { #print-pages { display: none; } }
    @media print {
      html, body {
        display: block !important; position: static !important; width: auto !important; height: auto !important;
        margin: 0 !important; padding: 0 !important; overflow: visible !important; background: #fff !important;
      }
      body > :not(#print-pages) { display: none !important; }
      #print-pages img {
        display: block; width: ${width}mm; height: calc(${height}mm - ${SLACK_PX}px);
        object-fit: cover; object-position: 0 0; break-after: page; break-inside: avoid;
      }
      #print-pages img:last-child { break-after: auto; }
    }`;
}

/** Prints the pages through the system's print window. `progress` hears how many are ready and
 *  answers whether to go on. Whether they were printed, as far as the system says. */
export async function printPages(
  transport: Transport,
  pages: readonly SheetPage[],
  paper: { width: number; height: number },
  progress: (ready: number) => boolean,
): Promise<boolean> {
  const holder = document.createElement("div");
  holder.id = "print-pages";
  const style = document.createElement("style");
  style.textContent = printStyle(paper.width, paper.height);
  const urls: string[] = [];
  try {
    for (const { sheet, page } of pages) {
      if (!progress(urls.length)) return false;
      const url = URL.createObjectURL(await transport.printPage(sheet.tracks, page));
      urls.push(url);
      const image = new Image();
      const loaded = new Promise((resolve, reject) => {
        image.onload = resolve;
        image.onerror = () => reject(new Error(`page ${urls.length}`));
      });
      image.src = url;
      holder.append(image);
      await loaded;
    }
    if (!progress(urls.length)) return false;
    document.head.append(style);
    document.body.append(holder);
    // Lets the last progress show before the print window stops the page.
    await new Promise((resolve) => setTimeout(resolve, 50));
    return (await transport.printWindow(paper.width, paper.height)) ?? (await printHere());
  } finally {
    holder.remove();
    style.remove();
    for (const url of urls) URL.revokeObjectURL(url);
  }
}

/** The webview's own print window. It doesn't say whether the user printed. */
function printHere(): Promise<boolean> {
  return new Promise((resolve) => {
    window.addEventListener("afterprint", () => resolve(true), { once: true });
    window.print();
  });
}
