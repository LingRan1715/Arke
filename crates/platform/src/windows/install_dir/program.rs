// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The installer records digests while both files are in a protected directory. These
//! detect damaged files. Authenticity of downloads remains the signed updater's job.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Primary launch name in a protected Limen installation.
pub const CURRENT: &str = "limen.exe";
/// Permanent copy retained for recovery and failed upgrades.
pub const SAVED: &str = "limen.exe.kept";

/// Read the complete file without buffering an executable in memory.
pub fn fingerprint(path: &Path) -> io::Result<String> {
    Ok(arke_core::format::hex(&arke_core::hash::sha256_reader(
        File::open(path)?,
    )?))
}

/// The small integrity record created next to this program by Setup.
pub fn expected(dir: &Path, name: &str) -> io::Result<String> {
    let path = dir.join(format!("{name}.sha256"));
    if !regular(&path) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut value = String::new();
    File::open(path)?.take(129).read_to_string(&mut value)?;
    if value.len() > 128 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let value = value.trim_start_matches('\u{feff}').trim();
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(value.to_ascii_lowercase())
}

/// Whether a regular program matches its protected integrity record.
#[must_use]
pub fn verified(dir: &Path, name: &str) -> bool {
    regular(&dir.join(name))
        && expected(dir, name)
            .is_ok_and(|s| fingerprint(&dir.join(name)).is_ok_and(|actual| actual == s))
}

fn regular(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|meta| meta.is_file() && !super::super::profile::link(&meta))
}

/// Recovery copies the verified previous build without consuming it. Both files
/// must still belong to that build before the resident can use the original path.
#[must_use]
pub fn restored(dir: &Path) -> bool {
    let Ok(digest) = expected(dir, CURRENT) else {
        return false;
    };
    expected(dir, SAVED).is_ok_and(|saved| saved == digest)
        && regular(&dir.join(CURRENT))
        && regular(&dir.join(SAVED))
        && fingerprint(&dir.join(CURRENT)).is_ok_and(|actual| actual == digest)
        && fingerprint(&dir.join(SAVED)).is_ok_and(|actual| actual == digest)
}
