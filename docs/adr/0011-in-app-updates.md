<!--
SPDX-FileCopyrightText: 2026 Taktloft contributors
SPDX-License-Identifier: GPL-3.0-or-later
-->

# ADR 0011: In-app updates (#252)

- **Status:** built, 2026-12-14. Tried on Windows with two signed pre-releases (#607); not yet on
  Linux (#602).
- **Code:** `apps/desktop/src/updates.rs`, `apps/desktop/src/releases.rs`,
  `ui/src/updates.tsx`, `scripts/update-manifest.mjs`, the `updates` job of
  `.github/workflows/release.yml`
- **Vault:** [tauri-updater](../../knowledge/tauri-updater.md)

## Context

Plan §4.4: direct downloads with auto-update, no app stores. Releases are published by the owner
on GitHub (public, #254) and carry the installers (#585). Until the first official release is
out, only pre-releases exist, so they are the only thing that can be tried. The owner's
requirement (2026-12-14): no manual downloads or opening of files; everything from within the
app, and an option to follow pre-releases.

## Decisions

1. **Tauri's updater plugin, its Rust API only** (`tauri-plugin-updater`), with our own UI. It
   downloads the installer, checks its signature and runs it (NSIS on Windows; AppImage or
   `.deb` on Linux), which is what the issue asked for. Writing that ourselves would repeat
   its platform details and its signature check.
2. **A release is official or a pre-release by its tag**, not by GitHub's box: `v1.2.3` is
   official, anything after a hyphen (`v1.2.3-rc.1`) is a pre-release. The app lists the
   repository's releases through GitHub's API and offers the newest of the user's channel; the
   pre-release channel includes official releases, so it moves on to the official one that
   follows. Versions are ordered as semver, except that digits in a pre-release part are
   numbers (`pre10` after `pre2`).
3. **A release is an update once it has `latest.json`**, the manifest the Release workflow
   makes (Tauri's static format, one entry per installer kind: `windows-x86_64-nsis`,
   `linux-x86_64-appimage`, `linux-x86_64-deb`). It is attached last, after the installers it
   names. A release without one (the drum kit's, an older one, one still being built) is
   skipped.
4. **The update key is separate from code signing** (#251). A minisign key made by
   `scripts/setup-updater-key.sh`: the private key is the repository secret
   `TAURI_SIGNING_PRIVATE_KEY`, the public key is in `tauri.conf.json`
   (`plugins.updater.pubkey`) and so in every installed app. A separate `updates` job signs the
   finished installers with the Tauri CLI (installed without install scripts, read-only token),
   so the build jobs never see the key and a local installer build needs none
   (`createUpdaterArtifacts` would require it). Without the secret a release is made as before,
   with no manifest. Losing the key means no installed app can be updated again: the owner
   keeps a copy.
5. **The user's part is one click.** The app looks by itself when it starts and every 12
   hours (setting, on by default) and shows a button in the title bar, nothing more. **Update
   and restart** downloads in the background (progress, Cancel), asks about unsaved changes the
   same way closing the window does, installs and starts the new version; the start page then offers to
   restore the songs (the session restore, ADR 0007). The pre-release channel is a setting, off by default.
   What's new opens the handbook's page of that version.
6. **Only an installed release updates.** Not a build from source or from CI (version
   `0.0.0`), not a program that isn't one of our bundles (no bundle type), not a build without
   the public key. Elsewhere (a browser) nothing shows.
7. **A signature names its version** (#612). The manifest isn't signed, so the Release workflow
   signs each installer for its tag's version (`signer sign --app-version`, checked by
   `update-manifest.mjs`) and the app insists on it (`requireSignedVersion`): an old signed
   installer can't be offered as a newer version. Releases up to `v0.1.0-pre3` have no version
   in their signatures; no app that requires one is offered them.
8. **The downloaded installer is removed** (#610). The plugin leaves it in the temp folder on
   Windows; the next start deletes it (`leftovers.rs`).

## Consequences and open points

- An installer that isn't signed with our key is never run; a tampered download is refused
  (tried with the plugin, vault note).
- The release list is read without a token: GitHub allows 60 requests an hour per address, and
  the app asks once every 12 hours. A rate limit shows as a failed look, not as an update.
- The app never downgrades: choosing the official channel while running a pre-release waits
  for the next official release.
- `.deb` installs ask for the password through the system's dialog (`pkexec`); the AppImage
  replaces itself where it lies and needs write access to its folder.
- Windows code signing (#251) is independent: the updater also works unsigned, but SmartScreen
  may still warn when it starts the new installer.
- Not tried yet: the install of the AppImage and the `.deb`, and an update with unsaved songs on
  real systems (#602).
