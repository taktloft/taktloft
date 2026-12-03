// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The installer against an HTTP server in the test (no internet): made-up archives shaped
//! like Surge XT's, pinned by their real hashes.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use super::*;

/// Serves `routes` (path → body) on 127.0.0.1; `/moved/X` redirects to `/X`.
fn serve(routes: HashMap<String, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).is_err() || header.trim().is_empty() {
                    break;
                }
            }
            let response = if let Some(rest) = path.strip_prefix("/moved/") {
                format!("HTTP/1.1 302 Found\r\nLocation: /{rest}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .into_bytes()
            } else if let Some(body) = routes.get(&path) {
                let mut r = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .into_bytes();
                r.extend_from_slice(body);
                r
            } else {
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            };
            let _ = stream.write_all(&response);
        }
    });
    format!("http://{address}")
}

fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(encoder);
    for (name, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder.append_data(&mut header, name, *data).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap()
}

fn zip_file(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in files {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn asset(base: &str, path: &str, bytes: &[u8], archive: Archive, picks: Vec<Pick>) -> Asset {
    Asset {
        url: format!("{base}{path}"),
        size: bytes.len() as u64,
        sha256: sha256(bytes),
        archive,
        picks,
    }
}

/// A package like Surge XT: a plugins-only archive (`zip`: the Windows one) with more than
/// we need, and the data archive.
fn fixture(zip: bool, plugin_path: &str) -> (Package, HashMap<String, Vec<u8>>) {
    let plugins: &[(&str, &[u8])] = &[
        ("./Surge XT.clap", b"clap"),
        ("./Surge XT Effects.clap", b"fx"),
        ("./surge-xt-cli", b"cli"),
        ("./Surge XT.vst3/Contents/x86_64-linux/Surge XT.so", b"vst3"),
        ("./Surge XT", b"standalone"),
    ];
    let plugins = if zip {
        let names: Vec<(&str, &[u8])> = [
            ("Surge XT.clap", b"clap" as &[u8]),
            ("Surge XT.exe", b"exe"),
            ("Surge XT.vst3/Contents/x86_64-win/Surge XT.vst3", b"vst3"),
        ]
        .to_vec();
        zip_file(&names)
    } else {
        tar_gz(plugins)
    };
    let data = tar_gz(&[
        ("./README.txt", b"readme"),
        (
            "./Surge Synth Team/SurgeXTData/patches_factory/Pads/a.fxp",
            b"patch",
        ),
        ("./Surge Synth Team/SurgeXTData/wavetables/b.wt", b"table"),
    ]);
    let routes = HashMap::from([
        ("/plugins".to_string(), plugins.clone()),
        ("/data".to_string(), data.clone()),
    ]);
    let package = Package {
        id: "surge-xt".into(),
        name: "Surge XT".into(),
        version: "1.3.4".into(),
        folder: "Surge XT".into(),
        plugin: "Surge XT.clap".into(),
        assets: vec![
            asset(
                "",
                plugin_path,
                &plugins,
                if zip { Archive::Zip } else { Archive::TarGz },
                vec![Pick::new("Surge XT.clap", "Surge XT.clap")],
            ),
            asset(
                "",
                "/data",
                &data,
                Archive::TarGz,
                vec![Pick::new("Surge Synth Team/SurgeXTData/", "SurgeXTData/")],
            ),
        ],
    };
    (package, routes)
}

fn with_base(mut package: Package, base: &str) -> Package {
    for a in &mut package.assets {
        a.url = format!("{base}{}", a.url);
    }
    package
}

fn temporary(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("taktloft-downloads-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Every file under `dir`, relative, sorted.
fn files(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                out.push(
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[test]
fn the_right_hash_installs_only_the_needed_files() {
    for zip in [false, true] {
        let (package, routes) = fixture(zip, "/plugins");
        let package = with_base(package, &serve(routes));
        let dir = temporary(if zip { "zip" } else { "tar" });
        let mut seen = Vec::new();
        let plugin = Installer::direct()
            .install(&package, &dir, &AtomicBool::new(false), &mut |p| {
                seen.push(p)
            })
            .unwrap();
        assert_eq!(plugin, dir.join("Surge XT/Surge XT.clap"));
        assert_eq!(std::fs::read(&plugin).unwrap(), b"clap");
        assert_eq!(
            files(&dir),
            [
                "Surge XT/Surge XT.clap",
                "Surge XT/SurgeXTData/patches_factory/Pads/a.fxp",
                "Surge XT/SurgeXTData/wavetables/b.wt",
                "Surge XT/taktloft-download.txt",
            ]
        );
        assert!(installed(&package, &dir).is_some());
        assert!(up_to_date(&package, &dir));
        let last = seen.last().unwrap();
        assert_eq!(last.stage, Stage::Unpack);
        assert!(
            seen.iter()
                .any(|p| p.stage == Stage::Download && p.done == p.total)
        );
        // Removing is one call, and leaves the plugin folder itself.
        remove(&package, &dir).unwrap();
        assert!(files(&dir).is_empty());
        assert!(installed(&package, &dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_wrong_hash_leaves_nothing_behind() {
    let (mut package, routes) = fixture(false, "/plugins");
    package.assets[1].sha256 = "0".repeat(64);
    let package = with_base(package, &serve(routes));
    let dir = temporary("hash");
    let error = Installer::direct()
        .install(&package, &dir, &AtomicBool::new(false), &mut |_| {})
        .unwrap_err();
    assert!(matches!(error, Error::Hash { .. }), "{error}");
    assert!(error.to_string().contains("SHA-256"), "{error}");
    assert!(files(&dir).is_empty(), "{:?}", files(&dir));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    // A wrong size, and a missing file, too.
    let (mut package, routes) = fixture(false, "/plugins");
    package.assets[0].size += 1;
    let base = serve(routes);
    let error = Installer::direct()
        .install(
            &with_base(package, &base),
            &dir,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap_err();
    assert!(matches!(error, Error::Size { .. }), "{error}");
    let (package, _) = fixture(false, "/nothing-here");
    let error = Installer::direct()
        .install(
            &with_base(package, &base),
            &dir,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap_err();
    assert!(matches!(error, Error::Http { .. }), "{error}");
    assert!(error.to_string().contains("404"), "{error}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_update_keeps_the_installed_version() {
    let (package, routes) = fixture(false, "/plugins");
    let base = serve(routes);
    let dir = temporary("update");
    let good = with_base(package.clone(), &base);
    Installer::direct()
        .install(&good, &dir, &AtomicBool::new(false), &mut |_| {})
        .unwrap();
    let mut bad = good.clone();
    bad.assets[1].sha256 = "1".repeat(64);
    assert!(
        Installer::direct()
            .install(&bad, &dir, &AtomicBool::new(false), &mut |_| {})
            .is_err()
    );
    assert!(up_to_date(&good, &dir));
    assert_eq!(files(&dir).len(), 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_cancel_leaves_nothing_behind() {
    let (package, routes) = fixture(false, "/plugins");
    let package = with_base(package, &serve(routes));
    let dir = temporary("cancel");
    // Cancelled while downloading the second file, and while unpacking.
    for stage in [Stage::Download, Stage::Unpack] {
        let cancel = AtomicBool::new(false);
        let first = package.assets[0].size;
        let error = Installer::direct()
            .install(&package, &dir, &cancel, &mut |p| {
                if p.stage == stage && p.done > first.min(p.total / 2) {
                    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            })
            .unwrap_err();
        assert!(matches!(error, Error::Cancelled), "{error}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "{stage:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_redirect_is_followed() {
    let (package, routes) = fixture(false, "/moved/plugins");
    let package = with_base(package, &serve(routes));
    let dir = temporary("redirect");
    Installer::direct()
        .install(&package, &dir, &AtomicBool::new(false), &mut |_| {})
        .unwrap();
    assert!(installed(&package, &dir).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn surge_xt_is_pinned_for_windows_and_linux_only() {
    match surge_xt() {
        Some(p) => {
            assert_eq!(p.assets.len(), 2);
            assert!(p.assets.iter().all(|a| a.sha256.len() == 64
                && a.url.starts_with("https://github.com/surge-synthesizer/")));
            // "about 300 MB" on Windows, 350 on Linux (its plugins come with debug data).
            assert!((300..=350).contains(&megabytes(p.size())));
            assert_eq!(find("surge-xt"), Some(p));
        }
        None => assert!(offered().is_empty()),
    }
    assert_eq!(megabytes(302_000_000), 300);
    assert_eq!(megabytes(350_058_554), 350);
}

#[test]
fn answers_are_remembered_and_not_now_only_for_this_run() {
    let dir = temporary("answers");
    let file = dir.join("answers.tsv");
    let downloads = Downloads::fake(dir.join("plugins"), Some(file.clone()));
    if downloads.packages().is_empty() {
        return;
    }
    assert!(downloads.ask("surge-xt"));
    downloads.answer("surge-xt", Answer::Later).unwrap();
    assert!(!downloads.ask("surge-xt"));
    // The next start asks again.
    let downloads = Downloads::fake(dir.join("plugins"), Some(file.clone()));
    assert!(downloads.ask("surge-xt"));
    downloads.answer("surge-xt", Answer::Never).unwrap();
    let downloads = Downloads::fake(dir.join("plugins"), Some(file.clone()));
    assert!(!downloads.ask("surge-xt"));
    assert!(
        downloads
            .to_json(false, |_, _| None)
            .contains(r#""ask":false"#)
    );
    downloads.answer("surge-xt", Answer::Ask).unwrap();
    assert!(downloads.ask("surge-xt"));
    assert!(downloads.answer("nothing", Answer::Never).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_fake_download_reports_progress_and_can_be_cancelled() {
    let downloads = Downloads::fake(PathBuf::from("/nowhere"), None);
    if downloads.packages().is_empty() {
        return; // no Surge XT build for this system
    }
    let package = downloads.packages()[0].clone();
    assert!(!downloads.is_installed(&package));
    downloads.start("surge-xt", || {}).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(350));
    assert!(
        downloads
            .to_json(false, |_, _| None)
            .contains(r#""state":"running""#)
    );
    downloads.cancel("surge-xt");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(matches!(downloads.job("surge-xt"), Some(Job::Cancelled)));
    assert!(!downloads.is_installed(&package));
    let (send, receive) = std::sync::mpsc::channel();
    downloads
        .start("surge-xt", move || send.send(()).unwrap())
        .unwrap();
    receive
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(downloads.is_installed(&package));
    assert!(matches!(downloads.job("surge-xt"), Some(Job::Done)));
    downloads.remove("surge-xt").unwrap();
    assert!(!downloads.is_installed(&package));
}
