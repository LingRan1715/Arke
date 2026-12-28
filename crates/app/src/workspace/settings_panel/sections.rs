// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Each hub scrolls as one column. The scroll handle measures sections, not individual
//! preferences. Offscreen sections keep their last height but build no controls.
use std::ops::Range;

use gpui::{AnyElement, Context, Pixels, Window, div, prelude::*, px};

use super::registry::{self, PAGES, PageId};
use super::{Page, SettingsPanel, page_max_w, page_title, search};
use crate::a11y::A11yExt as _;
use crate::theme;

#[derive(Default)]
pub(super) struct Flow {
    hub: Range<usize>,
    live: Range<usize>,
    jump: bool,
    restore: Option<Pixels>,
    generation: u64,
    hold: Option<usize>,
    pub(super) wheel: super::scroll::Wheel,
}

impl Flow {
    pub(super) fn jump(&mut self) {
        self.wheel.stop();
        self.jump = true;
        self.restore = None;
    }

    pub(super) fn restore(&mut self, offset: Pixels) {
        self.restore = Some(offset);
    }

    #[cfg(test)]
    pub(super) fn start(&self) -> usize {
        self.hub.start
    }
}

pub(super) fn column(compact: bool, content: impl IntoIterator<Item = AnyElement>) -> gpui::Div {
    div()
        .w_full()
        .flex_none()
        .px(if compact {
            theme::s_12()
        } else {
            theme::s_32()
        })
        .pt(theme::s_24())
        .pb(theme::s_16())
        .flex()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(page_max_w())
                .flex()
                .flex_col()
                .gap(theme::s_4())
                .children(content),
        )
}

impl SettingsPanel {
    /// The visible part of a neighbouring panel is a scroll preview. Tab follows
    /// the selected section, then the status bar. F6 still returns to the categories.
    pub(super) fn section_tab(&self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let panel = |window: &Window, cx: &gpui::App| {
            self.flow
                .live
                .clone()
                .find(|&ix| self.section_focus[ix].contains_focused(window, cx))
        };
        let was = panel(window, cx);
        let step = |window: &mut Window, cx: &mut gpui::App| {
            if forward {
                crate::keynav::next(window, cx);
            } else {
                crate::keynav::prev(window, cx);
            }
        };
        step(window, cx);
        if let Some(next) = panel(window, cx)
            && was != Some(next)
            && next != self.category
        {
            if was.is_some() {
                let outside = if forward {
                    &self.hubs_focus
                } else {
                    &self.nav_focus
                };
                window.focus(outside, cx);
            } else if self.flow.live.contains(&self.category) {
                let edge = self.category + usize::from(!forward);
                if self.flow.live.contains(&edge) {
                    window.focus(&self.section_focus[edge], cx);
                    step(window, cx);
                }
            }
        }
        // Header, navigation and footer are fixed. Revealing them in the document
        // would scroll backwards across a section boundary.
        if !self.flow.live.is_empty() && panel(window, cx).is_none() {
            crate::keynav::cancel_reveal();
        }
    }

    pub(super) fn section_offset(&self) -> Option<Pixels> {
        let hub = &self.flow.hub;
        if !hub.contains(&self.category) || self.scroll.children_count() != hub.len() {
            return None;
        }
        let item = self.scroll.bounds_for_item(self.category - hub.start)?;
        Some((item.top() + self.scroll.offset().y - self.scroll.bounds().top()).min(px(0.)))
    }

    pub(super) fn plan_sections(&mut self, cx: &mut Context<Self>) -> bool {
        self.flow.generation = self.flow.generation.wrapping_add(1);
        if self.nav.list.is_some() || !self.search.query(cx).is_empty() {
            self.flow.hub = 0..0;
            self.flow.live = 0..0;
            return false;
        }
        let ix = self.category;
        if !self.flow.hub.contains(&ix) || std::mem::take(&mut self.flow.jump) {
            self.flow.jump = false;
            self.flow.hold = None;
            let hub = PAGES[ix].hub;
            let first = PAGES[..ix]
                .iter()
                .rposition(|p| p.hub != hub)
                .map_or(0, |i| i + 1);
            let end = ix + PAGES[ix..].iter().take_while(|p| p.hub == hub).count();
            self.flow.hub = first..end;
            self.flow.live = ix..ix + 1;
            self.scroll
                .scroll_to_item_at_offset(ix - first, self.flow.restore.take().unwrap_or_default());
        }
        true
    }

    pub(super) fn sections(
        &self,
        p: &Page<'_>,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut items = Vec::with_capacity(self.flow.hub.len());
        let mut popup = self.row_menu_list(p.ui);
        for (index, ix) in self.flow.hub.clone().enumerate() {
            let last = ix + 1 == self.flow.hub.end;
            if !self.flow.live.contains(&ix) {
                let height = self
                    .scroll
                    .bounds_for_item(index)
                    .filter(|_| self.scroll.children_count() == self.flow.hub.len())
                    .map_or_else(|| theme::scaled_px(720.), |b| b.size.height);
                items.push(
                    div()
                        .flex_none()
                        .w_full()
                        .h(height)
                        .when(last, |d| d.min_h(gpui::relative(1.)))
                        .into_any_element(),
                );
                continue;
            }
            let def = &PAGES[ix];
            search::page(ix);
            let cards = registry::draw_page(def.id, p, cx);
            let title = page_title(def);
            let current = ix == self.category;
            let header = div()
                .pb(theme::s_4())
                .flex()
                .items_center()
                .justify_between()
                .gap(theme::s_16())
                .child(
                    div()
                        .id("settings-page-title")
                        .debug_selector(move || {
                            if current {
                                "settings-page-title".to_owned()
                            } else {
                                format!("settings-title-{ix}")
                            }
                        })
                        .a11y(gpui::Role::Heading, title.clone())
                        .aria_level(1)
                        .min_w_0()
                        .map(theme::type_page_title)
                        .child(title),
                )
                .children(self.page_reset(def.id, p.s, cx))
                .into_any_element();
            let group = div()
                .when(last, |d| {
                    d.debug_selector(|| "settings-last-group".to_owned())
                })
                .flex()
                .flex_col()
                .gap(theme::s_8())
                .children(self.reset_note_line(ix, cx))
                .children(cards)
                .children(if ix == self.category {
                    popup.take()
                } else {
                    None
                })
                .into_any_element();
            items.push(
                column(compact, [header, group])
                    .pl(super::rows::pin_gutter())
                    .when(last, |d| {
                        // Keep a short final section directly addressable by the category list.
                        // Its padding scrolls with the cards and is never a fixed footer.
                        d.min_h(gpui::relative(1.))
                            .pb(super::navigation::clearance(!p.s.studio.side_hubs) + theme::s_16())
                    })
                    .id(("studio-section", ix))
                    .on_scroll(cx.listener(Self::wheel))
                    .track_focus(&self.section_focus[ix])
                    .tab_index(0)
                    .tab_stop(false)
                    .a11y(gpui::Role::TabPanel, page_title(def))
                    .debug_selector(move || format!("studio-section-{:?}", def.id))
                    .into_any_element(),
            );
        }
        items
    }

    /// This runs for the wheel, scrollbar, keyboard, and focus/search reveals alike.
    /// Keep an actual visible section fixed when a placeholder *above* it is measured.
    pub(super) fn follow_sections(&mut self, body: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        let hold = self.flow.hold.take();
        let flow = &self.flow;
        let hub = flow.hub.clone();
        let live = flow.live.clone();
        let generation = flow.generation;
        let selected = self.category;
        let view = cx.weak_entity();
        let scroll = self.scroll.clone();
        let margin = theme::scaled_px(160.);
        let above = if flow.wheel.moving_up() {
            margin
        } else {
            -px(2.)
        };
        // Use the offset *after* this frame's wheel advance, and align before the
        // new section paints. Restoring the previous frame's position loses wheel travel.
        let before = scroll.offset().y;
        if let Some(index) = hold
            && let Some(item) = scroll.bounds_for_item(index)
        {
            scroll.scroll_to_item_at_offset(index, item.top() - scroll.bounds().top() + before);
        }
        body.on_children_prepainted(move |_, _, cx| {
            let bounds = scroll.bounds();
            if bounds.size.height <= px(0.) || scroll.children_count() != hub.len() {
                return;
            }
            let offset = scroll.offset().y;
            let shifted = hold.is_some() && offset != before;
            let mut active = hub.start;
            let mut visible = hub.end..hub.start;
            for (index, ix) in hub.clone().enumerate() {
                let Some(item) = scroll.bounds_for_item(index) else {
                    return;
                };
                if item.top() + offset <= bounds.top() + px(2.) {
                    active = ix;
                }
                if item.bottom() + offset > bounds.top() - above
                    && item.top() + offset < bounds.bottom() + margin
                {
                    visible.start = visible.start.min(ix);
                    visible.end = ix + 1;
                }
            }
            if visible.is_empty() || (active == selected && visible == live && !shifted) {
                return;
            }
            // When scrolling upward, keep the already visible heading still while the
            // preceding section grows from an estimate to its measured height.
            let hold = (visible.start < live.start && visible.contains(&live.start))
                .then(|| live.start - hub.start);
            let weak = view.clone();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |this, cx| {
                    if this.flow.generation != generation || this.flow.jump {
                        return;
                    }
                    if shifted {
                        this.flow.wheel.reanchor(offset);
                    }
                    this.flow.live = visible;
                    this.flow.hold = hold;
                    if this.category != active {
                        this.category = active;
                        this.nav.scroll.scroll_to_item(active - this.flow.hub.start);
                        this.watch_index(cx);
                        let uses_access = |ix: usize| {
                            matches!(
                                PAGES[ix].id,
                                PageId::Permissions | PageId::Integration | PageId::Search
                            )
                        };
                        if uses_access(active) && !uses_access(selected) {
                            this.read_access(cx);
                        }
                    }
                    cx.notify();
                });
            });
        })
    }
}
