//! Only opens and drives this test's own dialog. Never target a user's application.
use super::*;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::Win32::{
    System::{
        Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
        Threading::GetCurrentThreadId,
    },
    UI::{
        Shell::{
            Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_DONTADDTORECENT,
            FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog,
            IFileDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
            SIGDN_FILESYSPATH,
        },
        WindowsAndMessaging::{FindWindowW, GetLastActivePopup, PostMessageW, WM_CLOSE},
    },
};
use windows::core::{GUID, Interface, PCWSTR, w};

struct Cleanup(HWND);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let root = self.0;
        if identity(root).0 != std::process::id() {
            return;
        }
        // SAFETY: only dismiss error prompts owned by the test dialog, never accept a prompt.
        let popup = unsafe { GetLastActivePopup(root) };
        if popup != root
            && owner(popup) == Some(reference(root))
            && identity(popup) == identity(root)
        {
            // SAFETY: the popup belongs to the test thread and window above.
            let _ = unsafe { PostMessageW(Some(popup), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
        // SAFETY: only the test's own window is closed.
        let _ = unsafe { PostMessageW(Some(root), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

fn create_dialog(dir: &Path, kind: Kind, multiple: bool, title: &[u16]) -> IFileDialog {
    let class_id = if kind == Kind::Save {
        FileSaveDialog
    } else {
        FileOpenDialog
    };
    let path = arke_core::wide(dir.as_os_str());
    // SAFETY: the calling test owns this COM apartment.
    let dialog: IFileDialog =
        unsafe { CoCreateInstance(&raw const class_id, None, CLSCTX_INPROC_SERVER) }.unwrap();
    let guid = GUID::from_u128(0xace610e8_d018_412b_bd19_12692ce7e901);
    // SAFETY: the local GUID isolates these tests from normal dialog history.
    unsafe { dialog.SetClientGuid(&raw const guid) }.unwrap();
    // SAFETY: the caller provided a NUL-terminated title.
    unsafe { dialog.SetTitle(PCWSTR(title.as_ptr())) }.unwrap();
    // SAFETY: the dialog is live on this thread.
    let mut options = unsafe { dialog.GetOptions() }.unwrap()
        | FOS_FORCEFILESYSTEM
        | FOS_DONTADDTORECENT
        | FOS_NOCHANGEDIR;
    match kind {
        Kind::Folder => options |= FOS_PICKFOLDERS,
        Kind::Files => {
            if multiple {
                options |= FOS_ALLOWMULTISELECT;
            }
            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: w!("All Files"),
                    pszSpec: w!("*.*"),
                },
                COMDLG_FILTERSPEC {
                    pszName: w!("Text"),
                    pszSpec: w!("*.txt"),
                },
            ];
            // SAFETY: the dialog copies the filter array, both strings are static.
            unsafe { dialog.SetFileTypes(&filters) }.unwrap();
        }
        Kind::Save => {
            // SAFETY: constant NUL-terminated name, never actually saved.
            unsafe { dialog.SetFileName(w!("sample.txt")) }.unwrap();
        }
    }
    // SAFETY: options match the class instantiated above.
    unsafe { dialog.SetOptions(options) }.unwrap();
    // SAFETY: path points at the test's NUL-terminated temporary directory.
    let item: IShellItem =
        unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None) }.unwrap();
    // SAFETY: item belongs to the test apartment and outlives this call.
    unsafe { dialog.SetFolder(&item) }.unwrap();
    dialog
}

fn results(dialog: &IFileDialog) -> Vec<PathBuf> {
    let open: IFileOpenDialog = dialog.cast().unwrap();
    // SAFETY: Show succeeded, and the dialog is still alive.
    let items = unsafe { open.GetResults() }.unwrap();
    // SAFETY: items was returned by this dialog.
    let count = unsafe { items.GetCount() }.unwrap();
    (0..count)
        .map(|i| {
            // SAFETY: i is in bounds of the result array.
            let item = unsafe { items.GetItemAt(i) }.unwrap();
            // SAFETY: all results must be filesystem items.
            let name = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.unwrap();
            // SAFETY: the shell returned a NUL-terminated name that we copy before freeing.
            let path = PathBuf::from(OsString::from_wide(unsafe { name.as_wide() }));
            // SAFETY: the shell allocated the name with the COM task allocator.
            unsafe { CoTaskMemFree(Some(name.0.cast())) };
            path
        })
        .collect()
}

fn with_dialog<T: Send + 'static>(
    dir: &Path,
    kind: Kind,
    multiple: bool,
    run: impl FnOnce(HWND) -> T + Send + 'static,
) -> (T, Vec<PathBuf>) {
    let _com = crate::platform::windows::fileops::Com::init().unwrap();
    let title = arke_core::wide(std::ffi::OsStr::new(&format!(
        "Arke dialog test {}",
        std::process::id()
    )));
    let dialog = create_dialog(dir, kind, multiple, &title);
    // SAFETY: query of the calling thread.
    let tid = unsafe { GetCurrentThreadId() };
    let driver = std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(12);
        let hwnd = loop {
            // SAFETY: the lookup uses the test's unique title. Only the creating thread qualifies.
            let seen = unsafe { FindWindowW(w!("#32770"), PCWSTR(title.as_ptr())) };
            if let Ok(h) = seen
                && identity(h) == (std::process::id(), tid)
                && visible(h)
            {
                break h;
            }
            assert!(Instant::now() < until, "test dialog did not appear");
            std::thread::sleep(Duration::from_millis(20));
        };
        let _cleanup = Cleanup(hwnd);
        run(hwnd)
    });
    // SAFETY: test-owned modal call with a driver on a separate thread.
    let result = unsafe { dialog.Show(None) };
    let value = driver.join().unwrap();
    let paths = if result.is_ok() {
        results(&dialog)
    } else {
        Vec::new()
    };
    // SAFETY: only this test client. Cancelled dialogs may have no stored state to clear.
    let _ = unsafe { dialog.ClearClientData() };
    (value, paths)
}

fn wait_dialog(hwnd: HWND) -> Dialog {
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(d) = Dialog::read(hwnd, Client::Codex) {
            assert!(
                d.front() || super::super::take_foreground(hwnd, None),
                "test dialog did not activate"
            );
            return d;
        }
        assert!(Instant::now() < until, "test dialog not ready");
        std::thread::sleep(Duration::from_millis(20));
    }
}

const HOST: &str = "ARKE_TEST_DIALOG_HOST";

#[test]
#[ignore = "child of native_dialog_picker_window"]
fn picker_host_child() {
    if std::env::var_os(HOST).is_none() {
        return;
    }
    let dir = std::env::current_dir().unwrap();
    let file = dir.join("中文 test.txt");
    assert!(file.is_file());
    let ((), chosen) = with_dialog(&dir, Kind::Files, true, |hwnd| {
        let _dialog = wait_dialog(hwnd);
        let deadline = Instant::now() + Duration::from_secs(10);
        while identity(hwnd).0 == std::process::id() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    assert_eq!(chosen, [file]);
}

impl Dialog {
    /// The caller is a second instance of this test executable. Limit the watcher to its PID.
    pub(crate) fn test_source(dir: &Path, request: flume::Sender<Self>) {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "platform::windows::dialog_picker::tests::picker_host_child",
                "--ignored",
                "--nocapture",
            ])
            .current_dir(dir)
            .env(HOST, "1")
            .spawn()
            .unwrap();
        let pid = child.id();
        let mut watcher = Watcher::default();
        let options = DialogPickerSettings {
            enabled: true,
            ..Default::default()
        };
        let deadline = Instant::now() + Duration::from_secs(7);
        while child.try_wait().unwrap().is_none() && Instant::now() < deadline {
            if let Some(d) = watcher.poll_with(options, |p| (p == pid).then_some(Client::Codex)) {
                assert!(
                    watcher
                        .poll_with(options, |p| (p == pid).then_some(Client::Codex))
                        .is_none()
                );
                request.send(d).unwrap();
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        assert!(
            child.wait().unwrap().success(),
            "the native caller did not receive the file"
        );
    }
}

#[test]
fn only_supported_desktop_apps_and_explicit_modes_qualify() {
    let cases = [
        (
            r"C:\Program Files\WindowsApps\OpenAI.Codex_2_x64__test\app\ChatGPT.exe",
            Some(Client::Codex),
        ),
        (
            r"C:\Program Files\WindowsApps\OpenAI.ChatGPT_2_x64__test\app\ChatGPT.exe",
            None,
        ),
        (
            r"C:\Program Files\WindowsApps\OpenAI.Codex_2_x64__test\app\chrome_proxy.exe",
            None,
        ),
        (
            r"C:\Program Files\WindowsApps\OpenAI.Codex_1_x64__test\app\Codex.exe",
            Some(Client::Codex),
        ),
        (r"D:\Local\Programs\Codex\Codex.exe", Some(Client::Codex)),
        (
            r"C:\Google\Chrome\Application\CHROME.EXE",
            Some(Client::Chrome),
        ),
        (
            r"C:\Microsoft\Edge\Application\msedge.exe",
            Some(Client::Edge),
        ),
        (
            r"C:\WindowsApps\OpenAI.Codex_1\app\resources\codex.exe",
            None,
        ),
        (r"C:\Downloads\chrome.exe", None),
        (r"C:\Programs\Codex\codex-helper.exe", None),
        (r"C:\Windows\notepad.exe", None),
        (r"Codex.exe", None),
    ];
    for (path, expected) in cases {
        assert_eq!(Client::from_exe(Path::new(path)), expected, "{path}");
    }
    let mut settings = DialogPickerSettings::default();
    let mut d = Dialog::for_ui_test(Kind::Files);
    assert!(!d.allowed(settings));
    settings.enabled = true;
    assert!(d.allowed(settings));
    d.kind = Kind::Folder;
    assert!(d.allowed(settings));
    d.kind = Kind::Save;
    assert!(!d.allowed(settings));
    settings.save = true;
    d.client = Client::Edge;
    assert!(!d.allowed(settings));
    settings.edge = true;
    assert!(d.allowed(settings));
    assert_eq!(caption_kind("打开(&O)"), Some(Kind::Files));
    assert_eq!(caption_kind("&Select Folder"), Some(Kind::Folder));
    assert_eq!(caption_kind("保存(&S)"), Some(Kind::Save));
    assert_eq!(caption_kind("OK"), None);
    assert_eq!(caption_kind("Delete"), None);
}

#[test]
#[ignore = "read-only identification of an explicitly supplied running Codex desktop process"]
fn installed_codex_is_a_picker_client() {
    let pid = std::env::var("ARKE_TEST_CODEX_DESKTOP_PID")
        .expect("set ARKE_TEST_CODEX_DESKTOP_PID to the desktop process id")
        .parse::<u32>()
        .unwrap();
    assert_eq!(Client::for_process(pid), Some(Client::Codex));
}

#[test]
fn shift_is_remembered_through_startup_and_bypasses_the_same_dialog_only_once() {
    let mut watch = Watcher::default();
    let start = Instant::now();
    let first = Some(WindowRef::from_raw(1));
    let second = Some(WindowRef::from_raw(2));
    let after = |ms| start + Duration::from_millis(ms);
    assert!(watch.candidate(None, true, start).is_none());
    assert!(watch.candidate(first, false, after(120)).is_none());
    assert!(watch.candidate(None, false, after(350)).is_none());
    assert!(watch.candidate(first, false, after(800)).is_none());
    assert_eq!(watch.candidate(second, false, after(950)), Some(after(950)));
    assert_eq!(
        watch.candidate(second, false, after(1000)),
        Some(after(950))
    );
    assert!(watch.candidate(second, true, after(1050)).is_none());
    assert!(watch.candidate(second, false, after(2400)).is_none());
}

#[test]
fn only_unambiguous_local_paths_are_accepted() {
    for bad in [
        r"relative",
        r"C:relative",
        r"\\host\share\folder",
        r"\\?\C:\folder",
        r"\\.\C:\folder",
        r"C:\d\..\f",
        r"C:\f:stream",
        r#"C:\d\a"b"#,
        r"C:\*.txt",
    ] {
        assert!(!local(Path::new(bad)), "{bad}");
    }
    assert_eq!(
        breadcrumb(r"地址: C:\桌面\含 空格"),
        Some(PathBuf::from(r"C:\桌面\含 空格"))
    );
    assert_eq!(breadcrumb(r"Address: \\host\share\C:\trap"), None);
    assert_eq!(breadcrumb("This PC"), None);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.txt");
    std::fs::write(&file, "test").unwrap();
    let sub = dir.path().join("folder");
    std::fs::create_dir(&sub).unwrap();
    let other = sub.join("b.txt");
    std::fs::write(&other, "test").unwrap();
    let files = Dialog::for_ui_test(Kind::Files);
    let folder = Dialog::for_ui_test(Kind::Folder);
    assert!(files.prepare(&[file.clone(), other]).is_none());
    assert!(files.prepare(&[file.clone(), sub.clone()]).is_none());
    assert!(folder.prepare(std::slice::from_ref(&file)).is_none());
    assert!(folder.prepare(&[dir.path().to_path_buf(), sub]).is_none());
    assert!(files.prepare(&vec![file.clone(); 1000]).is_none());
    assert!(files.prepare(std::slice::from_ref(&file)).is_some());
    drop(dir);
    assert!(files.prepare(&[file]).is_none());
}

#[test]
#[ignore = "opens isolated Windows file dialogs"]
fn native_dialog_picker_roundtrip() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = tmp.path().join("测试 资料");
    std::fs::create_dir(&folder).unwrap();
    let file = folder.join("file 试 1.txt");
    std::fs::write(&file, "sample").unwrap();
    let other = folder.join("另一个.txt");
    std::fs::write(&other, "test 2").unwrap();
    for (kind, selected) in [
        (Kind::Files, vec![file.clone()]),
        (Kind::Files, vec![file, other]),
        (Kind::Folder, vec![folder.clone()]),
        (Kind::Save, vec![folder.clone()]),
    ] {
        let sent = selected.clone();
        let (initial, chosen) = with_dialog(tmp.path(), kind, sent.len() > 1, move |hwnd| {
            let dialog = wait_dialog(hwnd);
            assert_eq!(dialog.kind, kind);
            let prepared = dialog.prepare(&sent).unwrap();
            assert!(dialog.deliver(&prepared), "delivery failed for {kind:?}");
            if kind == Kind::Save {
                assert!(dialog.alive());
                assert_eq!(
                    text(handle(dialog.edit)),
                    Some(sent[0].join("sample.txt").display().to_string())
                );
            }
            dialog.folder
        });
        assert_eq!(initial.as_deref(), Some(tmp.path()));
        if kind == Kind::Save {
            assert!(chosen.is_empty());
        } else {
            assert_eq!(chosen, selected);
        }
    }
    assert!(!folder.join("sample.txt").exists());
    let (stale, chosen) = with_dialog(tmp.path(), Kind::Files, false, |hwnd| {
        let d = wait_dialog(hwnd);
        assert!(d.prepare(&[]).is_none());
        assert!(
            d.prepare(&[PathBuf::from(r"\\server\share\unused")])
                .is_none()
        );
        assert_eq!(text(handle(d.edit)), Some(String::new()));
        assert!(d.alive());
        d
    });
    assert!(chosen.is_empty());
    assert!(!stale.alive());
    assert!(!stale.deliver("unavailable"));
}
