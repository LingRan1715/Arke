//! A separate entry point in the real Arke build, with no settings writes, resident pipe,
//! folder takeover, auto-updater, index, tray or startup registration of its own.
use crate::{
    Assets, Services,
    explorer::Explorer,
    instance,
    platform::{SystemShell, windows::desktop as win},
    shell::{ClipboardFiles, Shell},
};
use gpui::{App, AppContext, Context, QuitMode, WindowOptions};
use std::{
    path::PathBuf,
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

static ACTIVE: AtomicBool = AtomicBool::new(false);
pub(crate) fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}
pub(crate) fn requested(args: &[String]) -> bool {
    matches!(
        args.get(1).map(String::as_str),
        Some("--desktop-menu" | "--stop-desktop-menu")
    ) || (args.len() == 1
        && std::env::current_exe().is_ok_and(|p| {
            p.file_stem()
                .is_some_and(|s| s.eq_ignore_ascii_case("ArkeDesktopMenu"))
        }))
}
pub(crate) fn run(args: &[String]) -> ExitCode {
    let stop = args.get(1).is_some_and(|a| a == "--stop-desktop-menu");
    let event = match win::start_or_stop(stop) {
        Ok(Some(event)) => event,
        Ok(None) => {
            if !stop {
                win::info("已关闭 Arke 桌面菜单。桌面右键由 Windows 处理。");
            }
            return ExitCode::SUCCESS;
        }
        Err(_) => return ExitCode::FAILURE,
    };
    if !instance::resident_exists() {
        win::info("请先启动原版 Arke，保持它在后台运行，再开启桌面菜单。");
        return ExitCode::FAILURE;
    }
    let look = crate::settings::desktop_look();
    ACTIVE.store(true, Ordering::Relaxed);
    crate::platform::sys::refresh_ui_settings();
    rust_i18n::set_locale("zh-CN");
    gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            crate::platform::sys::sync_ui_settings(cx);
            let store = crate::settings::SettingsStore::init(None, cx);
            if let Some(look) = look {
                store.update(cx, |s, _| s.settings = look);
            }
            crate::commands::init(&store, cx);
            crate::folder_views::FolderViewStore::init(None, cx);
            crate::search_history::SearchHistory::init(None, cx);
            crate::saved_workspaces::WorkspaceStore::init(None, cx);
            crate::shelf::ShelfStore::init(None, cx);
            let services = Services {
                fs: Arc::new(arke_core::fs::RealFs),
                shell: Arc::new(SystemShell),
                remotes: crate::remote_shell::start(&store, cx),
            };
            let Ok(host) = cx.open_window(
                WindowOptions {
                    show: false,
                    focus: false,
                    titlebar: None,
                    is_movable: false,
                    is_resizable: false,
                    is_minimizable: false,
                    ..Default::default()
                },
                move |window, cx| {
                    crate::workspace::apply_theme(window, cx);
                    cx.new(|cx| {
                        Explorer::new(services, PathBuf::new(), None, Instant::now(), window, cx)
                    })
                },
            ) else {
                cx.quit();
                return;
            };
            let (tx, rx) = flume::bounded(1);
            if !win::install(tx) {
                win::info("无法启动桌面菜单，Windows 原有右键保持不变。");
                cx.quit();
                return;
            }
            let (send, receive) = flume::bounded(1);
            std::thread::spawn(move || {
                while let Ok(click) = rx.recv() {
                    let sel = win::on_sta(|| win::select_at(click));
                    if send.send((click, sel)).is_err() {
                        break;
                    }
                }
            });
            win::ready();
            cx.spawn(async move |cx| {
                while let Ok((click, sel)) = receive.recv_async().await {
                    let mut shown = false;
                    if let Ok(sel) = sel
                        && click.when.elapsed() < Duration::from_millis(900)
                    {
                        let _ = host.update(cx, |this, window, cx| {
                            if let Some(owner) = crate::shell::window_ref(window) {
                                win::show_owner(owner);
                                this.desktop_menu(click.at, sel, window, cx);
                                shown = true;
                            }
                        });
                    }
                    if !shown && click.when.elapsed() < Duration::from_secs(1) {
                        win::native(click.at);
                    }
                    win::ready();
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                let mut misses = 0;
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(400))
                        .await;
                    if instance::resident_exists() {
                        misses = 0;
                    } else {
                        misses += 1;
                    }
                    if win::stopping(event) || misses >= 3 {
                        cx.update(|app| app.quit());
                        break;
                    }
                }
            })
            .detach();
        });
    ExitCode::SUCCESS
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    More,
    Exit,
    Display,
    Personalize,
    Refresh,
    Size(i32),
    Sort(usize),
    Desktop,
    Open,
    Copy,
    Cut,
    Rename,
    Paste,
    NewFolder,
    NewText,
    CopyPath,
    Terminal,
    Properties,
    Reveal,
    ChooseApp,
    VirtualOpen,
    VirtualProperties,
}

pub(crate) fn invoke(
    action: Action,
    at: (i32, i32),
    targets: Vec<(PathBuf, bool)>,
    cx: &mut Context<Explorer>,
) {
    if action == Action::Exit {
        cx.quit();
        return;
    }
    std::thread::spawn(move || {
        if action == Action::More {
            // Let GPUI dismiss its popup before testing the window underneath it.
            std::thread::sleep(Duration::from_millis(75));
            win::native(at);
            return;
        }
        if execute(action, &targets).is_err() {
            win::info("未能完成操作。请核对桌面选择，或按住 Shift 再右键使用 Windows 菜单。");
        }
    });
}

fn send(request: &instance::Request) -> Result<(), ()> {
    if matches!(
        instance::send(request, Duration::from_secs(2)),
        instance::SendOutcome::Delivered
    ) {
        Ok(())
    } else {
        Err(())
    }
}
fn execute(action: Action, targets: &[(PathBuf, bool)]) -> Result<(), ()> {
    use Action as A;
    let dir = win::desktop_path().ok_or(())?;
    let files = || targets.iter().map(|t| t.0.clone()).collect::<Vec<_>>();
    let first = || targets.first().map(|t| &t.0).unwrap_or(&dir);
    match action {
        A::Desktop | A::Open if action == A::Desktop || targets.first().is_some_and(|t| t.1) => {
            let request = instance::Request::Open(instance::OpenRequest {
                path: Some(if action == A::Desktop {
                    dir
                } else {
                    first().clone()
                }),
                bench: None,
                bench_out: None,
                launched_unix_ms: crate::unix_ms_now(),
                page: None,
                new_window: false,
            });
            send(&request)
        }
        A::Open if targets.len() == 1 => SystemShell.open(first(), None).map_err(|_| ()),
        A::Cut | A::Copy if !targets.is_empty() => SystemShell
            .set_clipboard_files(&ClipboardFiles {
                paths: files(),
                cut: action == A::Cut,
            })
            .map(|_| ())
            .map_err(|_| ()),
        A::CopyPath => {
            let paths = if targets.is_empty() {
                vec![dir]
            } else {
                files()
            };
            let text = paths
                .iter()
                .map(|p| format!("\"{}\"", p.display()))
                .collect::<Vec<_>>()
                .join("\r\n");
            SystemShell.set_clipboard_text(&text).map_err(|_| ())
        }
        A::Terminal => SystemShell.open_terminal(first()).map_err(|_| ()),
        A::Properties => send(&instance::Request::Properties(targets.to_vec())),
        A::Reveal => {
            let folder = first().parent().ok_or(())?;
            if !targets.iter().all(|(p, _)| p.parent() == Some(folder)) {
                return Err(());
            }
            let names = targets
                .iter()
                .map(|(p, _)| p.file_name().and_then(|n| n.to_str()))
                .collect::<Option<Vec<_>>>()
                .ok_or(())?;
            let json =
                serde_json::json!({"v":1,"cmd":"open","path":folder,"new_tab":true,"select":names});
            let instance::Asked::Replied(reply) =
                instance::ask(&json.to_string(), Duration::from_secs(2))
            else {
                return Err(());
            };
            if serde_json::from_slice::<serde_json::Value>(&reply)
                .ok()
                .is_some_and(|v| v["ok"] == true)
            {
                Ok(())
            } else {
                Err(())
            }
        }
        A::ChooseApp if matches!(targets, [(_, false)]) => {
            SystemShell.choose_app(first(), None).map_err(|_| ())
        }
        A::NewFolder | A::NewText => new_entry(&dir, action == A::NewFolder),
        _ => win::on_sta(|| win::desktop_action(action, targets)).map_err(|_| ()),
    }
}

fn new_entry(dir: &std::path::Path, folder: bool) -> Result<(), ()> {
    for n in 1..=1000 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let name = if folder {
            format!("新建文件夹{suffix}")
        } else {
            format!("新建文本文档{suffix}.txt")
        };
        let path = dir.join(name);
        let result = if folder {
            std::fs::create_dir(&path)
        } else {
            std::fs::File::create_new(&path).map(drop)
        };
        match result {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(()),
        }
    }
    Err(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_menu_new_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let first = dir.join("新建文本文档.txt");
        std::fs::write(&first, b"keep").unwrap();
        new_entry(dir, false).unwrap();
        assert_eq!(std::fs::read(&first).unwrap(), b"keep");
        assert_eq!(
            std::fs::metadata(dir.join("新建文本文档 (2).txt"))
                .unwrap()
                .len(),
            0
        );
        new_entry(dir, true).unwrap();
        new_entry(dir, true).unwrap();
        assert!(dir.join("新建文件夹").is_dir() && dir.join("新建文件夹 (2)").is_dir());
    }
}
