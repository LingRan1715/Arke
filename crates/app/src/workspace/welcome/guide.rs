// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Only the controls edited by this page are committed. Changes made in another
//! window in the meantime, including favorites and per-directory views, survive.
use std::borrow::Cow;
use std::rc::Rc;

use gpui::{AnyElement, ClickEvent, Context, Focusable, Window, div, prelude::*, px};

use super::{
    Connect, Group, Item, Settings, Takeover, WelcomeEvent, WelcomePage, connect_checks, heading,
    labelled, line, on_off, panel, picks, theme, theme_name,
};
use crate::components::{Button, ButtonSize, ButtonVariant};
use crate::explorer::{IconSize, ViewMode, scope::Scope};
use crate::settings::{Language, Material, StartLocation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Welcome,
    Habits,
    Browse,
    Startup,
    Desktop,
    Permissions,
    Search,
    Review,
}

impl Step {
    const ALL: [Self; 8] = [
        Self::Welcome,
        Self::Habits,
        Self::Browse,
        Self::Startup,
        Self::Desktop,
        Self::Permissions,
        Self::Search,
        Self::Review,
    ];

    pub(super) fn title(self) -> Cow<'static, str> {
        match self {
            Self::Welcome => t!("onboarding.welcome"),
            Self::Habits => t!("limen.habits"),
            Self::Browse => t!("settings.page_browsing"),
            Self::Startup => t!("settings.group_startup"),
            Self::Desktop => t!("limen.desktop"),
            Self::Permissions => t!("limen.access"),
            Self::Search => t!("limen.search"),
            Self::Review => t!("limen.review"),
        }
    }

    pub(super) fn note(self, portable: bool) -> Cow<'static, str> {
        match self {
            Self::Welcome | Self::Habits => t!("limen.draft"),
            Self::Browse => t!("limen.folder_views"),
            Self::Startup => t!("settings.keep_running_desc"),
            Self::Desktop => t!("limen.desktop_note"),
            Self::Permissions if portable => t!("limen.portable"),
            Self::Permissions => t!("limen.access_note"),
            Self::Search => t!("limen.secure_update"),
            Self::Review => t!("limen.review_note"),
        }
    }
}

pub(super) struct Draft {
    before: Settings,
    pub(super) values: Settings,
    portable: bool,
    // Choosing even the original value in a later step overrides a preset.
    overridden: Vec<Item>,
}

impl Draft {
    pub(super) fn new(settings: Settings, portable: bool) -> Self {
        Self {
            before: settings.clone(),
            values: settings,
            portable,
            overridden: Vec::new(),
        }
    }

    pub(super) fn uses_current_theme(&self) -> bool {
        self.values.theme == self.before.theme && self.values.dark_shade == self.before.dark_shade
    }

    pub(super) fn material_preview(&self) -> Option<Material> {
        (self.values.material != self.before.material).then_some(self.values.material)
    }

    fn choose(&mut self, item: Item) {
        self.overridden
            .retain(|old| std::mem::discriminant(old) != std::mem::discriminant(&item));
        self.overridden.push(item);
        item.apply(&mut self.values);
    }

    pub(super) fn overrides(&self, item: Item) -> bool {
        self.overridden
            .iter()
            .any(|i| std::mem::discriminant(i) == std::mem::discriminant(&item))
    }

    // No machine service or login shell is installed by applying this draft.
    pub(super) fn apply(&self, s: &mut Settings, connect: Option<Connect>) {
        let d = &self.values;
        macro_rules! merge {
            ($($key:ident),+ $(,)?) => { $(if self.before.$key != d.$key {
                s.$key = d.$key.clone();
            })+ };
        }
        merge!(
            theme,
            dark_shade,
            language,
            material,
            density,
            file_icons,
            tab_layout,
            default_icon_size,
            tray_icon,
            single_window,
            search_default,
            search_skip_build_dirs,
            global_search,
            search_network_auto,
            update_auto,
            update_route
        );
        for item in &self.overridden {
            item.apply(s);
        }
        if self.portable {
            if let Some(c) = connect {
                s.keep_running = c.keep_running;
            }
            return;
        }
        if let Some(c) = connect {
            c.merge(&self.before, s);
        }
        merge!(external_location);
        s.other.remove("limen_previous_connections");
        if self.before.desktop_menu != d.desktop_menu {
            s.desktop_menu = d.desktop_menu;
            s.keep_running |= d.desktop_menu;
        }
    }

    pub(super) fn changes(&self, s: &Settings) -> Vec<String> {
        let mut changes = vec![];
        let d = &self.values;
        let mut record = |name: Cow<'static, str>, value: Cow<'static, str>| {
            changes.push(t!("welcome.will_setting", name = name, value = value).into_owned());
        };
        if d.theme != s.theme || d.dark_shade != s.dark_shade {
            record(t!("settings.theme"), theme_name(d));
        }
        if d.language != s.language {
            record(t!("settings.language"), language(d.language));
        }
        if d.material != s.material {
            record(t!("settings.material"), material(d.material));
        }
        if d.density != s.density {
            record(t!("settings.list_density"), super::density_name(d.density));
        }
        if d.file_icons != s.file_icons {
            record(
                t!("settings.file_icons"),
                super::icon_set_name(d.file_icons),
            );
        }
        if d.tab_layout != s.tab_layout {
            record(t!("settings.tabs"), super::tabs_name(d.tab_layout));
        }
        if d.default_icon_size != s.default_icon_size {
            record(t!("view.icon_size"), d.default_icon_size.label());
        }
        for item in &self.overridden {
            if !item.is_set(s) {
                record(item.name(), item.value());
            }
        }
        if d.search_default != s.search_default {
            record(t!("settings.search_default"), d.search_default.label());
        }
        for (label, old, new) in [
            (t!("settings.tray"), s.tray_icon, d.tray_icon),
            (
                t!("settings.single_window"),
                s.single_window,
                d.single_window,
            ),
            (t!("settings.desktop_menu"), s.desktop_menu, d.desktop_menu),
            (
                t!("limen.external_location"),
                s.external_location,
                d.external_location,
            ),
            (
                t!("settings.global_search"),
                s.global_search,
                d.global_search,
            ),
            (
                t!("settings.skip_build_dirs"),
                s.search_skip_build_dirs,
                d.search_skip_build_dirs,
            ),
            (
                t!("settings.search_network_auto"),
                s.search_network_auto,
                d.search_network_auto,
            ),
            (t!("update.auto"), s.update_auto, d.update_auto),
        ] {
            if old != new {
                record(label, on_off(new));
            }
        }
        if d.update_route != s.update_route {
            // Never repeat an endpoint in the summary or its accessibility label.
            let value = if s.update_route.is_empty() || d.update_route.is_empty() {
                on_off(!d.update_route.is_empty())
            } else {
                t!("limen.route_replaced")
            };
            record(t!("update.route"), value);
        }
        changes
    }
}

fn language(lang: Language) -> Cow<'static, str> {
    match lang {
        Language::System => t!("settings.language_system"),
        Language::Is(value) => Cow::Borrowed(value.native),
    }
}

fn material(value: crate::settings::Material) -> Cow<'static, str> {
    use crate::settings::Material;
    match value {
        Material::Mica => t!("material.mica"),
        Material::MicaAlt => t!("material.mica_alt"),
        Material::Acrylic => t!("material.acrylic"),
        Material::Solid => t!("material.solid"),
    }
}

fn hint(id: &'static str, message: impl Into<String>) -> AnyElement {
    line(id, message.into())
        .text_color(theme::text_muted())
        .text_size(theme::fs_12())
        .into_any_element()
}

impl WelcomePage {
    pub(super) fn go(&mut self, step: Step, cx: &mut Context<Self>) {
        self.step = step;
        if step == Step::Permissions {
            self.access.refresh(cx, |page| &mut page.access);
        }
        self.scroll.scroll_to_top_of_item(0);
        cx.notify();
    }

    pub(super) fn advance(&mut self, cx: &mut Context<Self>) {
        if self.step == Step::Search
            && crate::update_route::Route::parse(&self.draft.values.update_route).is_err()
        {
            return;
        }
        if let Some(&step) = Step::ALL.get(self.step as usize + 1) {
            self.go(step, cx);
        }
    }

    pub(super) fn navigation(&self, cx: &Context<Self>) -> AnyElement {
        let finish = self.step == Step::Review;
        let number = self.step as usize + 1;
        let next = Button::new(
            if finish {
                "welcome-start"
            } else {
                "welcome-next"
            },
            if finish {
                t!("welcome.start")
            } else {
                t!("limen.next")
            }
            .into_owned(),
        )
        .variant(ButtonVariant::Primary)
        .size(ButtonSize::Regular)
        .key_stop()
        .track_focus(&self.start)
        .on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
            let more = page.step != Step::Review;
            page.start(cx);
            if more {
                window.focus(&page.start, cx);
            }
        }));
        let back = Button::new("welcome-back", t!("limen.back").into_owned())
            .variant(ButtonVariant::Standard)
            .size(ButtonSize::Regular)
            .key_stop()
            .on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
                page.go(Step::ALL[(page.step as usize).saturating_sub(1)], cx);
                window.focus(&page.start, cx);
            }));
        let skip = Button::new("welcome-skip", t!("limen.skip").into_owned())
            .variant(ButtonVariant::Standard)
            .size(ButtonSize::Regular)
            .key_stop()
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WelcomeEvent::Close)));
        let progress =
            div()
                .flex()
                .items_center()
                .gap(theme::s_4())
                .children(Step::ALL.iter().map(|&step| {
                    let picked = step == self.step;
                    div()
                        .rounded(theme::R_FULL)
                        .h(px(5.))
                        .w(px(if picked { 16. } else { 5. }))
                        .bg(if picked {
                            theme::signal()
                        } else {
                            theme::line_strong()
                        })
                }));
        div()
            .flex_none()
            .border_t_1()
            .border_color(theme::line())
            .flex()
            .justify_center()
            .px(theme::s_12())
            .py(theme::s_12())
            .child(
                div()
                    .w_full()
                    .max_w(px(760.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(theme::s_8())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .gap(theme::s_8())
                            .child(
                                line("welcome-progress", format!("{number} / 8"))
                                    .text_size(theme::fs_12()),
                            )
                            .child(progress),
                    )
                    .child(skip)
                    .when(number > 1, |d| d.child(back))
                    .child(next),
            )
            .into_any_element()
    }

    fn check(
        cx: &Context<Self>,
        id: &'static str,
        text: Cow<'static, str>,
        value: bool,
        change: impl Fn(&mut Draft) + 'static,
    ) -> AnyElement {
        let page = cx.weak_entity();
        super::super::report_page::check_row(id, text, value, move |cx| {
            let _ = page.update(cx, |p, cx| {
                change(&mut p.draft);
                cx.notify();
            });
        })
    }

    fn choices<T: Copy + PartialEq + 'static>(
        &self,
        key: (&'static str, Group, Cow<'static, str>),
        options: &[(T, Cow<'static, str>)],
        chosen: T,
        select: fn(&mut Self, T),
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let (id, group, title) = key;
        let (focus, (focused, keyboard)) = self.held(group, window);
        let values: Vec<T> = options.iter().map(|x| x.0).collect();
        let callbacks = picks(&cx.weak_entity(), &values, select);
        let tiles = options
            .iter()
            .enumerate()
            .map(|(ix, (value, name))| {
                let selected = *value == chosen;
                panel::tile_with(
                    (id, ix),
                    name.to_string(),
                    selected,
                    (134., 1.),
                    div().into_any_element(),
                    (focused && selected, keyboard && selected),
                    Rc::clone(&callbacks[ix]),
                )
            })
            .collect();
        let radio = panel::radio_group_with(
            id,
            title.clone(),
            &focus,
            callbacks,
            values.iter().position(|v| v == &chosen),
            tiles,
        );
        labelled(title, radio).into_any_element()
    }

    fn language_picker(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let selected = self.draft.values.language;
        let label = format!("{}  ·  {}", t!("settings.language"), language(selected));
        let toggle = Button::new("guide-language", label)
            .size(ButtonSize::Regular)
            .key_stop()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.language_open = !this.language_open;
                cx.notify();
            }));
        let mut row = div()
            .flex()
            .flex_col()
            .gap(theme::s_8())
            .child(div().flex().child(toggle));
        if self.language_open {
            row = row.child(self.choices(
                ("guide-lang", Group::Language, t!("settings.language")),
                &panel::language_options(),
                selected,
                |page, lang| page.draft.values.language = lang,
                window,
                cx,
            ));
        }
        row.into_any_element()
    }

    fn browse(&self, d: &Settings, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let (view, hidden, extensions) = (d.default_view, d.show_hidden, d.show_extensions);
        let views = [
            ViewMode::Details,
            ViewMode::Icons,
            ViewMode::List,
            ViewMode::Columns,
            ViewMode::Photos,
        ]
        .map(|v| (v, Item::View(v).value()));
        let mut sizes = vec![
            IconSize::SMALL,
            IconSize::MEDIUM,
            IconSize::LARGE,
            IconSize::EXTRA_LARGE,
        ];
        if !sizes.contains(&d.default_icon_size) {
            sizes.push(d.default_icon_size);
        }
        let sizes: Vec<_> = sizes.into_iter().map(|v| (v, v.label())).collect();
        vec![
            self.choices(
                ("guide-view", Group::View, t!("settings.default_view")),
                &views,
                view,
                |page, v| page.draft.choose(Item::View(v)),
                window,
                cx,
            ),
            self.choices(
                ("guide-size", Group::Size, t!("view.icon_size")),
                &sizes,
                d.default_icon_size,
                |page, v| page.draft.values.default_icon_size = v,
                window,
                cx,
            ),
            self.browse_section(d, window, cx),
            div()
                .flex()
                .flex_wrap()
                .gap(theme::s_8())
                .children(
                    [
                        Self::check(
                            cx,
                            "guide-extensions",
                            t!("settings.show_extensions"),
                            extensions,
                            move |draft| draft.choose(Item::ShowExtensions(!extensions)),
                        ),
                        Self::check(
                            cx,
                            "guide-hidden",
                            t!("settings.show_hidden"),
                            hidden,
                            move |draft| draft.choose(Item::ShowHidden(!hidden)),
                        ),
                    ]
                    .into_iter()
                    .map(|item| {
                        div()
                            .flex_basis(theme::width_for_text(240.))
                            .flex_grow(1.)
                            .min_w_0()
                            .child(item)
                    }),
                )
                .into_any_element(),
        ]
    }

    fn startup(&self, d: &Settings, cx: &Context<Self>) -> Vec<AnyElement> {
        let restore = d.start_location == StartLocation::LastSession;
        let connect = self.connect_now(d);
        let mut rows = vec![
            connect_checks(
                connect,
                d.desktop_menu,
                self.draft.portable,
                &cx.weak_entity(),
            ),
            Self::check(
                cx,
                "guide-tray",
                t!("settings.tray"),
                d.tray_icon,
                |draft| draft.values.tray_icon ^= true,
            ),
            Self::check(
                cx,
                "guide-window",
                t!("settings.single_window"),
                d.single_window,
                |draft| draft.values.single_window ^= true,
            ),
            Self::check(
                cx,
                "guide-session",
                t!("settings.start_session"),
                restore,
                move |draft| {
                    let fallback = match draft.before.start_location {
                        StartLocation::LastSession => StartLocation::Home,
                        old => old,
                    };
                    draft.choose(Item::Start(if restore {
                        fallback
                    } else {
                        StartLocation::LastSession
                    }));
                },
            ),
        ];
        if self.draft.portable {
            rows.push(hint("guide-portable", t!("limen.portable")));
        }
        rows
    }

    fn desktop(&self, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        if self.draft.portable {
            return vec![hint("guide-portable", t!("limen.portable"))];
        }
        let d = &self.draft.values;
        let mut rows = vec![self.connect_section(d, window, cx)];
        if cfg!(windows) {
            rows.push(Self::check(
                cx,
                "guide-location",
                t!("limen.external_location"),
                d.external_location,
                |draft| draft.values.external_location ^= true,
            ));
            rows.push(hint("guide-location-note", t!("limen.external_note")));
            rows.push(Self::check(
                cx,
                "guide-desktop",
                t!("settings.desktop_menu"),
                d.desktop_menu,
                |draft| draft.values.desktop_menu ^= true,
            ));
            rows.push(hint("guide-shift", t!("settings.desktop_menu_desc")));
            if let Some(old) = self.previous_connections() {
                rows.push(Self::previous_button(old, cx));
            }
        }
        if self.connect_now(d).background() || d.desktop_menu {
            rows.push(hint(
                "guide-will-reside",
                t!("onboarding.background_needed"),
            ));
        }
        rows
    }

    fn previous_connections(&self) -> Option<(Connect, bool)> {
        let previous = self
            .draft
            .before
            .other
            .get("limen_previous_connections")?
            .as_object()?;
        let enabled = |name: &str| {
            previous
                .get(name)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
        };
        let mut connect = self.connect_now(&self.draft.values);
        connect.takeover = match (enabled("open_folders_in_arke"), enabled("win_e_opens_arke")) {
            (false, _) => Takeover::Off,
            (true, true) => Takeover::FoldersAndWinE,
            (true, false) => Takeover::Folders,
        };
        connect.autostart = enabled("autostart");
        connect.keep_running = enabled("keep_running") || enabled("desktop_menu");
        Some((connect, enabled("desktop_menu")))
    }

    fn previous_button((connect, desktop): (Connect, bool), cx: &Context<Self>) -> AnyElement {
        let label = format!(
            "{}  ·  {}  ·  {} {}  ·  {} {}",
            t!("limen.previous"),
            super::takeover_title(connect.takeover),
            t!("settings.desktop_menu"),
            on_off(desktop),
            t!(panel::AUTOSTART_TITLE),
            on_off(connect.autostart)
        );
        let button = Button::new("guide-previous", t!("limen.preview_previous").into_owned())
            .size(ButtonSize::Regular)
            .key_stop()
            .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                page.connect = Some(connect);
                page.draft.values.desktop_menu = desktop;
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .gap(theme::s_8())
            .child(hint("guide-previous-note", label))
            .child(div().flex().child(button))
            .into_any_element()
    }

    fn search(&self, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let d = &self.draft.values;
        let scopes =
            [Scope::Here, Scope::Subfolders, Scope::Computer].map(|scope| (scope, scope.label()));
        let field = &self.route;
        let focused = field.focus_handle(cx).is_focused(window);
        vec![
            self.choices(
                ("guide-scope", Group::Scope, t!("settings.search_default")),
                &scopes,
                d.search_default,
                |page, scope| page.draft.values.search_default = scope,
                window,
                cx,
            ),
            Self::check(
                cx,
                "guide-search",
                t!("settings.global_search"),
                d.global_search,
                |draft| draft.values.global_search ^= true,
            ),
            Self::check(
                cx,
                "guide-skip-build",
                t!("settings.skip_build_dirs"),
                d.search_skip_build_dirs,
                |draft| draft.values.search_skip_build_dirs ^= true,
            ),
            Self::check(
                cx,
                "guide-network",
                t!("settings.search_network_auto"),
                d.search_network_auto,
                |draft| draft.values.search_network_auto ^= true,
            ),
            hint(
                "guide-index-note",
                format!(
                    "{}  ·  {} {}",
                    t!("settings.global_search_desc"),
                    t!("settings.search_exclude"),
                    d.search_excluded.len()
                ),
            ),
            Self::check(
                cx,
                "guide-updates",
                t!("update.auto"),
                d.update_auto,
                |draft| draft.values.update_auto ^= true,
            ),
            hint("guide-updates-note", t!("update.auto_desc")),
            super::super::update_page::route_row(&d.update_route, (field, focused)),
        ]
    }

    pub(super) fn blocks(
        &self,
        saved: &Settings,
        d: &Settings,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        let mut blocks = vec![heading(self.step, self.draft.portable)];
        match self.step {
            Step::Welcome => {
                blocks.push(self.language_picker(window, cx));
                blocks.push(self.look_section(d, window, cx));
            }
            Step::Habits => blocks.push(self.source_section(saved, window, cx)),
            Step::Browse => blocks.extend(self.browse(d, window, cx)),
            Step::Startup => blocks.extend(self.startup(d, cx)),
            Step::Desktop => blocks.extend(self.desktop(window, cx)),
            Step::Permissions => {
                #[cfg(windows)]
                {
                    let open =
                        Button::new("guide-integrations", Step::Desktop.title().into_owned())
                            .key_stop()
                            .on_click(cx.listener(|page, _, _, cx| page.go(Step::Desktop, cx)))
                            .into_any_element();
                    blocks.push(
                        self.access
                            .cards(cx, |page| &mut page.access, &self.start, open),
                    );
                }
                if !self.draft.portable {
                    blocks.push(hint("guide-recovery", t!("limen.recovery")));
                }
            }
            Step::Search => blocks.extend(self.search(window, cx)),
            Step::Review => {
                blocks.push(self.summary(saved, d, cx));
                blocks.push(self.actions(saved));
                blocks.push(self.pins_section(cx));
                let help = [
                    ("go_to_folder", t!("cmd.go_to_folder")),
                    ("focus_path_bar", t!("cmd.focus_path_bar")),
                    ("focus_filter", t!("cmd.focus_filter")),
                ]
                .map(|(id, label)| crate::commands::with_key(label, id, cx))
                .join("   ·   ");
                blocks.push(hint("guide-help", help));
                blocks.push(hint("guide-reopen", t!("whats_new.reopen")));
            }
        }
        blocks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_icon_examples_are_a_draft_until_confirmation() {
        let mut old = Settings::default();
        let mut draft = Draft::new(old.clone(), false);
        draft.values.file_icons = crate::settings::FileIcons::System;
        assert_eq!(draft.changes(&old).len(), 1);
        assert_eq!(old.file_icons, crate::settings::FileIcons::Arke);
        draft.apply(&mut old, None);
        assert_eq!(old.file_icons, crate::settings::FileIcons::System);
        assert!(draft.changes(&old).is_empty());
    }

    #[test]
    fn replacing_a_download_route_is_visible_without_exposing_an_endpoint() {
        let old = Settings {
            update_route: "https://old.example.test".into(),
            ..Settings::default()
        };
        let mut draft = Draft::new(old.clone(), false);
        assert!(draft.changes(&old).is_empty());
        draft.values.update_route = "https://new.example.test".into();
        let changes = draft.changes(&old);
        assert_eq!(changes.len(), 1);
        assert!(changes[0].contains(t!("limen.route_replaced").as_ref()));
        assert!(!changes[0].contains("example.test"));
        let mut applied = old.clone();
        draft.apply(&mut applied, None);
        assert_eq!(applied.update_route, draft.values.update_route);
        draft.values.update_route.clear();
        assert_ne!(draft.changes(&old), changes);
        draft.apply(&mut applied, None);
        assert!(applied.update_route.is_empty());
    }
}
