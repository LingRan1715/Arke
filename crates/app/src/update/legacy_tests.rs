// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Intentionally uses only the 1.1.6 interface. The compatibility check also
//! builds this module inside an isolated copy of the 1.1.6 source tree.

use super::{Channel, Version, check_download_with, pick_for, pick_from_feed_for, signature_path};
use crate::update_sig::{tests::TestKey, verify_with};

#[test]
fn a_legacy_client_can_find_both_kinds_and_skip_versions() {
    let repo = "LingRan1715/Limen";
    for (installed, target) in [("1.1.6", "1.2.0"), ("1.1.1", "1.3.0")] {
        let current = Version::parse(installed).unwrap();
        let tag = format!("https://github.com/{repo}/releases/tag/v{target}");
        let root = format!("https://github.com/{repo}/releases/download/v{target}");
        let feed = format!(r#"<feed><entry><link href="{tag}"/></entry></feed>"#);
        let mut assets = Vec::new();
        for product in ["limen", "arke"] {
            for suffix in ["-setup.exe", ".exe"] {
                for end in [".minisig", ".sha256", ""] {
                    let name = format!("{product}-{target}{suffix}{end}");
                    assets.push(serde_json::json!({
                        "name": name,
                        "browser_download_url": format!("{root}/{name}"),
                    }));
                }
            }
        }
        let json = serde_json::json!([
            {"tag_name": "v9.0.0", "prerelease": true, "assets": assets},
            {"tag_name": format!("v{target}"), "prerelease": false, "assets": assets},
        ])
        .to_string();
        for suffix in ["-setup.exe", ".exe"] {
            let expected = format!("arke-{target}{suffix}");
            for release in [
                pick_for(&json, Channel::Stable, &current, suffix),
                pick_from_feed_for(&feed, repo, Channel::Stable, &current, suffix),
            ] {
                let release = release.unwrap();
                assert_eq!(release.exe_name, expected);
                assert_eq!(release.version, target);
                assert_eq!(release.exe_url, format!("{root}/{expected}"));
                assert_eq!(release.sig_url, format!("{root}/{expected}.minisig"));
            }
        }
    }
}

#[test]
fn an_alias_requires_its_own_signature_even_with_identical_bytes() {
    // Generated in memory, never a release key. Only inert bytes are signed.
    let key = TestKey::new();
    let public = key.public();
    let verify = |bytes: &[u8], signature: &str, name: &str, version: &str| {
        verify_with(&[&public], bytes, signature, name, version)
    };
    let temp = tempfile::tempdir().unwrap();
    let payload = b"local compatibility test, not an executable";
    for version in ["1.2.0", "1.3.0"] {
        for suffix in ["-setup.exe", ".exe"] {
            let alias = format!("arke-{version}{suffix}");
            let original = format!("limen-{version}{suffix}");
            let file = temp.path().join(&alias);
            let sig = signature_path(&file);
            for invalid in [
                key.sign(payload, &original, version),
                key.sign(payload, &alias, "1.1.6"),
                key.sign(b"other contents", &alias, version),
                "not a signature".into(),
            ] {
                std::fs::write(&file, payload).unwrap();
                std::fs::write(&sig, invalid).unwrap();
                assert!(check_download_with(&file, suffix, &verify).is_err());
                assert!(!file.exists() && !sig.exists());
            }
            std::fs::write(&file, payload).unwrap();
            std::fs::write(&sig, key.sign(payload, &alias, version)).unwrap();
            let checked = check_download_with(&file, suffix, &verify).unwrap();
            assert_eq!(std::fs::read(&file).unwrap(), payload);
            drop(checked);
        }
    }
}
