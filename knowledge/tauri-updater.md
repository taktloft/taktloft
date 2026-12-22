---
updated: 2026-12-22
area: tooling
---

# Tauri's updater plugin and updating from GitHub releases

**Summary:** `tauri-plugin-updater` 2.14.1 can be used from Rust alone, installs Windows (NSIS),
Linux (AppImage, .deb) and macOS bundles, and refuses any installer whose minisign signature
doesn't match the public key built into the app. It reads a static JSON manifest per release;
GitHub's own "latest release" address knows nothing about our tag-based channels, so the app
picks the release itself and points the plugin at that release's manifest (ADR 0011, #252).

**Used by:** [ADR 0011](../docs/adr/0011-in-app-updates.md)

**Related:** [windows-code-signing](windows-code-signing.md) (a different signature: SmartScreen;
the update signature works without it), [tauri-webview](tauri-webview.md) (the shell),
[rust-crates](rust-crates.md) (cargo-deny fences)

## Findings

- Version 2.14.1 (needs Rust 1.90, Apache-2.0 or MIT); 3.0.0-alpha.3 exists. Its Rust API
  (`UpdaterExt::updater_builder`, `check`, `Update::download`, `Update::install`) works
  without the JavaScript package. **verified**: source of the crate and
  [crates.io](https://crates.io/crates/tauri-plugin-updater), read 2026-12-14
- The plugin needs `plugins.updater.pubkey` in `tauri.conf.json` (the config type has no default,
  so even a Rust-only use needs the key there). **verified**: crate source `config.rs`, 2026-12-14
- Manifest ("static format"): `version`, optional `notes`, `pub_date`, and `platforms`, each
  `{ "signature": "<content of the .sig file>", "url": … }`. The plugin looks for
  `<os>-<arch>-<bundle type>` (`windows-x86_64-nsis`, `linux-x86_64-appimage`,
  `linux-x86_64-deb`), then `<os>-<arch>`. The bundle type is written into the binary by the
  bundler (`tauri::utils::platform::bundle_type()`; none for a bare `cargo build`). **verified**:
  crate source, 2026-12-14
- Installing: Windows runs the NSIS setup with `/P /UPDATE /R` (passive, update, restart) and
  exits the process after `ShellExecute`; an `on_before_exit` hook runs first. Linux replaces
  the AppImage in place, or installs the .deb with `pkexec dpkg -i` (then a graphical sudo, then
  `sudo`); the app has to restart itself. **verified**: crate source, 2026-12-14
- Signatures are minisign. `tauri signer generate --ci -w <file>` makes a key without a password
  and `<file>.pub`; `tauri signer sign <file>` signs with the key in `TAURI_SIGNING_PRIVATE_KEY`
  (the key text itself, not a path) and writes `<file>.sig`; CLI 2.12.4 needs no build for
  either. **verified**: own run, 2026-12-14
- A manifest made by `scripts/update-manifest.mjs` from installers signed that way is accepted by
  the plugin (check, version comparison, download, signature check), and a download with one
  flipped byte is refused ("The signature verification failed"). **verified**: own measurement,
  a throwaway program with Tauri's mock app against a local server, 2026-12-14.
- On Windows the install works with two signed pre-releases: `v0.1.0-pre2` downloaded
  `v0.1.0-pre3`, ran its setup and pre3 started by itself. **verified**: own run over DevTools,
  2026-12-14 (#607). Not tried: the install on Linux (AppImage, .deb).
- On Windows the plugin writes the installer to `%TEMP%\<name>-<version>-updater-<random>\` and
  never removes it (about 55 MB per update); Taktloft's next start does (#610). **verified**:
  crate source and own run, 2026-12-14
- Until the first chunk of a download arrives, the app's `total` is 0. A `<progress>` element
  throws when its `value` or `max` is set to `undefined`, and in Solid that stops the whole UI
  from reacting; a fake updater for tests has to start with an unknown size too. **verified**:
  own reproduction, 2026-12-14 (#607)
- The signature check covers the whole installer and runs after the download and again before
  the install. The app reads no SHA-256 file. The manifest itself is unsigned: a signature only
  binds its version when signed with `tauri signer sign --app-version <v>`, and the app only
  insists on that with `plugins.updater.requireSignedVersion` (default off). Taktloft does both
  since #612; releases up to `v0.1.0-pre3` carry no version. **verified**: crate source `updater.rs` and `config.rs`, CLI 2.12.4 help and
  the signature of `v0.1.0-pre3`, 2026-12-14
- GitHub's `/releases/latest/download/<file>` points at the newest release that is neither a
  draft nor flagged "pre-release", so it can't serve a pre-release channel; the API list
  (`/repos/<owner>/<repo>/releases`) is public and unauthenticated reads are limited to 60 an
  hour per address. **reported**: GitHub's documentation, as known; not re-read 2026-12-14
- semver orders pre-release parts as text, so `pre10` comes before `pre2`. Taktloft's own order
  counts digits as numbers (`apps/desktop/src/releases.rs`, the same as the handbook's
  `compareVersions`). **verified**: [semver.org §11](https://semver.org/#spec-item-11) and the
  crate's behaviour in the unit tests, 2026-12-14
- The NSIS installer's "Failed to kill Taktloft" comes from Tauri's `CheckIfAppIsRunning`
  (bundler 2.10.4, `utils.nsh`), run in the Install section after `NSIS_HOOK_PREINSTALL`:
  Restart Manager lists the processes using the installed exe (`taktloft-desktop.exe`) and
  `RmShutdown(RmForceShutdown)` returns an error. It is not a look-up by process name, and a
  passive update asks nothing first. **verified**: [crate source](https://static.crates.io/crates/tauri-bundler/tauri-bundler-2.10.4.crate), 2026-12-22
- The plugin starts the installer (`ShellExecuteW`) and only then calls `std::process::exit(0)`,
  so the old app is still ending while the installer runs. **verified**: crate source
  `updater.rs` (2.14.1), 2026-12-22
- One report of this message on an update from `v0.1.0-pre6` to `pre7`: no Taktloft visible in
  Task Manager, gone after a Windows restart. **reported**: a user's screenshot, 2026-12-22.
  Likely cause, **unverified**: the old process hung while ending and kept the exe in use.
- Bundler 2.10.5 (2026-11-16) adds its own message for an app the installer may not close (e.g.
  run as administrator); CLI 2.12.4 bundles 2.10.4. **reported**:
  [release notes](https://v2.tauri.app/release/tauri-bundler/v2.10.5/), read 2026-12-22

## Dead ends

- `createUpdaterArtifacts` in the bundle config: it makes `tauri build` need the private key,
  so every local installer build would fail without it. Signing the finished installers in a
  separate job is simpler and keeps the key out of the build (2026-12-14).
- A web search for the "Failed to kill" message found no Tauri report of a process that isn't
  visible (2026-12-22).

## Open questions

- The real install on Linux, AppImage and .deb (#602).
- Whether pkexec's prompt is acceptable for .deb users, or whether to point them to the AppImage.

## Changelog

- 2026-12-14: created while building in-app updates (#252): the plugin's source, the manifest
  format, signing with the CLI, and a compatibility run against our manifest.
- 2026-12-14: the first real update on Windows (#607): the install works; added the unknown-size
  trap. The open question about the real install now means Linux only.
- 2026-12-14: added what the signature does and doesn't cover (signed version).
- 2026-12-14: we now sign with the version and require it (#612); added the installer left in
  the temp folder (#610).
- 2026-12-22: added the installer's running-app check and the hand-over from app to installer.
