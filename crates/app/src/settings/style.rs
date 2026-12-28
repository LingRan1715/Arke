// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! An appearance file is intentionally a different type from a settings backup.
//! It cannot change commands, installed services, the update source or file locations.

use super::{Accent, DarkShade, Density, Material, Settings, ThemeMode, Tint};
use crate::theme;
use serde::{Deserialize, Serialize};

pub(crate) const STYLE_LIMIT: usize = 32;
pub(crate) const STYLE_BYTES: u64 = 32 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MenuSurface {
    #[default]
    Acrylic,
    Mica,
    Solid,
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct MenuStyle {
    pub(crate) radius: u8,
    pub(crate) opacity: u8,
    pub(crate) surface: MenuSurface,
    pub(crate) icon: u8,
    pub(crate) font: u8,
    pub(crate) density: Density,
}

impl Default for MenuStyle {
    fn default() -> Self {
        Self {
            radius: 9,
            opacity: 96,
            surface: MenuSurface::Acrylic,
            icon: 16,
            font: 13,
            density: Density::Standard,
        }
    }
}

/// The popups render in their own windows, including on the desktop. Propagate
/// only the small, validated display state, never a handle to the settings panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ButtonsAt {
    #[default]
    Pointer,
    Top,
    Bottom,
    Rows,
}

#[derive(Clone, Copy)]
struct MenuLook {
    style: MenuStyle,
    placement: ButtonsAt,
    delay: u16,
}

thread_local! {
    static MENU: std::cell::Cell<MenuLook> = std::cell::Cell::new(MenuLook{
        style:MenuStyle::default(),placement:ButtonsAt::Pointer,delay:180
    });
}

pub(crate) fn apply_menu(s: &Settings) {
    let mut style = s.studio.menu.bounded();
    if style.surface == MenuSurface::Window {
        style.surface = match s.material {
            Material::Mica | Material::MicaAlt => MenuSurface::Mica,
            Material::Acrylic => MenuSurface::Acrylic,
            Material::Solid => MenuSurface::Solid,
        };
    }
    MENU.set(MenuLook {
        style,
        placement: s.studio.buttons_at,
        delay: s.studio.delay_ms.clamp(100, 800),
    });
}

pub(crate) fn menu_style() -> MenuStyle {
    MENU.get().style
}
pub(crate) fn submenu_delay() -> std::time::Duration {
    std::time::Duration::from_millis(u64::from(MENU.get().delay))
}
pub(crate) fn buttons_on_top(opens_up: bool) -> bool {
    match MENU.get().placement {
        ButtonsAt::Pointer => !opens_up,
        ButtonsAt::Top => true,
        ButtonsAt::Bottom | ButtonsAt::Rows => false,
    }
}

impl MenuStyle {
    pub(crate) fn icon_px(self) -> gpui::Pixels {
        theme::scaled_px(f32::from(self.icon))
    }
    pub(crate) fn radius_px(self) -> gpui::Pixels {
        theme::scaled_px(f32::from(self.radius))
    }
    pub(crate) fn font_px(self) -> gpui::Pixels {
        theme::scaled_px(f32::from(self.font) * theme::text_size_pct() as f32 / 100.)
    }
    pub(crate) fn row_height(self) -> gpui::Pixels {
        let padding = match self.density {
            Density::Compact => 6.,
            Density::Standard => 12.,
            Density::Comfortable => 18.,
        };
        self.icon_px().max(self.font_px() * 1.45) + theme::scaled_px(padding)
    }
    pub(crate) fn background(self) -> gpui::Rgba {
        // Popup windows have a transparent compositor. Keep their material
        // independent of the owning file window and the opacity of the text.
        let mut fill = match self.surface {
            MenuSurface::Mica => theme::frame_solid(),
            MenuSurface::Window => theme::paper(),
            MenuSurface::Acrylic | MenuSurface::Solid => theme::overlay(),
        };
        fill.a = if self.surface == MenuSurface::Solid {
            1.
        } else {
            f32::from(self.opacity) / 100.
        };
        fill
    }
    pub(crate) fn bounded(mut self) -> Self {
        self.radius = self.radius.min(20);
        self.opacity = self.opacity.clamp(65, 100);
        self.icon = self.icon.clamp(12, 24);
        self.font = self.font.clamp(11, 20);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Style {
    pub(crate) theme: ThemeMode,
    pub(crate) shade: DarkShade,
    pub(crate) material: Material,
    pub(crate) tint: Tint,
    pub(crate) accent: Accent,
    pub(crate) dark_accent: Accent,
    pub(crate) separate: bool,
    pub(crate) areas: u16,
    pub(crate) font: String,
    pub(crate) mono: String,
    pub(crate) weight: u16,
    pub(crate) text_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) base_px: Option<u8>,
    #[serde(default)]
    pub(crate) compact_rows: bool,
    pub(crate) density: Density,
    pub(crate) menu: MenuStyle,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            shade: DarkShade::default(),
            material: Material::Mica,
            tint: Tint::None,
            accent: Accent::Limen,
            dark_accent: Accent::Limen,
            separate: false,
            areas: theme::DEFAULT_AREAS,
            font: String::new(),
            mono: String::new(),
            weight: 400,
            text_size: None,
            base_px: None,
            compact_rows: false,
            density: Density::default(),
            menu: MenuStyle::default(),
        }
    }
}

impl Style {
    pub(crate) fn current(s: &Settings) -> Self {
        Self {
            theme: s.theme,
            shade: s.dark_shade,
            material: s.material,
            tint: s.tint,
            accent: s.accent,
            dark_accent: s.studio.dark_accent,
            separate: s.studio.separate,
            areas: s.studio.areas,
            font: s.font.clone(),
            mono: s.studio.mono.clone(),
            weight: s.font_weight,
            text_size: s.text_size,
            base_px: s.studio.base_px,
            compact_rows: s.studio.compact_rows,
            density: s.density,
            menu: s.studio.menu,
        }
    }

    pub(crate) fn presets() -> [(&'static str, Self); 5] {
        let grid = theme::ACCENT_GRID;
        [
            ("studio.default_theme", Self::default()),
            (
                "studio.mono_theme",
                Self {
                    accent: Accent::Color(grid[5][7]),
                    dark_accent: Accent::Color(grid[0][7]),
                    separate: true,
                    material: Material::Solid,
                    menu: MenuStyle {
                        surface: MenuSurface::Solid,
                        radius: 6,
                        ..MenuStyle::default()
                    },
                    ..Self::default()
                },
            ),
            (
                "studio.frost_theme",
                Self {
                    theme: ThemeMode::Dark,
                    material: Material::Acrylic,
                    accent: Accent::Color(grid[1][6]),
                    menu: MenuStyle {
                        opacity: 86,
                        ..MenuStyle::default()
                    },
                    ..Self::default()
                },
            ),
            (
                "studio.air_theme",
                Self {
                    theme: ThemeMode::Light,
                    material: Material::MicaAlt,
                    tint: Tint::Accent,
                    accent: Accent::Color(grid[4][4]),
                    menu: MenuStyle {
                        surface: MenuSurface::Mica,
                        ..MenuStyle::default()
                    },
                    ..Self::default()
                },
            ),
            (
                "studio.native_theme",
                Self {
                    accent: Accent::Windows,
                    menu: MenuStyle {
                        radius: 8,
                        ..MenuStyle::default()
                    },
                    ..Self::default()
                },
            ),
        ]
    }

    pub(crate) fn apply(&self, s: &mut Settings) {
        s.theme = self.theme;
        s.dark_shade = self.shade;
        s.material = self.material;
        s.tint = self.tint;
        s.accent = self.accent;
        s.studio.dark_accent = self.dark_accent;
        s.studio.separate = self.separate;
        s.studio.areas = self.areas;
        s.font.clone_from(&self.font);
        s.studio.mono.clone_from(&self.mono);
        s.font_weight = self.weight.clamp(100, theme::TEXT_WEIGHT_MAX);
        s.text_size = self.text_size.map(|pct| pct.clamp(90, 200));
        s.studio.base_px = self.base_px.map(|n| n.clamp(11, 20));
        s.studio.compact_rows = self.compact_rows;
        s.density = self.density;
        s.studio.menu = self.menu.bounded();
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NamedStyle {
    pub(crate) name: String,
    pub(crate) style: Style,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    limen_theme: u8,
    entry: NamedStyle,
}

fn valid_font(text: &str) -> bool {
    text.chars().count() <= 128
        && !text.contains(['/', '\\', ':'])
        && !text.chars().any(char::is_control)
}

impl NamedStyle {
    pub(crate) fn valid(&self) -> bool {
        let v = &self.style;
        Self::name_ok(&self.name)
            && valid_font(&v.font)
            && valid_font(&v.mono)
            && (100..=theme::TEXT_WEIGHT_MAX).contains(&v.weight)
            && v.text_size.is_none_or(|n| (90..=200).contains(&n))
            && v.base_px
                .is_none_or(|n| (11..=20).contains(&n) && v.text_size.is_none())
            && v.menu == v.menu.bounded()
            && v.areas & !511 == 0
    }

    pub(crate) fn name_ok(name: &str) -> bool {
        !name.trim().is_empty()
            && name.trim() == name
            && name.chars().count() <= 40
            && !name.chars().any(char::is_control)
    }

    pub(crate) fn encode(&self) -> Option<Vec<u8>> {
        if !self.valid() {
            return None;
        }
        serde_json::to_vec_pretty(&ThemeFile {
            limen_theme: 1,
            entry: self.clone(),
        })
        .ok()
    }

    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() as u64 > STYLE_BYTES {
            return None;
        }
        let f: ThemeFile = serde_json::from_slice(bytes).ok()?;
        (f.limen_theme == 1 && f.entry.valid()).then_some(f.entry)
    }
}

impl Settings {
    pub(crate) fn accent_for(&self, dark: bool) -> Accent {
        if dark && self.studio.separate {
            self.studio.dark_accent
        } else {
            self.accent
        }
    }

    pub(crate) fn pick_accent(&mut self, dark: bool, accent: Accent) {
        if dark && self.studio.separate {
            self.studio.dark_accent = accent;
        } else {
            self.accent = accent;
        }
        if let Accent::Color(color) = accent {
            let recent = &mut self.studio.recent;
            recent.retain(|&c| c != color);
            recent.insert(0, color);
            recent.truncate(8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_round_trip_with_only_visual_fields() {
        assert_eq!(Style::default(), Style::current(&Settings::default()));
        for (key, style) in Style::presets() {
            let item = NamedStyle {
                name: key.to_owned(),
                style,
            };
            let blob = item.encode().unwrap();
            assert_eq!(NamedStyle::decode(&blob), Some(item.clone()));
            let mut s = Settings {
                external_copy: "keep".into(),
                show_hidden: true,
                win_e_opens_arke: true,
                ..Settings::default()
            };
            let before = s.clone();
            item.style.apply(&mut s);
            assert_eq!(Style::current(&s), item.style);
            Style::current(&before).apply(&mut s);
            assert_eq!(s, before);
        }
    }

    #[test]
    fn fixed_body_size_is_a_distinct_theme_choice() {
        let mut item = NamedStyle {
            name: "Modern".into(),
            style: Style::default(),
        };
        item.style.base_px = Some(11);
        item.style.compact_rows = true;
        let mut prefs = Settings::default();
        item.style.apply(&mut prefs);
        assert_eq!(Style::current(&prefs), item.style);
        assert_eq!(
            NamedStyle::decode(&item.encode().unwrap()),
            Some(item.clone())
        );
        item.style.text_size = Some(100);
        assert!(!item.valid());
        item.style.text_size = None;
        item.style.base_px = Some(21);
        assert!(!item.valid());
    }
    #[test]
    fn reject_bad_or_non_visual_theme_fields() {
        let item = NamedStyle {
            name: "New".to_owned(),
            style: Style::default(),
        };
        let original: serde_json::Value = serde_json::from_slice(&item.encode().unwrap()).unwrap();
        for (field, bad) in [
            ("style", "external_copy"),
            ("style", "background_image"),
            ("style", "menu_layout"),
            ("", "update_auto"),
        ] {
            let mut v = original.clone();
            if field.is_empty() {
                v[bad] = true.into();
            } else {
                v["entry"][field][bad] = "not a theme".into();
            }
            assert!(NamedStyle::decode(&serde_json::to_vec(&v).unwrap()).is_none());
        }
        let mut v = original;
        v["entry"]["style"]["font"] = "C:/temp/invalid.ttf".into();
        assert!(NamedStyle::decode(&serde_json::to_vec(&v).unwrap()).is_none());
        assert!(NamedStyle::decode(&vec![b' '; STYLE_BYTES as usize + 1]).is_none());
    }

    #[test]
    fn independent_colors_reuse_the_light_value_until_enabled() {
        let mut s = Settings::default();
        s.pick_accent(false, Accent::Windows);
        assert_eq!(s.accent_for(true), Accent::Windows);
        s.studio.separate = true;
        for c in 0..10 {
            s.pick_accent(true, Accent::Color(c));
        }
        s.pick_accent(true, Accent::Color(3));
        assert_eq!(s.studio.recent, [3, 9, 8, 7, 6, 5, 4, 2]);
        assert_eq!(s.accent_for(true), Accent::Color(3));
        assert_eq!(s.accent_for(false), Accent::Windows);
        s.studio.separate = false;
        assert_eq!(s.accent_for(true), Accent::Windows);
        assert_eq!(s.studio.dark_accent, Accent::Color(3));
    }
}
