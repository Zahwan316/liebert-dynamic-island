use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use chrono::{Datelike, NaiveDate, Timelike};
use egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2,
};

use crate::clock::format_clock_with_date;
use crate::config::{
    Config, DesktopClockLayout, KaraokeAnimation, ThemeMode, WidgetCalendarLayout,
    WidgetColorSource, WidgetControlsLayout, WidgetDateStyle, WidgetLyricLayout,
    WidgetTextAlign, WidgetTheme, WidgetVisualizerLayout,
};
use crate::controls::{ControlsCommand, dispatch_widget_control, read_shared_snapshot};
use crate::ui::icons::{IconKind, paint_icon};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopWidgetKind {
    Clock,
    Visualizer,
    Calendar,
    Controls,
    Lyric,
}

impl DesktopWidgetKind {
    pub const ALL: [Self; 5] = [
        Self::Clock,
        Self::Visualizer,
        Self::Calendar,
        Self::Controls,
        Self::Lyric,
    ];

    pub fn is_enabled(self, config: &Config) -> bool {
        match self {
            Self::Clock => config.desktop_clock_enabled,
            Self::Visualizer => config.widget_visualizer_enabled,
            Self::Calendar => config.widget_calendar_enabled,
            Self::Controls => config.widget_controls_enabled,
            Self::Lyric => config.widget_lyric_enabled,
        }
    }

    pub fn position(self, config: &Config) -> (f32, f32) {
        match self {
            Self::Clock => (config.desktop_clock_x, config.desktop_clock_y),
            Self::Visualizer => (config.widget_visualizer_x, config.widget_visualizer_y),
            Self::Calendar => (config.widget_calendar_x, config.widget_calendar_y),
            Self::Controls => (config.widget_controls_x, config.widget_controls_y),
            Self::Lyric => (config.widget_lyric_x, config.widget_lyric_y),
        }
    }

    pub fn set_position(self, config: &mut Config, x: f32, y: f32) {
        match self {
            Self::Clock => {
                config.desktop_clock_x = x;
                config.desktop_clock_y = y;
            }
            Self::Visualizer => {
                config.widget_visualizer_x = x;
                config.widget_visualizer_y = y;
            }
            Self::Calendar => {
                config.widget_calendar_x = x;
                config.widget_calendar_y = y;
            }
            Self::Controls => {
                config.widget_controls_x = x;
                config.widget_controls_y = y;
            }
            Self::Lyric => {
                config.widget_lyric_x = x;
                config.widget_lyric_y = y;
            }
        }
    }

    pub fn id_salt(self) -> &'static str {
        match self {
            Self::Clock => "liebert_widget_clock",
            Self::Visualizer => "liebert_widget_visualizer",
            Self::Calendar => "liebert_widget_calendar",
            Self::Controls => "liebert_widget_controls",
            Self::Lyric => "liebert_widget_lyric",
        }
    }

    pub fn scale(self, config: &Config) -> f32 {
        let raw = match self {
            Self::Clock => config.desktop_clock_scale,
            Self::Visualizer => config.widget_visualizer_scale,
            Self::Calendar => config.widget_calendar_scale,
            Self::Controls => config.widget_controls_scale,
            Self::Lyric => config.widget_lyric_scale,
        };
        raw.clamp(0.65, 1.8)
    }

    pub fn show_background(self, config: &Config) -> bool {
        match self {
            Self::Clock => config.desktop_clock_show_background,
            Self::Visualizer => config.widget_visualizer_show_background,
            Self::Calendar => config.widget_calendar_show_background,
            Self::Controls => config.widget_controls_show_background,
            Self::Lyric => config.widget_lyric_show_background,
        }
    }

    pub fn custom_bg(self, config: &Config) -> Option<[u8; 4]> {
        match self {
            Self::Clock if config.widget_clock_custom_bg_enabled => {
                Some(config.widget_clock_custom_bg_color)
            }
            Self::Visualizer if config.widget_visualizer_custom_bg_enabled => {
                Some(config.widget_visualizer_custom_bg_color)
            }
            Self::Calendar if config.widget_calendar_custom_bg_enabled => {
                Some(config.widget_calendar_custom_bg_color)
            }
            Self::Controls if config.widget_controls_custom_bg_enabled => {
                Some(config.widget_controls_custom_bg_color)
            }
            Self::Lyric if config.widget_lyric_custom_bg_enabled => {
                Some(config.widget_lyric_custom_bg_color)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct SharedWidgetMedia {
    pub active: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub updated_epoch_ms: u64,
    pub prev_line: String,
    pub current_line: String,
    pub current_romaji: String,
    pub current_translation: String,
    pub next_line: String,
    pub line_progress_x1000: u16,
    pub line_index: usize,
    pub karaoke_anim: KaraokeAnimation,
    pub album_color: Option<[u8; 3]>,
    pub cover_key: String,
    pub cover_rgba: Option<(u32, u32, Vec<u8>)>,
}

impl SharedWidgetMedia {
    pub fn effective_position_ms(&self) -> u64 {
        if !self.playing || self.updated_epoch_ms == 0 {
            return self.position_ms;
        }
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let elapsed = now_ms.saturating_sub(self.updated_epoch_ms).min(5_000);
        let pos = self.position_ms.saturating_add(elapsed);
        if self.duration_ms > 0 {
            pos.min(self.duration_ms)
        } else {
            pos
        }
    }
}

static SHARED_WIDGET_MEDIA: OnceLock<Mutex<SharedWidgetMedia>> = OnceLock::new();

pub fn update_shared_widget_media(snapshot: SharedWidgetMedia) {
    let lock = SHARED_WIDGET_MEDIA.get_or_init(|| Mutex::new(SharedWidgetMedia::default()));
    if let Ok(mut guard) = lock.lock() {
        *guard = snapshot;
    }
}

pub fn read_shared_widget_media() -> SharedWidgetMedia {
    SHARED_WIDGET_MEDIA
        .get_or_init(|| Mutex::new(SharedWidgetMedia::default()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WidgetContextAction {
    ToggleWidget(DesktopWidgetKind),
    ScaleDelta(DesktopWidgetKind, f32),
    SetColorSource(WidgetColorSource),
    CycleLayout(DesktopWidgetKind),
    ToggleBackground(DesktopWidgetKind),
    ToggleClock24h,
    ToggleClockDate,
    ToggleClockSeconds,
    CycleLyricAlign,
    ToggleLyricRomaji,
    ToggleLyricTranslate,
    ToggleCalendarAllDates,
    ToggleLock,
    RemoveWidget(DesktopWidgetKind),
}

pub fn apply_widget_context_action(action: WidgetContextAction, config: &mut Config) -> bool {
    match action {
        WidgetContextAction::ToggleWidget(k) => match k {
            DesktopWidgetKind::Clock => config.desktop_clock_enabled = !config.desktop_clock_enabled,
            DesktopWidgetKind::Visualizer => {
                config.widget_visualizer_enabled = !config.widget_visualizer_enabled
            }
            DesktopWidgetKind::Calendar => {
                config.widget_calendar_enabled = !config.widget_calendar_enabled
            }
            DesktopWidgetKind::Controls => {
                config.widget_controls_enabled = !config.widget_controls_enabled
            }
            DesktopWidgetKind::Lyric => config.widget_lyric_enabled = !config.widget_lyric_enabled,
        },
        WidgetContextAction::ScaleDelta(k, delta) => {
            let cur = k.scale(config);
            let next = (cur + delta).clamp(0.65, 1.85);
            match k {
                DesktopWidgetKind::Clock => config.desktop_clock_scale = next,
                DesktopWidgetKind::Visualizer => config.widget_visualizer_scale = next,
                DesktopWidgetKind::Calendar => config.widget_calendar_scale = next,
                DesktopWidgetKind::Controls => config.widget_controls_scale = next,
                DesktopWidgetKind::Lyric => config.widget_lyric_scale = next,
            }
        }
        WidgetContextAction::SetColorSource(src) => {
            config.widget_color_source = src;
        }
        WidgetContextAction::CycleLayout(k) => {
            fn next_in<T: Copy + PartialEq>(all: &[T], cur: T) -> T {
                all.iter()
                    .position(|x| *x == cur)
                    .map(|i| all[(i + 1) % all.len()])
                    .unwrap_or(all[0])
            }
            match k {
                DesktopWidgetKind::Clock => {
                    config.desktop_clock_layout =
                        next_in(&DesktopClockLayout::ALL, config.desktop_clock_layout);
                }
                DesktopWidgetKind::Visualizer => {
                    config.widget_visualizer_layout =
                        next_in(&WidgetVisualizerLayout::ALL, config.widget_visualizer_layout);
                }
                DesktopWidgetKind::Calendar => {
                    config.widget_calendar_layout =
                        next_in(&WidgetCalendarLayout::ALL, config.widget_calendar_layout);
                }
                DesktopWidgetKind::Controls => {
                    config.widget_controls_layout =
                        next_in(&WidgetControlsLayout::ALL, config.widget_controls_layout);
                }
                DesktopWidgetKind::Lyric => {
                    config.widget_lyric_layout =
                        next_in(&WidgetLyricLayout::ALL, config.widget_lyric_layout);
                }
            }
        }
        WidgetContextAction::ToggleBackground(k) => match k {
            DesktopWidgetKind::Clock => {
                config.desktop_clock_show_background = !config.desktop_clock_show_background
            }
            DesktopWidgetKind::Visualizer => {
                config.widget_visualizer_show_background =
                    !config.widget_visualizer_show_background
            }
            DesktopWidgetKind::Calendar => {
                config.widget_calendar_show_background = !config.widget_calendar_show_background
            }
            DesktopWidgetKind::Controls => {
                config.widget_controls_show_background = !config.widget_controls_show_background
            }
            DesktopWidgetKind::Lyric => {
                config.widget_lyric_show_background = !config.widget_lyric_show_background
            }
        },
        WidgetContextAction::ToggleClock24h => {
            config.clock_24h = !config.clock_24h;
        }
        WidgetContextAction::ToggleClockDate => {
            config.desktop_clock_show_date = !config.desktop_clock_show_date;
        }
        WidgetContextAction::ToggleClockSeconds => {
            config.desktop_clock_show_seconds = !config.desktop_clock_show_seconds;
        }
        WidgetContextAction::CycleLyricAlign => {
            let all = WidgetTextAlign::ALL;
            let idx = all
                .iter()
                .position(|x| *x == config.widget_lyric_text_align)
                .unwrap_or(0);
            config.widget_lyric_text_align = all[(idx + 1) % all.len()];
        }
        WidgetContextAction::ToggleLyricRomaji => {
            config.romaji_lyrics = !config.romaji_lyrics;
        }
        WidgetContextAction::ToggleLyricTranslate => {
            config.translate_lyrics = !config.translate_lyrics;
        }
        WidgetContextAction::ToggleCalendarAllDates => {
            config.widget_calendar_show_all_dates = !config.widget_calendar_show_all_dates;
        }
        WidgetContextAction::ToggleLock => {
            config.desktop_clock_locked = !config.desktop_clock_locked;
        }
        WidgetContextAction::RemoveWidget(k) => match k {
            DesktopWidgetKind::Clock => config.desktop_clock_enabled = false,
            DesktopWidgetKind::Visualizer => config.widget_visualizer_enabled = false,
            DesktopWidgetKind::Calendar => config.widget_calendar_enabled = false,
            DesktopWidgetKind::Controls => config.widget_controls_enabled = false,
            DesktopWidgetKind::Lyric => config.widget_lyric_enabled = false,
        },
    }
    true
}

#[cfg_attr(windows, allow(dead_code))]
#[derive(Debug, Clone, Copy, Default)]
pub struct DesktopClockOutput {
    pub drag_delta: Option<Vec2>,
    pub drag_stopped: bool,
    pub context_action: Option<WidgetContextAction>,
}

#[derive(Clone, Copy)]
struct WidgetCtxPopupState {
    kind: DesktopWidgetKind,
    anchor: Pos2,
    spring: f32,
    vel: f32,
}

static OPEN_WIDGET_CTX: OnceLock<Mutex<Option<WidgetCtxPopupState>>> = OnceLock::new();

fn open_widget_ctx() -> Option<DesktopWidgetKind> {
    OPEN_WIDGET_CTX
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| g.map(|s| s.kind))
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_widget_context_menu_open(kind: DesktopWidgetKind) -> bool {
    open_widget_ctx() == Some(kind)
}

fn open_widget_ctx_state() -> Option<WidgetCtxPopupState> {
    OPEN_WIDGET_CTX
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| *g)
}

fn set_open_widget_ctx_at(kind: Option<DesktopWidgetKind>, anchor: Pos2) {
    if let Ok(mut g) = OPEN_WIDGET_CTX.get_or_init(|| Mutex::new(None)).lock() {
        *g = kind.map(|k| WidgetCtxPopupState {
            kind: k,
            anchor,
            spring: 0.72,
            vel: 4.8,
        });
    }
}

fn update_widget_ctx_spring(spring: f32, vel: f32) {
    if let Ok(mut g) = OPEN_WIDGET_CTX.get_or_init(|| Mutex::new(None)).lock()
        && let Some(st) = g.as_mut()
    {
        st.spring = spring;
        st.vel = vel;
    }
}

/// Computes a rich yet balanced surface tint RGB from a sampled source accent (`Wallpaper` or `MediaPlayer`).
pub(crate) fn derive_tinted_surface_rgb([dr, dg, db]: [u8; 3], is_light: bool) -> [u8; 3] {
    let blend = |base: u8, src: u8, t: f32| -> u8 {
        ((base as f32) * (1.0 - t) + (src as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    if is_light {
        [blend(242, dr, 0.22), blend(244, dg, 0.22), blend(248, db, 0.22)]
    } else {
        [blend(14, dr, 0.30), blend(16, dg, 0.30), blend(20, db, 0.30)]
    }
}

/// Extracts dominant accent RGB from the current OS desktop wallpaper (cached 8 seconds).
pub fn current_wallpaper_accent_rgb() -> Option<[u8; 3]> {
    type WallpaperColorCache = Option<(std::time::Instant, Option<[u8; 3]>)>;
    static CACHE: OnceLock<Mutex<WallpaperColorCache>> = OnceLock::new();
    let lock = CACHE.get_or_init(|| Mutex::new(None));
    let now = std::time::Instant::now();
    if let Ok(g) = lock.lock()
        && let Some((ts, cached)) = *g
        && now.duration_since(ts) < Duration::from_secs(8)
    {
        return cached;
    }
    let mut rgb = None;
    for path in resolve_wallpaper_candidates() {
        if let Some(found) = extract_dominant_rgb_from_image(&path) {
            rgb = Some(found);
            break;
        }
    }
    if let Ok(mut g) = lock.lock() {
        *g = Some((now, rgb));
    }
    rgb
}

pub(crate) fn current_media_accent_rgb() -> Option<[u8; 3]> {
    read_shared_widget_media().album_color
}

fn decode_image_fallback(path: &str) -> Option<image::DynamicImage> {
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("magick")
            .args([path, "-thumbnail", "24x24", "png:-"])
            .output()
            .ok()
            .filter(|o| o.status.success())?;
        image::load_from_memory(&out.stdout).ok()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        None
    }
}

fn extract_dominant_rgb_from_image(path: &str) -> Option<[u8; 3]> {
    // Use magic-byte format sniffing because Windows `TranscodedWallpaper` has no file extension.
    let img = image::ImageReader::open(path)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.decode().ok())
        .or_else(|| decode_image_fallback(path))?;
    let small = img.thumbnail(24, 24).to_rgb8();
    let mut best_sat = 0.0_f32;
    let mut best_rgb = None;
    let mut sum = [0u64; 3];
    let mut cnt = 0u64;
    for px in small.pixels() {
        let [r, g, b] = px.0;
        sum[0] += r as u64;
        sum[1] += g as u64;
        sum[2] += b as u64;
        cnt += 1;
        let max_c = r.max(g).max(b) as f32;
        let min_c = r.min(g).min(b) as f32;
        if max_c > 28.0 {
            let sat = (max_c - min_c) / max_c;
            if sat > best_sat {
                best_sat = sat;
                best_rgb = Some([r, g, b]);
            }
        }
    }
    if best_sat > 0.20 {
        best_rgb
    } else {
        Some([
            sum[0].checked_div(cnt)? as u8,
            sum[1].checked_div(cnt)? as u8,
            sum[2].checked_div(cnt)? as u8,
        ])
    }
}

fn resolve_wallpaper_candidates() -> Vec<String> {
    let mut out = Vec::new();
    let mut push_file = |p: String| {
        let p = p.trim().to_owned();
        if !p.is_empty() && std::path::Path::new(&p).is_file() && !out.contains(&p) {
            out.push(p);
        }
    };
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{SPI_GETDESKWALLPAPER, SystemParametersInfoW};
        let mut buf = [0u16; 520];
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETDESKWALLPAPER,
                buf.len() as u32,
                Some(buf.as_mut_ptr().cast()),
                Default::default(),
            )
        };
        if ok.is_ok() {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..end]).trim().to_owned();
            push_file(s);
        }
        // Fallback for Windows 10/11 slideshows, Spotlight, and per-monitor wallpapers
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let transcoded = std::path::PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Themes")
                .join("TranscodedWallpaper");
            push_file(transcoded.to_string_lossy().into_owned());
        }
    }
    #[cfg(target_os = "linux")]
    {
        fn decode_file_uri(raw: &str) -> String {
            let mut trimmed = raw.trim().trim_matches('\'').trim_matches('"').to_owned();
            if let Some(rest) = trimmed.strip_prefix("~/")
                && let Some(home) = std::env::var_os("HOME")
            {
                trimmed = std::path::PathBuf::from(home)
                    .join(rest)
                    .to_string_lossy()
                    .into_owned();
            }
            let stripped = trimmed.strip_prefix("file://").unwrap_or(&trimmed);
            let mut decoded = String::with_capacity(stripped.len());
            let bytes = stripped.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'%'
                    && i + 2 < bytes.len()
                    && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
                    && let Ok(val) = u8::from_str_radix(hex, 16)
                {
                    decoded.push(val as char);
                    i += 3;
                    continue;
                }
                decoded.push(bytes[i] as char);
                i += 1;
            }
            decoded
        }

        let de_env = std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let is_gnome_de = de_env.contains("gnome")
            || de_env.contains("unity")
            || de_env.contains("cinnamon")
            || de_env.contains("budgie");

        let collect_gsettings = |push: &mut dyn FnMut(String)| {
            for key in ["picture-uri-dark", "picture-uri"] {
                if let Ok(res) = std::process::Command::new("gsettings")
                    .args(["get", "org.gnome.desktop.background", key])
                    .output()
                    && res.status.success()
                {
                    push(decode_file_uri(&String::from_utf8_lossy(&res.stdout)));
                }
            }
        };
        if is_gnome_de {
            collect_gsettings(&mut push_file);
        }

        // Live Wayland wallpaper daemons (`awww`, `swww`, `hyprpaper`)
        for prog in ["awww", "swww"] {
            if let Ok(res) = std::process::Command::new(prog).arg("query").output()
                && res.status.success()
            {
                for line in String::from_utf8_lossy(&res.stdout).lines() {
                    if let Some((_, rhs)) = line.split_once("image:") {
                        push_file(decode_file_uri(rhs));
                    }
                }
            }
        }
        if let Ok(res) = std::process::Command::new("hyprctl")
            .args(["hyprpaper", "listactive"])
            .output()
            && res.status.success()
        {
            for line in String::from_utf8_lossy(&res.stdout).lines() {
                if let Some((_, rhs)) = line.split_once('=') {
                    push_file(decode_file_uri(rhs));
                }
            }
        }
        if let Ok(res) = std::process::Command::new("xfconf-query")
            .args(["-c", "xfce4-desktop", "-p", "/backdrop/screen0/monitor0/workspace0/last-image"])
            .output()
            && res.status.success()
        {
            push_file(decode_file_uri(&String::from_utf8_lossy(&res.stdout)));
        }
        if let Some(home) = std::env::var_os("HOME") {
            let kde = std::path::PathBuf::from(&home)
                .join(".config/plasma-org.kde.plasma.desktop-appletsrc");
            if let Ok(text) = std::fs::read_to_string(kde) {
                for line in text.lines() {
                    if let Some(rest) = line.strip_prefix("Image=") {
                        push_file(decode_file_uri(rest));
                    }
                }
            }
            let waypaper = std::path::PathBuf::from(&home).join(".config/waypaper/config.ini");
            if let Ok(text) = std::fs::read_to_string(waypaper) {
                for line in text.lines() {
                    if let Some((_, rhs)) = line.trim().split_once('=')
                        && line.trim_start().starts_with("wallpaper")
                    {
                        push_file(decode_file_uri(rhs));
                    }
                }
            }
            let hypr_conf = std::path::PathBuf::from(&home).join(".config/hypr/hyprpaper.conf");
            if let Ok(text) = std::fs::read_to_string(hypr_conf) {
                for line in text.lines() {
                    let t = line.trim();
                    if let Some(rest) = t.strip_prefix("preload")
                        && let Some((_, rhs)) = rest.split_once('=')
                    {
                        push_file(decode_file_uri(rhs));
                    }
                }
            }
            let fehbg = std::path::PathBuf::from(&home).join(".fehbg");
            if let Ok(text) = std::fs::read_to_string(fehbg) {
                for tok in text.split('\'') {
                    push_file(tok.to_owned());
                }
            }
            let wal = std::path::PathBuf::from(&home).join(".cache/wal/wal");
            if let Ok(text) = std::fs::read_to_string(wal) {
                push_file(decode_file_uri(&text));
            }
        }
        if !is_gnome_de {
            collect_gsettings(&mut push_file);
        }
    }
    out
}

struct WidgetPalette {
    is_light: bool,
    bg: Color32,
    sheen: Color32,
    border: Color32,
    well: Color32,
    accent: Color32,
    text: Color32,
    muted: Color32,
}

impl WidgetPalette {
    fn resolve_for(config: &Config, kind: Option<DesktopWidgetKind>) -> Self {
        let [ar, ag, ab] = config.accent_color;
        let island_accent = Color32::from_rgb(ar, ag, ab);
        let island_light = config.theme_mode == ThemeMode::Light;
        let blur_alpha = if config.widget_blur_enabled {
            let s = config.widget_blur_strength.clamp(0.0, 1.0);
            (236.0 - s * 86.0).round() as u8
        } else {
            244
        };

        let (is_light, mut bg_rgb, mut accent, text_rgb) = match config.widget_theme {
            WidgetTheme::Auto => {
                let [br, bg, bb, _] = config.bg_color;
                let [tr, tg, tb] = config.text_color;
                (island_light, [br, bg, bb], island_accent, [tr, tg, tb])
            }
            WidgetTheme::FrostedGlass => {
                if island_light {
                    (true, [242, 246, 252], Color32::from_rgb(0, 122, 255), [22, 26, 36])
                } else {
                    (false, [24, 28, 36], Color32::from_rgb(104, 186, 255), [244, 246, 252])
                }
            }
            WidgetTheme::ObsidianMatte => {
                (false, [14, 15, 19], Color32::from_rgb(122, 188, 255), [244, 245, 248])
            }
            WidgetTheme::PorcelainLight => {
                (true, [248, 248, 250], Color32::from_rgb(36, 98, 224), [20, 22, 28])
            }
            WidgetTheme::MidnightIndigo => {
                (false, [20, 24, 46], Color32::from_rgb(138, 152, 255), [236, 240, 255])
            }
            WidgetTheme::EmeraldSlate => {
                (false, [16, 32, 28], Color32::from_rgb(86, 214, 156), [234, 248, 240])
            }
            WidgetTheme::AmberWarmth => {
                (false, [34, 26, 20], Color32::from_rgb(244, 178, 86), [250, 242, 232])
            }
            WidgetTheme::CyberGrid => {
                (false, [12, 18, 28], Color32::from_rgb(48, 232, 214), [230, 248, 255])
            }
            WidgetTheme::NordicIce => {
                (true, [232, 240, 248], Color32::from_rgb(54, 122, 182), [32, 44, 60])
            }
            WidgetTheme::RoseVelvet => {
                (false, [38, 20, 30], Color32::from_rgb(244, 126, 172), [252, 238, 244])
            }
        };

        let dynamic_rgb = match config.widget_color_source {
            WidgetColorSource::Settings => None,
            WidgetColorSource::Wallpaper => current_wallpaper_accent_rgb(),
            WidgetColorSource::MediaPlayer => current_media_accent_rgb(),
        };
        if let Some([dr, dg, db]) = dynamic_rgb {
            accent = Color32::from_rgb(dr, dg, db);
            bg_rgb = derive_tinted_surface_rgb([dr, dg, db], is_light);
        }

        let bg = if dynamic_rgb.is_some() {
            Color32::from_rgba_unmultiplied(bg_rgb[0], bg_rgb[1], bg_rgb[2], blur_alpha)
        } else if let Some(k) = kind
            && let Some([cr, cg, cb, ca]) = k.custom_bg(config)
        {
            Color32::from_rgba_unmultiplied(cr, cg, cb, ca)
        } else if config.custom_card_bg_enabled {
            let [cr, cg, cb, ca] = config.custom_card_bg_color;
            Color32::from_rgba_unmultiplied(cr, cg, cb, ca)
        } else {
            Color32::from_rgba_unmultiplied(bg_rgb[0], bg_rgb[1], bg_rgb[2], blur_alpha)
        };
        let sheen = if is_light {
            Color32::from_rgba_unmultiplied(255, 255, 255, 96)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
        };
        let border = if is_light {
            Color32::from_rgba_unmultiplied(24, 28, 36, config.border_alpha.max(26))
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, config.border_alpha.max(28))
        };
        let well = if is_light {
            Color32::from_rgba_unmultiplied(20, 24, 34, 18)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 18)
        };
        let text = Color32::from_rgb(text_rgb[0], text_rgb[1], text_rgb[2]);
        let muted = Color32::from_rgba_unmultiplied(text_rgb[0], text_rgb[1], text_rgb[2], 176);

        Self {
            is_light,
            bg,
            sheen,
            border,
            well,
            accent,
            text,
            muted,
        }
    }
}

fn format_styled_date(
    style: WidgetDateStyle,
    fallback_date: &str,
    tz_label: &str,
    show_tz: bool,
) -> String {
    let local = chrono::Local::now();
    let core = match style {
        WidgetDateStyle::FullDate => fallback_date.to_owned(),
        WidgetDateStyle::ShortDayMonth => local.format("%d %b").to_string(),
        WidgetDateStyle::NumericSlash => local.format("%d/%m/%Y").to_string(),
        WidgetDateStyle::IsoDate => local.format("%Y-%m-%d").to_string(),
        WidgetDateStyle::WeekdayOnly => local.format("%A").to_string(),
        WidgetDateStyle::MonthDayBadge => local.format("%b · %d").to_string().to_ascii_uppercase(),
    };
    if show_tz && !tz_label.is_empty() {
        format!("{core} · {tz_label}")
    } else {
        core
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlPopupKind {
    Wifi,
    Bluetooth,
    Audio,
}

static ACTIVE_CONTROL_POPUP: OnceLock<Mutex<Option<ControlPopupKind>>> = OnceLock::new();

fn get_active_control_popup() -> Option<ControlPopupKind> {
    ACTIVE_CONTROL_POPUP
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|g| *g)
}

fn set_active_control_popup(next: Option<ControlPopupKind>) {
    let lock = ACTIVE_CONTROL_POPUP.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        *g = next;
    }
}

fn clock_card_size(config: &Config) -> Vec2 {
    let s = DesktopWidgetKind::Clock.scale(config);
    let secs_extra = if config.desktop_clock_show_seconds {
        36.0
    } else {
        0.0
    };
    let ampm_extra = if config.clock_24h { 0.0 } else { 32.0 };
    let custom_extra = if !config.desktop_clock_custom_text.trim().is_empty() {
        16.0
    } else {
        0.0
    };
    let (w, h) = match config.desktop_clock_layout {
        DesktopClockLayout::Minimal => (
            204.0 + secs_extra + ampm_extra,
            if config.desktop_clock_show_date {
                86.0
            } else {
                64.0
            } + custom_extra,
        ),
        DesktopClockLayout::Stacked => (
            156.0 + if config.clock_24h { 0.0 } else { 18.0 },
            if config.desktop_clock_show_date {
                156.0
            } else {
                128.0
            } + custom_extra,
        ),
        DesktopClockLayout::SplitCard => (284.0 + secs_extra + ampm_extra, 86.0 + custom_extra),
        DesktopClockLayout::Editorial => (
            246.0 + secs_extra + ampm_extra,
            if config.desktop_clock_show_date {
                102.0
            } else {
                82.0
            } + custom_extra,
        ),
        DesktopClockLayout::CompactPill => (
            if config.desktop_clock_show_date {
                252.0
            } else {
                164.0
            } + secs_extra
                + ampm_extra,
            46.0 + custom_extra,
        ),
        DesktopClockLayout::DateFocus => (256.0 + secs_extra, 112.0 + custom_extra),
        DesktopClockLayout::GlassBanner => (310.0 + secs_extra + ampm_extra, 74.0 + custom_extra),
        DesktopClockLayout::VerticalBadge => (148.0, 168.0 + custom_extra),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

fn visualizer_card_size(config: &Config) -> Vec2 {
    let s = DesktopWidgetKind::Visualizer.scale(config);
    let (w, h) = match config.widget_visualizer_layout {
        WidgetVisualizerLayout::BarsClassic => (248.0, 96.0),
        WidgetVisualizerLayout::MirrorWave => (256.0, 96.0),
        WidgetVisualizerLayout::OrbitalPulse => (160.0, 144.0),
        WidgetVisualizerLayout::MinimalPill => (224.0, 48.0),
        WidgetVisualizerLayout::AuroraWave => (268.0, 108.0),
        WidgetVisualizerLayout::RingCover => (176.0, 176.0),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

fn calendar_card_size(config: &Config) -> Vec2 {
    let s = DesktopWidgetKind::Calendar.scale(config);
    let (w, h) = match config.widget_calendar_layout {
        WidgetCalendarLayout::TodaySplit => (256.0, 98.0),
        WidgetCalendarLayout::MonthGrid => (256.0, 214.0),
        WidgetCalendarLayout::AgendaCompact => (256.0, 128.0),
        WidgetCalendarLayout::WeekStrip => (276.0, 86.0),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

fn controls_card_size(config: &Config) -> Vec2 {
    let s = DesktopWidgetKind::Controls.scale(config);
    let popup_extra = if get_active_control_popup().is_some() {
        156.0
    } else {
        0.0
    };
    let (w, h) = match config.widget_controls_layout {
        WidgetControlsLayout::ControlDeck => (268.0, 158.0 + popup_extra),
        WidgetControlsLayout::CompactToggles => (276.0, 74.0 + popup_extra),
        WidgetControlsLayout::SliderFocus => (260.0, 128.0 + popup_extra),
        WidgetControlsLayout::MinimalBar => (252.0, 54.0 + popup_extra),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

fn lyric_card_size(config: &Config) -> Vec2 {
    let s = DesktopWidgetKind::Lyric.scale(config);
    let (w, h) = match config.widget_lyric_layout {
        WidgetLyricLayout::KaraokeStage => (412.0, 196.0),
        WidgetLyricLayout::DualLine => (384.0, 148.0),
        WidgetLyricLayout::CompactLine => (364.0, 108.0),
        WidgetLyricLayout::MinimalBar => (348.0, 84.0),
        WidgetLyricLayout::WordByWordPop => (392.0, 164.0),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

pub fn estimate_single_widget_size(config: &Config, kind: DesktopWidgetKind) -> Vec2 {
    let base = match kind {
        DesktopWidgetKind::Clock => clock_card_size(config),
        DesktopWidgetKind::Visualizer => visualizer_card_size(config),
        DesktopWidgetKind::Calendar => calendar_card_size(config),
        DesktopWidgetKind::Controls => controls_card_size(config),
        DesktopWidgetKind::Lyric => lyric_card_size(config),
    };
    if open_widget_ctx() == Some(kind) {
        Vec2::new(base.x.max(348.0), base.y.max(316.0))
    } else {
        base
    }
}

/// Estimates the logical widget size (for single Clock or fallback).
#[cfg(test)]
pub fn estimate_desktop_clock_size(config: &Config) -> Vec2 {
    clock_card_size(config)
}

/// Picks high-contrast dark or light ink against any filled pill/button/chip background.
pub fn contrast_fg(bg: Color32) -> Color32 {
    let luma = 0.299 * f32::from(bg.r())
        + 0.587 * f32::from(bg.g())
        + 0.114 * f32::from(bg.b());
    if luma > 152.0 {
        Color32::from_rgb(9, 9, 11)
    } else {
        Color32::WHITE
    }
}

/// Resolves the signature border color & stroke width for the active theme style per `assets/theme/RULES.md`.
pub fn theme_border_spec(config: &Config, fallback: Color32) -> (f32, Color32) {
    use crate::config::ThemeSurfaceStyle as S;
    match config.surface_style() {
        S::MinimalDark => (1.0, Color32::from_rgb(39, 39, 42)), // #27272A
        S::MinimalLight => (1.0, Color32::from_rgb(228, 228, 231)), // #E4E4E7
        S::Flat => (1.0, Color32::from_rgb(51, 65, 85)), // #334155
        S::Glassmorphism => (1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 68)),
        S::Claymorphism => (1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 190)),
        S::NeoBrutalism => (2.0, Color32::BLACK),
        S::Neumorphism => (0.0, Color32::TRANSPARENT),
        S::Cozy => (1.0, Color32::from_rgb(226, 211, 193)), // #E2D3C1
        S::AnimeGlow => (1.0, Color32::from_rgb(45, 32, 68)), // #2D2044
        S::CyberGlow => (1.0, Color32::from_rgb(31, 36, 55)), // #1F2437
        S::ElevatedDark | S::ElevatedLight => match config.matching_preset().map(|p| p.id) {
            Some("macos_style") => (1.0, Color32::from_rgb(46, 46, 55)), // #2E2E37
            Some("windows_11_fluent") => (1.0, Color32::from_rgb(56, 56, 56)), // #383838
            Some("google_material_3") => (1.0, Color32::from_rgb(73, 69, 79)), // #49454F
            Some("hyprland_caelestia") => (1.0, Color32::from_rgb(49, 43, 66)), // #312B42
            Some("hyprland_end_4") => (1.0, Color32::from_rgb(42, 47, 61)), // #2A2F3D
            Some("hyprland_noctalia") => (1.0, Color32::from_rgb(36, 40, 59)), // #24283B
            _ => (1.0, fallback),
        },
    }
}

/// Renders real native `box-shadow`, border, depth, inner bevel, dual shadow, ambient glow,
/// sheen, or zero-shadow flat per `assets/theme/RULES.md` on `SoftCanvas` / `egui` (Windows & Linux).
#[allow(clippy::too_many_arguments)]
pub fn paint_styled_surface(
    p: &egui::Painter,
    rect: Rect,
    radius: CornerRadius,
    fill: Color32,
    border_fallback: Color32,
    sheen: Color32,
    accent: Color32,
    config: &Config,
    draw_border: bool,
    shadow_scale: f32,
) {
    use crate::config::ThemeSurfaceStyle as S;
    let style = config.surface_style();
    let k = shadow_scale.clamp(0.0, 1.5);
    if k > 0.05 {
        match style {
            S::Flat => {} // Strict zero-shadow flat design
            S::NeoBrutalism => {
                let off = (4.0 * k).round();
                p.rect_filled(
                    rect.translate(Vec2::new(off, off)),
                    radius,
                    Color32::BLACK,
                );
            }
            S::Neumorphism => {
                // Dual soft light (top-left) + cool shade (bottom-right)
                let off = 3.5 * k;
                p.rect_filled(
                    rect.expand(1.5).translate(Vec2::new(-off, -off)),
                    radius,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 195),
                );
                p.rect_filled(
                    rect.expand(2.0).translate(Vec2::new(off, off)),
                    radius,
                    Color32::from_rgba_unmultiplied(184, 194, 209, 180),
                );
            }
            S::Claymorphism => {
                p.rect_filled(
                    rect.expand(3.0 * k).translate(Vec2::new(3.0 * k, 5.0 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(125, 112, 178, 64),
                );
            }
            S::Cozy => {
                p.rect_filled(
                    rect.expand(2.5 * k).translate(Vec2::new(0.0, 3.5 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(92, 68, 51, 36),
                );
            }
            S::AnimeGlow => {
                p.rect_filled(
                    rect.expand(4.0 * k).translate(Vec2::new(0.0, 2.0 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(255, 92, 141, 46),
                );
                p.rect_filled(
                    rect.expand(1.5 * k).translate(Vec2::new(0.0, 2.0 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 88),
                );
            }
            S::CyberGlow => {
                p.rect_filled(
                    rect.expand(4.0 * k).translate(Vec2::new(0.0, 2.0 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(0, 240, 255, 38),
                );
                p.rect_filled(
                    rect.expand(1.5 * k).translate(Vec2::new(0.0, 2.0 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 108),
                );
            }
            S::MinimalLight => {
                p.rect_filled(
                    rect.expand(2.0 * k).translate(Vec2::new(0.0, 2.5 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 20),
                );
            }
            S::Glassmorphism => {
                p.rect_filled(
                    rect.expand(2.5 * k).translate(Vec2::new(0.0, 3.5 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 68),
                );
            }
            S::MinimalDark | S::ElevatedDark => {
                p.rect_filled(
                    rect.expand(2.5 * k).translate(Vec2::new(0.0, 3.5 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 88),
                );
            }
            S::ElevatedLight => {
                p.rect_filled(
                    rect.expand(2.0 * k).translate(Vec2::new(0.0, 2.5 * k)),
                    radius,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 28),
                );
            }
        }
    }

    p.rect_filled(rect, radius, fill);

    // Inner bevel / top sheen highlights per style
    match style {
        S::Glassmorphism => {
            let sheen_rect = Rect::from_min_max(
                rect.min + Vec2::new(10.0, 1.0),
                Pos2::new(rect.max.x - 10.0, rect.min.y + 2.2),
            );
            p.rect_filled(
                sheen_rect,
                CornerRadius::same(1),
                Color32::from_rgba_unmultiplied(255, 255, 255, 76),
            );
        }
        S::Claymorphism => {
            p.rect_stroke(
                rect.shrink(1.5),
                radius,
                Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 210)),
                egui::StrokeKind::Inside,
            );
            p.line_segment(
                [
                    Pos2::new(rect.left() + 14.0, rect.bottom() - 2.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 2.0),
                ],
                Stroke::new(2.5, Color32::from_rgba_unmultiplied(162, 149, 214, 72)),
            );
        }
        S::CyberGlow => {
            let _ = accent;
            p.line_segment(
                [
                    Pos2::new(rect.left() + 10.0, rect.top() + 1.5),
                    Pos2::new(rect.right() - 10.0, rect.top() + 1.5),
                ],
                Stroke::new(1.2, Color32::from_rgba_unmultiplied(0, 240, 255, 110)),
            );
        }
        S::Flat | S::NeoBrutalism | S::Neumorphism => {}
        _ if config.widget_blur_enabled => {
            let sheen_rect = Rect::from_min_max(
                rect.min + Vec2::new(10.0, 1.0),
                Pos2::new(rect.max.x - 10.0, rect.min.y + 2.0),
            );
            p.rect_filled(sheen_rect, CornerRadius::same(1), sheen);
        }
        _ => {}
    }

    if draw_border {
        let (bw, bc) = theme_border_spec(config, border_fallback);
        if bw > 0.0 && bc.a() > 0 {
            p.rect_stroke(rect, radius, Stroke::new(bw, bc), egui::StrokeKind::Inside);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_widget_surface(
    p: &egui::Painter,
    rect: Rect,
    radius: CornerRadius,
    config: &Config,
    pal: &WidgetPalette,
    show_bg: bool,
    hovered: bool,
    drag_armed: bool,
) {
    if show_bg {
        let style_radius = CornerRadius::same(
            config
                .style_radius_u8()
                .min(radius.nw.max(12)),
        );
        let draw_border = !(drag_armed && !config.desktop_clock_locked) && !config.widget_remove_border;
        paint_styled_surface(
            p,
            rect,
            style_radius,
            pal.bg,
            pal.border,
            pal.sheen,
            pal.accent,
            config,
            draw_border,
            0.85,
        );
        if drag_armed && !config.desktop_clock_locked {
            let glow_col = Color32::from_rgba_unmultiplied(
                pal.accent.r(),
                pal.accent.g(),
                pal.accent.b(),
                75,
            );
            p.rect_stroke(
                rect.expand(1.0),
                radius,
                Stroke::new(3.5, glow_col),
                egui::StrokeKind::Inside,
            );
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(1.5, pal.accent),
                egui::StrokeKind::Inside,
            );
        } else if draw_border && hovered && !config.desktop_clock_locked {
            let stroke_col = Color32::from_rgba_unmultiplied(
                pal.accent.r(),
                pal.accent.g(),
                pal.accent.b(),
                120,
            );
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, stroke_col),
                egui::StrokeKind::Inside,
            );
        }
    } else if (hovered || drag_armed) && !config.desktop_clock_locked {
        let hover_fill = if pal.is_light {
            Color32::from_rgba_unmultiplied(255, 255, 255, 36)
        } else {
            Color32::from_rgba_unmultiplied(16, 18, 24, 72)
        };
        p.rect_filled(rect, radius, hover_fill);
        if drag_armed {
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(1.5, pal.accent),
                egui::StrokeKind::Inside,
            );
        } else if !config.widget_remove_border {
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(
                        pal.accent.r(),
                        pal.accent.g(),
                        pal.accent.b(),
                        120,
                    ),
                ),
                egui::StrokeKind::Inside,
            );
        }
    }
}

#[derive(Clone, Copy, Default)]
struct WidgetDragHoldState {
    press_started: Option<std::time::Instant>,
    press_pos: Option<Pos2>,
    armed: bool,
    aborted: bool,
}

/// Renders one independent draggable desktop widget and reports its own drag/hover events.
/// Requires holding the pointer for ~260ms before drag engages so clicks never shift the widget.
pub fn render_single_widget_ui(
    ui: &mut egui::Ui,
    config: &Config,
    kind: DesktopWidgetKind,
) -> DesktopClockOutput {
    let s = kind.scale(config);
    let pal = WidgetPalette::resolve_for(config, Some(kind));
    let base_sz = match kind {
        DesktopWidgetKind::Clock => clock_card_size(config),
        DesktopWidgetKind::Visualizer => visualizer_card_size(config),
        DesktopWidgetKind::Calendar => calendar_card_size(config),
        DesktopWidgetKind::Controls => controls_card_size(config),
        DesktopWidgetKind::Lyric => lyric_card_size(config),
    };
    let full_rect = ui.max_rect().shrink(2.0);
    let rect = Rect::from_min_size(
        full_rect.min,
        Vec2::new(base_sz.x.min(full_rect.width()), base_sz.y.min(full_rect.height())),
    );

    let sense = if config.desktop_clock_locked {
        Sense::click()
    } else {
        Sense::click_and_drag()
    };
    let mut bg_resp = ui.interact(rect, ui.scope_id().with(kind.id_salt()), sense);
    if bg_resp.secondary_clicked() {
        let cur = open_widget_ctx();
        let click_pos = ui
            .input(|i| i.pointer.interact_pos())
            .unwrap_or(rect.center());
        set_open_widget_ctx_at(if cur == Some(kind) { None } else { Some(kind) }, click_pos);
    }
    let hold_id = egui::Id::unique("liebert_widget_hold_drag").with(kind.id_salt());
    let mut hold: WidgetDragHoldState = ui
        .ctx()
        .data(|d| d.get_temp(hold_id))
        .unwrap_or_default();

    let (primary_down, ptr_pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
    let pointer_on_widget = ptr_pos.is_some_and(|pos| rect.expand(4.0).contains(pos));
    let mut emit_drag_stopped = false;

    if config.desktop_clock_locked || !primary_down {
        if hold.armed {
            emit_drag_stopped = true;
        }
        hold = WidgetDragHoldState::default();
    } else if bg_resp.is_pointer_button_down_on() || (hold.press_started.is_some() && pointer_on_widget) {
        let now = std::time::Instant::now();
        if hold.press_started.is_none() {
            hold.press_started = Some(now);
            hold.press_pos = ptr_pos;
        } else if !hold.armed
            && !hold.aborted
            && let (Some(t0), Some(p0), Some(p_cur)) = (hold.press_started, hold.press_pos, ptr_pos)
        {
            let elapsed_ms = now.duration_since(t0).as_millis();
            if p_cur.distance(p0) > 10.0 && elapsed_ms < 260 {
                hold.aborted = true;
            } else if elapsed_ms >= 260 {
                hold.armed = true;
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(24));
            }
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(hold_id, hold));

    let drag_armed = hold.armed && !config.desktop_clock_locked;
    if !config.desktop_clock_locked {
        let cursor = if drag_armed {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Default
        };
        bg_resp = bg_resp.on_hover_cursor(cursor);
    }
    let hovered = bg_resp.hovered() || drag_armed;

    if matches!(kind, DesktopWidgetKind::Visualizer | DesktopWidgetKind::Lyric) {
        let media = read_shared_widget_media();
        if media.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(24));
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(900));
        }
    }

    match kind {
        DesktopWidgetKind::Clock => render_clock_widget(ui, rect, s, config, &pal, hovered, drag_armed),
        DesktopWidgetKind::Visualizer => {
            render_visualizer_widget(ui, rect, s, config, &pal, hovered, drag_armed);
        }
        DesktopWidgetKind::Calendar => {
            render_calendar_widget(ui, rect, s, config, &pal, hovered, drag_armed);
        }
        DesktopWidgetKind::Controls => {
            render_controls_widget(ui, rect, s, config, &pal, hovered, drag_armed);
        }
        DesktopWidgetKind::Lyric => render_lyric_widget(ui, rect, s, config, &pal, hovered, drag_armed),
    }

    if drag_armed {
        let badge = Rect::from_min_size(
            Pos2::new(rect.right() - 36.0 * s, rect.top() + 8.0 * s),
            Vec2::new(28.0 * s, 12.0 * s),
        );
        ui.painter().rect_filled(badge, CornerRadius::same(6), pal.accent);
        let fg = if pal.is_light {
            Color32::WHITE
        } else {
            Color32::from_rgb(14, 16, 22)
        };
        ui.painter().text(
            badge.center(),
            Align2::CENTER_CENTER,
            "DRAG",
            FontId::monospace(7.5 * s),
            fg,
        );
    } else if hovered && !config.desktop_clock_locked {
        let dot_col =
            Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 150);
        ui.painter().circle_filled(
            Pos2::new(rect.right() - 10.0 * s, rect.top() + 10.0 * s),
            2.2 * s,
            dot_col,
        );
    }

    let mut context_action = None;
    if let Some(mut ctx_st) = open_widget_ctx_state().filter(|st| st.kind == kind) {
        let dt = ui.input(|i| i.unstable_dt).clamp(0.004, 0.05);
        if !config.reduced_motion {
            let disp = 1.0 - ctx_st.spring;
            if disp.abs() > 0.003 || ctx_st.vel.abs() > 0.01 {
                let accel = disp * 340.0 - ctx_st.vel * 17.5;
                ctx_st.vel += accel * dt;
                ctx_st.spring = (ctx_st.spring + ctx_st.vel * dt).clamp(0.65, 1.08);
                update_widget_ctx_spring(ctx_st.spring, ctx_st.vel);
                ui.ctx().request_repaint();
            } else {
                ctx_st.spring = 1.0;
                ctx_st.vel = 0.0;
                update_widget_ctx_spring(1.0, 0.0);
            }
        } else {
            ctx_st.spring = 1.0;
        }
        let sp = ctx_st.spring;
        let avail_w = (full_rect.width() - 6.0).max(200.0);
        let avail_h = (full_rect.height() - 6.0).max(160.0);
        let target_w = 340.0_f32.min(avail_w);
        let is_narrow = target_w < 284.0;
        let natural_h: f32 = if is_narrow { 392.0 } else { 296.0 };
        let target_h = natural_h.min(avail_h);
        let menu_w = target_w * (0.90 + 0.10 * sp);
        let menu_h = target_h * (0.88 + 0.12 * sp);
        let mx = ctx_st.anchor.x.clamp(
            full_rect.left() + 3.0,
            (full_rect.right() - menu_w - 3.0).max(full_rect.left() + 3.0),
        );
        let my = ctx_st.anchor.y.clamp(
            full_rect.top() + 3.0,
            (full_rect.bottom() - menu_h - 3.0).max(full_rect.top() + 3.0),
        );
        let menu_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(menu_w, menu_h));
        let target_menu_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(target_w, target_h));
        let mut close_menu = ui.input(|i| i.key_pressed(egui::Key::Escape));

        let kind_name = match kind {
            DesktopWidgetKind::Clock => "Clock",
            DesktopWidgetKind::Visualizer => "Visualizer",
            DesktopWidgetKind::Calendar => "Calendar",
            DesktopWidgetKind::Controls => "Controls",
            DesktopWidgetKind::Lyric => "Lyric",
        };
        let kind_icon = match kind {
            DesktopWidgetKind::Clock => IconKind::Clock,
            DesktopWidgetKind::Visualizer => IconKind::MusicNote,
            DesktopWidgetKind::Calendar => IconKind::Calendar,
            DesktopWidgetKind::Controls => IconKind::Sliders,
            DesktopWidgetKind::Lyric => IconKind::MusicNote,
        };
        let layout_lbl = match kind {
            DesktopWidgetKind::Clock => config.desktop_clock_layout.label(),
            DesktopWidgetKind::Visualizer => config.widget_visualizer_layout.label(),
            DesktopWidgetKind::Calendar => config.widget_calendar_layout.label(),
            DesktopWidgetKind::Controls => config.widget_controls_layout.label(),
            DesktopWidgetKind::Lyric => config.widget_lyric_layout.label(),
        };
        let cell_bg = if pal.is_light {
            Color32::from_rgba_unmultiplied(20, 24, 34, 14)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 13)
        };
        let cell_hi = if pal.is_light {
            Color32::from_rgba_unmultiplied(20, 24, 34, 24)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 24)
        };
        // Match the active theme surface so context menus visually belong to every theme.
        let menu_bg = Color32::from_rgba_unmultiplied(pal.bg.r(), pal.bg.g(), pal.bg.b(), 250);
        let accent_luma = 0.299 * f32::from(pal.accent.r())
            + 0.587 * f32::from(pal.accent.g())
            + 0.114 * f32::from(pal.accent.b());
        let fg_chip = if accent_luma > 155.0 {
            Color32::from_rgb(12, 14, 18)
        } else {
            Color32::WHITE
        };

        // Foreground Order ensures right-click Bento Grid controls always beat background/widget hitboxes.
        egui::Area::new(ui.scope_id().with(("widget_ctx_bento_area", kind.id_salt())))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_rect.min)
            .show(ui.ctx(), |ui| {
                ui.set_min_size(menu_rect.size());
                ui.set_max_size(menu_rect.size());
                let full = Rect::from_min_size(menu_rect.min, menu_rect.size());
                let p = ui.painter();
                p.rect_filled(
                    full.expand(2.5).translate(Vec2::new(0.0, 3.0)),
                    CornerRadius::same(16),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 96),
                );
                p.rect_filled(full, CornerRadius::same(15), menu_bg);
                p.rect_stroke(
                    full,
                    CornerRadius::same(15),
                    Stroke::new(1.0, pal.border),
                    egui::StrokeKind::Inside,
                );

                let inner = full.shrink(10.0);
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                    ui.set_clip_rect(inner);
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);

                    // Header strip (fixed above scroll area so close button is always reachable)
                    ui.horizontal(|ui| {
                        let (badge_r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                        ui.painter().rect_filled(
                            badge_r,
                            CornerRadius::same(6),
                            Color32::from_rgba_unmultiplied(
                                pal.accent.r(),
                                pal.accent.g(),
                                pal.accent.b(),
                                36,
                            ),
                        );
                        paint_icon(ui.painter(), badge_r.shrink(4.0), kind_icon, pal.accent);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(
                                egui::RichText::new(format!("{kind_name} Widget"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text),
                            );
                            let sub_lbl = if let Some(preset) = config.matching_preset() {
                                preset.name
                            } else {
                                config.widget_theme.label()
                            };
                            ui.label(
                                egui::RichText::new(format!("{sub_lbl} · Quick Bento"))
                                    .size(8.2)
                                    .color(pal.muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (cr, cresp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                            let cresp = cresp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Close menu");
                            if cresp.hovered() {
                                ui.painter().circle_filled(cr.center(), 9.0, cell_hi);
                            }
                            paint_icon(ui.painter(), cr.shrink(5.0), IconKind::Close, pal.muted);
                            if cresp.clicked() {
                                close_menu = true;
                            }
                        });
                    });

                    egui::ScrollArea::vertical()
                        .id_salt(("widget_ctx_scroll", kind.id_salt()))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let row_w = ui.available_width().max(160.0);
                            let col_gap = 6.0;
                            let stacked = row_w < 256.0;
                            let card_w = if stacked {
                                row_w
                            } else {
                                ((row_w - col_gap) * 0.5).max(100.0)
                            };

                            let draw_layout_card =
                                |ui: &mut egui::Ui, cw: f32, act: &mut Option<WidgetContextAction>| {
                                    let (l_card, _) = ui.allocate_exact_size(Vec2::new(cw, 54.0), Sense::hover());
                                    ui.painter().rect_filled(l_card, CornerRadius::same(11), cell_bg);
                                    ui.scope_builder(egui::UiBuilder::new().max_rect(l_card.shrink(8.0)), |ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        ui.label(egui::RichText::new("LAYOUT").size(7.8).strong().color(pal.muted));
                                        let bw = (cw - 16.0).max(60.0);
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new(format!("{layout_lbl}  ↻"))
                                                        .size(9.2)
                                                        .strong()
                                                        .color(pal.text),
                                                )
                                                .truncate()
                                                .fill(cell_hi)
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(7))
                                                .min_size(Vec2::new(bw, 22.0)),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .on_hover_text("Switch widget layout preset")
                                            .clicked()
                                        {
                                            *act = Some(WidgetContextAction::CycleLayout(kind));
                                        }
                                    });
                                };

                            let draw_size_card =
                                |ui: &mut egui::Ui, cw: f32, act: &mut Option<WidgetContextAction>| {
                                    let (r_card, _) = ui.allocate_exact_size(Vec2::new(cw, 54.0), Sense::hover());
                                    ui.painter().rect_filled(r_card, CornerRadius::same(11), cell_bg);
                                    ui.scope_builder(egui::UiBuilder::new().max_rect(r_card.shrink(8.0)), |ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new("SIZE").size(7.8).strong().color(pal.muted));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let bg_on = kind.show_background(config);
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            egui::RichText::new(if bg_on { "Bg" } else { "No Bg" })
                                                                .size(7.8)
                                                                .color(if bg_on { pal.accent } else { pal.muted }),
                                                        )
                                                        .fill(if bg_on { cell_hi } else { Color32::TRANSPARENT })
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(CornerRadius::same(5))
                                                        .min_size(Vec2::new(32.0, 14.0)),
                                                    )
                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                    .on_hover_text("Toggle card background")
                                                    .clicked()
                                                {
                                                    *act = Some(WidgetContextAction::ToggleBackground(kind));
                                                }
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            let btn_w = (((cw - 16.0) - 44.0) * 0.5).clamp(22.0, 36.0);
                                            if ui
                                                .add(
                                                    egui::Button::new(egui::RichText::new("−").size(10.0).color(pal.text))
                                                        .fill(cell_hi)
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(CornerRadius::same(6))
                                                        .min_size(Vec2::new(btn_w, 20.0)),
                                                )
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .on_hover_text("Decrease widget scale (-10%)")
                                                .clicked()
                                            {
                                                *act = Some(WidgetContextAction::ScaleDelta(kind, -0.10));
                                            }
                                            ui.label(
                                                egui::RichText::new(format!("{:.0}%", kind.scale(config) * 100.0))
                                                    .size(9.3)
                                                    .strong()
                                                    .color(pal.text),
                                            );
                                            if ui
                                                .add(
                                                    egui::Button::new(egui::RichText::new("+").size(10.0).color(pal.text))
                                                        .fill(cell_hi)
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(CornerRadius::same(6))
                                                        .min_size(Vec2::new(btn_w, 20.0)),
                                                )
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .on_hover_text("Increase widget scale (+10%)")
                                                .clicked()
                                            {
                                                *act = Some(WidgetContextAction::ScaleDelta(kind, 0.10));
                                            }
                                        });
                                    });
                                };

                            let draw_color_card =
                                |ui: &mut egui::Ui, cw: f32, act: &mut Option<WidgetContextAction>| {
                                    let (c_card, _) = ui.allocate_exact_size(Vec2::new(cw, 56.0), Sense::hover());
                                    ui.painter().rect_filled(c_card, CornerRadius::same(11), cell_bg);
                                    ui.scope_builder(egui::UiBuilder::new().max_rect(c_card.shrink(8.0)), |ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new("COLOR SOURCE").size(7.8).strong().color(pal.muted));
                                            let dot_pos = Pos2::new(ui.available_rect_before_wrap().right() - 5.0, ui.available_rect_before_wrap().center().y);
                                            ui.painter().circle_filled(dot_pos, 3.5, pal.accent);
                                        });
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            let pill_w = ((cw - 16.0 - 6.0) / 3.0).max(24.0);
                                            for (src, lbl, tip) in [
                                                (WidgetColorSource::Settings, "App", "Use Settings accent & surface"),
                                                (WidgetColorSource::Wallpaper, "Wall", "Match OS wallpaper color"),
                                                (WidgetColorSource::MediaPlayer, "Song", "Match playing album color"),
                                            ] {
                                                let on = config.widget_color_source == src;
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            egui::RichText::new(lbl)
                                                                .size(8.4)
                                                                .color(if on { fg_chip } else { pal.muted }),
                                                        )
                                                        .fill(if on { pal.accent } else { cell_hi })
                                                        .stroke(Stroke::NONE)
                                                        .corner_radius(CornerRadius::same(6))
                                                        .min_size(Vec2::new(pill_w, 20.0)),
                                                    )
                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                    .on_hover_text(tip)
                                                    .clicked()
                                                {
                                                    *act = Some(WidgetContextAction::SetColorSource(src));
                                                }
                                            }
                                        });
                                    });
                                };

                            let draw_opts_card =
                                |ui: &mut egui::Ui, cw: f32, act: &mut Option<WidgetContextAction>| {
                                    let (o_card, _) = ui.allocate_exact_size(Vec2::new(cw, 56.0), Sense::hover());
                                    ui.painter().rect_filled(o_card, CornerRadius::same(11), cell_bg);
                                    ui.scope_builder(egui::UiBuilder::new().max_rect(o_card.shrink(8.0)), |ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        ui.label(egui::RichText::new("OPTIONS").size(7.8).strong().color(pal.muted));
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            let pill_w = ((cw - 16.0 - 6.0) / 3.0).max(24.0);
                                            match kind {
                                                DesktopWidgetKind::Clock => {
                                                    for (lbl, active, a, tip) in [
                                                        (if config.clock_24h { "24h" } else { "12h" }, true, WidgetContextAction::ToggleClock24h, "Toggle 24-hour / 12-hour format"),
                                                        ("Date", config.desktop_clock_show_date, WidgetContextAction::ToggleClockDate, "Show/hide date line"),
                                                        ("Sec", config.desktop_clock_show_seconds, WidgetContextAction::ToggleClockSeconds, "Show/hide seconds"),
                                                    ] {
                                                        if ui
                                                            .add(
                                                                egui::Button::new(egui::RichText::new(lbl).size(8.4).color(if active { fg_chip } else { pal.muted }))
                                                                    .fill(if active { pal.accent } else { cell_hi })
                                                                    .stroke(Stroke::NONE)
                                                                    .corner_radius(CornerRadius::same(6))
                                                                    .min_size(Vec2::new(pill_w, 20.0)),
                                                            )
                                                            .on_hover_cursor(CursorIcon::PointingHand)
                                                            .on_hover_text(tip)
                                                            .clicked()
                                                        {
                                                            *act = Some(a);
                                                        }
                                                    }
                                                }
                                                DesktopWidgetKind::Lyric => {
                                                    let al = match config.widget_lyric_text_align {
                                                        WidgetTextAlign::Left => "L",
                                                        WidgetTextAlign::Center => "C",
                                                        WidgetTextAlign::Right => "R",
                                                    };
                                                    if ui
                                                        .add(
                                                            egui::Button::new(egui::RichText::new(format!("Al:{al}")).size(8.2).color(fg_chip))
                                                                .fill(pal.accent)
                                                                .stroke(Stroke::NONE)
                                                                .corner_radius(CornerRadius::same(6))
                                                                .min_size(Vec2::new(pill_w, 20.0)),
                                                        )
                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                        .on_hover_text("Cycle text alignment (Left / Center / Right)")
                                                        .clicked()
                                                    {
                                                        *act = Some(WidgetContextAction::CycleLyricAlign);
                                                    }
                                                    for (lbl, active, a, tip) in [
                                                        ("Rom", config.romaji_lyrics, WidgetContextAction::ToggleLyricRomaji, "Toggle Romaji subtitle"),
                                                        ("Tr", config.translate_lyrics, WidgetContextAction::ToggleLyricTranslate, "Toggle translated subtitle"),
                                                    ] {
                                                        if ui
                                                            .add(
                                                                egui::Button::new(egui::RichText::new(lbl).size(8.4).color(if active { fg_chip } else { pal.muted }))
                                                                    .fill(if active { pal.accent } else { cell_hi })
                                                                    .stroke(Stroke::NONE)
                                                                    .corner_radius(CornerRadius::same(6))
                                                                    .min_size(Vec2::new(pill_w, 20.0)),
                                                            )
                                                            .on_hover_cursor(CursorIcon::PointingHand)
                                                            .on_hover_text(tip)
                                                            .clicked()
                                                        {
                                                            *act = Some(a);
                                                        }
                                                    }
                                                }
                                                DesktopWidgetKind::Calendar => {
                                                    let all_on = config.widget_calendar_show_all_dates;
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                egui::RichText::new(if all_on { "Adjacent Days: On" } else { "Month Only" })
                                                                    .size(8.4)
                                                                    .color(if all_on { fg_chip } else { pal.text }),
                                                            )
                                                            .truncate()
                                                            .fill(if all_on { pal.accent } else { cell_hi })
                                                            .stroke(Stroke::NONE)
                                                            .corner_radius(CornerRadius::same(6))
                                                            .min_size(Vec2::new((cw - 16.0).max(60.0), 20.0)),
                                                        )
                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                        .on_hover_text("Show or hide adjacent month day numbers")
                                                        .clicked()
                                                    {
                                                        *act = Some(WidgetContextAction::ToggleCalendarAllDates);
                                                    }
                                                }
                                                _ => {
                                                    let blur_lbl = if config.widget_blur_enabled {
                                                        "Blur Active"
                                                    } else {
                                                        "Solid Surface"
                                                    };
                                                    ui.label(egui::RichText::new(blur_lbl).size(8.8).color(pal.muted));
                                                }
                                            }
                                        });
                                    });
                                };

                            if stacked {
                                draw_layout_card(ui, card_w, &mut context_action);
                                draw_size_card(ui, card_w, &mut context_action);
                                draw_color_card(ui, card_w, &mut context_action);
                                draw_opts_card(ui, card_w, &mut context_action);
                            } else {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = col_gap;
                                    draw_layout_card(ui, card_w, &mut context_action);
                                    draw_size_card(ui, card_w, &mut context_action);
                                });
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = col_gap;
                                    draw_color_card(ui, card_w, &mut context_action);
                                    draw_opts_card(ui, card_w, &mut context_action);
                                });
                            }

                            // Bento Row 3: Active Widgets Bar (responsive proportional 5 chips)
                            let (w_card, _) = ui.allocate_exact_size(Vec2::new(row_w, 52.0), Sense::hover());
                            ui.painter().rect_filled(w_card, CornerRadius::same(11), cell_bg);
                            ui.scope_builder(egui::UiBuilder::new().max_rect(w_card.shrink(8.0)), |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.label(egui::RichText::new("DESKTOP WIDGETS").size(7.8).strong().color(pal.muted));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    let chip_w = ((row_w - 16.0 - 12.0) / 5.0).max(26.0);
                                    for (k, short, tip) in [
                                        (DesktopWidgetKind::Clock, "Clock", "Show/hide Clock widget"),
                                        (DesktopWidgetKind::Visualizer, "Vis", "Show/hide Audio Visualizer widget"),
                                        (DesktopWidgetKind::Calendar, "Cal", "Show/hide Calendar widget"),
                                        (DesktopWidgetKind::Controls, "Ctrl", "Show/hide System Controls widget"),
                                        (DesktopWidgetKind::Lyric, "Lyric", "Show/hide Lyric widget"),
                                    ] {
                                        let on = k.is_enabled(config);
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new(short)
                                                        .size(8.4)
                                                        .color(if on { fg_chip } else { pal.muted }),
                                                )
                                                .fill(if on { pal.accent } else { cell_hi })
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(6))
                                                .min_size(Vec2::new(chip_w, 19.0)),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .on_hover_text(tip)
                                            .clicked()
                                        {
                                            context_action = Some(WidgetContextAction::ToggleWidget(k));
                                        }
                                    }
                                });
                            });

                            // Footer Action Split: [Lock Position] + [Remove Widget]
                            let lock_lbl = if config.desktop_clock_locked {
                                "Unlock Position"
                            } else {
                                "Lock Position"
                            };
                            let act_w = if stacked {
                                row_w
                            } else {
                                ((row_w - col_gap) * 0.5).max(80.0)
                            };
                            let draw_footer = |ui: &mut egui::Ui, act: &mut Option<WidgetContextAction>, close: &mut bool| {
                                if ui
                                    .add(
                                        egui::Button::new(egui::RichText::new(lock_lbl).size(9.2).strong().color(pal.text))
                                            .fill(cell_bg)
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(9))
                                            .min_size(Vec2::new(act_w, 26.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Toggle dragging lock across desktop widgets")
                                    .clicked()
                                {
                                    *act = Some(WidgetContextAction::ToggleLock);
                                    *close = true;
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new("Remove Widget")
                                                .size(9.2)
                                                .strong()
                                                .color(Color32::from_rgb(245, 108, 114)),
                                        )
                                        .fill(Color32::from_rgba_unmultiplied(245, 108, 114, 24))
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(9))
                                        .min_size(Vec2::new(act_w, 26.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("Hide this widget from the desktop")
                                    .clicked()
                                {
                                    *act = Some(WidgetContextAction::RemoveWidget(kind));
                                    *close = true;
                                }
                            };
                            if stacked {
                                draw_footer(ui, &mut context_action, &mut close_menu);
                            } else {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = col_gap;
                                    draw_footer(ui, &mut context_action, &mut close_menu);
                                });
                            }
                        });
                });
            });

        let clicked_outside = ui.input(|i| i.pointer.any_click())
            && context_action.is_none()
            && !bg_resp.secondary_clicked()
            && ui
                .input(|i| i.pointer.interact_pos())
                .is_none_or(|pos| !target_menu_rect.expand(6.0).contains(pos));
        if close_menu || clicked_outside {
            set_open_widget_ctx_at(None, Pos2::ZERO);
        }
    }

    DesktopClockOutput {
        drag_delta: (drag_armed && bg_resp.dragged()).then(|| bg_resp.drag_delta()),
        drag_stopped: emit_drag_stopped || (drag_armed && bg_resp.drag_stopped()),
        context_action,
    }
}

/// Legacy single-clock entry point (kept for unit test compatibility).
#[allow(dead_code)]
pub fn render_desktop_clock_ui(ui: &mut egui::Ui, config: &Config) -> DesktopClockOutput {
    render_single_widget_ui(ui, config, DesktopWidgetKind::Clock)
}

fn render_clock_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    s: f32,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
    drag_armed: bool,
) {
    let now_utc = chrono::Utc::now();
    let (time_str, date_str, tz_label) = format_clock_with_date(
        now_utc,
        &config.clock_timezone,
        config.clock_24h,
        config.desktop_clock_show_seconds,
    );
    let show_tz = !config.clock_timezone.eq_ignore_ascii_case("local") && !tz_label.is_empty();
    let date_line = format_styled_date(
        config.desktop_clock_date_style,
        &date_str,
        &tz_label,
        show_tz,
    );
    let custom_text = config.desktop_clock_custom_text.trim();
    let has_custom = !custom_text.is_empty();
    if has_custom {
        crate::ui::fonts::ensure_fallback_fonts_for_text(ui.ctx(), custom_text);
    }
    let custom_font = crate::ui::fonts::resolve_custom_font_id(
        ui.ctx(),
        &config.desktop_clock_custom_font,
        10.5 * s,
    );
    let [cr, cg, cb] = config.desktop_clock_custom_color;
    let custom_color = Color32::from_rgb(cr, cg, cb);
    let custom_shift_up = if has_custom { 7.0 * s } else { 0.0 };

    let radius = CornerRadius::same(match config.desktop_clock_layout {
        DesktopClockLayout::CompactPill => (rect.height() * 0.5).round().clamp(10.0, 28.0) as u8,
        _ => (18.0 * s).round().clamp(10.0, 26.0) as u8,
    });
    let p = ui.painter();
    paint_widget_surface(
        p,
        rect,
        radius,
        config,
        pal,
        DesktopWidgetKind::Clock.show_background(config),
        hovered,
        drag_armed,
    );

    match config.desktop_clock_layout {
        DesktopClockLayout::Minimal => {
            let time_y = if config.desktop_clock_show_date {
                rect.center().y - 9.0 * s - custom_shift_up
            } else {
                rect.center().y - custom_shift_up
            };
            p.text(
                Pos2::new(rect.center().x, time_y),
                Align2::CENTER_CENTER,
                &time_str,
                FontId::monospace(34.0 * s),
                pal.text,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(rect.center().x, rect.center().y + 20.0 * s - custom_shift_up),
                    Align2::CENTER_CENTER,
                    &date_line,
                    FontId::proportional(11.5 * s),
                    pal.muted,
                );
            }
        }
        DesktopClockLayout::Stacked => {
            let local = chrono::Local::now();
            let (hh_num, ampm) = if config.clock_24h {
                (local.hour(), None)
            } else {
                let h = local.hour();
                let (h12, suf) = if h == 0 {
                    (12, "AM")
                } else if h < 12 {
                    (h, "AM")
                } else if h == 12 {
                    (12, "PM")
                } else {
                    (h - 12, "PM")
                };
                (h12, Some(suf))
            };
            let hh = format!("{hh_num:02}");
            let mm = format!("{:02}", local.minute());
            let top_offset = if config.desktop_clock_show_date {
                -10.0 * s
            } else {
                0.0
            };
            p.text(
                Pos2::new(rect.center().x, rect.center().y - 24.0 * s + top_offset),
                Align2::CENTER_CENTER,
                &hh,
                FontId::monospace(42.0 * s),
                pal.text,
            );
            p.text(
                Pos2::new(rect.center().x, rect.center().y + 18.0 * s + top_offset),
                Align2::CENTER_CENTER,
                &mm,
                FontId::monospace(42.0 * s),
                pal.accent,
            );
            if let Some(suf) = ampm {
                p.text(
                    Pos2::new(rect.right() - 16.0 * s, rect.top() + 20.0 * s),
                    Align2::RIGHT_CENTER,
                    suf,
                    FontId::proportional(10.5 * s),
                    pal.muted,
                );
            }
            if config.desktop_clock_show_seconds {
                p.text(
                    Pos2::new(
                        rect.right() - 16.0 * s,
                        rect.center().y + 18.0 * s + top_offset,
                    ),
                    Align2::RIGHT_CENTER,
                    format!("{:02}", local.second()),
                    FontId::monospace(12.0 * s),
                    pal.muted,
                );
            }
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(rect.center().x, rect.bottom() - 18.0 * s),
                    Align2::CENTER_CENTER,
                    &date_line,
                    FontId::proportional(11.0 * s),
                    pal.muted,
                );
            }
        }
        DesktopClockLayout::SplitCard => {
            let inner = rect.shrink2(Vec2::new(16.0 * s, 10.0 * s));
            let split_x = inner.left() + inner.width() * 0.57;
            p.text(
                Pos2::new(
                    inner.left() + (split_x - inner.left()) * 0.5 - 4.0 * s,
                    inner.center().y,
                ),
                Align2::CENTER_CENTER,
                &time_str,
                FontId::monospace(30.0 * s),
                pal.text,
            );
            p.rect_filled(
                Rect::from_center_size(
                    Pos2::new(split_x, inner.center().y),
                    Vec2::new(2.0 * s, inner.height() * 0.62),
                ),
                CornerRadius::same(1),
                pal.accent,
            );
            let right_cx = split_x + 12.0 * s;
            let weekday = chrono::Local::now().format("%A").to_string();
            p.text(
                Pos2::new(right_cx, inner.center().y - 10.0 * s),
                Align2::LEFT_CENTER,
                &weekday,
                FontId::proportional(12.5 * s),
                pal.accent,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(right_cx, inner.center().y + 10.0 * s),
                    Align2::LEFT_CENTER,
                    &date_line,
                    FontId::proportional(10.5 * s),
                    pal.muted,
                );
            }
        }
        DesktopClockLayout::Editorial => {
            let weekday = chrono::Local::now()
                .format("%A")
                .to_string()
                .to_ascii_uppercase();
            p.text(
                Pos2::new(rect.center().x, rect.top() + 20.0 * s),
                Align2::CENTER_CENTER,
                &weekday,
                FontId::proportional(10.5 * s),
                pal.accent,
            );
            let time_y = if config.desktop_clock_show_date {
                rect.center().y + 2.0 * s
            } else {
                rect.center().y + 8.0 * s
            };
            p.text(
                Pos2::new(rect.center().x, time_y),
                Align2::CENTER_CENTER,
                &time_str,
                FontId::monospace(32.0 * s),
                pal.text,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(rect.center().x, rect.bottom() - 16.0 * s),
                    Align2::CENTER_CENTER,
                    &date_line,
                    FontId::proportional(11.0 * s),
                    pal.muted,
                );
            }
        }
        DesktopClockLayout::CompactPill => {
            let inner = rect.shrink2(Vec2::new(14.0 * s, 6.0 * s));
            let icon_sz = 15.0 * s;
            paint_icon(
                p,
                Rect::from_center_size(
                    Pos2::new(inner.left() + icon_sz * 0.5, inner.center().y),
                    Vec2::splat(icon_sz),
                ),
                IconKind::Clock,
                pal.accent,
            );
            let tx = inner.left() + icon_sz + 8.0 * s;
            p.text(
                Pos2::new(tx, inner.center().y),
                Align2::LEFT_CENTER,
                &time_str,
                FontId::monospace(18.0 * s),
                pal.text,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(inner.right(), inner.center().y),
                    Align2::RIGHT_CENTER,
                    &date_line,
                    FontId::proportional(11.0 * s),
                    pal.muted,
                );
            }
        }
        DesktopClockLayout::DateFocus => {
            let local = chrono::Local::now();
            let day_num = local.format("%d").to_string();
            let month_wk = local.format("%B · %A").to_string();
            let inner = rect.shrink2(Vec2::new(16.0 * s, 12.0 * s));
            p.text(
                Pos2::new(inner.left(), inner.center().y - 4.0 * s),
                Align2::LEFT_CENTER,
                &day_num,
                FontId::monospace(44.0 * s),
                pal.accent,
            );
            let rx = inner.left() + 66.0 * s;
            p.text(
                Pos2::new(rx, inner.center().y - 16.0 * s),
                Align2::LEFT_CENTER,
                &month_wk,
                FontId::proportional(12.5 * s),
                pal.text,
            );
            p.text(
                Pos2::new(rx, inner.center().y + 4.0 * s),
                Align2::LEFT_CENTER,
                &date_line,
                FontId::proportional(10.5 * s),
                pal.muted,
            );
            p.text(
                Pos2::new(rx, inner.center().y + 22.0 * s),
                Align2::LEFT_CENTER,
                &time_str,
                FontId::monospace(13.0 * s),
                pal.text,
            );
        }
        DesktopClockLayout::GlassBanner => {
            let inner = rect.shrink2(Vec2::new(18.0 * s, 10.0 * s));
            p.text(
                Pos2::new(inner.left(), inner.center().y),
                Align2::LEFT_CENTER,
                &time_str,
                FontId::monospace(28.0 * s),
                pal.text,
            );
            p.text(
                Pos2::new(inner.right(), inner.center().y - 8.0 * s),
                Align2::RIGHT_CENTER,
                chrono::Local::now().format("%A").to_string(),
                FontId::proportional(12.0 * s),
                pal.accent,
            );
            p.text(
                Pos2::new(inner.right(), inner.center().y + 10.0 * s),
                Align2::RIGHT_CENTER,
                &date_line,
                FontId::proportional(10.5 * s),
                pal.muted,
            );
        }
        DesktopClockLayout::VerticalBadge => {
            let local = chrono::Local::now();
            let wk = local.format("%a").to_string().to_ascii_uppercase();
            let badge_rect = Rect::from_center_size(
                Pos2::new(rect.center().x, rect.top() + 24.0 * s),
                Vec2::new(56.0 * s, 20.0 * s),
            );
            p.rect_filled(badge_rect, CornerRadius::same(10), pal.accent);
            p.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                wk,
                FontId::proportional(10.5 * s),
                if pal.is_light {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(14, 16, 22)
                },
            );
            p.text(
                Pos2::new(rect.center().x, rect.center().y - 4.0 * s),
                Align2::CENTER_CENTER,
                local.format("%d").to_string(),
                FontId::monospace(46.0 * s),
                pal.text,
            );
            p.text(
                Pos2::new(rect.center().x, rect.bottom() - 30.0 * s),
                Align2::CENTER_CENTER,
                &time_str,
                FontId::monospace(14.0 * s),
                pal.muted,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(rect.center().x, rect.bottom() - 14.0 * s - custom_shift_up),
                    Align2::CENTER_CENTER,
                    &date_line,
                    FontId::proportional(9.5 * s),
                    pal.muted,
                );
            }
        }
    }
    if has_custom {
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 11.0 * s),
            Align2::CENTER_CENTER,
            custom_text,
            custom_font,
            custom_color,
        );
    }
}

#[derive(Clone)]
struct VisualizerEngineState {
    levels: [f32; 24],
    peaks: [f32; 24],
    peak_hold: [f32; 24],
    fade: f32,
    bass: f32,
    bass_avg: f32,
    last_time: f64,
}

impl Default for VisualizerEngineState {
    fn default() -> Self {
        Self {
            levels: [0.0; 24],
            peaks: [0.0; 24],
            peak_hold: [0.0; 24],
            fade: 0.0,
            bass: 0.0,
            bass_avg: 0.0,
            last_time: 0.0,
        }
    }
}

fn step_visualizer_engine(
    ctx: &egui::Context,
    media: &SharedWidgetMedia,
) -> VisualizerEngineState {
    let id = egui::Id::unique("liebert_visualizer_engine_state");
    let mut eng: VisualizerEngineState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let now_sec = ctx.input(|i| i.time);
    let dt = if eng.last_time <= 0.0 {
        0.016
    } else {
        ((now_sec - eng.last_time) as f32).clamp(0.001, 0.1)
    };
    eng.last_time = now_sec;

    let playing = media.playing && media.active;
    eng.fade += ((if playing { 1.0 } else { 0.0 }) - eng.fade)
        * (dt * if playing { 4.5 } else { 1.8 }).min(1.0);

    // Deterministic song-seeded harmonic spectrum locked to actual interpolated playback position_ms
    let mut seed: u64 = 0x517c_c1b7_2722_0a95;
    for b in media.title.bytes().chain(media.artist.bytes()) {
        seed = seed.wrapping_mul(1_099_511_628_211) ^ (b as u64);
    }
    let pos_sec = media.effective_position_ms() as f32 / 1000.0;
    let bpm_hz = 1.85 + ((seed % 7) as f32) * 0.12;
    let beat_wave = ((pos_sec * std::f32::consts::TAU * bpm_hz).sin() * 0.5 + 0.5).powf(2.2);

    let mut bass_now = 0.0_f32;
    for i in 0..24 {
        let target = if playing {
            let fi = i as f32;
            let band_weight = 1.0 - (fi / 24.0) * 0.35;
            let f1 = 2.4 + (fi * 0.43) + ((seed.wrapping_add(i as u64) % 5) as f32) * 0.25;
            let f2 = 4.9 + (fi * 0.71);
            let w1 = (pos_sec * f1 + fi * 0.61).sin() * 0.5 + 0.5;
            let w2 = (pos_sec * f2 + (seed as f32 * 0.01)).cos() * 0.5 + 0.5;
            let sub_beat = if i < 6 { beat_wave * 0.45 } else { beat_wave * 0.18 };
            ((w1 * 0.55 + w2 * 0.30 + sub_beat) * band_weight * eng.fade).clamp(0.04, 1.0)
        } else {
            0.0
        };
        let level = eng.levels[i];
        let rate = if target > level { 18.0 } else { 5.0 };
        eng.levels[i] = level + (target - level) * (dt * rate).min(1.0);
        if eng.levels[i] >= eng.peaks[i] {
            eng.peaks[i] = eng.levels[i];
            eng.peak_hold[i] = 0.35;
        } else if eng.peak_hold[i] > 0.0 {
            eng.peak_hold[i] -= dt;
        } else {
            eng.peaks[i] = (eng.peaks[i] - dt * 0.45).max(eng.levels[i]);
        }
        if i < 4 {
            bass_now += target * 0.25;
        }
    }

    eng.bass_avg += (bass_now - eng.bass_avg) * (dt * 1.5).min(1.0);
    if bass_now > eng.bass_avg * 1.25 + 0.04 && bass_now > 0.25 {
        eng.bass = (eng.bass + (bass_now - eng.bass_avg) * 2.5).min(1.0);
    }
    eng.bass *= (-dt * 5.0).exp();

    ctx.data_mut(|d| d.insert_temp(id, eng.clone()));
    eng
}

fn load_shared_cover_texture(
    ctx: &egui::Context,
    salt: &str,
    media: &SharedWidgetMedia,
) -> Option<egui::TextureId> {
    let (w, h, rgba) = media.cover_rgba.as_ref()?;
    if *w == 0 || *h == 0 || rgba.len() != (*w as usize * *h as usize * 4) {
        return None;
    }
    let key_id = egui::Id::unique("liebert_cover_key").with(salt);
    let tex_id = egui::Id::unique("liebert_cover_tex").with(salt);
    let prev_key: Option<String> = ctx.data(|d| d.get_temp(key_id));
    let prev_tex: Option<egui::TextureHandle> = ctx.data(|d| d.get_temp(tex_id));
    if prev_key.as_deref() == Some(media.cover_key.as_str())
        && let Some(tex) = prev_tex
    {
        return Some(tex.id());
    }
    let img = egui::ColorImage::from_rgba_unmultiplied([*w as usize, *h as usize], rgba);
    let tex = ctx.load_texture(format!("{salt}_cover"), img, egui::TextureOptions::LINEAR);
    let id = tex.id();
    ctx.data_mut(|d| {
        d.insert_temp(key_id, media.cover_key.clone());
        d.insert_temp(tex_id, tex);
    });
    Some(id)
}

fn render_visualizer_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    s: f32,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
    drag_armed: bool,
) {
    let radius = CornerRadius::same(match config.widget_visualizer_layout {
        WidgetVisualizerLayout::MinimalPill => (rect.height() * 0.5).round().clamp(10.0, 26.0) as u8,
        WidgetVisualizerLayout::RingCover => (rect.height() * 0.5).round().clamp(24.0, 88.0) as u8,
        _ => (18.0 * s).round().clamp(10.0, 26.0) as u8,
    });
    let media = read_shared_widget_media();
    if !media.title.is_empty() {
        crate::ui::fonts::ensure_fallback_fonts_for_text(ui.ctx(), &media.title);
    }
    let eng = step_visualizer_engine(ui.ctx(), &media);
    let is_playing = media.playing && media.active;
    let accent = match config.widget_color_source {
        WidgetColorSource::Wallpaper | WidgetColorSource::Settings => pal.accent,
        WidgetColorSource::MediaPlayer => media
            .album_color
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .unwrap_or(pal.accent),
    };
    let cover_tex = if config.widget_visualizer_layout == WidgetVisualizerLayout::RingCover {
        load_shared_cover_texture(ui.ctx(), "widget_vis_ring", &media)
    } else {
        None
    };

    let p = ui.painter();
    paint_widget_surface(
        p,
        rect,
        radius,
        config,
        pal,
        DesktopWidgetKind::Visualizer.show_background(config),
        hovered,
        drag_armed,
    );
    let inner = rect.shrink2(Vec2::new(14.0 * s, 10.0 * s));

    match config.widget_visualizer_layout {
        WidgetVisualizerLayout::BarsClassic => {
            // Minimalist status dot + pill badge header
            let hdr_r = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 16.0 * s));
            p.circle_filled(
                Pos2::new(hdr_r.left() + 4.0 * s, hdr_r.center().y),
                2.5 * s,
                if is_playing { accent } else { pal.muted },
            );
            let header = if media.active && !media.title.is_empty() {
                media.title.chars().take(26).collect::<String>()
            } else {
                "Idle Spectrum".to_owned()
            };
            p.text(
                Pos2::new(hdr_r.left() + 12.0 * s, hdr_r.center().y),
                Align2::LEFT_CENTER,
                header,
                FontId::proportional(9.8 * s),
                if is_playing { pal.text } else { pal.muted },
            );
            p.text(
                Pos2::new(hdr_r.right(), hdr_r.center().y),
                Align2::RIGHT_CENTER,
                if is_playing { "LIVE" } else { "PAUSED" },
                FontId::monospace(8.2 * s),
                if is_playing { accent } else { pal.muted },
            );
            let bars = 22usize;
            let area = Rect::from_min_max(
                Pos2::new(inner.left(), inner.top() + 21.0 * s),
                inner.max,
            );
            let step = area.width() / bars as f32;
            let bw = (step * 0.56).max(3.0 * s);
            let bar_r = CornerRadius::same((bw * 0.5).round().max(1.0) as u8);
            for i in 0..bars {
                let amp = eng.levels[i % 24].clamp(0.10, 1.0);
                let peak = eng.peaks[i % 24].clamp(amp, 1.0);
                let bh = area.height() * amp;
                let bx = area.left() + (i as f32 + 0.5) * step;
                let bar_rect = Rect::from_min_max(
                    Pos2::new(bx - bw * 0.5, area.bottom() - bh),
                    Pos2::new(bx + bw * 0.5, area.bottom()),
                );
                let col = if !is_playing && eng.fade < 0.05 {
                    pal.well
                } else {
                    let a = (155.0 + 100.0 * amp).round() as u8;
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), a)
                };
                p.rect_filled(bar_rect, bar_r, col);
                if eng.fade > 0.05 {
                    let py = area.bottom() - area.height() * peak;
                    p.circle_filled(Pos2::new(bx, py - 1.5 * s), (bw * 0.38).max(1.2), pal.text);
                }
            }
        }
        WidgetVisualizerLayout::MirrorWave => {
            let bars = 22usize;
            let step = inner.width() / bars as f32;
            let bw = (step * 0.55).max(2.5 * s);
            for i in 0..bars {
                let amp = eng.levels[i].clamp(0.08, 0.96);
                let bh = inner.height() * amp;
                let bx = inner.left() + (i as f32 + 0.5) * step;
                let bar_rect =
                    Rect::from_center_size(Pos2::new(bx, inner.center().y), Vec2::new(bw, bh));
                p.rect_filled(
                    bar_rect,
                    CornerRadius::same(2),
                    if is_playing || eng.fade > 0.05 { accent } else { pal.well },
                );
            }
        }
        WidgetVisualizerLayout::OrbitalPulse => {
            let c = rect.center();
            let max_r = (rect.width().min(rect.height()) * 0.36).max(18.0);
            if is_playing || eng.fade > 0.05 {
                let t = ui.input(|i| i.time) as f32;
                for ring in 0..3 {
                    let pulse = ((t * 1.4 + ring as f32 * 0.33 + eng.bass * 0.25) % 1.0).clamp(0.0, 1.0);
                    let r = max_r * (0.32 + pulse * 0.68);
                    let alpha = ((1.0 - pulse) * 185.0 * eng.fade).round() as u8;
                    p.circle_stroke(
                        c,
                        r,
                        Stroke::new(
                            2.0 * s,
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha),
                        ),
                    );
                }
                let beat = 8.0 * s + eng.bass * 7.0 * s;
                p.circle_filled(c, beat, accent);
            } else {
                p.circle_stroke(c, max_r * 0.6, Stroke::new(1.5 * s, pal.well));
                p.circle_filled(c, 6.0 * s, pal.muted);
            }
        }
        WidgetVisualizerLayout::MinimalPill => {
            let bars = 12usize;
            let wave_w = inner.width() * 0.60;
            let step = wave_w / bars as f32;
            let bw = (step * 0.55).max(2.5 * s);
            for i in 0..bars {
                let amp = eng.levels[i * 2].clamp(0.14, 1.0);
                let bh = inner.height() * amp;
                let bx = inner.left() + (i as f32 + 0.5) * step;
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(bx, inner.center().y), Vec2::new(bw, bh)),
                    CornerRadius::same(2),
                    if is_playing || eng.fade > 0.05 { accent } else { pal.well },
                );
            }
            p.text(
                Pos2::new(inner.right(), inner.center().y),
                Align2::RIGHT_CENTER,
                if is_playing { "LIVE" } else { "IDLE" },
                FontId::monospace(10.5 * s),
                if is_playing { pal.text } else { pal.muted },
            );
        }
        WidgetVisualizerLayout::AuroraWave => {
            // end4-pC Aurora-inspired layered smooth ribbon waves
            let pts_count = 24usize;
            let base_y = inner.bottom() - 4.0 * s;
            let max_h = inner.height() * 0.78;
            for layer in 0..2 {
                let mut pts = Vec::with_capacity(pts_count + 2);
                for (i, &lv) in eng.levels.iter().enumerate().take(pts_count) {
                    let x = inner.left() + (i as f32 / (pts_count - 1) as f32) * inner.width();
                    let h = (lv * max_h * if layer == 0 { 1.0 } else { 0.68 }).max(3.0 * s);
                    pts.push(Pos2::new(x, base_y - h));
                }
                let wave_col = if layer == 0 {
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 160)
                } else {
                    Color32::from_rgba_unmultiplied(pal.text.r(), pal.text.g(), pal.text.b(), 110)
                };
                p.add(egui::Shape::line(pts, Stroke::new(2.5 * s, wave_col)));
            }
            if media.active && !media.title.is_empty() {
                let short: String = media.title.chars().take(24).collect();
                p.text(
                    Pos2::new(inner.left(), inner.top() + 7.0 * s),
                    Align2::LEFT_CENTER,
                    short,
                    FontId::proportional(9.5 * s),
                    pal.muted,
                );
            }
        }
        WidgetVisualizerLayout::RingCover => {
            // end4-pC Ring-inspired radial bars around center album art
            let c = rect.center();
            let art_r = (rect.width().min(rect.height()) * 0.25).max(20.0);
            let outer_r = (rect.width().min(rect.height()) * 0.45).max(34.0);
            let bars = 32usize;
            for i in 0..bars {
                let angle = (i as f32 / bars as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let lv = eng.levels[i % 24].clamp(0.08, 1.0);
                let r0 = art_r + 3.0 * s;
                let r1 = r0 + (outer_r - r0) * (0.18 + lv * 0.82);
                let p0 = Pos2::new(c.x + angle.cos() * r0, c.y + angle.sin() * r0);
                let p1 = Pos2::new(c.x + angle.cos() * r1, c.y + angle.sin() * r1);
                let col = if is_playing || eng.fade > 0.05 { accent } else { pal.well };
                p.line_segment([p0, p1], Stroke::new(2.6 * s, col));
            }
            let art_rect = Rect::from_center_size(c, Vec2::splat(art_r * 2.0));
            if let Some(tid) = cover_tex {
                p.image(
                    tid,
                    art_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                p.circle_stroke(c, art_r, Stroke::new(1.5 * s, accent));
            } else {
                p.circle_filled(c, art_r, pal.well);
                paint_icon(
                    p,
                    Rect::from_center_size(c, Vec2::splat(art_r * 0.9)),
                    IconKind::MusicNote,
                    accent,
                );
            }
        }
    }
}

fn render_calendar_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    s: f32,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
    drag_armed: bool,
) {
    let radius = CornerRadius::same((18.0 * s).round().clamp(10.0, 26.0) as u8);
    paint_widget_surface(
        ui.painter(),
        rect,
        radius,
        config,
        pal,
        DesktopWidgetKind::Calendar.show_background(config),
        hovered,
        drag_armed,
    );
    let inner = rect.shrink2(Vec2::new(14.0 * s, 10.0 * s));
    let today = chrono::Local::now().date_naive();

    let shift_id = egui::Id::unique("liebert_widget_calendar_month_shift");
    let mut month_shift: i32 = ui.ctx().data(|d| d.get_temp(shift_id)).unwrap_or(0);
    let viewing_date = if month_shift == 0 {
        today
    } else {
        let total_months = today.year() * 12 + (today.month() as i32 - 1) + month_shift;
        let y = total_months.div_euclid(12);
        let m = (total_months.rem_euclid(12) + 1) as u32;
        NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(today)
    };

    match config.widget_calendar_layout {
        WidgetCalendarLayout::TodaySplit => {
            let p = ui.painter();
            p.text(
                Pos2::new(inner.left(), inner.center().y - 14.0 * s),
                Align2::LEFT_CENTER,
                today.format("%a").to_string().to_ascii_uppercase(),
                FontId::proportional(11.0 * s),
                pal.accent,
            );
            p.text(
                Pos2::new(inner.left(), inner.center().y + 12.0 * s),
                Align2::LEFT_CENTER,
                today.format("%d").to_string(),
                FontId::monospace(34.0 * s),
                pal.text,
            );
            let split_x = inner.left() + 62.0 * s;
            p.rect_filled(
                Rect::from_center_size(
                    Pos2::new(split_x, inner.center().y),
                    Vec2::new(1.5 * s, inner.height() * 0.72),
                ),
                CornerRadius::same(1),
                pal.well,
            );
            let rx = split_x + 12.0 * s;
            p.text(
                Pos2::new(rx, inner.center().y - 12.0 * s),
                Align2::LEFT_CENTER,
                today.format("%B %Y").to_string(),
                FontId::proportional(12.0 * s),
                pal.text,
            );
            p.text(
                Pos2::new(rx, inner.center().y + 10.0 * s),
                Align2::LEFT_CENTER,
                format!("Day {} of year", today.ordinal()),
                FontId::proportional(10.5 * s),
                pal.muted,
            );
        }
        WidgetCalendarLayout::MonthGrid => {
            // end4-pC CalendarWidget header: <  Month Year  >
            let hdr_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 18.0 * s));
            let prev_rect = Rect::from_min_size(hdr_rect.min, Vec2::splat(18.0 * s));
            let next_rect = Rect::from_min_size(
                Pos2::new(hdr_rect.right() - 18.0 * s, hdr_rect.top()),
                Vec2::splat(18.0 * s),
            );
            let title_rect = Rect::from_min_max(
                Pos2::new(prev_rect.right() + 2.0, hdr_rect.top()),
                Pos2::new(next_rect.left() - 2.0, hdr_rect.bottom()),
            );
            let prev_r = ui
                .interact(prev_rect, ui.scope_id().with("cal_prev"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Previous month");
            let next_r = ui
                .interact(next_rect, ui.scope_id().with("cal_next"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Next month");
            let title_r = ui
                .interact(title_rect, ui.scope_id().with("cal_today"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Jump back to current month");
            if prev_r.clicked() {
                month_shift -= 1;
                ui.ctx().data_mut(|d| d.insert_temp(shift_id, month_shift));
            }
            if next_r.clicked() {
                month_shift += 1;
                ui.ctx().data_mut(|d| d.insert_temp(shift_id, month_shift));
            }
            if title_r.clicked() {
                month_shift = 0;
                ui.ctx().data_mut(|d| d.insert_temp(shift_id, month_shift));
            }
            let p = ui.painter();
            if prev_r.hovered() {
                p.rect_filled(prev_rect, CornerRadius::same(5), pal.well);
            }
            if next_r.hovered() {
                p.rect_filled(next_rect, CornerRadius::same(5), pal.well);
            }
            p.text(prev_rect.center(), Align2::CENTER_CENTER, "<", FontId::monospace(11.0 * s), pal.muted);
            p.text(next_rect.center(), Align2::CENTER_CENTER, ">", FontId::monospace(11.0 * s), pal.muted);
            p.text(
                title_rect.center(),
                Align2::CENTER_CENTER,
                viewing_date.format("%B %Y").to_string(),
                FontId::proportional(12.0 * s),
                if month_shift == 0 { pal.text } else { pal.accent },
            );
            const HEADERS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
            let col_w = inner.width() / 7.0;
            let top_y = inner.top() + 28.0 * s;
            for (c, h) in HEADERS.iter().enumerate() {
                p.text(
                    Pos2::new(inner.left() + (c as f32 + 0.5) * col_w, top_y),
                    Align2::CENTER_CENTER,
                    *h,
                    FontId::proportional(9.5 * s),
                    pal.muted,
                );
            }
            let first =
                NaiveDate::from_ymd_opt(viewing_date.year(), viewing_date.month(), 1).unwrap_or(today);
            let start_col = first.weekday().num_days_from_monday() as i64;
            let days_in_month = days_in_month_of(viewing_date.year(), viewing_date.month()) as i64;
            let row_h = ((inner.bottom() - top_y - 14.0 * s) / 6.0).max(16.0 * s);

            for cell_idx in 0..42i64 {
                let day_offset = cell_idx - start_col;
                let in_month = day_offset >= 0 && day_offset < days_in_month;
                if !in_month && !config.widget_calendar_show_all_dates {
                    continue;
                }
                let cell_date = first + chrono::Duration::days(day_offset);
                let col = (cell_idx % 7) as f32;
                let row = (cell_idx / 7) as f32;
                let cx = inner.left() + (col + 0.5) * col_w;
                let cy = top_y + 16.0 * s + (row + 0.5) * row_h;
                let is_today = cell_date == today;
                if is_today {
                    p.circle_filled(Pos2::new(cx, cy), (row_h * 0.44).min(10.0 * s), pal.accent);
                }
                let fg = if is_today {
                    if pal.is_light {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(14, 16, 22)
                    }
                } else if in_month {
                    pal.text
                } else {
                    Color32::from_rgba_unmultiplied(pal.muted.r(), pal.muted.g(), pal.muted.b(), 85)
                };
                p.text(
                    Pos2::new(cx, cy),
                    Align2::CENTER_CENTER,
                    cell_date.day().to_string(),
                    FontId::monospace(9.5 * s),
                    fg,
                );
            }
        }
        WidgetCalendarLayout::AgendaCompact => {
            let p = ui.painter();
            p.text(
                Pos2::new(inner.left(), inner.top() + 10.0 * s),
                Align2::LEFT_CENTER,
                today.format("%A, %d %b").to_string(),
                FontId::proportional(12.0 * s),
                pal.accent,
            );
            for (i, label) in ["Calendar Sync Ready", "Focus & Daily Tasks", "Top-Center HUD Active"]
                .iter()
                .enumerate()
            {
                let ry = inner.top() + 34.0 * s + (i as f32) * 24.0 * s;
                let row_rect = Rect::from_min_size(
                    Pos2::new(inner.left(), ry),
                    Vec2::new(inner.width(), 19.0 * s),
                );
                p.rect_filled(row_rect, CornerRadius::same(6), pal.well);
                p.text(
                    Pos2::new(row_rect.left() + 8.0 * s, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    *label,
                    FontId::proportional(10.5 * s),
                    pal.text,
                );
            }
        }
        WidgetCalendarLayout::WeekStrip => {
            let p = ui.painter();
            p.text(
                Pos2::new(inner.left(), inner.top() + 8.0 * s),
                Align2::LEFT_CENTER,
                today.format("%B %Y").to_string(),
                FontId::proportional(10.5 * s),
                pal.muted,
            );
            let monday =
                today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
            let col_w = inner.width() / 7.0;
            for i in 0..7 {
                let d = monday + chrono::Duration::days(i);
                let is_today = d == today;
                let cell = Rect::from_min_size(
                    Pos2::new(inner.left() + (i as f32) * col_w + 2.0, inner.top() + 20.0 * s),
                    Vec2::new((col_w - 4.0).max(16.0), inner.height() - 20.0 * s),
                );
                if is_today {
                    p.rect_filled(cell, CornerRadius::same(8), pal.accent);
                } else {
                    p.rect_filled(cell, CornerRadius::same(8), pal.well);
                }
                let fg = if is_today {
                    if pal.is_light {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(14, 16, 22)
                    }
                } else {
                    pal.text
                };
                p.text(
                    Pos2::new(cell.center().x, cell.top() + 10.0 * s),
                    Align2::CENTER_CENTER,
                    d.format("%a").to_string().chars().take(1).collect::<String>(),
                    FontId::proportional(9.0 * s),
                    fg,
                );
                p.text(
                    Pos2::new(cell.center().x, cell.bottom() - 12.0 * s),
                    Align2::CENTER_CENTER,
                    d.day().to_string(),
                    FontId::monospace(11.0 * s),
                    fg,
                );
            }
        }
    }
}

fn days_in_month_of(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt()).map_or(30, |d| d.day())
}

fn format_mm_ss(ms: u64) -> String {
    let total_secs = ms / 1000;
    format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
}

#[derive(Clone, Copy)]
pub struct LyricLineTransitionState {
    pub out_offset: Vec2,
    pub in_offset: Vec2,
    pub out_alpha: f32,
    pub in_alpha: f32,
    pub in_scale: f32,
    pub clip_frac: f32,
}

pub fn eval_lyric_line_transition(
    anim: crate::config::LyricLineTransition,
    t: f32,
    dir: f32,
    w: f32,
    h: f32,
) -> LyricLineTransitionState {
    use crate::config::LyricLineTransition as T;
    let t = t.clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    let d = if dir < 0.0 { -1.0 } else { 1.0 };
    let shift_y = h.max(12.0);
    let shift_x = (w * 0.28).clamp(16.0, 48.0);
    match anim {
        T::SlideUp => LyricLineTransitionState {
            out_offset: Vec2::new(0.0, -d * ease * shift_y),
            in_offset: Vec2::new(0.0, d * (1.0 - ease) * shift_y),
            out_alpha: 1.0 - ease,
            in_alpha: ease,
            in_scale: 1.0,
            clip_frac: 1.0,
        },
        T::SlideDown => LyricLineTransitionState {
            out_offset: Vec2::new(0.0, d * ease * shift_y),
            in_offset: Vec2::new(0.0, -d * (1.0 - ease) * shift_y),
            out_alpha: 1.0 - ease,
            in_alpha: ease,
            in_scale: 1.0,
            clip_frac: 1.0,
        },
        T::SlideLeft => LyricLineTransitionState {
            out_offset: Vec2::new(-d * ease * shift_x, 0.0),
            in_offset: Vec2::new(d * (1.0 - ease) * shift_x, 0.0),
            out_alpha: 1.0 - ease,
            in_alpha: ease,
            in_scale: 1.0,
            clip_frac: 1.0,
        },
        T::SlideRight => LyricLineTransitionState {
            out_offset: Vec2::new(d * ease * shift_x, 0.0),
            in_offset: Vec2::new(-d * (1.0 - ease) * shift_x, 0.0),
            out_alpha: 1.0 - ease,
            in_alpha: ease,
            in_scale: 1.0,
            clip_frac: 1.0,
        },
        T::CrossFade => LyricLineTransitionState {
            out_offset: Vec2::ZERO,
            in_offset: Vec2::ZERO,
            out_alpha: 1.0 - ease,
            in_alpha: ease,
            in_scale: 1.0,
            clip_frac: 1.0,
        },
        T::ZoomIn => LyricLineTransitionState {
            out_offset: Vec2::ZERO,
            in_offset: Vec2::ZERO,
            out_alpha: (1.0 - ease * 1.4).max(0.0),
            in_alpha: ease,
            in_scale: 0.86 + 0.14 * ease,
            clip_frac: 1.0,
        },
        T::ZoomOut => LyricLineTransitionState {
            out_offset: Vec2::ZERO,
            in_offset: Vec2::ZERO,
            out_alpha: (1.0 - ease * 1.3).max(0.0),
            in_alpha: ease,
            in_scale: 1.14 - 0.14 * ease,
            clip_frac: 1.0,
        },
        T::BlurPop => {
            let pop = 1.0 - (1.0 - t).powi(4);
            LyricLineTransitionState {
                out_offset: Vec2::new(0.0, -4.0 * ease),
                in_offset: Vec2::new(0.0, 4.0 * (1.0 - pop)),
                out_alpha: (1.0 - t * 1.6).max(0.0),
                in_alpha: pop,
                in_scale: 0.94 + 0.06 * pop,
                clip_frac: 1.0,
            }
        }
        T::FlipVertical => LyricLineTransitionState {
            out_offset: Vec2::new(0.0, -d * 6.0 * ease),
            in_offset: Vec2::new(0.0, d * 6.0 * (1.0 - ease)),
            out_alpha: (1.0 - t * 2.0).max(0.0),
            in_alpha: ((t - 0.25) / 0.75).clamp(0.0, 1.0),
            in_scale: 0.92 + 0.08 * ease,
            clip_frac: 1.0,
        },
        T::ElasticDrop => {
            let s_back = 1.70158_f32;
            let u = t - 1.0;
            let over = 1.0 + u * u * ((s_back + 1.0) * u + s_back);
            LyricLineTransitionState {
                out_offset: Vec2::new(0.0, -d * ease * shift_y * 0.7),
                in_offset: Vec2::new(0.0, -d * (1.0 - over) * shift_y),
                out_alpha: (1.0 - ease * 1.3).max(0.0),
                in_alpha: ease,
                in_scale: 1.0,
                clip_frac: 1.0,
            }
        }
        T::CascadeWave => LyricLineTransitionState {
            out_offset: Vec2::new(-ease * 12.0, -d * ease * shift_y * 0.75),
            in_offset: Vec2::new((1.0 - ease) * 14.0, d * (1.0 - ease) * shift_y * 0.75),
            out_alpha: 1.0 - ease,
            in_alpha: ease,
            in_scale: 1.0,
            clip_frac: 1.0,
        },
        T::TypeReveal => LyricLineTransitionState {
            out_offset: Vec2::ZERO,
            in_offset: Vec2::ZERO,
            out_alpha: (1.0 - t * 2.2).max(0.0),
            in_alpha: 1.0,
            in_scale: 1.0,
            clip_frac: ease,
        },
        T::CenterSplit => LyricLineTransitionState {
            out_offset: Vec2::ZERO,
            in_offset: Vec2::ZERO,
            out_alpha: (1.0 - t * 1.8).max(0.0),
            in_alpha: ease,
            in_scale: 0.9 + 0.1 * ease,
            clip_frac: (0.2 + 0.8 * ease).clamp(0.0, 1.0),
        },
        T::TiltRise => LyricLineTransitionState {
            out_offset: Vec2::new(-d * 8.0 * ease, -d * ease * shift_y * 0.8),
            in_offset: Vec2::new(d * 8.0 * (1.0 - ease), d * (1.0 - ease) * shift_y * 0.8),
            out_alpha: 1.0 - ease,
            in_alpha: ease,
            in_scale: 0.97 + 0.03 * ease,
            clip_frac: 1.0,
        },
        T::Instant => LyricLineTransitionState {
            out_offset: Vec2::ZERO,
            in_offset: Vec2::ZERO,
            out_alpha: 0.0,
            in_alpha: 1.0,
            in_scale: 1.0,
            clip_frac: 1.0,
        },
    }
}

fn lyric_galley_origin(pos: Pos2, align: Align2, galley: &egui::Galley) -> Pos2 {
    let r = galley.rect;
    let x = match align {
        Align2::CENTER_CENTER => pos.x - r.center().x,
        Align2::LEFT_CENTER => pos.x - r.left(),
        _ => pos.x - r.right(),
    };
    Pos2::new(x, pos.y - r.center().y)
}

fn lyric_align_pos(left: f32, width: f32, y: f32, text_align: WidgetTextAlign) -> (Pos2, Align2) {
    match text_align {
        WidgetTextAlign::Left => (Pos2::new(left, y), Align2::LEFT_CENTER),
        WidgetTextAlign::Center => (Pos2::new(left + width * 0.5, y), Align2::CENTER_CENTER),
        WidgetTextAlign::Right => (Pos2::new(left + width, y), Align2::RIGHT_CENTER),
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_karaoke_lyric_line(
    p: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    base_col: Color32,
    active_col: Color32,
    progress: f32,
    anim: KaraokeAnimation,
    playing: bool,
    max_w: f32,
    alpha: f32,
    clip_frac: f32,
) -> f32 {
    let wrap_w = max_w.max(60.0);
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.01 {
        return 0.0;
    }
    let scale_alpha = |c: Color32, mult: f32| -> Color32 {
        Color32::from_rgba_unmultiplied(
            c.r(),
            c.g(),
            c.b(),
            ((c.a() as f32) * a * mult).round().clamp(0.0, 255.0) as u8,
        )
    };
    let layout_aligned = |text: String, f: FontId, col: Color32| {
        let mut job = egui::text::LayoutJob::simple(text, f, col, wrap_w);
        job.halign = match align {
            Align2::CENTER_CENTER => egui::Align::Center,
            Align2::RIGHT_CENTER => egui::Align::Max,
            _ => egui::Align::Min,
        };
        p.layout_job(job)
    };
    let galley = layout_aligned(text.to_owned(), font.clone(), scale_alpha(base_col, 1.0));
    let origin = lyric_galley_origin(pos, align, &galley);
    let line_rect = galley.rect.translate(origin.to_vec2());
    let sz = line_rect.size();
    let reveal_w = (sz.x * clip_frac.clamp(0.0, 1.0)).max(1.0);
    let reveal_clip = Rect::from_min_size(
        Pos2::new(line_rect.left() - 2.0, line_rect.top() - 2.0),
        Vec2::new(reveal_w + 4.0, sz.y + 4.0),
    );
    if !playing {
        if clip_frac < 0.999 {
            p.with_clip_rect(reveal_clip)
                .galley(origin, galley, Color32::TRANSPARENT);
        } else {
            p.galley(origin, galley, Color32::TRANSPARENT);
        }
        return sz.y;
    }
    let hi_col = match anim {
        KaraokeAnimation::Gold => Color32::from_rgb(255, 212, 92),
        KaraokeAnimation::Ice => Color32::from_rgb(138, 224, 255),
        KaraokeAnimation::Fire => Color32::from_rgb(255, 132, 76),
        KaraokeAnimation::NeonPulse => Color32::from_rgb(196, 132, 255),
        _ => active_col,
    };
    let base_galley = layout_aligned(
        text.to_owned(),
        font.clone(),
        scale_alpha(base_col, 0.52),
    );
    if clip_frac < 0.999 {
        p.with_clip_rect(reveal_clip)
            .galley(origin, base_galley, Color32::TRANSPARENT);
    } else {
        p.galley(origin, base_galley, Color32::TRANSPARENT);
    }

    let frac = progress.clamp(0.0, 1.0);
    if frac > 0.01 {
        let sweep_w = (sz.x * frac).min(reveal_w).max(1.0);
        let clip = Rect::from_min_size(
            Pos2::new(line_rect.left() - 2.0, line_rect.top() - 2.0),
            Vec2::new(sweep_w + 4.0, sz.y + 4.0),
        );
        let hi_galley = layout_aligned(text.to_owned(), font, scale_alpha(hi_col, 1.0));
        p.with_clip_rect(clip).galley(origin, hi_galley, Color32::TRANSPARENT);
    }
    sz.y
}

#[allow(clippy::too_many_arguments)]
fn paint_wrapped_lyric_sub(
    p: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    col: Color32,
    max_w: f32,
    alpha: f32,
) -> f32 {
    let a = alpha.clamp(0.0, 1.0);
    if text.is_empty() || a <= 0.01 {
        return 0.0;
    }
    let eff = Color32::from_rgba_unmultiplied(
        col.r(),
        col.g(),
        col.b(),
        ((col.a() as f32) * a).round().clamp(0.0, 255.0) as u8,
    );
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, eff, max_w.max(60.0));
    job.halign = match align {
        Align2::CENTER_CENTER => egui::Align::Center,
        Align2::RIGHT_CENTER => egui::Align::Max,
        _ => egui::Align::Min,
    };
    let galley = p.layout_job(job);
    let origin = lyric_galley_origin(pos, align, &galley);
    let h = galley.rect.height();
    p.galley(origin, galley, Color32::TRANSPARENT);
    h
}

fn render_lyric_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    s: f32,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
    drag_armed: bool,
) {
    let radius = CornerRadius::same(match config.widget_lyric_layout {
        WidgetLyricLayout::MinimalBar => (rect.height() * 0.5).round().clamp(10.0, 24.0) as u8,
        _ => (18.0 * s).round().clamp(10.0, 26.0) as u8,
    });
    let media = read_shared_widget_media();
    // Ensure CJK / Thai / Emoji / Symbol fallback fonts are loaded in this widget context
    for txt in [
        media.title.as_str(),
        media.artist.as_str(),
        media.prev_line.as_str(),
        media.current_line.as_str(),
        media.current_romaji.as_str(),
        media.current_translation.as_str(),
        media.next_line.as_str(),
    ] {
        crate::ui::fonts::ensure_fallback_fonts_for_text(ui.ctx(), txt);
    }

    let accent = match config.widget_color_source {
        WidgetColorSource::Wallpaper | WidgetColorSource::Settings => pal.accent,
        WidgetColorSource::MediaPlayer => media
            .album_color
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .unwrap_or(pal.accent),
    };
    let cover_tex = load_shared_cover_texture(ui.ctx(), "widget_lyric", &media);
    let show_bg = DesktopWidgetKind::Lyric.show_background(config);

    let p = ui.painter();
    paint_widget_surface(p, rect, radius, config, pal, show_bg, hovered, drag_armed);
    // Subtle atmospheric album-color tint strip matching the Island Lyric tab
    if media.active && show_bg {
        let tint = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26);
        p.rect_filled(rect, radius, tint);
    }

    let inner = rect.shrink2(Vec2::new(14.0 * s, 10.0 * s));
    let eff_pos_ms = media.effective_position_ms();
    let line_prog = media.line_progress_x1000 as f32 / 1000.0;

    let tr_id = egui::Id::unique("liebert_widget_lyric_line_anim");
    #[derive(Clone, Default)]
    struct WidgetLyricAnim {
        last_line: String,
        prev_line: String,
        started_at: Option<std::time::Instant>,
    }
    let mut anim_state: WidgetLyricAnim = ui.ctx().data(|d| d.get_temp(tr_id)).unwrap_or_default();
    let cur_line_raw = if !media.current_line.is_empty() {
        media.current_line.as_str()
    } else if media.active && !media.title.is_empty() {
        media.title.as_str()
    } else {
        "Waiting for music playback"
    };
    if anim_state.last_line != cur_line_raw {
        if !anim_state.last_line.is_empty() {
            anim_state.prev_line = anim_state.last_line.clone();
            anim_state.started_at = Some(std::time::Instant::now());
        }
        anim_state.last_line = cur_line_raw.to_owned();
        ui.ctx().data_mut(|d| d.insert_temp(tr_id, anim_state.clone()));
    }
    let trans_t = anim_state.started_at.map_or(1.0, |st| {
        let t = (st.elapsed().as_secs_f32() / 0.34).clamp(0.0, 1.0);
        if t < 1.0 {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        t
    });
    let tr_state = eval_lyric_line_transition(
        config.lyric_line_transition,
        trans_t,
        1.0,
        inner.width(),
        22.0 * s,
    );

    let cur_line = cur_line_raw;
    let sub_line = if !media.next_line.is_empty() {
        media.next_line.as_str()
    } else if !media.artist.is_empty() {
        media.artist.as_str()
    } else {
        "Open Spotify or media player"
    };
    let has_romaji = config.romaji_lyrics
        && !media.current_romaji.is_empty()
        && media.current_romaji != cur_line;
    let has_trans = config.translate_lyrics
        && !media.current_translation.is_empty()
        && media.current_translation != cur_line;

    match config.widget_lyric_layout {
        WidgetLyricLayout::KaraokeStage => {
            let art_sz = 26.0 * s;
            let art_rect = Rect::from_min_size(inner.min, Vec2::splat(art_sz));
            if let Some(tid) = cover_tex {
                p.image(
                    tid,
                    art_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                p.rect_filled(art_rect, CornerRadius::same(6), pal.well);
                paint_icon(
                    p,
                    Rect::from_center_size(art_rect.center(), Vec2::splat(13.0 * s)),
                    IconKind::MusicNote,
                    accent,
                );
            }
            let hdr_x = art_rect.right() + 8.0 * s;
            let hdr_w = (inner.right() - hdr_x).max(60.0);
            let title_txt = if media.title.is_empty() { "Lyrics" } else { media.title.as_str() };
            paint_wrapped_lyric_sub(
                p,
                Pos2::new(hdr_x, art_rect.top() + 7.0 * s),
                Align2::LEFT_CENTER,
                title_txt,
                FontId::proportional(10.5 * s),
                pal.text,
                hdr_w,
                1.0,
            );
            if !media.artist.is_empty() {
                paint_wrapped_lyric_sub(
                    p,
                    Pos2::new(hdr_x, art_rect.top() + 20.0 * s),
                    Align2::LEFT_CENTER,
                    &media.artist,
                    FontId::proportional(9.0 * s),
                    pal.muted,
                    hdr_w,
                    1.0,
                );
            }

            let wrap_w = inner.width().max(120.0);
            let text_align = config.widget_lyric_text_align;
            let (top_pos, top_al) = lyric_align_pos(inner.left(), wrap_w, art_rect.bottom() + 13.0 * s, text_align);
            if has_romaji {
                paint_wrapped_lyric_sub(
                    p,
                    top_pos + tr_state.in_offset * 0.5,
                    top_al,
                    &media.current_romaji,
                    FontId::proportional(9.5 * s),
                    pal.muted,
                    wrap_w,
                    tr_state.in_alpha,
                );
            } else if !media.prev_line.is_empty() {
                paint_wrapped_lyric_sub(
                    p,
                    top_pos,
                    top_al,
                    &media.prev_line,
                    FontId::proportional(9.0 * s),
                    Color32::from_rgba_unmultiplied(pal.muted.r(), pal.muted.g(), pal.muted.b(), 140),
                    wrap_w,
                    1.0,
                );
            }

            let main_y = inner.center().y + 1.0 * s;
            let (main_pos, main_al) = lyric_align_pos(inner.left(), wrap_w, main_y, text_align);
            if trans_t < 1.0 && !anim_state.prev_line.is_empty() && tr_state.out_alpha > 0.02 {
                paint_karaoke_lyric_line(
                    p,
                    main_pos + tr_state.out_offset,
                    main_al,
                    &anim_state.prev_line,
                    crate::ui::fonts::lyrics_bold_font(12.5 * s),
                    pal.text,
                    accent,
                    1.0,
                    media.karaoke_anim,
                    false,
                    wrap_w,
                    tr_state.out_alpha,
                    1.0,
                );
            }
            let main_h = paint_karaoke_lyric_line(
                p,
                main_pos + tr_state.in_offset,
                main_al,
                cur_line,
                crate::ui::fonts::lyrics_bold_font(12.5 * s * tr_state.in_scale),
                pal.text,
                accent,
                line_prog,
                media.karaoke_anim,
                media.playing,
                wrap_w,
                tr_state.in_alpha,
                tr_state.clip_frac,
            );

            let bottom_sub = if has_trans {
                media.current_translation.as_str()
            } else {
                sub_line
            };
            let bot_y = (main_y + main_h * 0.5 + 12.0 * s).min(inner.bottom() - 22.0 * s);
            let (bot_pos, bot_al) = lyric_align_pos(inner.left(), wrap_w, bot_y, text_align);
            paint_wrapped_lyric_sub(
                p,
                bot_pos + tr_state.in_offset * 0.5,
                bot_al,
                bottom_sub,
                FontId::proportional(9.5 * s),
                if has_trans {
                    Color32::from_rgba_unmultiplied(pal.text.r(), pal.text.g(), pal.text.b(), 205)
                } else {
                    pal.muted
                },
                wrap_w,
                tr_state.in_alpha,
            );

            let frac = if media.duration_ms > 0 {
                (eff_pos_ms as f32 / media.duration_ms as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pos_lbl = format_mm_ss(eff_pos_ms);
            let dur_lbl = format_mm_ss(media.duration_ms);
            let bar_y = inner.bottom() - 4.0 * s;
            let bar_left = inner.left() + 34.0 * s;
            let bar_right = inner.right() - 34.0 * s;
            p.text(
                Pos2::new(inner.left(), bar_y),
                Align2::LEFT_CENTER,
                pos_lbl,
                FontId::monospace(8.5 * s),
                pal.muted,
            );
            p.text(
                Pos2::new(inner.right(), bar_y),
                Align2::RIGHT_CENTER,
                dur_lbl,
                FontId::monospace(8.5 * s),
                pal.muted,
            );
            let track = Rect::from_min_max(
                Pos2::new(bar_left, bar_y - 1.5 * s),
                Pos2::new(bar_right.max(bar_left + 20.0), bar_y + 1.5 * s),
            );
            p.rect_filled(track, CornerRadius::same(2), pal.well);
            if frac > 0.0 {
                p.rect_filled(
                    Rect::from_min_size(track.min, Vec2::new(track.width() * frac, track.height())),
                    CornerRadius::same(2),
                    accent,
                );
            }
        }
        WidgetLyricLayout::DualLine => {
            let art_sz = 36.0 * s;
            let art_rect = Rect::from_center_size(
                Pos2::new(inner.left() + art_sz * 0.5, inner.center().y),
                Vec2::splat(art_sz),
            );
            if let Some(tid) = cover_tex {
                p.image(
                    tid,
                    art_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                p.rect_filled(art_rect, CornerRadius::same(8), pal.well);
                paint_icon(
                    p,
                    Rect::from_center_size(art_rect.center(), Vec2::splat(16.0 * s)),
                    IconKind::MusicNote,
                    accent,
                );
            }
            let tx = art_rect.right() + 10.0 * s;
            let wrap_w = (inner.right() - tx).max(120.0);
            let text_align = config.widget_lyric_text_align;
            if has_romaji {
                let (rp, ra) = lyric_align_pos(tx, wrap_w, inner.top() + 10.0 * s, text_align);
                paint_wrapped_lyric_sub(
                    p,
                    rp + tr_state.in_offset * 0.5,
                    ra,
                    &media.current_romaji,
                    FontId::proportional(9.0 * s),
                    pal.muted,
                    wrap_w,
                    tr_state.in_alpha,
                );
            }
            let main_y = if has_romaji { inner.center().y - 2.0 * s } else { inner.center().y - 11.0 * s };
            let (mp, ma) = lyric_align_pos(tx, wrap_w, main_y, text_align);
            let main_h = paint_karaoke_lyric_line(
                p,
                mp + tr_state.in_offset,
                ma,
                cur_line,
                crate::ui::fonts::lyrics_bold_font(12.0 * s * tr_state.in_scale),
                pal.text,
                accent,
                line_prog,
                media.karaoke_anim,
                media.playing,
                wrap_w,
                tr_state.in_alpha,
                tr_state.clip_frac,
            );
            let sub_txt = if has_trans {
                media.current_translation.as_str()
            } else {
                sub_line
            };
            let sub_y = (main_y + main_h * 0.5 + 11.0 * s).min(inner.bottom() - 8.0 * s);
            let (sp, sa) = lyric_align_pos(tx, wrap_w, sub_y, text_align);
            paint_wrapped_lyric_sub(
                p,
                sp + tr_state.in_offset * 0.5,
                sa,
                sub_txt,
                FontId::proportional(9.5 * s),
                pal.muted,
                wrap_w,
                tr_state.in_alpha,
            );
        }
        WidgetLyricLayout::CompactLine => {
            paint_icon(
                p,
                Rect::from_center_size(
                    Pos2::new(inner.left() + 8.0 * s, inner.center().y),
                    Vec2::splat(13.0 * s),
                ),
                IconKind::MusicNote,
                accent,
            );
            let tx = inner.left() + 22.0 * s;
            let wrap_w = (inner.right() - tx).max(120.0);
            let text_align = config.widget_lyric_text_align;
            let main_y = if has_romaji && has_trans {
                inner.center().y
            } else if has_trans || has_romaji {
                inner.center().y - 8.0 * s
            } else {
                inner.center().y
            };
            if has_romaji {
                let (rp, ra) = lyric_align_pos(tx, wrap_w, inner.top() + 8.0 * s, text_align);
                paint_wrapped_lyric_sub(
                    p,
                    rp + tr_state.in_offset * 0.4,
                    ra,
                    &media.current_romaji,
                    FontId::proportional(8.8 * s),
                    pal.muted,
                    wrap_w,
                    tr_state.in_alpha,
                );
            }
            let (mp, ma) = lyric_align_pos(tx, wrap_w, main_y, text_align);
            let main_h = paint_karaoke_lyric_line(
                p,
                mp + tr_state.in_offset,
                ma,
                cur_line,
                crate::ui::fonts::lyrics_bold_font(11.5 * s * tr_state.in_scale),
                pal.text,
                accent,
                line_prog,
                media.karaoke_anim,
                media.playing,
                wrap_w,
                tr_state.in_alpha,
                tr_state.clip_frac,
            );
            if has_trans {
                let trans_y = (main_y + main_h * 0.5 + 10.0 * s).min(inner.bottom() - 7.0 * s);
                let (tp, ta) = lyric_align_pos(tx, wrap_w, trans_y, text_align);
                paint_wrapped_lyric_sub(
                    p,
                    tp + tr_state.in_offset * 0.4,
                    ta,
                    &media.current_translation,
                    FontId::proportional(9.0 * s),
                    pal.muted,
                    wrap_w,
                    tr_state.in_alpha,
                );
            }
        }
        WidgetLyricLayout::MinimalBar => {
            let wrap_w = inner.width().max(120.0);
            let text_align = config.widget_lyric_text_align;
            let main_y = if has_romaji || has_trans {
                inner.center().y - 9.0 * s
            } else {
                inner.center().y
            };
            let (mp, ma) = lyric_align_pos(inner.left(), wrap_w, main_y, text_align);
            let main_h = paint_karaoke_lyric_line(
                p,
                mp + tr_state.in_offset,
                ma,
                cur_line,
                FontId::proportional(11.0 * s * tr_state.in_scale),
                pal.text,
                accent,
                line_prog,
                media.karaoke_anim,
                media.playing,
                wrap_w,
                tr_state.in_alpha,
                tr_state.clip_frac,
            );
            if has_trans || has_romaji {
                let sub = if has_trans {
                    media.current_translation.as_str()
                } else {
                    media.current_romaji.as_str()
                };
                let sub_y = (main_y + main_h * 0.5 + 9.0 * s).min(inner.bottom() - 6.0 * s);
                let (sp, sa) = lyric_align_pos(inner.left(), wrap_w, sub_y, text_align);
                paint_wrapped_lyric_sub(
                    p,
                    sp + tr_state.in_offset * 0.4,
                    sa,
                    sub,
                    FontId::proportional(9.0 * s),
                    pal.muted,
                    wrap_w,
                    tr_state.in_alpha,
                );
            }
        }
        WidgetLyricLayout::WordByWordPop => {
            let art_sz = 22.0 * s;
            let art_rect = Rect::from_min_size(inner.min, Vec2::splat(art_sz));
            if let Some(tid) = cover_tex {
                p.image(
                    tid,
                    art_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                p.rect_filled(art_rect, CornerRadius::same(5), pal.well);
                paint_icon(
                    p,
                    Rect::from_center_size(art_rect.center(), Vec2::splat(11.0 * s)),
                    IconKind::MusicNote,
                    accent,
                );
            }
            let hdr_x = art_rect.right() + 7.0 * s;
            let hdr_w = (inner.right() - hdr_x).max(60.0);
            let title_txt = if media.title.is_empty() { "Lyrics" } else { media.title.as_str() };
            paint_wrapped_lyric_sub(
                p,
                Pos2::new(hdr_x, art_rect.center().y),
                Align2::LEFT_CENTER,
                title_txt,
                FontId::proportional(10.0 * s),
                pal.muted,
                hdr_w,
                1.0,
            );

            let words: Vec<&str> = cur_line.split_whitespace().collect();
            let text_align = config.widget_lyric_text_align;
            let wrap_w = inner.width().max(120.0);
            let cx = inner.center().x;
            let cy = inner.center().y + 1.0 * s;
            if words.is_empty() {
                let (mp, ma) = lyric_align_pos(inner.left(), wrap_w, cy, text_align);
                paint_wrapped_lyric_sub(
                    p,
                    mp,
                    ma,
                    cur_line,
                    crate::ui::fonts::lyrics_bold_font(14.0 * s),
                    pal.muted,
                    wrap_w,
                    1.0,
                );
            } else {
                let n = words.len() as f32;
                let prog = if media.playing { line_prog.clamp(0.0, 0.999) } else { 1.0 };
                let active_pos = prog * n;
                let active_idx = (active_pos.floor() as usize).min(words.len() - 1);
                let word_t = (active_pos - active_idx as f32).clamp(0.0, 1.0);
                let reduced = config.reduced_motion;
                if media.playing && !reduced {
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
                // Explosive elastic overshoot pop curve ("lebih menggelegar"):
                // burst 0.58x -> 1.44x peak -> 0.95x rebound -> 1.08x settle.
                let (pop_scale, bounce_y, impact_glow) = if !media.playing || reduced {
                    (1.0, 0.0, 0.0)
                } else if word_t < 0.20 {
                    let u = word_t / 0.20;
                    let ease = 1.0 - (1.0 - u).powi(3);
                    (0.58 + 0.86 * ease, -7.5 * s * ease, ease)
                } else if word_t < 0.44 {
                    let u = (word_t - 0.20) / 0.24;
                    let ease = u * u * (3.0 - 2.0 * u);
                    (1.44 - 0.49 * ease, -7.5 * s * (1.0 - ease) + 1.8 * s * ease, 1.0 - 0.35 * ease)
                } else {
                    let u = (word_t - 0.44) / 0.56;
                    let ease = 1.0 - (1.0 - u).powi(2);
                    (0.95 + 0.13 * ease, 1.8 * s * (1.0 - ease), (0.65 * (1.0 - ease)).max(0.0))
                };
                let lerp_u8 = |a: u8, b: u8, t: f32| -> u8 {
                    (f32::from(a) + (f32::from(b) - f32::from(a)) * t.clamp(0.0, 1.0))
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                let flash_core = if pal.is_light { pal.text } else { Color32::WHITE };
                let active_color = Color32::from_rgb(
                    lerp_u8(accent.r(), flash_core.r(), impact_glow * 0.72),
                    lerp_u8(accent.g(), flash_core.g(), impact_glow * 0.72),
                    lerp_u8(accent.b(), flash_core.b(), impact_glow * 0.72),
                );

                // Lay out revealed words cleanly aligned (Left / Center / Right) with word-wrapping
                let space_w = 6.0 * s;
                let max_line_w = (inner.width() - 10.0 * s).max(120.0);
                let mut rows: Vec<Vec<(egui::Galley, bool, f32)>> = vec![Vec::new()];
                let mut cur_row_w = 0.0_f32;
                for (wi, word) in words.iter().enumerate() {
                    if media.playing && wi > active_idx {
                        break;
                    }
                    let is_active = wi == active_idx && media.playing;
                    let f_sz = if is_active {
                        15.0 * s * pop_scale
                    } else {
                        12.5 * s
                    };
                    let col = if is_active {
                        active_color
                    } else {
                        Color32::from_rgba_unmultiplied(pal.text.r(), pal.text.g(), pal.text.b(), 218)
                    };
                    let g = p.layout_no_wrap(
                        (*word).to_owned(),
                        crate::ui::fonts::lyrics_bold_font(f_sz),
                        col,
                    );
                    let gw = g.size().x;
                    if !rows.last().is_none_or(|r| r.is_empty()) && cur_row_w + space_w + gw > max_line_w {
                        rows.push(Vec::new());
                        cur_row_w = 0.0;
                    }
                    if !rows.last().is_none_or(|r| r.is_empty()) {
                        cur_row_w += space_w;
                    }
                    cur_row_w += gw;
                    let y_shift = if is_active { bounce_y } else { 0.0 };
                    if let Some(last) = rows.last_mut() {
                        last.push((std::sync::Arc::unwrap_or_clone(g), is_active, y_shift));
                    }
                }

                let row_h = 22.0 * s;
                let total_h = (rows.len() as f32) * row_h;
                let start_y = cy - total_h * 0.5 + row_h * 0.5;
                for (ri, row) in rows.into_iter().enumerate() {
                    let row_w: f32 = row.iter().map(|(g, _, _)| g.size().x).sum::<f32>()
                        + (row.len().saturating_sub(1) as f32) * space_w;
                    let mut wx = match text_align {
                        WidgetTextAlign::Left => inner.left(),
                        WidgetTextAlign::Center => cx - row_w * 0.5,
                        WidgetTextAlign::Right => inner.right() - row_w,
                    };
                    let wy = start_y + (ri as f32) * row_h;
                    for (g, is_active, y_shift) in row {
                        let gw = g.size().x;
                        let gh = g.size().y;
                        let word_center = Pos2::new(wx + gw * 0.5, wy + y_shift);
                        if is_active && !reduced {
                            // Expanding radiant halo + shockwave ring behind the popped word
                            let burst_t = (word_t / 0.72).clamp(0.0, 1.0);
                            let ring_fade = (1.0 - burst_t).powi(2);
                            if ring_fade > 0.01 {
                                let glow_rect = Rect::from_center_size(
                                    word_center,
                                    Vec2::new(gw + (14.0 + 18.0 * burst_t) * s, gh + (6.0 + 10.0 * burst_t) * s),
                                );
                                p.rect_filled(
                                    glow_rect,
                                    CornerRadius::same(10),
                                    Color32::from_rgba_unmultiplied(
                                        accent.r(),
                                        accent.g(),
                                        accent.b(),
                                        (58.0 * ring_fade).round() as u8,
                                    ),
                                );
                                p.rect_stroke(
                                    glow_rect.expand(3.5 * burst_t * s),
                                    CornerRadius::same(12),
                                    Stroke::new(
                                        (2.2 * ring_fade).max(0.5),
                                        Color32::from_rgba_unmultiplied(
                                            accent.r(),
                                            accent.g(),
                                            accent.b(),
                                            (180.0 * ring_fade).round() as u8,
                                        ),
                                    ),
                                    egui::StrokeKind::Outside,
                                );
                            }
                            // Micro burst sparks radiating out at impact
                            let spark_t = (word_t / 0.56).clamp(0.0, 1.0);
                            let spark_a = ((1.0 - spark_t).powi(2) * 230.0).round() as u8;
                            if spark_a > 6 {
                                let sp_col = Color32::from_rgba_unmultiplied(
                                    active_color.r(),
                                    active_color.g(),
                                    active_color.b(),
                                    spark_a,
                                );
                                let rx = gw * 0.5 + (5.0 + 16.0 * spark_t) * s;
                                let ry = gh * 0.45 + (3.0 + 11.0 * spark_t) * s;
                                for (dx, dy) in [(-1.0_f32, -0.8_f32), (1.0, -0.8), (-0.95, 0.75), (0.95, 0.75)] {
                                    let pos = word_center + Vec2::new(dx * rx, dy * ry);
                                    p.circle_filled(pos, (2.6 * (1.0 - spark_t * 0.55) * s).max(1.0), sp_col);
                                }
                            }
                            // Expanding kinetic underline flash
                            let bar_half = (gw * 0.54) * (0.35 + 0.65 * (word_t / 0.28).min(1.0));
                            let bar_y = word_center.y + gh * 0.5 + 1.5 * s;
                            p.line_segment(
                                [Pos2::new(word_center.x - bar_half, bar_y), Pos2::new(word_center.x + bar_half, bar_y)],
                                Stroke::new(
                                    (2.8 * (0.45 + 0.55 * impact_glow) * s).max(1.0),
                                    Color32::from_rgba_unmultiplied(
                                        accent.r(),
                                        accent.g(),
                                        accent.b(),
                                        (165.0 + 85.0 * impact_glow).round().clamp(0.0, 255.0) as u8,
                                    ),
                                ),
                            );
                        }
                        let origin = Pos2::new(wx - g.rect.left(), (wy + y_shift) - g.rect.center().y);
                        let g_arc = std::sync::Arc::new(g);
                        if is_active {
                            // Subtle depth shadow behind popped word for strong contrast on every theme
                            p.galley(
                                origin + Vec2::new(0.0, 2.2 * s),
                                g_arc.clone(),
                                Color32::from_rgba_unmultiplied(0, 0, 0, if pal.is_light { 54 } else { 150 }),
                            );
                        }
                        p.galley(
                            origin,
                            g_arc,
                            Color32::TRANSPARENT,
                        );
                        wx += gw + space_w;
                    }
                }
            }

            if has_trans || has_romaji {
                let sub = if has_trans {
                    media.current_translation.as_str()
                } else {
                    media.current_romaji.as_str()
                };
                let (sp, sa) = lyric_align_pos(inner.left(), wrap_w, inner.bottom() - 8.0 * s, text_align);
                paint_wrapped_lyric_sub(
                    p,
                    sp,
                    sa,
                    sub,
                    FontId::proportional(9.0 * s),
                    pal.muted,
                    wrap_w,
                    tr_state.in_alpha,
                );
            }
        }
    }
}

fn render_controls_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    s: f32,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
    drag_armed: bool,
) {
    let radius = CornerRadius::same((20.0 * s).round().clamp(12.0, 28.0) as u8);
    paint_widget_surface(
        ui.painter(),
        rect,
        radius,
        config,
        pal,
        DesktopWidgetKind::Controls.show_background(config),
        hovered,
        drag_armed,
    );
    let snap = read_shared_snapshot();
    let inner = rect.shrink2(Vec2::new(12.0 * s, 10.0 * s));
    let active_popup = get_active_control_popup();

    let main_h = match config.widget_controls_layout {
        WidgetControlsLayout::ControlDeck => 136.0 * s,
        WidgetControlsLayout::CompactToggles => 54.0 * s,
        WidgetControlsLayout::SliderFocus => 108.0 * s,
        WidgetControlsLayout::MinimalBar => 34.0 * s,
    };
    let main_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), main_h.min(inner.height())));

    ui.scope_builder(egui::UiBuilder::new().max_rect(main_rect), |ui| {
        ui.set_clip_rect(main_rect);
        match config.widget_controls_layout {
            WidgetControlsLayout::ControlDeck => {
                // macOS / iOS Control Center layout:
                // Left: 2x2 Connectivity squircle cluster (Wi-Fi, Bluetooth, Audio, Night Light)
                // Right: Volume & Brightness tactile capsule sliders + quick status
                let col_gap = 8.0 * s;
                let left_w = (main_rect.width() - col_gap) * 0.48;
                let right_w = main_rect.width() - col_gap - left_w;
                let left_rect = Rect::from_min_size(main_rect.min, Vec2::new(left_w, main_rect.height()));
                let right_rect = Rect::from_min_size(
                    Pos2::new(left_rect.right() + col_gap, main_rect.top()),
                    Vec2::new(right_w, main_rect.height()),
                );

                // Connectivity squircle well
                ui.painter()
                    .rect_filled(left_rect, CornerRadius::same(14), pal.well);
                let cell_w = (left_rect.width() - 16.0 * s) * 0.5;
                let cell_h = (left_rect.height() - 16.0 * s) * 0.5;
                let ios_blue = Color32::from_rgb(10, 132, 255);
                let cc_items = [
                    (
                        "Wi-Fi",
                        IconKind::Wifi,
                        snap.wifi_enabled,
                        ios_blue,
                        ControlsCommand::ToggleWifi,
                        Some(ControlPopupKind::Wifi),
                    ),
                    (
                        "BT",
                        IconKind::Bluetooth,
                        snap.bt_enabled,
                        ios_blue,
                        ControlsCommand::ToggleBluetooth,
                        Some(ControlPopupKind::Bluetooth),
                    ),
                    (
                        if snap.muted { "Muted" } else { "Audio" },
                        IconKind::Volume,
                        !snap.muted,
                        pal.accent,
                        ControlsCommand::ToggleMute,
                        Some(ControlPopupKind::Audio),
                    ),
                    (
                        "Night",
                        IconKind::Moon,
                        snap.night_light_enabled,
                        Color32::from_rgb(245, 166, 35),
                        ControlsCommand::ToggleNightLight,
                        None,
                    ),
                ];

                for (idx, (lbl, icon, active, active_col, cmd, popup_kind)) in
                    cc_items.into_iter().enumerate()
                {
                    let col = (idx % 2) as f32;
                    let row = (idx / 2) as f32;
                    let cx = left_rect.left() + 6.0 * s + col * (cell_w + 4.0 * s);
                    let cy = left_rect.top() + 6.0 * s + row * (cell_h + 4.0 * s);
                    let tile_rect = Rect::from_min_size(Pos2::new(cx, cy), Vec2::new(cell_w, cell_h));
                    let circle_r = (cell_h.min(cell_w) * 0.34).max(12.0 * s);
                    let circle_center = Pos2::new(tile_rect.center().x, tile_rect.top() + circle_r + 2.0 * s);
                    let resp = ui
                        .interact(
                            tile_rect,
                            ui.scope_id().with(("cc_tile", idx)),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(lbl);
                    let c_fill = if active {
                        active_col
                    } else if resp.hovered() {
                        pal.sheen
                    } else {
                        Color32::from_rgba_unmultiplied(pal.text.r(), pal.text.g(), pal.text.b(), 26)
                    };
                    let icon_fg = if active { Color32::WHITE } else { pal.text };
                    ui.painter().circle_filled(circle_center, circle_r, c_fill);
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(circle_center, Vec2::splat(circle_r * 0.95)),
                        icon,
                        icon_fg,
                    );
                    let lbl_txt = if popup_kind.is_some() {
                        format!("{lbl} ▾")
                    } else {
                        lbl.to_owned()
                    };
                    ui.painter().text(
                        Pos2::new(tile_rect.center().x, tile_rect.bottom() - 6.0 * s),
                        Align2::CENTER_CENTER,
                        lbl_txt,
                        FontId::proportional(8.8 * s),
                        if active { pal.text } else { pal.muted },
                    );
                    if resp.clicked() {
                        if let Some(pk) = popup_kind {
                            if active_popup == Some(pk) {
                                set_active_control_popup(None);
                            } else {
                                set_active_control_popup(Some(pk));
                                match pk {
                                    ControlPopupKind::Wifi => {
                                        dispatch_widget_control(ControlsCommand::RefreshWifi)
                                    }
                                    ControlPopupKind::Bluetooth => {
                                        dispatch_widget_control(ControlsCommand::RefreshBluetooth)
                                    }
                                    ControlPopupKind::Audio => {}
                                }
                            }
                        } else {
                            dispatch_widget_control(cmd);
                        }
                    } else if resp.secondary_clicked() {
                        dispatch_widget_control(cmd);
                    }
                }

                // Right column: macOS Control Center capsule sliders (Volume + Brightness)
                ui.scope_builder(egui::UiBuilder::new().max_rect(right_rect), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0 * s;
                        if let Some(v) = cc_capsule_slider(
                            ui,
                            "Volume",
                            IconKind::Volume,
                            snap.volume_pct,
                            pal,
                            s,
                        ) {
                            dispatch_widget_control(ControlsCommand::SetVolume(v));
                        }
                        if let Some(b) = cc_capsule_slider(
                            ui,
                            "Display",
                            IconKind::Sun,
                            snap.brightness_pct.unwrap_or(100),
                            pal,
                            s,
                        ) {
                            dispatch_widget_control(ControlsCommand::SetBrightness(b));
                        }
                        // Quick Mute + Night Light pill row at bottom-right
                        let btn_w = (right_rect.width() - 6.0 * s) * 0.5;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0 * s;
                            if widget_toggle_tile(
                                ui,
                                Vec2::new(btn_w, 28.0 * s),
                                if snap.muted { "Muted" } else { "Mute" },
                                IconKind::Volume,
                                snap.muted,
                                pal,
                                s,
                            ) {
                                dispatch_widget_control(ControlsCommand::ToggleMute);
                            }
                            if widget_toggle_tile(
                                ui,
                                Vec2::new(btn_w, 28.0 * s),
                                "Sound",
                                IconKind::Headphones,
                                active_popup == Some(ControlPopupKind::Audio),
                                pal,
                                s,
                            ) {
                                let next = if active_popup == Some(ControlPopupKind::Audio) {
                                    None
                                } else {
                                    Some(ControlPopupKind::Audio)
                                };
                                set_active_control_popup(next);
                            }
                        });
                    });
                });
            }
            WidgetControlsLayout::CompactToggles => {
                let btn_w = (main_rect.width() - 18.0 * s) / 4.0;
                let btn_h = main_rect.height();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    for (lbl, icon, active, cmd, pk) in [
                        (
                            "Wi-Fi",
                            IconKind::Wifi,
                            snap.wifi_enabled,
                            ControlsCommand::ToggleWifi,
                            Some(ControlPopupKind::Wifi),
                        ),
                        (
                            "BT",
                            IconKind::Bluetooth,
                            snap.bt_enabled,
                            ControlsCommand::ToggleBluetooth,
                            Some(ControlPopupKind::Bluetooth),
                        ),
                        (
                            "Audio",
                            IconKind::Volume,
                            !snap.muted,
                            ControlsCommand::ToggleMute,
                            Some(ControlPopupKind::Audio),
                        ),
                        (
                            "Night",
                            IconKind::Moon,
                            snap.night_light_enabled,
                            ControlsCommand::ToggleNightLight,
                            None,
                        ),
                    ] {
                        if widget_toggle_tile(ui, Vec2::new(btn_w, btn_h), lbl, icon, active, pal, s)
                        {
                            if let Some(pkind) = pk {
                                let next = if active_popup == Some(pkind) {
                                    None
                                } else {
                                    Some(pkind)
                                };
                                set_active_control_popup(next);
                            } else {
                                dispatch_widget_control(cmd);
                            }
                        }
                    }
                });
            }
            WidgetControlsLayout::SliderFocus => {
                if let Some(v) = cc_capsule_slider(ui, "Volume", IconKind::Volume, snap.volume_pct, pal, s) {
                    dispatch_widget_control(ControlsCommand::SetVolume(v));
                }
                ui.add_space(6.0 * s);
                if let Some(b) = cc_capsule_slider(
                    ui,
                    "Bright",
                    IconKind::Sun,
                    snap.brightness_pct.unwrap_or(100),
                    pal,
                    s,
                ) {
                    dispatch_widget_control(ControlsCommand::SetBrightness(b));
                }
                ui.add_space(6.0 * s);
                let btn_w = (main_rect.width() - 6.0 * s) * 0.5;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    if widget_toggle_tile(
                        ui,
                        Vec2::new(btn_w, 26.0 * s),
                        if snap.muted { "Unmute" } else { "Mute" },
                        IconKind::Volume,
                        !snap.muted,
                        pal,
                        s,
                    ) {
                        dispatch_widget_control(ControlsCommand::ToggleMute);
                    }
                    if widget_toggle_tile(
                        ui,
                        Vec2::new(btn_w, 26.0 * s),
                        "Wi-Fi ▾",
                        IconKind::Wifi,
                        snap.wifi_enabled,
                        pal,
                        s,
                    ) {
                        let next = if active_popup == Some(ControlPopupKind::Wifi) {
                            None
                        } else {
                            Some(ControlPopupKind::Wifi)
                        };
                        set_active_control_popup(next);
                    }
                });
            }
            WidgetControlsLayout::MinimalBar => {
                let btn_w = (main_rect.width() - 18.0 * s) / 4.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    for (icon, active, cmd, pk) in [
                        (
                            IconKind::Wifi,
                            snap.wifi_enabled,
                            ControlsCommand::ToggleWifi,
                            Some(ControlPopupKind::Wifi),
                        ),
                        (
                            IconKind::Bluetooth,
                            snap.bt_enabled,
                            ControlsCommand::ToggleBluetooth,
                            Some(ControlPopupKind::Bluetooth),
                        ),
                        (
                            IconKind::Volume,
                            !snap.muted,
                            ControlsCommand::ToggleMute,
                            Some(ControlPopupKind::Audio),
                        ),
                        (
                            IconKind::Moon,
                            snap.night_light_enabled,
                            ControlsCommand::ToggleNightLight,
                            None,
                        ),
                    ] {
                        if widget_icon_only_tile(
                            ui,
                            Vec2::new(btn_w, main_rect.height()),
                            icon,
                            active,
                            pal,
                            s,
                        ) {
                            if let Some(pkind) = pk {
                                let next = if active_popup == Some(pkind) {
                                    None
                                } else {
                                    Some(pkind)
                                };
                                set_active_control_popup(next);
                            } else {
                                dispatch_widget_control(cmd);
                            }
                        }
                    }
                });
            }
        }
    });

    // Interactive Control Center Popup Drawer (Wi-Fi / Bluetooth / Sound Output)
    if let Some(popup_kind) = active_popup {
        let popup_rect = Rect::from_min_max(
            Pos2::new(inner.left(), main_rect.bottom() + 8.0 * s),
            inner.max,
        );
        if popup_rect.height() > 24.0 {
            ui.painter()
                .rect_filled(popup_rect, CornerRadius::same(14), pal.well);
            let p_inner = popup_rect.shrink2(Vec2::new(10.0 * s, 8.0 * s));
            ui.scope_builder(egui::UiBuilder::new().max_rect(p_inner), |ui| {
                ui.set_clip_rect(p_inner);
                let (title, master_on, master_cmd) = match popup_kind {
                    ControlPopupKind::Wifi => ("Wi-Fi", snap.wifi_enabled, ControlsCommand::ToggleWifi),
                    ControlPopupKind::Bluetooth => {
                        ("Bluetooth", snap.bt_enabled, ControlsCommand::ToggleBluetooth)
                    }
                    ControlPopupKind::Audio => ("Sound Output", !snap.muted, ControlsCommand::ToggleMute),
                };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .size(11.5 * s)
                            .strong()
                            .color(pal.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close_r = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("×").size(12.0 * s).color(pal.muted),
                                )
                                .frame(false),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if close_r.clicked() {
                            set_active_control_popup(None);
                        }
                        let toggle_lbl = if master_on { "ON" } else { "OFF" };
                        let toggle_col = if master_on {
                            Color32::from_rgb(48, 209, 88)
                        } else {
                            pal.muted
                        };
                        let tog_r = ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(toggle_lbl)
                                        .size(9.5 * s)
                                        .strong()
                                        .color(toggle_col),
                                )
                                .fill(Color32::from_rgba_unmultiplied(
                                    toggle_col.r(),
                                    toggle_col.g(),
                                    toggle_col.b(),
                                    32,
                                ))
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if tog_r.clicked() {
                            dispatch_widget_control(master_cmd);
                        }
                    });
                });
                ui.add_space(4.0 * s);
                egui::ScrollArea::vertical()
                    .id_salt(("cc_popup_scroll", title))
                    .max_height((p_inner.height() - 26.0 * s).max(20.0))
                    .show(ui, |ui| match popup_kind {
                        ControlPopupKind::Wifi => {
                            if snap.wifi_networks.is_empty() {
                                ui.label(
                                    egui::RichText::new("Scanning Wi-Fi networks...")
                                        .size(10.0 * s)
                                        .color(pal.muted),
                                );
                            } else {
                                for net in snap.wifi_networks.iter().take(6) {
                                    let label = format!("{} ({}%)", net.ssid, net.signal);
                                    if popup_list_row(ui, &label, net.connected, pal, s) {
                                        if net.connected {
                                            dispatch_widget_control(ControlsCommand::DisconnectWifi(
                                                net.ssid.clone(),
                                            ));
                                        } else {
                                            dispatch_widget_control(ControlsCommand::ConnectWifi(
                                                net.clone(),
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                        ControlPopupKind::Bluetooth => {
                            if snap.bt_devices.is_empty() {
                                ui.label(
                                    egui::RichText::new("No Bluetooth devices found")
                                        .size(10.0 * s)
                                        .color(pal.muted),
                                );
                            } else {
                                for dev in snap.bt_devices.iter().take(6) {
                                    if popup_list_row(ui, &dev.name, dev.connected, pal, s) {
                                        let cmd = if dev.connected {
                                            ControlsCommand::DisconnectBluetooth(dev.id.clone())
                                        } else {
                                            ControlsCommand::ConnectBluetooth(dev.id.clone())
                                        };
                                        dispatch_widget_control(cmd);
                                    }
                                }
                            }
                        }
                        ControlPopupKind::Audio => {
                            if snap.audio_outputs.is_empty() {
                                ui.label(
                                    egui::RichText::new("No audio output devices")
                                        .size(10.0 * s)
                                        .color(pal.muted),
                                );
                            } else {
                                for sink in snap.audio_outputs.iter().take(6) {
                                    if popup_list_row(ui, &sink.name, sink.is_default, pal, s) {
                                        dispatch_widget_control(ControlsCommand::SelectAudioOutput(
                                            sink.id.clone(),
                                        ));
                                    }
                                }
                            }
                        }
                    });
            });
        }
    }
}

fn popup_list_row(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    pal: &WidgetPalette,
    s: f32,
) -> bool {
    crate::ui::fonts::ensure_fallback_fonts_for_text(ui.ctx(), label);
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0 * s), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if active {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(7),
            Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 44),
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(7), pal.sheen);
    }
    let dot_c = Pos2::new(rect.left() + 10.0 * s, rect.center().y);
    if active {
        ui.painter().circle_filled(dot_c, 3.0 * s, pal.accent);
    } else {
        ui.painter().circle_stroke(dot_c, 3.0 * s, Stroke::new(1.0 * s, pal.muted));
    }
    let text_x = rect.left() + 18.0 * s;
    let wrap_w = (rect.right() - text_x - 6.0 * s).max(40.0);
    let galley = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(10.0 * s),
        if active { pal.text } else { pal.muted },
        wrap_w,
    );
    let pos = Pos2::new(text_x, rect.center().y - galley.size().y * 0.5);
    ui.painter()
        .with_clip_rect(rect.shrink2(Vec2::new(2.0, 1.0)))
        .galley(pos, galley, Color32::TRANSPARENT);
    resp.clicked()
}

fn cc_capsule_slider(
    ui: &mut egui::Ui,
    label: &str,
    icon: IconKind,
    pct: u8,
    pal: &WidgetPalette,
    s: f32,
) -> Option<u8> {
    let w = ui.available_width();
    let h = 36.0 * s;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let r = (h * 0.42).round().clamp(8.0, 16.0) as u8;
    ui.painter().rect_filled(rect, CornerRadius::same(r), pal.well);
    let frac = (pct as f32 / 100.0).clamp(0.0, 1.0);
    let fill_w = (rect.width() * frac).max(h * 0.85);
    let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w.min(rect.width()), rect.height()));
    let fill_col = if pal.is_light {
        Color32::from_rgba_unmultiplied(255, 255, 255, 220)
    } else {
        Color32::from_rgba_unmultiplied(242, 245, 252, 210)
    };
    ui.painter().rect_filled(fill_rect, CornerRadius::same(r), fill_col);
    let fg_on_fill = Color32::from_rgb(20, 24, 34);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + 14.0 * s, rect.center().y),
            Vec2::splat(13.0 * s),
        ),
        icon,
        fg_on_fill,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 26.0 * s, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(9.5 * s),
        if frac > 0.48 { fg_on_fill } else { pal.text },
    );
    ui.painter().text(
        Pos2::new(rect.right() - 10.0 * s, rect.center().y),
        Align2::RIGHT_CENTER,
        format!("{pct}%"),
        FontId::monospace(9.5 * s),
        if frac > 0.82 { fg_on_fill } else { pal.muted },
    );
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let new_frac = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        return Some((new_frac * 100.0).round() as u8);
    }
    None
}

fn widget_toggle_tile(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    icon: IconKind,
    active: bool,
    pal: &WidgetPalette,
    s: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if active {
        pal.accent
    } else if resp.hovered() {
        pal.sheen
    } else {
        pal.well
    };
    let fg = if active {
        if pal.is_light {
            Color32::WHITE
        } else {
            Color32::from_rgb(14, 16, 22)
        }
    } else {
        pal.text
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + 13.0 * s, rect.center().y),
            Vec2::splat(12.0 * s),
        ),
        icon,
        fg,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 24.0 * s, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.5 * s),
        fg,
    );
    resp.clicked()
}

fn widget_icon_only_tile(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: IconKind,
    active: bool,
    pal: &WidgetPalette,
    s: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let fill = if active {
        pal.accent
    } else if resp.hovered() {
        pal.sheen
    } else {
        pal.well
    };
    let fg = if active {
        if pal.is_light {
            Color32::WHITE
        } else {
            Color32::from_rgb(14, 16, 22)
        }
    } else {
        pal.text
    };
    ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(14.0 * s)),
        icon,
        fg,
    );
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_clock_sizes_scale_with_layout_and_seconds() {
        let mut cfg = Config {
            desktop_clock_enabled: true,
            ..Config::default()
        };
        let minimal = estimate_desktop_clock_size(&cfg);
        cfg.desktop_clock_show_seconds = true;
        let with_secs = estimate_desktop_clock_size(&cfg);
        assert!(with_secs.x > minimal.x);

        cfg.desktop_clock_layout = DesktopClockLayout::Stacked;
        let stacked = estimate_desktop_clock_size(&cfg);
        assert!(stacked.y > minimal.y);

        cfg.desktop_clock_layout = DesktopClockLayout::CompactPill;
        let pill = estimate_desktop_clock_size(&cfg);
        assert!(pill.y < minimal.y);
    }

    #[test]
    fn per_widget_positions_are_independent() {
        let mut cfg = Config::default();
        DesktopWidgetKind::Clock.set_position(&mut cfg, 111.0, 222.0);
        DesktopWidgetKind::Visualizer.set_position(&mut cfg, 333.0, 444.0);
        assert_eq!(DesktopWidgetKind::Clock.position(&cfg), (111.0, 222.0));
        assert_eq!(
            DesktopWidgetKind::Visualizer.position(&cfg),
            (333.0, 444.0)
        );
        assert_ne!(
            DesktopWidgetKind::Calendar.position(&cfg),
            DesktopWidgetKind::Clock.position(&cfg)
        );
    }

    #[test]
    fn derive_tinted_surface_rgb_blends_cleanly_in_dark_and_light() {
        let dark = derive_tinted_surface_rgb([200, 100, 40], false);
        assert!(dark[0] > dark[2]);
        assert!(dark[0] < 120);

        let light = derive_tinted_surface_rgb([40, 80, 220], true);
        assert!(light[2] > light[0]);
        assert!(light[0] > 180);
    }

    #[test]
    fn apply_widget_context_action_updates_all_settings() {
        let mut cfg = Config::default();
        assert!(apply_widget_context_action(
            WidgetContextAction::SetColorSource(crate::config::WidgetColorSource::Wallpaper),
            &mut cfg
        ));
        assert_eq!(
            cfg.widget_color_source,
            crate::config::WidgetColorSource::Wallpaper
        );
        assert!(apply_widget_context_action(
            WidgetContextAction::ScaleDelta(DesktopWidgetKind::Clock, 0.1),
            &mut cfg
        ));
        assert!((cfg.desktop_clock_scale - 1.1).abs() < 0.001);
        assert!(apply_widget_context_action(
            WidgetContextAction::ToggleLock,
            &mut cfg
        ));
        assert!(cfg.desktop_clock_locked);
    }
}
