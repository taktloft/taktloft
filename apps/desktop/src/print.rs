// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The system's print dialog for the pages the UI has put into the main window (#151).
//!
//! On Windows the UI opens it itself (`window.print()`): WebView2 takes the paper from the
//! page's style sheet. WebKitGTK doesn't: there the paper and its margins are given to the
//! print operation here.

use tauri::AppHandle;

/// Prints the main window on paper of this size in millimetres, after the system's dialog.
/// Answers whether it was printed (`false`: cancelled) once the pages may go; an error says why
/// it failed. `None`: the page has to print itself here.
#[tauri::command(async)]
pub fn print_window(app: AppHandle, width: f64, height: f64) -> Result<Option<bool>, String> {
    imp::print(&app, width, height)
}

#[cfg(target_os = "linux")]
mod imp {
    use std::cell::Cell;
    use std::sync::mpsc;

    use gtk::prelude::{Cast, WidgetExt};
    use gtk::{PageOrientation, PageSetup, PaperSize, Unit};
    use tauri::{AppHandle, Manager};
    use webkit2gtk::{PrintOperation, PrintOperationExt, PrintOperationResponse};

    /// The paper of this size (upright, in millimetres): the system's own if it knows one, as
    /// printers go by its name.
    fn paper(width: f64, height: f64) -> PaperSize {
        let near = |a: f64, b: f64| (a - b).abs() < 1.0;
        PaperSize::paper_sizes(false)
            .into_iter()
            .find(|p| near(p.width(Unit::Mm), width) && near(p.height(Unit::Mm), height))
            .unwrap_or_else(|| {
                PaperSize::new_custom("taktloft", "Taktloft", width, height, Unit::Mm)
            })
    }

    fn page_setup(width: f64, height: f64) -> PageSetup {
        let setup = PageSetup::new();
        setup.set_paper_size(&paper(width.min(height), width.max(height)));
        if width > height {
            setup.set_orientation(PageOrientation::Landscape);
        }
        // The pages have their margins in them.
        setup.set_top_margin(0.0, Unit::Mm);
        setup.set_bottom_margin(0.0, Unit::Mm);
        setup.set_left_margin(0.0, Unit::Mm);
        setup.set_right_margin(0.0, Unit::Mm);
        setup
    }

    pub fn print(app: &AppHandle, width: f64, height: f64) -> Result<Option<bool>, String> {
        let window = app.get_webview_window("main").ok_or("no window")?;
        let (send, answer) = mpsc::channel();
        window
            .with_webview(move |webview| {
                let view = webview.inner();
                let operation = PrintOperation::new(&view);
                operation.set_page_setup(&page_setup(width, height));
                let failed = send.clone();
                operation.connect_failed(move |_, error| {
                    let _ = failed.send(Err(error.to_string()));
                });
                let finished = send.clone();
                operation.connect_finished(move |_| {
                    let _ = finished.send(Ok(true));
                });
                let parent = view
                    .toplevel()
                    .and_then(|top| top.downcast::<gtk::Window>().ok());
                match operation.run_dialog(parent.as_ref()) {
                    // The signals say when it is done; `failed` comes before `finished`.
                    PrintOperationResponse::Print => {
                        // The operation has to live until then.
                        let kept = Cell::new(Some(operation.clone()));
                        operation.connect_finished(move |_| drop(kept.take()));
                    }
                    _ => {
                        let _ = send.send(Ok(false));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        answer.recv().map_err(|e| e.to_string())?.map(Some)
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    pub fn print(_: &tauri::AppHandle, _: f64, _: f64) -> Result<Option<bool>, String> {
        Ok(None)
    }
}
