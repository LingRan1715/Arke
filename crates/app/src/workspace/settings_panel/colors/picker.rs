// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! One explicit click or drag. GPUI captures a left press until release on Windows,
//! so a drag can end outside Limen without a global input hook or a screenshot.
use super::{Button, ButtonVariant, SettingsPanel, apply, readable, theme};
use crate::a11y::A11yExt as _;
use gpui::{
    Context, Div, KeyDownEvent, MouseButton, MouseDownEvent, MouseUpEvent, Window, div, prelude::*,
};

#[derive(Default, PartialEq, Eq)]
pub(super) enum Picker {
    #[default]
    Idle,
    Ready,
    Held,
    Failed,
}

impl SettingsPanel {
    pub(super) fn screen_picker(&self, cx: &mut Context<Self>) -> Div {
        let failed = self.sample.picker == Picker::Failed;
        let help = if failed {
            t!("studio.eyedropper_failed")
        } else {
            t!("studio.eyedropper_hint")
        };
        let button = Button::new("pick-screen-color", t!("studio.eyedropper").into_owned())
            .variant(ButtonVariant::Quiet)
            .key_stop()
            .selector("pick-screen-color")
            .on_click(cx.listener(|this, _, window, cx| {
                this.close_dropdown(cx);
                this.sample.picker = Picker::Ready;
                window.focus(&this.focus, cx);
                cx.notify();
            }));
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(theme::s_8())
            .child(button)
            .child(
                div()
                    .min_w_0()
                    .text_size(theme::fs_12())
                    .text_color(if failed {
                        theme::danger()
                    } else {
                        theme::text_muted()
                    })
                    .child(readable(help.into_owned())),
            )
    }

    pub(in crate::workspace::settings_panel) fn cancel_sample(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        if matches!(self.sample.picker, Picker::Ready | Picker::Held) {
            self.sample.picker = Picker::Idle;
            cx.notify();
            return true;
        }
        false
    }

    fn end_sample(&mut self, _: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if self.sample.picker != Picker::Held {
            return;
        }
        self.cancel_sample(cx);
        if !window.is_window_active() {
            return;
        }
        // A test window must never sample the interactive desktop.
        let picked = if cfg!(test) {
            None
        } else {
            crate::platform::sys::pointer_color()
        };
        if let Some(color) = picked {
            apply(color, cx);
        } else {
            self.sample.picker = Picker::Failed;
        }
    }

    pub(in crate::workspace::settings_panel) fn pick_layer(
        &self,
        page: gpui::Stateful<gpui::Div>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if !matches!(self.sample.picker, Picker::Ready | Picker::Held) {
            return page;
        }
        let cover = div()
            .id("picker-overlay")
            .debug_selector(|| "picker-overlay".to_owned())
            .a11y_live(
                gpui::Role::Status,
                t!("studio.eyedropper_hint").into_owned(),
            )
            .absolute()
            .inset_0()
            .occlude()
            .cursor(gpui::CursorStyle::Crosshair)
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.cancel_sample(cx);
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.sample.picker = Picker::Held;
                    cx.stop_propagation();
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(Self::end_sample))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::end_sample));
        page.relative()
            .capture_key_down(cx.listener(|this, _: &KeyDownEvent, _, cx| {
                this.cancel_sample(cx);
                cx.stop_propagation();
            }))
            .child(cover)
    }
}
