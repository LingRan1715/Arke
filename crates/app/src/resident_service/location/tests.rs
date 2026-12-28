// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use super::*;

#[test]
fn a_selection_rejects_foreign_folders_and_never_matches_by_filename_alone() {
    let root = Path::new(r"C:\one");
    let target = root.join("a.txt");
    assert_eq!(
        direct_names(root, &[target.clone(), target.clone()]).unwrap(),
        [Arc::from("a.txt")]
    );
    assert!(direct_names(root, &[target, PathBuf::from(r"D:\one\a.txt")]).is_none());
    assert!(direct_names(root, &[root.join(r"sub\a.txt")]).is_none());
    assert!(direct_names(root, &[root.join("a.txt:stream")]).is_none());
    assert!(direct_names(root, &[]).is_none());
    assert!(direct_names(Path::new("relative"), &[PathBuf::from("relative/a")]).is_none());
}

#[test]
fn only_visible_unambiguous_names_can_complete() {
    let rows: Vec<Arc<str>> = ["A.txt", "a.txt", "目录", "Readme"]
        .into_iter()
        .map(Arc::from)
        .collect();
    let select = |items: &[&str]| {
        let names: Vec<_> = items.iter().map(|s| Arc::<str>::from(*s)).collect();
        visible_names(&names, rows.iter())
    };
    assert_eq!(
        select(&["A.txt", "a.txt", "目录", "README"]),
        Some(rows.clone())
    );
    assert!(select(&["a.TXT"]).is_none());
    assert!(select(&["目录", "a.TXT"]).is_none());
    assert_eq!(select(&["a.txt"]), Some(vec![Arc::clone(&rows[1])]));
    assert_eq!(select(&["README"]), Some(vec![Arc::clone(&rows[3])]));
    assert_eq!(
        select(&["Readme", "README"]),
        Some(vec![Arc::clone(&rows[3])])
    );
    assert!(select(&["目录", "missing"]).is_none());
}

#[test]
fn a_large_download_folder_stops_scanning_at_an_exact_match() {
    let old = Arc::<str>::from("无关.zip");
    let target = Arc::<str>::from("下载.ZIP");
    let visible = std::iter::repeat_n(&old, 100_000)
        .chain(std::iter::once(&target))
        .chain(std::iter::once_with(|| {
            panic!("unneeded tail of the folder")
        }));
    assert_eq!(
        visible_names(std::slice::from_ref(&target), visible),
        Some(vec![Arc::clone(&target)])
    );
}

#[test]
fn superseded_disconnected_and_excess_requests_have_no_effect() {
    let mut queue = Pending::default();
    let (tx, rx) = flume::unbounded();
    let first = queue.accept("a", &tx).unwrap();
    let last = queue.accept("a", &tx).unwrap();
    assert!(!queue.current("a", first));
    queue.finish("a", first);
    assert!(queue.current("a", last));
    for i in 1..LIMIT {
        assert!(queue.accept(&i.to_string(), &tx).is_some());
    }
    assert!(queue.accept("overflow", &tx).is_none());
    assert!(matches!(rx.try_iter().last(), Some(Reply::Status(false))));
    drop(rx);
    assert!(queue.accept("a", &tx).is_none());
    assert!(queue.current("a", last));
    queue.finish("a", last);
    assert!(!queue.current("a", last));
}
