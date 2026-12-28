// Copyright (C) 2026 LingRan1715
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Preferences used by the settings window. Stable row keys are independent of the locale,
//! category and visual order. Unknown keys are harmless and survive a downgrade.

use super::Accent;
use super::style::{MenuStyle, NamedStyle, STYLE_LIMIT};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent on/off preferences in settings.json"
)]
pub(crate) struct Studio {
    pub(crate) pinned: Vec<String>,
    pub(crate) side_hubs: bool,
    pub(crate) side_panel: SidePanel,
    pub(crate) compact_rows: bool,
    pub(crate) base_px: Option<u8>,
    pub(crate) window_transitions: bool,
    pub(crate) motion: Motion,
    pub(crate) smooth: bool,
    pub(crate) relative_dates: bool,
    pub(crate) iec: bool,
    pub(crate) release: CacheRelease,
    pub(crate) separate: bool,
    pub(crate) dark_accent: Accent,
    pub(crate) areas: u16,
    pub(crate) mono: String,
    pub(crate) recent: Vec<u32>,
    pub(crate) swatches: Vec<u32>,
    pub(crate) styles: Vec<NamedStyle>,
    pub(crate) menu: MenuStyle,
    pub(crate) components: Components,
    pub(crate) history: History,
    pub(crate) badges: NameBadges,
    pub(crate) delay_ms: u16,
    pub(crate) buttons_at: super::style::ButtonsAt,
    #[serde(flatten)]
    extra: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent optional badges"
)]
pub(crate) struct NameBadges {
    pub(crate) cloud: bool,
    pub(crate) arrows: bool,
    pub(crate) read_only: bool,
    pub(crate) tags: bool,
}

impl Default for NameBadges {
    fn default() -> Self {
        Self {
            cloud: true,
            arrows: true,
            read_only: true,
            tags: true,
        }
    }
}

impl NameBadges {
    pub(crate) fn summary(self) -> String {
        let enabled = [self.cloud, self.arrows, self.read_only, self.tags]
            .into_iter()
            .filter(|item| *item)
            .count();
        format!("{enabled} / 4")
    }
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            components: Components::default(),
            history: History::default(),
            badges: NameBadges::default(),
            pinned: ["accent", "menu-order", "limen-access", "update"]
                .map(str::to_owned)
                .into(),
            side_hubs: false,
            side_panel: SidePanel::Auto,
            compact_rows: false,
            base_px: None,
            window_transitions: true,
            motion: Motion::System,
            smooth: true,
            relative_dates: false,
            iec: false,
            release: CacheRelease::Immediate,
            separate: false,
            dark_accent: Accent::Limen,
            areas: crate::theme::DEFAULT_AREAS,
            mono: String::new(),
            recent: Vec::new(),
            swatches: Vec::new(),
            styles: Vec::new(),
            menu: MenuStyle::default(),
            delay_ms: 180,
            buttons_at: super::style::ButtonsAt::default(),
            extra: std::collections::BTreeMap::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SidePanel {
    #[default]
    Auto,
    Expanded,
    Collapsed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Motion {
    #[default]
    System,
    Reduced,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CacheRelease {
    #[default]
    Immediate,
    One,
    Ten,
    Thirty,
    Never,
}

impl CacheRelease {
    pub(crate) const fn minutes(self) -> Option<u64> {
        match self {
            Self::Immediate => Some(0),
            Self::One => Some(1),
            Self::Ten => Some(10),
            Self::Thirty => Some(30),
            Self::Never => None,
        }
    }
}

impl Studio {
    pub(crate) fn add_style(&mut self, item: NamedStyle) -> bool {
        if self.styles.len() >= STYLE_LIMIT
            || !item.valid()
            || self.styles.iter().any(|saved| saved.name == item.name)
        {
            return false;
        }
        self.styles.push(item);
        true
    }

    pub(crate) fn favorite_color(&mut self, color: u32) {
        if self.swatches.contains(&color) {
            self.swatches.retain(|&saved| saved != color);
        } else if self.swatches.len() < 24 {
            self.swatches.push(color);
        }
    }
    pub(crate) fn is_default(&self) -> bool {
        self == &Self::default()
    }

    pub(crate) fn pinned(&self, key: &str) -> bool {
        self.pinned.iter().any(|id| id == key)
    }

    pub(crate) fn toggle_pin(&mut self, key: &str) {
        if self.pinned(key) {
            self.pinned.retain(|id| id != key);
        } else {
            self.pinned.push(key.to_owned());
        }
    }
}

/// Presentation and interaction settings. All defaults preserve the existing
/// file manager's behavior when loading profiles created before this section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PanelMode {
    #[default]
    Activity,
    Always,
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TrayOpen {
    #[default]
    Restore,
    Home,
    NewTab,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TrayAction {
    #[default]
    Window,
    Transfers,
    Places,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent on/off preferences in settings.json"
)]
pub(crate) struct Components {
    pub(crate) panel: PanelMode,
    pub(crate) compact: bool,
    pub(crate) speed: bool,
    pub(crate) network_bits: bool,
    pub(crate) eta: bool,
    pub(crate) notify: bool,
    pub(crate) taskbar: bool,
    pub(crate) disk: Limit,
    pub(crate) stalled: Limit,
    pub(crate) failed: Limit,
    pub(crate) preview: bool,
    pub(crate) media: bool,
    pub(crate) text: bool,
    pub(crate) archives: bool,
    pub(crate) allow_external: bool,
    pub(crate) send_selection: bool,
    pub(crate) from_tray: TrayOpen,
    pub(crate) tray_action: TrayAction,
    pub(crate) summary: bool,
    pub(crate) interval: u8,
}

/// The two values are one preference so a reset cannot leave a reversed pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Limit {
    pub(crate) enabled: bool,
    pub(crate) warn: u16,
    pub(crate) severe: u16,
    pub(crate) delay: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Metric {
    Space,
    Stalled,
    Failures,
}

impl Metric {
    pub(crate) fn limit_mut(self, prefs: &mut Components) -> &mut Limit {
        match self {
            Self::Space => &mut prefs.disk,
            Self::Stalled => &mut prefs.stalled,
            Self::Failures => &mut prefs.failed,
        }
    }

    pub(crate) const fn max(self) -> u16 {
        match self {
            Self::Space => 99,
            Self::Stalled => 600,
            Self::Failures => 20,
        }
    }

    /// Also handles values from an older or hand-edited settings file.
    pub(crate) fn limit(self, mut prefs: Components) -> Limit {
        let mut limit = *self.limit_mut(&mut prefs);
        if self == Self::Space {
            limit.warn = limit.warn.clamp(2, self.max());
            limit.severe = limit.severe.clamp(1, limit.warn - 1);
        } else {
            limit.warn = limit.warn.clamp(1, self.max() - 1);
            limit.severe = limit.severe.clamp(limit.warn + 1, self.max());
        }
        limit.delay = limit.delay.min(60);
        limit
    }
}

impl Default for Components {
    fn default() -> Self {
        Self {
            panel: PanelMode::Activity,
            compact: false,
            speed: true,
            network_bits: false,
            eta: true,
            notify: true,
            taskbar: true,
            disk: Limit {
                enabled: true,
                warn: 15,
                severe: 5,
                delay: 0,
            },
            stalled: Limit {
                enabled: true,
                warn: 30,
                severe: 90,
                delay: 10,
            },
            failed: Limit {
                enabled: false,
                warn: 1,
                severe: 3,
                delay: 0,
            },
            preview: true,
            media: true,
            text: true,
            archives: true,
            allow_external: true,
            send_selection: true,
            from_tray: TrayOpen::Restore,
            tray_action: TrayAction::Window,
            summary: true,
            interval: 5,
        }
    }
}

impl Components {
    pub(crate) fn current(cx: &gpui::App) -> Self {
        super::SettingsStore::try_global(cx)
            .map_or_else(Self::default, |s| s.read(cx).settings.studio.components)
    }
    pub(crate) fn allows(self, path: &std::path::Path, item: &arke_core::Entry) -> bool {
        use arke_core::filetype::{FileKind, known_kind};
        if !self.preview || item.is_dir_like() {
            return self.preview;
        }
        if arke_core::archive::archive_kind(&item.name).is_some() || item.extension() == "gz" {
            return self.archives;
        }
        if arke_core::office::office_kind(&item.name).is_some() {
            return self.text;
        }
        match known_kind(path, item) {
            FileKind::Video | FileKind::Audio | FileKind::Image => self.media,
            FileKind::Text | FileKind::Code | FileKind::Pdf => self.text,
            _ => self.text || self.media,
        }
    }
}

/// Local choices: backups cannot start collecting queries or shorten retention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct History {
    pub(crate) recording: bool,
    pub(crate) files: bool,
    pub(crate) terms: bool,
    pub(crate) days: u16,
    pub(crate) limit: u16,
}

impl Default for History {
    fn default() -> Self {
        Self {
            recording: true,
            files: true,
            terms: false,
            days: 0,
            limit: 500,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sizes {
    Windows,
    Iec,
    Decimal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dates {
    Short,
    Full,
    Relative,
}

impl super::Settings {
    /// Older clients still understand the original two choices.
    pub(crate) fn size_notation(&self) -> Sizes {
        if self.decimal_sizes {
            Sizes::Decimal
        } else if self.studio.iec {
            Sizes::Iec
        } else {
            Sizes::Windows
        }
    }
    pub(crate) fn set_size_notation(&mut self, size: Sizes) {
        self.decimal_sizes = size == Sizes::Decimal;
        self.studio.iec = size == Sizes::Iec;
    }
    pub(crate) fn date_notation(&self) -> Dates {
        if self.full_dates {
            Dates::Full
        } else if self.studio.relative_dates {
            Dates::Relative
        } else {
            Dates::Short
        }
    }
    pub(crate) fn set_date_notation(&mut self, dates: Dates) {
        self.full_dates = dates == Dates::Full;
        self.studio.relative_dates = dates == Dates::Relative;
    }

    pub(crate) fn record_folders(&self) -> bool {
        self.studio.history.recording && self.remember_folders
    }

    pub(crate) fn rank_history(&self) -> bool {
        self.studio.history.recording && self.search_history
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn importing_preferences_cannot_start_recording_or_tighten_retention() {
        let mut from = Settings::default();
        from.studio.history.terms = true;
        from.studio.history.days = 7;
        from.studio.history.limit = 100;
        assert_eq!(from.for_export().studio.history, History::default());
        let mut local = Settings::default();
        local.studio.history.recording = false;
        assert_eq!(local.imported(from).studio.history, local.studio.history);
    }

    #[test]
    fn old_units_are_preserved_and_the_new_choices_round_trip_independently() {
        let mut settings = Settings::default();
        let old = serde_json::to_vec(&settings).unwrap();
        settings.set_date_notation(Dates::Relative);
        settings.set_size_notation(Sizes::Iec);
        let current = serde_json::to_vec(&settings).unwrap();
        let read: Settings = serde_json::from_slice(&current).unwrap();
        assert_eq!(read.date_notation(), Dates::Relative);
        assert_eq!(read.size_notation(), Sizes::Iec);
        let old: Settings = serde_json::from_slice(&old).unwrap();
        assert_eq!(old.date_notation(), Dates::Short);
        assert_eq!(old.size_notation(), Sizes::Windows);
        settings.set_size_notation(Sizes::Decimal);
        settings.set_date_notation(Dates::Full);
        assert!(settings.decimal_sizes && settings.full_dates);
        assert!(!settings.studio.iec && !settings.studio.relative_dates);
    }

    #[test]
    fn missing_and_explicitly_empty_pins_are_distinct() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.studio.pinned("accent"));
        for name in settings.studio.pinned.clone() {
            settings.studio.toggle_pin(&name);
        }
        let saved = serde_json::to_vec(&settings).unwrap();
        let mut read: Settings = serde_json::from_slice(&saved).unwrap();
        assert!(read.studio.pinned.is_empty());
        read.studio.toggle_pin("menu-order");
        assert_eq!(read.studio.pinned, ["menu-order"]);
    }

    #[test]
    fn saves_unknown_studio_options_without_applying_them() {
        let saved = r#"{"future":42,"pinned":["unknown","accent","accent"]}"#;
        let mut prefs: Studio = serde_json::from_str(saved).unwrap();
        prefs.toggle_pin("accent");
        assert_eq!(prefs.pinned, ["unknown"]);
        assert_eq!(serde_json::to_value(prefs).unwrap()["future"], 42);
    }
}
