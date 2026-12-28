// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Windows shortcut menus share actions and extension grouping in both views.
//! The desktop source verifies the exact path before providing Explorer-only verbs.
use super::{C, E, Icon};
use crate::{
    explorer::{
        AppEvent, Explorer,
        menu::{
            ContextMenu, ShellMenuEvent, pin_key, placeholder,
            windows_menu::{EXPLORER_ONLY_VERBS, entry_pin, is_blocked, repeats_rows, same_label},
        },
    },
    settings::SettingsStore,
    shell::{HandlerKind, MenuHandler, Shell, ShellMenuEntry},
};
use std::{path::PathBuf, sync::Arc};

pub(in crate::explorer::menu) struct Coverage {
    labels: Vec<String>,
    loose: usize,
}

/// The automation collection gives us titles, not canonical verbs. Match them
/// against the *unfiltered* system menu, including disabled and blocked rows.
/// Explorer-only actions must run on Explorer's own objects, not a file menu.
pub(in crate::explorer::menu) fn covered(entries: &[ShellMenuEntry]) -> Coverage {
    // Explorer also offers Rename when the file query didn't request CMF_CANRENAME.
    let locale = crate::platform::sys::system_display_locale().unwrap_or("en");
    let mut labels = vec![t!("menu.rename", locale = locale).into_owned()];
    let mut loose = 0;
    for e in entries {
        match e {
            ShellMenuEntry::Item {
                enabled: true,
                verb: Some(verb),
                ..
            } if EXPLORER_ONLY_VERBS
                .iter()
                .any(|v| v.eq_ignore_ascii_case(verb)) => {}
            ShellMenuEntry::Item { label, .. } | ShellMenuEntry::Submenu { label, .. } => {
                if matches!(
                    e,
                    ShellMenuEntry::Item {
                        enabled: true,
                        verb: None,
                        ..
                    }
                ) {
                    loose += 1;
                }
                labels.push(label.clone());
            }
            ShellMenuEntry::Separator => {}
        }
    }
    Coverage { labels, loose }
}

pub(in crate::explorer::menu) type Query = flume::Sender<(Coverage, Option<flume::Receiver<()>>)>;

/// Start both shell queries together. This worker keeps ownership of the desktop
/// session until the file menu supplies the labels to filter it against.
pub(in crate::explorer::menu) fn prefetch(
    shell: Arc<dyn Shell>,
    tx: flume::Sender<AppEvent>,
    paths: Vec<PathBuf>,
    pending: Arc<super::super::windows_menu::PackagedReads>,
) -> Query {
    let request = pending.request;
    let (send, ready): (Query, _) = flume::bounded(1);
    crate::explorer::spawn_thread("shortcut-verbs", move || {
        let source = MenuHandler::desktop_shortcut();
        let mut result = shell.shell_menu_handler(&paths, false, false, &source, request);
        let Ok((known, packaged)) = ready.recv() else {
            if let Ok((part, _)) = result {
                shell.release_shell_menu(part.session);
            }
            return;
        };
        if let Ok((part, _)) = &mut result {
            part.entries.retain(|row| {
                matches!(row, ShellMenuEntry::Item { label, .. }
                if !label.trim().is_empty() && !known.labels.iter().any(|s| same_label(s, label)))
            });
        }
        ShellMenuEvent::Extra {
            request,
            source,
            result,
        }
        .send(&tx, &shell);
        drop(pending);
        let groups = if known.loose >= 2 && !tx.is_disconnected() {
            read_groups(shell.as_ref(), &tx, &paths, request)
        } else {
            Vec::new()
        };
        // The UI is already usable. Don't leave empty rows for a slow packaged command.
        if let Some(done) = packaged {
            let _ = done.recv_timeout(std::time::Duration::from_millis(250));
        }
        let _ = tx.send(AppEvent::ShellMenu(ShellMenuEvent::ShortcutGroups {
            request,
            groups,
        }));
    });
    send
}

/// Group only rows the classic menu actually made available. In particular,
/// an app hiding its packaged command doesn't authorize invoking that command.
fn read_groups(
    shell: &dyn Shell,
    tx: &flume::Sender<AppEvent>,
    paths: &[PathBuf],
    request: u64,
) -> Vec<(String, Vec<String>)> {
    use crate::platform::desktop::{extension_product, on_sta};
    let Ok(handlers) = shell.shell_menu_handlers(paths, false) else {
        return Vec::new();
    };
    let blocked = shell.blocked_shell_extensions();
    let products = on_sta(|| {
        let mut products = std::collections::BTreeMap::new();
        for h in handlers {
            if h.kind == HandlerKind::Extension
                && !h.is_send_to()
                && !is_blocked(&h.clsid, &blocked)
                && let Some(product) = extension_product(&h.clsid)
            {
                products.entry(product).or_insert_with(Vec::new).push(h);
            }
        }
        Ok(products)
    })
    .unwrap_or_default();
    let mut groups = Vec::new();
    for ((_, title), extensions) in products {
        if extensions.len() < 2 {
            continue;
        }
        let mut names = Vec::new();
        for source in extensions {
            if tx.is_disconnected() {
                return Vec::new();
            }
            if let Ok((part, _)) = shell.shell_menu_handler(paths, false, false, &source, request) {
                shell.release_shell_menu(part.session);
                for entry in part.entries {
                    if let ShellMenuEntry::Item {
                        label,
                        enabled: true,
                        ..
                    } = entry
                    {
                        names.push(label);
                    }
                }
            }
        }
        if names.len() > 1 {
            groups.push((title, names));
        }
    }
    groups
}

/// Keep a complete application's submenu in preference to identical loose
/// commands. A disabled or unfinished group cannot replace working commands.
pub(in crate::explorer::menu) fn group(entries: &mut Vec<ShellMenuEntry>, pinned: &[String]) {
    let labels: Vec<_> = entries
        .iter()
        .filter_map(|row| match row {
            ShellMenuEntry::Item {
                label,
                enabled: true,
                verb: None,
                ..
            } => Some(label.clone()),
            _ => None,
        })
        .collect();
    let mut grouped = Vec::new();
    for row in entries.iter() {
        if let ShellMenuEntry::Submenu {
            label,
            children,
            enabled: true,
            lazy: None,
            ..
        } = row
            && repeats_rows(label, children, &labels, &[])
        {
            for child in children {
                if let ShellMenuEntry::Item {
                    label,
                    enabled: true,
                    ..
                } = child
                {
                    grouped.push(label.clone());
                }
            }
        }
    }
    entries.retain(|row| {
        !matches!(row, ShellMenuEntry::Item { label, verb: None, .. }
        if grouped.iter().any(|s| same_label(s, label)) && !pinned.contains(&pin_key(&[label])))
    });
}

fn command_item(entry: &E, name: &str) -> bool {
    matches!(entry, E::Item(i) if i.verb.as_deref().is_some_and(|v| v.eq_ignore_ascii_case(name)))
}

impl ContextMenu {
    pub(in crate::explorer::menu) fn is_file_shortcut(&self) -> bool {
        self.side.is_none()
            && self.shell_slot.is_some()
            && matches!(self.targets.as_slice(), [(path, false)]
                if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("lnk")))
    }

    pub(in crate::explorer::menu) fn reserve_shortcut_space(&mut self, cx: &mut gpui::App) {
        if self.expanded || self.shell_request.is_none() || !self.is_file_shortcut() {
            return;
        }
        let settings = &SettingsStore::global(cx).read(cx).settings;
        // Only the administrator verb belongs on the main menu by default.
        // Other extensions follow the same pins and expansion setting as a tab.
        self.shortcut_space = Some(1);
        self.sync_pinned(&settings.menu_pinned);
    }

    pub(in crate::explorer::menu) fn finish_shortcut(
        &mut self,
        groups: Vec<(String, Vec<String>)>,
        cx: &mut gpui::Context<Explorer>,
    ) {
        self.shortcut_query = None;
        self.set_shortcut_groups(groups);
        self.shortcut_space = None;
        self.sync_pinned(&SettingsStore::global(cx).read(cx).settings.menu_pinned);
    }

    fn set_shortcut_groups(&mut self, groups: Vec<(String, Vec<String>)>) {
        let Some(rows) = self.shell_children() else {
            return;
        };
        let mut classic = Vec::new();
        for (title, names) in groups {
            let children: Vec<_> = rows.iter().filter(|row| {
                matches!(row, E::Item(i) if i.enabled && i.verb.is_none() && matches!(i.command, C::Shell(_))
                    && names.iter().any(|name| same_label(&i.label, name)))
            }).cloned().collect();
            if children.len() > 1 {
                classic.push(E::Submenu {
                    pin: Some(pin_key(&[&title])),
                    label: title.into(),
                    access: None,
                    enabled: true,
                    icon: None,
                    glyph: None,
                    children,
                    shell: true,
                    lazy: None,
                    key: None,
                });
            }
        }
        // A packaged group can arrive after its leaves in the classic menu.
        // Keep the group accessible in More options without pinning it to the top.
        classic.extend(
            self.parts
                .iter()
                .flat_map(|(_, part)| part)
                .filter(|row| {
                    matches!(row, E::Submenu { children, enabled: true, lazy: None, .. }
                if super::super::windows_menu::repeats_classic_rows(children, rows))
                })
                .cloned(),
        );
        let hint = self.pin_hint;
        if let Some(children) = self.shell_children_mut() {
            for group in classic {
                if !children.iter().any(|e| entry_pin(e) == entry_pin(&group)) {
                    let at = if hint {
                        children.len().saturating_sub(2)
                    } else {
                        children.len()
                    };
                    children.insert(at, group);
                }
            }
        }
    }

    /// Use the existing pinned-row layout so late commands keep the highlight
    /// and open popup in place. This does not change the user's saved pins.
    pub(in crate::explorer::menu) fn file_action_rows(
        &mut self,
        found: &mut Vec<(String, E)>,
        pinned: &[String],
    ) {
        let Some(rows) = self.shell_children() else {
            return;
        };
        let action = |verb: &str| {
            rows.iter().enumerate().find_map(|(ix, row)| {
                if !command_item(row, verb) || self.hides_item(ix, row) {
                    return None;
                }
                let key = entry_pin(row)?;
                if pinned.iter().any(|k| k == key) {
                    return None;
                }
                Some((key.to_owned(), row.clone()))
            })
        };
        let mut share = action("Windows.ModernShare");
        if let Some(admin) = action("runas") {
            found.push(admin);
        }
        if !self.entries.iter().any(|e| matches!(e, E::Actions(_)))
            && let Some(row) = share.take()
        {
            found.push(row);
        }
        let share = share.and_then(|(_, row)| {
            let E::Item(mut button) = row else {
                return None;
            };
            button.glyph = Some(Icon::Share);
            button.access = None;
            Some(button)
        });
        if self.shell_request.is_none() && self.shell_session.is_none() {
            self.shortcut_query = None;
            self.shortcut_space = None;
        }
        if let Some(rows) = self.shortcut_space
            && rows > found.len()
        {
            found.push((String::new(), placeholder(t!("menu.loading"))));
        }
        if self.expanded {
            self.pinned_keys
                .extend(found.iter().map(|(key, _)| key.clone()));
            self.pinned_keys
                .extend(share.iter().filter_map(|b| b.pin.clone()));
        }
        if let Some((row, E::Actions(actions))) = self
            .entries
            .iter_mut()
            .enumerate()
            .find(|(_, e)| matches!(e, E::Actions(_)))
        {
            // A late Share arrives before Delete. Keep focus on the command,
            // and clear it if that command is no longer available.
            let focused = actions.get(self.action).map(|button| button.command);
            actions.retain(|i| {
                !i.verb
                    .as_deref()
                    .is_some_and(|v| v.eq_ignore_ascii_case("Windows.ModernShare"))
                    || i.pin.as_ref().is_some_and(|key| pinned.contains(key))
            });
            if let Some(share) = share {
                let at = actions
                    .iter()
                    .position(|i| i.command == C::Delete)
                    .unwrap_or(actions.len());
                actions.insert(at, share);
            }
            if let Some(command) = focused {
                if let Some(ix) = actions.iter().position(|button| button.command == command) {
                    self.action = ix;
                } else if self.open.is_empty() && self.highlighted == Some(row) {
                    self.highlighted = None;
                    self.action = 0;
                }
            }
        }
    }
}
