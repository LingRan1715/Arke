//! Only presses on the shell's desktop list view are deferred. Right drags go to that
//! control, stationary releases use the desktop's accessibility and shell view interfaces.
use crate::shell::WindowRef;
use std::{
    cell::Cell,
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{
        ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, WAIT_OBJECT_0,
        WPARAM,
    },
    Storage::EnhancedStorage::{
        PKEY_DateModified, PKEY_ItemNameDisplay, PKEY_ItemTypeText, PKEY_Size,
    },
    System::{
        Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, IServiceProvider},
        LibraryLoader::GetModuleHandleW,
        Threading::{CreateEventW, SetEvent, WaitForSingleObject},
        Variant::VARIANT,
    },
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT},
        Shell::{
            FOLDERID_Desktop, FVM_ICON, IFolderView2, IShellBrowser, IShellView, IShellWindows,
            SID_STopLevelBrowser, SIGDN_FILESYSPATH, SORT_ASCENDING, SORTCOLUMN, SVGIO_SELECTION,
            SVSI_EDIT, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellExecuteW, ShellWindows,
        },
        WindowsAndMessaging::*,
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
            w!("Arke · 桌面菜单"),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
}

pub(crate) fn start_or_stop(stop_only: bool) -> Result<Option<isize>> {
    // SAFETY: per-session event, no persistent state. The process holds its handle until exit.
    let event = unsafe {
        CreateEventW(
            None,
            true,
            false,
            w!("Local\\Arke.DesktopMenu.Trial.3f40e8d"),
        )
    }?;
    // SAFETY: immediately follows CreateEventW.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: the event is live for the whole process.
        unsafe { SetEvent(event) }?;
        return Ok(None);
    }
    Ok((!stop_only).then_some(event.0 as isize))
}
pub(crate) fn stopping(event: isize) -> bool {
    // SAFETY: the process holds the handle for its lifetime.
    (unsafe { WaitForSingleObject(HANDLE(event as *mut _), 0) }) == WAIT_OBJECT_0
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Click {
    pub at: (i32, i32),
    list: isize,
    pub when: Instant,
}
static QUEUE: OnceLock<flume::Sender<Click>> = OnceLock::new();
static READY: AtomicBool = AtomicBool::new(false);
thread_local! {static DOWN:Cell<Option<Click>>=const {Cell::new(None)};}
pub(crate) fn ready() {
    READY.store(true, Ordering::Release);
}

fn desktop_list(p: POINT) -> Option<isize> {
    // SAFETY: these calls inspect window metadata only. A stale window fails the checks.
    let list = unsafe { WindowFromPoint(p) };
    if super::window_class(list) != "SysListView32" {
        return None;
    }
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
    let (mut a, mut b) = (0, 0);
    // SAFETY: writable process id outputs.
    unsafe { GetWindowThreadProcessId(shell, Some(&raw mut a)) };
    // SAFETY: as above.
    unsafe { GetWindowThreadProcessId(list, Some(&raw mut b)) };
    (a != 0 && a == b).then_some(list.0 as isize)
}
fn modified() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU].iter().any(|v| {
        // SAFETY: tests only the current state of the three modifiers on right clicks.
        (unsafe { GetAsyncKeyState(i32::from(v.0)) }) < 0
    })
}
fn stationary(start: (i32, i32), end: (i32, i32)) -> bool {
    start.0.abs_diff(end.0) < 4 && start.1.abs_diff(end.1) < 4
}
fn begin_drag(c: Click) {
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::System::SystemServices::MK_RBUTTON;
    let hwnd = HWND(c.list as *mut _);
    let mut p = POINT {
        x: c.at.0,
        y: c.at.1,
    };
    // SAFETY: give the original press back to the same desktop control on a right drag.
    if desktop_list(p) == Some(c.list) && unsafe { ScreenToClient(hwnd, &raw mut p) }.as_bool() {
        let pos = LPARAM(((p.x as u32 & 0xffff) | ((p.y as u32) << 16)) as i32 as isize);
        // SAFETY: WM_RBUTTONDOWN has two integers, never cross-process pointers.
        let _ = unsafe {
            PostMessageW(
                Some(hwnd),
                WM_RBUTTONDOWN,
                WPARAM(MK_RBUTTON.0 as usize),
                pos,
            )
        };
    }
}
fn handle(msg: u32, p: POINT) -> bool {
    let at = (p.x, p.y);
    if msg == WM_MOUSEMOVE {
        if let Some(c) = DOWN.get()
            && !stationary(c.at, at)
        {
            DOWN.set(None);
            begin_drag(c);
        }
        return false;
    }
    if msg == WM_RBUTTONDOWN {
        DOWN.set(None);
        if READY.load(Ordering::Acquire)
            && !modified()
            && let Some(list) = desktop_list(p)
        {
            DOWN.set(Some(Click {
                at,
                list,
                when: Instant::now(),
            }));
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
    if !stationary(down.at, at) || desktop_list(p) != Some(down.list) {
        return false;
    }
    let click = Click {
        at,
        when: Instant::now(),
        ..down
    };
    if READY.swap(false, Ordering::AcqRel) && QUEUE.get().is_some_and(|q| q.try_send(click).is_ok())
    {
        return true;
    }
    false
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
pub(crate) fn install(sender: flume::Sender<Click>) -> bool {
    if QUEUE.set(sender).is_err() {
        return false;
    }
    let (tx, rx) = flume::bounded(1);
    let started = std::thread::Builder::new()
        .name("desktop-right-click".into())
        .spawn(move || {
            // SAFETY: a low-level hook runs on this thread, never in the target application.
            let module = unsafe { GetModuleHandleW(None) }.ok();
            // SAFETY: callback code remains live while this thread pumps messages.
            let Ok(h) =
                (unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module.map(Into::into), 0) })
            else {
                return;
            };
            let _ = tx.send(());
            let mut msg = MSG::default();
            // SAFETY: GetMessageW writes to a stack MSG. No windows are created on this thread.
            while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
                // SAFETY: the message came from GetMessageW.
                unsafe { DispatchMessageW(&raw const msg) };
            }
            // SAFETY: our own live hook.
            let _ = unsafe { UnhookWindowsHookEx(h) };
        });
    started.is_ok() && rx.recv_timeout(Duration::from_secs(2)).is_ok()
}

pub(crate) fn show_owner(owner: WindowRef) {
    let hwnd = HWND(owner.raw() as *mut _);
    // SAFETY: the menu's own invisible focus owner, never the Explorer window.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    // SAFETY: use tool window semantics to exclude this owner from Alt+Tab and the taskbar.
    unsafe {
        SetWindowLongPtrW(
            hwnd,
            GWL_EXSTYLE,
            (style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize),
        )
    };
    // SAFETY: offscreen focus owner. Arke places each visible popup at its own screen anchor.
    let _ = unsafe {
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
    super::bring_to_front(owner, None);
}
pub(crate) fn native(at: (i32, i32)) {
    let Some(id) = desktop_list(POINT { x: at.0, y: at.1 }) else {
        return;
    };
    let list = HWND(id as *mut _);
    // SAFETY: focus and send the standard context request only to the validated desktop.
    let root = unsafe { GetAncestor(list, GA_ROOT) };
    // SAFETY: bringing the user's desktop forward after they request the original menu.
    let _ = unsafe { SetForegroundWindow(root) };
    let point = LPARAM(((at.0 as u32 & 0xffff) | ((at.1 as u32) << 16)) as i32 as isize);
    // SAFETY: WM_CONTEXTMENU takes the source window and packed screen coordinates, no pointers.
    let _ = unsafe { PostMessageW(Some(list), WM_CONTEXTMENU, WPARAM(id as usize), point) };
}
fn view() -> Result<IShellView> {
    // SAFETY: all interfaces live and are used only on the calling COM thread.
    let windows: IShellWindows = unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) }?;
    let mut hwnd = 0;
    // SAFETY: the two VARIANTs and the window output live through FindWindowSW.
    let dispatch = unsafe {
        windows.FindWindowSW(
            &VARIANT::from(0i32),
            &VARIANT::default(),
            SWC_DESKTOP,
            &raw mut hwnd,
            SWFO_NEEDDISPATCH,
        )
    }?;
    let provider: IServiceProvider = dispatch.cast()?;
    // SAFETY: standard shell top-level browser service.
    let browser: IShellBrowser = unsafe { provider.QueryService(&SID_STopLevelBrowser) }?;
    // SAFETY: a checked COM result owned by this thread.
    unsafe { browser.QueryActiveShellView() }
}
#[derive(Debug)]
pub(crate) struct Selection {
    pub targets: Vec<(PathBuf, bool)>,
    pub virtual_items: bool,
    pub size: i32,
}
pub(crate) fn select_at(click: Click) -> Result<Selection> {
    use windows::Win32::{
        System::Variant::VariantToInt32,
        UI::{
            Accessibility::{AccessibleObjectFromWindow, IAccessible},
            Shell::{SVSI_DESELECTOTHERS, SVSI_FOCUSED, SVSI_SELECT, SVSI_SELECTIONMARK},
        },
    };
    let list = HWND(click.list as *mut _);
    let shell = view()?;
    // SAFETY: verify the shell view is the clicked list's parent before interpreting an item id.
    if unsafe { shell.GetWindow() }? != unsafe { GetParent(list) }? {
        return Err(windows::core::Error::from(
            windows::Win32::Foundation::E_FAIL,
        ));
    }
    let mut raw = std::ptr::null_mut();
    // SAFETY: request the list's standard accessibility interface, not cross-process memory.
    unsafe {
        AccessibleObjectFromWindow(list, OBJID_CLIENT.0 as u32, &IAccessible::IID, &raw mut raw)
    }?;
    // SAFETY: the call returned an owned IAccessible reference.
    let acc = unsafe { IAccessible::from_raw(raw) };
    // SAFETY: direct hit test on the clicked list, using screen coordinates.
    let hit = unsafe { acc.accHitTest(click.at.0, click.at.1) }?;
    // SAFETY: the VARIANT is live and owned by this thread.
    let child = unsafe { VariantToInt32(&raw const hit) }?;
    let folder: IFolderView2 = shell.cast()?;
    if click.when.elapsed() > Duration::from_millis(600)
        || desktop_list(POINT {
            x: click.at.0,
            y: click.at.1,
        }) != Some(click.list)
    {
        return Err(windows::core::Error::from(
            windows::Win32::Foundation::E_ABORT,
        ));
    }
    if child == 0 {
        // SAFETY: the view's background deselects any current selection.
        unsafe { folder.SelectItem(-1, SVSI_DESELECTOTHERS.0 as u32) }?;
    } else {
        let idx = child - 1;
        // SAFETY: IAccessible list children use one-based ids. The shell validates the index.
        let pidl = unsafe { folder.Item(idx) }?;
        // SAFETY: the PIDL belongs to the desktop and stays live for the call.
        let state = unsafe { folder.GetSelectionState(pidl) };
        // SAFETY: the caller owns the result of Item.
        unsafe { CoTaskMemFree(Some(pidl.cast())) };
        if state? & SVSI_SELECT.0 as u32 == 0 {
            let flags =
                SVSI_SELECT.0 | SVSI_DESELECTOTHERS.0 | SVSI_SELECTIONMARK.0 | SVSI_FOCUSED.0;
            // SAFETY: select the clicked icon, preserving an existing multi-selection on a member.
            unsafe { folder.SelectItem(idx, flags as u32) }?;
        }
    }
    let sel = selection()?;
    if (child == 0) != (sel.targets.is_empty() && !sel.virtual_items) {
        return Err(windows::core::Error::from(
            windows::Win32::Foundation::E_FAIL,
        ));
    }
    Ok(sel)
}

pub(crate) fn hide_owner(owner: WindowRef) {
    // SAFETY: hide only this process's offscreen helper, letting Windows restore the previous focus.
    let _ = unsafe { ShowWindowAsync(HWND(owner.raw() as *mut _), SW_HIDE) };
}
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
        let name = match unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) } {
            Ok(name) => name,
            Err(_) => {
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
            }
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
    fn desktop_menu_no_drag_or_coordinate_wrap() {
        assert!(super::stationary((-101, 100), (-100, 101)));
        assert!(!super::stationary((0, 0), (4, 0)));
        assert!(!super::stationary((0, 0), (0, -4)));
        assert!(!super::stationary((i32::MAX, 0), (i32::MIN, 0)));
    }
}
