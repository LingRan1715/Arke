// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The desktop uses Explorer's menu state, popup renderer, keyboard navigation and icons.
//! Actions that target a real desktop use the desktop selection instead of Arke's active tab.
mod dispatch;
pub(super) mod shortcut;

use super::windows_menu::WindowsOwn;
use super::{
    ContextMenu, Icon, MenuCommand as C, MenuEntry as E, checked_item, item, item_if, lab,
    own_access,
};
use crate::{
    desktop::Action as A,
    explorer::{Explorer, spawn_thread},
    platform::desktop::Selection,
    shell::{MenuHandler, ShellMenuEntry},
};
use gpui::{Context, SharedString, Window, point, px};
use std::{borrow::Cow, path::PathBuf, sync::Arc};

fn row(title: impl Into<SharedString>, cmd: A) -> E {
    let name = match cmd {
        A::Refresh => "refresh",
        A::CopyPath => "copy_path",
        A::Terminal => "terminal",
        A::Properties => "props",
        A::Open => "open",
        A::NewFolder => "new_sub_folder",
        A::NewText => "new_text",
        A::ChooseApp => "open_with",
        _ => return item(title, None, C::Desktop(cmd)),
    };
    let shortcut = match cmd {
        A::Refresh | A::CopyPath | A::Properties => super::KEYED,
        _ => None,
    };
    item(lab(name, title), shortcut, C::Desktop(cmd))
}
fn sub(key: &'static str, title: Cow<'static, str>, children: Vec<E>, icon: Option<Icon>) -> E {
    E::Submenu {
        access: own_access(key, &title, None),
        label: title.into(),
        enabled: true,
        icon: None,
        glyph: icon,
        children,
        shell: false,
        lazy: None,
        key: Some(if key == "sort_by" { "view" } else { key }),
        pin: None,
    }
}

fn background_entries(sel: &Selection, can_paste: bool) -> Vec<E> {
    let sizes = [
        (t!("menu.view_icons"), 96),
        (t!("menu.view_icons_medium"), 48),
        (t!("menu.view_icons_small"), 32),
    ]
    .into_iter()
    .map(|(label, size)| checked_item(label, None, C::Desktop(A::Size(size)), sel.size == size))
    .collect();
    let sort = [
        t!("col.name"),
        t!("col.size"),
        t!("col.type"),
        t!("col.modified"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, label)| row(label, A::Sort(i)))
    .collect();
    vec![
        sub(
            "new",
            t!("menu.new"),
            vec![
                row(t!("menu.new_sub_folder"), A::NewFolder),
                row(t!("menu.new_text_file"), A::NewText),
            ],
            Some(Icon::Plus),
        ),
        item_if(
            can_paste,
            lab("paste", t!("menu.paste")),
            super::KEYED,
            C::Desktop(A::Paste),
        ),
        E::Separator,
        sub("view", t!("menu.view"), sizes, Some(Icon::ViewGrid)),
        sub("sort_by", t!("settings.sort_by"), sort, Some(Icon::Sort)),
        row(t!("menu.refresh"), A::Refresh),
        E::Separator,
        row(t!("menu.copy_path"), A::CopyPath),
        row(t!("desktop.open"), A::Desktop),
        row(t!("menu.open_terminal"), A::Terminal),
        E::Separator,
        row(t!("desktop.display"), A::Display),
        row(t!("desktop.personalize"), A::Personalize),
    ]
}

/// Only the background and shell namespace items lack a tab's file targets.
pub(super) fn sample_background() -> Vec<E> {
    special_entries(
        &Selection {
            targets: Vec::new(),
            virtual_items: false,
            size: 48,
        },
        false,
    )
}

fn special_entries(sel: &Selection, can_paste: bool) -> Vec<E> {
    let mut items = if !sel.virtual_items {
        debug_assert!(sel.targets.is_empty());
        background_entries(sel, can_paste)
    } else if sel.targets.len() == 1 {
        vec![
            row(t!("menu.open"), A::VirtualOpen),
            row(t!("menu.properties"), A::VirtualProperties),
        ]
    } else {
        // An unresolved selection must not expose background file operations.
        return vec![row(t!("desktop.open"), A::Desktop)];
    };
    items.extend([E::Separator, super::build::more_options()]);
    items
}

/// Adapt the few operations that belong to the shell desktop, after applying
/// the same visibility and ordering preferences as a tab.
pub(super) fn adapt_items(items: &mut [E], targets: &[(PathBuf, bool)]) {
    let single = targets.len() == 1;
    let same_parent = targets
        .iter()
        .all(|(p, _)| p.parent() == targets[0].0.parent());
    for entry in items {
        match entry {
            E::Item(i) => match i.command {
                C::Open => i.command = C::Desktop(A::Open),
                C::Cut => i.command = C::Desktop(A::Cut),
                C::Copy => i.command = C::Desktop(A::Copy),
                C::Rename if single => i.command = C::Desktop(A::Rename),
                C::OpenTerminal => i.command = C::Desktop(A::Terminal),
                C::CopyPath => i.command = C::Desktop(A::CopyPath),
                C::Properties => i.command = C::Desktop(A::Properties),
                C::Rename
                | C::MoveToNewFolder
                | C::Compress
                | C::ExtractHere
                | C::ExtractToFolder
                    if !same_parent =>
                {
                    i.enabled = false;
                }
                _ => {}
            },
            E::Actions(actions) => {
                for button in actions {
                    match button.command {
                        C::Cut => button.command = C::Desktop(A::Cut),
                        C::Copy => button.command = C::Desktop(A::Copy),
                        C::Rename if single => button.command = C::Desktop(A::Rename),
                        C::Rename if !same_parent => button.enabled = false,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

impl ContextMenu {
    fn desktop_new_slot(&self) -> Option<usize> {
        self.entries.iter().position(|e| {
            matches!(
                e,
                E::Submenu {
                    key: Some("new"),
                    shell: false,
                    ..
                }
            )
        })
    }

    pub(super) fn open_desktop_new(&self) -> Option<usize> {
        self.desktop_new_slot()
            .filter(|ix| self.open.first() == Some(ix))
    }

    /// Save even a deferred New under our own row before filtering duplicates.
    pub(super) fn show_desktop_new(&mut self, entries: &[ShellMenuEntry], session: Option<u64>) {
        for entry in entries {
            if let ShellMenuEntry::Submenu {
                label,
                enabled: true,
                children,
                lazy,
                ..
            } = entry
                && WindowsOwn::of(label, children) == Some(WindowsOwn::New)
            {
                self.set_desktop_new(children, *lazy, session);
                break;
            }
        }
    }

    /// Keep the built-ins available while waiting and if the shell can't fill New.
    fn set_desktop_new(
        &mut self,
        rows: &[ShellMenuEntry],
        pending: Option<u32>,
        session: Option<u64>,
    ) {
        let Some(slot) = self.desktop_new_slot() else {
            return;
        };
        let E::Submenu { children, lazy, .. } = &mut self.entries[slot] else {
            return;
        };
        // Both the folder and the desktop can supply New. Don't replace a live
        // command with another session's as it arrives.
        if children
            .iter()
            .any(|e| matches!(e, E::Item(i) if !matches!(i.command, C::Desktop(_))))
        {
            return;
        }
        if let Some(index) = pending {
            lazy.get_or_insert(super::lazy::LazySubmenu::new(session, index));
            return;
        }
        if rows.is_empty() {
            return;
        }
        *lazy = None;
        let selected = self.highlighted.and_then(|ix| match children.get(ix)? {
            E::Item(i) => Some(i.command),
            _ => None,
        });
        let mut list: Vec<_> = rows
            .iter()
            .cloned()
            .map(|e| E::from_shell_in(e, &[], session))
            .collect();
        super::drop_parts::without_pins(&mut list);
        let mut text = false;
        for entry in &mut list {
            let E::Item(i) = entry else { continue };
            let Some(verb) = i.verb.as_deref() else {
                continue;
            };
            let key = if verb.eq_ignore_ascii_case("NewFolder") {
                i.command = C::Desktop(A::NewFolder);
                "new_sub_folder"
            } else if verb.eq_ignore_ascii_case(".txt") {
                i.command = C::Desktop(A::NewText);
                text = true;
                "new_text"
            } else if verb.eq_ignore_ascii_case("NewLink") {
                "new_shortcut"
            } else {
                continue;
            };
            i.access = i.access.or_else(|| own_access(key, &i.label, None));
        }
        if !text {
            list.push(row(t!("menu.new_text_file"), A::NewText));
        }
        if self.open.as_slice() == [slot]
            && let Some(command) = selected
        {
            self.highlighted = list
                .iter()
                .position(|e| matches!(e, E::Item(i) if i.enabled && i.command == command));
        }
        *children = list;
    }
}

impl Explorer {
    /// A deferred submenu may be recognizable only now, by its commands.
    pub(super) fn desktop_new_filled(
        &mut self,
        filled: &super::lazy::Filled,
        cx: &mut Context<Self>,
    ) {
        if self.desktop_root.is_some()
            && let Some(menu) = self.context_menu.open.as_mut()
            && menu.serial == filled.menu
            && menu.targets.is_empty()
            && let Ok(rows) = &filled.result
            && WindowsOwn::by_verb(rows) == Some(WindowsOwn::New)
        {
            let session = (menu.shell_session != Some(filled.session)).then_some(filled.session);
            menu.set_desktop_new(rows, None, session);
            cx.notify();
        }
    }

    /// The user may have entered New before its deferred index arrived.
    pub(super) fn fill_open_desktop_new(&mut self) {
        if self.desktop_root.is_some()
            && let Some(slot) = self
                .context_menu
                .open
                .as_ref()
                .and_then(ContextMenu::open_desktop_new)
        {
            self.fill_lazy_submenu(0, slot);
        }
    }

    /// The virtual desktop offers commands the filesystem background lacks.
    /// Query both in the isolated host: the latter also has folder-only actions.
    pub(super) fn request_desktop_commands(
        &self,
        paths: Vec<PathBuf>,
        reads: Arc<super::windows_menu::PackagedReads>,
    ) {
        let request = reads.request;
        let shell = Arc::clone(&self.services.shell);
        let tx = self.events_tx.clone();
        spawn_thread("desktop-commands", move || {
            let source = MenuHandler::desktop_background();
            let result = shell
                .shell_menu_handler(&paths, true, false, &source, request)
                .map(|(mut part, took)| {
                    part.entries = super::windows_menu::without_blocked(
                        part.entries,
                        &shell.blocked_shell_extensions(),
                    );
                    (part, took)
                });
            super::ShellMenuEvent::Extra {
                request,
                source,
                result,
            }
            .send(&tx, &shell);
            drop(reads);
        });
    }

    pub(crate) fn desktop_drop_menu(
        &mut self,
        at: (i32, i32),
        sources: Vec<PathBuf>,
        dest: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::explorer::{
            dnd::{PendingDrop, desktop_drop},
            drop_policy::Op,
        };
        if let Op::Ask { default, offers } = desktop_drop(&sources, &dest, cx) {
            let scale = window.scale_factor();
            let position = point(px(at.0 as f32 / scale), px(at.1 as f32 / scale));
            self.open_drop_menu(
                PendingDrop::paths(sources, Some(dest)),
                default,
                offers,
                position,
                window,
                cx,
            );
            if let Some(menu) = self.context_menu.open.as_mut() {
                menu.at = at;
                return;
            }
        }
        window.remove_window();
    }

    pub(crate) fn desktop_menu(
        &mut self,
        at: (i32, i32),
        sel: Selection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.release_shell_menu();
        let scale = window.scale_factor();
        let position = point(px(at.0 as f32 / scale), px(at.1 as f32 / scale));
        // The transient owner has no tab selection. Supply the paths from the
        // shell view to the ordinary file menu, including its Open with submenu.
        let menu = if !sel.virtual_items && !sel.targets.is_empty() {
            self.target_menu(position, sel.targets, false, cx)
        } else {
            let entries = special_entries(&sel, self.services.shell.clipboard_has_files());
            let entries = super::build::as_set(entries, false, None, cx);
            let mut menu = ContextMenu::new(
                position,
                entries,
                cx.focus_handle(),
                sel.targets,
                Some(&**cx),
            );
            self.add_windows_menu(&mut menu, cx);
            menu
        };
        window.focus(&menu.focus, cx);
        self.show_menu(menu, window, cx);
        if let Some(menu) = self.context_menu.open.as_mut() {
            menu.at = at;
        }
    }
}

pub(super) const fn glyph(action: A) -> Option<Icon> {
    Some(match action {
        A::Open | A::VirtualOpen => Icon::Open,
        A::Desktop => Icon::Folder,
        A::Cut => Icon::Cut,
        A::Copy => Icon::Copy,
        A::Paste => Icon::Paste,
        A::Rename => Icon::Rename,
        A::CopyPath => Icon::CopyPath,
        A::Terminal => Icon::Terminal,
        A::Properties | A::VirtualProperties => Icon::Info,
        A::Refresh => Icon::Refresh,
        A::Display => Icon::Settings,
        A::Personalize => Icon::Image,
        A::NewFolder => Icon::FolderPlus,
        A::NewText => Icon::Plus,
        A::ChooseApp => Icon::OpenWith,
        _ => return None,
    })
}

/// Arke already offers these actions on the desktop. Apply the same duplicate
/// filtering as a tab without changing where the desktop's commands are executed.
pub(super) const fn equivalent(command: C) -> C {
    match command {
        C::Desktop(A::Open | A::VirtualOpen) => C::Open,
        C::Desktop(A::Cut) => C::Cut,
        C::Desktop(A::Copy) => C::Copy,
        C::Desktop(A::Paste) => C::Paste,
        C::Desktop(A::Refresh) => C::Refresh,
        C::Desktop(A::Rename) => C::Rename,
        C::Desktop(A::CopyPath) => C::CopyPath,
        C::Desktop(A::Properties | A::VirtualProperties) => C::Properties,
        C::Desktop(A::Terminal) => C::OpenTerminal,
        _ => command,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn commands(rows: &[E]) -> Vec<A> {
        let mut result = Vec::new();
        for row in rows {
            match row {
                E::Item(item) if item.enabled => {
                    if let C::Desktop(a) = item.command {
                        result.push(a);
                    }
                }
                E::Actions(items) => {
                    for item in items {
                        if let C::Desktop(a) = item.command {
                            result.push(a);
                        }
                    }
                }
                E::Submenu { children, .. } => result.extend(commands(children)),
                _ => {}
            }
        }
        result
    }

    #[test]
    fn desktop_menu_more_options_is_arkes_submenu_and_ends_the_background_menu() {
        let mut s = Selection {
            targets: vec![],
            virtual_items: false,
            size: 48,
        };
        let rows = special_entries(&s, false);
        let E::Submenu { label, access, .. } = super::super::build::more_options() else {
            panic!()
        };
        assert!(matches!(rows.last(), Some(E::Submenu {
            label: title, access: key, shell: true, enabled: true, children, ..
        }) if *title == label && *key == access && !children.is_empty()));
        s.targets.push((r"C:\fake\thing.txt".into(), false));
        s.virtual_items = true;
        let rows = special_entries(&s, false);
        assert_eq!(
            rows.iter()
                .filter(|row| matches!(row, E::Submenu { shell: true, .. }))
                .count(),
            1
        );
    }

    #[test]
    fn desktop_menu_empty_space_is_not_a_file() {
        let s = Selection {
            targets: vec![],
            virtual_items: false,
            size: 48,
        };
        let empty = commands(&special_entries(&s, false));
        assert!(
            empty.contains(&A::Refresh)
                && empty.contains(&A::Display)
                && empty.contains(&A::NewFolder)
        );
        assert!(!empty.contains(&A::Paste) && !empty.contains(&A::Rename));
        assert!(commands(&special_entries(&s, true)).contains(&A::Paste));
    }

    #[test]
    fn desktop_menu_virtual_selections_are_safe() {
        let mut s = Selection {
            targets: Vec::new(),
            virtual_items: true,
            size: 0,
        };
        let special = commands(&special_entries(&s, false));
        assert!(
            !special_entries(&s, false)
                .iter()
                .any(|e| matches!(e, E::Submenu { shell: true, .. }))
        );
        s.targets.push(("::{test}".into(), false));
        let virtual_item = commands(&special_entries(&s, false));
        assert!(
            virtual_item.contains(&A::VirtualOpen) && virtual_item.contains(&A::VirtualProperties)
        );
        assert!(!virtual_item.contains(&A::Cut) && !virtual_item.contains(&A::Rename));
        assert!(
            !special.contains(&A::NewFolder)
                && !special.contains(&A::Paste)
                && !special.contains(&A::Copy)
        );
    }
}
