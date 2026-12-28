// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

use std::io::Write;
use std::path::Path;

use arke_core::folder_handler::ownership;
use arke_platform::windows::{elevation, install_dir, registry::UserRegistry};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MessageBoxW,
};
use windows::core::{PCWSTR, w};

use super::{folders, program, setup};

fn dialog(text: &str, ask: bool) -> bool {
    let body = arke_core::wide(text);
    let flags = if ask {
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING
    } else {
        MB_OK | MB_ICONINFORMATION
    };
    // SAFETY: both strings are terminated and live until the modal dialog returns.
    unsafe { MessageBoxW(None, PCWSTR(body.as_ptr()), w!("Limen 恢复"), flags) == IDYES }
}

fn report(dir: &Path, installed: bool) -> String {
    let state = ownership::inspect(&UserRegistry, &dir.join(program::CURRENT), true);
    let owner = state.map_or("无法确定", |s| {
        if s.foreign != 0 {
            "存在其他登记，保留原状"
        } else if s.ours > 0 {
            "检测到本副本的登记"
        } else {
            "未登记"
        }
    });
    let status = |name| {
        if !dir.join(name).is_file() {
            "缺失"
        } else if program::verified(dir, name) {
            "校验通过"
        } else {
            "未能验证"
        }
    };
    let scope = if installed {
        "已登记的安装位置"
    } else {
        "独立副本，仅检查"
    };
    let accounts = if installed && elevation::same_desktop_admin() {
        install_dir::users::other_profiles(dir).map_or_else(
            || "其他账户的文件夹入口　无法确认".to_owned(),
            |state| {
                format!(
                    "其他账户的文件夹入口　仍依赖 {}，待登录核实 {}",
                    state.active, state.uncertain
                )
            },
        )
    } else {
        "其他账户的文件夹入口　未检查".to_owned()
    };
    format!(
        "Limen {}　{scope}\n主程序　{}\n上个版本　{}\n文件夹入口　{owner}\n{accounts}\n\n此版本未接管 Windows 登录外壳。检查不更改设置、索引和凭据。",
        env!("CARGO_PKG_VERSION"),
        status(program::CURRENT),
        status(program::SAVED)
    )
}

pub(super) fn run() -> Result<(), ()> {
    let me = std::env::current_exe().map_err(|_error| ())?;
    let dir = me.parent().ok_or(())?;
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some(result) = setup::legacy_launcher(&me, &args) {
        return result;
    }
    if args.first().is_some_and(|op| {
        op == "--accept-candidate" || op == "--rollback-candidate" || op == "--restore-missing"
    }) {
        return setup::apply(dir, &args).map_err(|_error| ());
    }
    let installed = install_dir::is_registered(dir)
        && !arke_platform::paths::is_portable()
        && install_dir::setup_allowed(dir);
    if args.len() == 1 && args[0] == "--check-removal" {
        if !installed
            || install_dir::users::other_profiles(dir)
                != Some(install_dir::users::Dependencies::default())
            || folders::previous_active(&UserRegistry, dir)?
            || !program::verified(dir, program::CURRENT)
        {
            return Err(());
        }
        return Ok(());
    }
    if args.len() == 1 && args[0] == "--retire-personal-folders" {
        // Setup must run this as the original desktop user. In particular,
        // never substitute the administrator named in a credential prompt.
        let access = elevation::access_levels();
        if !installed
            || access.desktop.is_none()
            || access.process != access.desktop
            || !program::verified(dir, program::CURRENT)
        {
            return Err(());
        }
        return folders::retire_previous(&UserRegistry, dir);
    }
    let summary = report(dir, installed);
    if args.len() == 1 && args[0] == "--check" {
        return writeln!(std::io::stdout(), "{summary}").map_err(|_error| ());
    }
    if !args.is_empty() {
        return Err(());
    }
    if !installed {
        dialog(&summary, false);
        return Ok(());
    }
    let elevated = elevation::is_elevated();
    let previous = program::can_go_back(dir);
    if elevated && (!program::verified(dir, program::CURRENT) || previous) {
        let reason = if previous {
            "当前程序文件完整。如果更新后无法使用，要退回已校验的上一版吗？"
        } else {
            "要从同目录的已校验副本修复主程序吗？"
        };
        if !dialog(
            &format!(
                "{summary}\n\n请先让所有账户退出 Limen。{reason}\n此操作影响整台电脑，会备份现有程序，保留用户数据并暂停自动重试这个版本。"
            ),
            true,
        ) {
            return Ok(());
        }
        if program::restore(dir, previous).is_ok() {
            dialog("已恢复主程序并复核文件。请正常启动 Limen。", false);
            return Ok(());
        }
        dialog("无法安全恢复。请保留旧文件并使用可信安装包修复。", false);
        return Err(());
    }
    if !elevated
        && (previous
            || (!program::verified(dir, program::CURRENT)
                && program::verified(dir, program::SAVED)))
    {
        dialog(
            "如需修复或退回上一版，请右键此恢复工具，选择“以管理员身份运行”。普通权限仍可恢复当前账户的文件夹入口。",
            false,
        );
    }
    if elevated {
        dialog(
            &format!("{summary}\n\n请以普通权限运行此工具来恢复当前账户的文件夹入口。"),
            false,
        );
        return Ok(());
    }
    recover_user_entries(dir, &summary)
}

fn recover_user_entries(dir: &Path, summary: &str) -> Result<(), ()> {
    if folders::previous_active(&UserRegistry, dir)? {
        if !dialog(
            &format!(
                "{summary}\n\n检测到此账户仍使用旧个人版的文件夹入口。要核对旧备份并交还给 Windows 吗？保留旧配置，不会自动开启 Limen 接管。"
            ),
            true,
        ) {
            return Ok(());
        }
        let restored = folders::retire_previous(&UserRegistry, dir);
        dialog(
            if restored.is_ok() {
                "已交还旧入口。请重新打开文件夹并检查 Win+E。"
            } else {
                "无法完整核对旧版备份。请保留旧数据，确认是否有其他程序已修改入口。"
            },
            false,
        );
        return restored;
    }
    if !dialog(
        &format!(
            "{summary}\n\n请先退出 Limen。要关闭当前账户的文件夹接管，并根据备份还原文件夹和 Win+E 的原有入口吗？"
        ),
        true,
    ) {
        return Ok(());
    }
    let result = arke_platform::paths::settings_file()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .ok_or(())
        .and_then(|profile| folders::restore(&UserRegistry, &profile, &dir.join(program::CURRENT)));
    dialog(
        if result.is_ok() {
            "已还原。请重新打开文件夹并检查 Win+E。"
        } else {
            "未能确认全部入口已还原。请检查备份和其他程序的登记，保留现有数据。"
        },
        false,
    );
    result
}
