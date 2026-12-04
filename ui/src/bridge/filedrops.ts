// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Files dragged onto a window: taken as songs to open, or refused (pop-out windows).

/**
 * Calls `drop` with the files dropped on `win` and `hover` while files are dragged over it.
 * Other drags (a panel by its tab, #105) are left alone.
 */
export function listenForFileDrops(win: Window, drop: (files: FileList) => void, hover: (over: boolean) => void): void {
  const hasFiles = (event: DragEvent) => event.dataTransfer?.types.includes("Files") ?? false;
  // dragenter and dragleave fire for every element crossed: count them.
  let depth = 0;
  win.addEventListener("dragenter", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    if (depth++ === 0) hover(true);
  });
  win.addEventListener("dragleave", (event) => {
    if (!hasFiles(event)) return;
    if (--depth <= 0) {
      depth = 0;
      hover(false);
    }
  });
  win.addEventListener("dragover", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    if (event.dataTransfer) event.dataTransfer.dropEffect = "copy";
  });
  win.addEventListener("drop", (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    depth = 0;
    hover(false);
    if (event.dataTransfer && event.dataTransfer.files.length > 0) drop(event.dataTransfer.files);
  });
}

/** Keeps files dropped on `win` from replacing the page (a pop-out window opens no songs). */
export function refuseFileDrops(win: Window): void {
  const refuse = (event: DragEvent) => {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "none";
  };
  win.addEventListener("dragover", refuse);
  win.addEventListener("drop", refuse);
}
