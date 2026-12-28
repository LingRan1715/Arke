// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Embed the recovery tool's own file identity and the shared Limen icon.

#![expect(
    clippy::panic,
    reason = "Resource failures must stop the Windows build"
)]

#[path = "../app/windows_resource.rs"]
mod windows_resource;

fn main() {
    windows_resource::compile(
        "limen-recovery",
        "Limen Recovery",
        env!("CARGO_PKG_VERSION"),
    );
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // The main program gets its manifest from GPUI. The rescue tool must
        // declare its own execution level even when used as the legacy entry.
        println!("cargo:rerun-if-changed=recovery.rc");
        println!("cargo:rerun-if-changed=recovery.manifest");
        embed_resource::compile("recovery.rc", embed_resource::NONE)
            .manifest_required()
            .unwrap_or_else(|err| panic!("cannot embed recovery.manifest: {err}"));
    }
}
