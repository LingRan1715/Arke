// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Independent of the GPUI runtime, index service, network and main executable.
//! Default command-line mode is read-only. The GUI always asks before changing anything.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, reason = "fixture failures should fail the test")
)]

#[cfg(windows)]
mod folders;
#[cfg(windows)]
mod program;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod ui;

use std::process::ExitCode;

#[cfg(windows)]
fn main() -> ExitCode {
    match ui::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(()) => ExitCode::FAILURE,
    }
}

#[cfg(not(windows))]
fn main() -> ExitCode {
    ExitCode::FAILURE
}
