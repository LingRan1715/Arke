// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Native theme shelf, with local JSON exchange kept separate from a full backup.
use super::rows::{card, readable, set, text_button};
use super::tiles::{self, TileLook};
use super::{Browse, Page, SettingsEvent, SettingsPanel, Workspace};
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::components::{Button, IconButton};
use crate::settings::{
    SettingsStore, ThemeMode,
    style::{NamedStyle, STYLE_BYTES, Style},
};
use crate::text_input::{InputEvent, TextInput};
use crate::theme;
use gpui::{
    AnyElement, ClickEvent, Context, Entity, Focusable as _, SharedString, Window, div, prelude::*,
    svg,
};
use std::borrow::Cow;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Library {
    editing: Option<Edit>,
    open: bool,
    notice: Option<String>,
    undo: Option<Style>,
}

#[derive(Clone)]
enum Edit {
    New,
    Rename(String),
    Delete(String),
}

fn read_theme(path: &Path) -> Option<NamedStyle> {
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > STYLE_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(STYLE_BYTES + 1).read_to_end(&mut bytes).ok()?;
    NamedStyle::decode(&bytes)
}

fn export_theme(folder: &Path, item: &NamedStyle) -> Option<PathBuf> {
    let bytes = item.encode()?;
    // A user-supplied theme name is never a filename. Never replace an existing file.
    for n in 1..=1000 {
        let file = if n == 1 {
            "Limen.theme.json".to_owned()
        } else {
            format!("Limen ({n}).theme.json")
        };
        let path = folder.join(file);
        match std::fs::File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(&bytes).and_then(|()| file.sync_all()).ok()?;
                return Some(path);
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return None,
        }
    }
    None
}

impl Workspace {
    pub(super) fn export_style(&self, item: &NamedStyle, cx: &mut Context<Self>) {
        use crate::shell::{KnownFolder, PlaceKind};
        let places = &self.active_view().read(cx).places;
        let dir = places
            .iter()
            .find(|p| matches!(p.kind, PlaceKind::Folder(KnownFolder::Downloads)))
            .map(|p| p.path.clone());
        let Some(panel) = self.settings_view() else {
            return;
        };
        let item = item.clone();
        let written = cx
            .background_executor()
            .spawn(async move { dir.and_then(|folder| export_theme(&folder, &item)) });
        cx.spawn(async move |_, cx| {
            let result = written.await;
            let _ = panel.update(cx, |this, cx| {
                this.library.notice = Some(match result {
                    Some(path) => {
                        t!("backup.exported", path = path.display().to_string()).into_owned()
                    }
                    None => t!("studio.write_failure").into_owned(),
                });
                cx.notify();
            });
        })
        .detach();
    }
}

impl SettingsPanel {
    pub(super) fn import_style(path: PathBuf, cx: &mut Context<Self>) {
        let file = cx
            .background_executor()
            .spawn(async move { read_theme(&path) });
        cx.spawn(async move |this, cx| {
            let item = file.await;
            let _ = this.update(cx, |panel, cx| {
                let mut added = false;
                if let Some(item) = item {
                    set(cx, |s| added = s.studio.add_style(item));
                }
                panel.library.open = true;
                panel.library.notice = (!added).then(|| t!("studio.theme_problem").into_owned());
                cx.notify();
            });
        })
        .detach();
    }

    fn edit_style(&mut self, change: Edit, window: &mut Window, cx: &mut Context<Self>) {
        let old = match &change {
            Edit::Rename(name) => name.clone(),
            _ => String::new(),
        };
        let focus = !matches!(change, Edit::Delete(_));
        self.library.editing = Some(change);
        self.library.open = true;
        self.library.notice = None;
        self.style_name
            .update(cx, |input, cx| input.set_text(old, cx));
        if focus {
            window.focus(&self.style_name.focus_handle(cx), cx);
        }
        cx.notify();
    }

    pub(super) fn edit_style_input(
        &mut self,
        _: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Confirm => self.confirm_style(window, cx),
            InputEvent::Cancel => self.cancel_style(window, cx),
            InputEvent::Changed => {}
        }
    }

    pub(super) fn cancel_style(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.library.editing = None;
        self.library.notice = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn editing_style(&self) -> bool {
        self.library.editing.is_some()
    }

    fn confirm_style(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.library.editing.clone() else {
            return;
        };
        let name = self.style_name.read(cx).committed_text().trim().to_owned();
        let mut ok = false;
        set(cx, |s| {
            if !matches!(edit, Edit::Delete(_))
                && (!NamedStyle::name_ok(&name)
                    || Style::presets().iter().any(|(key, _)| t!(*key) == name))
            {
                return;
            }
            match edit {
                Edit::New => {
                    let style = Style::current(s);
                    ok = s.studio.add_style(NamedStyle { name, style });
                }
                Edit::Rename(old) => {
                    if name != old && s.studio.styles.iter().any(|e| e.name == name) {
                        return;
                    }
                    if let Some(entry) = s.studio.styles.iter_mut().find(|e| e.name == old) {
                        entry.name = name;
                        ok = true;
                    }
                }
                Edit::Delete(old) => {
                    if let Some(at) = s.studio.styles.iter().position(|e| e.name == old) {
                        s.studio.styles.remove(at);
                        ok = true;
                    }
                }
            }
        });
        if ok {
            self.cancel_style(window, cx);
        } else {
            self.library.notice = Some(t!("studio.theme_problem").into_owned());
            cx.notify();
        }
    }

    fn use_style(&mut self, style: &Style, cx: &mut Context<Self>) {
        let before = Style::current(&SettingsStore::global(cx).read(cx).settings);
        if before == *style {
            return;
        }
        self.library.undo = Some(before);
        self.library.notice = None;
        set(cx, |s| style.apply(s));
        cx.notify();
    }
}

fn edit_form(p: &Page<'_>, edit: &Edit, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let deleting = matches!(edit, Edit::Delete(_));
    let editor = match edit {
        Edit::Delete(name) => readable(format!("{}  {}", t!("studio.remove_theme"), name)),
        _ => crate::components::field(&p.panel.style_name, p.window, cx)
            .min_w_0()
            .flex_1()
            .debug_selector(|| "studio-name".to_owned())
            .into_any_element(),
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme::s_8())
        .child(editor)
        .child(text_button(
            "style-cancel",
            t!("confirm.cancel"),
            cx.listener(|this, _, window, cx| this.cancel_style(window, cx)),
        ))
        .child(text_button(
            "style-accept",
            if deleting {
                t!("cmd.delete")
            } else {
                t!("owncmd.save")
            },
            cx.listener(|this, _, window, cx| this.confirm_style(window, cx)),
        ))
        .into_any_element()
}

fn saved_row(index: usize, item: &NamedStyle, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let key = |tag| SharedString::from(format!("style-{tag}-{index}"));
    let name = &item.name;
    let style = item.style.clone();
    let export = item.clone();
    let rename = name.clone();
    let delete = name.clone();
    let icon = |id, icon, title: &str| {
        IconButton::new(key(id), icon, format!("{title} · {name}"))
            .key_stop()
            .quiet()
            .tooltip(super::super::tooltip(title.to_owned()))
    };
    div()
        .flex()
        .items_center()
        .gap(theme::s_8())
        .child(
            div()
                .size(theme::icon())
                .rounded(theme::r_4())
                .bg(theme::swatch_color(super::appearance::accent_color(
                    style.accent,
                ))),
        )
        .child(
            div().flex_1().min_w_0().truncate().child(
                Button::new(key("apply"), name.clone())
                    .in_row()
                    .key_stop()
                    .on_click(cx.listener(move |this, _, _, cx| this.use_style(&style, cx))),
            ),
        )
        .child(
            icon("rename", Icon::Rename, &t!("cmd.rename")).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.edit_style(Edit::Rename(rename.clone()), window, cx);
                },
            )),
        )
        .child(icon("export", Icon::Share, &t!("backup.export")).on_click(
            cx.listener(move |_, _, _, cx| cx.emit(SettingsEvent::ExportStyle(export.clone()))),
        ))
        .child(
            icon("delete", Icon::Trash, &t!("cmd.delete")).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.edit_style(Edit::Delete(delete.clone()), window, cx);
                },
            )),
        )
        .into_any_element()
}

fn manager(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let lib = &p.panel.library;
    let styles = &p.s.studio.styles;
    let current = NamedStyle {
        name: "Limen".into(),
        style: Style::current(p.s),
    };
    div()
        .flex()
        .flex_col()
        .gap(theme::s_8())
        .border_t_1()
        .border_color(theme::line())
        .p(theme::s_16())
        .when_some(lib.editing.as_ref(), |d, edit| {
            d.child(edit_form(p, edit, cx))
        })
        .children(lib.notice.clone().map(readable))
        .children(
            styles
                .iter()
                .enumerate()
                .map(|(i, item)| saved_row(i, item, cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(theme::s_8())
                .child(
                    div()
                        .flex_1()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(readable(t!("studio.theme_file").into_owned())),
                )
                .child(text_button(
                    "style-import",
                    t!("studio.import_theme"),
                    cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Browse(Browse::ImportStyle))),
                ))
                .child(text_button(
                    "style-export",
                    t!("backup.export"),
                    cx.listener(move |_, _, _, cx| {
                        cx.emit(SettingsEvent::ExportStyle(current.clone()));
                    }),
                )),
        )
        .into_any_element()
}

fn thumbnail(style: &Style, index: usize, active: bool) -> gpui::Div {
    let night = matches!(style.theme, ThemeMode::Dark)
        || style.theme == ThemeMode::System && theme::is_dark();
    let mut look = TileLook::mode(night.then_some(style.shade));
    let accent = if night && style.separate {
        style.dark_accent
    } else {
        style.accent
    };
    if let Some(color) = crate::workspace::chosen_accent(accent) {
        look.accent = theme::swatch_color(color);
    }
    let backdrop = theme::blend(
        look.frame,
        look.accent,
        if index == 1 { 0.07 } else { 0.19 },
    );
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(theme::scaled_px(64.))
        .bg(backdrop)
        .overflow_hidden()
        .child(
            div()
                .w(gpui::relative(0.78))
                .h(theme::scaled_px(48.))
                .min_w_0()
                .rounded(theme::r_4())
                .shadow(theme::elev_thumb())
                .overflow_hidden()
                .child(tiles::mini_window(look, 128.).w_full()),
        )
        .when(active, |d| {
            d.child(
                div()
                    .absolute()
                    .bottom(theme::s_6())
                    .right(theme::s_6())
                    .size(theme::s_16() + theme::s_4())
                    .rounded(theme::R_FULL)
                    .bg(theme::signal())
                    .border_2()
                    .border_color(theme::card())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path(Icon::Check.path())
                            .size(theme::icon_sm())
                            .text_color(theme::on_signal()),
                    ),
            )
        })
}

fn swatch(
    label: String,
    index: usize,
    style: &Style,
    active: bool,
    held: tiles::Held,
    pick: tiles::OnPick,
) -> AnyElement {
    let art = thumbnail(style, index, active);
    div()
        .id(("style-choice", index))
        .debug_selector(move || format!("style-choice-{index}"))
        .a11y(gpui::Role::RadioButton, label.clone())
        .aria_toggled(crate::a11y::toggled(active))
        .when(
            held.0 && active,
            gpui::StatefulInteractiveElement::aria_active_descendant,
        )
        .when(held.1 && active, |d| d.shadow(theme::focus_ring()))
        .min_w_0()
        .flex_1()
        .flex()
        .flex_col()
        .cursor_pointer()
        .rounded(theme::r_8())
        .border_2()
        .overflow_hidden()
        .border_color(if active {
            theme::signal()
        } else {
            theme::line()
        })
        .when(!active, |d| {
            d.hover(|s| s.border_color(theme::line_strong()))
        })
        .child(art)
        .child(
            div()
                .flex()
                .h(theme::h_ctl_sm())
                .px(theme::s_4())
                .justify_center()
                .items_center()
                .when(active, |d| d.bg(theme::signal_wash()))
                .child(
                    div()
                        .text_size(theme::fs_12())
                        .min_w_0()
                        .truncate()
                        .child(label.clone()),
                ),
        )
        .tooltip(super::super::tooltip(label))
        .on_click(move |_, _, cx| pick(cx))
        .into_any_element()
}

fn options(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let current = Style::current(p.s);
    let choices = Style::presets();
    let focus = &p.panel.radios[2];
    let held = focus.is_focused(p.window);
    let mut selected = None;
    let mut actions = Vec::new();
    let mut tiles = Vec::new();
    for (i, (id, style)) in choices.into_iter().enumerate() {
        let panel = cx.weak_entity();
        let value = style.clone();
        let apply: tiles::OnPick = Rc::new(move |cx| {
            let _ = panel.update(cx, |this, cx| this.use_style(&value, cx));
        });
        let active = style == current;
        if active {
            selected = Some(i);
        }
        tiles.push(swatch(
            t!(id).into_owned(),
            i,
            &style,
            active,
            (held, held && p.window.last_input_was_keyboard()),
            Rc::clone(&apply),
        ));
        actions.push(apply);
    }
    if p.ui.viewport.width < theme::width_for_text(730.) {
        let bottom = tiles.split_off(3);
        tiles = vec![
            div()
                .w_full()
                .flex()
                .gap(theme::s_8())
                .children(tiles)
                .into_any_element(),
            div()
                .w_full()
                .flex()
                .gap(theme::s_8())
                .children(bottom)
                .into_any_element(),
        ];
    }
    tiles::radio_group_with(
        "style-presets",
        t!("studio.presets"),
        focus,
        actions,
        selected,
        tiles,
    )
    .w_full()
    .into_any_element()
}

pub(super) fn presets(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let lib = &p.panel.library;
    let menu = t!("studio.manage_theme").into_owned();
    let actions = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme::s_4())
        .when(lib.undo.is_some(), |d| {
            d.child(
                IconButton::new("style-undo", Icon::Undo, t!("cmd.undo").into_owned())
                    .key_stop()
                    .quiet()
                    .tooltip(super::super::tooltip(t!("cmd.undo").into_owned()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(old) = this.library.undo.take() {
                            set(cx, |s| old.apply(s));
                        }
                        cx.notify();
                    })),
            )
        })
        .child(
            Button::new("style-save", t!("studio.save_theme").into_owned())
                .key_stop()
                .icon(Icon::Plus)
                .selector("style-save")
                .on_click(
                    cx.listener(|this, _, window, cx| this.edit_style(Edit::New, window, cx)),
                ),
        )
        .child(
            IconButton::new("style-manage", Icon::More, menu.clone())
                .key_stop()
                .selected(lib.open)
                .tooltip(super::super::tooltip(menu))
                .selector("style-manage")
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.library.open ^= true;
                    this.library.editing = None;
                    this.library.notice = None;
                    cx.notify();
                })),
        );
    div()
        .flex()
        .flex_col()
        .child(card(
            Icon::Theme,
            t!("studio.presets"),
            None,
            actions.into_any_element(),
        ))
        .child(
            div()
                .px(theme::s_16())
                .pb(theme::s_16())
                .child(options(p, cx)),
        )
        .when(lib.open, |d| d.child(manager(p, cx)))
        .into_any_element()
}

pub(super) fn mono(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let mut fonts = vec![(0, t!("settings.font_default"))];
    let mut active = 0;
    for family in [
        "Cascadia Mono",
        "Consolas",
        "Courier New",
        "Lucida Console",
        "Cascadia Code",
    ] {
        if !p.panel.fonts.iter().any(|f| f.as_ref() == family) && family != p.s.studio.mono {
            continue;
        }
        if family == p.s.studio.mono {
            active = fonts.len();
        }
        fonts.push((fonts.len(), Cow::Borrowed(family)));
    }
    if active == 0 && !p.s.studio.mono.is_empty() {
        active = fonts.len();
        fonts.push((active, Cow::Owned(p.s.studio.mono.clone())));
    }
    let values = fonts
        .iter()
        .map(|(ix, name)| {
            if *ix == 0 {
                String::new()
            } else {
                name.to_string()
            }
        })
        .collect::<Vec<_>>();
    let control = super::rows::choice(
        "mono-font",
        &fonts,
        active,
        move |s, i| s.studio.mono.clone_from(&values[i]),
        p.ui,
    );
    card(Icon::Terminal, t!("studio.mono"), None, control)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn theme_names_never_choose_or_replace_the_export_path() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Limen.theme.json");
        std::fs::write(&old, b"original").unwrap();
        let style = NamedStyle {
            name: "../example".into(),
            style: Style::default(),
        };
        let new = export_theme(dir.path(), &style).unwrap();
        assert_eq!(new.parent(), Some(dir.path()));
        assert_ne!(new, old);
        assert_eq!(std::fs::read(&old).unwrap(), b"original");
        assert_eq!(read_theme(&new), Some(style));
    }
}
