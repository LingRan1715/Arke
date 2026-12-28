// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Physical screen coordinates stay signed across monitors. Never call Explorer from the hook.
mod preview;

use super::{Click, Request, Selection, desktop_list, desktop_path, selection, view};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{E_ABORT, E_FAIL, HWND, POINT},
        System::{
            Com::CoTaskMemFree,
            Variant::{VARIANT, VariantToInt32},
        },
        UI::{
            Accessibility::{AccessibleObjectFromWindow, IAccessible},
            Shell::{
                IFolderView2, IShellItem, SIGDN_FILESYSPATH, SVGIO_ALLVIEW, SVSI_DESELECTOTHERS,
                SVSI_FOCUSED, SVSI_SELECT, SVSI_SELECTIONMARK,
            },
            WindowsAndMessaging::{
                GetParent, GetSystemMetrics, OBJID_CLIENT, SM_CXDRAG, SM_CYDRAG,
            },
        },
    },
    core::{Interface, Result},
};

type Position = (i32, i32);

pub(super) struct Press {
    pub(super) click: Click,
    threshold: (u32, u32),
    preview: Option<preview::Preview>,
}

impl Press {
    pub(super) fn new(click: Click) -> Self {
        // SAFETY: system metrics require no caller-owned buffers or handles.
        let x = unsafe { GetSystemMetrics(SM_CXDRAG) };
        // SAFETY: same read-only query for the vertical threshold.
        let y = unsafe { GetSystemMetrics(SM_CYDRAG) };
        Self {
            click,
            threshold: (x.max(8) as u32, y.max(8) as u32),
            preview: None,
        }
    }

    fn past_threshold(&self, at: Position) -> bool {
        self.click.at.0.abs_diff(at.0) >= self.threshold.0
            || self.click.at.1.abs_diff(at.1) >= self.threshold.1
    }

    pub(super) fn moved(&mut self, at: Position) {
        if self.preview.is_none() && self.past_threshold(at) {
            self.preview = Some(preview::Preview::start(self.click));
        }
    }

    pub(super) fn should_handoff(&self, outside: impl FnOnce() -> bool) -> bool {
        self.preview
            .as_ref()
            .is_some_and(|preview| preview.icon() && !preview.cancelled() && outside())
    }

    pub(super) fn cancelled(&self) -> bool {
        self.preview
            .as_ref()
            .is_some_and(preview::Preview::cancelled)
    }

    pub(super) fn release(self, at: Position) -> Click {
        Click {
            at,
            drag_from: self.past_threshold(at).then_some(self.click.at),
            when: Instant::now(),
            ..self.click
        }
    }
}

fn accessible(list: HWND) -> Result<IAccessible> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: the desktop list was checked, and raw receives a new reference to the requested IID.
    unsafe {
        AccessibleObjectFromWindow(list, OBJID_CLIENT.0 as u32, &IAccessible::IID, &raw mut raw)
    }?;
    // SAFETY: take ownership once, on the same STA.
    Ok(unsafe { IAccessible::from_raw(raw) })
}

fn hit(acc: &IAccessible, at: Position) -> Result<i32> {
    // SAFETY: valid accessible client; the returned variant lives through the conversion.
    let value = unsafe { acc.accHitTest(at.0, at.1) }?;
    // SAFETY: the variant is initialized by accHitTest.
    let id = unsafe { VariantToInt32(&raw const value) }?;
    if id < 0 {
        return Err(E_FAIL.into());
    }
    Ok(id)
}

fn validate(click: Click) -> Result<()> {
    if click.expired()
        || desktop_list(POINT {
            x: click.at.0,
            y: click.at.1,
        }) != Some(click.list)
    {
        return Err(E_ABORT.into());
    }
    Ok(())
}

fn overlaps(from: Position, to: Position, origin: Position, size: Position) -> bool {
    let (x, y) = origin;
    size.0 > 0
        && size.1 > 0
        && from.0.min(to.0) < x.saturating_add(size.0)
        && from.0.max(to.0) > x
        && from.1.min(to.1) < y.saturating_add(size.1)
        && from.1.max(to.1) > y
}

fn icon_count(acc: &IAccessible, folder: &IFolderView2) -> Result<i32> {
    // The accessible client can also count a trailing non-item (no accLocation).
    // SAFETY: count only items in the live shell view.
    let count = unsafe { folder.ItemCount(SVGIO_ALLVIEW) }?;
    // SAFETY: both interfaces belong to the same desktop view on this STA.
    let children = unsafe { acc.accChildCount() }?;
    if count < 0 || count > children {
        return Err(E_ABORT.into());
    }
    Ok(count)
}

fn icon_bounds(acc: &IAccessible, index: i32) -> Result<(Position, Position)> {
    let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
    // SAFETY: outputs are live, and the one-based child id is within the reported range.
    unsafe {
        acc.accLocation(
            &raw mut x,
            &raw mut y,
            &raw mut w,
            &raw mut h,
            &VARIANT::from(index + 1),
        )
    }?;
    Ok(((x, y), (w, h)))
}

#[cfg(test)]
pub(super) fn verify_desktop_items(list: HWND, folder: &IFolderView2) -> Result<()> {
    let acc = accessible(list)?;
    let count = icon_count(&acc, folder)?;
    for i in 0..count {
        icon_bounds(&acc, i)?;
    }
    Ok(())
}

// Finish collecting the rectangle before modifying the selection.
fn marquee(
    acc: &IAccessible,
    folder: &IFolderView2,
    from: Position,
    click: Click,
) -> Result<Vec<i32>> {
    let count = icon_count(acc, folder)?;
    let mut indices = Vec::new();
    for i in 0..count {
        if i % 32 == 0 {
            validate(click)?;
        }
        let (origin, size) = icon_bounds(acc, i)?;
        if overlaps(from, click.at, origin, size) {
            indices.push(i);
        }
    }
    // SAFETY: refuse a changed view rather than acting on stale indices.
    if count != unsafe { folder.ItemCount(SVGIO_ALLVIEW) }? {
        return Err(E_ABORT.into());
    }
    Ok(indices)
}

fn select_indices(folder: &IFolderView2, indices: &[i32]) -> Result<()> {
    apply_selection(indices, |index, flags| {
        // SAFETY: indices were verified against this view. -1 with DESELECTOTHERS clears it.
        unsafe { folder.SelectItem(index, flags) }
    })
}

fn apply_selection(indices: &[i32], mut select: impl FnMut(i32, u32) -> Result<()>) -> Result<()> {
    if indices.is_empty() {
        return select(-1, SVSI_DESELECTOTHERS.0 as u32);
    }
    // Explorer applies DESELECTOTHERS to every item of a batch, leaving only the
    // last icon selected. Clear the old selection once, then extend it.
    for (i, &index) in indices.iter().enumerate() {
        let mut flags = SVSI_SELECT.0;
        if i == 0 {
            flags |= SVSI_DESELECTOTHERS.0 | SVSI_SELECTIONMARK.0 | SVSI_FOCUSED.0;
        }
        select(index, flags as u32)?;
    }
    Ok(())
}

fn select_icon(folder: &IFolderView2, idx: i32) -> Result<()> {
    // SAFETY: idx came from this list's accessible child.
    let pidl = unsafe { folder.Item(idx) }?;
    // SAFETY: the PIDL belongs to this folder and stays alive through the call.
    let state = unsafe { folder.GetSelectionState(pidl) };
    // SAFETY: release the allocation even when the query failed.
    unsafe { CoTaskMemFree(Some(pidl.cast())) };
    if state? & SVSI_SELECT.0 as u32 == 0 {
        let flags = SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_SELECTIONMARK.0 | SVSI_FOCUSED.0;
        // SAFETY: replace a different selection, preserving the multi-selection when already selected.
        unsafe { folder.SelectItem(idx, flags as u32) }?;
    }
    Ok(())
}

fn destination(folder: &IFolderView2, child: i32) -> Option<PathBuf> {
    if child == 0 {
        return desktop_path();
    }
    // SAFETY: use the folder view associated with the hit-tested desktop list.
    let item: IShellItem = unsafe { folder.GetItem(child - 1) }.ok()?;
    // SAFETY: ask for a filesystem path only, never a virtual item's display name.
    let name = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.ok()?;
    // SAFETY: the shell returned a NUL-terminated string owned until freed below.
    let path = unsafe { name.to_string() }.map(PathBuf::from);
    // SAFETY: GetDisplayName uses the task allocator.
    unsafe { CoTaskMemFree(Some(name.0.cast())) };
    path.ok().filter(|p| p.is_dir())
}

fn request(sel: Selection, drop: bool, dest: Option<PathBuf>) -> Option<Request> {
    if !drop {
        return Some(Request::Menu(sel));
    }
    if sel.targets.is_empty() || sel.virtual_items {
        return None;
    }
    Some(Request::Drop {
        sources: sel.targets.into_iter().map(|(p, _)| p).collect(),
        dest: dest?,
    })
}

pub(crate) fn select_at(click: Click, current: impl Fn() -> bool) -> Result<Option<Request>> {
    resolve(click, &current, || {
        validate(click)?;
        read_selection(click, &current)
    })
}

fn resolve<T>(
    click: Click,
    current: impl Fn() -> bool,
    mut read: impl FnMut() -> Result<T>,
) -> Result<T> {
    // Retry only ordinary clicks, on the selection worker. Never replay a drag.
    let mut retries = if click.drag_from.is_none() { 2 } else { 0 };
    loop {
        if !current() || click.expired() {
            return Err(E_ABORT.into());
        }
        match read() {
            Err(_) if retries > 0 => {
                retries -= 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
}

fn read_selection(click: Click, current: &impl Fn() -> bool) -> Result<Option<Request>> {
    let list = HWND(click.list as *mut _);
    let shell = view()?;
    // SAFETY: check that the current shell view is still the parent of the original list.
    if unsafe { shell.GetWindow() }? != unsafe { GetParent(list) }? {
        return Err(E_FAIL.into());
    }
    let acc = accessible(list)?;
    let folder: IFolderView2 = shell.cast()?;
    let from = click.drag_from.unwrap_or(click.at);
    let child = hit(&acc, from)?;
    validate(click)?;
    if child == 0 {
        let indices = if click.drag_from.is_some() {
            marquee(&acc, &folder, from, click)?
        } else {
            Vec::new()
        };
        validate(click)?;
        if !current() {
            return Err(E_ABORT.into());
        }
        select_indices(&folder, &indices)?;
        let sel = selection()?;
        if (sel.targets.is_empty() && !sel.virtual_items) != indices.is_empty()
            || (!sel.virtual_items && sel.targets.len() != indices.len())
        {
            return Err(E_FAIL.into());
        }
        return Ok(Some(Request::Menu(sel)));
    }

    let end = if click.drag_from.is_some() {
        hit(&acc, click.at)?
    } else {
        child
    };
    let drop = end != child;
    let dest = if drop {
        destination(&folder, end)
    } else {
        None
    };
    if drop && dest.is_none() {
        return Ok(None);
    }
    validate(click)?;
    if !current() {
        return Err(E_ABORT.into());
    }
    select_icon(&folder, child - 1)?;
    let sel = selection()?;
    if sel.targets.is_empty() && !sel.virtual_items {
        return Err(E_FAIL.into());
    }
    Ok(request(sel, drop, dest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_menu_retries_only_a_current_plain_click() {
        let mut click = Click {
            at: (10, 20),
            drag_from: None,
            list: 1,
            when: Instant::now(),
        };
        let mut reads = 0;
        let result = resolve(
            click,
            || true,
            || {
                reads += 1;
                if reads == 1 {
                    Err(E_FAIL.into())
                } else {
                    Ok(42)
                }
            },
        );
        assert_eq!(result, Ok(42));
        assert_eq!(reads, 2);
        let mut failures = 0;
        let mut fail = || -> Result<()> {
            failures += 1;
            Err(E_FAIL.into())
        };
        assert!(resolve(click, || true, &mut fail).is_err());
        assert!(resolve(click, || false, &mut fail).is_err());
        click.drag_from = Some((0, 0));
        assert!(resolve(click, || true, &mut fail).is_err());
        click.drag_from = None;
        click.when -= Duration::from_secs(2);
        assert!(resolve(click, || true, &mut fail).is_err());
        assert_eq!(failures, 4);
    }

    #[test]
    fn desktop_menu_jitter_and_two_monitor_gestures() {
        let press = || Press {
            click: Click {
                at: (-15, 20),
                drag_from: None,
                list: 0,
                when: Instant::now(),
            },
            threshold: (8, 10),
            preview: None,
        };
        assert!(press().release((-8, 11)).drag_from.is_none());
        assert_eq!(press().release((-7, 20)).drag_from, Some((-15, 20)));
        assert_eq!(press().release((-15, 30)).drag_from, Some((-15, 20)));
        assert!(press().past_threshold((i32::MAX, i32::MIN)));
        assert!(overlaps((-30, 15), (20, 42), (-12, 16), (20, 32)));
        assert!(overlaps((20, 42), (-30, 15), (-12, 16), (20, 32)));
        assert!(!overlaps((-30, 15), (20, 42), (20, 20), (5, 5)));
        assert!(!overlaps((-30, 15), (20, 42), (-10, 43), (5, 5)));
    }

    #[test]
    fn desktop_menu_marquee_replaces_the_selection_only_once() {
        for expected in [&[6, 10][..], &[0], &[]] {
            let mut selected = vec![27];
            apply_selection(expected, |index, flags| {
                if flags & SVSI_DESELECTOTHERS.0 as u32 != 0 {
                    selected.clear();
                }
                if flags & SVSI_SELECT.0 as u32 != 0 {
                    selected.push(index);
                }
                Ok(())
            })
            .unwrap();
            assert_eq!(selected, expected);
        }
    }

    #[test]
    fn desktop_menu_never_guesses_a_drop_destination() {
        let sel = |virtual_items| Selection {
            targets: vec![("item".into(), false)],
            size: 0,
            virtual_items,
        };
        assert!(matches!(
            request(sel(false), false, None),
            Some(Request::Menu(_))
        ));
        assert!(request(sel(false), true, None).is_none());
        assert!(request(sel(true), true, Some("folder".into())).is_none());
        assert!(
            matches!(request(sel(false), true, Some("folder".into())), Some(Request::Drop {sources,dest})
            if sources == [PathBuf::from("item")] && dest == std::path::Path::new("folder"))
        );
    }
}
