// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Windows sends Open and, separately, the items from Show in folder.
//! A Select can win that race. It never opens a second window. Only the
//! matching, visible directory view can consume it, once and before expiry.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, EntityId, Global, WindowHandle};

use crate::app_windows::{bring_to_front, last_window_here};
use crate::explorer::Explorer;
use crate::instance::{Reply, SERVER_ACK_TIMEOUT};
use crate::settings::SettingsStore;
use crate::workspace::Workspace;

const LIMIT: usize = 32;

#[derive(Default)]
struct Pending {
    serial: u64,
    by_folder: HashMap<String, u64>,
}
impl Global for Pending {}

impl Pending {
    fn accept(&mut self, key: &str, reply: &flume::Sender<Reply>) -> Option<u64> {
        if self.by_folder.len() >= LIMIT && !self.by_folder.contains_key(key) {
            let _ = reply.try_send(Reply::Status(false));
            return None;
        }
        reply.try_send(Reply::Status(true)).ok()?;
        self.serial = self.serial.wrapping_add(1);
        self.by_folder.insert(key.to_owned(), self.serial);
        Some(self.serial)
    }

    fn current(&self, key: &str, serial: u64) -> bool {
        self.by_folder.get(key) == Some(&serial)
    }

    fn finish(&mut self, key: &str, serial: u64) {
        if self.current(key, serial) {
            self.by_folder.remove(key);
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ResultState {
    Loading,
    Completed,
    Missing,
    Cancelled,
    Expired,
}

type Visit = (EntityId, arke_core::Gen);

fn enabled(cx: &App) -> bool {
    SettingsStore::try_global(cx).is_some_and(|store| {
        let s = &store.read(cx).settings;
        crate::entry_points::route(s, arke_core::shell_routes::Installation::Installed)
            .handles(arke_core::shell_routes::Entry::Locate)
    })
}

fn direct_names(folder: &Path, items: &[PathBuf]) -> Option<Vec<Arc<str>>> {
    if !folder.is_absolute() || items.is_empty() || items.len() > 4096 {
        return None;
    }
    let displayed = arke_core::path::shown(folder);
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    for path in items {
        if !arke_core::path::same(path.parent()?, &displayed) {
            return None;
        }
        let name = path.file_name()?.to_str()?;
        if name.is_empty() || name.contains([':', '/', '\\', '\0']) {
            return None;
        }
        if seen.insert(name) {
            names.push(Arc::from(name));
        }
    }
    Some(names)
}

// Match exact case first. A case-sensitive directory can contain two names
// that fold to the same string. Never guess which one was meant.
fn visible_names<'a>(
    wanted: &[Arc<str>],
    visible: impl Iterator<Item = &'a Arc<str>>,
) -> Option<Vec<Arc<str>>> {
    // The common case is a single download. Keep it allocation free until
    // a match is found, even when the directory has hundreds of thousands of rows.
    if let [target] = wanted {
        let mut candidate = None;
        let mut ambiguous = false;
        for name in visible {
            if name == target {
                return Some(vec![Arc::clone(name)]);
            }
            if name.eq_ignore_ascii_case(target) {
                ambiguous |= candidate.replace(name).is_some();
            }
        }
        return if ambiguous {
            None
        } else {
            Some(vec![Arc::clone(candidate?)])
        };
    }
    let mut exact = HashSet::new();
    let mut folded = HashMap::new();
    for name in wanted {
        folded.insert(name.to_ascii_lowercase(), None);
    }
    let mut ambiguous = HashSet::new();
    let mut key = String::new();
    for name in visible {
        key.clear();
        key.push_str(name);
        key.make_ascii_lowercase();
        if let Some(slot) = folded.get_mut(&key) {
            exact.insert(name.as_ref());
            if slot.replace(Arc::clone(name)).is_some() {
                ambiguous.insert(key.clone());
            }
        }
    }
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for item in wanted {
        let actual = if exact.contains(item.as_ref()) {
            Arc::clone(item)
        } else {
            let key = item.to_ascii_lowercase();
            if ambiguous.contains(&key) {
                return None;
            }
            Arc::clone(folded.get(&key)?.as_ref()?)
        };
        if seen.insert(Arc::clone(&actual)) {
            result.push(actual);
        }
    }
    Some(result)
}

struct Selection {
    folder: PathBuf,
    names: Vec<Arc<str>>,
    deadline: Instant,
    bound: Option<(WindowHandle<Workspace>, Visit)>,
}

impl Selection {
    fn step(&mut self, cx: &mut App) -> ResultState {
        if Instant::now() >= self.deadline {
            return ResultState::Expired;
        }
        if !enabled(cx) {
            return ResultState::Cancelled;
        }
        let window = if let Some((handler, _)) = self.bound {
            handler
        } else if let Some(handler) = last_window_here(cx) {
            handler
        } else {
            return ResultState::Loading;
        };
        let Ok(workspace) = window.read(cx) else {
            return ResultState::Cancelled;
        };
        let view = workspace.active_view().clone();
        let current = view.read(cx);
        let same_folder = current
            .display_path()
            .is_some_and(|p| arke_core::path::same(&self.folder, p));
        if !same_folder {
            return if self.bound.is_none() {
                ResultState::Loading
            } else {
                ResultState::Cancelled
            };
        }
        let Some((generation, ready)) = current.location_generation() else {
            return ResultState::Cancelled;
        };
        let visit = (view.entity_id(), generation);
        if self.bound.is_some_and(|(_, bound)| bound != visit) {
            return ResultState::Cancelled;
        }
        self.bound = Some((window, visit));
        if !ready {
            return ResultState::Loading;
        }
        let Some(names) = listed_names(current, &self.names) else {
            return ResultState::Missing;
        };
        if Instant::now() >= self.deadline {
            return ResultState::Expired;
        }
        // No asynchronous boundary between the last check and the selection.
        let selected = window.update(cx, |workspace, window, cx| {
            if workspace.active_view() != &view {
                return false;
            }
            let done = view.update(cx, |view, cx| {
                view.select_in_folder(&self.folder, names.clone(), cx)
                    && names.iter().all(|n| view.selection.contains(n))
            });
            if done {
                bring_to_front(window, None);
            }
            done
        });
        if matches!(selected, Ok(true)) {
            cx.activate(true);
            ResultState::Completed
        } else {
            ResultState::Cancelled
        }
    }
}

fn listed_names(view: &Explorer, names: &[Arc<str>]) -> Option<Vec<Arc<str>>> {
    let entries = view.view()?;
    visible_names(names, entries.iter().map(|e| &e.name))
}

pub(crate) fn submit(
    folder: PathBuf,
    items: &[PathBuf],
    deadline: Option<Instant>,
    reply: &flume::Sender<Reply>,
    cx: &mut App,
) {
    let now = Instant::now();
    let Some(deadline) = deadline.filter(|t| *t > now && enabled(cx)) else {
        let _ = reply.try_send(Reply::Status(false));
        return;
    };
    let Some(names) = direct_names(&folder, items) else {
        let _ = reply.try_send(Reply::Status(false));
        return;
    };
    let deadline = deadline.min(now + SERVER_ACK_TIMEOUT);
    let key = arke_core::path::key(&folder);
    let Some(id) = cx.default_global::<Pending>().accept(&key, reply) else {
        return;
    };
    log::info!("location {id}: accepted {} items", names.len());
    let mut selection = Selection {
        folder,
        names,
        deadline,
        bound: None,
    };
    cx.spawn(async move |cx| {
        let mut delay = 16;
        loop {
            let outcome = cx.update(|cx| {
                if !cx.global::<Pending>().current(&key, id) {
                    return ResultState::Cancelled;
                }
                selection.step(cx)
            });
            if outcome != ResultState::Loading {
                cx.update(|cx| cx.global_mut::<Pending>().finish(&key, id));
                log::info!("location {id}: {outcome:?}");
                return;
            }
            cx.background_executor()
                .timer(Duration::from_millis(delay))
                .await;
            delay = (delay * 2).min(160);
        }
    })
    .detach();
}

#[cfg(test)]
mod tests;
