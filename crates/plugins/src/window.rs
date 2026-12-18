// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Top-level windows that plugin editors are embedded into: X11 on Linux, Win32 on Windows.
//!
//! The spike opens each editor in its own window, as most DAWs do. In the app, Tauri owns
//! the main window; plugin editors would still get their own native windows, created here.
//! macOS (NSView) is not done: no Mac to test on (plan §18).

use std::sync::atomic::{AtomicU64, Ordering};

use crate::Error;

/// The window that editor windows belong to, 0 for none (see [`set_owner`]).
static OWNER: AtomicU64 = AtomicU64::new(0);

/// Makes editor windows opened from now on belong to `owner`, the app's main window (issue
/// #322). On Windows they become windows owned by it: Windows keeps them above the main
/// window, brings them back when the main window comes to the front and minimises them with
/// it. Elsewhere this does nothing yet.
///
/// The owner must outlive the editors or be the window whose closing ends the app: Windows
/// destroys owned windows together with their owner.
pub fn set_owner(owner: Option<WindowId>) {
    OWNER.store(owner.map_or(0, |w| w.0), Ordering::Relaxed);
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn owner() -> Option<WindowId> {
    match OWNER.load(Ordering::Relaxed) {
        0 => None,
        w => Some(WindowId(w)),
    }
}

/// Identifies a window across platforms (X11 window id or HWND).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowEvent {
    /// The user asked to close the window (close button, Alt+F4).
    CloseRequested(WindowId),
    /// The window's client area now has this size, in physical pixels.
    Resized(WindowId, u32, u32),
}

#[cfg(target_os = "linux")]
pub use x11::Windows;

#[cfg(windows)]
pub use win32::Windows;

#[cfg(not(any(target_os = "linux", windows)))]
pub use unsupported::Windows;

#[cfg(target_os = "linux")]
mod x11 {
    use std::os::fd::{AsRawFd, RawFd};

    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xproto::{
        AtomEnum, ConfigureWindowAux, ConnectionExt, CreateWindowAux, EventMask, PropMode,
        StackMode, WindowClass,
    };
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    use super::{WindowEvent, WindowId};
    use crate::Error;

    fn x_err(e: impl std::fmt::Display) -> Error {
        Error::Window(format!("X11: {e}"))
    }

    struct Open {
        connection: RustConnection,
        screen: usize,
        wm_protocols: u32,
        wm_delete_window: u32,
        net_wm_name: u32,
        utf8_string: u32,
        /// Last known size per window, to report only real changes.
        sizes: Vec<(u32, u32, u32)>,
    }

    /// The X11 connection for editor windows, opened on first use.
    #[derive(Default)]
    pub struct Windows {
        open: Option<Open>,
    }

    impl Windows {
        fn open(&mut self) -> Result<&mut Open, Error> {
            if self.open.is_none() {
                let (connection, screen) = x11rb::connect(None).map_err(x_err)?;
                let atom = |name: &[u8]| -> Result<u32, Error> {
                    Ok(connection
                        .intern_atom(false, name)
                        .map_err(x_err)?
                        .reply()
                        .map_err(x_err)?
                        .atom)
                };
                let wm_protocols = atom(b"WM_PROTOCOLS")?;
                let wm_delete_window = atom(b"WM_DELETE_WINDOW")?;
                let net_wm_name = atom(b"_NET_WM_NAME")?;
                let utf8_string = atom(b"UTF8_STRING")?;
                self.open = Some(Open {
                    connection,
                    screen,
                    wm_protocols,
                    wm_delete_window,
                    net_wm_name,
                    utf8_string,
                    sizes: Vec::new(),
                });
            }
            Ok(self.open.as_mut().unwrap())
        }

        /// Creates and shows a window with a client area of `width` × `height`.
        pub fn create(
            &mut self,
            title: &str,
            width: u32,
            height: u32,
            resizable: bool,
        ) -> Result<WindowId, Error> {
            let x = self.open()?;
            let c = &x.connection;
            let screen = &c.setup().roots[x.screen];
            let window = c.generate_id().map_err(x_err)?;
            let (w, h) = (width.clamp(1, 16384) as u16, height.clamp(1, 16384) as u16);
            c.create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                window,
                screen.root,
                0,
                0,
                w,
                h,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new()
                    .background_pixel(screen.black_pixel)
                    .event_mask(EventMask::STRUCTURE_NOTIFY),
            )
            .map_err(x_err)?;
            c.change_property32(
                PropMode::REPLACE,
                window,
                x.wm_protocols,
                AtomEnum::ATOM,
                &[x.wm_delete_window],
            )
            .map_err(x_err)?;
            c.change_property8(
                PropMode::REPLACE,
                window,
                AtomEnum::WM_NAME,
                AtomEnum::STRING,
                title.as_bytes(),
            )
            .map_err(x_err)?;
            c.change_property8(
                PropMode::REPLACE,
                window,
                x.net_wm_name,
                x.utf8_string,
                title.as_bytes(),
            )
            .map_err(x_err)?;
            if !resizable {
                set_fixed_size(c, window, w, h)?;
            }
            c.map_window(window).map_err(x_err)?;
            // The plugin talks to the X server over its own connection, so the window must
            // exist on the server before we hand its id over.
            c.flush().map_err(x_err)?;
            c.sync().map_err(x_err)?;
            x.sizes.push((window, u32::from(w), u32::from(h)));
            Ok(WindowId(u64::from(window)))
        }

        pub fn resize(&mut self, id: WindowId, width: u32, height: u32) {
            let Some(x) = self.open.as_mut() else { return };
            let window = id.0 as u32;
            let (w, h) = (width.clamp(1, 16384), height.clamp(1, 16384));
            let c = &x.connection;
            let _ = c.configure_window(window, &ConfigureWindowAux::new().width(w).height(h));
            let _ = c.flush();
            if let Some(entry) = x.sizes.iter_mut().find(|s| s.0 == window) {
                *entry = (window, w, h);
            }
        }

        /// Puts the window on top of the others (an editor that is open already but covered).
        /// New windows come up on top anyway; the window manager may still decide otherwise.
        pub fn raise(&mut self, id: WindowId) {
            let Some(x) = self.open.as_mut() else { return };
            let c = &x.connection;
            let _ = c.map_window(id.0 as u32);
            let _ = c.configure_window(
                id.0 as u32,
                &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
            );
            let _ = c.flush();
        }

        pub fn destroy(&mut self, id: WindowId) {
            let Some(x) = self.open.as_mut() else { return };
            let window = id.0 as u32;
            let _ = x.connection.destroy_window(window);
            let _ = x.connection.flush();
            x.sizes.retain(|s| s.0 != window);
        }

        /// The connection's file descriptor, to wait on together with the plugins' ones.
        pub fn fd(&self) -> Option<RawFd> {
            self.open
                .as_ref()
                .map(|x| x.connection.stream().as_raw_fd())
        }

        /// Reads all pending window events. Never blocks.
        pub fn events(&mut self) -> Vec<WindowEvent> {
            let mut events = Vec::new();
            let Some(x) = self.open.as_mut() else {
                return events;
            };
            while let Ok(Some(event)) = x.connection.poll_for_event() {
                match event {
                    Event::ClientMessage(m)
                        if m.type_ == x.wm_protocols
                            && m.data.as_data32()[0] == x.wm_delete_window =>
                    {
                        events.push(WindowEvent::CloseRequested(WindowId(u64::from(m.window))));
                    }
                    Event::ConfigureNotify(c) => {
                        let (w, h) = (u32::from(c.width), u32::from(c.height));
                        if let Some(entry) = x.sizes.iter_mut().find(|s| s.0 == c.window)
                            && (entry.1, entry.2) != (w, h)
                        {
                            *entry = (c.window, w, h);
                            events.push(WindowEvent::Resized(WindowId(u64::from(c.window)), w, h));
                        }
                    }
                    _ => {}
                }
            }
            events
        }
    }

    /// WM_NORMAL_HINTS with min = max size, so window managers don't offer resizing.
    fn set_fixed_size(c: &RustConnection, window: u32, w: u16, h: u16) -> Result<(), Error> {
        // Layout of XSizeHints: flags, x, y, width, height, min w/h, max w/h, … (18 longs).
        const P_MIN_SIZE: u32 = 1 << 4;
        const P_MAX_SIZE: u32 = 1 << 5;
        let mut hints = [0u32; 18];
        hints[0] = P_MIN_SIZE | P_MAX_SIZE;
        hints[5] = u32::from(w);
        hints[6] = u32::from(h);
        hints[7] = u32::from(w);
        hints[8] = u32::from(h);
        c.change_property32(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NORMAL_HINTS,
            AtomEnum::WM_SIZE_HINTS,
            &hints,
        )
        .map_err(x_err)?;
        Ok(())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win32 {
    use std::cell::RefCell;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AdjustWindowRect, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
        DispatchMessageW, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IsIconic, LoadCursorW, MSG,
        MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW,
        SW_RESTORE, SW_SHOW, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
        SetForegroundWindow, SetWindowPos, ShowWindow, TranslateMessage, WM_CLOSE, WM_SIZE,
        WNDCLASSW, WS_MAXIMIZEBOX, WS_OVERLAPPEDWINDOW, WS_THICKFRAME,
    };

    use super::{WindowEvent, WindowId, owner};
    use crate::Error;

    thread_local! {
        /// Events collected by the window procedure until [`Windows::events`] takes them.
        static EVENTS: RefCell<Vec<WindowEvent>> = const { RefCell::new(Vec::new()) };
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    const CLASS_NAME: &str = "PluginEditorWindow";

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let id = WindowId(hwnd as usize as u64);
        match msg {
            WM_CLOSE => {
                // Destroyed by the owner after it has detached the plugin's editor.
                EVENTS.with(|e| e.borrow_mut().push(WindowEvent::CloseRequested(id)));
                0
            }
            WM_SIZE => {
                let w = (lparam as u32) & 0xffff;
                let h = ((lparam as u32) >> 16) & 0xffff;
                EVENTS.with(|e| e.borrow_mut().push(WindowEvent::Resized(id, w, h)));
                0
            }
            // SAFETY: forwarding the arguments we were called with.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    fn style(resizable: bool) -> u32 {
        if resizable {
            WS_OVERLAPPEDWINDOW
        } else {
            WS_OVERLAPPEDWINDOW & !(WS_THICKFRAME | WS_MAXIMIZEBOX)
        }
    }

    /// Outer window size for a client area of `width` × `height`.
    fn outer_size(width: u32, height: u32, resizable: bool) -> (i32, i32) {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        };
        // SAFETY: `rect` is a valid RECT.
        unsafe { AdjustWindowRect(&mut rect, style(resizable), 0) };
        (rect.right - rect.left, rect.bottom - rect.top)
    }

    #[derive(Default)]
    pub struct Windows {
        class_registered: bool,
        resizable: Vec<(u64, bool)>,
    }

    impl Windows {
        pub fn create(
            &mut self,
            title: &str,
            width: u32,
            height: u32,
            resizable: bool,
        ) -> Result<WindowId, Error> {
            let class = wide(CLASS_NAME);
            // SAFETY: plain Win32 calls with valid, NUL-terminated strings that outlive the
            // calls; the class and window procedure are registered once per process.
            unsafe {
                let instance = GetModuleHandleW(std::ptr::null());
                if !self.class_registered {
                    let wc = WNDCLASSW {
                        lpfnWndProc: Some(window_proc),
                        hInstance: instance,
                        lpszClassName: class.as_ptr(),
                        hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                        ..std::mem::zeroed()
                    };
                    RegisterClassW(&wc);
                    self.class_registered = true;
                }
                let (w, h) = outer_size(width, height, resizable);
                let title = wide(title);
                // Owned by the main window, which may live on another thread: that is allowed
                // for owners (not for parents) and doesn't join the threads' input.
                let owner = owner().map_or(std::ptr::null_mut(), |w| w.0 as usize as HWND);
                let hwnd = CreateWindowExW(
                    0,
                    class.as_ptr(),
                    title.as_ptr(),
                    style(resizable),
                    CW_USEDEFAULT,
                    CW_USEDEFAULT,
                    w,
                    h,
                    owner,
                    std::ptr::null_mut(),
                    instance,
                    std::ptr::null(),
                );
                if hwnd.is_null() {
                    return Err(Error::Window("CreateWindowExW failed".into()));
                }
                ShowWindow(hwnd, SW_SHOW);
                let id = WindowId(hwnd as usize as u64);
                self.resizable.push((id.0, resizable));
                Ok(id)
            }
        }

        pub fn resize(&mut self, id: WindowId, width: u32, height: u32) {
            let resizable = self
                .resizable
                .iter()
                .find(|r| r.0 == id.0)
                .is_some_and(|r| r.1);
            let (w, h) = outer_size(width, height, resizable);
            // SAFETY: `id` is a window we created; a stale handle just makes the call fail.
            unsafe {
                SetWindowPos(
                    id.0 as usize as HWND,
                    std::ptr::null_mut(),
                    0,
                    0,
                    w,
                    h,
                    SWP_NOMOVE | SWP_NOZORDER,
                );
            }
        }

        /// Brings the window to the front and gives it the keyboard (owner check of M02, issue
        /// #248: editors opened behind the main window). The windows are made on the plugin
        /// thread, not on the thread of the window the user clicked in, and Windows doesn't let
        /// such a window come to the front by itself: `ShowWindow` leaves it behind the active
        /// one. Making it topmost and at once not topmost again puts it on top of all normal
        /// windows without keeping it there; `SetForegroundWindow` then activates it, which
        /// Windows allows because this process owns the foreground window.
        pub fn raise(&mut self, id: WindowId) {
            let hwnd = id.0 as usize as HWND;
            // SAFETY: as for `resize`.
            unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
                SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
                SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
                SetForegroundWindow(hwnd);
            }
        }

        pub fn destroy(&mut self, id: WindowId) {
            // SAFETY: as for `resize`.
            unsafe { DestroyWindow(id.0 as usize as HWND) };
            self.resizable.retain(|r| r.0 != id.0);
        }

        /// Waits up to `timeout` for window messages, then dispatches all pending ones (for
        /// our windows and the plugins' child windows, which live on this thread too).
        pub fn pump(&mut self, timeout: Duration) {
            // SAFETY: standard message loop on the thread that owns the windows.
            unsafe {
                MsgWaitForMultipleObjects(
                    0,
                    std::ptr::null(),
                    0,
                    timeout.as_millis().min(u128::from(u32::MAX)) as u32,
                    QS_ALLINPUT,
                );
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        pub fn events(&mut self) -> Vec<WindowEvent> {
            EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut()))
        }
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
mod unsupported {
    use super::{WindowEvent, WindowId};
    use crate::Error;

    #[derive(Default)]
    pub struct Windows;

    impl Windows {
        pub fn create(&mut self, _: &str, _: u32, _: u32, _: bool) -> Result<WindowId, Error> {
            Err(Error::Window(
                "plugin editors are not supported on this platform yet".into(),
            ))
        }
        pub fn resize(&mut self, _: WindowId, _: u32, _: u32) {}
        pub fn raise(&mut self, _: WindowId) {}
        pub fn destroy(&mut self, _: WindowId) {}
        pub fn events(&mut self) -> Vec<WindowEvent> {
            Vec::new()
        }
    }
}

/// Error used by every platform when no editor can be shown.
pub(crate) fn no_editor(name: &str) -> Error {
    Error::Window(format!("{name} has no editor this host can show"))
}
