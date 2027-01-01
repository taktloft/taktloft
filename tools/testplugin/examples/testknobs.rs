// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plugins of `src/`, as a library that Cargo builds before it runs `tests/knobs.rs`: it
//! builds a package's examples for its tests, but not where its own library is to be found.

#[path = "../src/lib.rs"]
mod plugins;
