// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

import { defineConfig } from "vite";
import solid from "vite-plugin-solid";
import { handbookIndexPlugin } from "./plugins/handbook-index.mjs";

// The UI is a static bundle: the Tauri app embeds `dist/`, and `tools/devserver` serves it
// to a browser. Relative paths, so both work.
export default defineConfig({
  base: "./",
  // Solid compiles JSX into direct DOM updates; only the panels use it (plan §8).
  // The handbook's index for the search (#990) is read from ../handbook.
  plugins: [solid(), handbookIndexPlugin()],
  clearScreen: false,
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
    // popout.html is the empty page panels moved into their own windows load (src/shell/popout.ts).
    rollupOptions: { input: { main: "index.html", popout: "popout.html" } },
  },
  server: {
    port: 5173,
    strictPort: true,
  },
});
