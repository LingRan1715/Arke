// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › About and updates: the version, the settings file, updates, What's New, the setup
//! guide, reporting a problem, and removing Arke. The page's own state is the update route's box,
//! the report's scrolling and the removal's confirmation.

use std::borrow::Cow;

use gpui::{AnyElement, ClickEvent, Context, div, prelude::*};

use super::rows::{card, readable, row_icon, set, switch, text_button};
use super::{Page, SettingsEvent, SettingsPanel};
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::theme;

/// What Arke is, under its name: a file explorer for Windows, or for Linux.
const TAGLINE: &str = if cfg!(windows) {
    "settings.about_tagline"
} else {
    "settings.about_tagline_linux"
};

pub(super) fn header(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    about_header(p)
}

pub(super) fn automatic(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let control = crate::components::Switch::new("update-auto", p.s.update_auto)
        .key_stop()
        .on_toggle(|_, _, cx| {
            set(cx, |st| st.update_auto ^= true);
            crate::update::auto_changed(cx);
        })
        .into_any_element();
    card(
        Icon::Update,
        t!("update.auto"),
        Some(t!("update.auto_desc")),
        control,
    )
}

pub(super) fn prefetch(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Update,
        t!("studio.prefetch"),
        Some(t!("studio.fetch_help")),
        crate::components::Switch::new("update-download", p.s.update_download)
            .disabled(!p.s.update_auto)
            .key_stop()
            .on_toggle(|_, _, cx| set(cx, |s| s.update_download ^= true))
            .into_any_element(),
    )
}

pub(super) fn idle(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::History,
        t!("studio.idle"),
        Some(t!("studio.idle_help")),
        crate::components::Switch::new("update-idle", p.s.update_idle)
            .disabled(!p.s.update_auto || !p.s.update_download)
            .key_stop()
            .on_toggle(|_, _, cx| set(cx, |s| s.update_idle ^= true))
            .into_any_element(),
    )
}

pub(super) fn notifications(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Tray,
        t!("studio.notice"),
        Some(t!("studio.notice_help")),
        crate::components::Switch::new("update-notifications", p.s.update_notify)
            .disabled(!p.s.update_auto || !p.s.keep_running || !p.s.tray_icon)
            .key_stop()
            .on_toggle(|_, _, cx| set(cx, |s| s.update_notify ^= true))
            .into_any_element(),
    )
}

pub(super) fn channel(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    use crate::build_info::Channel;

    let control = if crate::update::switch_locked(cx) {
        readable(p.s.update_channel().label().into_owned()).into_any_element()
    } else {
        super::rows::choice(
            "update-channel",
            &[
                (false, Channel::Stable.label()),
                (true, Channel::Beta.label()),
            ],
            p.s.limen_beta_updates,
            |s, beta| s.limen_beta_updates = beta,
            p.ui,
        )
    };
    card(
        Icon::Update,
        t!("update.desc_short"),
        Some(t!("channel.help")),
        control,
    )
}

fn link_to(
    id: &'static str,
    key: &'static str,
    label: Cow<'static, str>,
    cx: &mut Context<SettingsPanel>,
) -> AnyElement {
    text_button(
        id,
        label,
        cx.listener(move |panel, _, _, cx| {
            if let Some(row) = super::registry::find(key) {
                panel.jump(row, cx);
            }
        }),
    )
}

fn link_column(icon: Icon, title: Cow<'static, str>, actions: gpui::Div) -> AnyElement {
    let hit = super::search::note(&title, None);
    let heading = div()
        .flex()
        .items_center()
        .gap(theme::s_8())
        .child(super::rows::row_icon(icon, theme::text()))
        .child(
            div()
                .font_weight(theme::FW_STRONG)
                .child(readable(title.into_owned())),
        );
    super::search::light(
        div()
            .p(theme::s_12())
            .flex()
            .flex_col()
            .gap(theme::s_8())
            .child(heading)
            .child(actions),
        hit,
    )
}

fn help(cx: &mut Context<SettingsPanel>) -> AnyElement {
    let actions = div()
        .flex()
        .flex_wrap()
        .gap(theme::s_8())
        .child(link_to(
            "help-guide",
            "setup-guide",
            t!("onboarding.settings_title"),
            cx,
        ))
        .child(link_to(
            "help-shortcuts",
            "shortcuts",
            t!("settings.shortcuts"),
            cx,
        ))
        .when(cfg!(windows), |d| {
            d.child(link_to(
                "help-recovery",
                "recovery-location",
                t!("studio.recovery_app"),
                cx,
            ))
        });
    link_column(Icon::Explorer, t!("studio.help"), actions)
}

pub(super) fn resources(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let local = help(cx);
    let side_by_side =
        p.ui.viewport.width >= theme::width_for_text(if p.panel.nav.files { 1400. } else { 1080. });
    let links = project_links();
    div()
        .flex()
        .when(!side_by_side, gpui::Styled::flex_col)
        .child(
            div()
                .min_w_0()
                .when(side_by_side, gpui::Styled::flex_1)
                .child(local),
        )
        .child(
            div()
                .min_w_0()
                .when(side_by_side, |d| d.flex_1().border_l_1())
                .when(!side_by_side, gpui::Styled::border_t_1)
                .border_color(theme::line())
                .child(links),
        )
        .into_any_element()
}

fn project_links() -> AnyElement {
    let open = super::super::update_page::open_url;
    let actions = div()
        .flex()
        .flex_wrap()
        .gap(theme::s_8())
        .child(text_button(
            "support-source",
            t!("settings.source_code"),
            move |_, _, cx| open(crate::build_info::SOURCE_URL, cx),
        ))
        .when(!crate::build_info::RELEASES_REPO.is_empty(), |d| {
            d.child(text_button(
                "support-versions",
                t!("whats_new.changelog"),
                move |_, _, cx| {
                    open(
                        &format!(
                            "https://github.com/{}/releases",
                            crate::build_info::RELEASES_REPO
                        ),
                        cx,
                    );
                },
            ))
        })
        .child(about_star());
    link_column(Icon::Globe, t!("studio.support"), actions)
}

pub(super) fn licenses(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    div()
        .p(theme::s_16())
        .child(about_legal())
        .into_any_element()
}

pub(super) fn libraries(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::FileExt,
        t!("studio.libraries"),
        None,
        text_button(
            "open-library-notices",
            t!("settings.licenses"),
            |_, _, cx| open_licenses(LicenseFile::Libraries, cx),
        ),
    )
}

pub(super) fn quit(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Close,
        t!("cmd.quit"),
        Some(t!("studio.quit_tip")),
        text_button("quit-limen", t!("cmd.quit"), |_, _, cx| {
            crate::tray::quit(cx);
        }),
    )
}

pub(super) fn settings_file(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    super::rows::row_over(
        Icon::FileExt,
        t!("settings.settings_file"),
        crate::settings::default_path().map(|p| Cow::Owned(p.display().to_string())),
        None,
        div()
            .flex()
            .flex_wrap()
            .gap(theme::s_8())
            .child(text_button(
                "reveal-settings",
                t!("settings.open_folder"),
                cx.listener(|_, _: &ClickEvent, _, cx| {
                    if let Some(path) = crate::settings::default_path() {
                        cx.emit(SettingsEvent::Reveal(path));
                    }
                }),
            ))
            .child(link_to("help-backup", "backup", t!("backup.title"), cx))
            .into_any_element(),
    )
}

pub(super) fn update(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let lit = super::search::note(&t!("update.title"), Some(crate::build_info::RELEASES_REPO));
    let card = div()
        .id("update")
        .debug_selector(|| "update".to_owned())
        .a11y(gpui::Role::Group, t!("update.title"))
        .px(theme::s_16())
        .py(theme::s_12())
        .child(super::super::update_page::update_card(
            p.s,
            p.panel
                .expanded
                .contains(super::super::update_page::ADMIN_INFO),
            p.panel.shell.as_ref(),
            cx,
        ));
    super::search::light(card, lit)
}

pub(super) fn recovery(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Lock,
        t!("studio.recovery_app"),
        Some(t!("limen.recovery")),
        text_button(
            "recovery-location",
            t!("cmd.open_location"),
            cx.listener(|_, _, _, cx| {
                // Reveal the companion if installed. Never execute a recovery operation from Settings.
                cx.spawn(async move |weak, cx| {
                    let path = cx
                        .background_spawn(async {
                            let exe = std::env::current_exe().ok()?;
                            let tool = exe.with_file_name("limen-recovery.exe");
                            Some(if tool.is_file() { tool } else { exe })
                        })
                        .await;
                    if let Some(path) = path {
                        let _ = weak.update(cx, |_, cx| cx.emit(SettingsEvent::Reveal(path)));
                    }
                })
                .detach();
            }),
        ),
    )
}

pub(super) fn local_log(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let log = crate::crashlog::log_path();
    let control =
        crate::components::Button::new("maintenance-log", t!("report.open_log").into_owned())
            .in_row()
            .key_stop()
            .disabled(log.is_none())
            .on_click(cx.listener(move |_, _, _, cx| {
                if let Some(path) = log {
                    cx.emit(SettingsEvent::Reveal(path.to_path_buf()));
                }
            }));
    card(
        Icon::FileExt,
        t!("studio.local_log"),
        Some(t!("studio.log_note")),
        control.into_any_element(),
    )
}

/// Installed release notes and history stay independent of the selected channel.
pub(super) fn whats_new(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let title = t!("whats_new.link");
    let lit = super::search::note(&title, None);
    let line = div()
        .min_h(super::rows::card_min_h())
        .px(theme::s_16())
        .py(theme::s_12())
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme::s_16())
        .child(row_icon(Icon::History, theme::text_muted()))
        .child(
            crate::components::Link::new(
                "whats-new-current",
                t!("whats_new.current_notes").into_owned(),
            )
            .key_stop()
            .text_size(theme::fs_13())
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                cx.emit(SettingsEvent::WhatsNew(
                    super::super::whats_new_page::Mode::Updated { seen: None },
                ));
            })),
        )
        .child(
            crate::components::Link::new("whats-new-show", title.into_owned())
                .key_stop()
                .text_size(theme::fs_13())
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                    cx.emit(SettingsEvent::WhatsNew(
                        super::super::whats_new_page::Mode::Browse,
                    ));
                })),
        );
    super::search::light(line, lit)
}

pub(super) fn setup_guide(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Explorer,
        t!("onboarding.settings_title"),
        Some(t!("onboarding.settings_desc")),
        text_button(
            "setup-guide-open",
            t!("onboarding.settings_open"),
            cx.listener(|_, _: &ClickEvent, window, cx| {
                // Closing it puts the focus back on this button (#322).
                super::super::welcome::open_guide(window.focused(cx), window, cx);
            }),
        ),
    )
}

pub(super) fn whats_new_auto(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Update,
        t!("whats_new.auto"),
        Some(t!("whats_new.auto_desc")),
        switch("whats-new-auto", p.s.whats_new_auto, |st| {
            st.whats_new_auto = !st.whats_new_auto;
        }),
    )
}

pub(super) fn report(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let page = p.panel;
    super::super::report_page::report_card(
        page.expanded.contains("report"),
        &page.report_scroll,
        &page.report_scrollbar,
        cx,
    )
}

/// "Remove Arke from this PC", only drawn on Windows and in a copy that isn't portable
/// (`registry.rs`).
pub(super) fn uninstall(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    #[cfg(windows)]
    {
        super::super::uninstall_page::uninstall_card(cx)
    }
    #[cfg(not(windows))]
    {
        let _ = cx;
        div().into_any_element()
    }
}

/// About header: the app mark, the name and the version. The only place the version is shown.
fn about_header(p: &Page<'_>) -> AnyElement {
    let compact =
        p.ui.viewport.width < theme::width_for_text(if p.panel.nav.files { 1150. } else { 860. });
    div()
        .when(compact, gpui::Styled::flex_col)
        .p(theme::s_24())
        .flex()
        .items_center()
        .gap(theme::s_16())
        .child(crate::brand::about_mark())
        .child(
            // As wide as the window leaves: the license line goes onto more lines past that.
            div()
                .debug_selector(|| "about-text".to_owned())
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(theme::s_2())
                .child(
                    div()
                        .text_size(theme::fs_20())
                        .font_weight(theme::FW_STRONG)
                        .child(readable(t!("settings.fork_title").into_owned())),
                )
                .child(
                    div()
                        .text_size(theme::fs_13())
                        .child(readable(t!(TAGLINE).into_owned())),
                )
                .child(
                    div()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(t!("settings.fork_credit").into_owned()),
                )
                .child(
                    div()
                        .text_size(theme::fs_13())
                        .text_color(theme::text_muted())
                        .child(readable(
                            t!(
                                "settings.version_line",
                                version = crate::build_info::describe()
                            )
                            .into_owned(),
                        )),
                )
                .child(
                    div()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(readable(p.panel.access.product_line())),
                ),
        )
        .into_any_element()
}

/// This opens the personal fork in the browser and changes no settings.
fn about_star() -> AnyElement {
    text_button("about-star", t!("settings.star_on_github"), |_, _, cx| {
        super::super::update_page::open_url(crate::build_info::SOURCE_URL, cx);
    })
}

/// The copyright and the license line under the version, with links to the source code and the
/// license texts: the "Appropriate Legal Notices" of the AGPL.
fn about_legal() -> AnyElement {
    div()
        .pt(theme::s_4())
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(theme::s_12())
        .text_size(theme::fs_12())
        .text_color(theme::text_muted())
        .child(
            div()
                .debug_selector(|| "about-copyright".to_owned())
                .w_full()
                .child(readable(crate::build_info::COPYRIGHT)),
        )
        .child(
            div()
                .debug_selector(|| "about-legal".to_owned())
                .max_w_full()
                .child(readable(t!("settings.about_legal").into_owned())),
        )
        .child(
            crate::components::Link::new("about-source", t!("settings.source_code").into_owned())
                .key_stop()
                .on_click(|_, _, cx| {
                    super::super::update_page::open_url(crate::build_info::SOURCE_URL, cx);
                }),
        )
        .child(
            crate::components::Link::new("about-licenses", t!("settings.licenses").into_owned())
                .key_stop()
                .on_click(|_, _, cx| open_licenses(LicenseFile::All, cx)),
        )
        .into_any_element()
}

enum LicenseFile {
    All,
    Libraries,
}

/// Build the requested document from embedded notices off the UI thread.
fn open_licenses(which: LicenseFile, cx: &mut gpui::App) {
    let written = cx.background_spawn(async move {
        let dir = crate::paths::local_dir()?;
        let (path, contents) = match which {
            LicenseFile::All => (dir.join("LICENSES.txt"), crate::build_info::licenses_text()),
            LicenseFile::Libraries => (
                dir.join("THIRD_PARTY_LICENSES.txt"),
                crate::build_info::third_party_text(),
            ),
        };
        let written = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, contents));
        if let Err(err) = written {
            log::warn!("writing {}: {err}", path.display());
            return None;
        }
        // Windows' own way needs no window's thread.
        #[cfg(windows)]
        let _ = std::process::Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(&path)
            .spawn();
        Some(path)
    });
    #[cfg(windows)]
    written.detach();
    #[cfg(not(windows))]
    cx.spawn(async move |cx| {
        if let Some(path) = written.await {
            cx.update(|cx| cx.open_with_system(&path));
        }
    })
    .detach();
}
