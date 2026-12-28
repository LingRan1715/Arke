// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Every Settings row as data: the page and group it is on, where in the group, how its value is
//! compared with the default and put back, and extra words the search finds it by. The pages are
//! drawn from this table in its order (`draw_page`), the "modified" bar and the resets read and
//! copy the values through it (`reset.rs`), and it says which rows hold the user's own data
//! (favorites, the context menu, shortcuts, search exclusions), which "Reset all" leaves alone.
//!
//! The defaults are one `Settings::default()`, made once per thread ([`with_defaults`]); comparing
//! a row is one field compare, so drawing a page costs microseconds more than before.

use std::borrow::Cow;

use gpui::{AnyElement, Context, div, prelude::*};

use super::rows::{self, group_with, needs};
use super::{
    Page, SettingsPanel, about, appearance, arrangement, context_menu, download, files, general,
    own_commands, reset, search, search_page, shortcuts, sorting, startup, tabs_sidebar,
};
use crate::assets::Icon;
use crate::settings::{HomePart, Language, NewTabAction, Settings, StartLocation};
use crate::theme;

use GroupId as G;
use PageId as P;

/// Sections of a single settings window. Search, pins and resets share these IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hub {
    Common,
    Settings,
    Components,
    Product,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PageId {
    Appearance,
    Startup,
    Browsing,
    TabsWindows,
    SidebarHome,
    FileOps,
    Search,
    Shortcuts,
    Permissions,
    Integration,
    Performance,
    History,
    Rules,
    General,
    ContextMenu,
    Tray,
    Transfers,
    QuickPreview,
    Thresholds,
    About,
    Updates,
    Download,
    Support,
    Maintenance,
    License,
}

impl PageId {
    pub(super) fn ix(self) -> usize {
        PAGES.iter().position(|p| p.id == self).unwrap_or_default()
    }
}

pub(super) struct PageDef {
    pub(super) id: PageId,
    pub(super) title: &'static str,
    pub(super) icon: Icon,
    pub(super) hub: Hub,
}

impl PageDef {
    const fn new(id: PageId, hub: Hub, title: &'static str, icon: Icon) -> Self {
        Self {
            id,
            title,
            icon,
            hub,
        }
    }
}

pub(super) const PAGES: &[PageDef] = &[
    PageDef::new(
        P::Appearance,
        Hub::Settings,
        "settings.appearance",
        Icon::Theme,
    ),
    PageDef::new(
        P::Startup,
        Hub::Settings,
        "settings.group_startup",
        Icon::Power,
    ),
    PageDef::new(
        P::Browsing,
        Hub::Settings,
        "settings.page_browsing",
        Icon::Folder,
    ),
    PageDef::new(
        P::TabsWindows,
        Hub::Settings,
        "settings.page_tabs_windows",
        Icon::TabsTop,
    ),
    PageDef::new(
        P::SidebarHome,
        Hub::Settings,
        "settings.page_sidebar_home",
        Icon::Sidebar,
    ),
    PageDef::new(
        P::FileOps,
        Hub::Settings,
        "settings.page_file_ops",
        Icon::Copy,
    ),
    PageDef::new(P::Search, Hub::Settings, "settings.search", Icon::Search),
    PageDef::new(
        P::Shortcuts,
        Hub::Settings,
        "settings.shortcuts",
        Icon::Bolt,
    ),
    PageDef::new(P::Permissions, Hub::Settings, "limen.access", Icon::Lock),
    PageDef::new(
        P::Integration,
        Hub::Settings,
        "settings.page_integration",
        Icon::WindowStart,
    ),
    PageDef::new(P::Performance, Hub::Settings, "studio.animation", Icon::Sun),
    PageDef::new(P::History, Hub::Settings, "studio.history", Icon::History),
    PageDef::new(P::Rules, Hub::Settings, "studio.rules", Icon::Subfolders),
    PageDef::new(
        P::General,
        Hub::Settings,
        "settings.page_general",
        Icon::Zip,
    ),
    PageDef::new(
        P::ContextMenu,
        Hub::Components,
        "settings.context_menu",
        Icon::Menu,
    ),
    PageDef::new(P::Tray, Hub::Components, "studio.accessory", Icon::Tray),
    PageDef::new(
        P::Transfers,
        Hub::Components,
        "studio.transfers",
        Icon::Copy,
    ),
    PageDef::new(
        P::QuickPreview,
        Hub::Components,
        "studio.quick",
        Icon::Preview,
    ),
    PageDef::new(
        P::Thresholds,
        Hub::Components,
        "studio.thresholds",
        Icon::Info,
    ),
    PageDef::new(P::About, Hub::Product, "studio.version", Icon::Info),
    PageDef::new(P::Updates, Hub::Product, "studio.updates", Icon::Update),
    PageDef::new(P::Download, Hub::Product, "studio.download", Icon::Globe),
    PageDef::new(P::Support, Hub::Product, "studio.support", Icon::Feedback),
    PageDef::new(
        P::Maintenance,
        Hub::Product,
        "studio.maintenance",
        Icon::Settings,
    ),
    PageDef::new(P::License, Hub::Product, "studio.licenses", Icon::FileExt),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroupId {
    Colors,
    GeneralTop,
    Type,
    GeneralNote,
    Startup,
    Shown,
    Clicking,
    ViewSort,
    Details,
    Tabs,
    Windows,
    Sidebar,
    Copy,
    Delete,
    SearchTop,
    Index,
    Scope,
    Network,
    Keys,
    Permissions,
    IntegrationNote,
    WindowsShell,
    RouteLinks,
    Motion,
    Units,
    Activity,
    Ranking,
    Stored,
    Rules,
    Data,
    Menu,
    OwnCommands,
    OpenWith,
    Tray,
    Transfer,
    Programs,
    Thresholds,
    AboutHead,
    AboutRows,
    Download,
    Support,
    AboutAdvanced,
    License,
}

/// How a group is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// Its rows in one box with hairlines between them, under its heading.
    Boxed,
    /// Its rows as they are, one under the other: one that draws its own boxes (the "Open with"
    /// programs, the shortcuts), a header, a note.
    Bare,
}

/// A group: its page, its heading and note (locale keys), and what it needs to be usable.
pub(super) struct GroupDef {
    pub(super) id: GroupId,
    pub(super) page: PageId,
    pub(super) title: Option<&'static str>,
    pub(super) note: Option<&'static str>,
    pub(super) look: Look,
    /// Dimmed, and clicks don't reach it, unless this says it matters (Search's groups need
    /// "Search this PC").
    pub(super) needs: Option<fn(&Settings) -> bool>,
}

impl GroupDef {
    const fn boxed(id: GroupId, page: PageId, title: Option<&'static str>) -> Self {
        Self {
            id,
            page,
            title,
            note: None,
            look: Look::Boxed,
            needs: None,
        }
    }

    const fn bare(id: GroupId, page: PageId) -> Self {
        Self {
            id,
            page,
            title: None,
            note: None,
            look: Look::Bare,
            needs: None,
        }
    }

    const fn note(mut self, note: &'static str) -> Self {
        self.note = Some(note);
        self
    }

    const fn needs(mut self, needs: fn(&Settings) -> bool) -> Self {
        self.needs = Some(needs);
        self
    }
}

/// Whether "Search this PC" is on: the rest of the Search page only matters then.
fn global_search_on(s: &Settings) -> bool {
    s.global_search
}

/// The groups, page by page, in the order they are drawn.
pub(super) static GROUPS: &[GroupDef] = &[
    GroupDef::boxed(GroupId::Colors, PageId::Appearance, None),
    GroupDef::boxed(GroupId::GeneralTop, PageId::Appearance, None),
    GroupDef::boxed(
        GroupId::Type,
        PageId::Appearance,
        Some("settings.group_type"),
    ),
    GroupDef::bare(GroupId::GeneralNote, PageId::Startup),
    GroupDef::boxed(GroupId::Startup, PageId::Startup, None),
    GroupDef::boxed(
        GroupId::Shown,
        PageId::Browsing,
        Some("settings.group_shown"),
    ),
    GroupDef::boxed(
        GroupId::Clicking,
        PageId::Browsing,
        Some("settings.group_clicking"),
    ),
    GroupDef::boxed(
        GroupId::ViewSort,
        PageId::Browsing,
        Some("settings.group_view_sort"),
    )
    .note("settings.group_view_sort_note"),
    GroupDef::boxed(
        GroupId::Details,
        PageId::Browsing,
        Some("settings.group_details"),
    ),
    GroupDef::boxed(
        GroupId::Tabs,
        PageId::TabsWindows,
        Some("settings.group_tabs"),
    ),
    GroupDef::boxed(
        GroupId::Windows,
        PageId::TabsWindows,
        Some("settings.group_windows"),
    ),
    GroupDef::boxed(GroupId::Sidebar, PageId::SidebarHome, None),
    GroupDef::boxed(
        GroupId::Copy,
        PageId::FileOps,
        Some("settings.group_file_ops"),
    ),
    GroupDef::boxed(
        GroupId::Delete,
        PageId::FileOps,
        Some("settings.group_delete"),
    ),
    GroupDef::boxed(GroupId::SearchTop, PageId::Search, None),
    GroupDef::boxed(
        GroupId::Index,
        PageId::Search,
        Some("settings.search_index"),
    )
    .needs(global_search_on),
    GroupDef::boxed(
        GroupId::Scope,
        PageId::Search,
        Some("settings.search_scope"),
    )
    .needs(global_search_on),
    GroupDef::boxed(
        GroupId::Network,
        PageId::Search,
        Some("settings.search_network"),
    )
    .note("settings.search_network_desc")
    .needs(global_search_on),
    GroupDef::bare(GroupId::Keys, PageId::Shortcuts),
    GroupDef::bare(GroupId::Permissions, PageId::Permissions),
    GroupDef::bare(GroupId::IntegrationNote, PageId::Integration),
    GroupDef::boxed(GroupId::WindowsShell, PageId::Integration, None),
    GroupDef::boxed(GroupId::RouteLinks, PageId::Integration, None),
    GroupDef::boxed(GroupId::Motion, PageId::Performance, None),
    GroupDef::boxed(GroupId::Units, PageId::History, None),
    GroupDef::boxed(GroupId::Activity, PageId::History, None),
    GroupDef::boxed(GroupId::Ranking, PageId::History, None).needs(|s| s.studio.history.recording),
    GroupDef::boxed(GroupId::Stored, PageId::History, None),
    GroupDef::boxed(GroupId::Rules, PageId::Rules, None),
    GroupDef::boxed(GroupId::Data, PageId::General, None),
    GroupDef::boxed(GroupId::Menu, PageId::ContextMenu, None),
    GroupDef::bare(GroupId::OwnCommands, PageId::ContextMenu),
    GroupDef::bare(GroupId::OpenWith, PageId::ContextMenu),
    GroupDef::boxed(GroupId::Tray, PageId::Tray, None),
    GroupDef::boxed(GroupId::Transfer, PageId::Transfers, None),
    GroupDef::boxed(GroupId::Programs, PageId::QuickPreview, None),
    GroupDef::boxed(GroupId::Thresholds, PageId::Thresholds, None),
    GroupDef::boxed(GroupId::AboutHead, PageId::About, None),
    GroupDef::boxed(GroupId::AboutRows, PageId::Updates, None),
    GroupDef::boxed(GroupId::Download, PageId::Download, None),
    GroupDef::boxed(GroupId::Support, PageId::Support, None),
    GroupDef::boxed(GroupId::AboutAdvanced, PageId::Maintenance, None),
    GroupDef::boxed(GroupId::License, PageId::License, None),
];

/// What a row draws.
pub(super) type Draw = fn(&Page<'_>, &mut Context<SettingsPanel>) -> AnyElement;

/// Whether a row is shown here and now (Windows 11's material, the Start menu row of a copy that
/// wasn't installed, the portable copy's note).
pub(super) type Shown = fn(&Page<'_>) -> bool;

/// How a row's setting is compared with its default and put back.
#[derive(Clone, Copy)]
pub(super) struct Value {
    /// Whether the first settings' value differs from the second's (the defaults).
    pub(super) differs: fn(&Settings, &Settings) -> bool,
    /// Copies the value from the second settings into the first (a reset copies the defaults
    /// in; an undo, the settings from before).
    pub(super) copy: fn(&mut Settings, &Settings),
    /// The value in words, as the row shows it ("Off", "1024 bytes"), for "Reset to default".
    pub(super) words: fn(&Settings) -> Cow<'static, str>,
    /// The value for a problem report ([`report_summary`]), the same in every language. `None`: a
    /// path, a name or a command line of the user's, of which the report only says that it was
    /// changed.
    report: fn(&Settings) -> Option<String>,
}

/// What a row holds.
#[derive(Clone, Copy)]
pub(super) enum Holds {
    /// Nothing stored: a button, a status, a link.
    Nothing,
    /// A setting: marked while it differs from the default, reset by its "↺", "Reset this page"
    /// and "Reset all".
    Value(Value),
    /// The user's own lists (favorites, the context menu, the shortcuts, search exclusions):
    /// "Reset all" keeps them, and a problem report only says that they differ from the defaults,
    /// which this tells.
    UserData(fn(&Settings, &Settings) -> bool),
}

/// A row of Settings (see the module docs).
pub(super) struct Row {
    /// Stable name, unique in the table (also its "↺"'s and bar's selectors).
    pub(super) key: &'static str,
    pub(super) page: PageId,
    pub(super) group: GroupId,
    /// Its place in the group; the table is kept in this order.
    pub(super) order: u16,
    /// Drawn under the row before it, in the same card, as one more of its choices.
    pub(super) sub: bool,
    /// Its name (a locale key), for the resets' words.
    pub(super) title: &'static str,
    /// More words the search finds it by, besides its name and second line; one that is a locale
    /// key (`settings.…`) stands for its words in the UI language.
    pub(super) keywords: &'static [&'static str],
    pub(super) holds: Holds,
    /// Changes Windows itself (registry, shortcuts, what runs at sign-in): "Reset all" leaves it
    /// alone, so resetting the look doesn't hand folders back to File Explorer.
    pub(super) windows: bool,
    /// Shown only while this says so; always without it.
    pub(super) shown: Option<Shown>,
    pub(super) draw: Draw,
}

impl Row {
    const fn new(
        (page, group, order): (PageId, GroupId, u16),
        key: &'static str,
        title: &'static str,
        draw: Draw,
    ) -> Self {
        Self {
            key,
            page,
            group,
            order,
            sub: false,
            title,
            keywords: &[],
            holds: Holds::Nothing,
            windows: false,
            shown: None,
            draw,
        }
    }

    const fn windows(mut self) -> Self {
        self.windows = true;
        self
    }

    const fn sub(mut self) -> Self {
        self.sub = true;
        self
    }

    const fn holds(mut self, holds: Holds) -> Self {
        self.holds = holds;
        self
    }

    const fn words(mut self, keywords: &'static [&'static str]) -> Self {
        self.keywords = keywords;
        self
    }

    const fn when(mut self, shown: Shown) -> Self {
        self.shown = Some(shown);
        self
    }

    /// The row's value, when it holds a setting.
    pub(super) const fn value(&self) -> Option<Value> {
        match self.holds {
            Holds::Value(value) => Some(value),
            Holds::Nothing | Holds::UserData(_) => None,
        }
    }

    /// Whether its setting in `s` differs from the default.
    pub(super) fn modified(&self, s: &Settings) -> bool {
        self.value()
            .is_some_and(|v| with_defaults(|d| (v.differs)(s, d)))
    }
}

/// A setting compared and copied as it is, `$words` saying its value. One that is text the user
/// typed or picked is [`private!`]; the other kind doesn't compile for it ([`said`]).
macro_rules! plain {
    ($field:ident, $words:expr) => {
        plain!($field, $words, |s| Some(said(s.$field)))
    };
    ($field:ident, $words:expr, $report:expr) => {
        Holds::Value(Value {
            differs: |s, d| s.$field != d.$field,
            copy: |to, from| to.$field.clone_from(&from.$field),
            words: $words,
            report: $report,
        })
    };
}

/// [`plain!`] for a path, a name or a command line, whose value stays out of problem reports.
macro_rules! private {
    ($field:ident, $words:expr) => {
        plain!($field, $words, |_| None)
    };
}

/// Lists the user made.
macro_rules! user_data {
    ($($field:ident),+) => {
        Holds::UserData(|s, d| $(s.$field != d.$field)||+)
    };
}

/// An on/off setting.
macro_rules! on_off {
    ($field:ident) => {
        plain!($field, |s| on_off(s.$field))
    };
}

macro_rules! studio_pref {
    ($field:ident, $words:expr) => {
        Holds::Value(Value {
            report: |_| None,
            differs: |s, d| s.studio.$field != d.studio.$field,
            copy: |to, from| to.studio.$field = from.studio.$field,
            words: $words,
        })
    };
}

macro_rules! history {
    ($field:ident) => {
        Holds::Value(Value {
            report: |s| Some(said(s.studio.history.$field)),
            differs: |s, d| s.studio.history.$field != d.studio.history.$field,
            copy: |s, d| s.studio.history.$field = d.studio.history.$field,
            words: |s| on_off(s.studio.history.$field),
        })
    };
}

macro_rules! component {
    ($field:ident) => { component!(@make $field, |s|on_off(s.studio.components.$field)) };
    ($field:ident, $options:path) => { component!(@make $field, |s|label_of(&$options(), &s.studio.components.$field)) };
    (@make $field:ident, $words:expr) => {
        Holds::Value(Value{
            differs:|s,d|s.studio.components.$field!=d.studio.components.$field,
            copy:|to,from|to.studio.components.$field=from.studio.components.$field,
            words:$words,
            report:|s| Some(said(s.studio.components.$field)),
        })
    };
}

/// A part of Home that can be taken off it (#1551): compared with the default and put back on its
/// own, by the user's own choice (`Settings::home_own_hidden`), whatever the sidebar hides.
macro_rules! home_part {
    ($part:expr) => {
        Holds::Value(Value {
            differs: |s, d| s.home_own_hidden($part) != d.home_own_hidden($part),
            copy: |to, from| to.set_home_own_hidden($part, from.home_own_hidden($part)),
            words: |s| on_off(!s.home_own_hidden($part)),
            report: |s| Some(said(!s.home_own_hidden($part))),
        })
    };
}

/// `value` as a problem report has it. Only for what is `Copy`: a switch, a number, a choice. Text
/// and paths aren't, so none gets into a report by accident.
fn said<T: Copy + std::fmt::Debug>(value: T) -> String {
    format!("{value:?}")
}

/// "On" or "Off".
pub(super) fn on_off(on: bool) -> Cow<'static, str> {
    if on {
        t!("onboarding.on")
    } else {
        t!("onboarding.off")
    }
}

/// The words of `value` among a dropdown's `options`.
pub(super) fn label_of<T: PartialEq>(
    options: &[(T, Cow<'static, str>)],
    value: &T,
) -> Cow<'static, str> {
    options
        .iter()
        .find(|(v, _)| v == value)
        .map_or(Cow::Borrowed(""), |(_, label)| label.clone())
}

/// A command line's words: the line, or "None" while empty.
fn command_words(line: &str) -> Cow<'static, str> {
    if line.is_empty() {
        t!("settings.value_none")
    } else {
        Cow::Owned(line.to_owned())
    }
}

/// Every row, page by page and group by group, in the order drawn.
pub(super) static ROWS: &[Row] = &[
    Row::new(
        (P::Appearance, G::Colors, 5),
        "presets",
        "studio.presets",
        super::styles::presets,
    )
    .words(&["themes", "style", "import", "export", "preset"]),
    // Colors.
    Row::new(
        (P::Appearance, G::Colors, 10),
        "theme",
        "settings.theme",
        super::colors::mode,
    )
    .words(&["dark mode", "light mode"])
    .holds(plain!(theme, |s| appearance::theme_label(s.theme))),
    Row::new(
        (P::Appearance, G::Colors, 20),
        "material",
        "settings.material",
        super::colors::material,
    )
    .when(appearance::material_shown)
    .words(&["mica", "acrylic", "material", "transparency"])
    .holds(plain!(material, |s| label_of(
        &appearance::material_options(),
        &s.material
    ))),
    Row::new(
        (P::Appearance, G::Colors, 30),
        "dark-style",
        "settings.dark_style",
        appearance::dark_style,
    )
    .words(&["dark gray", "pure black", "oled"])
    .holds(plain!(dark_shade, |s| label_of(
        &appearance::dark_style_options(),
        &s.dark_shade
    ))),
    Row::new(
        (P::Appearance, G::Colors, 40),
        "accent",
        "settings.accent",
        super::colors::accent,
    )
    .words(&["color", "colour", "custom", "palette", "hex", "rgb", "hsv"])
    .holds(Holds::Value(Value {
        report: |s| Some(said((s.accent, s.studio.dark_accent))),
        differs: |s, d| s.accent != d.accent || s.studio.dark_accent != d.studio.dark_accent,
        copy: |to, from| {
            to.accent = from.accent;
            to.studio.dark_accent = from.studio.dark_accent;
        },
        words: |s| Cow::Owned(appearance::accent_label(s.accent_for(theme::is_dark()))),
    })),
    Row::new(
        (P::Appearance, G::Colors, 42),
        "accent-areas",
        "studio.scope",
        super::colors::scope,
    )
    .words(&["accent", "areas", "border", "selection", "folders"])
    .holds(Holds::Value(Value {
        report: |s| Some(said(s.studio.areas)),
        differs: |s, d| s.studio.areas != d.studio.areas,
        copy: |to, from| to.studio.areas = from.studio.areas,
        words: |s| {
            Cow::Owned(format!(
                "{} / 10",
                (s.studio.areas & 511).count_ones()
                    + u32::from(s.tint == crate::settings::Tint::Accent)
            ))
        },
    })),
    Row::new(
        (P::Appearance, G::Colors, 44),
        "separate-accent",
        "studio.separate",
        super::colors::separate,
    )
    .holds(Holds::Value(Value {
        report: |s| Some(said(s.studio.separate)),
        differs: |s, d| s.studio.separate != d.studio.separate,
        copy: |to, from| to.studio.separate = from.studio.separate,
        words: |s| on_off(s.studio.separate),
    })),
    Row::new(
        (P::Appearance, G::Colors, 50),
        "tint",
        "settings.tint",
        appearance::tint,
    )
    .words(&["sidebar color"])
    .holds(plain!(tint, |s| Cow::Owned(appearance::tint_label(s.tint)))),
    Row::new(
        (P::Appearance, G::Colors, 60),
        "background",
        "settings.background",
        appearance::background,
    )
    .words(&["wallpaper", "opacity"])
    .holds(Holds::Value(Value {
        differs: |s, d| {
            s.background_image != d.background_image || s.background_opacity != d.background_opacity
        },
        copy: |to, from| {
            to.background_image.clone_from(&from.background_image);
            to.background_opacity = from.background_opacity;
        },
        words: |s| {
            s.background_image
                .as_ref()
                .and_then(|p| p.file_name())
                .map_or_else(
                    || t!("settings.background_none"),
                    |name| Cow::Owned(name.to_string_lossy().into_owned()),
                )
        },
        report: |_| None,
    })),
    Row::new(
        (P::Appearance, G::Colors, 70),
        "file-icons",
        "settings.file_icons",
        appearance::file_icons,
    )
    .words(&["icon theme", "folder icons", "explorer icons", "app icons"])
    .holds(plain!(file_icons, |s| label_of(
        &appearance::file_icons_options(),
        &s.file_icons
    ))),
    // GeneralTop.
    Row::new(
        (P::Appearance, G::GeneralTop, 10),
        "language",
        "settings.language",
        general::language,
    )
    .words(&["locale", "translation"])
    .holds(plain!(
        language,
        |s| label_of(&general::language_options(), &s.language),
        |s| Some(match s.language {
            Language::System => "System".to_owned(),
            Language::Is(lang) => lang.code.to_owned(),
        })
    )),
    Row::new(
        (P::Appearance, G::GeneralTop, 20),
        "main-navigation",
        "studio.placement",
        super::navigation::placement,
    )
    .words(&["sidebar", "navigation", "tabs"])
    .holds(studio_pref!(side_hubs, |s| if s.studio.side_hubs {
        t!("settings.tabs_side")
    } else {
        t!("settings.tabs_top")
    })),
    Row::new(
        (P::Appearance, G::GeneralTop, 30),
        "settings-spacing",
        "studio.spacing",
        super::navigation::spacing,
    )
    .words(&["spacing", "rows", "compact", "density"])
    .holds(studio_pref!(compact_rows, |s| if s.studio.compact_rows {
        t!("density.compact")
    } else {
        t!("density.standard")
    })),
    Row::new(
        (P::Appearance, G::GeneralTop, 40),
        "settings-sidebar",
        "studio.file_panel",
        super::navigation::file_panel,
    )
    .words(&["sidebar", "files", "collapse"])
    .holds(studio_pref!(side_panel, |s| label_of(
        &super::navigation::sidebar_modes(),
        &s.studio.side_panel
    ))),
    // Type.
    Row::new(
        (P::Appearance, G::Type, 10),
        "font",
        "settings.font",
        appearance::font,
    )
    .holds(private!(font, |s| if s.font.is_empty() {
        t!("settings.font_default")
    } else {
        Cow::Owned(s.font.clone())
    })),
    Row::new(
        (P::Appearance, G::Type, 20),
        "font-weight",
        "settings.font_weight",
        appearance::font_weight,
    )
    .sub()
    .when(appearance::has_text_weights)
    .words(&["bold", "semibold", "light", "thickness"])
    .holds(plain!(font_weight, |s| Cow::Owned(
        s.font_weight.to_string()
    ))),
    Row::new(
        (P::Appearance, G::Type, 30),
        "text-size",
        "settings.text_size",
        appearance::text_size,
    )
    .sub()
    .words(&["font size", "bigger text", "larger"])
    .holds(Holds::Value(Value {
        report: |s| Some(said(s.text_size)),
        differs: |s, d| appearance::BodySize::read(s) != appearance::BodySize::read(d),
        copy: |to, from| appearance::BodySize::read(from).apply(to),
        words: |s| appearance::BodySize::read(s).label(),
    })),
    Row::new(
        (P::Appearance, G::Type, 35),
        "mono-font",
        "studio.mono",
        super::styles::mono,
    )
    .words(&["monospace", "consolas", "cascadia"])
    .holds(Holds::Value(Value {
        report: |_| None,
        differs: |s, d| s.studio.mono != d.studio.mono,
        copy: |to, from| to.studio.mono.clone_from(&from.studio.mono),
        words: |s| {
            if s.studio.mono.is_empty() {
                t!("settings.font_default")
            } else {
                Cow::Owned(s.studio.mono.clone())
            }
        },
    })),
    Row::new(
        (P::Appearance, G::Type, 40),
        "ui-scale",
        "settings.ui_scale",
        appearance::ui_scale,
    )
    .words(&["zoom", "size"])
    .holds(plain!(ui_scale, |s| Cow::Owned(format!("{}%", s.ui_scale)))),
    Row::new(
        (P::Appearance, G::Type, 50),
        "density",
        "settings.list_density",
        appearance::density,
    )
    .holds(plain!(density, |s| label_of(
        &appearance::density_options(),
        &s.density
    ))),
    Row::new(
        (P::Appearance, G::Type, 55),
        "file-badges",
        "studio.badges",
        files::badges,
    )
    .words(&[
        "studio.cloud_state",
        "studio.arrows",
        "props.read_only",
        "tag.list",
    ])
    .holds(studio_pref!(badges, |s| Cow::Owned(
        s.studio.badges.summary()
    ))),
    Row::new(
        (P::Appearance, G::Type, 60),
        "layout",
        "settings.layout",
        arrangement::layout_row,
    )
    .words(&[
        "edit layout",
        "reset layout",
        "hidden items",
        "arrange",
        "customize",
    ]),
    // GeneralNote.
    Row::new(
        (P::Startup, G::GeneralNote, 10),
        "portable-general",
        "settings.portable",
        general::portable_note,
    )
    .when(|_| crate::paths::is_portable()),
    // Startup.
    Row::new(
        (P::Startup, G::Startup, 10),
        "autostart",
        startup::AUTOSTART_TITLE,
        startup::autostart,
    )
    .windows()
    .holds(on_off!(autostart)),
    Row::new(
        (P::Startup, G::Startup, 20),
        "keep-running",
        "settings.keep_running",
        startup::keep_running,
    )
    .words(&["background"])
    .windows()
    .holds(on_off!(keep_running)),
    // Shown.
    Row::new(
        (P::Browsing, G::Shown, 10),
        "show-hidden",
        "settings.show_hidden",
        files::show_hidden,
    )
    .holds(on_off!(show_hidden)),
    Row::new(
        (P::Browsing, G::Shown, 20),
        "hide-dotfiles",
        "settings.hide_dotfiles",
        files::hide_dotfiles,
    )
    .sub()
    .holds(on_off!(hide_dotfiles)),
    Row::new(
        (P::Browsing, G::Shown, 30),
        "show-protected",
        "settings.show_protected",
        files::show_protected,
    )
    .sub()
    .words(&["system files"])
    .holds(on_off!(show_protected)),
    Row::new(
        (P::Browsing, G::Shown, 40),
        "show-extensions",
        "settings.show_extensions",
        files::show_extensions,
    )
    .holds(on_off!(show_extensions)),
    Row::new(
        (P::Browsing, G::Shown, 50),
        "show-thumbnails",
        "settings.show_thumbnails",
        files::thumbnails,
    )
    .words(&["cache"])
    .holds(on_off!(show_thumbnails)),
    Row::new(
        (P::Browsing, G::Shown, 60),
        "network-thumbnails",
        "settings.network_thumbnails",
        files::network_thumbnails,
    )
    .sub()
    .words(&["settings.network_thumbnails_words"])
    .holds(on_off!(network_thumbnails)),
    Row::new(
        (P::Browsing, G::Shown, 70),
        "status-marks",
        "settings.status_marks",
        files::status_marks,
    )
    .words(&[
        "git",
        "svn",
        "tortoise",
        "version control",
        "overlay",
        "badge",
        "google drive",
    ])
    .holds(on_off!(status_marks)),
    Row::new((P::Browsing, G::Shown, 80), "tags", "tag.list", files::tags)
        .words(&["label", "bookmark", "color", "tag.turn_off"])
        .holds(on_off!(tags_on)),
    Row::new(
        (P::Browsing, G::Shown, 90),
        "folder-sizes",
        "settings.folder_sizes",
        files::folder_sizes,
    )
    .holds(on_off!(folder_sizes)),
    // Clicking.
    Row::new(
        (P::Browsing, G::Clicking, 10),
        "single-click",
        "settings.single_click",
        files::single_click,
    )
    .holds(on_off!(single_click)),
    Row::new(
        (P::Browsing, G::Clicking, 20),
        "point-to-select",
        "settings.point_to_select",
        files::point_to_select,
    )
    .when(|p| p.s.single_click)
    .sub()
    .holds(on_off!(point_to_select)),
    Row::new(
        (P::Browsing, G::Clicking, 30),
        "archives-as-folders",
        "settings.archives_as_folders",
        files::archives_as_folders,
    )
    .words(&[
        "zip",
        "rar",
        "7z",
        "winrar",
        "double click",
        "default program",
    ])
    .holds(on_off!(archives_as_folders)),
    Row::new(
        (P::Browsing, G::Clicking, 40),
        "show-checkboxes",
        "settings.checkboxes",
        files::selection_boxes,
    )
    .holds(on_off!(show_checkboxes)),
    Row::new(
        (P::Browsing, G::Clicking, 50),
        "status-chip",
        "settings.status_chip",
        files::status_chip,
    )
    .holds(on_off!(status_chip)),
    Row::new(
        (P::Browsing, G::Clicking, 60),
        "double-click-up",
        "settings.double_click_up",
        files::double_click_up,
    )
    .holds(on_off!(double_click_up)),
    Row::new(
        (P::Browsing, G::Clicking, 70),
        "nav-scope",
        "settings.nav_scope",
        files::nav_scope,
    )
    .words(&["back", "forward", "history"])
    .holds(plain!(nav_scope, |s| label_of(
        &files::nav_scope_options(),
        &s.nav_scope
    ))),
    Row::new(
        (P::Browsing, G::Clicking, 80),
        "swipe-nav",
        "settings.swipe_nav",
        files::swipe_nav,
    )
    .sub()
    .words(&["touchpad", "gesture"])
    .holds(on_off!(swipe_nav)),
    Row::new(
        (P::Browsing, G::Clicking, 90),
        "preview",
        "settings.preview",
        files::preview_pane,
    )
    .holds(on_off!(preview_pane)),
    // ViewSort.
    Row::new(
        (P::Browsing, G::ViewSort, 10),
        "default-view",
        "settings.default_view",
        sorting::default_view,
    )
    .words(&[
        "details",
        "list",
        "icons",
        "columns",
        "photos",
        "icon size",
        "picture size",
    ])
    .holds(Holds::Value(Value {
        // The size only counts with icons and photos: Details leaves it where it was.
        differs: |s, d| {
            let view = sorting::DefaultView::of(s);
            view != sorting::DefaultView::of(d)
                || (view.sized() && s.default_icon_size != d.default_icon_size)
        },
        copy: |to, from| {
            to.default_view = from.default_view;
            to.default_icon_size = from.default_icon_size;
        },
        words: |s| {
            let view = sorting::DefaultView::of(s);
            let words = label_of(&sorting::default_view_options(), &view);
            if view.sized() {
                Cow::Owned(format!("{words}, {}", sorting::default_size_label(s)))
            } else {
                words
            }
        },
        report: |s| {
            let view = said(s.default_view);
            let size = sorting::DefaultView::of(s)
                .sized()
                .then(|| format!(" {:?}", s.default_icon_size));
            Some(view + size.as_deref().unwrap_or_default())
        },
    })),
    Row::new(
        (P::Browsing, G::ViewSort, 20),
        "sort-by",
        "settings.sort_by",
        sorting::sort_by,
    )
    .holds(plain!(sort_by, |s| label_of(
        &sorting::sort_by_options(),
        &s.sort_by
    ))),
    Row::new(
        (P::Browsing, G::ViewSort, 30),
        "sort-direction",
        "settings.sort_direction",
        sorting::sort_direction,
    )
    .sub()
    .holds(plain!(sort_descending, |s| label_of(
        &sorting::direction_options(),
        &s.sort_descending
    ))),
    Row::new(
        (P::Browsing, G::ViewSort, 40),
        "folders",
        "settings.folders",
        sorting::folder_order,
    )
    .sub()
    .holds(plain!(folders, |s| label_of(
        &sorting::folder_order_options(),
        &s.folders
    ))),
    // Details.
    Row::new(
        (P::Browsing, G::Details, 10),
        "columns",
        "settings.columns",
        sorting::columns,
    )
    // The columns shown and their order, which the row's labels set too (#2229).
    .holds(Holds::Value(Value {
        differs: |s, d| {
            crate::prefs::Col::MOVABLE
                .iter()
                .any(|c| c.enabled_in(s) != c.enabled_in(d))
                || crate::prefs::parse_order(&s.column_order)
                    != crate::prefs::parse_order(&d.column_order)
        },
        copy: |to, from| {
            for col in crate::prefs::Col::MOVABLE {
                let on = col.enabled_in(from);
                if let Some(shown) = col.setting(to) {
                    *shown = on;
                }
            }
            to.column_order.clone_from(&from.column_order);
        },
        words: |s| {
            Cow::Owned(
                crate::prefs::parse_order(&s.column_order)
                    .iter()
                    .filter(|c| c.enabled_in(s))
                    .map(|c| c.label().into_owned())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
        },
        report: |s| {
            let shown = crate::prefs::parse_order(&s.column_order)
                .into_iter()
                .filter(|c| c.enabled_in(s))
                .map(said);
            Some(shown.collect::<Vec<_>>().join(" "))
        },
    })),
    Row::new(
        (P::Browsing, G::Details, 50),
        "group-rows",
        "settings.group_rows",
        sorting::group_rows,
    )
    .holds(Holds::Value(Value {
        // The column only counts while grouped; Off leaves it where it was.
        differs: |s, d| {
            sorting::group_pick_of(s) != sorting::group_pick_of(d)
                || s.group_folders_own != d.group_folders_own
        },
        copy: |to, from| {
            to.group_rows = from.group_rows;
            to.group_by = from.group_by;
            to.group_folders_own = from.group_folders_own;
        },
        words: |s| {
            let mut words = label_of(&sorting::group_options(), &sorting::group_pick_of(s));
            if s.group_folders_own {
                words = Cow::Owned(format!(
                    "{words}, {}",
                    crate::explorer::GroupPick::FoldersOwn.label()
                ));
            }
            words
        },
        report: |s| {
            let own = if s.group_folders_own {
                " FoldersOwn"
            } else {
                ""
            };
            Some(said(sorting::group_pick_of(s)) + own)
        },
    })),
    Row::new(
        (P::Browsing, G::Details, 60),
        "details-tree",
        "settings.details_tree",
        sorting::details_tree,
    )
    .words(&["expand", "tree"])
    .holds(on_off!(details_tree)),
    // Tabs.
    Row::new(
        (P::TabsWindows, G::Tabs, 10),
        "tabs",
        "settings.tabs",
        tabs_sidebar::tab_layout,
    )
    .words(&["vertical", "horizontal", "top", "side"])
    .holds(plain!(tab_layout, |s| label_of(
        &tabs_sidebar::tab_layout_options(),
        &s.tab_layout
    ))),
    Row::new(
        (P::TabsWindows, G::Tabs, 20),
        "double-click-closes-tab",
        "settings.double_click_closes_tab",
        tabs_sidebar::tab_double_click,
    )
    .sub()
    .words(&["close", "double click"])
    .holds(on_off!(double_click_closes_tab)),
    Row::new(
        (P::TabsWindows, G::Tabs, 30),
        "one-tab-per-folder",
        "settings.one_tab_per_folder",
        tabs_sidebar::one_tab_per_folder,
    )
    .holds(on_off!(one_tab_per_folder)),
    Row::new(
        (P::TabsWindows, G::Tabs, 40),
        "new-tab",
        "settings.new_tab",
        tabs_sidebar::new_tab,
    )
    .words(&["ctrl+t"])
    .holds(plain!(new_tab, |s| label_of(
        &tabs_sidebar::new_tab_options(s.home_on()),
        &s.new_tab
    ))),
    Row::new(
        (P::TabsWindows, G::Tabs, 50),
        "new-tab-folder",
        "settings.folder_to_open",
        tabs_sidebar::new_tab_folder,
    )
    .sub()
    // Belongs to the row above, which is what differs from the default and is put back.
    .when(|p| p.s.new_tab == NewTabAction::Folder),
    Row::new(
        (P::TabsWindows, G::Tabs, 60),
        "last-tab",
        "settings.last_tab",
        tabs_sidebar::last_tab,
    )
    .holds(plain!(last_tab, |s| label_of(
        &tabs_sidebar::last_tab_options(s.home_on()),
        &s.last_tab
    ))),
    // Windows.
    Row::new(
        (P::TabsWindows, G::Windows, 10),
        "start",
        "settings.start",
        startup::start_location,
    )
    .words(&["startup", "session", "settings.start_words"])
    .holds(plain!(start_location, |s| label_of(
        &startup::start_options(s.home_on()),
        &startup::start_shown(s)
    ))),
    Row::new(
        (P::TabsWindows, G::Windows, 20),
        "start-folder",
        "settings.folder_to_open",
        startup::start_folder,
    )
    .sub()
    .when(|p| p.s.start_location == StartLocation::Folder),
    Row::new(
        (P::TabsWindows, G::Windows, 30),
        "single-window",
        "settings.single_window",
        startup::single_window,
    )
    .holds(on_off!(single_window)),
    // Sidebar.
    Row::new(
        (P::SidebarHome, G::Sidebar, 10),
        "sidebar-peek",
        "settings.sidebar_peek",
        tabs_sidebar::sidebar_peek,
    )
    .words(&["hover", "edge"])
    .holds(Holds::Value(Value {
        differs: |s, d| s.peek_at() != d.peek_at(),
        copy: |to, from| to.set_peek_at(from.peek_at()),
        words: |s| label_of(&tabs_sidebar::sidebar_peek_options(), &s.peek_at()),
        report: |s| Some(said(s.peek_at())),
    })),
    Row::new(
        (P::SidebarHome, G::Sidebar, 20),
        "sidebar-follow",
        "settings.sidebar_follow",
        tabs_sidebar::sidebar_follow,
    )
    .words(&["this pc", "tree"])
    .holds(on_off!(sidebar_follow)),
    Row::new(
        (P::SidebarHome, G::Sidebar, 30),
        "recycle-pinned",
        "settings.recycle_pinned",
        tabs_sidebar::recycle_pinned,
    )
    .words(&["recycle bin", "favorites"])
    .holds(on_off!(recycle_pinned)),
    Row::new(
        (P::SidebarHome, G::Sidebar, 40),
        "home-shown",
        "home.title",
        tabs_sidebar::home_shown,
    )
    .words(&["home", "hide", "sections"]),
    Row::new(
        (P::SidebarHome, G::Sidebar, 50),
        "home-favorites",
        "sidebar.favorites",
        tabs_sidebar::home_favorites,
    )
    .sub()
    .words(&["home", "hide"])
    .holds(home_part!(HomePart::Favorites)),
    Row::new(
        (P::SidebarHome, G::Sidebar, 60),
        "home-drives",
        "home.drives",
        tabs_sidebar::home_drives,
    )
    .sub()
    .words(&["home", "hide", "disks"])
    .holds(home_part!(HomePart::Drives)),
    Row::new(
        (P::SidebarHome, G::Sidebar, 70),
        "home-network",
        "home.network",
        tabs_sidebar::home_network,
    )
    .sub()
    .words(&["home", "hide", "shares"])
    .holds(home_part!(HomePart::Network)),
    Row::new(
        (P::SidebarHome, G::Sidebar, 80),
        "home-recent-files",
        "home.recent",
        tabs_sidebar::home_recent_files,
    )
    .sub()
    .words(&["home", "hide", "history", "privacy"])
    .holds(on_off!(home_recent_files)),
    // Copy.
    Row::new(
        (P::FileOps, G::Copy, 10),
        "drag-default",
        "settings.drag_default",
        files::drag_default,
    )
    .words(&["drag", "drop", "move"])
    .holds(plain!(drag_default, |s| label_of(
        &files::drag_default_options(),
        &s.drag_default
    ))),
    Row::new(
        (P::FileOps, G::Copy, 20),
        "fast-copy",
        "settings.fast_copy",
        files::fast_copy,
    )
    // Windows' own copy engine is what it stands in for; elsewhere Arke always copies itself.
    .when(|_| cfg!(windows))
    .holds(on_off!(fast_copy)),
    Row::new(
        (P::FileOps, G::Copy, 30),
        "queue-same-drive",
        "settings.queue_same_drive",
        files::queue_same_drive,
    )
    .holds(on_off!(queue_same_drive)),
    Row::new(
        (P::FileOps, G::Copy, 40),
        "verify-copies",
        "settings.verify_copies",
        files::verify_copies,
    )
    .holds(on_off!(verify_copies)),
    // Delete.
    Row::new(
        (P::FileOps, G::Delete, 10),
        "fast-recycle",
        "settings.fast_recycle",
        files::fast_recycle,
    )
    .words(&["recycle bin", "delete"])
    // Stands in for the Recycle Bin's slow shell path; the desktop trash has none to skip.
    .when(|_| cfg!(windows))
    .holds(on_off!(fast_recycle)),
    Row::new(
        (P::FileOps, G::Delete, 20),
        "confirm-recycle",
        "settings.confirm_recycle",
        files::confirm_recycle,
    )
    .words(&["delete"])
    .holds(on_off!(confirm_recycle)),
    Row::new(
        (P::FileOps, G::Delete, 30),
        "warn-extension",
        "settings.warn_extension",
        files::warn_extension,
    )
    .words(&["rename"])
    .holds(on_off!(warn_extension_change)),
    // SearchTop.
    Row::new(
        (P::Search, G::SearchTop, 10),
        "global-search",
        "settings.global_search",
        search_page::global_search,
    )
    .words(&["index", "this pc"])
    .holds(on_off!(global_search)),
    Row::new(
        (P::Search, G::SearchTop, 20),
        "search-default",
        "settings.search_default",
        search_page::search_default,
    )
    .sub()
    .words(&["ctrl+f"])
    .holds(plain!(search_default, |s| s.search_default.label())),
    // Index.
    Row::new(
        (P::Search, G::Index, 10),
        "index-status",
        "settings.index_status",
        search_page::index_status,
    )
    .words(&["items", "busy", "changes", "folders", "exclude", "hot"]),
    Row::new(
        (P::Search, G::Index, 20),
        "search-skip-build",
        "settings.skip_build_dirs",
        search_page::skip_build,
    )
    .words(&["node_modules", "target"])
    .holds(on_off!(search_skip_build_dirs)),
    Row::new(
        (P::Search, G::Index, 30),
        "search-service",
        "settings.service",
        search_page::service,
    )
    // Windows: a service reading the NTFS journal; Linux: one following the disks with fanotify.
    .when(|_| cfg!(windows) || cfg!(target_os = "linux"))
    .words(&["live updates", "usn", "fanotify"]),
    // Scope.
    Row::new(
        (P::Search, G::Scope, 10),
        "search-drives",
        "settings.search_scope",
        search_page::drives,
    )
    .words(&["exclude", "drives", "default", "temp", "cache", "winsxs"])
    .holds(user_data!(
        search_skipped_drives,
        search_excluded,
        search_defaults_added_back
    )),
    // Network.
    Row::new(
        (P::Search, G::Network, 10),
        "search-net-auto",
        "settings.search_network_auto",
        search_page::network_auto,
    )
    .holds(on_off!(search_network_auto)),
    Row::new(
        (P::Search, G::Network, 20),
        "search-net-places",
        "settings.search_network",
        search_page::network_places,
    )
    .holds(user_data!(search_network, search_network_excluded)),
    // Keys.
    Row::new(
        (P::Shortcuts, G::Keys, 10),
        "shortcuts",
        "settings.shortcuts",
        shortcuts::draw,
    )
    .holds(user_data!(shortcuts)),
    // Permissions.
    Row::new(
        (P::Permissions, G::Permissions, 10),
        "limen-access",
        "limen.access",
        super::access::draw,
    )
    .words(&[
        "LimenIndex",
        "UAC",
        "IPC",
        "administrator",
        "permissions",
        "service",
    ])
    .when(|_| cfg!(windows)),
    // IntegrationNote.
    Row::new(
        (P::Integration, G::IntegrationNote, 10),
        "portable-integration",
        "settings.portable",
        general::portable_note,
    )
    .when(|_| crate::paths::is_portable()),
    // WindowsShell.
    Row::new(
        (P::Integration, G::WindowsShell, 10),
        "takeover",
        "settings.takeover",
        startup::takeover,
    )
    .words(&["file explorer", "default"])
    .windows()
    .holds(on_off!(open_folders_in_arke)),
    Row::new(
        (P::Integration, G::WindowsShell, 20),
        "win-e",
        "settings.win_e",
        startup::win_e,
    )
    .sub()
    .windows()
    // A key and an icon only Windows has.
    .when(|_| cfg!(windows))
    .holds(on_off!(win_e_opens_arke)),
    Row::new(
        (P::Integration, G::WindowsShell, 30),
        "external-location",
        "limen.external_location",
        startup::external_location,
    )
    .sub()
    .windows()
    .when(|_| cfg!(windows))
    .holds(on_off!(external_location)),
    Row::new(
        (P::Integration, G::WindowsShell, 40),
        "start-menu",
        startup::START_MENU_TITLE,
        startup::start_menu,
    )
    // The installer made its own shortcut; Arke's would only duplicate it.
    .when(|_| !crate::update::installed_by_setup())
    .windows()
    .holds(on_off!(start_menu)),
    // RouteLinks.
    Row::new(
        (P::Integration, G::RouteLinks, 10),
        "menu-jump",
        "settings.desktop_menu",
        super::navigation::menu_jump,
    ),
    Row::new(
        (P::Performance, G::Motion, 5),
        "window-motion",
        "studio.window_motion",
        super::performance::window_motion,
    )
    .words(&["dwm", "transitions"])
    .holds(studio_pref!(
        window_transitions,
        |s| if s.studio.window_transitions {
            t!("settings.theme_system")
        } else {
            t!("onboarding.off")
        }
    )),
    Row::new(
        (P::Performance, G::Motion, 10),
        "motion",
        "studio.motion",
        super::performance::animations,
    )
    .holds(studio_pref!(motion, |s| super::performance::motion_label(
        s.studio.motion
    ))),
    Row::new(
        (P::Performance, G::Motion, 20),
        "smooth-scroll",
        "studio.smooth",
        super::performance::smooth,
    )
    .holds(studio_pref!(smooth, |s| on_off(s.studio.smooth))),
    Row::new(
        (P::Performance, G::Motion, 30),
        "release-cache",
        "studio.release",
        super::performance::release,
    )
    .words(&["memory", "ram", "background", "cache"])
    .holds(studio_pref!(
        release,
        |s| super::performance::release_label(s.studio.release)
    )),
    Row::new(
        (P::History, G::Units, 10),
        "size-units",
        "settings.size_units",
        sorting::size_units,
    )
    .words(&["kb", "kib", "iec", "mib", "bytes"])
    .holds(Holds::Value(Value {
        report: |s| Some(said(s.size_notation())),
        differs: |s, d| s.size_notation() != d.size_notation(),
        copy: |to, from| to.set_size_notation(from.size_notation()),
        words: |s| label_of(&sorting::size_units_options(), &s.size_notation()),
    })),
    Row::new(
        (P::History, G::Units, 20),
        "kb-sizes",
        "settings.kb_sizes",
        sorting::kb_sizes,
    )
    .words(&["kb", "kilobytes", "explorer"])
    .holds(on_off!(kb_sizes)),
    Row::new(
        (P::History, G::Units, 30),
        "rate-units",
        "studio.net_unit",
        sorting::rate_units,
    )
    .words(&["mbps", "speed", "mb/s"])
    .holds(component!(network_bits, sorting::rate_options)),
    Row::new(
        (P::History, G::Units, 40),
        "dates",
        "settings.dates",
        sorting::dates,
    )
    .words(&["relative", "time"])
    .holds(Holds::Value(Value {
        report: |s| Some(said(s.date_notation())),
        differs: |s, d| s.date_notation() != d.date_notation(),
        copy: |to, from| to.set_date_notation(from.date_notation()),
        words: |s| label_of(&sorting::dates_options(), &s.date_notation()),
    })),
    // Ranking.
    Row::new(
        (P::History, G::Activity, 1),
        "record-history",
        "studio.record",
        super::activity::record,
    )
    .words(&["history", "privacy", "record"])
    .holds(history!(recording)),
    Row::new(
        (P::History, G::Ranking, 10),
        "search-history",
        "settings.search_history",
        search_page::history,
    )
    .holds(on_off!(search_history)),
    Row::new(
        (P::History, G::Ranking, 20),
        "remember-folders",
        "settings.remember_folders",
        search_page::remember_folders,
    )
    .sub()
    .words(&["history", "recent", "privacy"])
    .holds(on_off!(remember_folders)),
    Row::new(
        (P::History, G::Ranking, 30),
        "remember-commands",
        "settings.remember_commands",
        search_page::remember_commands,
    )
    .sub()
    .words(&["history", "recent", "palette", "privacy"])
    .holds(on_off!(remember_commands)),
    // Rules.
    Row::new(
        (P::History, G::Ranking, 40),
        "rank-files",
        "studio.file_rank",
        super::activity::files,
    )
    .sub()
    .when(|p| p.s.search_history)
    .holds(history!(files)),
    Row::new(
        (P::History, G::Ranking, 50),
        "keep-terms",
        "studio.terms",
        super::activity::terms,
    )
    .words(&["queries", "history", "recent searches"])
    .holds(history!(terms)),
    Row::new(
        (P::History, G::Stored, 1),
        "history-limits",
        "studio.keep_history",
        super::activity::limits,
    )
    .holds(Holds::Value(Value {
        report: |s| Some(said((s.studio.history.days, s.studio.history.limit))),
        differs: |s, d| {
            (s.studio.history.days, s.studio.history.limit)
                != (d.studio.history.days, d.studio.history.limit)
        },
        copy: |s, d| {
            s.studio.history.days = d.studio.history.days;
            s.studio.history.limit = d.studio.history.limit;
        },
        words: |s| {
            Cow::Owned(format!(
                "{} / {}",
                super::activity::when(s.studio.history.days),
                super::activity::sizes(s.studio.history.limit)
            ))
        },
    })),
    Row::new(
        (P::History, G::Stored, 2),
        "saved-history",
        "studio.saved",
        super::activity::saved,
    )
    .words(&["clear", "storage", "privacy", "history"]),
    Row::new(
        (P::Rules, G::Rules, 10),
        "folder-views",
        "settings.folder_views",
        super::rules::draw,
    )
    .holds(on_off!(remember_folder_views)),
    // Data.
    Row::new(
        (P::General, G::Data, 10),
        "backup",
        "backup.title",
        general::backup,
    )
    .words(&["export", "import"]),
    Row::new(
        (P::General, G::Data, 20),
        "reset-all",
        "settings.reset_all",
        reset::reset_all_row,
    )
    .words(&["defaults", "factory"]),
    // Menu.
    Row::new(
        (P::ContextMenu, G::Menu, 10),
        "desktop-menu",
        "settings.desktop_menu",
        startup::desktop_menu,
    )
    .words(&["desktop", "context menu", "right click"])
    .windows()
    .when(|_| cfg!(windows))
    .holds(on_off!(desktop_menu)),
    Row::new(
        (P::ContextMenu, G::Menu, 20),
        "menu-order",
        "menuorder.title",
        context_menu::customize,
    )
    .words(&["order", "separator", "hide", "reorder", "icons"])
    .holds(user_data!(menu_layout, menu_hidden, menu_pinned)),
    Row::new(
        (P::ContextMenu, G::Menu, 21),
        "menu-actions",
        "studio.quick_bar",
        context_menu::actions,
    )
    .words(&["quick", "buttons", "icons"])
    .holds(Holds::Value(Value {
        report: |s| Some(said(s.studio.buttons_at)),
        differs: |s, d| s.studio.buttons_at != d.studio.buttons_at,
        copy: |to, from| to.studio.buttons_at = from.studio.buttons_at,
        words: |s| label_of(&context_menu::place_options(), &s.studio.buttons_at),
    })),
    Row::new(
        (P::ContextMenu, G::Menu, 30),
        "expand-more-options",
        "settings.expand_more_options",
        context_menu::expand_more,
    )
    .words(&["more options", "show more options", "windows menu", "third party"])
    // Nothing to show in the menu while "More options" is hidden from it.
    .when(|p| !p.s.menu_hidden.iter().any(|k| k == "more_options"))
    .holds(on_off!(expand_more_options)),
    Row::new(
        (P::ContextMenu, G::Menu, 40),
        "copy-path-style",
        "settings.copy_path_style",
        context_menu::copy_path_style,
    )
    .words(&["copy as path", "quotes", "slash", "backslash"])
    .holds(plain!(copy_path_style, |s| label_of(
        &context_menu::copy_path_options(),
        &s.copy_path_style
    ))),
    Row::new(
        (P::ContextMenu, G::Menu, 50),
        "menu-appearance",
        "studio.menu_look",
        context_menu::appearance,
    )
    .words(&[
        "quick",
        "radius",
        "delay",
        "density",
        "acrylic",
        "mica",
        "opacity",
        "font size",
        "icons",
        "submenu",
    ])
    .holds(Holds::Value(Value {
        report: |s| Some(said((s.studio.menu, s.studio.delay_ms))),
        differs: |s, d| s.studio.menu != d.studio.menu || s.studio.delay_ms != d.studio.delay_ms,
        copy: |to, from| {
            to.studio.menu = from.studio.menu;
            to.studio.delay_ms = from.studio.delay_ms;
        },
        words: |s| label_of(&context_menu::surface_options(), &s.studio.menu.surface),
    })),
    // OwnCommands.
    Row::new(
        (P::ContextMenu, G::OwnCommands, 10),
        "own-commands",
        "owncmd.title",
        own_commands::draw,
    )
    .words(&["script", "program", "run", "arguments", "command line"])
    .holds(user_data!(commands)),
    // OpenWith.
    Row::new(
        (P::ContextMenu, G::OpenWith, 10),
        "context-menu",
        "settings.context_menu",
        context_menu::draw,
    )
    .holds(user_data!(open_with_extra)),
    // Tray.
    Row::new(
        (P::Tray, G::Tray, 10),
        "tray-icon",
        "settings.tray",
        startup::tray_icon,
    )
    .words(&["notification area", "system tray"])
    .holds(on_off!(tray_icon)),
    Row::new(
        (P::Tray, G::Tray, 20),
        "background-link",
        "settings.keep_running",
        super::navigation::background_jump,
    ),
    Row::new(
        (P::Tray, G::Tray, 30),
        "tray-reopen",
        "studio.tray_route",
        super::accessories::from_tray,
    )
    .when(|p| p.s.tray_icon)
    .holds(component!(from_tray, super::accessories::options_from_tray)),
    Row::new(
        (P::Tray, G::Tray, 40),
        "tray-click",
        "studio.tray_click",
        super::accessories::tray_action,
    )
    .when(|p| p.s.tray_icon)
    .holds(component!(
        tray_action,
        super::accessories::options_tray_action
    )),
    Row::new(
        (P::Tray, G::Tray, 50),
        "tray-summary",
        "studio.tray_hover",
        super::accessories::summary,
    )
    .when(|p| p.s.tray_icon)
    .holds(component!(summary)),
    Row::new(
        (P::Tray, G::Tray, 60),
        "tray-period",
        "studio.tray_period",
        super::accessories::interval,
    )
    .when(|p| p.s.tray_icon && p.s.studio.components.summary)
    .holds(component!(interval, super::accessories::options_interval)),
    // Transfer.
    Row::new(
        (P::Transfers, G::Transfer, 1),
        "transfer-panel",
        "studio.panel_mode",
        super::accessories::panel,
    )
    .holds(component!(panel, super::accessories::options_panel)),
    Row::new(
        (P::Transfers, G::Transfer, 2),
        "transfer-compact",
        "studio.compact",
        super::accessories::compact,
    )
    .holds(component!(compact)),
    Row::new(
        (P::Transfers, G::Transfer, 3),
        "transfer-speed",
        "studio.speed",
        super::accessories::speed,
    )
    .holds(component!(speed)),
    Row::new(
        (P::Transfers, G::Transfer, 4),
        "transfer-eta",
        "studio.eta",
        super::accessories::eta,
    )
    .holds(component!(eta)),
    Row::new(
        (P::Transfers, G::Transfer, 8),
        "transfer-notify",
        "studio.notify_job",
        super::accessories::notify,
    )
    .holds(component!(notify)),
    Row::new(
        (P::Transfers, G::Transfer, 9),
        "taskbar-progress",
        "studio.progress",
        super::accessories::taskbar,
    )
    .windows()
    .when(|_| cfg!(windows))
    .holds(component!(taskbar)),
    Row::new(
        (P::Transfers, G::Transfer, 20),
        "external-copy",
        "settings.external_copy",
        files::external_copy,
    )
    .holds(private!(external_copy, |s| command_words(&s.external_copy))),
    Row::new(
        (P::Transfers, G::Transfer, 21),
        "threshold-jump",
        "studio.thresholds",
        super::navigation::threshold_jump,
    ),
    Row::new(
        (P::Transfers, G::Transfer, 22),
        "copy-jump",
        "settings.group_file_ops",
        super::navigation::transfer_jump,
    ),
    // Programs.
    Row::new(
        (P::QuickPreview, G::Programs, 1),
        "quick-preview",
        "studio.quick",
        super::accessories::preview,
    )
    .holds(component!(preview)),
    Row::new(
        (P::QuickPreview, G::Programs, 2),
        "preview-key",
        "studio.preview_keys",
        super::accessories::preview_keys,
    )
    .words(&["quick look", "hotkey", "space"]),
    Row::new(
        (P::QuickPreview, G::Programs, 3),
        "preview-media",
        "studio.media",
        super::accessories::media,
    )
    .when(|p| p.s.studio.components.preview)
    .holds(component!(media)),
    Row::new(
        (P::QuickPreview, G::Programs, 4),
        "preview-text",
        "studio.documents",
        super::accessories::text,
    )
    .when(|p| p.s.studio.components.preview)
    .holds(component!(text)),
    Row::new(
        (P::QuickPreview, G::Programs, 5),
        "preview-archives",
        "studio.archive_list",
        super::accessories::archives,
    )
    .when(|p| p.s.studio.components.preview)
    .holds(component!(archives)),
    Row::new(
        (P::QuickPreview, G::Programs, 6),
        "preview-program",
        "studio.custom_viewer",
        super::accessories::allow_external,
    )
    .when(|p| p.s.studio.components.preview)
    .holds(component!(allow_external)),
    Row::new(
        (P::QuickPreview, G::Programs, 7),
        "preview-notify",
        "studio.send_change",
        super::accessories::send_selection,
    )
    .windows()
    .when(|p| {
        cfg!(windows) && p.s.studio.components.preview && p.s.studio.components.allow_external
    })
    .holds(component!(send_selection)),
    Row::new(
        (P::QuickPreview, G::Programs, 10),
        "external-preview",
        "settings.external_preview",
        files::external_preview,
    )
    .when(|p| p.s.studio.components.preview && p.s.studio.components.allow_external)
    .words(&["space", "quick look", "quicklook", "peek"])
    .holds(private!(external_preview, |s| command_words(
        &s.external_preview
    ))),
    Row::new(
        (P::QuickPreview, G::Programs, 20),
        "external-preview-switch",
        "settings.external_preview_switch",
        files::external_preview_switch,
    )
    .sub()
    // Sent through a Windows named pipe (`external.rs`), which only Windows has.
    .when(|p|cfg!(windows) && p.s.studio.components.preview && p.s.studio.components.allow_external && p.s.studio.components.send_selection)
    .holds(private!(external_preview_switch, |s| command_words(
        &s.external_preview_switch
    ))),
    // Thresholds. A pair of limits resets together, including its own delay.
    Row::new(
        (P::Thresholds, G::Thresholds, 1),
        "preview-thresholds",
        "studio.alert_preview",
        super::thresholds::preview,
    )
    .words(&["alert", "threshold", "warning"]),
    Row::new(
        (P::Thresholds, G::Thresholds, 2),
        "space-warning",
        "studio.disk_level",
        super::thresholds::space,
    )
    .holds(component!(@make disk, |s| on_off(s.studio.components.disk.enabled))),
    Row::new(
        (P::Thresholds, G::Thresholds, 3),
        "transfer-stall",
        "studio.warn_stall",
        super::thresholds::stalled,
    )
    .holds(component!(@make stalled, |s| on_off(s.studio.components.stalled.enabled))),
    Row::new(
        (P::Thresholds, G::Thresholds, 4),
        "transfer-failures",
        "studio.transfer_failures",
        super::thresholds::failures,
    )
    .holds(component!(@make failed, |s| on_off(s.studio.components.failed.enabled))),
    // AboutHead.
    Row::new(
        (P::About, G::AboutHead, 10),
        "about-header",
        "settings.about",
        about::header,
    ),
    Row::new(
        (P::About, G::AboutHead, 20),
        "update",
        "update.title",
        about::update,
    ),
    Row::new(
        (P::About, G::AboutHead, 25),
        "update-channel",
        "update.desc_short",
        about::channel,
    )
    .when(|_| crate::update::package_manager().is_none())
    .holds(plain!(limen_beta_updates, |s| s.update_channel().label())),
    Row::new(
        (P::About, G::AboutHead, 30),
        "whats-new",
        "whats_new.link",
        about::whats_new,
    ),
    // AboutRows.
    Row::new(
        (P::Updates, G::AboutRows, 10),
        "auto-update",
        "update.auto",
        about::automatic,
    )
    .when(|_| crate::update::package_manager().is_none())
    .holds(on_off!(update_auto)),
    Row::new(
        (P::Updates, G::AboutRows, 11),
        "update-download",
        "studio.prefetch",
        about::prefetch,
    )
    .when(|_| crate::update::package_manager().is_none())
    .holds(on_off!(update_download)),
    Row::new(
        (P::Updates, G::AboutRows, 12),
        "update-idle",
        "studio.idle",
        about::idle,
    )
    .when(|_| crate::update::package_manager().is_none())
    .holds(on_off!(update_idle)),
    Row::new(
        (P::Updates, G::AboutRows, 13),
        "update-notifications",
        "studio.notice",
        about::notifications,
    )
    .when(|_| cfg!(windows) && crate::update::package_manager().is_none())
    .holds(on_off!(update_notify)),
    Row::new(
        (P::Updates, G::AboutRows, 20),
        "whats-new-auto",
        "whats_new.auto",
        about::whats_new_auto,
    )
    .holds(on_off!(whats_new_auto)),
    // Download.
    Row::new(
        (P::Download, G::Download, 10),
        "update-route",
        "update.route",
        download::route,
    )
    // A package manager owns the update (and its route) when the exe lives in its folder.
    .when(|_| crate::update::package_manager().is_none())
    .holds(private!(update_route, download::via)),
    Row::new(
        (P::Download, G::Download, 20),
        "update-proxy",
        "studio.proxy",
        download::proxy,
    )
    .when(|_| crate::update::package_manager().is_none())
    .holds(plain!(update_without_proxy, download::proxy_label)),
    Row::new(
        (P::Download, G::Download, 30),
        "test-route",
        "studio.test_route",
        download::test_connection,
    )
    .when(|_| crate::update::package_manager().is_none()),
    // Support.
    Row::new(
        (P::Support, G::Support, 5),
        "support-source",
        "studio.support",
        about::resources,
    )
    .words(&["help", "guides", "shortcuts", "restore", "github"]),
    Row::new(
        (P::Support, G::Support, 10),
        "report",
        "report.title",
        about::report,
    ),
    // AboutAdvanced.
    Row::new(
        (P::Maintenance, G::AboutAdvanced, 10),
        "setup-guide",
        "onboarding.settings_title",
        about::setup_guide,
    ),
    Row::new(
        (P::Maintenance, G::AboutAdvanced, 12),
        "recovery-location",
        "studio.recovery_app",
        about::recovery,
    )
    .windows(),
    Row::new(
        (P::Maintenance, G::AboutAdvanced, 14),
        "maintenance-log",
        "studio.local_log",
        about::local_log,
    ),
    Row::new(
        (P::Maintenance, G::AboutAdvanced, 20),
        "settings-file",
        "settings.settings_file",
        about::settings_file,
    )
    .words(&["export", "import", "backup"]),
    Row::new(
        (P::Maintenance, G::AboutAdvanced, 30),
        "uninstall",
        "uninstall.title",
        about::uninstall,
    )
    // A portable copy has nothing to uninstall: deleting its folder removes it (#345).
    .when(|_| cfg!(windows) && !crate::paths::is_portable()),
    Row::new(
        (P::Maintenance, G::AboutAdvanced, 40),
        "quit-limen",
        "cmd.quit",
        about::quit,
    )
    .words(&["quit", "exit", "close"]),
    // License.
    Row::new(
        (P::License, G::License, 10),
        "licenses",
        "settings.licenses",
        about::licenses,
    ),
    Row::new(
        (P::License, G::License, 20),
        "library-notices",
        "studio.libraries",
        about::libraries,
    )
    .words(&["third-party", "notices", "license"]),
];

thread_local! {
    /// `Settings::default()`, made once: every row compares with it and resets to it.
    static DEFAULTS: Settings = Settings::default();
}

/// Runs `f` with the default settings.
pub(super) fn with_defaults<R>(f: impl FnOnce(&Settings) -> R) -> R {
    DEFAULTS.with(f)
}

/// The row named `key`.
pub(super) fn find(key: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.key == key)
}

/// Unlike ordinary preferences, a personal layout is never part of a bulk reset.
pub(super) fn custom_order(s: &Settings) -> bool {
    !s.menu_layout.is_empty() || !s.menu_hidden.is_empty()
}

/// The rows whose setting in `s` differs from the default: on `page`, or on every page but
/// those that change Windows itself ("Reset all" leaves them, [`Row::windows`]).
pub(super) fn changed(s: &Settings, page: Option<PageId>) -> Vec<&'static Row> {
    with_defaults(|d| {
        ROWS.iter()
            .filter(|r| page.map_or(!r.windows, |p| r.page == p))
            .filter(|r| r.value().is_some_and(|v| (v.differs)(s, d)))
            .collect()
    })
}

/// The rows a problem report has even at their defaults: most reports turn on what the window looks
/// like, how a folder opens and what the first window shows.
const IN_EVERY_REPORT: &[&str] = &[
    "language",
    "theme",
    "material",
    "file-icons",
    "density",
    "default-view",
    "sort-by",
    "sort-direction",
    "folders",
    "group-rows",
    "folder-views",
    "tabs",
    "start",
    "global-search",
];

/// The settings for a problem report: each row's stable name with its value, [`IN_EVERY_REPORT`]
/// first and then what differs from the defaults. No path, name or command line of the user's
/// ([`Value::report`]).
pub(in crate::workspace) fn report_summary(s: &Settings) -> String {
    let mut always = Vec::new();
    let mut changed = Vec::new();
    with_defaults(|d| {
        for row in ROWS {
            let value = match row.holds {
                Holds::Value(value) => value,
                Holds::UserData(differs) => {
                    if differs(s, d) {
                        changed.push(format!("{} (value left out)", row.key));
                    }
                    continue;
                }
                Holds::Nothing => continue,
            };
            let to = if IN_EVERY_REPORT.contains(&row.key) {
                &mut always
            } else if (value.differs)(s, d) {
                &mut changed
            } else {
                continue;
            };
            to.push(match (value.report)(s) {
                Some(said) => format!("{} {said}", row.key),
                None => format!("{} (value left out)", row.key),
            });
        }
    });
    if changed.is_empty() {
        changed.push("nothing".to_owned());
    }
    format!(
        "- {}\n- changed from the defaults: {}\n",
        always.join(", "),
        changed.join(", ")
    )
}

/// Copies the settings of `rows` from `from` into `to`.
pub(super) fn copy_rows(rows: &[&'static Row], to: &mut Settings, from: &Settings) {
    for row in rows {
        if row.key == "menu-order" {
            to.menu_layout.clone_from(&from.menu_layout);
            to.menu_hidden.clone_from(&from.menu_hidden);
        } else if let Some(value) = row.value() {
            (value.copy)(to, from);
        }
    }
}

/// A group's rows put in cards, from each row's sub-row mark and what it drew (`None`: not shown
/// here). A sub-row joins the card of the row before it, unless that row isn't shown: then it
/// starts a card of its own (the tint, on Windows 10 where there is no material), and the
/// sub-rows after it join that.
fn into_cards<T>(rows: impl IntoIterator<Item = (bool, Option<T>)>) -> Vec<Vec<T>> {
    let mut cards: Vec<Vec<T>> = Vec::new();
    // Whether the last card is the one a sub-row here belongs to.
    let mut joins = false;
    for (sub, drawn) in rows {
        let Some(drawn) = drawn else {
            if !sub {
                joins = false;
            }
            continue;
        };
        match cards.last_mut() {
            Some(card) if sub && joins => card.push(drawn),
            _ => cards.push(vec![drawn]),
        }
        joins = true;
    }
    cards
}

/// Draws page `page`: each of its groups with its rows, in their declared order. A row marked as
/// a sub-row joins the card of the row before it ([`into_cards`]).
pub(super) fn draw_page(
    page: PageId,
    p: &Page<'_>,
    cx: &mut Context<SettingsPanel>,
) -> Vec<AnyElement> {
    let mut out = Vec::new();
    for group in GROUPS.iter().filter(|g| g.page == page) {
        let mut members: Vec<&'static Row> = ROWS.iter().filter(|r| r.group == group.id).collect();
        members.sort_by_key(|r| r.order);
        let enabled = group.needs.is_none_or(|on| on(p.s));
        let cards = into_cards(
            members
                .into_iter()
                .map(|row| (row.sub, draw_row(row, group.look, enabled, p, cx))),
        );
        if cards.is_empty() {
            continue;
        }
        let rows: Vec<AnyElement> = cards
            .into_iter()
            .map(|parts| {
                let frame = match group.look {
                    Look::Boxed => crate::components::Card::frame().flex_none(),
                    Look::Bare => div().flex().flex_col(),
                };
                frame.children(parts).into_any_element()
            })
            .collect();
        let section = match group.look {
            Look::Boxed => group_with(group.title.map(|k| t!(k)), group.note.map(|k| t!(k)), rows),
            Look::Bare => div()
                .flex()
                .flex_col()
                .gap(theme::s_8())
                .children(rows)
                .into_any_element(),
        };
        out.push(needs(enabled, section));
    }
    out
}

/// Draws one row, unless it isn't shown here: the search notes it with its words, and one holding
/// a setting gets its "modified" bar, its "↺" and its menu (`reset.rs`).
fn draw_row(
    row: &'static Row,
    look: Look,
    enabled: bool,
    p: &Page<'_>,
    cx: &mut Context<SettingsPanel>,
) -> Option<AnyElement> {
    if row.shown.is_some_and(|shown| !shown(p)) {
        return None;
    }
    let mark = row
        .value()
        .map(|_| reset::Mark::new(row, row.modified(p.s), p.panel, cx));
    search::keywords(row.keywords);
    reset::begin(mark.clone());
    rows::begin_texts(row.key);
    let drawn = (row.draw)(p, cx);
    rows::end_texts();
    reset::end();
    search::keywords(&[]);
    let drawn = match mark {
        Some(mark) => reset::wrap(drawn, &mark, p.panel, cx),
        None => drawn,
    };
    let key = row.key;
    let reveal = std::rc::Rc::clone(&p.panel.nav.reveal);
    let content = div()
        .relative()
        .debug_selector(move || format!("settings-card {key}"))
        .child(drawn)
        .when(reveal.get() == Some(key), |d| {
            d.child(
                gpui::canvas(
                    move |bounds, window, cx| {
                        if reveal.get() == Some(key) {
                            reveal.set(None);
                            super::performance::reveal(bounds, window, cx);
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(rows::card_min_h()),
            )
        })
        .when(look == Look::Boxed, gpui::Styled::overflow_hidden);
    if !enabled || key.starts_with("portable-") {
        return Some(content.into_any_element());
    }

    // Include the gap in the same hover group. Moving from the label to the pin must
    // not hide it. The reset stripe and search target stay on the card itself.
    let name = gpui::SharedString::from(format!("studio-card-{key}"));
    let pin = super::navigation::pin_action(row, p.s)
        .into_div()
        .size(theme::s_24())
        .opacity(0.)
        .group_hover(name.clone(), |d| d.opacity(1.))
        .focus(|d| d.opacity(1.));
    Some(
        div()
            .relative()
            .group(name)
            .ml(-rows::pin_gutter())
            .pl(rows::pin_gutter())
            .child(content)
            .child(rows::pin_slot(row.sub).child(pin))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group_of(id: GroupId) -> &'static GroupDef {
        GROUPS
            .iter()
            .find(|g| g.id == id)
            .expect("every group is listed")
    }

    /// The pages are listed in the order of [`PageId`], so `ix` is the place in the list.
    #[test]
    fn pages_are_in_their_order() {
        for (ix, page) in PAGES.iter().enumerate() {
            assert_eq!(page.id.ix(), ix);
        }
        assert_eq!(PAGES[0].id, PageId::Appearance);
        assert_eq!(PAGES.last().unwrap().id, PageId::License);
        for hub in [Hub::Settings, Hub::Components, Hub::Product] {
            assert!(PAGES.iter().any(|page| page.hub == hub));
        }
    }

    /// Each row is on the page of its group, the table runs page by page and group by group in
    /// the order the groups are listed, with the orders rising in a group, and no key is used
    /// twice.
    #[test]
    fn rows_are_declared_in_the_order_drawn() {
        let group_at = |id: GroupId| GROUPS.iter().position(|g| g.id == id).unwrap_or(usize::MAX);
        let mut keys = std::collections::HashSet::new();
        let mut last: Option<(usize, usize, u16)> = None;
        for row in ROWS {
            assert!(keys.insert(row.key), "{} is used twice", row.key);
            let group = group_of(row.group);
            assert_eq!(group.page, row.page, "{} is on its group's page", row.key);
            let at = (row.page.ix(), group_at(row.group), row.order);
            if let Some(before) = last {
                assert!(before < at, "{} comes after the row before it", row.key);
            }
            last = Some(at);
        }
        // Every group of a page comes before the next page's.
        let pages: Vec<usize> = GROUPS.iter().map(|g| g.page.ix()).collect();
        assert!(pages.is_sorted(), "{pages:?}");
    }

    /// Each setting remains attached to its owner across search, pins and the scrolling page.
    #[test]
    fn rows_that_read_as_options_of_another_are_placed_on_purpose() {
        let by_key = |key: &str| find(key).expect("the row exists");
        assert!(!by_key("status-chip").sub);
        assert_eq!(by_key("status-chip").group, by_key("show-checkboxes").group);
        let follows = |key, parent| {
            let keys: Vec<_> = ROWS.iter().map(|r| r.key).collect();
            assert!(
                keys.windows(2).any(|w| w == [parent, key]),
                "{key} after {parent}"
            );
        };
        follows("text-size", "font-weight");
        follows("mono-font", "text-size");
        follows("transfer-notify", "transfer-eta");
        follows("threshold-jump", "external-copy");
        follows("update-channel", "update");
        follows("whats-new", "update-channel");
        assert!(by_key("text-size").sub);
        assert!(!by_key("whats-new").sub);
        assert_eq!(by_key("update-channel").page, PageId::About);
        assert_eq!(by_key("whats-new-auto").page, PageId::Updates);
        assert_eq!(by_key("whats-new").group, by_key("update").group);
        assert_eq!(by_key("update-route").page, PageId::Download);
        assert_eq!(by_key("desktop-menu").page, PageId::ContextMenu);
        for key in ["settings-file", "uninstall"] {
            assert_eq!(by_key(key).group, GroupId::AboutAdvanced, "{key}");
            assert!(!by_key(key).sub, "{key}");
        }
    }

    /// Nothing differs from the defaults in the defaults, and copying the defaults into changed
    /// settings makes each row equal again.
    #[test]
    fn a_reset_puts_every_value_back() {
        let defaults = Settings::default();
        assert!(changed(&defaults, None).is_empty());
        let mut s = Settings {
            show_hidden: true,
            sort_by: arke_core::SortColumn::Size,
            theme: crate::settings::ThemeMode::Dark,
            show_created: true,
            external_copy: "copy.exe".to_owned(),
            ..Settings::default()
        };
        let rows = changed(&s, None);
        let keys: Vec<&str> = rows.iter().map(|r| r.key).collect();
        assert_eq!(
            keys,
            [
                "theme",
                "show-hidden",
                "sort-by",
                "columns",
                "external-copy"
            ]
        );
        assert_eq!(
            changed(&s, Some(PageId::Browsing))
                .iter()
                .map(|r| r.key)
                .collect::<Vec<_>>(),
            ["show-hidden", "sort-by", "columns"]
        );
        copy_rows(&rows, &mut s, &defaults);
        assert!(changed(&s, None).is_empty());
    }

    /// A report has the rows that always count, with their values, and of the others only those
    /// that were changed.
    #[test]
    fn a_report_has_what_was_changed() {
        let report = report_summary(&Settings::default());
        for key in IN_EVERY_REPORT {
            let row = find(key).expect("the row exists");
            let value = row.value().expect("it holds a setting");
            let said = with_defaults(|d| (value.report)(d)).expect("its value isn't private");
            assert!(report.contains(&format!("{key} {said}")), "{key}: {report}");
        }
        assert!(report.ends_with("\n- changed from the defaults: nothing\n"));

        let s = Settings {
            show_hidden: true,
            text_size: Some(125),
            default_view: crate::explorer::ViewMode::Icons,
            show_created: true,
            language: Language::of("zh-TW").expect("a language"),
            ..Settings::default()
        };
        let report = report_summary(&s);
        for said in [
            "language zh-TW,",
            "theme System,",
            ", default-view Icons ",
            "- changed from the defaults: text-size Some(125), show-hidden true, columns ",
        ] {
            assert!(report.contains(said), "{said}: {report}");
        }
        assert!(report.contains(" Created"), "the columns shown: {report}");
        assert!(!report.contains("show-extensions"), "as it was: {report}");
    }

    /// The theme and the dark style are rows of their own: each is marked and reset on its own,
    /// and resetting one leaves the other.
    #[test]
    fn theme_and_dark_style_reset_apart() {
        use crate::settings::{DarkShade, ThemeMode};
        let defaults = Settings::default();
        let mut s = Settings {
            theme: ThemeMode::Dark,
            dark_shade: DarkShade::Gray,
            ..Settings::default()
        };
        let keys = |s: &Settings| {
            changed(s, Some(PageId::Appearance))
                .iter()
                .map(|r| r.key)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&s), ["theme", "dark-style"]);
        let dark_style = find("dark-style").expect("the dark style is a row");
        copy_rows(&[dark_style], &mut s, &defaults);
        assert_eq!(s.theme, ThemeMode::Dark, "the theme stays");
        assert_eq!(s.dark_shade, DarkShade::Black);
        assert_eq!(keys(&s), ["theme"]);
    }

    /// The parts of Home are marked and reset one by one (#1551), by the user's own choice: what
    /// the sidebar hides isn't a change in Home's rows, and the recent files keep their switch.
    #[test]
    fn home_parts_reset_on_their_own() {
        let defaults = Settings::default();
        let mut s = Settings::default();
        s.set_home_shows(HomePart::Drives, false);
        s.set_home_shows(HomePart::Recent, false);
        s.set_hidden(crate::settings::SidebarSection::Favorites, true);
        let keys = |s: &Settings| {
            changed(s, Some(PageId::SidebarHome))
                .iter()
                .map(|r| r.key)
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(&s), ["home-drives", "home-recent-files"]);
        let drives = find("home-drives").expect("a row");
        copy_rows(&[drives], &mut s, &defaults);
        assert!(s.home_shows(HomePart::Drives));
        assert!(!s.home_recent_files, "the recent files stay off");
        assert_eq!(keys(&s), ["home-recent-files"]);
        let heading = find("home-shown").expect("a row");
        assert!(!heading.sub && find("home-favorites").is_some_and(|r| r.sub));
    }

    /// A sub-row joins the card of the row before it; when that row isn't shown it starts a card
    /// of its own, which the sub-rows after it join (the tint on Windows 10, with no material).
    #[test]
    fn a_sub_row_of_a_hidden_row_starts_a_card() {
        assert_eq!(
            into_cards([(false, Some(1)), (true, Some(2)), (false, Some(3))]),
            [vec![1, 2], vec![3]]
        );
        assert_eq!(
            into_cards([
                (false, Some(1)),
                (false, None),
                (true, Some(2)),
                (true, Some(3))
            ]),
            [vec![1], vec![2, 3]]
        );
        // A sub-row not shown changes nothing for the next one.
        assert_eq!(
            into_cards([(false, Some(1)), (true, None), (true, Some(2))]),
            [vec![1, 2]]
        );
    }

    /// "Reset all" keeps the Windows integration choices, including the desktop menu.
    /// "Reset this page" can still reset those choices directly.
    #[test]
    fn reset_all_leaves_windows_integration() {
        let defaults = Settings::default();
        let s = Settings {
            open_folders_in_arke: !defaults.open_folders_in_arke,
            win_e_opens_arke: !defaults.win_e_opens_arke,
            external_location: !defaults.external_location,
            desktop_menu: !defaults.desktop_menu,
            start_menu: !defaults.start_menu,
            autostart: !defaults.autostart,
            keep_running: !defaults.keep_running,
            show_hidden: !defaults.show_hidden,
            ..Settings::default()
        };
        let keys = |rows: Vec<&'static Row>| rows.iter().map(|r| r.key).collect::<Vec<_>>();
        assert_eq!(keys(changed(&s, None)), ["show-hidden"]);
        assert_eq!(
            keys(changed(&s, Some(PageId::ContextMenu))),
            ["desktop-menu"]
        );
        assert_eq!(
            keys(changed(&s, Some(PageId::Integration))),
            ["takeover", "win-e", "external-location", "start-menu"]
        );
    }

    /// "Reset all" leaves the user's own data: the favorites, the context menu, the shortcuts,
    /// the search exclusions, the window's place and the regions as arranged (the sections, the
    /// pane bar's and the navigation group's buttons, `layout.rs`) aren't settings of any row.
    #[test]
    fn user_data_is_no_setting() {
        let defaults = Settings::default();
        let mut s = Settings {
            favorites: Some(vec![std::path::PathBuf::from(r"C:\w")]),
            menu_hidden: vec!["copy-path".to_owned()],
            search_excluded: vec![std::path::PathBuf::from(r"C:\big")],
            show_hidden: true,
            hidden_sections: vec![crate::settings::SidebarSection::Network],
            sidebar_order: vec!["tabs".to_owned()],
            pane_bar_order: vec!["delete".to_owned()],
            pane_bar_hidden: vec!["cut".to_owned()],
            nav_hidden: vec!["refresh".to_owned()],
            ..Settings::default()
        };
        s.shortcuts
            .insert("go_up".to_owned(), vec!["alt-u".to_owned()]);
        let before = s.clone();
        copy_rows(&changed(&s, None), &mut s, &defaults);
        assert!(!s.show_hidden);
        assert_eq!(s.favorites, before.favorites);
        assert_eq!(s.menu_hidden, before.menu_hidden);
        assert_eq!(s.shortcuts, before.shortcuts);
        assert_eq!(s.search_excluded, before.search_excluded);
        assert_eq!(s.hidden_sections, before.hidden_sections);
        assert_eq!(s.sidebar_order, before.sidebar_order);
        assert_eq!(s.pane_bar_order, before.pane_bar_order);
        assert_eq!(s.pane_bar_hidden, before.pane_bar_hidden);
        assert_eq!(s.nav_hidden, before.nav_hidden);
    }

    /// Every value says its words, so "Reset to default" names the default.
    #[test]
    fn every_default_has_words() {
        with_defaults(|d| {
            for row in ROWS {
                if let Some(value) = row.value() {
                    let words = (value.words)(d);
                    // The columns' and a background image's defaults are a list and "None".
                    assert!(
                        !words.is_empty(),
                        "{} has no words for its default",
                        row.key
                    );
                }
            }
        });
    }
}
