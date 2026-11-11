// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds NAM's C++ core (vendor/nam) and our bridge to it (cpp/nam_bridge.cpp) when the
//! `nam-core` feature is on (ADR 0005). Always optimized: unoptimized Eigen code is far too
//! slow even for tests.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rerun-if-changed=vendor");
    if std::env::var_os("CARGO_FEATURE_NAM_CORE").is_none() {
        return;
    }
    let mut sources: Vec<std::path::PathBuf> = Vec::new();
    for dir in ["vendor/nam/NAM", "vendor/nam/NAM/wavenet"] {
        for entry in std::fs::read_dir(dir).expect("vendored NAM core") {
            let path = entry.expect("directory entry").path();
            if path.extension().is_some_and(|e| e == "cpp") {
                sources.push(path);
            }
        }
    }
    sources.sort();
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc");
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++20")
        .opt_level(3)
        .debug(false)
        .warnings(false)
        .include("vendor/nam")
        .include("vendor/eigen")
        .include("vendor/nlohmann")
        .define("NDEBUG", None)
        .define("NAM_ENABLE_A2_FAST", None)
        .file("cpp/nam_bridge.cpp")
        .files(&sources);
    if msvc {
        // Eigen-heavy translation units exceed MSVC's default section count.
        build
            .flag("/bigobj")
            .flag("/EHsc")
            .define("NOMINMAX", None)
            .define("WIN32_LEAN_AND_MEAN", None);
    }
    // NAM core registers its architectures (WaveNet, LSTM, …) from static initializers in
    // files nothing else references; link the whole archive so the linker keeps them.
    build.link_lib_modifier("+whole-archive");
    build.compile("nam_core");
}
