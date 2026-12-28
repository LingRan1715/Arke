// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The shell can leave an empty file on a failed cross-volume move. Refuse known
//! shortfalls before queuing the item. Never clean up a destination by name.

use std::collections::HashMap;
use std::os::windows::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use arke_core::failure::FailReason;
use windows::Win32::Foundation::ERROR_DISK_FULL;
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_ATTRIBUTE_SPARSE_FILE, GetDiskFreeSpaceExW, GetVolumeNameForVolumeMountPointW,
};
use windows::core::HSTRING;

use crate::types::{ItemFailure, Landing, Placed};
use crate::windows::fast_copy;

// Use the volume name, not a drive letter: a volume can have multiple mounts.
type Volume = [u16; 64];

#[derive(Default)]
pub(super) struct Capacity {
    folders: HashMap<PathBuf, Option<Volume>>,
    remaining: HashMap<Volume, Option<u64>>,
}

fn volume(folder: &Path) -> Option<Volume> {
    if !fast_copy::local_letter(folder) {
        return None;
    }
    let real = fast_copy::real_path(folder)?;
    if real.metadata().ok()?.file_attributes() & FILE_ATTRIBUTE_COMPRESSED.0 != 0 {
        return None;
    }
    let root = HSTRING::from(fast_copy::volume_root(&real)?.as_os_str());
    let mut name = [0; 64];
    // SAFETY: root is NUL-terminated and the buffer is valid for the call.
    unsafe { GetVolumeNameForVolumeMountPointW(&root, &mut name) }.ok()?;
    Some(name)
}

fn available(folder: &Path) -> Option<u64> {
    let path = HSTRING::from(arke_core::path::verbatim(folder).as_os_str());
    let mut free = 0;
    // SAFETY: path is NUL-terminated and the out pointer is valid for the call.
    unsafe { GetDiskFreeSpaceExW(&path, Some(&raw mut free), None, None) }.ok()?;
    Some(free)
}

impl Capacity {
    fn disk(&mut self, folder: &Path) -> Option<Volume> {
        if let Some(cached) = self.folders.get(folder) {
            return *cached;
        }
        let disk = volume(folder);
        self.folders.insert(folder.to_owned(), disk);
        disk
    }

    /// No recursive scans. Renames need no space for a second copy. Replacements,
    /// sparse files, placeholders and unknown volumes stay with the shell.
    pub(super) fn refused(&mut self, item: &Placed, copy: bool) -> Option<ItemFailure> {
        if !matches!(item.landing, Landing::Free | Landing::Renamed(_)) {
            return None;
        }
        let dest = self.disk(&item.folder)?;
        let from = self.disk(item.source.parent()?)?;
        if !copy && dest == from {
            return None;
        }
        let free = self
            .remaining
            .entry(dest)
            .or_insert_with(|| available(&item.folder))
            .as_mut()?;
        let meta = std::fs::symlink_metadata(arke_core::path::verbatim(&item.source)).ok()?;
        let special = FILE_ATTRIBUTE_SPARSE_FILE
            | FILE_ATTRIBUTE_COMPRESSED
            | FILE_ATTRIBUTE_REPARSE_POINT
            | FILE_ATTRIBUTE_OFFLINE;
        if !meta.is_file() || meta.file_attributes() & special.0 != 0 {
            return None;
        }
        if let Some(left) = free.checked_sub(meta.len()) {
            *free = left;
            return None;
        }
        // A late conflict must still be handled by the normal identity guard.
        if !fast_copy::absent(&arke_core::path::verbatim(&item.target()?)) {
            return None;
        }
        Some(
            ItemFailure::new(item.source.clone(), FailReason::DiskFull, String::new())
                .with_code(ERROR_DISK_FULL.to_hresult().0.cast_unsigned()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_volume_moves_and_existing_targets_keep_their_normal_guards() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("target");
        std::fs::create_dir(&dest).unwrap();
        let source = temp.path().join("item");
        std::fs::write(&source, b"source").unwrap();
        let item = Placed {
            source,
            folder: dest,
            landing: Landing::Free,
        };
        let mut capacity = Capacity::default();
        let disk = capacity.disk(&item.folder).unwrap();
        assert!(available(&item.folder).is_some());
        capacity.remaining.insert(disk, Some(0));
        assert!(capacity.refused(&item, false).is_none());
        assert_eq!(
            capacity.refused(&item, true).unwrap().reason,
            FailReason::DiskFull
        );
        assert!(!item.target().unwrap().exists());
        std::fs::write(item.target().unwrap(), b"keep").unwrap();
        assert!(capacity.refused(&item, true).is_none());
        assert_eq!(std::fs::read(item.target().unwrap()).unwrap(), b"keep");
        assert_eq!(std::fs::read(&item.source).unwrap(), b"source");
    }

    #[test]
    fn cross_volume_move_reserves_only_what_fits_and_skips_unknown_capacity() {
        let temp = tempfile::tempdir().unwrap();
        let dest = temp.path().join("target");
        std::fs::create_dir(&dest).unwrap();
        let mut capacity = Capacity::default();
        capacity
            .folders
            .insert(temp.path().to_owned(), Some([1; 64]));
        capacity.folders.insert(dest.clone(), Some([2; 64]));
        capacity.remaining.insert([2; 64], Some(6));
        for (name, content, refused) in
            [("a", "1234", false), ("b", "123", true), ("c", "12", false)]
        {
            let source = temp.path().join(name);
            std::fs::write(&source, content).unwrap();
            let item = Placed {
                source,
                folder: dest.clone(),
                landing: Landing::Free,
            };
            assert_eq!(capacity.refused(&item, false).is_some(), refused);
            assert!(!item.target().unwrap().exists());
            assert_eq!(std::fs::read_to_string(&item.source).unwrap(), content);
        }
        assert_eq!(capacity.remaining[&[2; 64]], Some(0));
        capacity.remaining.insert([2; 64], None);
        let item = Placed {
            source: temp.path().join("a"),
            folder: dest,
            landing: Landing::Free,
        };
        assert!(capacity.refused(&item, true).is_none());
    }
}
