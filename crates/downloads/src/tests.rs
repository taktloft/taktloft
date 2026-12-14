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
fn a_small_text_is_fetched_up_to_its_limit() {
    let base = serve(HashMap::from([(
        "/releases".to_string(),
        b"[1, 2, 3]".to_vec(),
    )]));
    let installer = Installer::direct();
    let url = format!("{base}/releases");
    assert_eq!(
        installer.get_text(&url, "application/json", 100).unwrap(),
        "[1, 2, 3]"
    );
    assert!(installer.get_text(&url, "application/json", 4).is_err());
    let error = installer
        .get_text(&format!("{base}/missing"), "application/json", 100)
        .unwrap_err();
    assert!(matches!(error, Error::Http { .. }), "{error}");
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

/// Nothing is asked at the start for now (#583): the app's downloads don't ask, the fake ones
/// (browser tests) do, and a package asked about on purpose does.
#[test]
fn nothing_is_asked_at_the_start_unless_switched_on() {
    assert!(OFFER_AT_START.is_empty());
    let dir = temporary("start-offers");
    let downloads = Downloads::new(dir.join("plugins"), None);
    for package in downloads.packages() {
        assert!(!downloads.ask(&package.id));
    }
    assert!(
        !downloads
            .to_json(false, |_, _| None)
            .contains(r#""ask":true"#)
    );
    // Not asking doesn't take the offer away: it is still listed, for the picker and the
    // settings, and a download can be started.
    assert_eq!(downloads.packages().len(), offered().len());
    let on = Downloads::new(dir.join("plugins"), None).with_start_offers(&["surge-xt"]);
    assert_eq!(on.ask("surge-xt"), !offered().is_empty());
    assert!(!on.ask("another"));
    let _ = std::fs::remove_dir_all(&dir);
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

// ---- The standard folder, the move from the old folder and other copies (#510) -----------

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// What an earlier Taktloft left in its own folder: the package as installed, made by hand.
fn install_by_hand(package: &Package, dir: &Path) {
    let folder = package.folder_in(dir);
    write(&folder.join(&package.plugin), "clap");
    write(&folder.join("SurgeXTData/patches/a.fxp"), "patch");
    write(&folder.join(MARKER), &package.stamp());
}

#[test]
fn a_folder_that_isnt_ours_is_never_replaced_or_removed() {
    let (package, _) = fixture(false, "/plugins");
    // Nothing is served: if it tried to download, the error would be an HTTP one.
    let package = with_base(package, "http://127.0.0.1:9");
    let dir = temporary("foreign");
    write(&dir.join("Surge XT/Surge XT.clap"), "the user's own");
    let error = Installer::direct()
        .install(&package, &dir, &AtomicBool::new(false), &mut |_| {})
        .unwrap_err();
    assert!(matches!(error, Error::Foreign(_)), "{error}");
    assert!(error.to_string().contains("left as it is"));
    assert!(matches!(remove(&package, &dir), Err(Error::Foreign(_))));
    assert_eq!(files(&dir), ["Surge XT/Surge XT.clap"]);
    assert_eq!(
        std::fs::read_to_string(dir.join("Surge XT/Surge XT.clap")).unwrap(),
        "the user's own"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_install_in_the_old_folder_moves_over_without_a_download() {
    let (package, _) = fixture(false, "/plugins");
    let root = temporary("move");
    let (old, new) = (root.join("own"), root.join("standard"));
    install_by_hand(&package, &old);
    assert_eq!(
        migrate(&package, &old, &new).unwrap(),
        Migrated::Moved(new.join("Surge XT/Surge XT.clap"))
    );
    assert!(up_to_date(&package, &new), "the marker moved with it");
    assert_eq!(
        files(&new),
        [
            "Surge XT/Surge XT.clap",
            "Surge XT/SurgeXTData/patches/a.fxp",
            "Surge XT/taktloft-download.txt"
        ]
    );
    assert!(!old.exists(), "the old folder is empty and goes away");
    // A second start finds nothing to move.
    assert_eq!(migrate(&package, &old, &new).unwrap(), Migrated::Nothing);
    // The same folder is no move.
    assert_eq!(migrate(&package, &new, &new).unwrap(), Migrated::Nothing);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_old_folder_keeps_what_isnt_ours() {
    let (package, _) = fixture(false, "/plugins");
    let root = temporary("move-keeps");
    let (old, new) = (root.join("own"), root.join("standard"));
    install_by_hand(&package, &old);
    write(&old.join("Other Synth/Other.clap"), "not ours");
    write(
        &old.join(".download-surge-xt/0.part"),
        "left by a failed install",
    );
    migrate(&package, &old, &new).unwrap();
    assert_eq!(files(&old), ["Other Synth/Other.clap"]);
    assert!(installed(&package, &new).is_some());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_move_never_touches_a_foreign_folder_in_the_new_place() {
    let (package, _) = fixture(false, "/plugins");
    let root = temporary("move-foreign");
    let (old, new) = (root.join("own"), root.join("standard"));
    install_by_hand(&package, &old);
    write(&new.join("Surge XT/Surge XT.clap"), "the user's own");
    assert!(matches!(
        migrate(&package, &old, &new),
        Err(Error::Foreign(_))
    ));
    assert!(installed(&package, &old).is_some(), "the old install stays");
    assert_eq!(
        std::fs::read_to_string(new.join("Surge XT/Surge XT.clap")).unwrap(),
        "the user's own"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn if_both_places_hold_our_install_the_new_one_stays() {
    let (package, _) = fixture(false, "/plugins");
    let root = temporary("move-both");
    let (old, new) = (root.join("own"), root.join("standard"));
    install_by_hand(&package, &old);
    install_by_hand(&package, &new);
    write(&new.join("Surge XT/newer.txt"), "newer");
    assert!(matches!(
        migrate(&package, &old, &new).unwrap(),
        Migrated::Moved(_)
    ));
    assert!(!package.folder_in(&old).exists());
    assert!(new.join("Surge XT/newer.txt").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_app_moves_an_old_install_at_start() {
    let Some(package) = surge_xt() else { return };
    let root = temporary("move-app");
    let (old, new) = (root.join("own"), root.join("standard"));
    install_by_hand(&package, &old);
    let downloads = Downloads::new(new.clone(), None)
        .with_legacy_folder(old.clone())
        .with_search_folders(Vec::new());
    assert!(!downloads.is_installed(&package));
    let moved = downloads.migrate_legacy();
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].0, "Surge XT");
    assert!(downloads.is_installed(&package));
    assert!(up_to_date(&package, &new));
    assert!(
        downloads.migrate_legacy().is_empty(),
        "nothing the second time"
    );
    // Remove takes away what is ours, here and in the old place.
    downloads.remove("surge-xt").unwrap();
    assert!(!downloads.is_installed(&package));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn other_copies_of_the_plugin_are_found_and_left_alone() {
    let (package, _) = fixture(false, "/plugins");
    let root = temporary("others");
    let (ours, system, vst3) = (
        root.join("standard"),
        root.join("common"),
        root.join("vst3"),
    );
    install_by_hand(&package, &ours);
    // Another version, installed by the user: flat, in a sub-folder, and a VST3 bundle.
    write(&system.join("Surge XT.clap"), "1.2.0");
    write(&system.join("Vendor/surge xt.CLAP"), "1.1.0");
    write(
        &vst3.join("Surge XT.vst3/Contents/x86_64-linux/Surge XT.so"),
        "vst3",
    );
    // Not copies: another plugin of the same family, a hidden folder, our own install.
    write(&system.join("Surge XT Effects.clap"), "fx");
    write(&system.join(".hidden/Surge XT.clap"), "hidden");
    let folders = vec![
        ours.clone(),
        system.clone(),
        vst3.clone(),
        root.join("missing"),
    ];
    let found = others(&package, &ours, &folders);
    assert_eq!(
        found,
        [
            system.join("Surge XT.clap"),
            system.join("Vendor/surge xt.CLAP"),
            vst3.join("Surge XT.vst3"),
        ]
    );
    // Nothing is changed.
    assert_eq!(
        std::fs::read_to_string(system.join("Surge XT.clap")).unwrap(),
        "1.2.0"
    );
    assert!(installed(&package, &ours).is_some());
    // With nothing else installed, there is nothing to warn about.
    assert!(others(&package, &ours, std::slice::from_ref(&ours)).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_offers_name_other_copies_once_the_plugin_is_installed() {
    let dir = temporary("others-json");
    let downloads = Downloads::fake(dir.clone(), None);
    let Some(package) = downloads.packages().first().cloned() else {
        return; // no Surge XT build for this system
    };
    write(&dir.join("Elsewhere/Surge XT.clap"), "1.2.0");
    // Not installed: nothing to warn about yet.
    assert!(
        downloads
            .to_json(false, |_, _| None)
            .contains(r#""others":[]"#)
    );
    let (send, receive) = std::sync::mpsc::channel();
    downloads
        .start("surge-xt", move || send.send(()).unwrap())
        .unwrap();
    receive
        .recv_timeout(std::time::Duration::from_secs(10))
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(downloads.is_installed(&package));
    let json = downloads.to_json(false, |_, _| None);
    // From its parts: on Windows a `/` inside a join stays a `/`, and the scan reports `\`.
    let expected = dir.join("Elsewhere").join("Surge XT.clap");
    assert!(
        json.contains(&format!(
            r#""others":["{}"]"#,
            expected.to_string_lossy().replace('\\', "\\\\")
        )),
        "{json}"
    );
    downloads.remove("surge-xt").unwrap();
    assert!(
        downloads
            .to_json(false, |_, _| None)
            .contains(r#""others":[]"#)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_standard_folders_are_the_ones_the_plugin_scan_reads() {
    // This crate may not use `plugins` (ADR 0009), so it names the folders itself.
    let ours = standard_folders();
    for format in [plugins::Format::Clap, plugins::Format::Vst3] {
        for path in plugins::default_paths(format) {
            // `CLAP_PATH` is the user's own addition.
            let from_env = std::env::var_os("CLAP_PATH")
                .is_some_and(|v| std::env::split_paths(&v).any(|p| p == path));
            assert!(
                from_env || ours.contains(&path),
                "{path:?} is not in {ours:?}"
            );
        }
    }
    // The folder downloads go into is one of them, and the CLAP one.
    if let Some(folder) = standard_folder() {
        assert!(ours.contains(&folder));
    }
}

#[test]
fn the_marker_records_what_taktloft_installed() {
    let (package, _) = fixture(false, "/plugins");
    let dir = temporary("marker");
    // The user's own install of the same plugin: no marker, so it isn't ours.
    write(&dir.join("Surge XT/Surge XT.clap"), "theirs");
    assert_eq!(installed_version(&package, &dir), None);
    let _ = std::fs::remove_dir_all(&dir);
    // Ours: the marker names the id and the version.
    install_by_hand(&package, &dir);
    assert_eq!(installed_version(&package, &dir), Some("1.3.4".into()));
    // A marker of another package, or one without its plugin file, doesn't count.
    write(&dir.join("Surge XT/taktloft-download.txt"), "other\n1.0\n");
    assert_eq!(installed_version(&package, &dir), None);
    let _ = std::fs::remove_dir_all(&dir);
}
