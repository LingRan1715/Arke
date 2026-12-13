//! Recognize Windows common file dialogs without installing anything in their host process.
use super::window_class as class;
use crate::{settings::DialogPickerSettings, shell::WindowRef};
use std::{
    ffi::OsStr,
    path::{Component, Path, PathBuf, Prefix},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, IsWindowEnabled, VK_SHIFT},
        WindowsAndMessaging::{
            BM_CLICK, EnumChildWindows, GA_ROOT, GW_OWNER, GetAncestor, GetDlgCtrlID, GetDlgItem,
            GetForegroundWindow, GetParent, GetWindow, GetWindowRect, GetWindowThreadProcessId,
            IsIconic, IsWindow, IsWindowVisible, SMTO_ABORTIFHUNG, SMTO_ERRORONEXIT,
            SWP_NOACTIVATE, SWP_SHOWWINDOW, SendMessageTimeoutW, SetForegroundWindow, SetWindowPos,
            WM_GETTEXT, WM_SETTEXT,
        },
    },
};
use windows::core::BOOL;

fn identity(hwnd: HWND) -> (u32, u32) {
    let mut pid = 0;
    // SAFETY: the output lives through the call.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    (pid, thread)
}

fn children(root: HWND) -> Vec<HWND> {
    unsafe extern "system" fn collect(child: HWND, data: LPARAM) -> BOOL {
        // SAFETY: EnumChildWindows calls us synchronously with the local vector below.
        let list = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
        list.push(child);
        (list.len() < 512).into()
    }
    let mut list = Vec::new();
    // SAFETY: the vector is borrowed exclusively by the callback until enumeration ends.
    let _ =
        unsafe { EnumChildWindows(Some(root), Some(collect), LPARAM((&raw mut list) as isize)) };
    list
}

/// System messages only. Never wait indefinitely for another program's window thread.
fn text(hwnd: HWND) -> Option<String> {
    let mut buf = [0u16; 4096];
    let mut len = 0;
    // SAFETY: WM_GETTEXT copies at most buf.len() UTF-16 units to the buffer provided.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETTEXT,
            WPARAM(buf.len()),
            LPARAM(buf.as_mut_ptr() as isize),
            SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
            200,
            Some(&raw mut len),
        )
    };
    (ok.0 != 0 && len < buf.len() - 1)
        .then(|| String::from_utf16(&buf[..len]).ok())
        .flatten()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Files,
    Folder,
    Save,
}

impl Kind {
    fn enabled(self, s: DialogPickerSettings) -> bool {
        match self {
            Self::Files => s.files,
            Self::Folder => s.folders,
            Self::Save => s.save,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Client {
    Codex,
    Chrome,
    Edge,
}

impl Client {
    fn for_process(pid: u32) -> Option<Self> {
        use arke_indexd::sec::{OwnedHandle, current_user_sid, token_user_sid};
        use windows::Win32::{
            Foundation::HANDLE,
            Security::TOKEN_QUERY,
            System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION},
        };
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let app = Self::from_exe(&super::pipe::process_exe(pid)?)?;
        // A desktop can also host applications launched with "Run as different user".
        // SAFETY: request only the information needed to identify the process.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let process = OwnedHandle(process);
        let mut token = HANDLE::default();
        // SAFETY: process is live and token is a writable local out parameter.
        unsafe { OpenProcessToken(process.0, TOKEN_QUERY, &raw mut token) }.ok()?;
        let token = OwnedHandle(token);
        (token_user_sid(token.0)? == current_user_sid()?).then_some(app)
    }

    fn from_exe(path: &Path) -> Option<Self> {
        // Some Codex packages launch app\ChatGPT.exe. Never match the standalone ChatGPT
        // package or the similarly named Codex command-line tool under app\resources.
        if !path.is_absolute() {
            return None;
        }
        let path = path.to_str()?.to_ascii_lowercase();
        if ((path.ends_with(r"\app\codex.exe") || path.ends_with(r"\app\chatgpt.exe"))
            && path.rsplit('\\').nth(2)?.starts_with("openai.codex_"))
            || path.ends_with(r"\programs\codex\codex.exe")
        {
            Some(Self::Codex)
        } else if path.ends_with(r"\google\chrome\application\chrome.exe") {
            Some(Self::Chrome)
        } else if path.ends_with(r"\microsoft\edge\application\msedge.exe") {
            Some(Self::Edge)
        } else {
            None
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Chrome => "Google Chrome",
            Self::Edge => "Microsoft Edge",
        }
    }

    fn enabled(self, s: DialogPickerSettings) -> bool {
        match self {
            Self::Codex => s.codex,
            Self::Chrome => s.chrome,
            Self::Edge => s.edge,
        }
    }
}

fn handle(r: WindowRef) -> HWND {
    HWND(r.raw() as *mut _)
}

fn reference(hwnd: HWND) -> WindowRef {
    WindowRef::from_raw(hwnd.0 as isize)
}

fn foreground() -> HWND {
    // SAFETY: the foreground handle is borrowed and each use must check its identity.
    unsafe { GetForegroundWindow() }
}

fn parent(hwnd: HWND) -> Option<HWND> {
    // SAFETY: query only. A control disappearing simply fails the match.
    unsafe { GetParent(hwnd) }.ok()
}

fn visible(hwnd: HWND) -> bool {
    // SAFETY: queries on borrowed handles, including when a window has gone.
    let shown = unsafe { IsWindowVisible(hwnd).as_bool() };
    // SAFETY: no memory is read from the target.
    shown && unsafe { IsWindowEnabled(hwnd).as_bool() }
}

fn button(root: HWND, id: i32) -> Option<HWND> {
    // SAFETY: the returned handle is inspected, not retained as an owned resource.
    let h = unsafe { GetDlgItem(Some(root), id) }.ok()?;
    (class(h) == "Button" && visible(h)).then_some(h)
}

fn caption_kind(caption: &str) -> Option<Kind> {
    // Windows adds mnemonics such as "&Open" and "打开(&O)".
    let normalized = caption.replace('&', "").trim().to_lowercase();
    let label = normalized
        .split_once('(')
        .map_or(normalized.as_str(), |(s, _)| s.trim_end());
    // These are native input labels. The calling application's language can differ from
    // both the Windows locale and Arke's display language.
    include_str!("dialog_picker/captions.txt")
        .lines()
        .find_map(|row| {
            let (kind, captions) = row.split_once('|')?;
            if !captions.split('|').any(|name| name == label) {
                return None;
            }
            match kind {
                "files" => Some(Kind::Files),
                "folder" => Some(Kind::Folder),
                "save" => Some(Kind::Save),
                _ => None,
            }
        })
}

fn local(path: &Path) -> bool {
    let mut components = path.components();
    matches!(components.next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        && matches!(components.next(), Some(Component::RootDir))
        && components.all(|c| matches!(c, Component::Normal(_)))
        && !arke_core::fs::is_network_path(path)
        && path
            .to_str()
            .is_some_and(|s| !s[2..].contains(['"', ':', '*', '?', '\0', '\n', '\r']))
}

fn breadcrumb(value: &str) -> Option<PathBuf> {
    // The toolbar prefixes the absolute path with a localized "Address:".
    let start = value
        .as_bytes()
        .windows(3)
        .position(|w| w[0].is_ascii_alphabetic() && w[1] == b':' && w[2] == b'\\')?;
    let label = value[..start].trim_end();
    if !label.is_empty() && (!label.ends_with([':', '：']) || label.contains(['/', '\\'])) {
        return None;
    }
    let path = PathBuf::from(&value[start..]);
    local(&path).then_some(path)
}

#[derive(Clone, Debug)]
pub(crate) struct Dialog {
    pub(crate) client: Client,
    pub(crate) kind: Kind,
    pub(crate) folder: Option<PathBuf>,
    root: WindowRef,
    owner: Option<WindowRef>,
    edit: WindowRef,
    ok: WindowRef,
    thread: (u32, u32),
    original: String,
}

fn owner(h: HWND) -> Option<WindowRef> {
    // SAFETY: GW_OWNER only queries the window manager.
    unsafe { GetWindow(h, GW_OWNER) }.ok().map(reference)
}

impl Dialog {
    #[cfg(test)]
    pub(crate) fn for_ui_test(kind: Kind) -> Self {
        let none = WindowRef::from_raw(0);
        Self {
            kind,
            client: Client::Codex,
            root: none,
            edit: none,
            ok: none,
            owner: None,
            thread: (0, 0),
            folder: None,
            original: String::new(),
        }
    }

    fn read(root: HWND, client: Client) -> Option<Self> {
        if class(root) != "#32770" || !visible(root) {
            return None;
        }
        let thread = identity(root);
        let owner = owner(root);
        if owner.is_some_and(|w| identity(handle(w)).0 != thread.0) {
            return None;
        }
        let ok = button(root, 1)?;
        button(root, 2)?;
        let kind = caption_kind(&text(ok)?)?;
        let mut edit = None;
        let mut shell = false;
        let mut folder = None;
        for child in children(root) {
            // SAFETY: both calls inspect controls only, never transfer ownership.
            if !unsafe { IsWindowVisible(child).as_bool() } {
                continue;
            }
            // SAFETY: child was enumerated under this dialog.
            let id = unsafe { GetDlgCtrlID(child) };
            match (class(child).as_str(), id) {
                ("SHELLDLL_DefView", 1121) => shell = true,
                ("ToolbarWindow32", 1001)
                    if parent(child).is_some_and(|h| class(h) == "Breadcrumb Parent") =>
                {
                    folder = text(child).and_then(|s| breadcrumb(&s));
                }
                ("Edit", _) => {
                    let p = parent(child)?;
                    let matches = match kind {
                        Kind::Files => {
                            id == 1148
                                && class(p) == "ComboBox"
                                && parent(p).is_some_and(|h| {
                                    class(h) == "ComboBoxEx32" && parent(h) == Some(root)
                                })
                        }
                        Kind::Folder => id == 1152 && p == root,
                        Kind::Save => {
                            id == 1001
                                && class(p) == "ComboBox"
                                && parent(p).is_some_and(|h| class(h) == "FloatNotifySink")
                        }
                    };
                    if matches && edit.replace(child).is_some() {
                        return None;
                    }
                }
                _ => {}
            }
        }
        let edit = edit?;
        if !shell
            || !visible(edit)
            || thread.0 == 0
            || identity(edit) != thread
            || identity(ok) != thread
        {
            return None;
        }
        let original = text(edit)?;
        Some(Self {
            client,
            kind,
            folder,
            root: reference(root),
            owner,
            edit: reference(edit),
            ok: reference(ok),
            thread,
            original,
        })
    }

    pub(crate) fn allowed(&self, s: DialogPickerSettings) -> bool {
        s.enabled && self.kind.enabled(s) && self.client.enabled(s)
    }

    pub(crate) fn front(&self) -> bool {
        foreground() == handle(self.root)
    }

    pub(crate) fn alive(&self) -> bool {
        let root = handle(self.root);
        // SAFETY: queries on borrowed handles. On failure no action is taken.
        visible(root)
            && identity(root) == self.thread
            && self.owner == owner(root)
            && !unsafe { IsIconic(root).as_bool() }
            && [self.edit, self.ok].iter().all(|&c| {
                let h = handle(c);
                visible(h)
                    && identity(h) == self.thread
                    // SAFETY: check the controls still belong to this exact dialog.
                    && unsafe { GetAncestor(h, GA_ROOT) } == root
            })
    }

    /// Leave the real modal dialog intact behind our window, even during shutdown or a crash.
    pub(crate) fn present(&self, picker: WindowRef) -> bool {
        let hwnd = handle(picker);
        let mut rect = RECT::default();
        if !self.front() || !self.alive() || identity(hwnd).0 != std::process::id() {
            return false;
        }
        // SAFETY: rect is writable for the duration of the call.
        if unsafe { GetWindowRect(handle(self.root), &raw mut rect) }.is_err() {
            return false;
        }
        // SAFETY: the target of SetWindowPos is our own top-level window.
        if unsafe {
            SetWindowPos(
                hwnd,
                None,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            )
        }
        .is_err()
        {
            return false;
        }
        // One attempt while the requesting program is still in front. Never retry over an
        // unrelated window if the user switched away while Arke was starting.
        self.alive() && self.front() && super::take_foreground(hwnd, None)
    }

    pub(crate) fn restore(&self, picker: WindowRef) {
        if foreground() == handle(picker) && self.alive() {
            // SAFETY: only the original dialog, which is still valid.
            let _ = unsafe { SetForegroundWindow(handle(self.root)) };
        }
    }

    pub(crate) fn prepare(&self, paths: &[PathBuf]) -> Option<String> {
        let first = paths.first()?;
        // Reject huge selections before doing filesystem I/O for every entry. The edit
        // control must fit in the same buffer used when we verify what Windows received.
        let mut remaining = 4094usize;
        for path in paths {
            let length = path.to_str()?.encode_utf16().count();
            remaining = remaining.checked_sub(length)?;
        }
        if !paths
            .iter()
            .all(|p| local(p) && p.parent() == first.parent())
        {
            return None;
        }
        let value = match self.kind {
            Kind::Files => {
                if !paths.iter().all(|p| p.is_file()) {
                    return None;
                }
                if paths.len() == 1 {
                    first.to_str()?.to_owned()
                } else {
                    paths
                        .iter()
                        .map(|p| format!("\"{}\"", p.display()))
                        .collect::<Vec<_>>()
                        .join(" ")
                }
            }
            Kind::Folder | Kind::Save => {
                if paths.len() != 1 || !first.is_dir() {
                    return None;
                }
                if self.kind == Kind::Folder {
                    first.to_str()?.to_owned()
                } else {
                    let name = Path::new(&self.original)
                        .file_name()
                        .unwrap_or_else(|| OsStr::new(""));
                    let file = first.join(name);
                    if !local(&file) {
                        return None;
                    }
                    file.to_str()?.to_owned()
                }
            }
        };
        (value.encode_utf16().count() < 4095).then_some(value)
    }

    /// The owner still decides which paths it accepts. Never press Save on the user's behalf.
    fn deliver(&self, value: &str) -> bool {
        let root = handle(self.root);
        let edit = handle(self.edit);
        let ok = handle(self.ok);
        if !self.alive()
            || text(edit).as_ref() != Some(&self.original)
            || button(root, 1) != Some(ok)
            || text(ok).as_deref().and_then(caption_kind) != Some(self.kind)
            || !self.front()
        {
            return false;
        }
        let wide = arke_core::wide(OsStr::new(value));
        let mut result = 0;
        // SAFETY: WM_SETTEXT copies the NUL-terminated input during this synchronous system message.
        let sent = unsafe {
            SendMessageTimeoutW(
                edit,
                WM_SETTEXT,
                WPARAM(0),
                LPARAM(wide.as_ptr() as isize),
                SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
                400,
                Some(&raw mut result),
            )
        };
        if sent.0 == 0
            || result == 0
            || !self.alive()
            || text(edit).as_deref() != Some(value)
            || !self.front()
        {
            return false;
        }
        if self.kind == Kind::Save {
            return true;
        }
        // SAFETY: this is the verified dialog's own confirmation control. Do not retry on timeout.
        unsafe {
            SendMessageTimeoutW(
                ok,
                BM_CLICK,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
                750,
                None,
            )
            .0 != 0
        }
    }

    pub(crate) fn submit(&self, picker: WindowRef, value: &str) {
        if foreground() != handle(picker) {
            return;
        }
        self.restore(picker);
        // Activation on another input queue is asynchronous. Windows can report no
        // foreground window during the handoff. Never wait through an app switch.
        let deadline = Instant::now() + Duration::from_millis(400);
        loop {
            let active = foreground();
            if active == handle(self.root) {
                self.deliver(value);
                return;
            }
            if (!active.0.is_null() && active != handle(picker))
                || Instant::now() >= deadline
                || !self.alive()
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
    }
}

/// Track a dialog until it closes, including a Shift bypass, an Esc or a rejected selection.
#[derive(Default)]
pub(crate) struct Watcher {
    seen: Vec<WindowRef>,
    last_shift: Option<Instant>,
    pending: Option<(WindowRef, Instant)>,
}

impl Watcher {
    fn candidate(
        &mut self,
        dialog: Option<WindowRef>,
        shift: bool,
        now: Instant,
    ) -> Option<Instant> {
        if shift {
            self.last_shift = Some(now);
        }
        let Some(reference) = dialog.filter(|w| !self.seen.contains(w)) else {
            self.pending = None;
            return None;
        };
        if self
            .last_shift
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(350))
        {
            self.seen.push(reference);
            return None;
        }
        Some(match self.pending {
            Some((candidate, t)) if candidate == reference => t,
            _ => {
                self.pending = Some((reference, now));
                now
            }
        })
    }

    pub(crate) fn poll(&mut self, s: DialogPickerSettings) -> Option<Dialog> {
        self.poll_with(s, Client::for_process)
    }

    fn poll_with(
        &mut self,
        s: DialogPickerSettings,
        client_for: impl FnOnce(u32) -> Option<Client>,
    ) -> Option<Dialog> {
        let h = foreground();
        // SAFETY: query only the current Shift modifier for the bypass.
        let shift = unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) } < 0;
        self.seen
            // SAFETY: the window manager validates each borrowed handle.
            .retain(|r| unsafe { IsWindow(Some(handle(*r))).as_bool() });
        let reference = reference(h);
        let candidate = (class(h) == "#32770").then_some(reference);
        let since = self.candidate(candidate, shift, Instant::now())?;
        let (pid, _) = identity(h);
        let client = client_for(pid).filter(|c| c.enabled(s));
        if let Some(client) = client {
            if let Some(d) = Dialog::read(h, client) {
                self.seen.push(reference);
                return (d.allowed(s) && d.front()).then_some(d);
            }
            // A new common dialog is foreground before its child controls finish loading.
            if since.elapsed() < Duration::from_millis(900) {
                return None;
            }
        }
        self.seen.push(reference);
        None
    }
}

#[cfg(test)]
mod tests;
