use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum IdleDisplayMode {
    #[default]
    Auto,
    Mascot,
    Clock,
    Lyrics,
    NextEvent,
    Pomodoro,
    Battery,
    Minimal,
}

impl IdleDisplayMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (Lyrics -> Clock)",
            Self::Mascot => "Mascot (Eye Tracking)",
            Self::Clock => "Clock",
            Self::Lyrics => "Lyrics / Now Playing",
            Self::NextEvent => "Next Calendar Event",
            Self::Pomodoro => "Pomodoro Timer",
            Self::Battery => "Battery",
            Self::Minimal => "Minimal Dot",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum KaraokeLyricMode {
    #[default]
    Original,
    Romaji,
    Translate,
}

impl KaraokeLyricMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Romaji => "Romaji (when available)",
            Self::Translate => "Translate (when available)",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl TextAlign {
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Center => "Center",
            Self::Right => "Right",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum BackgroundMaterial {
    #[default]
    Solid,
    Acrylic,
    FrostedGlass,
    LiquidGlass,
    Glassmorphism,
}

impl BackgroundMaterial {
    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Acrylic => "Acrylic",
            Self::FrostedGlass => "Frosted Glass",
            Self::LiquidGlass => "Liquid Glass",
            Self::Glassmorphism => "Glassmorphism",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TaskbarFormat {
    #[default]
    CompactText,
    IconValue,
    MiniBar,
}

impl TaskbarFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::CompactText => "Compact Text",
            Self::IconValue => "Icon + Value",
            Self::MiniBar => "Mini Bar",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TaskbarPosition {
    #[default]
    LeftOfTray,
    RightOfTray,
    TopOfTaskbar,
}

impl TaskbarPosition {
    pub fn label(self) -> &'static str {
        match self {
            Self::LeftOfTray => "Left of Tray",
            Self::RightOfTray => "Right of Tray",
            Self::TopOfTaskbar => "Top of Taskbar",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SliderShape {
    #[default]
    Pixel,
    Google,
    Heart,
    Comet,
    Hearts,
    Wave,
    Star,
    Diamond,
    Bolt,
    Circle,
    Ring,
    Spark,
    Bubble,
    Flame,
    Leaf,
    Crown,
}

impl SliderShape {
    pub const ALL: [Self; 16] = [
        Self::Pixel,
        Self::Google,
        Self::Heart,
        Self::Comet,
        Self::Hearts,
        Self::Wave,
        Self::Star,
        Self::Diamond,
        Self::Bolt,
        Self::Circle,
        Self::Ring,
        Self::Spark,
        Self::Bubble,
        Self::Flame,
        Self::Leaf,
        Self::Crown,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pixel => "Pixel",
            Self::Google => "Google",
            Self::Heart => "Heart",
            Self::Comet => "Comet",
            Self::Hearts => "Hearts",
            Self::Wave => "Wave",
            Self::Star => "Star",
            Self::Diamond => "Diamond",
            Self::Bolt => "Bolt",
            Self::Circle => "Circle",
            Self::Ring => "Ring",
            Self::Spark => "Spark",
            Self::Bubble => "Bubble",
            Self::Flame => "Flame",
            Self::Leaf => "Leaf",
            Self::Crown => "Crown",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub scale: f32,
    pub idle_width: f32,
    pub expanded_width: f32,
    pub auto_width: bool,
    pub top_offset_px: f32,
    pub notch_dock_mode: bool,
    pub collapse_timeout_secs: u64,
    pub hover_delay_ms: u64,
    pub tab_switch_delay_ms: u64,
    pub auto_hide_when_idle: bool,
    pub auto_hide_delay_secs: u64,
    pub hide_in_fullscreen: bool,
    pub hide_in_windowed_fullscreen: bool,
    pub idle_display: IdleDisplayMode,
    pub show_idle_mascot: bool,
    pub swap_pill_mascot_cover: bool,
    pub clock_timezone: String,
    pub clock_24h: bool,
    pub clock_show_seconds: bool,
    pub bg_color: [u8; 4],
    pub background_material: BackgroundMaterial,
    pub accent_color: [u8; 3],
    pub text_color: [u8; 3],
    pub border_alpha: u8,
    pub corner_radius: u8,
    pub font_name: String,
    pub text_align: TextAlign,
    pub show_notifications: bool,
    pub notification_sound: bool,
    pub auto_update: bool,
    pub show_lyrics: bool,
    #[serde(alias = "compact_lyrics_album_background")]
    pub expanded_lyrics_album_background: bool,
    pub pill_album_cover_color: bool,
    pub dynamic_album_color: bool,
    pub show_pill_translation: bool,
    pub slider_shape: SliderShape,
    pub karaoke_lyrics: bool,
    pub karaoke_lyric_mode: KaraokeLyricMode,
    pub romaji_lyrics: bool,
    pub translate_lyrics: bool,
    pub lyric_translate_lang: String,
    pub lyric_offset_ms: i64,
    pub show_todo: bool,
    pub show_calendar: bool,
    pub show_pomodoro: bool,
    pub show_battery: bool,
    pub start_with_os: bool,
    pub pomodoro_focus_mins: u64,
    pub pomodoro_short_break_mins: u64,
    pub pomodoro_long_break_mins: u64,
    pub google_calendar_ics_url: String,
    pub taskbar_monitor_enabled: bool,
    pub taskbar_show_cpu: bool,
    pub taskbar_show_ram: bool,
    pub taskbar_show_disk: bool,
    pub taskbar_show_network: bool,
    pub taskbar_show_battery: bool,
    pub taskbar_format: TaskbarFormat,
    pub taskbar_position: TaskbarPosition,
    pub taskbar_interval_ms: u64,
    pub battery_low_alerts: bool,
    pub battery_warn_pct: u8,
    pub battery_critical_pct: u8,
    pub discord_client_id: String,
    pub discord_client_secret: String,
    pub discord_access_token: String,
    pub show_discord_tab: bool,
    pub google_oauth_client_id: String,
    pub google_oauth_client_secret: String,
    pub google_oauth_refresh_token: String,
    pub google_oauth_email: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scale: 1.0,
            idle_width: 140.0,
            expanded_width: 390.0,
            auto_width: false,
            top_offset_px: 10.0,
            notch_dock_mode: true,
            collapse_timeout_secs: 5,
            hover_delay_ms: 200,
            tab_switch_delay_ms: 120,
            auto_hide_when_idle: false,
            auto_hide_delay_secs: 5,
            hide_in_fullscreen: true,
            hide_in_windowed_fullscreen: true,
            idle_display: IdleDisplayMode::Auto,
            show_idle_mascot: true,
            swap_pill_mascot_cover: false,
            clock_timezone: "Local".to_owned(),
            clock_24h: true,
            clock_show_seconds: false,
            bg_color: [16, 16, 20, 240],
            background_material: BackgroundMaterial::Solid,
            accent_color: [110, 195, 255],
            text_color: [245, 245, 248],
            border_alpha: 36,
            corner_radius: 22,
            font_name: String::new(),
            text_align: TextAlign::Left,
            discord_client_id: String::new(),
            discord_client_secret: String::new(),
            discord_access_token: String::new(),
            show_discord_tab: true,
            google_oauth_client_id: String::new(),
            google_oauth_client_secret: String::new(),
            google_oauth_refresh_token: String::new(),
            google_oauth_email: String::new(),
            show_notifications: true,
            notification_sound: true,
            auto_update: true,
            show_lyrics: true,
            expanded_lyrics_album_background: false,
            pill_album_cover_color: false,
            dynamic_album_color: true,
            show_pill_translation: true,
            slider_shape: SliderShape::Pixel,
            karaoke_lyrics: true,
            karaoke_lyric_mode: KaraokeLyricMode::Original,
            romaji_lyrics: true,
            translate_lyrics: true,
            lyric_translate_lang: "id".to_owned(),
            lyric_offset_ms: 0,
            show_todo: true,
            show_calendar: true,
            show_pomodoro: true,
            show_battery: true,
            start_with_os: false,
            pomodoro_focus_mins: 25,
            pomodoro_short_break_mins: 5,
            pomodoro_long_break_mins: 15,
            google_calendar_ics_url: String::new(),
            taskbar_monitor_enabled: true,
            taskbar_show_cpu: true,
            taskbar_show_ram: true,
            taskbar_show_disk: false,
            taskbar_show_network: true,
            taskbar_show_battery: true,
            taskbar_format: TaskbarFormat::CompactText,
            taskbar_position: TaskbarPosition::LeftOfTray,
            taskbar_interval_ms: 1000,
            battery_low_alerts: true,
            battery_warn_pct: 20,
            battery_critical_pct: 10,
        }
    }
}

pub const TRANSLATE_LANGUAGES: &[(&str, &str)] = &[
    ("id", "Indonesian"),
    ("en", "English"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("zh-CN", "Chinese"),
    ("ar", "Arabic"),
    ("es", "Spanish"),
];

pub const COMMON_TIMEZONES: &[(&str, &str)] = &[
    ("Local", "System Local"),
    ("UTC", "UTC"),
    ("Asia/Jakarta", "WIB — Asia/Jakarta"),
    ("Asia/Makassar", "WITA — Asia/Makassar"),
    ("Asia/Jayapura", "WIT — Asia/Jayapura"),
    ("Asia/Singapore", "SGT — Asia/Singapore"),
    ("Asia/Tokyo", "JST — Asia/Tokyo"),
    ("Asia/Seoul", "KST — Asia/Seoul"),
    ("Europe/London", "GMT/BST — Europe/London"),
    ("Europe/Berlin", "CET — Europe/Berlin"),
    ("America/New_York", "EST/EDT — New York"),
    ("America/Los_Angeles", "PST/PDT — Los Angeles"),
    ("Australia/Sydney", "AEST — Sydney"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub bg_color: [u8; 4],
    pub accent_color: [u8; 3],
    pub text_color: [u8; 3],
    pub border_alpha: u8,
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    ThemePreset {
        id: "obsidian",
        name: "Obsidian",
        bg_color: [16, 16, 20, 240],
        accent_color: [110, 195, 255],
        text_color: [245, 245, 248],
        border_alpha: 36,
    },
    ThemePreset {
        id: "crimson",
        name: "Crimson",
        bg_color: [30, 29, 28, 248],
        accent_color: [224, 92, 98],
        text_color: [248, 246, 245],
        border_alpha: 28,
    },
    ThemePreset {
        id: "midnight",
        name: "Midnight",
        bg_color: [15, 23, 42, 235],
        accent_color: [96, 165, 250],
        text_color: [241, 245, 249],
        border_alpha: 48,
    },
    ThemePreset {
        id: "amoled",
        name: "AMOLED",
        bg_color: [0, 0, 0, 252],
        accent_color: [52, 211, 153],
        text_color: [255, 255, 255],
        border_alpha: 28,
    },
    ThemePreset {
        id: "slate",
        name: "Slate",
        bg_color: [36, 40, 48, 236],
        accent_color: [244, 162, 97],
        text_color: [248, 250, 252],
        border_alpha: 52,
    },
    ThemePreset {
        id: "aurora",
        name: "Aurora Emerald",
        bg_color: [10, 24, 22, 238],
        accent_color: [45, 212, 191],
        text_color: [236, 253, 245],
        border_alpha: 42,
    },
    ThemePreset {
        id: "sakura",
        name: "Sakura Dusk",
        bg_color: [26, 16, 24, 240],
        accent_color: [244, 114, 182],
        text_color: [253, 242, 248],
        border_alpha: 40,
    },
    ThemePreset {
        id: "cyberpunk",
        name: "Cyberpunk Neon",
        bg_color: [14, 12, 28, 242],
        accent_color: [192, 132, 252],
        text_color: [245, 243, 255],
        border_alpha: 46,
    },
    ThemePreset {
        id: "nord",
        name: "Nordic Frost",
        bg_color: [34, 40, 50, 238],
        accent_color: [136, 192, 208],
        text_color: [236, 239, 244],
        border_alpha: 44,
    },
    ThemePreset {
        id: "sunset",
        name: "Sunset Amber",
        bg_color: [28, 18, 16, 242],
        accent_color: [251, 146, 60],
        text_color: [255, 247, 237],
        border_alpha: 38,
    },
    ThemePreset {
        id: "lavender",
        name: "Lavender Mist",
        bg_color: [22, 20, 34, 238],
        accent_color: [165, 180, 252],
        text_color: [238, 242, 255],
        border_alpha: 44,
    },
    ThemePreset {
        id: "matcha",
        name: "Matcha Zen",
        bg_color: [18, 24, 18, 240],
        accent_color: [134, 205, 120],
        text_color: [242, 248, 240],
        border_alpha: 36,
    },
];

impl Config {
    pub fn path() -> Option<PathBuf> {
        ProjectDirs::from("", "", "liebert-dynamic-island")
            .map(|dirs| dirs.config_dir().join("config.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::from_toml_str(&raw)
    }

    pub fn from_toml_str(raw: &str) -> Self {
        let mut cfg: Self = toml::from_str(raw).unwrap_or_default();
        // The old combined toggle enabled both effects; keep that meaning for existing configs.
        if !raw.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("pill_album_cover_color") && line.contains('=')
        }) {
            cfg.pill_album_cover_color = cfg.expanded_lyrics_album_background;
        }
        cfg.scale = cfg.scale.clamp(0.75, 1.5);
        cfg.idle_width = cfg.idle_width.clamp(110.0, 240.0);
        cfg.expanded_width = cfg.expanded_width.clamp(320.0, 520.0);
        cfg.top_offset_px = cfg.top_offset_px.clamp(0.0, 60.0);
        cfg.collapse_timeout_secs = cfg.collapse_timeout_secs.clamp(2, 15);
        cfg.hover_delay_ms = cfg.hover_delay_ms.min(3000);
        cfg.tab_switch_delay_ms = cfg.tab_switch_delay_ms.min(600);
        cfg.auto_hide_delay_secs = cfg.auto_hide_delay_secs.clamp(0, 60);
        cfg.corner_radius = cfg.corner_radius.clamp(8, 28);
        cfg.lyric_offset_ms = cfg.lyric_offset_ms.clamp(-5000, 5000);
        cfg.pomodoro_focus_mins = cfg.pomodoro_focus_mins.clamp(1, 120);
        cfg.pomodoro_short_break_mins = cfg.pomodoro_short_break_mins.clamp(1, 60);
        cfg.pomodoro_long_break_mins = cfg.pomodoro_long_break_mins.clamp(1, 90);
        cfg.taskbar_interval_ms = cfg.taskbar_interval_ms.clamp(500, 5000);
        cfg.battery_warn_pct = cfg.battery_warn_pct.clamp(5, 50);
        cfg.battery_critical_pct = cfg
            .battery_critical_pct
            .clamp(3, 30)
            .min(cfg.battery_warn_pct);
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        fs::write(path, encoded)
    }

    pub fn matching_preset(&self) -> Option<&'static ThemePreset> {
        THEME_PRESETS.iter().find(|p| {
            p.bg_color == self.bg_color
                && p.accent_color == self.accent_color
                && p.text_color == self.text_color
                && p.border_alpha == self.border_alpha
        })
    }

    pub fn apply_preset(&mut self, name: &str) {
        if let Some(preset) = THEME_PRESETS.iter().find(|p| p.id == name) {
            self.bg_color = preset.bg_color;
            self.accent_color = preset.accent_color;
            self.text_color = preset.text_color;
            self.border_alpha = preset.border_alpha;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let cfg = Config::default();
        assert!(!cfg.auto_hide_when_idle);
        assert_eq!(cfg.scale, 1.0);
        assert_eq!(cfg.top_offset_px, 10.0);
        assert!(cfg.notch_dock_mode);
        assert_eq!(cfg.collapse_timeout_secs, 5);
        assert_eq!(cfg.auto_hide_delay_secs, 5);
        assert!(cfg.hide_in_fullscreen);
        assert_eq!(cfg.idle_display, IdleDisplayMode::Auto);
        assert!(cfg.show_idle_mascot);
        assert!(!cfg.swap_pill_mascot_cover);
        assert_eq!(cfg.background_material, BackgroundMaterial::Solid);
        assert_eq!(cfg.clock_timezone, "Local");
        assert!(cfg.show_notifications && cfg.show_lyrics && cfg.show_todo && cfg.show_calendar);
        assert!(cfg.notification_sound && cfg.auto_update);
        assert_eq!(cfg.hover_delay_ms, 200);
        assert_eq!(cfg.tab_switch_delay_ms, 120);
        assert!(cfg.dynamic_album_color && cfg.show_pill_translation);
        assert!(
            !cfg.auto_width && !cfg.expanded_lyrics_album_background && !cfg.pill_album_cover_color
        );
        assert_eq!(cfg.slider_shape, SliderShape::Pixel);
        assert_eq!(SliderShape::ALL.len(), 16);
        assert!(cfg.karaoke_lyrics && cfg.romaji_lyrics && cfg.translate_lyrics);
        assert_eq!(cfg.karaoke_lyric_mode, KaraokeLyricMode::Original);
        assert_eq!(cfg.text_align, TextAlign::Left);
        assert_eq!(cfg.lyric_translate_lang, "id");
        assert_eq!(cfg.lyric_offset_ms, 0);
    }

    #[test]
    fn toml_round_trip() {
        let mut cfg = Config {
            auto_hide_when_idle: true,
            auto_hide_delay_secs: 12,
            hide_in_fullscreen: true,
            hide_in_windowed_fullscreen: true,
            show_notifications: false,
            auto_width: true,
            expanded_lyrics_album_background: true,
            pill_album_cover_color: false,
            show_pill_translation: false,
            karaoke_lyrics: false,
            karaoke_lyric_mode: KaraokeLyricMode::Romaji,
            text_align: TextAlign::Right,
            romaji_lyrics: false,
            translate_lyrics: true,
            lyric_translate_lang: "en".to_owned(),
            lyric_offset_ms: -450,
            idle_display: IdleDisplayMode::Mascot,
            show_idle_mascot: false,
            swap_pill_mascot_cover: true,
            background_material: BackgroundMaterial::Glassmorphism,
            clock_timezone: "Asia/Jakarta".to_owned(),
            clock_24h: false,
            clock_show_seconds: true,
            top_offset_px: 14.5,
            notch_dock_mode: false,
            collapse_timeout_secs: 8,
            hover_delay_ms: 450,
            tab_switch_delay_ms: 180,
            notification_sound: false,
            auto_update: false,
            google_calendar_ics_url: "https://calendar.google.com/calendar/ical/test/basic.ics"
                .to_owned(),
            ..Config::default()
        };
        cfg.apply_preset("amoled");
        let raw = toml::to_string_pretty(&cfg).expect("serialize config");
        let parsed = Config::from_toml_str(&raw);
        assert_eq!(parsed, cfg);
    }

    #[test]
    fn legacy_partial_toml_loads_with_new_defaults() {
        let legacy =
            "auto_hide_when_idle = true\ntop_offset_px = 18.0\ncollapse_timeout_secs = 7\n";
        let parsed = Config::from_toml_str(legacy);
        assert!(parsed.auto_hide_when_idle);
        assert_eq!(parsed.top_offset_px, 18.0);
        assert_eq!(parsed.collapse_timeout_secs, 7);
        assert_eq!(parsed.scale, 1.0);
        assert!(parsed.show_idle_mascot);
        assert_eq!(parsed.background_material, BackgroundMaterial::Solid);
        assert_eq!(parsed.text_align, TextAlign::Left);
        assert_eq!(parsed.bg_color, Config::default().bg_color);
    }

    #[test]
    fn album_cover_toggles_migrate_independently() {
        let legacy = "expanded_lyrics_album_background = true\n";
        let parsed = Config::from_toml_str(legacy);
        assert!(parsed.expanded_lyrics_album_background && parsed.pill_album_cover_color);

        let split = "expanded_lyrics_album_background = true\npill_album_cover_color = false\n";
        let parsed = Config::from_toml_str(split);
        assert!(parsed.expanded_lyrics_album_background);
        assert!(!parsed.pill_album_cover_color);
    }

    #[test]
    fn invalid_toml_falls_back_to_default() {
        let parsed = Config::from_toml_str("not valid = [toml");
        assert_eq!(parsed, Config::default());
    }

    #[test]
    fn theme_presets_apply_and_match_round_trip() {
        assert!(THEME_PRESETS.len() >= 10);
        let mut cfg = Config::default();
        assert_eq!(cfg.matching_preset().map(|p| p.id), Some("obsidian"));
        for preset in THEME_PRESETS {
            cfg.apply_preset(preset.id);
            assert_eq!(cfg.matching_preset().map(|p| p.id), Some(preset.id));
        }
        cfg.accent_color = [12, 34, 56];
        assert!(cfg.matching_preset().is_none());
    }
}
