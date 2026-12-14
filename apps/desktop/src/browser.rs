// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Opens the handbook in the system's web browser (#597). The UI's help links are
//! `window.open` calls (in a plain browser they open a tab); the desktop app lets no page open
//! a window of its own except a panel (`popout_window`), and sends this one address, and no
//! other, to the system browser instead.

use std::io;
use std::process::{Command, Stdio};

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
    let mut command = opener(url);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command.spawn()?;
    // The opener returns once the browser has the address; this only collects it.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(windows)]
fn opener(url: &str) -> Command {
    use std::os::windows::process::CommandExt;
    // CREATE_NO_WINDOW: no console flashes up. The address is one argument, never a command line.
    let mut command = Command::new("rundll32");
    command
        .args(["url.dll,FileProtocolHandler", url])
        .creation_flags(0x0800_0000);
    command
}

#[cfg(target_os = "macos")]
fn opener(url: &str) -> Command {
    let mut command = Command::new("open");
    command.arg(url);
    command
}

#[cfg(all(unix, not(target_os = "macos")))]
fn opener(url: &str) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(url);
    command
}

#[cfg(test)]
mod tests {
    use super::is_handbook;

    fn handbook(url: &str) -> bool {
        is_handbook(&url.parse().expect("a URL"))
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
