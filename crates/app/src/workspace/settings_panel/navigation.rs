// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! One set of pages, with shortcuts to them from the header, rail and related settings.
//! A shortcut reveals the original control; it never creates a second writer or a second input.

use gpui::{AnyElement, ClickEvent, Context, SharedString, Window, div, prelude::*, svg};

use super::registry::{self, Hub, PAGES, Row};
use super::rows::{card, set, text_button};
use super::{Page, SettingsEvent, SettingsPanel, page_title};
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::components::{Button, ButtonVariant, IconButton};
use crate::keynav::KeyStop as _;
use crate::motion;
use crate::settings::Settings;
use crate::settings::studio::SidePanel;
use crate::theme;

fn update_dot() -> gpui::Div {
    div()
        .debug_selector(|| "settings-update-dot".to_owned())
        .absolute()
        .right(theme::s_4())
        .top(theme::s_4())
        .size(theme::s_6())
        .rounded(theme::R_FULL)
        .bg(theme::signal())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Collection {
    Pinned,
    Changed,
}

impl Collection {
    fn keys(self) -> (&'static str, Icon) {
        match self {
            Self::Pinned => ("studio.favorites", Icon::Pin),
            Self::Changed => ("studio.modified", Icon::History),
        }
    }

    fn entries(self, s: &Settings) -> Vec<&'static Row> {
        match self {
            Self::Pinned => s
                .studio
                .pinned
                .iter()
                .filter_map(|key| registry::find(key))
                .fold(Vec::new(), |mut items, row| {
                    if !items.iter().any(|r: &&Row| r.key == row.key) {
                        items.push(row);
                    }
                    items
                }),
            Self::Changed => registry::ROWS
                .iter()
                .filter(|row| {
                    row.modified(s) || (row.key == "menu-order" && registry::custom_order(s))
                })
                .collect(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Location {
    page: usize,
    list: Option<Collection>,
}

/// Remember the visible section and its local offset. Earlier sections can be virtualized.
#[derive(Default)]
pub(super) struct Navigation {
    places: [Option<(usize, gpui::Pixels)>; 4],
    last_list: Option<Collection>,
    selection: motion::Glide<Hub>,
    side_selection: motion::Glide<Hub>,
    pub(super) categories: motion::Glide<Location>,
    pub(super) flyout: motion::Glide<Location>,
    pub(super) flyout_scroll: gpui::ScrollHandle,
    pub(super) list: Option<Collection>,
    pub(super) files: bool,
    opening: SidePanel,
    manual: bool,
    pub(super) scroll: gpui::ScrollHandle,
    pub(super) reveal: std::rc::Rc<std::cell::Cell<Option<&'static str>>>,
    back: Vec<Location>,
    forward: Vec<Location>,
}

impl Navigation {
    fn show_files(mode: SidePanel, width: gpui::Pixels) -> bool {
        match mode {
            SidePanel::Auto => {
                width
                    >= theme::width_for_text(980.)
                        .max(theme::sidebar_width() + theme::width_for_text(710.))
            }
            SidePanel::Expanded => true,
            SidePanel::Collapsed => false,
        }
    }

    pub(super) fn new(opening: SidePanel, width: gpui::Pixels) -> Self {
        Self {
            opening,
            files: Self::show_files(opening, width),
            ..Self::default()
        }
    }

    pub(super) fn can_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    fn toggle_files(&mut self) {
        self.manual = true;
        self.files = !self.files;
    }

    /// Manual toggles last for this visit. An unrelated edit must never hide the sidebar.
    pub(super) fn apply_opening(&mut self, mode: SidePanel, width: gpui::Pixels) -> bool {
        if mode != self.opening {
            self.manual = false;
            self.opening = mode;
        }
        self.resize(width)
    }

    pub(super) fn resize(&mut self, width: gpui::Pixels) -> bool {
        if self.manual {
            return false;
        }
        let files = Self::show_files(self.opening, width);
        std::mem::replace(&mut self.files, files) != files
    }
}

// The bar is painted above the cards. Only the last group reserves scrollable space.
const HUB_HEIGHT: f32 = 48.;
const HUB_BOTTOM: f32 = 19.;
const HUB_BUTTONS: [(Hub, &str, &str, Icon); 4] = [
    (Hub::Common, "Common", "studio.common", Icon::Pin),
    (
        Hub::Settings,
        "Appearance",
        "settings.title",
        Icon::Settings,
    ),
    (
        Hub::Components,
        "ContextMenu",
        "studio.components",
        Icon::ViewGrid,
    ),
    (Hub::Product, "About", "settings.about", Icon::Info),
];

pub(super) fn clearance(floating: bool) -> gpui::Pixels {
    if floating {
        theme::scaled_px(HUB_HEIGHT + HUB_BOTTOM + 8.)
    } else {
        theme::s_16()
    }
}

fn paint_indicator(row: gpui::Bounds<gpui::Pixels>, window: &mut Window) {
    let size = gpui::size(theme::scaled_px(3.), theme::s_16());
    let at = gpui::point(row.left() + gpui::px(1.), row.center().y - size.height / 2.);
    window.paint_quad(
        gpui::fill(
            gpui::Bounds::new(at, size),
            theme::AccentArea::Navigation.color(),
        )
        .corner_radii(size.width / 2.),
    );
}

fn animate_selection() -> bool {
    motion::enabled() && !motion::reduced()
}

// The label, hit target and accessibility selection change immediately. Only the
// row behind them and its leading accent travel, sharing a single animation clock.
pub(super) fn selected_row<K: Clone + PartialEq + 'static>(
    row: gpui::Stateful<gpui::Div>,
    mark: &motion::Glide<K>,
) -> gpui::Stateful<gpui::Div> {
    let look = motion::Look {
        fill: theme::card(),
        line: Some(theme::line()),
        radius: theme::r_8(),
    };
    row.relative()
        .when(animate_selection(), |d| d.child(mark.mark(look)))
        .when(!mark.moving(), |d| {
            d.bg(look.fill).child(
                gpui::canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        window.paint_quad(
                            gpui::outline(bounds, theme::line(), gpui::BorderStyle::Solid)
                                .corner_radii(look.radius),
                        );
                        paint_indicator(bounds, window);
                    },
                )
                .absolute()
                .inset_0(),
            )
        })
}

impl SettingsPanel {
    #[cfg(test)]
    pub(crate) fn dock_glide_for_test(&self) -> Option<gpui::Bounds<gpui::Pixels>> {
        self.nav.selection.moving_from()
    }

    #[cfg(test)]
    pub(crate) fn category_glide_for_test(&self) -> Option<gpui::Bounds<gpui::Pixels>> {
        self.nav.categories.moving_from()
    }

    pub(super) fn rail_layer(&self, flyout: bool) -> Option<AnyElement> {
        let (selection, scroll) = if flyout {
            (&self.nav.flyout, &self.nav.flyout_scroll)
        } else {
            (&self.nav.categories, &self.nav.scroll)
        };
        let key = self.location();
        if !animate_selection() {
            selection.rest(Some(&key));
            return None;
        }
        selection.target(Some(&key));
        let clip = self.nav.list.is_none().then(|| scroll.clone());
        Some(selection.layer_with(clip, paint_indicator))
    }

    pub(super) fn toggle_files(&mut self, cx: &mut Context<Self>) {
        self.nav.toggle_files();
        cx.emit(SettingsEvent::Chrome);
        cx.notify();
    }

    fn location(&self) -> Location {
        Location {
            page: self.category,
            list: self.nav.list,
        }
    }

    pub(super) fn visit(&mut self, page: usize, list: Option<Collection>, cx: &mut Context<Self>) {
        let next = Location { page, list };
        if next != self.location() {
            let prev = self.location();
            if self.nav.back.len() >= 64 {
                self.nav.back.remove(0);
            }
            self.nav.back.push(prev);
            if self.nav.can_forward() {
                self.nav.forward.clear();
                cx.emit(SettingsEvent::Chrome);
            }
        }
        self.arrive(next, cx);
    }

    pub(super) fn traverse(&mut self, forward: bool, cx: &mut Context<Self>) {
        let was = self.location();
        let (source, dest) = if forward {
            (&mut self.nav.forward, &mut self.nav.back)
        } else {
            (&mut self.nav.back, &mut self.nav.forward)
        };
        if let Some(next) = source.pop() {
            dest.push(was);
            self.arrive(next, cx);
            cx.emit(SettingsEvent::Chrome);
        } else if !forward {
            cx.emit(SettingsEvent::Close);
        }
    }

    fn arrive(&mut self, next: Location, cx: &mut Context<Self>) {
        let changed = self.nav.list != next.list;
        if self.nav.list.is_some() != next.list.is_some()
            || (next.list.is_none() && PAGES[next.page].hub != self.active_hub())
        {
            self.nav.categories.rest(None);
            self.nav.flyout.rest(None);
        }
        if self.nav.list.is_none()
            && (next.list.is_some() || PAGES[next.page].hub != self.active_hub())
            && let Some(offset) = self.section_offset()
        {
            self.nav.places[self.active_hub() as usize] = Some((self.category, offset));
        }
        if next.list.is_some() {
            self.nav.last_list = next.list;
        }
        self.nav.list = next.list;
        self.nav.reveal.set(None);
        self.select_category(next.page, changed, cx);
    }

    pub(super) fn jump(&mut self, row: &'static Row, cx: &mut Context<Self>) {
        self.show_category(row.page.ix(), cx);
        if row.key == "accent" {
            self.expanded.remove("accent-fold");
        }
        self.nav.reveal.set(Some(row.key));
        cx.notify();
    }

    pub(super) fn active_hub(&self) -> Hub {
        if self.nav.list.is_some() {
            Hub::Common
        } else {
            PAGES[self.category].hub
        }
    }

    fn open_hub(&mut self, hub: Hub, cx: &mut Context<Self>) {
        if hub == Hub::Common {
            let list = self.nav.last_list.unwrap_or(Collection::Pinned);
            self.visit(self.category, Some(list), cx);
        } else if hub != self.active_hub()
            && let Some((page, offset)) = self.nav.places[hub as usize]
        {
            self.show_category(page, cx);
            self.flow.restore(offset);
        } else if let Some(first) = PAGES.iter().position(|page| page.hub == hub) {
            self.show_category(first, cx);
        }
    }

    pub(super) fn floating_hubs(
        &self,
        files: gpui::Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = window.viewport_size().width;
        // Align to the whole window. When a manually expanded file pane takes more than
        // half the available width, keep the controls inside the settings sheet.
        let available = (width - files * 2.).max(gpui::px(0.));
        let narrow = available < theme::width_for_text(526.);
        let span = if narrow {
            theme::scaled_px(200.)
        } else {
            theme::width_for_text(526.)
        };
        let offset = files.min((width - files - span).max(gpui::px(0.)));
        div()
            .absolute()
            .left(-offset)
            .right(-theme::paper_gap())
            .bottom((theme::scaled_px(HUB_BOTTOM) - theme::paper_gap()).max(gpui::px(0.)))
            .flex()
            .justify_center()
            .child(self.hubs(false, narrow, cx))
            .into_any_element()
    }

    fn hub_container(&self, side: bool, cx: &gpui::App) -> gpui::Stateful<gpui::Div> {
        div()
            .id("settings-hubs")
            .flex()
            .flex_none()
            .items_center()
            .when(side, |d| {
                d.w_full()
                    .flex_col()
                    .px(theme::s_8())
                    .pt(theme::s_8())
                    .gap(theme::s_2())
            })
            .when(!side, |d| {
                let frame = self
                    .workspace
                    .upgrade()
                    .map_or_else(theme::frame, |ws| ws.read(cx).frame_material.color());
                d.debug_selector(|| "settings-dock".to_owned())
                    .block_mouse_except_scroll()
                    .h(theme::scaled_px(HUB_HEIGHT))
                    .gap(theme::s_4())
                    .p(theme::scaled_px(5.))
                    .rounded(theme::scaled_px(9.))
                    .border_1()
                    .border_color(theme::line())
                    .shadow(theme::elev_menu())
                    .bg(theme::navigation_background(frame))
            })
    }

    pub(super) fn hubs(&self, side: bool, narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let current = self.active_hub();
        let (mark, hidden) = if side {
            (&self.nav.side_selection, &self.nav.selection)
        } else {
            (&self.nav.selection, &self.nav.side_selection)
        };
        hidden.rest(None);
        let animate = animate_selection();
        if animate {
            mark.target(Some(&current));
        } else {
            mark.rest(Some(&current));
        }
        self.hub_container(side, cx)
            .relative()
            .a11y(gpui::Role::TabList, t!("studio.hubs"))
            .when(animate && !side, |d| d.child(mark.strip_layer()))
            .when(animate && side, |d| {
                d.child(mark.layer_with(None, paint_indicator))
            })
            .children(HUB_BUTTONS.into_iter().map(|(hub, selector, key, glyph)| {
                let chosen = current == hub;
                let name = page_name(key);
                div()
                    .id(("settings-hub", hub as usize))
                    .debug_selector(move || format!("settings-hub-{selector}"))
                    .a11y(gpui::Role::Tab, name.clone())
                    .aria_selected(chosen)
                    .when(hub == Hub::Common, |d| d.track_focus(&self.hubs_focus))
                    .key_stop_plain()
                    .focus_visible(|d| d.shadow(theme::focus_ring()))
                    .relative()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .when(!side || narrow, gpui::Styled::justify_center)
                    .when(!side, |d| {
                        d.h_full()
                            .min_w(theme::scaled_px(if narrow { 44. } else { 88. }))
                            .px(theme::scaled_px(if narrow { 8. } else { 15. }))
                            .rounded(theme::scaled_px(5.))
                            .when(chosen && animate, |d| {
                                d.child(mark.mark(motion::Look {
                                    fill: theme::navigation_segment(),
                                    line: Some(theme::line()),
                                    radius: theme::scaled_px(5.),
                                }))
                            })
                            .when(chosen && !mark.moving(), |d| {
                                d.bg(theme::navigation_segment())
                                    .shadow(theme::elev_thumb())
                            })
                    })
                    .when(side, |d| {
                        d.h(theme::h_row_side())
                            .w_full()
                            .px(theme::s_12())
                            .rounded(theme::r_8())
                            .when(chosen, |d| selected_row(d, mark))
                    })
                    .gap(theme::s_8())
                    .whitespace_nowrap()
                    .text_color(if chosen {
                        theme::AccentArea::Navigation.color()
                    } else {
                        theme::text_muted()
                    })
                    .when(!chosen, |d| d.hover(|d| d.bg(theme::wash())))
                    .when(
                        hub == Hub::Product && crate::update::UpdateState::has_news(cx),
                        |d| d.child(update_dot()),
                    )
                    .child(
                        svg()
                            .path(glyph.path())
                            .size(theme::icon())
                            .text_color(if chosen {
                                theme::AccentArea::Navigation.color()
                            } else {
                                theme::text_muted()
                            }),
                    )
                    .when(narrow, |d| d.tooltip(super::super::tooltip(name.clone())))
                    .when(!narrow, |d| d.child(name.clone()))
                    .when(chosen, |d| d.font_weight(theme::FW_STRONG))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_hub(hub, cx)))
            }))
            .into_any_element()
    }

    fn header_leading(&self, tiny: bool, cx: &mut Context<Self>) -> AnyElement {
        let icon = |name, glyph, label: &'static str| {
            let title = t!(label).into_owned();
            IconButton::new(name, glyph, title.clone())
                .quiet()
                .key_stop()
                .tooltip(super::super::tooltip(title))
        };
        let lead = div()
            .flex()
            .items_center()
            .gap(theme::s_4())
            .pl(theme::s_12())
            .flex_none()
            .when(!self.nav.files || theme::sidebar_gone(), |d| {
                d.child(crate::brand::sidebar_mark())
            })
            .when(!tiny, |d| {
                d.child(
                    icon("settings-prev", Icon::ArrowLeft, "nav.back")
                        .selector("settings-prev")
                        .on_click(cx.listener(|this, _, _, cx| this.traverse(false, cx))),
                )
                .child(
                    icon("settings-next", Icon::ArrowRight, "nav.forward")
                        .selector("settings-next")
                        .disabled(self.nav.forward.is_empty())
                        .on_click(cx.listener(|this, _, _, cx| this.traverse(true, cx))),
                )
            })
            .child(
                icon("settings-files-toggle", Icon::Sidebar, "cmd.toggle_sidebar")
                    .selector("settings-files-toggle")
                    .selected(self.nav.files)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_files(cx))),
            );
        lead.into_any_element()
    }

    pub(super) fn header(
        &self,
        search: AnyElement,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = window.viewport_size().width;
        let narrow = width < theme::width_for_text(if self.nav.files { 1050. } else { 820. });
        let tiny = width < theme::scaled_px(if self.nav.files { 820. } else { 580. });
        let icon = |name, glyph, label: &'static str| {
            let title = t!(label).into_owned();
            IconButton::new(name, glyph, title.clone())
                .quiet()
                .key_stop()
                .tooltip(super::super::tooltip(title))
        };
        let lead = (!self.nav.files || theme::sidebar_gone() || theme::sidebar_collapsed())
            .then(|| self.header_leading(tiny, cx));
        let right = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(theme::s_2())
            .when(!tiny, |d| {
                d.child(
                    icon("settings-return", Icon::Folder, "studio.files")
                        .selector("settings-return")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close))),
                )
                .when(!narrow, |d| {
                    d.child(
                        icon("settings-pins", Icon::Pin, "studio.favorites")
                            .selected(self.nav.list == Some(Collection::Pinned))
                            .selector("settings-pins")
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.nav.list == Some(Collection::Pinned) {
                                    this.traverse(false, cx);
                                } else {
                                    this.visit(this.category, Some(Collection::Pinned), cx);
                                }
                            })),
                    )
                })
                .child(
                    icon("settings-more", Icon::More, "studio.window_menu").on_click(cx.listener(
                        |this, event: &ClickEvent, window, cx| {
                            let _ = this.workspace.update(cx, |ws, cx| {
                                ws.open_window_menu(event.position(), window, cx);
                            });
                        },
                    )),
                )
            })
            .when(!super::Workspace::tabs_in_title(cx), |d| {
                let ops = self
                    .workspace
                    .upgrade()
                    .map(|ws| ws.read(cx).active_view().clone())
                    .and_then(|view| view.update(cx, |e, cx| e.render_op_center(window, cx)));
                d.children(ops)
            });
        super::Workspace::search_header(
            &self.workspace,
            ["settings-drag", "settings-drag-end"],
            lead,
            Some(search),
            right,
            window,
            cx,
        )
    }

    pub(super) fn collection_tabs(
        &self,
        compact: bool,
        focus: Option<(bool, bool)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (held, ring) = focus.unwrap_or_default();
        let mark = if focus.is_some() {
            &self.nav.categories
        } else {
            &self.nav.flyout
        };
        let s = &crate::settings::SettingsStore::global(cx).read(cx).settings;
        let lists =
            [Collection::Pinned, Collection::Changed].map(|list| (list, list.entries(s).len()));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(theme::s_2())
            .children(lists.map(|(list, count)| {
                let (key, glyph) = list.keys();
                let name = page_name(key);
                let active = self.nav.list == Some(list);
                div()
                    .id(key)
                    .when(focus.is_some() && list == Collection::Changed, |d| {
                        d.debug_selector(|| "studio-changed".to_owned())
                    })
                    .flex()
                    .items_center()
                    .h(theme::h_row_side())
                    .px(theme::s_12())
                    .gap(theme::s_8())
                    .rounded(theme::r_8())
                    .cursor_pointer()
                    .when(focus.is_some(), |d| {
                        d.a11y(gpui::Role::Tab, name.clone())
                            .aria_selected(active)
                            .when(
                                active && held,
                                gpui::StatefulInteractiveElement::aria_active_descendant,
                            )
                    })
                    .when(active && ring, |d| d.shadow(theme::focus_ring()))
                    .when(active, |d| {
                        selected_row(d, mark).font_weight(theme::FW_STRONG)
                    })
                    .when(!active, |d| d.hover(|d| d.bg(theme::wash())))
                    .child(
                        svg()
                            .path(glyph.path())
                            .size(theme::icon())
                            .flex_none()
                            .text_color(if active {
                                theme::AccentArea::Navigation.color()
                            } else {
                                theme::text_muted()
                            }),
                    )
                    .when(!compact, |d| {
                        d.child(div().min_w_0().flex_1().truncate().child(name.clone()))
                            .child(
                                div()
                                    .text_size(theme::fs_12())
                                    .text_color(theme::text_muted())
                                    .child(count.to_string()),
                            )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.visit(this.category, Some(list), cx);
                    }))
            }))
            .into_any_element()
    }

    pub(super) fn collection(
        list: Collection,
        p: &Page<'_>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let title = page_name(list.keys().0);
        let entries = list.entries(p.s);
        let mut content = vec![
            div()
                .id("settings-page-title")
                .a11y(gpui::Role::Heading, title.clone())
                .aria_level(1)
                .map(theme::type_page_title)
                .pb(theme::s_12())
                .child(title)
                .into_any_element(),
        ];
        if entries.is_empty() {
            let empty = match list {
                Collection::Changed => t!("settings.reset_all_none"),
                Collection::Pinned => t!("studio.pin_tip"),
            };
            content.push(
                div()
                    .py(theme::s_12())
                    .text_color(theme::text_muted())
                    .child(empty.into_owned())
                    .into_any_element(),
            );
        }
        for row in entries {
            let page = &PAGES[row.page.ix()];
            let label = page_name(row.title);
            let enabled = row.shown.is_none_or(|visible| visible(p));
            let value = row.value().map(|v| (v.words)(p.s));
            let key = row.key;
            let detail = match value {
                Some(value) => format!("{}   ·   {value}", page_title(page)),
                None => page_title(page).to_string(),
            };
            let mut actions = div()
                .flex()
                .items_center()
                .gap(theme::s_4())
                .child(pin_action(row, p.s))
                .child(
                    IconButton::new(
                        SharedString::from(format!("reveal-{key}")),
                        Icon::ChevronRight,
                        label.clone(),
                    )
                    .quiet()
                    .key_stop()
                    .disabled(!enabled)
                    .selector(format!("jump {key}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.jump(row, cx))),
                );
            if row.modified(p.s) {
                actions = actions.child(super::reset::visible_reset(row));
            }
            content.push(super::rows::surface(card(
                page.icon,
                label,
                Some(detail.into()),
                actions.into_any_element(),
            )));
        }
        content
    }

    pub(super) fn files_link(compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let name = page_name("studio.files");
        if compact {
            return IconButton::new("settings-files", Icon::Folder, name.clone())
                .key_stop()
                .quiet()
                .tooltip(super::super::tooltip(name))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close)))
                .into_any_element();
        }
        Button::new("settings-files", name)
            .icon(Icon::Folder)
            .variant(ButtonVariant::Quiet)
            .key_stop()
            .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close)))
            .into_any_element()
    }
}

fn page_name(key: &'static str) -> SharedString {
    SharedString::from(t!(key).into_owned())
}

pub(super) fn pin_action(row: &'static Row, s: &Settings) -> IconButton {
    let key = row.key;
    let pinned = s.studio.pinned(key);
    let action = if pinned {
        t!("studio.unpin")
    } else {
        t!("studio.pin")
    };
    let name = format!("{} · {}", action, t!(row.title));
    IconButton::new(
        SharedString::from(format!("settings-pin-{key}")),
        Icon::Pin,
        name.clone(),
    )
    .quiet()
    .key_stop()
    .selected(pinned)
    .selector(format!("pin {key}"))
    .tooltip(super::super::tooltip(name))
    .on_click(move |_, _, cx| {
        cx.stop_propagation();
        set(cx, |s| s.studio.toggle_pin(key));
    })
}

pub(super) fn sidebar_modes() -> [(SidePanel, std::borrow::Cow<'static, str>); 3] {
    [
        (SidePanel::Auto, t!("workspaces.auto")),
        (SidePanel::Expanded, t!("sidebar.expand")),
        (SidePanel::Collapsed, t!("sidebar.collapse")),
    ]
}

pub(super) fn file_panel(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Sidebar,
        t!("studio.file_panel"),
        Some(t!("studio.file_panel_tip")),
        super::rows::choice(
            "settings-sidebar",
            &sidebar_modes(),
            p.s.studio.side_panel,
            |s, v| s.studio.side_panel = v,
            p.ui,
        ),
    )
}

pub(super) fn spacing(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Density,
        t!("studio.spacing"),
        None,
        super::colors::mode_options(
            p,
            "settings-spacing",
            8,
            &[
                (true, t!("density.compact")),
                (false, t!("density.standard")),
            ],
            p.s.studio.compact_rows,
            |s, v| s.studio.compact_rows = v,
            t!("studio.spacing"),
        ),
    )
}

pub(super) fn placement(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Sidebar,
        t!("studio.placement"),
        Some(t!("studio.placement_tip")),
        super::colors::mode_options(
            p,
            "main-navigation",
            4,
            &[
                (true, t!("settings.tabs_side")),
                (false, t!("studio.below")),
            ],
            p.s.studio.side_hubs,
            |s, v| s.studio.side_hubs = v,
            t!("studio.placement"),
        ),
    )
}

fn destination(
    p: &Page<'_>,
    id: &'static str,
    row_key: &'static str,
    cx: &mut Context<SettingsPanel>,
) -> AnyElement {
    let Some(row) = registry::find(row_key) else {
        return div().into_any_element();
    };
    let target_page = &PAGES[row.page.ix()];
    let desc = row.value().map(|v| (v.words)(p.s));
    card(
        target_page.icon,
        page_name(row.title),
        desc,
        text_button(
            id,
            page_title(target_page),
            cx.listener(move |this, _, _, cx| this.jump(row, cx)),
        ),
    )
}

pub(super) fn menu_jump(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    destination(p, "goto-menu", "desktop-menu", cx)
}
pub(super) fn background_jump(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    destination(p, "goto-residency", "keep-running", cx)
}
pub(super) fn threshold_jump(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    destination(p, "goto-thresholds", "transfer-stall", cx)
}
pub(super) fn transfer_jump(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    destination(p, "goto-verification", "verify-copies", cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_sidebar_survives_other_setting_changes() {
        let width = gpui::px(940.);
        let mut nav = Navigation::new(SidePanel::Auto, width);
        assert!(!nav.files);
        assert!(nav.resize(theme::width_for_text(1840.)));
        assert!(nav.files);
        assert!(nav.resize(width));
        assert!(!nav.files);
        nav.toggle_files();
        assert!(!nav.apply_opening(SidePanel::Auto, width));
        assert!(nav.files);
        assert!(nav.apply_opening(SidePanel::Collapsed, width));
        assert!(!nav.files);
        assert!(nav.apply_opening(SidePanel::Expanded, width));
        assert!(nav.files);
        assert!(Navigation::new(SidePanel::Auto, theme::width_for_text(1840.)).files);
    }
}
