//! Defer right presses on the shell desktop only. The hook records coordinates;
//! the selection worker resolves them against the Explorer desktop view.
mod gesture;
use crate::shell::WindowRef;
use arke_platform::windows::desktop_view as view;
use gesture::Press;
use std::{
    cell::{Cell, OnceCell},
    path::PathBuf,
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
            CallNextHookEx, DispatchMessageW, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor,
            GetCursorPos, GetMessageW, GetParent, GetShellWindow, GetWindow, GetWindowLongW,
            GetWindowRect, GetWindowThreadProcessId, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND,
            MSG, MSLLHOOKSTRUCT, MessageBoxW, PM_NOREMOVE, PeekMessageW, PostMessageW,
            PostThreadMessageW, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
            SetForegroundWindow, SetWindowLongW, SetWindowPos, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_MOUSE_LL, WM_APP, WM_CONTEXTMENU, WM_MOUSEMOVE, WM_QUIT,
            WM_RBUTTONDOWN, WM_RBUTTONUP, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WindowFromPoint,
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
            w!("Arke"),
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
    tx: flume::Sender<Click>,
    stale: flume::Receiver<Click>,
}

impl Pending {
    fn push(&self, click: Click) {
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
    // SAFETY: these calls inspect window metadata only. A stale window fails the checks.
    let hit = unsafe { WindowFromPoint(p) };
    let class = super::window_class(hit);
    if hit.0.is_null() || class.is_empty() {
        // SAFETY: recheck once if a transient window vanished during the first query.
        return checked_list(unsafe { WindowFromPoint(p) });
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
    (pid != 0 && pid == window_pid(list)).then_some(list.0 as isize)
}
fn modified() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU].iter().any(|v| {
        // SAFETY: tests only the current state of the three modifiers on right clicks.
        (unsafe { GetAsyncKeyState(i32::from(v.0)) }) < 0
    })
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
    press.should_handoff(|| external_target(press.click.list, p)) && begin_drag(press.click)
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
        if QUEUE.with(|q| q.get().is_some())
            && !modified()
            && let Some(list) = desktop_list(p)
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
        return true;
    }
    if desktop_list(p) != Some(down.click.list) {
        log::info!("desktop menu: released outside original desktop");
        return true;
    }
    let click = down.release(at);
    QUEUE.with(|q| {
        if let Some(queue) = q.get() {
            queue.push(click);
        }
    });
    true
}
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0 && matches!(w.0 as u32, WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MOUSEMOVE) {
        // SAFETY: WH_MOUSE_LL with HC_ACTION supplies a valid MSLLHOOKSTRUCT for this call.
        let pt = unsafe { (*(l.0 as *const MSLLHOOKSTRUCT)).pt };
        if handle(w.0 as u32, pt) {
            return LRESULT(1);
        }
    }
    // SAFETY: forward every unhandled event unchanged.
    unsafe { CallNextHookEx(None, code, w, l) }
}
/// Held by the resident task only while the desktop menu is enabled.
pub(crate) struct Hook(u32);

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: the thread made its message queue before handing us its id.
        let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

pub(crate) fn install() -> Option<(Hook, flume::Receiver<Click>)> {
    let (sender, clicks) = flume::bounded(1);
    let pending = Pending {
        tx: sender,
        stale: clicks.clone(),
    };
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
            let Ok(h) =
                (unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module.map(Into::into), 0) })
            else {
                return;
            };
            // SAFETY: this is the thread that owns the hook.
            if tx.send(Hook(unsafe { GetCurrentThreadId() })).is_ok() {
                // SAFETY: GetMessageW writes to a stack MSG. No windows are created on this thread.
                while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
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
            }
            // SAFETY: our own live hook.
            let _ = unsafe { UnhookWindowsHookEx(h) };
        })
        .ok()?;
    rx.recv_timeout(Duration::from_secs(2))
        .ok()
        .map(|hook| (hook, clicks))
}

pub(crate) fn show_owner(owner: WindowRef) -> bool {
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
    placed.is_ok() && super::raise(owner.raw(), None)
}
pub(crate) fn native(click: Click) {
    let at = click.at;
    if desktop_list(POINT { x: at.0, y: at.1 }) != Some(click.list) {
        return;
    }
    let list = HWND(click.list as *mut _);
    // SAFETY: focus and send the standard context request only to the validated desktop.
    let root = unsafe { GetAncestor(list, GA_ROOT) };
    // SAFETY: bringing the user's desktop forward after they request the original menu.
    let _ = unsafe { SetForegroundWindow(root) };
    let point = packed_point(at.0, at.1);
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
    fn desktop_menu_busy_selection_keeps_only_the_latest_click() {
        let (tx, rx) = flume::bounded(1);
        let queue = super::Pending {
            tx,
            stale: rx.clone(),
        };
        for x in 0..100 {
            queue.push(super::Click {
                at: (x, 0),
                drag_from: None,
                list: 1,
                when: super::Instant::now(),
            });
        }
        assert_eq!(rx.try_recv().unwrap().at, (99, 0));
        assert!(rx.is_empty());
    }

    #[test]
    fn desktop_menu_no_coordinate_wrap() {
        assert_eq!(super::packed_point(-10, -1).0, -10);
        assert_eq!(super::packed_point(-1, 2).0, 0x2ffff);
    }
}
