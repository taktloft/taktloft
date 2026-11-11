// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

import { defineConfig } from "vite";

// The UI is a static bundle: the Tauri app embeds `dist/`, and `tools/devserver` serves it
// to a browser. Relative paths, so both work.
export default defineConfig({
  base: "./",
  clearScreen: false,
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
  },
  server: {
    port: 5173,
    strictPort: true,
  },
});
