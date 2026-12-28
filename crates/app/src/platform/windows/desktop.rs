// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Defer right presses on the shell desktop only. The hook records coordinates;
//! the selection worker resolves them against the Explorer desktop view.
mod gesture;
mod health;
use crate::shell::WindowRef;
use arke_platform::windows::desktop_view as view;
use gesture::Press;
use std::{
    cell::{Cell, OnceCell},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Storage::EnhancedStorage::{
        PKEY_DateModified, PKEY_ItemNameDisplay, PKEY_ItemTypeText, PKEY_Size,
    },
    System::{Com::CoTaskMemFree, LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT},
        Shell::{
            FOLDERID_Desktop, FVM_ICON, IFolderView2, SIGDN_FILESYSPATH, SORT_ASCENDING,
            SORTCOLUMN, SVGIO_SELECTION, SVSI_EDIT, ShellExecuteW,
        },
        WindowsAndMessaging::{
            CWP_SKIPDISABLED, CWP_SKIPINVISIBLE, CallNextHookEx, ChildWindowFromPointEx,
            DispatchMessageW, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetCursorPos,
            GetMessageW, GetParent, GetShellWindow, GetWindow, GetWindowLongW, GetWindowRect,
            GetWindowThreadProcessId, IsWindowVisible, KillTimer, MB_ICONINFORMATION, MB_OK,
            MB_SETFOREGROUND, MSG, MSLLHOOKSTRUCT, MessageBoxW, PM_NOREMOVE, PeekMessageW,
            PostMessageW, PostThreadMessageW, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER,
            SWP_SHOWWINDOW, SetForegroundWindow, SetTimer, SetWindowLongW, SetWindowPos,
            SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_APP, WM_CONTEXTMENU,
            WM_MOUSEMOVE, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WS_EX_APPWINDOW,
            WS_EX_TOOLWINDOW, WindowFromPoint,
        },
    },
};
use windows::core::{Interface, PCWSTR, Result, w};

pub(crate) fn desktop_path() -> Option<PathBuf> {
    super::known_folder(&FOLDERID_Desktop)
}

pub(crate) fn info(msg: &str) {
    let s = arke_core::wide(std::ffi::OsStr::new(msg));
    // SAFETY: the message and title are NUL terminated throughout the call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(s.as_ptr()),
            w!("Limen"),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Click {
    pub at: (i32, i32),
    pub drag_from: Option<(i32, i32)>,
    list: isize,
    pub when: Instant,
}

impl Click {
    pub(crate) fn expired(self) -> bool {
        self.when.elapsed() >= Duration::from_millis(800)
    }
}
// Windows delivers low-level callbacks to the installing thread. Each time the
// setting is turned on it gets a fresh queue, independent of any earlier listener.
struct Pending {
    tx: flume::Sender<Ticket>,
    stale: flume::Receiver<Ticket>,
    latest: Arc<AtomicU64>,
}

#[derive(Clone)]
pub(crate) struct Ticket {
    pub click: Click,
    serial: u64,
    latest: Arc<AtomicU64>,
}

impl Ticket {
    pub(crate) fn current(&self) -> bool {
        self.serial == self.latest.load(Ordering::Acquire) && !self.click.expired()
    }
}

impl Pending {
    fn supersede(&self) {
        self.latest.fetch_add(1, Ordering::Release);
    }

    fn push(&self, click: Click) {
        let click = Ticket {
            click,
            serial: self.latest.load(Ordering::Acquire),
            latest: Arc::clone(&self.latest),
        };
        // Only the hook produces events. Never wait behind an Explorer selection read.
        if let Err(flume::TrySendError::Full(click)) = self.tx.try_send(click) {
            let _ = self.stale.try_recv();
            let _ = self.tx.try_send(click);
        }
    }
}

thread_local! {
    static QUEUE: OnceCell<Pending> = const { OnceCell::new() };
    static DOWN: Cell<Option<Press>> = const { Cell::new(None) };
}

fn desktop_list(p: POINT) -> Option<isize> {
    desktop_hit(p).0
}

// A closing popup can disappear between WindowFromPoint and the class/parent
// checks. Sample the topmost window again, never search behind a live popup.
fn desktop_hit(p: POINT) -> (Option<isize>, bool) {
    // SAFETY: these calls inspect window metadata only. A stale window fails the checks.
    let hit = unsafe { WindowFromPoint(p) };
    let class = super::window_class(hit);
    recheck(
        resolve_hit(hit, &class, p),
        || may_have_changed(hit, &class),
        || {
            // SAFETY: the point is still the original screen position.
            let second = unsafe { WindowFromPoint(p) };
            resolve_hit(second, &super::window_class(second), p)
        },
    )
}

fn may_have_changed(hit: HWND, class: &str) -> bool {
    if hit.0.is_null() || class.is_empty() || window_pid(hit) == std::process::id() {
        return true;
    }
    // SAFETY: visibility query only; never message a foreign window.
    !unsafe { IsWindowVisible(hit) }.as_bool()
        || matches!(
            class,
            "SysListView32" | "SHELLDLL_DefView" | "Progman" | "WorkerW" | "tooltips_class32"
        )
}

fn recheck(
    first: Option<isize>,
    transient: impl FnOnce() -> bool,
    again: impl FnOnce() -> Option<isize>,
) -> (Option<isize>, bool) {
    if first.is_none() && transient() {
        (again(), true)
    } else {
        (first, false)
    }
}

fn child_at(hit: HWND, mut p: POINT) -> Option<HWND> {
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    // SAFETY: only inspect the visible, enabled direct child at this point.
    if !unsafe { ScreenToClient(hit, &raw mut p) }.as_bool() {
        return None;
    }
    // SAFETY: the point is in the parent's client coordinates.
    let child = unsafe { ChildWindowFromPointEx(hit, p, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED) };
    (!child.0.is_null() && child != hit).then_some(child)
}

fn resolve_hit(hit: HWND, class: &str, p: POINT) -> Option<isize> {
    if matches!(class, "Progman" | "WorkerW") {
        let view = child_at(hit, p)?;
        if super::window_class(view) != "SHELLDLL_DefView" {
            return None;
        }
        return checked_list(child_at(view, p)?);
    }
    if class == "SHELLDLL_DefView" {
        return checked_list(child_at(hit, p)?);
    }
    // Explorer's own tooltip can cover an icon. Never look through another app.
    if class == "tooltips_class32" {
        // SAFETY: query the tooltip owner and verify the same Explorer process.
        let list = unsafe { GetWindow(hit, GW_OWNER) }.ok()?;
        let id = checked_list(list)?;
        let mut bounds = windows::Win32::Foundation::RECT::default();
        let owner = window_pid(list);
        // SAFETY: bounds is a writable screen rectangle.
        unsafe { GetWindowRect(list, &raw mut bounds) }.ok()?;
        return (owner != 0
            && owner == window_pid(hit)
            && (bounds.left..bounds.right).contains(&p.x)
            && (bounds.top..bounds.bottom).contains(&p.y))
        .then_some(id);
    }
    if class == "SysListView32" {
        return desktop_parent(hit);
    }
    None
}

fn window_pid(window: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: the output is live and remains zero if the handle is stale.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    pid
}

fn checked_list(list: HWND) -> Option<isize> {
    if super::window_class(list) != "SysListView32" {
        return None;
    }
    desktop_parent(list)
}

fn desktop_parent(list: HWND) -> Option<isize> {
    // SAFETY: a missing parent means this is not the desktop view.
    let view = unsafe { GetParent(list) }.ok()?;
    if super::window_class(view) != "SHELLDLL_DefView" {
        return None;
    }
    // SAFETY: compare both the top-level class and shell process, including WorkerW desktops.
    let root = unsafe { GetAncestor(list, GA_ROOT) };
    if !matches!(super::window_class(root).as_str(), "Progman" | "WorkerW") {
        return None;
    }
    // SAFETY: GetShellWindow returns a borrowed handle.
    let shell = unsafe { GetShellWindow() };
    let pid = window_pid(shell);
    (pid != 0
        && [list, view, root]
            .into_iter()
            .all(|window| window_pid(window) == pid))
    .then_some(list.0 as isize)
}
fn modified() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU].iter().any(|v| {
        // SAFETY: tests only the current state of the three modifiers on right clicks.
        (unsafe { GetAsyncKeyState(i32::from(v.0)) }) < 0
    })
}

fn mouse_button_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_RBUTTON};
    // GetAsyncKeyState checks physical buttons even when the user swapped them.
    [VK_LBUTTON, VK_RBUTTON].iter().any(|key| {
        // SAFETY: only read the current button state, outside the input callback.
        (unsafe { GetAsyncKeyState(i32::from(key.0)) }) < 0
    })
}

fn reconcile_press(interrupted: bool, held: impl FnOnce() -> bool) {
    // We swallowed DOWN. Windows may report both buttons up for the entire
    // gesture. Check for a missed release only after independent signs of a gap.
    if interrupted && let Some(press) = DOWN.take() {
        if held() {
            DOWN.set(Some(press));
        } else {
            health::record(|s| s.cancelled += 1);
            log::info!("desktop menu: dropped press after missed release");
        }
    }
}
/// Both WM_CONTEXTMENU and WM_RBUTTONDOWN pack two signed screen coordinates.
fn packed_point(x: i32, y: i32) -> LPARAM {
    let [x0, x1, ..] = x.to_le_bytes();
    let [y0, y1, ..] = y.to_le_bytes();
    LPARAM(i32::from_le_bytes([x0, x1, y0, y1]) as isize)
}

const ICON_READY: u32 = WM_APP + 1;

fn begin_drag(c: Click) -> bool {
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::System::SystemServices::MK_RBUTTON;
    let hwnd = HWND(c.list as *mut _);
    let mut p = POINT {
        x: c.at.0,
        y: c.at.1,
    };
    // SAFETY: give the original press back to the same desktop control on a right drag.
    if desktop_list(p) == Some(c.list) && unsafe { ScreenToClient(hwnd, &raw mut p) }.as_bool() {
        let pos = packed_point(p.x, p.y);
        // SAFETY: WM_RBUTTONDOWN has two integers, never cross-process pointers.
        return unsafe {
            PostMessageW(
                Some(hwnd),
                WM_RBUTTONDOWN,
                WPARAM(MK_RBUTTON.0 as usize),
                pos,
            )
        }
        .is_ok();
    }
    false
}

fn external_target(list: isize, p: POINT) -> bool {
    // A missing hit or a tooltip over the desktop is not a drop into another window.
    // SAFETY: these queries borrow live window handles and never send input.
    let hit = unsafe { WindowFromPoint(p) };
    if hit.0.is_null() || hit.0 as isize == list {
        return false;
    }
    // SAFETY: the root is borrowed, a destroyed window returns null.
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    if root.0.is_null() {
        return false;
    }
    let class = super::window_class(root);
    !matches!(
        class.as_str(),
        "" | "Progman" | "WorkerW" | "tooltips_class32"
    )
}

fn handoff_icon(press: &Press, p: POINT) -> bool {
    let transferred =
        press.should_handoff(|| external_target(press.click.list, p)) && begin_drag(press.click);
    if transferred {
        health::record(|s| s.handed_off += 1);
    }
    transferred
}

fn capture(modifier: bool, hit: impl FnOnce() -> (Option<isize>, bool)) -> Option<isize> {
    if modifier {
        health::record(|s| s.modified += 1);
        return None;
    }
    let (list, retried) = hit();
    health::record(|s| match (list, retried) {
        (Some(_), _) => {
            s.captured += 1;
            s.rechecked += u32::from(retried);
        }
        (None, true) => s.missed += 1,
        (None, false) => s.other += 1,
    });
    list
}

fn handle(msg: u32, p: POINT) -> bool {
    let at = (p.x, p.y);
    if msg == WM_MOUSEMOVE {
        if let Some(mut press) = DOWN.take() {
            press.moved(at);
            if !handoff_icon(&press, p) {
                DOWN.set(Some(press));
            }
        }
        return false;
    }
    if msg == WM_RBUTTONDOWN {
        DOWN.set(None);
        // Invalidate even on a pass-through (e.g. Shift). Waiting until button
        // up leaves an earlier selection free to open a menu over this press.
        if QUEUE.with(|q| q.get().map(Pending::supersede).is_some())
            && let Some(list) = capture(modified(), || desktop_hit(p))
        {
            DOWN.set(Some(Press::new(Click {
                at,
                drag_from: None,
                list,
                when: Instant::now(),
            })));
            return true;
        }
        return false;
    }
    if msg != WM_RBUTTONUP {
        return false;
    }
    let Some(down) = DOWN.take() else {
        return false;
    };
    if down.cancelled() {
        health::record(|s| s.cancelled += 1);
        return true;
    }
    if desktop_list(p) != Some(down.click.list) {
        health::record(|s| s.outside += 1);
        return true;
    }
    let click = down.release(at);
    QUEUE.with(|q| {
        if let Some(queue) = q.get() {
            queue.push(click);
            health::record(|s| s.queued += 1);
        }
    });
    true
}
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0 && matches!(w.0 as u32, WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MOUSEMOVE) {
        // SAFETY: WH_MOUSE_LL with HC_ACTION supplies a valid MSLLHOOKSTRUCT for this call.
        let event = unsafe { *(l.0 as *const MSLLHOOKSTRUCT) };
        let start = health::now();
        let result = if handle(w.0 as u32, event.pt) {
            LRESULT(1)
        } else {
            // SAFETY: pass the original event on without modifying it.
            unsafe { CallNextHookEx(None, code, w, l) }
        };
        health::timing(event.time, start);
        return result;
    }
    // SAFETY: forward every unhandled event unchanged.
    unsafe { CallNextHookEx(None, code, w, l) }
}
/// Held by the resident task only while the desktop menu is enabled.
pub(crate) struct Hook(u32, Arc<AtomicU64>);

impl Drop for Hook {
    fn drop(&mut self) {
        self.1.fetch_add(1, Ordering::Release);
        // SAFETY: the thread made its message queue before handing us its id.
        let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

pub(crate) fn install() -> Option<(Hook, flume::Receiver<Ticket>)> {
    let (sender, clicks) = flume::bounded(1);
    let pending = Pending {
        tx: sender,
        stale: clicks.clone(),
        latest: Arc::default(),
    };
    let latest = Arc::clone(&pending.latest);
    let (tx, rx) = flume::bounded(1);
    std::thread::Builder::new()
        .name("desktop-right-click".into())
        .spawn(move || {
            QUEUE.with(|q| {
                let _ = q.set(pending);
            });
            let mut msg = MSG::default();
            // SAFETY: create this thread's message queue before it can be asked to stop.
            unsafe {
                let _ = PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE);
            }
            // SAFETY: a low-level hook runs on this thread, never in the target application.
            let module = unsafe { GetModuleHandleW(None) }.ok();
            // SAFETY: callback code remains live while this thread pumps messages.
            let attach = || unsafe {
                SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module.map(Into::into), 0)
            };
            let Ok(mut h) = attach() else {
                return;
            };
            // SAFETY: this is the thread that owns the hook.
            let thread = unsafe { GetCurrentThreadId() };
            if tx.send(Hook(thread, latest)).is_ok() {
                // SAFETY: this timer posts only to our own thread's queue.
                let timer = unsafe { SetTimer(None, 0, 2000, None) };
                if timer == 0 {
                    log::warn!("desktop menu: mouse hook maintenance timer unavailable");
                }
                let mut monitor = health::Monitor::new();
                log::info!("desktop menu: mouse hook installed");
                // SAFETY: GetMessageW writes to a stack MSG. No windows are created on this thread.
                while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
                    if msg.message == WM_TIMER && timer != 0 && msg.wParam.0 == timer {
                        let interrupted = monitor.tick(|| {
                            // Keep the live hook if installation fails. DOWN and QUEUE
                            // belong to this thread and survive a refresh mid-gesture.
                            let next = attach()?;
                            // SAFETY: the old hook may already have timed out.
                            let _ = unsafe { UnhookWindowsHookEx(h) };
                            h = next;
                            Ok(())
                        });
                        reconcile_press(interrupted, mouse_button_held);
                        continue;
                    }
                    if msg.message == ICON_READY {
                        if let Some(press) = DOWN.take() {
                            let mut p = POINT::default();
                            // SAFETY: p is a writable screen point on this hook's desktop.
                            if unsafe { GetCursorPos(&raw mut p) }.is_err()
                                || !handoff_icon(&press, p)
                            {
                                DOWN.set(Some(press));
                            }
                        }
                        continue;
                    }
                    // SAFETY: the message came from GetMessageW.
                    unsafe { DispatchMessageW(&raw const msg) };
                }
                if timer != 0 {
                    // SAFETY: same thread and ID as SetTimer above.
                    let _ = unsafe { KillTimer(None, timer) };
                }
            }
            // SAFETY: our own live hook.
            let _ = unsafe { UnhookWindowsHookEx(h) };
        })
        .ok()?;
    rx.recv_timeout(Duration::from_secs(2))
        .ok()
        .map(|hook| (hook, clicks))
}

pub(crate) fn show_owner(owner: WindowRef, ticket: &Ticket) -> bool {
    if !ticket.current() {
        return false;
    }
    let hwnd = HWND(owner.raw() as *mut _);
    // SAFETY: the menu's own invisible focus owner, never the Explorer window.
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
    // SAFETY: use tool window semantics to exclude this owner from Alt+Tab and the taskbar.
    unsafe {
        SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            (style | WS_EX_TOOLWINDOW.0.cast_signed()) & !WS_EX_APPWINDOW.0.cast_signed(),
        )
    };
    // SAFETY: offscreen focus owner. Arke places each visible popup at its own screen anchor.
    let placed = unsafe {
        SetWindowPos(
            hwnd,
            None,
            -30000,
            -30000,
            16,
            16,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
        )
    };
    placed.is_ok() && ticket.current() && super::raise(owner.raw(), None)
}
pub(crate) fn native(ticket: &Ticket) {
    let click = ticket.click;
    let at = click.at;
    if desktop_list(POINT { x: at.0, y: at.1 }) != Some(click.list) || !ticket.current() {
        return;
    }
    let list = HWND(click.list as *mut _);
    // SAFETY: focus and send the standard context request only to the validated desktop.
    let root = unsafe { GetAncestor(list, GA_ROOT) };
    // SAFETY: bringing the user's desktop forward after they request the original menu.
    let _ = unsafe { SetForegroundWindow(root) };
    let point = packed_point(at.0, at.1);
    if !ticket.current() {
        return;
    }
    // SAFETY: WM_CONTEXTMENU takes the source window and packed screen coordinates, no pointers.
    let _ = unsafe {
        PostMessageW(
            Some(list),
            WM_CONTEXTMENU,
            WPARAM(click.list as usize),
            point,
        )
    };
}
#[derive(Debug)]
pub(crate) struct Selection {
    pub targets: Vec<(PathBuf, bool)>,
    pub virtual_items: bool,
    pub size: i32,
}
#[derive(Debug)]
pub(crate) enum Request {
    Menu(Selection),
    Drop {
        sources: Vec<PathBuf>,
        dest: PathBuf,
    },
}

pub(crate) use gesture::select_at;

pub(crate) fn selection() -> Result<Selection> {
    let folder: IFolderView2 = view()?.cast()?;
    // SAFETY: read the desktop's actual selection, including public and redirected desktop items.
    let count = unsafe { folder.ItemCount(SVGIO_SELECTION) }?;
    let mut current = Selection {
        targets: vec![],
        virtual_items: false,
        size: 0,
    };
    if count == 0 {
        let mut mode = FVM_ICON;
        // SAFETY: valid output locations, size 0 simply leaves all sizes unchecked.
        let _ = unsafe { folder.GetViewModeAndIconSize(&raw mut mode, &raw mut current.size) };
        return Ok(current);
    }
    // SAFETY: false prevents an empty selection from becoming the desktop folder itself.
    let items = unsafe { folder.GetSelection(false) }?;
    // SAFETY: valid shell array.
    let n = unsafe { items.GetCount() }?;
    if n != count as u32 || n > 256 {
        current.virtual_items = true;
        return Ok(current);
    }
    for i in 0..n {
        // SAFETY: i is in bounds.
        let item = unsafe { items.GetItemAt(i) }?;
        // SAFETY: the returned string is owned by this call, freed below.
        let Ok(name) = (unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }) else {
            current.targets.clear();
            current.virtual_items = true;
            if n != 1 {
                break;
            }
            // SAFETY: a namespace item (e.g. Recycle Bin) is identified by its parsing name.
            let name = unsafe {
                item.GetDisplayName(windows::Win32::UI::Shell::SIGDN_DESKTOPABSOLUTEPARSING)
            }?;
            // SAFETY: the shell owns the NUL-terminated allocation until we release it below.
            let key = unsafe { name.to_string() };
            // SAFETY: free the returned buffer exactly once.
            unsafe { CoTaskMemFree(Some(name.0.cast())) };
            if let Ok(key) = key
                && key.starts_with("::{")
            {
                current.targets.push((key.into(), false));
            }
            break;
        };
        // SAFETY: NUL-terminated name from the Shell.
        let path = unsafe { name.to_string() }.map(PathBuf::from);
        // SAFETY: exactly one free per successful GetDisplayName.
        unsafe { CoTaskMemFree(Some(name.0.cast())) };
        let path = path?;
        let dir = path.is_dir();
        current.targets.push((path, dir));
    }
    Ok(current)
}

/// Some products register separate classic extensions for related commands.
/// Only associate local, non-system servers with a product name. The registry
/// supplies no command text: callers still have to match actual visible rows.
pub(crate) fn extension_product(clsid: &str) -> Option<(PathBuf, String)> {
    use arke_platform::windows::{is_network_path, read_reg_string};
    use windows::Win32::{
        Storage::EnhancedStorage::PKEY_Software_ProductName,
        System::Registry::HKEY_CLASSES_ROOT,
        UI::Shell::{IShellItem2, SHCreateItemFromParsingName},
    };
    let server = read_reg_string(
        HKEY_CLASSES_ROOT,
        &format!(r"CLSID\{clsid}\InprocServer32"),
        "",
    )?;
    let path = PathBuf::from(server.trim().trim_matches('"'));
    if !path.is_absolute()
        || !path.extension()?.eq_ignore_ascii_case("dll")
        || !matches!(path.components().next()?, std::path::Component::Prefix(p)
            if matches!(p.kind(), std::path::Prefix::Disk(_)))
        || path.starts_with(std::env::var_os("SystemRoot")?)
        || is_network_path(&path)
    {
        return None;
    }
    let wide = arke_core::wide(&path);
    // SAFETY: a local file name, NUL-terminated. Called on a COM worker.
    let file: IShellItem2 =
        unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None) }.ok()?;
    let key = PKEY_Software_ProductName;
    // SAFETY: read file metadata only; the string belongs to us.
    let name = unsafe { file.GetString(&raw const key) }.ok()?;
    if name.is_null() {
        return None;
    }
    // SAFETY: GetString returned a non-null NUL-terminated string.
    let title = unsafe { name.to_string() };
    // SAFETY: release the result even on invalid UTF-16.
    unsafe { CoTaskMemFree(Some(name.0.cast())) };
    let title = title.ok()?.trim().to_owned();
    (!title.is_empty()).then_some((path.parent()?.to_path_buf(), title))
}

#[cfg(test)]
fn desktop_menu_list(shell: &windows::Win32::UI::Shell::IShellView) -> Result<HWND> {
    use windows::Win32::{Foundation::E_ABORT, UI::WindowsAndMessaging::FindWindowExW};
    // SAFETY: ask the desktop instead of hit-testing through the closing popup.
    let desktop = unsafe { shell.GetWindow() }?;
    // SAFETY: the class name is static and the parent belongs to the live shell.
    let list = unsafe { FindWindowExW(Some(desktop), None, w!("SysListView32"), None) }?;
    checked_list(list).ok_or_else(|| windows::core::Error::from(E_ABORT))?;
    Ok(list)
}

#[cfg(test)]
pub(crate) fn verify_desktop_menu_list() -> Result<()> {
    on_sta(|| {
        let shell = view()?;
        gesture::verify_desktop_items(desktop_menu_list(&shell)?, &shell.cast()?)
    })
}

pub(crate) fn on_sta<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
    // SAFETY: the worker is a fresh thread. Its COM objects stay inside f.
    unsafe { OleInitialize(None) }?;
    let result = f();
    // SAFETY: balances this worker's successful initialization.
    unsafe { OleUninitialize() };
    result
}
pub(crate) fn desktop_action(
    action: crate::desktop::Action,
    targets: &[(PathBuf, bool)],
) -> Result<()> {
    use crate::desktop::Action as A;
    use windows::Win32::UI::Shell::{CMINVOKECOMMANDINFO, IContextMenu, SVGIO_BACKGROUND};
    use windows::core::s;
    let shell = view()?;
    let folder: IFolderView2 = shell.cast()?;
    match action {
        A::Refresh => {
            // SAFETY: the desktop view is live on this STA.
            unsafe { shell.Refresh() }
        }
        A::Size(px) => {
            // SAFETY: only the menu's three standard sizes are passed.
            unsafe { folder.SetViewModeAndIconSize(FVM_ICON, px) }
        }
        A::Sort(index) => {
            let key = [
                PKEY_ItemNameDisplay,
                PKEY_Size,
                PKEY_ItemTypeText,
                PKEY_DateModified,
            ][index];
            // SAFETY: sort this view only. No files are moved.
            unsafe {
                folder.SetSortColumns(&[SORTCOLUMN {
                    propkey: key,
                    direction: SORT_ASCENDING,
                }])
            }
        }
        A::Rename if targets.len() == 1 && selection()?.targets == targets => {
            // SAFETY: the only selected item is the one whose menu was opened.
            let first = unsafe { folder.GetSelectedItem(-1) }?;
            // SAFETY: request Explorer's normal in-place editor, no rename without user input.
            unsafe { folder.SelectItem(first, SVSI_EDIT.0 as u32) }
        }
        A::VirtualOpen | A::VirtualProperties if targets.len() == 1 => {
            let selected = selection()?;
            if !selected.virtual_items || selected.targets != targets {
                return Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_ABORT,
                ));
            }
            // SAFETY: act on the same, single shell namespace item the user clicked.
            let menu: IContextMenu = unsafe { shell.GetItemObject(SVGIO_SELECTION) }?;
            let cmd = CMINVOKECOMMANDINFO {
                cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                lpVerb: if action == A::VirtualOpen {
                    s!("open")
                } else {
                    s!("properties")
                },
                // SAFETY: the shell owns its borrowed window.
                hwnd: unsafe { GetShellWindow() },
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            // SAFETY: use a fixed canonical command, never a path or text as a command.
            unsafe { menu.InvokeCommand(&raw const cmd) }
        }
        A::Paste => {
            // SAFETY: ask the desktop's background command to paste with its normal conflict UI.
            let menu: IContextMenu = unsafe { shell.GetItemObject(SVGIO_BACKGROUND) }?;
            let cmd = CMINVOKECOMMANDINFO {
                cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
                lpVerb: s!("paste"),
                // SAFETY: shell-owned window, borrowed only for the call.
                hwnd: unsafe { GetShellWindow() },
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            // SAFETY: the verb and struct live through the call.
            unsafe { menu.InvokeCommand(&raw const cmd) }
        }
        A::Display | A::Personalize => {
            let uri = if action == A::Display {
                w!("ms-settings:display")
            } else {
                w!("ms-settings:personalization")
            };
            // SAFETY: fixed settings URIs, no command line or file inputs.
            let r = unsafe { ShellExecuteW(None, w!("open"), uri, None, None, SW_SHOWNORMAL) };
            if r.0 as usize <= 32 {
                return Err(windows::core::Error::from_thread());
            }
            Ok(())
        }
        _ => Err(windows::core::Error::from(
            windows::Win32::Foundation::E_INVALIDARG,
        )),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn desktop_menu_maintenance_preserves_a_hold_but_drops_a_missed_release() {
        use super::{Click, DOWN, Instant, Press, reconcile_press};
        reconcile_press(true, || panic!("no button poll without a press"));
        DOWN.set(Some(Press::new(Click {
            at: (1, 2),
            list: 3,
            drag_from: None,
            when: Instant::now()
                .checked_sub(super::Duration::from_secs(30))
                .unwrap(),
        })));
        for _ in 0..15 {
            reconcile_press(false, || false);
        }
        reconcile_press(true, || true);
        let held = DOWN.take().expect("long hold still active");
        assert_eq!(held.click.at, (1, 2));
        DOWN.set(Some(held));
        reconcile_press(true, || false);
        assert!(DOWN.take().is_none());
    }

    #[test]
    fn desktop_menu_timer_does_not_poll_or_release_a_swallowed_click() {
        use super::{Click, DOWN, Instant, Press, reconcile_press};
        DOWN.set(Some(Press::new(Click {
            at: (35, 48),
            list: 1,
            drag_from: None,
            when: Instant::now(),
        })));
        reconcile_press(false, || panic!("a timer tick is not a missed release"));
        let up = DOWN
            .take()
            .expect("right up still belongs to us")
            .release((35, 48));
        assert!(up.drag_from.is_none());
        assert_eq!(up.at, (35, 48));
    }

    #[test]
    fn desktop_menu_first_press_and_closing_popup_recheck_only_the_top_hit() {
        use super::{capture, recheck};
        assert_eq!(
            capture(false, || recheck(Some(7), || panic!(), || panic!())),
            Some(7)
        );
        assert_eq!(
            capture(false, || recheck(None, || true, || Some(8))),
            Some(8)
        );
        assert_eq!(capture(false, || recheck(None, || true, || None)), None);
        // A stable foreign window or taskbar must never be searched through.
        assert_eq!(
            capture(false, || recheck(None, || false, || panic!())),
            None
        );
        assert_eq!(
            capture(true, || panic!("modifier must bypass hit testing")),
            None
        );
    }

    #[test]
    fn desktop_menu_next_down_invalidates_selection_owner_and_fallback_before_release() {
        let (tx, rx) = flume::bounded(1);
        let queue = super::Pending {
            tx,
            stale: rx.clone(),
            latest: super::Arc::default(),
        };
        let click = super::Click {
            at: (10, 12),
            list: 1,
            drag_from: None,
            when: super::Instant::now(),
        };
        queue.supersede();
        queue.push(click);
        let old = rx.try_recv().unwrap();
        let opening = old.clone();
        assert!(old.current());
        queue.supersede();
        assert!(rx.is_empty());
        assert!(!old.current() && !opening.current());
        queue.push(super::Click {
            at: (-45, 9),
            ..click
        });
        let latest = rx.try_recv().unwrap();
        assert!(latest.current());
        assert!(!old.current());
        queue.supersede(); // Shift or a cancelled press will never enqueue a replacement.
        assert!(!latest.current());
    }

    #[test]
    fn desktop_menu_busy_selection_keeps_only_the_latest_click() {
        let (tx, rx) = flume::bounded(1);
        let queue = super::Pending {
            tx,
            stale: rx.clone(),
            latest: super::Arc::default(),
        };
        for x in 0..100 {
            queue.supersede();
            queue.push(super::Click {
                at: (x, 0),
                drag_from: None,
                list: 1,
                when: super::Instant::now(),
            });
        }
        let last = rx.try_recv().unwrap();
        assert!(last.current());
        assert_eq!(last.click.at, (99, 0));
        assert!(rx.is_empty());
    }

    #[test]
    fn desktop_menu_no_coordinate_wrap() {
        assert_eq!(super::packed_point(-10, -1).0, -10);
        assert_eq!(super::packed_point(-1, 2).0, 0x2ffff);
    }
}
