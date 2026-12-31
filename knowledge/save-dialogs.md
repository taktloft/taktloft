---
updated: 2026-12-31
area: platforms
---

# Save dialogs: who adds the file's ending

**Summary:** The desktop app's save dialog (`tauri-plugin-dialog` 2, which uses `rfd` 0.16) adds
the ending the user leaves out on Windows only. On Linux it hands the name on as typed, so the
program adds the ending afterwards, and the dialog's own question about replacing a file was
about another name.

**Used by:** #875, #877 (a dot in a name is no ending), #881 (asking before a file is replaced)

**Related:** [rust-crates](rust-crates.md) (the crates in use)

## Findings

- **Windows:** `rfd` calls `SetDefaultExtension` with the first extension of the first filter,
  so the system's dialog adds it. **verified** (read, not run): `rfd` 0.16.1,
  `src/backend/win_cid/file_dialog/dialog_ffi.rs`, checked 2026-12-31
- **Linux:** `tauri-plugin-dialog` uses `rfd`'s `gtk3` backend by default. It turns on GTK's
  question before replacing a file and passes the extensions as filters only; nothing adds an
  ending. The same holds for the `xdg-portal` backend and its `zenity` fallback
  (`--confirm-overwrite`). **verified** (read, not run): `rfd` 0.16.1, `src/backend/gtk3/`,
  `xdg_desktop_portal.rs`, `linux/zenity.rs`, checked 2026-12-31
- **macOS:** `rfd` sets the panel's allowed file types (`setAllowedFileTypes`).
  **verified** (read): `rfd` 0.16.1, `src/backend/macos/file_dialog/panel_ffi.rs`, checked
  2026-12-31. That the panel then adds the ending is **unverified**; a try on a Mac would tell.

## Open questions

- What the Windows dialog does with a name like "Song v1.2", whose last part looks like an
  ending; needs a try by hand.

## Changelog

- 2026-12-31: created, from reading `rfd`'s source for #877
