// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The window's look: light or dark, accent, tint, material and the other appearance settings,
//! applied from settings and the system.

use gpui::{App, Context, Rgba, Window, WindowAppearance, WindowBackgroundAppearance};

use super::Workspace;
use crate::explorer::Explorer;
use crate::settings::{Material, SettingsStore};
use crate::theme;

/// Actual accent color for the setting; `None` is the default Limen blue.
pub(crate) fn chosen_accent(accent: crate::settings::Accent) -> Option<u32> {
    match accent {
        crate::settings::Accent::Limen => None,
        // Fall back to the default if the system color cannot be read.
        crate::settings::Accent::Windows => crate::platform::sys::system_accent(),
        crate::settings::Accent::Color(color) => Some(color),
    }
}

/// The theme's dark style for the setting.
pub(super) const fn dark_style(shade: crate::settings::DarkShade) -> theme::DarkStyle {
    use crate::settings::DarkShade;
    match shade {
        DarkShade::Black => theme::DarkStyle::Black,
        DarkShade::Gray => theme::DarkStyle::Gray,
        DarkShade::Pure => theme::DarkStyle::Pure,
    }
}

/// Applies light/dark mode and accent. Mode priority: ARKE_THEME, then settings, then system.
/// With Mica the window frame follows too, so Mica picks up the same color.
pub(crate) fn apply_theme(window: &mut Window, cx: &mut App) {
    apply_window_theme(window, cx, None);
}

pub(super) fn apply_window_theme(
    window: &mut Window,
    cx: &mut App,
    preview: Option<Material>,
) -> WindowMaterial {
    use crate::settings::studio::Motion;
    let forced = std::env::var("ARKE_THEME")
        .ok()
        .and_then(|v| match v.as_str() {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        });
    let look = SettingsStore::global(cx).read(cx).settings.clone();
    let chosen = match look.theme {
        crate::settings::ThemeMode::Light => Some(false),
        crate::settings::ThemeMode::Dark => Some(true),
        crate::settings::ThemeMode::System => None,
    };
    // Run as another account than the desktop's, "System" is the desktop's (#1118).
    let dark = forced
        .or(chosen)
        .or_else(|| crate::platform::sys::desktop_user_light_theme().map(|light| !light))
        .unwrap_or_else(|| is_dark(window.appearance()));
    // First: whether there is a material depends on both, and the accent and tint are worked out
    // against the dark palette.
    if dark != theme::is_dark() {
        theme::set_dark(dark);
        window.refresh();
    }
    theme::set_dark_style(dark_style(look.dark_shade));
    theme::set_sidebar_collapsed(look.sidebar_collapsed);
    let accent = chosen_accent(look.accent_for(dark));
    theme::set_accent(accent);
    theme::set_accent_areas(look.studio.areas);
    theme::set_mono_font(&look.studio.mono);
    theme::set_tint(match look.tint {
        crate::settings::Tint::None
        | crate::settings::Tint::Paper
        | crate::settings::Tint::White => None,
        crate::settings::Tint::Accent => Some(accent.unwrap_or(theme::DEFAULT_ACCENT)),
        crate::settings::Tint::Color(color) => Some(color),
    });
    // The sidebar and top bar in the file list's color (#576).
    theme::set_frame_paper(look.tint == crate::settings::Tint::Paper);
    // The file list in pure white in the light theme.
    theme::set_white_paper(look.tint == crate::settings::Tint::White);
    crate::prefs::apply(&look, cx);
    crate::system_look::set(look.file_icons == crate::settings::FileIcons::System, cx);
    crate::motion::set_user_motion(
        look.studio.motion != Motion::Off,
        look.studio.motion == Motion::Reduced,
    );
    #[cfg(windows)]
    if let Some(owner) = Explorer::owner_from(window) {
        crate::platform::sys::set_window_transitions(owner, look.studio.window_transitions);
    }
    cx.set_reduce_motion(!crate::motion::enabled());
    theme::set_font(&look.font);
    theme::set_text_weight(look.font_weight);
    if let Some(px) = look.studio.base_px {
        theme::set_body_px(px);
    } else {
        theme::set_text_size(look.text_size);
    }
    theme::set_compact_settings(look.studio.compact_rows);
    theme::set_scale(look.ui_scale);
    theme::set_sidebar_base(look.sidebar_width);
    theme::set_density(look.density);
    theme::set_backdrop(look.background_image.clone().map(|path| {
        (
            path,
            f32::from(look.background_opacity.clamp(5, 100)) / 100.,
        )
    }));
    // Other windows and the shared controls must continue to see the saved preference.
    theme::set_mica(look.material != Material::Solid);
    theme::set_acrylic(look.material == Material::Acrylic);
    let frame = WindowMaterial {
        saved: look.material,
        shown: effective(preview.unwrap_or(look.material)),
        fallback: crate::platform::sys::material_fallback(),
    };
    frame.apply(window);
    frame
}

fn effective(material: Material) -> Material {
    if theme::mica_available() && !theme::pure_black() {
        material
    } else {
        Material::Solid
    }
}

/// The native backdrop and the layer over it must switch together, even from solid.
pub(crate) struct WindowMaterial {
    saved: Material,
    pub(crate) shown: Material,
    fallback: bool,
}

impl WindowMaterial {
    fn apply(&self, window: &Window) {
        use WindowBackgroundAppearance as Background;
        window.set_background_appearance(match self.shown {
            Material::Solid => Background::Opaque,
            _ if self.fallback => Background::Opaque,
            Material::Mica => Background::MicaBackdrop,
            Material::MicaAlt => Background::MicaAltBackdrop,
            Material::Acrylic => Background::AcrylicBackdrop,
        });
        if !self.fallback
            && self.shown != Material::Solid
            && let Some(hwnd) = Explorer::owner_from(window)
        {
            crate::platform::sys::set_dark_frame(hwnd, theme::is_dark());
        }
    }

    pub(super) fn color(&self) -> Rgba {
        // A software desktop has no wallpaper blur. Use the same opaque tones
        // in setup and after confirmation.
        match self.shown {
            Material::Solid => theme::frame_solid(),
            material if !self.fallback => theme::material_frame(material == Material::Acrylic),
            Material::Mica => theme::blend(theme::frame_solid(), theme::signal(), 0.045),
            Material::MicaAlt => theme::blend(theme::frame_solid(), theme::signal(), 0.10),
            Material::Acrylic => theme::blend(theme::frame_solid(), theme::signal(), 0.16),
        }
    }

    pub(super) fn preview(&mut self, draft: Option<Material>, window: &Window) {
        let next = effective(draft.unwrap_or(self.saved));
        if self.shown != next {
            self.shown = next;
            self.apply(window);
        }
    }
}

pub(super) const fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

impl Workspace {
    /// Applies the configured mode and accent, and repaints everything if it differs from what this
    /// window last drew. The look is app-wide, so another window may have applied it first.
    pub(super) fn sync_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let preview = self.welcome_material(cx);
        self.frame_material = apply_window_theme(window, cx, preview);
        let look = theme::look();
        if look != self.look_seen {
            self.look_seen = look;
            crate::window_place::follow_scale(window, cx);
            window.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_frames_are_opaque_and_distinct_in_both_palettes() {
        let was_dark = theme::is_dark();
        for dark in [false, true] {
            theme::set_dark(dark);
            let colors = [
                Material::Solid,
                Material::Mica,
                Material::MicaAlt,
                Material::Acrylic,
            ]
            .map(|shown| {
                WindowMaterial {
                    saved: Material::Solid,
                    shown,
                    fallback: true,
                }
                .color()
            });
            for (i, color) in colors.iter().enumerate() {
                assert!(color.a >= 1.);
                for other in &colors[..i] {
                    // A few RGB levels are too subtle for a software-rendered preview.
                    let delta = (color.r - other.r)
                        .abs()
                        .max((color.g - other.g).abs())
                        .max((color.b - other.b).abs());
                    assert!(delta >= 8. / 255., "{colors:?}");
                }
            }
        }
        theme::set_dark(was_dark);
    }
}
