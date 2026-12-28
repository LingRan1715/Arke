// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Update previews and installed release summaries share a bounded, scrollable dialog.

use arke_notes::{Bump, LANGS, is_highlights_heading, upgrade_heading};
use gpui::{AnyElement, ClickEvent, Context, Div, Pixels, Role, Window, div, prelude::*, svg};

use super::{Block, Mode, WhatsNewEvent, WhatsNewPage, block_text, muted};
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::components::{Dialog, Link};
use crate::theme;
use crate::update::{self, UpdateState};
use crate::whats_new;
use crate::workspace::update_page;

fn version_card(label: String, version: String, accent: bool) -> Div {
    crate::components::Card::frame()
        .flex_1()
        .min_w_0()
        .gap(theme::s_4())
        .px(theme::s_12())
        .py(theme::s_8())
        .when(accent, |d| {
            d.bg(theme::signal_wash())
                .border_color(theme::signal_line())
        })
        .child(muted(label))
        .child(
            div()
                .font_weight(theme::FW_STRONG)
                .when(accent, |d| d.text_color(theme::signal()))
                .child(version),
        )
}

fn comparison(before: Option<&str>, after: &str, preview: bool) -> Div {
    let current = t!("whats_new.current");
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(theme::s_12())
        .when_some(before, |row, version| {
            let label = if preview {
                current.clone()
            } else {
                t!("whats_new.previous")
            };
            row.child(version_card(label.into_owned(), version.to_owned(), false))
                .child(
                    svg()
                        .path(Icon::ArrowRight.path())
                        .size(theme::icon())
                        .text_color(theme::text_muted()),
                )
        })
        .child(version_card(
            if preview {
                t!("whats_new.next_version")
            } else {
                current
            }
            .into_owned(),
            after.to_owned(),
            true,
        ))
}

fn detail(icon: Icon, label: String) -> Div {
    div()
        .flex()
        .items_center()
        .gap(theme::s_4())
        .child(svg().path(icon.path()).size(theme::icon_sm()))
        .child(label)
}

fn details(release: &update::Release, state: &UpdateState, ready: bool) -> Div {
    let from = release
        .exe_url
        .starts_with("https://github.com/LingRan1715/Limen/releases/download/");
    let mut line = div()
        .flex_none()
        .flex()
        .flex_wrap()
        .gap(theme::s_12())
        .text_size(theme::fs_12())
        .text_color(theme::text_muted());
    if release.size > 0 {
        line = line.child(detail(
            Icon::Update,
            format!("{:.1} MB", release.size as f64 / 1_048_576.0),
        ));
    }
    if ready && !release.sig_url.is_empty() {
        line = line.child(
            detail(Icon::Check, t!("whats_new.verified").into_owned()).text_color(theme::signal()),
        );
    }
    if from {
        line = line.child(detail(Icon::Globe, "GitHub".to_owned()));
    }
    if let UpdateState::Canceled(r, _, why) = state
        && r.version == release.version
    {
        line = line.child(
            detail(Icon::Warning, update_page::stopped_text(*why).into_owned())
                .text_color(theme::danger()),
        );
    }
    line
}

fn label(index: usize, title: &str, count: usize) -> Div {
    let text = if count == 0 {
        title.to_owned()
    } else {
        t!(
            "whats_new.group_count",
            heading = title,
            count = arke_core::format::format_count(count)
        )
        .into_owned()
    };
    let color = if LANGS.iter().any(|lang| title == Bump::Major.heading(lang)) {
        theme::danger()
    } else if LANGS.iter().any(|lang| title == upgrade_heading(lang)) {
        theme::warning()
    } else {
        theme::signal()
    };
    div().flex().flex_none().child(
        div()
            .id(("release-group", index))
            .a11y(Role::Heading, text.clone())
            .aria_level(2)
            .px(theme::s_8())
            .py(theme::s_2())
            .rounded(theme::R_FULL)
            .bg(theme::wash())
            .flex()
            .items_center()
            .gap(theme::s_6())
            .font_weight(theme::FW_STRONG)
            .text_size(theme::fs_12())
            .child(div().size(theme::s_6()).rounded(theme::R_FULL).bg(color))
            .child(text),
    )
}

fn note(index: usize, block: &Block, card: bool) -> gpui::Stateful<Div> {
    let text = block_text(block);
    let spoken = text.clone();
    let (title, rest) = match block {
        Block::Item(item) => item
            .trim()
            .strip_prefix("**")
            .and_then(|s| s.split_once("**"))
            .map_or((None, text), |(name, rest)| {
                (
                    Some(whats_new::plain(name)),
                    whats_new::card_text(rest.trim_start_matches([' ', ':', '：'])),
                )
            }),
        _ => (None, text),
    };
    let body = div()
        .flex()
        .flex_col()
        .min_w_0()
        .flex_1()
        .gap(theme::s_4())
        .when_some(title, |d, title| {
            d.child(div().font_weight(theme::FW_STRONG).child(title))
        })
        .when(!rest.is_empty(), |d| d.child(div().child(rest)));
    if card {
        crate::components::Card::frame()
            .flex_1()
            .min_w_0()
            .bg(theme::card())
            .p(theme::s_12())
            .id(("release-item", index))
            .a11y_text(|| spoken)
            .child(body)
    } else {
        div()
            .flex_none()
            .id(("release-item", index))
            .a11y_text(|| spoken)
            .flex()
            .items_start()
            .gap(theme::s_8())
            .when(matches!(block, Block::Item(_)), |d| {
                d.child(div().text_color(theme::signal()).child("•"))
            })
            .child(body)
    }
}

/// Preserve authored headings, order, paragraphs and unclassified lines, including
/// older changelogs. Pair only adjacent feature cards, never an intervening paragraph.
fn notes(blocks: &[Block], wide: bool) -> Div {
    let mut list = div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(theme::s_8())
        .text_size(theme::fs_14());
    if blocks.is_empty() {
        return list.child(muted(t!("whats_new.no_notes").into_owned()));
    }
    let mut index = 0;
    let mut cards = false;
    while let Some(block) = blocks.get(index) {
        index += 1;
        match block {
            Block::Heading(title) => {
                let count = blocks[index..]
                    .iter()
                    .take_while(|b| !matches!(b, Block::Heading(_)))
                    .filter(|b| matches!(b, Block::Item(_)))
                    .count();
                let title = whats_new::plain(title);
                cards = is_highlights_heading(&title)
                    || LANGS.iter().any(|lang| title == Bump::Minor.heading(lang));
                list = list.child(label(index, &title, count).pt(theme::s_6()));
            }
            Block::Item(_) if cards => {
                let mut row = div()
                    .flex()
                    .flex_none()
                    .gap(theme::s_8())
                    .child(note(index, block, true));
                if wide && let Some(next @ Block::Item(_)) = blocks.get(index) {
                    row = row.child(note(index + 1, next, true));
                    index += 1;
                }
                list = list.child(row);
            }
            _ => list = list.child(note(index, block, false)),
        }
    }
    list
}

impl WhatsNewPage {
    fn summary_actions(&self, cx: &Context<Self>) -> Div {
        let preview = matches!(self.mode, Mode::Available(_));
        let more = Link::new("release-history", t!("whats_new.notice_open").into_owned())
            .key_stop()
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WhatsNewEvent::History)));
        let weak = cx.weak_entity();
        let close = update_page::button(
            "release-dismiss",
            if preview {
                t!("whats_new.later")
            } else {
                t!("palette.hint_close")
            },
            !preview,
            move |_, _, cx| {
                let _ = weak.update(cx, |_, cx| cx.emit(WhatsNewEvent::Close));
            },
        );
        div()
            .flex()
            .flex_none()
            .items_center()
            .flex_wrap()
            .gap(theme::s_8())
            .pt(theme::s_12())
            .border_t_1()
            .border_color(theme::line())
            .child(more)
            .child(div().flex_1())
            .children(self.update_action(cx))
            .child(close)
    }

    fn scroll_summary(&self, key: &str, height: Pixels, cx: &mut Context<Self>) {
        let mut pos = self.scroll.offset();
        let end = -self.scroll.max_offset().y;
        pos.y = match key {
            "escape" => {
                cx.stop_propagation();
                cx.emit(WhatsNewEvent::Close);
                return;
            }
            "home" => Pixels::ZERO,
            "end" => end,
            "pageup" => pos.y + height,
            "pagedown" => pos.y - height,
            "up" => pos.y + theme::s_32(),
            "down" => pos.y - theme::s_32(),
            _ => return,
        }
        .clamp(end, Pixels::ZERO);
        self.scroll.set_offset(pos);
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn render_summary(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let available = match &self.mode {
            Mode::Available(r) => Some(r),
            _ => None,
        };
        let before = match &self.mode {
            Mode::Updated { seen } => seen.as_deref(),
            Mode::Available(_) => Some(self.version.as_str()),
            Mode::Browse => None,
        };
        let version = available.map_or(self.version.as_str(), |r| r.version.as_str());
        let state = UpdateState::get(cx);
        let ready = matches!(&state, UpdateState::Ready(r, _) | UpdateState::Canceled(r, ..) if r.version == version);
        let title = if available.is_some() {
            if ready {
                t!("whats_new.ready", version = version)
            } else {
                t!("update.available", version = version)
            }
        } else {
            t!("whats_new.summary", version = version)
        }
        .into_owned();
        let release = self
            .sections
            .iter()
            .find(|s| s.release.version == version)
            .map(|s| &s.release);
        let mut caption =
            update::Version::parse(version).map_or_default(|v| v.channel().label().into_owned());
        if let Some(date) = release.and_then(|r| r.date.as_ref()) {
            caption.push_str("  ·  ");
            caption.push_str(date);
        }
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(theme::s_12())
            .child(crate::brand::release_mark())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(theme::type_dialog_title(div()).child(title.clone()))
                    .child(muted(caption)),
            );
        let viewport = window.viewport_size();
        let height = (viewport.height - theme::s_32()).min(theme::scaled_px(940.));
        let step = (height - theme::scaled_px(210.)).max(theme::s_32());
        let page = div()
            .id("release-body")
            .debug_selector(|| "release-body".to_owned())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme::s_12())
                    .pr(theme::s_8())
                    .pb(theme::s_12())
                    .child(comparison(before, version, available.is_some()))
                    .when_some(available, |d, r| d.child(details(r, &state, ready)))
                    .child(div().flex_none().h(gpui::px(1.)).bg(theme::line()))
                    .child(notes(
                        release.map_or(&[], |r| r.blocks.as_slice()),
                        viewport.width >= theme::scaled_px(610.),
                    ))
                    .when_some(available, |d, _| {
                        let description = match &state {
                            UpdateState::Ready(r, path)
                                if r.version == version && update::needs_admin(path, cx) =>
                            {
                                Some(t!("update.admin_ready").into_owned())
                            }
                            UpdateState::Failed(message) => Some(message.clone()),
                            _ => None,
                        };
                        d.children(description.map(muted))
                    }),
            );
        Dialog::new("release-sheet", title)
            .header(header)
            .debug_selector(|| "release-sheet".to_owned())
            .w(theme::scaled_px(632.))
            .h(height)
            .focus_scope(&self.focus)
            .on_key_down(cx.listener(move |this, e: &gpui::KeyDownEvent, _, cx| {
                this.scroll_summary(&e.keystroke.key, step, cx);
            }))
            .on_dismiss(cx.listener(|_, _, _, cx| cx.emit(WhatsNewEvent::Close)))
            .child(div().flex_1().relative().min_h_0().child(page).child(
                crate::scrollbar::scrollbar(
                    self.scroll.clone(),
                    std::rc::Rc::clone(&self.scroll_drag),
                ),
            ))
            .buttons(self.summary_actions(cx))
            .into_any_element()
    }
}
