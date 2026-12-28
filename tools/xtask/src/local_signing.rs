// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Windows-only offline update signing. The protected key stays on the maintainer's PC.

use std::path::PathBuf;

use anyhow::{Context as _, Result, ensure};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
};
use zeroize::Zeroize as _;

/// Open only the LingRan update key, never a file supplied on the command line.
pub(super) fn update_key() -> Result<minisign::SecretKey> {
    let local = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
    let path = PathBuf::from(local).join(r"Arke-LingRan-Release\update-v1.dpapi");
    let mut protected = std::fs::read(path).context("cannot read the protected update key")?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(protected.len())?,
        pbData: protected.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: input borrows protected until the call returns. Windows fills output on success.
    unsafe {
        CryptUnprotectData(
            &raw const input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &raw mut output,
        )
    }
    .context("the current Windows account could not open the protected update key")?;
    ensure!(!output.pbData.is_null(), "empty update key");
    // SAFETY: DPAPI returned an owned allocation of cbData bytes, used only here until LocalFree.
    let bytes = unsafe { std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize) };
    // The protected file contains the binary minisign key, without the text envelope.
    let key = minisign::SecretKey::from_bytes(bytes).ok();
    bytes.zeroize();
    // SAFETY: DPAPI allocated this buffer with LocalAlloc. No references remain.
    let _ = unsafe { LocalFree(Some(HLOCAL(output.pbData.cast()))) };
    key.context("the protected update key is not a minisign key")
}
