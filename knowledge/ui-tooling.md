---
updated: 2026-12-18
area: tooling
---

# UI tooling: Node, Vite, TypeScript, Playwright

**Summary:** UI framework: Solid (Svelte's type checker doesn't support TypeScript 7 yet);
messages: Paraglide JS. The UI builds with Vite 8.3.8 (MIT) and TypeScript 7.0.2 (Apache-2.0, the native
compiler) on Node 24; tests and measurements drive Chromium with `playwright-core` 1.65.0
(Apache-2.0, downloads no browsers). Linting: oxlint with its type-aware rules (tsgolint, on
TypeScript 7), because typescript-eslint needs TypeScript < 6.1; unit tests: Vitest 5. The npm
tree is under MIT, Apache-2.0, MPL-2.0, ISC, BSD and one CC-BY-4.0 (caniuse data). Debian's
Node cannot run TypeScript files directly, so the test scripts are plain JavaScript modules.

**Used by:** [ADR 0004](../docs/adr/0004-layout-and-rendering.md), `ui/package.json`,
`ui/scripts/`, `.github/workflows/ci.yml`

**Related:** [tauri-webview](tauri-webview.md) (the app that embeds the UI),
[rust-typescript-types](rust-typescript-types.md) (the API types generated from Rust),
[documentation-tooling](documentation-tooling.md) (Starlight, same npm toolchain later),
[open-source-licences](open-source-licences.md), [ai-code-trust](ai-code-trust.md) (reflow and zoom testing)

## Findings

- Versions on 2026-11-11: `vite` 8.3.8 (MIT, Node ^20.19 or ≥ 22.12; built on rolldown and
  lightningcss), `typescript` 7.0.2 (Apache-2.0; `tsc` is a native binary from
  `@typescript/typescript-linux-x64`), `playwright-core` 1.65.0 (Apache-2.0). **verified**:
  `npm view`, 2026-11-11
- Licences of everything `npm install` put into `ui/node_modules`: MIT ×10 (rolldown and its
  binding, oxc types, nanoid, picomatch, fdir, …), Apache-2.0 ×3 (typescript, its binary,
  detect-libc), MPL-2.0 ×2 (lightningcss and its binary), ISC (picocolors), BSD-3-Clause
  (source-map-js); playwright-core adds Apache-2.0. **verified**: own scan of the
  `package.json` files, 2026-11-11
- Kali's `nodejs` package is 24.21.0 with npm 12.2.0. Running a `.ts` file fails with
  `ERR_NO_TYPESCRIPT` even with `--experimental-strip-types`: Debian builds Node without the
  bundled TypeScript stripper. **verified**: own test, 2026-11-11
- Vite's CSS imports need `"types": ["vite/client"]` in `tsconfig.json` for `tsc`.
  **verified**: own build, 2026-11-11
- Python Playwright 1.55 is also installed on the VM, and Chromium 156 at `/usr/bin/chromium`;
  `playwright-core` from npm drives that Chromium with `executablePath`. GitHub's Ubuntu
  runners have Google Chrome at `google-chrome`. **verified**: own test (Chromium);
  **reported** (runner image), 2026-11-11

### UI framework: Solid and Svelte (2026-11-16)

- Versions: `solid-js` 1.9.19 (MIT; dist-tags: `next` 2.0.0-rc.22, `beta` 1.10.0-beta.0),
  `vite-plugin-solid` 2.11.16 (MIT, peer Vite up to 9, uses Babel); `svelte` 5.57.3 (MIT),
  `@sveltejs/vite-plugin-svelte` 7.3.1, `svelte-check` 4.7.8 (MIT). **verified** (`npm view`,
  2026-11-16)
- **Solid with our toolchain** (TypeScript 7.0.2 native `tsc`, Vite 8.3.8): a small mixer
  component builds (13.0 KB, 5.2 KB gzipped), and `tsc --noEmit` reports a wrong prop type
  inside JSX (`jsx: preserve`, `jsxImportSource: solid-js`). 50 npm packages; licences MIT,
  Apache-2.0, ISC, MPL-2.0, BSD, 0BSD, one CC-BY-4.0 (caniuse data). **verified** (own test)
- **Svelte with our toolchain:** `svelte-check` 4.7.8 declares `typescript ^5 || ^6`, so
  `npm install` fails with ERESOLVE; forced, it stops with "TypeScript 7 support currently
  requires both TypeScript 7 and TypeScript 6 installed … and requires using the --tsgo or
  --tsgo-experimental-api flag". `tsc` alone doesn't check `.svelte` files, so a wrong prop
  type passes. The same component builds to 34.4 KB, 13.6 KB gzipped. **verified** (own test)

### Message catalog: Paraglide JS (2026-11-16)

- `@inlang/paraglide-js` 3.2.2 (MIT) with `@inlang/plugin-message-format` 4.6.0 (MIT per its
  LICENSE file; `package.json` has no licence field). 90 packages, incl. Bytecode Alliance's
  jco WASM tooling (Apache-2.0 WITH LLVM-exception). **verified** (`npm view`, lock file,
  2026-11-16)
- The compiler turns `messages/<locale>.json` into one function per message with typed
  parameters: a missing parameter is a TypeScript 7 error; plurals use a `plural` selector
  (Intl.PluralRules), e.g. "1 Spur" / "3 Spuren". A message missing in a locale silently falls
  back to the base locale. **verified** (own test)
- **Pitfall:** when the plugin path in `project.inlang/settings.json` is wrong, `compile` still
  prints "Successfully compiled" and emits an empty catalog (our UI then fails to type-check,
  which catches it). Module paths are relative to the folder that holds `project.inlang`.
  **verified** (own test)
- Strategies: `--strategy globalVariable baseLocale` keeps the locale in memory only (no
  cookie, no URL); `setLocale(x, { reload: false })`. Adds 0.8 KB gzipped to our bundle
  (15 messages). **verified** (own build)
- Alternatives not tested: Fluent (`@fluent/bundle` 0.19.1, Apache-2.0, last release
  2025-04-02; also in Rust), i18next 27.1.3 (MIT, runtime catalogs), Lingui 6.12.0 (MIT),
  FormatJS 6.1.5 (MIT), messageformat 4.1.0 (Apache-2.0). **verified** (`npm view`,
  2026-11-16)

### Linting and unit tests on TypeScript 7 (2026-12-18, #633)

- `typescript-eslint` 8.76.0 declares the peer `typescript >=4.8.4 <6.1.0`, so its typed rules
  (`no-floating-promises`) don't run on our TypeScript 7. **verified** (`npm view`, 2026-12-18)
- `oxlint` 1.98.0 with `oxlint-tsgolint` 7.1.2000 (both MIT; tsgolint is built on the native
  TypeScript compiler) runs `typescript/no-floating-promises` and `no-misused-promises` with
  `--type-aware` over `ui/src` in under a second; `--format json` gives file, rule and span.
  It has no suppressions file (ESLint's `--suppress-all`), so `ui/scripts/typecheck.mjs`
  counts per file. On our code: 2 findings, both fixed. **verified** (own test, 2026-12-18)
- `noUncheckedIndexedAccess` on our code: 409 `tsc` errors in 68 files (TS18048, TS2532,
  TS2345, TS2322, …), about 1 s. **verified** (own test, 2026-12-18)
- `vitest` 5.1.2 (MIT, peer Vite ^6–^8). With `vite.config.ts` it inherits the Solid plugin,
  which asks for `jsdom`; a separate `vitest.config.ts` with `environment: "node"` runs pure
  modules without it. **verified** (own test, 2026-12-18)
- Clippy (1.97): `allow-unwrap-in-tests`, `allow-expect-in-tests` and
  `allow-indexing-slicing-in-tests` in `clippy.toml` exempt `#[test]` and `#[cfg(test)]` code.
  CI's `RUSTFLAGS=-D warnings` turns clippy's warnings into errors that stop a crate's check;
  `cargo clippy -- --cap-lints warn` keeps them warnings. **verified** (own test, 2026-12-18)

## Open questions

- An npm licence check in CI (plan §8): not set up yet.

## Changelog

- 2026-11-11: created in spike S2
- 2026-11-16: Solid vs Svelte with TypeScript 7; Paraglide JS for the message catalog
- 2026-12-05: linked rust-typescript-types (the UI's generated API types, #376); reviewed, nothing outdated found
- 2026-12-18: linting and unit tests on TypeScript 7 (#633); corrected the summary's package
  count (16 at spike time, many more since Solid and Paraglide)
