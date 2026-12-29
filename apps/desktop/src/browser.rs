// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Opens things outside the app with the system's own programs: the handbook, and what an export
//! has written ([`open_written`], #812).
//!
//! The handbook opens in the web browser (#597). The UI's help links are
//! `window.open` calls (in a plain browser they open a tab); the desktop app lets no page open
//! a window of its own except a panel (`popout_window`), and sends this one address, and no
//! other, to the system browser instead.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

use workspace::app::OpenExport;

/// Where the handbook is (#256); the UI's `HANDBOOK` in `ui/src/help.ts` is the same address.
const HANDBOOK_HOST: &str = "docs.taktloft.com";

/// Whether `url` is a page of the handbook: `https`, that host, the default port and no login.
pub fn is_handbook(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some(HANDBOOK_HOST)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

/// Opens `url` with the system's default browser, without waiting for it.
pub fn open(url: &str) -> io::Result<()> {
    run(opener(url.as_ref()))
}

/// Opens a file an export has written with the program the system has for it, or its folder
/// (selected there, where the system can do that), without waiting for it.
pub fn open_written(file: &Path, how: OpenExport) -> io::Result<()> {
    // The openers answer for a missing file in windows of their own, if at all.
    if !file.try_exists()? {
        return Err(io::ErrorKind::NotFound.into());
    }
    run(match how {
        OpenExport::File => opener(file.as_os_str()),
        OpenExport::Folder => folder_opener(file),
    })
}

fn run(mut command: Command) -> io::Result<()> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command.spawn()?;
    // The opener returns once the program has started; this only collects it.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(windows)]
fn opener(target: &std::ffi::OsStr) -> Command {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW: no console flashes up. The address is one argument, never a command line.
    let mut command = Command::new("rundll32");
    command
        .arg("url.dll,FileProtocolHandler")
        .arg(target)
        .creation_flags(0x0800_0000);
    command
}

/// Explorer reads its command line itself: `/select,` and the path in quotes, which no Windows
/// path can contain.
#[cfg(windows)]
fn folder_opener(file: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    let mut select = std::ffi::OsString::from("/select,\"");
    select.push(file);
    select.push("\"");
    let mut command = Command::new("explorer");
    command.raw_arg(select);
    command
}

#[cfg(target_os = "macos")]
fn opener(target: &std::ffi::OsStr) -> Command {
    let mut command = Command::new("open");
    command.arg(target);
    command
}

#[cfg(target_os = "macos")]
fn folder_opener(file: &Path) -> Command {
    let mut command = Command::new("open");
    command.arg("-R").arg(file);
    command
}

#[cfg(all(unix, not(target_os = "macos")))]
fn opener(target: &std::ffi::OsStr) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(target);
    command
}

#[cfg(all(unix, not(target_os = "macos")))]
fn folder_opener(file: &Path) -> Command {
    opener(file.parent().unwrap_or(file).as_os_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handbook(url: &str) -> bool {
        is_handbook(&url.parse().expect("a URL"))
    }

    #[test]
    fn a_file_that_is_gone_is_an_error() {
        let gone = std::env::temp_dir().join("taktloft-no-such-export.pdf");
        for how in [OpenExport::File, OpenExport::Folder] {
            let error = open_written(&gone, how).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::NotFound);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_folder_is_the_one_the_file_is_in() {
        let args = |command: Command| -> Vec<_> {
            command.get_args().map(std::ffi::OsStr::to_owned).collect()
        };
        let file = Path::new("/music/My songs/Song, live.pdf");
        assert_eq!(args(folder_opener(file)), ["/music/My songs"]);
        assert_eq!(args(opener(file.as_os_str())), [file.as_os_str()]);
    }

    #[test]
    fn only_the_handbook_opens_in_the_browser() {
        assert!(handbook("https://docs.taktloft.com/"));
        assert!(handbook(
            "https://docs.taktloft.com/v1.2.3/how-to/lyrics/#x"
        ));
        assert!(handbook("https://docs.taktloft.com/next/"));
        assert!(!handbook("http://docs.taktloft.com/"));
        assert!(!handbook("https://docs.taktloft.com.example.org/"));
        assert!(!handbook("https://example.org/docs.taktloft.com/"));
        assert!(!handbook("https://docs.taktloft.com:8443/"));
        assert!(!handbook("https://user@docs.taktloft.com/"));
        assert!(!handbook("file:///etc/passwd"));
        assert!(!handbook("tauri://localhost/popout.html"));
    }
}
