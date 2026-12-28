// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::*;
use serde_json::json;

fn fixture() -> tempfile::TempDir {
    let user = tempfile::tempdir().unwrap();
    let old = user.path().join("Arke");
    fs::create_dir(&old).unwrap();
    let config = json!({
        "version": 3,
        "pinned": [r"D:\公开"],
        "search_excluded": [r"D:\工作\临时"],
        "menu_layout": ["copy_path", "properties"],
        "remote_places": [{"url":"sftp://guest@host:22/","key_file":r"D:\Keys\ref"}],
        "desktop_menu": true,
        "open_folders_in_arke": true,
        "win_e_opens_arke": true,
        "autostart": true,
        "keep_running": true,
        "onboarding_offered": true,
        "onboarding_done": true,
        "external_copy": "ignored",
        "commands": [{"program":"ignored.exe"}],
        "insecure_http": ["example.invalid"]
    });
    fs::write(
        old.join("settings.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    for (name, data) in [
        ("session.json", json!({"recent": [r"D:\公开"]})),
        (
            "workspaces.json",
            json!({"version":1,"workspaces":[
                {"name":"日常","tabs":[{"panes":[r"D:\公开"]}]}
            ]}),
        ),
        (
            "folder_views.json",
            json!({"version":1,"folders":[
                {"path":r"D:\公开","view":"details","sort_by":"name"}
            ]}),
        ),
        (
            "search_history.json",
            json!({"version":1,"items":[
                {"path":r"D:\公开","folder":true,"weight":2.5,"last":1777777777}
            ]}),
        ),
        (
            "shelf.json",
            json!({"version":1,"items":[{"path":r"D:\公开","is_dir":true}]}),
        ),
    ] {
        fs::write(old.join(name), serde_json::to_vec(&data).unwrap()).unwrap();
    }
    for name in [
        "known_hosts",
        "index",
        "folder-handler-backup.json",
        "arke.log",
    ] {
        fs::write(old.join(name), b"not transferred").unwrap();
    }
    user
}

#[test]
fn preview_is_read_only_and_commit_is_one_way_and_scoped_to_one_account() {
    let one = fixture();
    let two = fixture();
    assert!(preview(one.path(), true).is_none());
    let p = preview(one.path(), false).unwrap();
    assert!(!p.target.exists());
    let originals: Vec<_> = FILES
        .iter()
        .map(|n| fs::read(p.source.join(n)).unwrap())
        .collect();
    assert_eq!(p.names, FILES);
    p.copy(|_| Ok(())).unwrap();
    assert!(preview(one.path(), false).is_none());
    assert!(preview(two.path(), false).is_some());
    assert!(p.copy(|_| Ok(())).is_err());
    for (n, bytes) in FILES.iter().zip(originals) {
        assert_eq!(fs::read(p.source.join(n)).unwrap(), bytes);
        let data: Value = serde_json::from_slice(&fs::read(p.target.join(n)).unwrap()).unwrap();
        if *n == FILES[0] {
            assert_eq!(data[PREVIOUS]["desktop_menu"], true);
            assert_eq!(data[PREVIOUS]["keep_running"], true);
            assert_eq!(data["onboarding_done"], false);
            assert_eq!(data["onboarding_offered"], false);
            assert_eq!(data["keep_running"], false);
            assert_eq!(data[PREVIOUS]["autostart"], true);
            assert_eq!(data["open_folders_in_arke"], false);
            assert_eq!(data["win_e_opens_arke"], false);
            assert_eq!(data["desktop_menu"], false);
            for key in ["remote_places", "pinned", "menu_layout", "search_excluded"] {
                assert_eq!(
                    data[key],
                    serde_json::from_slice::<Value>(&bytes).unwrap()[key]
                );
            }
            assert!(data.get("commands").is_none());
            assert!(data.get("external_copy").is_none());
            assert!(data.get("insecure_http").is_none());
        } else {
            assert_eq!(data, serde_json::from_slice::<Value>(&bytes).unwrap());
        }
    }
    assert_eq!(fs::read_dir(&p.target).unwrap().count(), FILES.len());
}

#[test]
fn every_interruption_leaves_the_original_and_allows_retry() {
    for stop in FILES {
        let root = fixture();
        let p = preview(root.path(), false).unwrap();
        let before = fs::read(p.source.join(stop)).unwrap();
        let err = p
            .copy(|name| {
                if name == *stop {
                    Err(io::ErrorKind::StorageFull.into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::StorageFull);
        assert!(!p.target.exists());
        assert_eq!(fs::read(p.source.join(stop)).unwrap(), before);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
        p.copy(|_| Ok(())).unwrap();
        assert!(p.target.join(stop).is_file());
    }
}

#[test]
fn malformed_or_secret_bearing_input_never_creates_a_partial_profile() {
    for (name, text) in [
        ("session.json", "{"),
        ("session.json", r#"{"session_windows":"broken"}"#),
        ("folder_views.json", r#"{"folders":[{"view":"details"}]}"#),
        (
            "workspaces.json",
            r#"{"workspaces":[{"name":"old","tabs":42}]}"#,
        ),
        ("workspaces.json", r#"{"workspaces":[],"unsaved":"broken"}"#),
        ("search_history.json", r#"{"items":[{"weight":"bad"}]}"#),
        ("shelf.json", r#"{"items":[{"path":"X"},{}]}"#),
        ("shelf.json", r#"{"version":99,"items":[]}"#),
        ("settings.json", r#"{"version":999}"#),
        ("settings.json", r#"{"tray_icon":[]}"#),
        ("session.json", r#"{"url":"ftp://guest:example@invalid/"}"#),
        ("workspaces.json", r#"{"nested":[{"password":"example"}]}"#),
    ] {
        let root = fixture();
        let p = preview(root.path(), false).unwrap();
        fs::write(p.source.join(name), text).unwrap();
        assert!(p.copy(|_| Ok(())).is_err());
        assert_eq!(fs::read_to_string(p.source.join(name)).unwrap(), text);
        assert!(!p.target.exists());
    }
}

#[test]
fn concurrent_source_or_target_changes_abort_instead_of_overwriting() {
    let root = fixture();
    let p = preview(root.path(), false).unwrap();
    let source = p.source.join("session.json");
    assert!(
        p.copy(|name| {
            if name == "session.json" {
                fs::write(&source, b"{}")?;
            }
            Ok(())
        })
        .is_err()
    );
    assert!(!p.target.exists());
    let target = p.target.join("settings.json");
    assert!(
        p.copy(|name| {
            if name == "settings.json" {
                fs::create_dir(&p.target)?;
                fs::write(&target, b"existing")?;
            }
            Ok(())
        })
        .is_err()
    );
    assert_eq!(fs::read(target).unwrap(), b"existing");
}
