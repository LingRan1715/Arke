// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings page (Ctrl+,, the sidebar Settings entry, or the title bar context menu).
//!
//! The settings window has its own navigation. File tabs and the sidebar stay alive in the
//! workspace and can be shown temporarily without updating their saved layout.
//!
//! Every change applies immediately and autosaves (`SettingsStore`); there is no Apply button.
//! Toggles found elsewhere (tab layout, density, preview pane, whole-PC search) are mirrored here.
//!
//! Switching tabs or navigating from the sidebar closes the page.
//!
//! The page is a view of its own, [`SettingsPanel`]: it keeps what it shows (the category, the
//! expanded cards, the dropdown, the text boxes, the search) and watches the settings itself.
//! What only the window can do (closing the page, showing a file in a tab, the file picker, What's
//! New) it asks for with a [`SettingsEvent`]. Which rows each page has, in which group and order,
//! is one table (`registry.rs`); the modules (`appearance.rs`, `files.rs`, ...) draw the rows
//! with `rows.rs`, and `reset.rs` marks and resets the ones that differ from their defaults.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, Bounds, Context, Entity, FocusHandle, Focusable as _, KeyBinding, Pixels,
    ScrollHandle, SharedString, Subscription, UniformListScrollHandle, WeakEntity, Window, actions,
    div, point, prelude::*, px, svg,
};

use super::Workspace;
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::keynav::KeyStop as _;
use crate::redraw::Stores;
use crate::scrollbar::ScrollbarDrag;
use crate::settings::{Accent, NewTabAction, Settings, SettingsStore, StartLocation};
use crate::text_input::TextInput;
use crate::theme;

mod about;
mod access;
mod accessories;
mod activity;
pub(in crate::workspace) use access::Access;
mod appearance;
mod arrangement;
mod backup;
mod colors;
mod context_menu;
mod download;
mod exclude_box;
mod files;
mod general;
mod navigation;
mod performance;
pub(in crate::workspace) use general::language_options;
mod own_commands;
mod registry;
mod reset;
mod rows;
mod rules;
mod scroll;
mod search;
mod search_page;
mod sections;
mod shortcuts;
mod sorting;
mod startup;
mod styles;
mod tabs_sidebar;
mod thresholds;
mod tiles;

use registry::{PAGES, PageDef};

pub(in crate::workspace) use registry::report_summary;

pub(crate) use rows::flyout_switch;
// The About page's removal card is the only user outside; it is Windows-only.
#[cfg(windows)]
pub(in crate::workspace) use rows::card;
pub(in crate::workspace) use rows::{
    Ui, card_min_h, choice_with, expander, group, readable, row_control, row_icon, row_text, set,
    text_button,
};
pub(in crate::workspace) use startup::{AUTOSTART_TITLE, START_MENU_TITLE};
pub(in crate::workspace) use tiles::{
    Held, OnPick, TileLook, radio_group_with, theme_tiles, tile_with,
};

actions!(
    workspace,
    [
        OpenSettings,
        CloseSettings,
        DropdownUp,
        DropdownDown,
        DropdownHome,
        DropdownEnd,
        DropdownAccept,
        NextControl,
        PrevControl,
        OtherArea
    ]
);

/// Max width of the card column, centered in the content area so wide windows don't leave one
/// side empty.
fn page_max_w() -> gpui::Pixels {
    crate::theme::scaled_px(1040.)
}

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseSettings, Some("SettingsPage")),
        KeyBinding::new("up", DropdownUp, Some("SettingsPage")),
        KeyBinding::new("down", DropdownDown, Some("SettingsPage")),
        KeyBinding::new("home", DropdownHome, Some("SettingsPage")),
        KeyBinding::new("end", DropdownEnd, Some("SettingsPage")),
        KeyBinding::new("enter", DropdownAccept, Some("SettingsPage")),
        KeyBinding::new("tab", NextControl, Some("SettingsPage")),
        KeyBinding::new("shift-tab", PrevControl, Some("SettingsPage")),
        KeyBinding::new("f6", OtherArea, Some("SettingsPage")),
        KeyBinding::new("shift-f6", OtherArea, Some("SettingsPage")),
    ]);
    reset::bind_keys(cx);
    sorting::bind_keys(cx);
}

/// The Settings page open in a tab: which tab owns it (it closes if that tab's folder changes)
/// and the view that draws it.
pub(super) struct SettingsPage {
    /// Settings is a tab, as in Files; this is the owning tab.
    pub(super) owner: super::pages::Owner,
    pub(super) panel: Entity<SettingsPanel>,
    /// The panel's focus, for the window's focus moves without reading the panel.
    pub(super) focus: FocusHandle,
    /// What the panel asks of the window.
    _events: Subscription,
}

/// What the Settings page asks of the window it is in: what touches tabs, panes or the window's
/// file picker. The workspace subscribes to these.
pub(super) enum SettingsEvent {
    /// Esc with nothing open on the page: leave it.
    Close,
    Chrome,
    /// Leave the page and show this file, selected, in the active tab (the settings file, an
    /// export, the log).
    Reveal(PathBuf),
    /// The Windows "Open" dialog for a Browse button.
    Browse(Browse),
    /// What's New, from About or an update's notes.
    WhatsNew(super::whats_new_page::Mode),
    /// Export the settings to the active tab's Downloads folder.
    Export,
    ExportStyle(crate::settings::style::NamedStyle),
    /// A "Report a problem" button: copying and saving use the active tab's shell and folders.
    Report(super::report_page::ReportAction),
    /// Appearance › Layout › "Edit layout": leave the page, so a folder's panes and bars are
    /// drawn, and open the layout editor over them.
    EditLayout,
}

impl gpui::EventEmitter<SettingsEvent> for SettingsPanel {}

/// The Settings page's own state, drawn as a view of its own (see the module docs).
pub(crate) struct SettingsPanel {
    /// The window it is in: its title bar's drag areas and tab strip are the window's.
    workspace: WeakEntity<Workspace>,
    /// The window's file system, which the background image's thumbnail is read from.
    fs: Arc<dyn arke_core::Fs>,
    /// The window's shell, which writes dates the way the file list does (About › Last checked).
    shell: Arc<dyn crate::shell::Shell>,
    pub(super) focus: FocusHandle,
    /// The categories, one tab stop: Up and Down pick the category (#322).
    nav: navigation::Navigation,
    nav_focus: FocusHandle,
    hubs_focus: FocusHandle,
    section_focus: Vec<FocusHandle>,
    /// The categories with their names open over the page while the pointer rests on them as
    /// icons (#772), as the collapsed sidebar opens over the content.
    nav_flyout: NavFlyout,
    /// The theme tiles and the accent swatches, one tab stop each (#322).
    radios: [FocusHandle; 9],
    library: styles::Library,
    style_name: Entity<TextInput>,
    scroll: ScrollHandle,
    flow: sections::Flow,
    scrollbar_drag: ScrollbarDrag,
    /// The report text box in About › Report a problem, which scrolls inside the page.
    report_scroll: ScrollHandle,
    report_scrollbar: ScrollbarDrag,
    /// Accent hex input (`#RRGGBB`).
    accent_input: Entity<TextInput>,
    channels: [Entity<TextInput>; 6],
    sample: colors::Sample,
    /// Expanded cards.
    expanded: HashSet<&'static str>,
    /// Background image path input.
    image_input: Entity<TextInput>,
    /// Installed fonts, listed in the background when the page opens.
    fonts: Rc<Vec<SharedString>>,
    /// The chosen font and the weights it comes in, read in the background.
    font_weights: (SharedString, Rc<Vec<(u16, String)>>),
    /// Selected category index.
    category: usize,
    /// Redraws the Search page now and then while it is open, so the index status follows the
    /// index (`search_page::index_status`). Dropped when another category is shown.
    index_watch: Option<gpui::Task<()>>,
    /// The busiest folders as the Search page lists them: what was there when the page was
    /// shown, until "Show the latest" or another category (the list doesn't move while it is
    /// looked at).
    hot_shown: RefCell<Vec<(std::path::PathBuf, u32)>>,
    /// The busiest folders ticked to be excluded together.
    hot_checked: RefCell<Vec<std::path::PathBuf>>,
    /// The Search page lists the default exclusions (they are folded away otherwise).
    defaults_open: std::cell::Cell<bool>,
    /// The Search page's box that finds a folder to leave out.
    exclude_box: exclude_box::ExcludeBox,
    /// Settings import path input; the last export/import result is in `backup`.
    import_input: Entity<TextInput>,
    /// Path input for adding an "Open with" app.
    app_input: Entity<TextInput>,
    /// The keyboard on the rows of the "Open with" programs (#836).
    menu_rows: super::menuprefs::RowKeys,
    preview_limits: bool,
    /// Context menu › Custom commands: the form, and the keyboard on the rows.
    own_commands: own_commands::OwnCommands,
    /// The full order editor is part of the Context menu card while expanded.
    pub(super) menu_editor: Option<super::menu_editor::Editor>,
    rules: rules::Editor,
    history: activity::Editor,
    pub(super) overview: super::menu_editor::overview::Overview,
    /// About › Updates: the download route (`update_route.rs`).
    route_input: Entity<TextInput>,
    download: download::Editor,
    access: Access,
    /// The external copy and preview programs' command lines (`external.rs`).
    copy_input: Entity<TextInput>,
    preview_input: Entity<TextInput>,
    /// The message the external preview program is sent when the selection changes.
    switch_input: Entity<TextInput>,
    /// The language the boxes' placeholders are in ([`Self::translate_boxes`]).
    boxes_language: crate::settings::Language,
    /// Keyboard shortcuts: search and the key being recorded.
    shortcuts: shortcuts::Page,
    backup: Option<backup::BackupNote>,
    /// Open dropdown.
    dropdown: Option<rows::Dropdown>,
    /// Scroll position of a long dropdown list (fonts), so the open list can show the selection.
    list_scroll: UniformListScrollHandle,
    /// The scrollbar of that list.
    list_scrollbar: ScrollbarDrag,
    /// The open dropdown's list, as last drawn, for the window it is shown in.
    dropdown_panel: Rc<RefCell<Option<rows::PanelBuilder>>>,
    /// Which dropdown it is (`Single::serial`), 0 while none is open.
    dropdown_shown: Rc<Cell<u64>>,
    /// Where each dropdown's button is in the window.
    dropdown_buttons: Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>,
    /// The window the open dropdown's list is shown in, which the workspace draws again first
    /// thing next frame. Shared with it, so the list also goes once the page is gone.
    dropdown_window: Rc<Cell<Option<gpui::AnyWindowHandle>>>,
    /// Thumbnail of the background image, decoded in the background when it changes.
    backdrop: Option<appearance::BackdropThumb>,
    /// Whether a slider (the background's opacity, the default icon size) is being dragged.
    slider_drag: Rc<Cell<bool>>,
    /// The details columns' labels while one is dragged or moved by key (#2229).
    column_moves: sorting::ColumnMoves,
    /// "Remove Arke from this PC" confirmation, when open.
    #[cfg(windows)]
    pub(super) uninstall: Option<super::uninstall_page::UninstallAsk>,
    /// The confirmation, cancelled and fading out.
    #[cfg(windows)]
    pub(super) uninstall_closing:
        Option<crate::motion::Leaving<super::uninstall_page::UninstallAsk>>,
    /// Whether Windows sends the taskbar's File Explorer icon straight to File Explorer, read once
    /// when the page opens (#1281); Integration says so under "Open folders in Arke".
    pub(super) direct_launch: bool,
    /// The search box in the title bar and what it found (#400).
    search: search::Search,
    /// Each modified row's "↺" focus, made the first time the row is modified (`reset.rs`).
    reset_keys: RefCell<HashMap<&'static str, FocusHandle>>,
    /// Where each modified row is in the window, for its menu to open under it.
    row_bounds: Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>,
    /// The row whose menu is open (the dropdown `reset::ROW_MENU`).
    row_menu: Option<&'static registry::Row>,
    /// "Reset all" (General › Settings data), "Reset this page" and the "Undo" after either:
    /// the keyboard goes back to them.
    reset_all_focus: FocusHandle,
    page_reset_focus: Vec<FocusHandle>,
    undo_focus: FocusHandle,
    /// The reset's confirmation, when open, and one cancelled, fading out.
    reset_ask: Option<reset::ResetAsk>,
    reset_closing: Option<crate::motion::Leaving<reset::ResetAsk>>,
    /// The reset just done, for its "Undo".
    reset_note: Option<reset::ResetNote>,
    /// Appearance › Layout: the arrangement before "Reset layout", for its "Undo".
    layout_undo: Option<crate::layout::Snapshot>,
    /// "Edit layout", "Reset layout" and the "Undo" after it: the keyboard goes back to them when
    /// the control it was on goes away.
    layout_edit_focus: FocusHandle,
    layout_reset_focus: FocusHandle,
    layout_undo_focus: FocusHandle,
    /// The text boxes' events, and the settings, which the page redraws for.
    _subscriptions: Vec<Subscription>,
}

/// What a Browse button picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Browse {
    BackgroundImage,
    OpenWithProgram,
    /// The program of the custom command being written.
    CommandProgram,
    ImportSettings,
    ImportStyle,
    RuleFolder,
    /// The folder new windows open on (#1841).
    StartFolder,
    /// The folder new tabs open on (#781).
    NewTabFolder,
}

impl Browse {
    fn request(self, s: &Settings, downloads: Option<PathBuf>) -> crate::shell::PickRequest {
        let folder_request = |folder: &Option<PathBuf>| crate::shell::PickRequest {
            folders: true,
            title: t!("settings.folder_to_open").into_owned(),
            folder: folder.clone(),
            ..Default::default()
        };
        let (title, filter_name, patterns, folder) = match self {
            Self::RuleFolder => return folder_request(&None),
            Self::StartFolder => return folder_request(&s.start_folder),
            Self::NewTabFolder => return folder_request(&s.new_tab_folder),
            Self::BackgroundImage => (
                t!("settings.background_pick_title"),
                t!("settings.filter_images"),
                "*.png;*.jpg;*.jpeg;*.jfif;*.gif;*.bmp;*.webp;*.tif;*.tiff",
                s.background_image
                    .as_deref()
                    .and_then(std::path::Path::parent)
                    .map(PathBuf::from),
            ),
            Self::OpenWithProgram => (
                t!("openwith.pick_title"),
                t!("openwith.filter"),
                "*.exe",
                None,
            ),
            Self::CommandProgram => (
                t!("openwith.pick_title"),
                t!("owncmd.filter"),
                "*.exe;*.bat;*.cmd;*.ps1",
                None,
            ),
            // Exports land in Downloads, so start there.
            Self::ImportStyle => (
                t!("studio.import_theme"),
                t!("studio.presets"),
                "*.json",
                downloads,
            ),
            Self::ImportSettings => (
                t!("backup.pick_title"),
                t!("backup.filter"),
                "*.json",
                downloads,
            ),
        };
        crate::shell::PickRequest {
            folders: false,
            title: title.into_owned(),
            filter_name: filter_name.into_owned(),
            patterns: patterns.to_owned(),
            folder,
        }
    }
}

/// Below this window width the category list shows icons only.
fn nav_compact_below() -> gpui::Pixels {
    crate::theme::width_for_text(1040.)
}
fn nav_w() -> gpui::Pixels {
    crate::theme::width_for_text(204.)
}
fn nav_w_compact() -> gpui::Pixels {
    crate::theme::scaled_px(56.)
}

/// The line that sets the last category, about Arke itself, apart from the settings.
fn nav_line() -> AnyElement {
    div()
        .flex_none()
        .h(px(1.))
        .mx(theme::s_12())
        .my(theme::s_4())
        .bg(theme::line())
        .into_any_element()
}

/// The categories' names open over the page while the pointer rests on their icons (#772).
#[derive(Default)]
struct NavFlyout {
    /// Shown over the page.
    open: bool,
    /// Bumped by every move over the icons and by leaving them, so a pending open no longer
    /// wanted drops.
    rest: u64,
    /// A close is pending (the pointer is outside the open names).
    closing: bool,
    /// Bumped when a close is asked for or the pointer comes back, so a pending close no longer
    /// wanted drops.
    close: u64,
}

/// How the categories are drawn.
#[derive(Clone, Copy)]
enum NavLook {
    /// The list itself: icons only (`compact`); `held` while it has the keyboard, `ring` with
    /// its focus ring shown.
    List {
        compact: bool,
        held: bool,
        ring: bool,
    },
    /// The names' flyout over the page.
    Flyout,
}

/// The categories' column: the list, or its flyout over the page laid out the same way, so each
/// name's row is where its icon is.
fn nav_column(column: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    column
        .h_full()
        .p(theme::s_8())
        .flex()
        .flex_col()
        .gap(theme::s_2())
}

/// One category's row: its icon, and its name unless the list is icons only. As tall as the
/// sidebar's rows. The current page keeps its leading mark in the compact navigation too.
fn nav_category(
    ix: usize,
    def: &PageDef,
    on: bool,
    look: NavLook,
    mark: &crate::motion::Glide<navigation::Location>,
    cx: &mut Context<SettingsPanel>,
) -> AnyElement {
    let title = page_title(def);
    let (compact, flyout, held, ring) = match look {
        NavLook::List {
            compact,
            held,
            ring,
        } => (compact, false, held, ring),
        NavLook::Flyout => (false, true, false, false),
    };
    let id = if flyout {
        ("settings-category-flyout", ix)
    } else {
        ("settings-category", ix)
    };
    div()
        .id(id)
        // The flyout repeats the list for the pointer; a screen reader has the list itself.
        .when(!flyout, |d| {
            d.a11y_lazy(gpui::Role::Tab, {
                let title = title.clone();
                move || title.to_string()
            })
            .aria_selected(on)
            // Read as focused while the categories have the focus, not while a control on the
            // page under them does.
            .when(
                on && held,
                gpui::StatefulInteractiveElement::aria_active_descendant,
            )
        })
        .when(on && ring, |d| d.shadow(theme::focus_ring()))
        .relative()
        .h(theme::h_row_side())
        .flex_none()
        .debug_selector(move || format!("settings-category-{ix}"))
        .px(theme::s_12())
        .flex()
        .items_center()
        .gap(theme::s_8())
        .rounded(theme::r_8())
        .cursor_pointer()
        .when(on, |d| navigation::selected_row(d, mark).text_color(theme::text()))
        .when(!on, |d| {
            d.text_color(theme::text_muted())
                .hover(|s| s.bg(theme::wash()).text_color(theme::text()))
        })
        .child(
            svg()
                .path(def.icon.path())
                .flex_none()
                .size(theme::icon())
                .text_color(if on {
                    theme::text()
                } else {
                    theme::text_subtle()
                }),
        )
        .when(!compact, |d| {
            d.child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(title),
            )
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            this.show_category(ix, cx);
        }))
        .into_any_element()
}

/// A focus handle Tab stops at (#322): a tracked handle is a tab stop by its own setting, not
/// the element's.
fn stop_handle(cx: &mut App) -> FocusHandle {
    cx.focus_handle().tab_index(0).tab_stop(true)
}

/// What a page draws from: the settings, the panel's state, the dropdowns' context and the
/// window.
pub(super) struct Page<'a> {
    pub(super) s: &'a Settings,
    pub(super) panel: &'a SettingsPanel,
    pub(super) ui: &'a Ui,
    pub(super) window: &'a Window,
}

/// The import action opens the backup group, wherever it appears in the rail.
fn backup_index() -> usize {
    registry::PageId::General.ix()
}

/// A category's name in the UI language.
fn page_title(def: &PageDef) -> SharedString {
    SharedString::from(t!(def.title).into_owned())
}

impl Workspace {
    pub(super) fn open_settings(
        &mut self,
        _: &OpenSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = self.pages.settings.as_ref().map(|p| p.owner.clone());
        if self.go_to_page(existing.as_ref(), window, cx) {
            return;
        }
        // Open in a new tab as Files does, keeping the folder tab.
        self.open_page_tab(window, cx);
        self.show_settings(window, cx);
    }

    /// Whether the active tab shows Settings' page with the update card.
    pub(super) fn update_card_shown(&self, cx: &App) -> bool {
        self.settings_open()
            && self.pages.settings.as_ref().is_some_and(|page| {
                let panel = page.panel.read(cx);
                panel.nav.list.is_none() && panel.category == registry::PageId::About.ix()
            })
    }

    /// Opens Settings on the page that says what Home shows (the button of a Home with every part
    /// hidden, #1551).
    pub(super) fn open_settings_for_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_on(registry::PageId::SidebarHome, window, cx);
    }

    /// Opens Settings on the context menu's page, where one's own commands are.
    pub(super) fn open_settings_for_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_on(registry::PageId::ContextMenu, window, cx);
    }

    fn open_settings_on(
        &mut self,
        category: registry::PageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings(&OpenSettings, window, cx);
        if let Some(page) = &self.pages.settings {
            page.panel
                .update(cx, |panel, cx| panel.show_category(category.ix(), cx));
        }
    }

    /// Draws the Settings page over the active tab, which was opened for it (a new tab, or one the
    /// last session had it in).
    pub(super) fn show_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.entity().downgrade();
        let fs = Arc::clone(&self.services.fs);
        let shell = Arc::clone(&self.services.shell);
        let popup = Rc::clone(&self.dropdown_window);
        let panel = cx.new(|cx| SettingsPanel::new(workspace, (fs, shell), popup, window, cx));
        let focus = panel.read(cx).focus.clone();
        window.focus(&focus, cx);
        let owner = self.owner_here(true, cx);
        let events = cx.subscribe_in(&panel, window, Self::on_settings_event);
        self.pages.settings = Some(SettingsPage {
            owner,
            panel,
            focus,
            _events: events,
        });
        cx.notify();
    }

    /// What the Settings page asks of the window.
    fn on_settings_event(
        &mut self,
        _: &Entity<SettingsPanel>,
        event: &SettingsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SettingsEvent::Chrome => cx.notify(),
            SettingsEvent::Close => self.close_settings(&CloseSettings, window, cx),
            SettingsEvent::Reveal(path) => self.reveal_in_tab(path, window, cx),
            SettingsEvent::Browse(what) => self.browse(*what, window, cx),
            SettingsEvent::WhatsNew(mode) => self.open_whats_new(mode.clone(), window, cx),
            SettingsEvent::Export => self.export_settings(cx),
            SettingsEvent::ExportStyle(entry) => self.export_style(entry, cx),
            SettingsEvent::Report(action) => self.report(*action, cx),
            SettingsEvent::EditLayout => {
                // Left as Esc leaves it; the editor needs the pane bar drawn to find its places.
                if let Some(page) = self.pages.settings.take() {
                    self.dismiss_page(&page.owner, window, cx);
                }
                self.open_layout_editor(window, cx);
            }
        }
    }

    /// Browse button: the Windows "Open" dialog (in its own process, owned by this window) on a
    /// background thread; the chosen file is applied when it closes.
    pub(super) fn browse(&mut self, what: Browse, window: &mut Window, cx: &mut Context<Self>) {
        let settings = SettingsStore::global(cx).read(cx).settings.clone();
        let downloads = self
            .active_view()
            .read(cx)
            .places
            .iter()
            .find(|p| {
                matches!(
                    p.kind,
                    crate::shell::PlaceKind::Folder(crate::shell::KnownFolder::Downloads)
                )
            })
            .map(|p| p.path.clone());
        let request = what.request(&settings, downloads);
        let shell = &self.services.shell;
        crate::pick_file::pick_file(shell, request, window, cx, move |this, path, cx| {
            this.picked(what, path, cx);
        });
    }

    fn picked(&self, what: Browse, path: PathBuf, cx: &mut Context<Self>) {
        match what {
            Browse::BackgroundImage => set(cx, |s| s.background_image = Some(path)),
            Browse::OpenWithProgram => set(cx, |s| {
                if !s.open_with_extra.contains(&path) {
                    s.open_with_extra.push(path);
                }
            }),
            Browse::CommandProgram => {
                if let Some(panel) = self.settings_view() {
                    let _ = panel.update(cx, |panel, cx| panel.command_program(&path, cx));
                }
            }
            Browse::RuleFolder => {
                if let Some(panel) = self.settings_view() {
                    let _ = panel.update(cx, |panel, cx| panel.picked_rule(&path, cx));
                }
            }
            Browse::StartFolder => set(cx, |s| {
                s.start_folder = Some(path);
                s.start_location = StartLocation::Folder;
            }),
            Browse::NewTabFolder => set(cx, |s| {
                s.new_tab_folder = Some(path);
                s.new_tab = NewTabAction::Folder;
            }),
            // Imported even if the page closed meanwhile; only its note then goes nowhere.
            Browse::ImportSettings => backup::import_settings(path, self.settings_view(), cx),
            Browse::ImportStyle => {
                if let Some(panel) = self.settings_view() {
                    let _ = panel.update(cx, |_, cx| SettingsPanel::import_style(path, cx));
                }
            }
        }
        cx.notify();
    }

    /// The Settings view, while a tab has it open.
    fn settings_view(&self) -> Option<WeakEntity<SettingsPanel>> {
        self.pages.settings.as_ref().map(|p| p.panel.downgrade())
    }

    pub(super) fn close_settings(
        &mut self,
        _: &CloseSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Esc closes the dropdown first; a second Esc leaves the page.
        if let Some(page) = &self.pages.settings
            && page.panel.update(cx, SettingsPanel::close_dropdown)
        {
            return;
        }
        if let Some(page) = self.pages.settings.take() {
            self.dismiss_page(&page.owner, window, cx);
        }
    }

    /// Shows `path`, selected, in Arke (not in File Explorer: someone who opens folders in Arke
    /// expects Arke here too). It goes through the same call as every other "show in Arke": a tab
    /// already showing the folder comes forward, else a new tab opens, and Settings stays where it
    /// is (#2045).
    fn reveal_in_tab(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some((folder, name)) = arke_core::path::folder_and_name(path) else {
            return;
        };
        self.open_external(
            arke_core::takeover::Target::Folder(folder),
            vec![Arc::from(name)],
            window,
            cx,
        );
    }

    /// Whether the visible settings page has a forward history.
    pub(super) fn settings_can_forward(&self, cx: &App) -> bool {
        self.pages
            .settings
            .as_ref()
            .is_some_and(|p| self.shows(&p.owner) && p.panel.read(cx).nav.can_forward())
    }

    pub(super) fn toggle_settings_files(&self, cx: &mut Context<Self>) {
        if let Some(page) = &self.pages.settings {
            page.panel.update(cx, SettingsPanel::toggle_files);
        }
    }

    pub(super) fn step_settings(&self, back: bool, cx: &mut Context<Self>) {
        if let Some(page) = &self.pages.settings {
            page.panel.update(cx, |panel, cx| panel.traverse(!back, cx));
        }
    }

    /// Whether the active tab is showing Settings.
    pub(super) fn settings_open(&self) -> bool {
        self.pages
            .settings
            .as_ref()
            .is_some_and(|p| self.shows(&p.owner))
    }

    /// A control may disappear on a live status update. Only the sections of the
    /// current settings tab are valid page-level restore targets.
    pub(super) fn settings_section(&self, focus: &FocusHandle, cx: &App) -> bool {
        self.pages.settings.as_ref().is_some_and(|page| {
            self.shows(&page.owner) && page.panel.read(cx).section_focus.contains(focus)
        })
    }

    /// Called before paint: closes Settings once its tab is gone or has navigated elsewhere.
    pub(super) fn settings_follow_navigation(&mut self, cx: &App) {
        let Some(page) = &self.pages.settings else {
            return;
        };
        // Only closing the tab or navigating counts, not switching to another tab.
        if !self.owner_alive(&page.owner, cx) {
            self.pages.settings = None;
        }
    }

    /// A collapsed file pane gives the entire window to settings, temporarily.
    pub(super) fn settings_uses_full_width(&self, cx: &App) -> bool {
        self.settings_open()
            && self.edit.is_none()
            && self
                .pages
                .settings
                .as_ref()
                .is_some_and(|page| !page.panel.read(cx).nav.files)
    }

    pub(super) fn render_settings_page(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self
            .pages
            .settings
            .as_ref()
            .filter(|p| self.shows(&p.owner))?
            .panel
            .clone();
        let strip = self.tab_strip_under_bar(window, cx).map(|strip| {
            div()
                .absolute()
                .top(theme::h_bar())
                .left_0()
                .right_0()
                .child(strip)
        });
        Some(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .child(panel)
                .children(strip)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
impl Workspace {
    /// The Settings view, while a tab has it open.
    pub(crate) fn settings_panel_for_test(&self) -> Option<Entity<SettingsPanel>> {
        self.pages.settings.as_ref().map(|p| p.panel.clone())
    }
}

impl SettingsPanel {
    #[expect(
        clippy::too_many_lines,
        reason = "the page's whole state is made here, field by field"
    )]
    fn new(
        workspace: WeakEntity<Workspace>,
        (fs, shell): (Arc<dyn arke_core::Fs>, Arc<dyn crate::shell::Shell>),
        dropdown_window: Rc<Cell<Option<gpui::AnyWindowHandle>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        crate::components::Switch::settle();
        let settings = SettingsStore::global(cx).read(cx).settings.clone();
        let mut subscriptions = Vec::new();
        let ranking = crate::search_history::SearchHistory::global(cx);
        subscriptions.push(cx.observe(&ranking, |_, _, cx| cx.notify()));
        let focus = cx.focus_handle();
        #[cfg(windows)]
        {
            subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
                if !window.is_window_active() {
                    this.cancel_sample(cx);
                }
            }));
            subscriptions.push(cx.on_focus_out(&focus, window, |this, _, _, cx| {
                this.cancel_sample(cx);
            }));
        }
        let style_name =
            cx.new(|cx| TextInput::new(t!("studio.theme_name").into_owned(), cx).key_stop());
        subscriptions.push(cx.subscribe_in(&style_name, window, Self::edit_style_input));
        let channels = colors::channels(cx);
        for field in &channels {
            subscriptions.push(cx.subscribe_in(field, window, Self::on_channel));
        }
        let accent_input = cx.new(|cx| {
            let mut input = TextInput::new("#RRGGBB", cx).key_stop();
            input.set_text(
                Accent::hex(appearance::accent_color(
                    settings.accent_for(theme::is_dark()),
                )),
                cx,
            );
            input
        });
        subscriptions.push(cx.subscribe_in(&accent_input, window, Self::on_accent_input));
        let image_input = cx.new(|cx| {
            let mut input =
                TextInput::new(t!("settings.background_path").to_string(), cx).key_stop();
            input.set_text(
                settings
                    .background_image
                    .as_ref()
                    .map_or_default(|p| p.display().to_string()),
                cx,
            );
            input
        });
        subscriptions.push(cx.subscribe_in(&image_input, window, Self::on_image_input));
        let import_input =
            cx.new(|cx| TextInput::new(t!("backup.import_placeholder").to_string(), cx).key_stop());
        subscriptions.push(cx.subscribe_in(&import_input, window, Self::on_import_input));
        let app_input =
            cx.new(|cx| TextInput::new(t!("openwith.placeholder").to_string(), cx).key_stop());
        subscriptions.push(cx.subscribe_in(&app_input, window, Self::on_app_input));
        let route_input = cx.new(|cx| {
            let mut input =
                TextInput::new(t!("update.route_placeholder").to_string(), cx).key_stop();
            input.set_text(settings.update_route.clone(), cx);
            input
        });
        subscriptions.push(cx.subscribe_in(&route_input, window, Self::on_route_input));
        let copy_input = cx.new(|cx| {
            let mut input = TextInput::new(files::COPY_PLACEHOLDER.to_owned(), cx).key_stop();
            input.set_text(settings.external_copy.clone(), cx);
            input
        });
        subscriptions.push(cx.subscribe_in(
            &copy_input,
            window,
            |this, input, event, window, cx| {
                this.on_command_input(input, event, |s| &mut s.external_copy, window, cx);
            },
        ));
        let preview_input = cx.new(|cx| {
            let mut input = TextInput::new(files::PREVIEW_PLACEHOLDER.to_owned(), cx).key_stop();
            input.set_text(settings.external_preview.clone(), cx);
            input
        });
        subscriptions.push(cx.subscribe_in(
            &preview_input,
            window,
            |this, input, event, window, cx| {
                this.on_command_input(input, event, |s| &mut s.external_preview, window, cx);
            },
        ));
        let switch_input = cx.new(|cx| {
            let mut input = TextInput::new(files::SWITCH_PLACEHOLDER.to_owned(), cx).key_stop();
            input.set_text(settings.external_preview_switch.clone(), cx);
            input
        });
        subscriptions.push(cx.subscribe_in(
            &switch_input,
            window,
            |this, input, event, window, cx| {
                this.on_command_input(input, event, |s| &mut s.external_preview_switch, window, cx);
            },
        ));
        // The settings change from anywhere (the swatches, an image's context menu, another
        // window): the boxes follow and the page redraws.
        let store = SettingsStore::global(cx);
        subscriptions.push(cx.observe_in(&store, window, |this, _, window, cx| {
            this.search.invalidate();
            let opening = SettingsStore::global(cx)
                .read(cx)
                .settings
                .studio
                .side_panel;
            if this
                .nav
                .apply_opening(opening, window.viewport_size().width)
            {
                cx.emit(SettingsEvent::Chrome);
            }
            this.sync_accent_input(window, cx);
            this.read_font_weights(cx);
            this.translate_boxes(cx);
            this.sync_text_boxes(window, cx);
            this.sync_exclude_box(window, cx);
            cx.notify();
        }));
        subscriptions.push(cx.observe_window_bounds(window, |this, window, cx| {
            if this.nav.resize(window.viewport_size().width) {
                cx.emit(SettingsEvent::Chrome);
                cx.notify();
            }
        }));
        #[cfg(windows)]
        subscriptions.push(
            cx.observe_global::<crate::platform::sys::FolderRegistrationChecked>(|view, cx| {
                view.read_access(cx);
                cx.notify();
            }),
        );
        // What the pages show of the rest of the app: the update and the problem report (About),
        // why the global shortcut isn't registered (Shortcuts), the search history and the index
        // (Search), the views remembered per folder (Sorting).
        subscriptions.extend(crate::redraw::follow(
            Stores::UPDATE
                | Stores::REPORT
                | Stores::HOTKEY
                | Stores::SEARCH_HISTORY
                | Stores::GLOBAL_SEARCH
                | Stores::FOLDER_VIEWS,
            cx,
        ));
        let shortcuts = shortcuts::Page::new(window, cx);
        let search = search::Search::new(window, cx);
        // List fonts in the background; there can be hundreds.
        let text_system = Arc::clone(cx.text_system());
        cx.spawn(async move |this, cx| {
            let names = cx
                .background_executor()
                .spawn(async move { text_system.all_font_names() })
                .await;
            let fonts: Vec<SharedString> = names
                .into_iter()
                // Names starting with @ are vertical-writing variants of the same font.
                .filter(|name| !name.starts_with('@'))
                .map(SharedString::from)
                .collect();
            let _ = this.update(cx, |this, cx| {
                this.fonts = Rc::new(fonts);
                this.search.invalidate();
                cx.notify();
            });
        })
        .detach();
        subscriptions.extend(Access::watch(cx, |view| &mut view.access));
        let mut this = Self {
            access: Access::default(),
            workspace,
            fs,
            shell,
            focus,
            nav: navigation::Navigation::new(
                settings.studio.side_panel,
                window.viewport_size().width,
            ),
            nav_focus: stop_handle(cx),
            hubs_focus: stop_handle(cx),
            section_focus: PAGES
                .iter()
                .map(|_| cx.focus_handle().tab_index(0).tab_stop(false))
                .collect(),
            nav_flyout: NavFlyout::default(),
            radios: std::array::from_fn(|_| stop_handle(cx)),
            scroll: ScrollHandle::new(),
            flow: sections::Flow::default(),
            scrollbar_drag: ScrollbarDrag::default(),
            report_scroll: ScrollHandle::new(),
            report_scrollbar: ScrollbarDrag::default(),
            accent_input,
            channels,
            sample: colors::Sample::default(),
            library: styles::Library::default(),
            style_name,
            // Everything starts collapsed to keep the page short, but a color of the user's own
            // shows its hue strip and code.
            expanded: if appearance::custom_accent(settings.accent_for(theme::is_dark())) {
                HashSet::from([appearance::CUSTOM])
            } else {
                HashSet::new()
            },
            image_input,
            fonts: Rc::default(),
            font_weights: Default::default(),
            category: 0,
            index_watch: None,
            hot_shown: RefCell::default(),
            hot_checked: RefCell::default(),
            defaults_open: std::cell::Cell::new(false),
            exclude_box: exclude_box::ExcludeBox::new(window, cx),
            import_input,
            app_input,
            menu_rows: super::menuprefs::RowKeys::default(),
            preview_limits: false,
            own_commands: own_commands::OwnCommands::new(cx),
            menu_editor: Some(super::menu_editor::Editor::new(cx)),
            rules: rules::Editor::default(),
            history: activity::Editor::default(),
            overview: super::menu_editor::overview::Overview::default(),
            route_input,
            download: download::Editor::default(),
            copy_input,
            preview_input,
            switch_input,
            boxes_language: settings.language,
            shortcuts,
            backup: None,
            dropdown: None,
            list_scroll: UniformListScrollHandle::new(),
            list_scrollbar: ScrollbarDrag::default(),
            dropdown_panel: Rc::default(),
            dropdown_shown: Rc::default(),
            dropdown_buttons: Rc::default(),
            dropdown_window,
            backdrop: None,
            slider_drag: Rc::default(),
            column_moves: sorting::ColumnMoves::default(),
            #[cfg(windows)]
            uninstall: None,
            #[cfg(windows)]
            uninstall_closing: None,
            direct_launch: crate::platform::takeover::icon_skips_handler(cx),
            search,
            reset_keys: RefCell::default(),
            row_bounds: Rc::default(),
            row_menu: None,
            reset_all_focus: stop_handle(cx),
            page_reset_focus: PAGES.iter().map(|_| stop_handle(cx)).collect(),
            undo_focus: stop_handle(cx),
            reset_ask: None,
            reset_closing: None,
            reset_note: None,
            layout_undo: None,
            layout_edit_focus: stop_handle(cx),
            layout_reset_focus: stop_handle(cx),
            layout_undo_focus: stop_handle(cx),
            _subscriptions: subscriptions,
        };
        this.read_access(cx);
        this.sync_accent_input(window, cx);
        this.read_font_weights(cx);
        this
    }

    /// Reads which weights the chosen font comes in, when it is another than the one read last.
    fn read_font_weights(&mut self, cx: &mut Context<Self>) {
        let chosen = &SettingsStore::global(cx).read(cx).settings.font;
        let family = if chosen.is_empty() {
            theme::default_ui_font()
        } else {
            SharedString::from(chosen.clone())
        };
        if self.font_weights.0 == family {
            return;
        }
        self.font_weights = (family.clone(), Rc::default());
        let shell = Arc::clone(&self.shell);
        let locale = rust_i18n::locale().to_string();
        let asked = family.clone();
        let weights =
            crate::ask::on_thread("font-weights", move || shell.font_weights(&asked, &locale));
        cx.spawn(async move |this, cx| {
            let Some(weights) = weights.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                // Unless another font was chosen meanwhile.
                if this.font_weights.0 == family {
                    this.font_weights.1 = Rc::new(weights);
                    this.search.invalidate();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Opens or closes the expanding card `id`.
    pub(super) fn toggle_card(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if !self.expanded.remove(id) {
            self.expanded.insert(id);
            if id == "report" {
                super::report_page::reopened(cx);
            }
        }
        cx.notify();
    }

    /// Esc: an open dropdown closes first, then a command's form, then the menu order's page goes
    /// back to Context menu, then the page is left.
    fn close(&mut self, _: &CloseSettings, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(windows)]
        if self.cancel_sample(cx) {
            return;
        }
        if self.close_dropdown(cx) {
            return;
        }
        if self.editing_style() {
            self.cancel_style(window, cx);
            return;
        }
        if self.own_commands.editing() {
            self.close_command_form(window, cx);
            return;
        }
        cx.emit(SettingsEvent::Close);
    }

    fn toggle_menu_editor(&mut self, cx: &mut Context<Self>) {
        if self.menu_editor.take().is_none() {
            let mut editor = super::menu_editor::Editor::new(cx);
            editor.start_at(self.overview.editor_kind());
            self.menu_editor = Some(editor);
        }
        self.dropdown = None;
        cx.notify();
    }

    /// Closes the open dropdown; `false` when none was open.
    fn close_dropdown(&mut self, cx: &mut Context<Self>) -> bool {
        let closed = self.dropdown.take().is_some();
        if closed {
            cx.notify();
        }
        closed
    }

    /// Before the page draws: the open dropdown's list is shown in a window of its own under its
    /// button (`popup.rs`), drawn with what the page draws now. The workspace draws the window
    /// shown last frame again first (see `dropdown_window`).
    fn sync_dropdown_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dropdown_shown
            .set(self.dropdown.as_ref().map_or(0, |d| d.popup.serial()));
        let Some(dropdown) = self.dropdown.as_mut() else {
            return;
        };
        // A row's menu opened by a right-click opens at the pointer; the rest under their button
        // (a row's menu from the keyboard, under the row).
        let anchor = if let Some(at) = dropdown.at {
            let (x, y) = crate::popup::to_screen(window, at);
            crate::popup::Anchor::At(x, y)
        } else {
            let Some(button) = self.dropdown_buttons.borrow().get(dropdown.id).copied() else {
                return;
            };
            crate::popup::Anchor::Below {
                control: crate::popup::rect_to_screen(window, button),
                align_right: true,
            }
        };
        let content: crate::popup::Content = {
            let panel = Rc::downgrade(&self.dropdown_panel);
            let shown = Rc::downgrade(&self.dropdown_shown);
            let serial = dropdown.popup.serial();
            Rc::new(move |_, window, cx| {
                if shown.upgrade()?.get() != serial {
                    return None;
                }
                let build = panel.upgrade()?.borrow().clone()?;
                Some(build(window, cx))
            })
        };
        dropdown.popup.ensure_handed(
            move || anchor,
            |this: &mut Self| this.dropdown.as_mut().map(|d| &mut d.popup),
            content,
            |this, _, cx| {
                this.dropdown = None;
                cx.notify();
            },
            window,
            cx,
        );
        self.dropdown_window
            .set(self.dropdown.as_ref().and_then(|d| d.popup.window()));
    }

    /// Arrow keys move and Enter selects while a dropdown is open.
    fn dropdown_move(&mut self, down: bool, window: &Window, cx: &mut Context<Self>) {
        let Some(dropdown) = self.dropdown.as_mut() else {
            // No list open: the arrow moves through the search's hits, or is for the control with
            // the focus (#322).
            if !self.settings_search_move(down, window, cx) {
                cx.propagate();
            }
            return;
        };
        let cursor = if down {
            dropdown.cursor.saturating_add(1)
        } else {
            dropdown.cursor.saturating_sub(1)
        };
        self.dropdown_go(cursor, cx);
    }

    fn dropdown_go(&mut self, target: usize, cx: &mut Context<Self>) {
        let Some(dropdown) = self.dropdown.as_mut() else {
            cx.propagate();
            return;
        };
        let cursor = target.min(dropdown.options.len().saturating_sub(1));
        dropdown.keyboard = true;
        dropdown.cursor = cursor;
        self.list_scroll
            .scroll_to_item(cursor, gpui::ScrollStrategy::Nearest);
        cx.notify();
    }

    fn dropdown_up(&mut self, _: &DropdownUp, window: &mut Window, cx: &mut Context<Self>) {
        self.dropdown_move(false, window, cx);
    }

    fn dropdown_down(&mut self, _: &DropdownDown, window: &mut Window, cx: &mut Context<Self>) {
        self.dropdown_move(true, window, cx);
    }

    fn dropdown_accept(&mut self, _: &DropdownAccept, _: &mut Window, cx: &mut Context<Self>) {
        let Some(dropdown) = self.dropdown.take() else {
            // No list open: Enter presses the control with the focus (#322).
            cx.propagate();
            return;
        };
        if let Some(apply) = dropdown.options.get(dropdown.cursor).cloned() {
            // Once this panel isn't being updated any more: an option may update it itself (which
            // menu the order page shows), as it can when it is clicked.
            cx.defer(move |cx| apply(cx));
        }
        cx.notify();
    }

    /// Tab: the next control on the page; an open list closes first, as in Windows.
    fn next_control(&mut self, _: &NextControl, window: &mut Window, cx: &mut Context<Self>) {
        self.close_dropdown(cx);
        self.section_tab(true, window, cx);
    }

    /// Shift+Tab: the previous control on the page.
    fn prev_control(&mut self, _: &PrevControl, window: &mut Window, cx: &mut Context<Self>) {
        self.close_dropdown(cx);
        self.section_tab(false, window, cx);
    }

    /// F6 and Shift+F6: between the categories and the page's controls.
    fn other_area(&mut self, _: &OtherArea, window: &mut Window, cx: &mut Context<Self>) {
        self.close_dropdown(cx);
        if self.nav_focus.is_focused(window) {
            self.section_tab(true, window, cx);
        } else {
            window.focus(&self.nav_focus, cx);
        }
    }

    /// Shows category `ix` from its top, ending a search.
    fn show_category(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.visit(ix, None, cx);
    }

    fn select_category(&mut self, ix: usize, list_changed: bool, cx: &mut Context<Self>) {
        #[cfg(windows)]
        self.cancel_sample(cx);
        self.flow.jump();
        let mut changed = self.search.left(cx);
        if self.category != ix || list_changed || changed {
            self.category = ix;
            if self.nav.list.is_none() {
                let position = PAGES[..ix]
                    .iter()
                    .filter(|p| p.hub == self.active_hub())
                    .count();
                self.nav.scroll.scroll_to_item(position);
            }
            self.rules = rules::Editor::default();
            self.history = activity::Editor::default();
            self.dropdown = None;
            self.own_commands.leave();
            // "Undo" belongs to the page the reset was done on.
            self.reset_note = None;
            self.layout_undo = None;
            crate::components::Switch::settle();
            // Start at the top when switching category.
            self.scroll.set_offset(point(px(0.), px(0.)));
            changed = true;
            self.watch_index(cx);
            if matches!(
                PAGES.get(ix).map(|page| page.id),
                Some(
                    registry::PageId::Permissions
                        | registry::PageId::Integration
                        | registry::PageId::Search
                )
            ) {
                self.read_access(cx);
            }
        }
        if changed || self.nav.list.is_none() {
            cx.notify();
        }
    }

    /// While the Search page is shown (and the whole-PC search is on), draws it again every
    /// [`search_page::INDEX_STATUS_REFRESH`]: the busiest folders change without the index
    /// announcing it. Nothing runs on any other page, and the task ends with the panel.
    fn watch_index(&mut self, cx: &mut Context<Self>) {
        let on_search =
            self.nav.list.is_none() && PAGES[self.category].id == registry::PageId::Search;
        if !on_search {
            self.index_watch = None;
            self.hot_shown.borrow_mut().clear();
            self.hot_checked.borrow_mut().clear();
            return;
        }
        if self.index_watch.is_some() {
            return;
        }
        self.index_watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(search_page::INDEX_STATUS_REFRESH)
                    .await;
                let alive = this.update(cx, |this, cx| {
                    if SettingsStore::global(cx).read(cx).settings.global_search
                        && this.search.query(cx).is_empty()
                    {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        }));
    }

    /// Up and Down on the categories (Home and End too): selects that category and shows its
    /// page, as Windows Settings does.
    fn nav_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        use navigation::Collection;
        if self.nav.list.is_some() {
            let list = match key {
                "home" | "up" => Collection::Pinned,
                "end" | "down" => Collection::Changed,
                _ => return false,
            };
            self.visit(self.category, Some(list), cx);
            return true;
        }
        let in_hub = |p: &PageDef| p.hub == self.active_hub();
        let first = PAGES.iter().position(in_hub).unwrap_or_default();
        let last = PAGES.iter().rposition(in_hub).unwrap_or(first);
        let to = match key {
            "up" => self.category.saturating_sub(1).max(first),
            "down" => (self.category + 1).min(last),
            "home" => first,
            "end" => last,
            _ => return false,
        };
        self.show_category(to, cx);
        true
    }

    /// The category list on the left of the paper. As icons (`compact`), resting the pointer on
    /// it opens the list with the names over the page (#772).
    fn render_nav(&self, compact: bool, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let nav_held = self.nav_focus.is_focused(window);
        // The ring goes on the selected category rather than round the whole column.
        let nav_ring = nav_held && window.last_input_was_keyboard();
        let look = NavLook::List {
            compact,
            held: nav_held,
            ring: nav_ring,
        };
        let flyout = (compact && self.nav_flyout.open).then(|| self.render_nav_flyout(cx));
        if flyout.is_none() {
            self.nav.flyout.rest(None);
        }
        let links = (!self.nav.files || theme::sidebar_gone()).then(|| {
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(nav_line())
                .child(Self::files_link(compact, cx))
        });
        let side = SettingsStore::global(cx).read(cx).settings.studio.side_hubs;
        let hubs = side.then(|| self.hubs(true, compact, cx));
        let categories = nav_column(div().id("settings-nav"))
            .debug_selector(|| "settings-nav".to_owned())
            .a11y(gpui::Role::TabList, t!("settings.title"))
            .track_focus(&self.nav_focus)
            .key_stop_plain()
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, _, cx| {
                if !event.keystroke.modifiers.modified() && this.nav_key(&event.keystroke.key, cx) {
                    cx.stop_propagation();
                }
            }))
            .flex_1()
            .min_h_0()
            .relative()
            .when(compact, |d| {
                // The flyout labels both categories and collections. A tooltip on the
                // same icons would cover the next row when the names appear.
                d.on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    if !*hovered {
                        this.nav_hovered(false, cx);
                    }
                }))
                .on_mouse_move(cx.listener(
                    |this, _: &gpui::MouseMoveEvent, _, cx| {
                        this.nav_hovered(true, cx);
                    },
                ))
            })
            .children(self.rail_layer(false))
            .when(self.nav.list.is_some(), |d| {
                d.child(self.collection_tabs(compact, Some((nav_held, nav_ring)), cx))
            })
            .child(
                div()
                    .id("settings-sections")
                    .track_scroll(&self.nav.scroll)
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(theme::s_2())
                    .children(self.nav_categories(look, cx)),
            )
            .children(flyout);
        // Keep the return link out of the roving tab list. Tab from a section enters its controls.
        div()
            .flex_none()
            .h_full()
            .flex()
            .flex_col_reverse()
            .w(if compact { nav_w_compact() } else { nav_w() })
            .border_r_1()
            .border_color(theme::line())
            .children(links)
            .child(categories)
            .children(hubs)
            .into_any_element()
    }

    /// The categories with their names, over the page and over their icons, each name's row
    /// where its icon is (#772): a click lands on the category it was aimed at whether or not it
    /// opened. It closes a moment after the pointer leaves it, as the collapsed sidebar does.
    fn render_nav_flyout(&self, cx: &mut Context<Self>) -> AnyElement {
        let look = NavLook::Flyout;
        gpui::deferred(
            nav_column(div().id("settings-nav-flyout"))
                .debug_selector(|| "settings-nav-flyout".to_owned())
                .absolute()
                .top_0()
                .left_0()
                .w(nav_w())
                .occlude()
                // On the paper's own color, solid: the page under it doesn't show through.
                .bg(theme::surface())
                .rounded(theme::r_paper())
                .border_r_1()
                .border_color(theme::line())
                .shadow(theme::elev_float())
                .child(Self::flyout_watch(cx))
                .children(self.rail_layer(true))
                .when(self.nav.list.is_some(), |d| {
                    d.child(self.collection_tabs(false, None, cx))
                })
                .child(
                    div()
                        .id("settings-expanded-sections")
                        .track_scroll(&self.nav.flyout_scroll)
                        .min_h_0()
                        .flex_1()
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(theme::s_2())
                        .children(self.nav_categories(look, cx)),
                )
                .child(nav_line())
                .child(Self::files_link(false, cx)),
        )
        .with_priority(1)
        .into_any_element()
    }

    /// While the names are open, every move in the window says whether the pointer is still over
    /// them, and the pointer leaving the window closes them: a move straight out of them can be
    /// the first one they see, which their own hover wouldn't report.
    fn flyout_watch(cx: &mut Context<Self>) -> AnyElement {
        let this = cx.weak_entity();
        gpui::canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let moved = this.clone();
                window.on_mouse_event(move |e: &gpui::MouseMoveEvent, phase, _, cx| {
                    if phase == gpui::DispatchPhase::Capture {
                        let inside = bounds.contains(&e.position);
                        let _ = moved.update(cx, |this, cx| this.nav_flyout_moved(inside, cx));
                    }
                });
                window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, _, cx| {
                    if phase == gpui::DispatchPhase::Bubble {
                        let _ = this.update(cx, |this, cx| this.nav_flyout_moved(false, cx));
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }

    fn nav_categories(&self, look: NavLook, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mark = match look {
            NavLook::List { .. } => &self.nav.categories,
            NavLook::Flyout => &self.nav.flyout,
        };
        PAGES
            .iter()
            .enumerate()
            .filter(|(_, def)| def.hub == self.active_hub())
            .map(|(ix, def)| {
                nav_category(
                    ix,
                    def,
                    self.nav.list.is_none() && ix == self.category,
                    look,
                    mark,
                    cx,
                )
            })
            .collect()
    }

    /// The pointer moved over or left the categories drawn as icons (`rest`: moved over them):
    /// their names open over the page once it has rested there, still, for a moment, as the
    /// collapsed sidebar opens over the content (`rail.rs`). Moving again or leaving cancels it.
    fn nav_hovered(&mut self, rest: bool, cx: &mut Context<Self>) {
        self.nav_flyout.rest += 1;
        let ticket = self.nav_flyout.rest;
        if !rest || self.nav_flyout.open {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(super::rail::PEEK_OPEN).await;
            let _ = this.update(cx, |this, cx| {
                if this.nav_flyout.rest == ticket {
                    this.nav_flyout.open = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The pointer moved while the names are open (`inside` them or not): out, they close after
    /// a moment, unless it comes back first.
    fn nav_flyout_moved(&mut self, inside: bool, cx: &mut Context<Self>) {
        let flyout = &mut self.nav_flyout;
        if inside {
            if flyout.closing {
                flyout.closing = false;
                flyout.close += 1;
            }
            return;
        }
        if flyout.closing || !flyout.open {
            return;
        }
        flyout.closing = true;
        flyout.close += 1;
        let ticket = flyout.close;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(super::rail::PEEK_CLOSE)
                .await;
            let _ = this.update(cx, |this, cx| {
                let flyout = &mut this.nav_flyout;
                if flyout.close == ticket {
                    flyout.closing = false;
                    flyout.open = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The selected category, or the search's hits while a query is typed. Every row notes itself
    /// as it is built (`search.rs`): while searching, every page is built for the hits.
    fn render_content(
        &self,
        compact: bool,
        s: &Settings,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ui = Ui {
            open: self
                .dropdown
                .as_ref()
                .map(|d| (d.id, d.keyboard.then_some(d.cursor))),
            view: cx.entity().downgrade(),
            viewport: window.viewport_size(),
            list_scroll: self.list_scroll.clone(),
            list_scrollbar: Rc::clone(&self.list_scrollbar),
            panel: Rc::clone(&self.dropdown_panel),
            buttons: Rc::clone(&self.dropdown_buttons),
        };
        let page = Page {
            s,
            panel: self,
            ui: &ui,
            window,
        };
        let selected = self.category.min(PAGES.len() - 1);
        let query = self.search.query(cx);
        self.search.begin(&query, selected);
        if query.is_empty() {
            if let Some(list) = self.nav.list {
                search::finish();
                return Self::collection(list, &page, cx);
            }
            let items = self.sections(&page, compact, cx);
            search::finish();
            return items;
        }
        let found = self.search.collect(|id| {
            registry::draw_page(id, &page, cx);
        });
        let pages: Vec<(SharedString, Icon)> = PAGES
            .iter()
            .map(|def| (page_title(def), def.icon))
            .collect();
        let focused = self.search.input.focus_handle(cx).is_focused(window);
        vec![self.search.results(&query, found, &pages, focused, cx)]
    }
}

impl Render for SettingsPanel {
    #[expect(
        clippy::too_many_lines,
        reason = "the page with its search row in either place, its overlays and its keys"
    )]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::redraw::drawing(cx.entity_id());
        self.sync_dropdown_popup(window, cx);
        let s = SettingsStore::global(cx).read(cx).settings.clone();
        let search_box = search::search_box(&self.search, window, cx);
        let top_bar = self.header(search_box, window, cx);
        let file_width = if self.nav.files {
            theme::sidebar_width()
        } else {
            px(0.)
        };
        let strip_room = Workspace::strip_own_row(cx).then(|| div().h(theme::h_bar()).flex_none());
        let floating = !s.studio.side_hubs;
        #[cfg(windows)]
        let uninstall_dialog = self.render_uninstall_dialog(cx);
        #[cfg(not(windows))]
        let uninstall_dialog: Option<AnyElement> = None;
        let reset_dialog = self.reset_dialog(cx);
        let compact = window.viewport_size().width < nav_compact_below() + file_width;
        // The window grew past the icons: the names are in the list again.
        if !compact {
            self.nav_flyout.open = false;
        }
        // The control with the focus went (a row's button that closed with what it did): the page
        // takes the focus, so the keys keep working (#322).
        if window.focused(cx).is_none() {
            let focus = self.focus.clone();
            cx.defer_in(window, move |_, window, cx| {
                if window.focused(cx).is_none() {
                    window.focus(&focus, cx);
                }
            });
        }
        let linked = self.plan_sections(cx);
        self.advance_wheel(&s, window, cx.background_executor().now());
        let clearance = navigation::clearance(floating);
        crate::keynav::set_view_with_inset(Some(self.scroll.clone()), clearance);
        let nav = self.render_nav(compact, window, cx);
        let content = self.render_content(compact, &s, window, cx);
        let body = div().size_full().flex().flex_col();
        let body = if linked {
            self.follow_sections(body.children(content), cx)
        } else {
            body.child(
                sections::column(compact, content)
                    .on_scroll(cx.listener(Self::wheel))
                    .pb(clearance + theme::s_16()),
            )
        };
        let body = body
            .id("settings-scroll")
            .debug_selector(|| "settings-body".to_owned())
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        let page = div()
            .id("settings-page")
            .a11y(gpui::Role::Group, t!("settings.title"))
            .key_context("SettingsPage")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::close))
            .on_action(cx.listener(Self::dropdown_up))
            .on_action(cx.listener(Self::dropdown_down))
            .on_action(cx.listener(|this, _: &DropdownHome, _, cx| this.dropdown_go(0, cx)))
            .on_action(cx.listener(|this, _: &DropdownEnd, _, cx| this.dropdown_go(usize::MAX, cx)))
            .on_action(cx.listener(Self::dropdown_accept))
            .on_action(cx.listener(Self::next_control))
            .on_action(cx.listener(Self::prev_control))
            .on_action(cx.listener(Self::other_area))
            .on_action(cx.listener(Self::focus_settings_search))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(top_bar)
            .children(strip_room)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .mr(theme::paper_gap())
                    .mb(theme::paper_gap())
                    .debug_selector(|| "settings-sheet".to_owned())
                    .rounded(theme::r_paper())
                    .bg(theme::paper())
                    .shadow(theme::elev_2())
                    .overflow_hidden()
                    .child(div().w_full().flex_1().min_h_0().flex().child(nav).child(
                        div().flex_1().min_w_0().h_full().flex().flex_col().child(
                            div().flex_1().min_h_0().child(body).children(
                                // A row dragged to a place out of view gets there.
                                crate::explorer::edge_scroller(
                                    self.scroll.clone(),
                                    crate::explorer::ScrollAxis::Vertical,
                                    cx,
                                ),
                            ),
                        ),
                    ))
                    .child(crate::scrollbar::scrollbar(
                        self.scroll.clone(),
                        Rc::clone(&self.scrollbar_drag),
                    ))
                    .when(floating, |d| {
                        d.child(self.floating_hubs(file_width, window, cx))
                    })
                    .children(uninstall_dialog)
                    .children(reset_dialog),
            );
        #[cfg(windows)]
        let page = self.pick_layer(page, cx);
        page
    }
}

/// What tests read of the Settings view.
#[cfg(test)]
impl SettingsPanel {
    pub(crate) fn accent_input_for_test(&self) -> Entity<TextInput> {
        self.accent_input.clone()
    }

    /// Vertical scroll offsets of the page and of the report text box.
    pub(crate) fn scroll_for_test(&self) -> (Pixels, Pixels) {
        let section_top = self
            .scroll
            .bounds_for_item(self.category.saturating_sub(self.flow.start()))
            .map_or(px(0.), |item| item.top() - self.scroll.bounds().top());
        (
            self.scroll.offset().y + section_top,
            self.report_scroll.offset().y,
        )
    }

    /// The open dropdown's list as placed on the screen (physical pixels), once placed.
    pub(crate) fn dropdown_placed_for_test(&self) -> Option<crate::popup::ScreenRect> {
        self.dropdown.as_ref()?.popup.placed()
    }

    /// The open dropdown's list as last drawn on the screen (physical pixels).
    pub(crate) fn dropdown_drawn_for_test(&self) -> Option<crate::popup::ScreenRect> {
        self.dropdown.as_ref()?.popup.drawn_on_screen()
    }

    /// Lists these as the installed fonts (the real list comes from the system).
    pub(crate) fn set_fonts_for_test(&mut self, names: &[String]) {
        self.fonts = Rc::new(names.iter().cloned().map(SharedString::from).collect());
    }

    /// Scroll offset and the most it can scroll, of the long dropdown list (fonts).
    pub(crate) fn list_scroll_for_test(&self) -> (Pixels, Pixels) {
        let handle = self.list_scroll.0.borrow().base_handle.clone();
        (-handle.offset().y, handle.max_offset().y)
    }

    /// The open dropdown's keyboard cursor and whether it is shown.
    pub(crate) fn dropdown_cursor_for_test(&self) -> Option<(usize, bool)> {
        let dropdown = self.dropdown.as_ref()?;
        Some((dropdown.cursor, dropdown.keyboard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The "Import Arke settings" menu opens General, where the backup is.
    #[test]
    fn the_import_opens_the_page_with_the_backup() {
        assert_eq!(PAGES[backup_index()].id, registry::PageId::General);
        assert!(
            registry::ROWS
                .iter()
                .any(|r| r.key == "backup" && r.page == registry::PageId::General)
        );
    }
}
