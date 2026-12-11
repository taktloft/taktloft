// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

fn main() {
    // tauri-build only reruns this script when its configuration files change, not when the
    // icons do. On Windows the exe's icon and the window's default icon both come from the
    // resource it compiles from `icons/icon.ico`, so without this a rebuild after a new logo
    // keeps the old icon (#509).
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build();
}
