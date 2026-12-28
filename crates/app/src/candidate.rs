// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Startup smoke test before a Windows update replaces a working program. This
//! process never enters the workspace, loads a user profile or registers a handler.

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, AppContext as _, Context, IntoElement, ParentElement as _, QuitMode, Render, Window,
    WindowOptions,
};

struct Probe(Rc<Cell<bool>>);

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.set(true);
        gpui::div().child(t!("limen.product").into_owned())
    }
}

pub(super) fn run(requested: &[String]) -> ExitCode {
    if crate::platform::sys::too_old_for_windows()
        || !crate::settings::candidate_compatible(requested)
    {
        return ExitCode::FAILURE;
    }
    // The only process that can exit here is the disposable --candidate-check
    // process. Do not let a stalled driver keep Setup waiting indefinitely.
    let (finished, wait) = std::sync::mpsc::channel::<()>();
    let Ok(guard) = std::thread::Builder::new()
        .name("limen-start-check".to_owned())
        .spawn(move || {
            if wait.recv_timeout(Duration::from_secs(20)).is_err() {
                std::process::exit(1);
            }
        })
    else {
        return ExitCode::FAILURE;
    };
    let ok = Rc::new(Cell::new(false));
    let result = Rc::clone(&ok);
    gpui_platform::application()
        .with_assets(crate::assets::Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            let options = WindowOptions {
                show: false,
                focus: false,
                titlebar: None,
                ..WindowOptions::default()
            };
            let rendered = Rc::new(Cell::new(false));
            let probe = Rc::clone(&rendered);
            // GPUI performs the first draw synchronously in open_window.
            let window = cx.open_window(options, move |_, cx| cx.new(|_| Probe(probe)));
            result.set(window.is_ok() && rendered.get());
            cx.quit();
        });
    let _ = finished.send(());
    if guard.join().is_ok() && ok.get() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// A portable update is already verified and still held against replacement by
/// the caller. Test the exact incoming build before moving the installed file.
pub(super) fn test_portable(path: &std::path::Path, version: &str) -> bool {
    use std::os::windows::process::CommandExt as _;
    use std::time::Instant;

    if !path.is_absolute() {
        return false;
    }
    let Ok(mut child) = std::process::Command::new(path)
        .args(["--candidate-check", version])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
    else {
        return false;
    };
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        match child.try_wait() {
            Ok(Some(code)) => return code.success(),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                // A disposable probe only. Never terminate the active file manager.
                if child.kill().is_ok() {
                    let _ = child.wait();
                }
                return false;
            }
        }
    }
}
