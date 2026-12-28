// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Running an imported command or dropping files on a script requires a
//! fresh, explicit answer. Do not write argument files or hold temporary
//! inputs for a requested launch until it has been approved.

use crate::shell::{Shell, ShellError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static ASKING: AtomicBool = AtomicBool::new(false);

/// Claimed before posting work. All menu, palette and key paths share the
/// reservation. Dropping it without an affirmative answer does nothing.
pub(crate) struct Request(());

impl Request {
    pub(crate) fn reserve() -> Option<Self> {
        ASKING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self(()))
    }

    pub(crate) fn run(
        self,
        shell: &dyn Shell,
        program: &Path,
        arguments: Option<&str>,
        items: &[PathBuf],
        launch: impl FnOnce() -> Result<(), ShellError>,
    ) -> Result<(), ShellError> {
        let Some((first, rest)) = items.split_first() else {
            return Err(ShellError::Unsupported);
        };
        let source = label(program)?;
        let target = label(first)?;
        // Show a single, unambiguous command. Do not elide the program, hide
        // arguments below newlines or let directional controls disguise a name.
        let cmd = match arguments {
            Some(args) if !readable(args) => return Err(ShellError::Unsupported),
            Some(args) if !args.is_empty() => format!("{source}\n{args}"),
            _ => source.to_owned(),
        };
        let message = t!(
            "limen.run_once",
            command = cmd,
            target = target,
            count = rest.len() + 1
        );
        // Keep the reservation until handoff completes, including the negative path.
        let result = if shell.confirm_launch(&message) {
            launch()
        } else {
            Ok(())
        };
        drop(self);
        result
    }
}

impl Drop for Request {
    fn drop(&mut self) {
        ASKING.store(false, Ordering::Release);
    }
}

fn readable(text: &str) -> bool {
    text.encode_utf16().count() <= 1024
        && !text.chars().any(|c| {
            c.is_control()
                || matches!(c,
            '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' |
            '\u{2066}'..='\u{2069}' | '\u{feff}')
        })
}

fn label(path: &Path) -> Result<&str, ShellError> {
    path.to_str()
        .filter(|value| !value.trim().is_empty() && readable(value))
        .ok_or(ShellError::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_command_text_cannot_fake_a_second_destination() {
        for hidden in [
            "line\nother",
            "tool\u{202e}exe.cmd",
            "one\0two",
            "\u{2066}name",
        ] {
            assert!(!readable(hidden));
        }
        assert!(readable(r"C:\我的文件\批处理工具.cmd"));
        assert!(!readable(&"w".repeat(1025)));
    }

    #[test]
    fn a_duplicate_request_cannot_queue_a_second_prompt() {
        let held = Request::reserve().unwrap();
        assert!(Request::reserve().is_none());
        drop(held);
        assert!(Request::reserve().is_some());
    }
}
