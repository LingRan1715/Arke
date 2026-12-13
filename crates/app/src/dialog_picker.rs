//! An opt-in, transient workspace over a Windows common dialog. The dialog remains owned
//! by its caller. Only an explicit activation or the pick button can send a selection.
use crate::{
    Services,
    a11y::A11yExt as _,
    components::{Button, ButtonVariant},
    platform::dialog_picker::{Dialog, Kind, Watcher},
    settings::{DialogPickerSettings, SettingsStore},
    shell::{self, WindowRef},
    theme::{self, UiFont as _},
    workspace::Workspace,
};
use gpui::{
    App, AppContext, ClickEvent, Context, Entity, FocusHandle, Focusable, KeyDownEvent,
    Subscription, Task, TitlebarOptions, Window, WindowHandle, WindowOptions, div, prelude::*,
    size,
};
use rust_i18n::t;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn options(store: &SettingsStore) -> Option<DialogPickerSettings> {
    let s = store.settings.dialog_picker;
    (store.loaded
        && store.settings.keep_running
        && s.enabled
        && (s.codex || s.chrome || s.edge)
        && (s.files || s.folders || s.save))
        .then_some(s)
}

pub(crate) fn follow(store: &Entity<SettingsStore>, services: &Services, cx: &mut App) {
    let mut listener = None;
    let services = services.clone();
    let mut apply = move |store: &Entity<SettingsStore>, cx: &mut App| {
        if options(store.read(cx)).is_none() {
            listener = None;
        } else if listener.is_none() {
            listener = Some(listen(services.clone(), cx));
        }
    };
    apply(store, cx);
    cx.observe(store, move |store, cx| apply(&store, cx))
        .detach();
}

fn listen(services: Services, cx: &mut App) -> Task<()> {
    cx.spawn(async move |cx| {
        let mut watcher = Watcher::default();
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let Some(settings) = cx.update(|cx| options(SettingsStore::global(cx).read(cx))) else {
                break;
            };
            let (next, request) = cx
                .background_executor()
                .spawn(async move {
                    let request = watcher.poll(settings);
                    (watcher, request)
                })
                .await;
            watcher = next;
            let Some(dialog) = request else {
                continue;
            };
            open(&services, dialog, cx).await;
        }
    })
}

pub(crate) async fn open(services: &Services, dialog: Dialog, cx: &mut gpui::AsyncApp) {
    if let Some(session) = cx.update(|cx| show(services, &dialog, cx)) {
        session.run(dialog, cx).await;
    }
}

struct Session {
    host: WindowHandle<Picker>,
    hwnd: WindowRef,
    selection: flume::Receiver<Vec<PathBuf>>,
}

impl Session {
    async fn run(&self, dialog: Dialog, cx: &mut gpui::AsyncApp) {
        let hwnd = self.hwnd;
        let original = dialog.clone();
        let ready = cx
            .background_executor()
            .spawn(async move { original.present(hwnd) })
            .await;
        if ready {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(90))
                    .await;
                if !dialog.alive() || dialog.front() {
                    break;
                }
                let paths = match self.selection.try_recv() {
                    Ok(paths) => paths,
                    Err(flume::TryRecvError::Empty) => continue,
                    Err(flume::TryRecvError::Disconnected) => break,
                };
                let request = dialog.clone();
                let value = cx
                    .background_executor()
                    .spawn(async move { request.prepare(&paths) })
                    .await;
                if !self
                    .host
                    .update(cx, |this, window, cx| {
                        if !window.is_window_active() || !this.allowed(cx) {
                            return false;
                        }
                        if value.is_none() {
                            this.invalid = true;
                            this.busy = false;
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
                if let Some(value) = value {
                    let request = dialog.clone();
                    cx.background_executor()
                        .spawn(async move { request.submit(hwnd, &value) })
                        .await;
                    break;
                }
            }
        }
        let _ = self.host.update(cx, |_, window, _| window.remove_window());
    }
}

fn show(services: &Services, dialog: &Dialog, cx: &mut App) -> Option<Session> {
    let settings = options(SettingsStore::global(cx).read(cx))?;
    if !dialog.allowed(settings) || !dialog.front() {
        return None;
    }
    let start = dialog
        .folder
        .clone()
        .unwrap_or_else(crate::platform::paths::home);
    let (tx, selection) = flume::bounded(1);
    let host = cx
        .open_window(
            WindowOptions {
                show: false,
                focus: false,
                titlebar: Some(TitlebarOptions {
                    title: Some(format!("Arke · {}", dialog.client.name()).into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_decorations: Some(crate::chrome::DECORATIONS),
                window_min_size: Some(size(theme::scaled_px(720.), theme::scaled_px(480.))),
                ..Default::default()
            },
            |window, cx| {
                let workspace = cx.new(|cx| {
                    Workspace::new(
                        services.clone(),
                        start,
                        false,
                        None,
                        None,
                        Instant::now(),
                        window,
                        cx,
                    )
                });
                let target = dialog.clone();
                window.on_window_should_close(cx, move |window, _| {
                    if let Some(hwnd) = shell::window_ref(window) {
                        target.restore(hwnd);
                    }
                    true
                });
                cx.new(|cx| Picker::new(workspace, dialog.clone(), tx, window, cx))
            },
        )
        .ok()?;
    let hwnd = host
        .update(cx, |_, window, _| {
            let hwnd = shell::window_ref(window);
            if hwnd.is_none() {
                window.remove_window();
            }
            hwnd
        })
        .ok()??;
    Some(Session {
        host,
        hwnd,
        selection,
    })
}

pub(crate) struct Picker {
    workspace: Entity<Workspace>,
    dialog: Dialog,
    selection: flume::Sender<Vec<PathBuf>>,
    busy: bool,
    invalid: bool,
    back: FocusHandle,
    confirm: FocusHandle,
    _settings: Subscription,
}

impl Picker {
    pub(crate) fn new(
        workspace: Entity<Workspace>,
        dialog: Dialog,
        selection: flume::Sender<Vec<PathBuf>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let store = SettingsStore::global(cx);
        let settings = cx.observe_in(&store, window, |this: &mut Self, _, window, cx| {
            if !this.allowed(cx) {
                this.dismiss(window);
            }
        });
        let focus = workspace.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        Self {
            workspace,
            dialog,
            selection,
            busy: false,
            invalid: false,
            back: cx.focus_handle(),
            confirm: cx.focus_handle(),
            _settings: settings,
        }
    }

    fn allowed(&self, cx: &mut App) -> bool {
        options(SettingsStore::global(cx).read(cx)).is_some_and(|s| self.dialog.allowed(s))
    }

    fn dismiss(&self, window: &mut Window) {
        if let Some(hwnd) = shell::window_ref(window) {
            self.dialog.restore(hwnd);
        }
        window.remove_window();
    }

    fn choose(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = !paths.is_empty() && self.selection.try_send(paths).is_ok();
        self.invalid = !self.busy;
        cx.notify();
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        let paths = self
            .workspace
            .read(cx)
            .picker_paths(self.dialog.kind != Kind::Files, cx);
        self.choose(paths, cx);
    }

    fn keys(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.control || key.modifiers.alt || key.modifiers.platform {
            return;
        }
        match key.key.as_str() {
            "escape" => self.dismiss(window),
            "tab" if self.back.is_focused(window) || self.confirm.is_focused(window) => {
                let forward = !key.modifiers.shift;
                if forward && self.back.is_focused(window) && !self.busy {
                    crate::keynav::focus(&self.confirm, window, cx);
                } else if !forward && self.confirm.is_focused(window) {
                    crate::keynav::focus(&self.back, window, cx);
                } else {
                    self.workspace
                        .update(cx, |ws, cx| ws.focus_from_picker(forward, window, cx));
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

pub(crate) fn focus_buttons(forward: bool, window: &mut Window, cx: &mut App) -> bool {
    let Some(Some(root)) = window.root::<Picker>() else {
        return false;
    };
    let picker = root.read(cx);
    let focus = if forward || picker.busy {
        &picker.back
    } else {
        &picker.confirm
    }
    .clone();
    crate::keynav::focus(&focus, window, cx);
    true
}

pub(crate) fn cancel(handle: WindowHandle<Picker>, cx: &mut App) {
    cx.defer(move |cx| {
        let _ = handle.update(cx, |this, window, _| this.dismiss(window));
    });
}

pub(crate) fn pick(handle: WindowHandle<Picker>, paths: Vec<PathBuf>, cx: &mut App) {
    cx.defer(move |cx| {
        let _ = handle.update(cx, |this, _, cx| {
            if this.dialog.kind == Kind::Files {
                this.choose(paths, cx);
            } else {
                this.invalid = true;
                cx.notify();
            }
        });
    });
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let purpose = match self.dialog.kind {
            Kind::Files => t!("settings.picker_files"),
            Kind::Folder => t!("settings.picker_folders"),
            Kind::Save => t!("settings.picker_save"),
        };
        let label = if self.dialog.kind == Kind::Files {
            t!("menu.open")
        } else {
            t!("settings.picker_folders")
        };
        let client = self.dialog.client.name();
        let status = if self.invalid {
            t!("settings.picker_invalid").into_owned()
        } else {
            format!("{client} · {purpose}")
        };
        div()
            .id("dialog-picker-window")
            .size_full()
            .flex()
            .flex_col()
            .ui_font()
            .text_color(theme::text())
            .text_size(theme::fs_14())
            .bg(theme::frame())
            .on_key_down(cx.listener(Self::keys))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.workspace.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .w_full()
                    .bg(theme::card())
                    .border_t_1()
                    .border_color(theme::line())
                    .px(theme::s_16())
                    .py(theme::s_12())
                    .gap(theme::s_12())
                    .child(
                        div()
                            .id("picker-status")
                            .flex_1()
                            .min_w_0()
                            .a11y_live(gpui::Role::Status, status.clone())
                            .when(self.invalid, |d| d.text_color(theme::danger()))
                            .child(status),
                    )
                    .child(
                        Button::new("picker-back", t!("settings.picker_return").into_owned())
                            .key_stop()
                            .track_focus(&self.back)
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, window, _| this.dismiss(window)),
                            ),
                    )
                    .child(
                        Button::new("picker-confirm", label.into_owned())
                            .variant(ButtonVariant::Primary)
                            .key_stop()
                            .track_focus(&self.confirm)
                            .disabled(self.busy)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.accept(cx))),
                    ),
            )
    }
}
