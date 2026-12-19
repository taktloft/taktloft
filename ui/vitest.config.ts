// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { defineConfig } from "vitest/config";

// Unit tests of pure logic (#633): `src/**/*.test.ts`, run by `npm run unit` (the `ui` step of
// build.sh/build.ps1). In Node, without the Solid plugin (it asks for a DOM): code that needs a
// browser is tested by the browser tests in scripts/ instead.
export default defineConfig({
  test: {
    include: ["src/**/*.test.ts"],
    environment: "node",
  },
});
