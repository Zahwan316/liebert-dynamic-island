use std::sync::{Arc, mpsc};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::calendar_types::CalendarEvent;
use crate::lyrics::LyricsData;
use crate::state::{ListenerStatus, NotificationItem};

pub mod light;
pub use light::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumArt {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub dominant_rgb: Option<[u8; 3]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTrack {
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub album_art: Option<Arc<AlbumArt>>,
    pub updated_at: Instant,
}

pub const NOTIF_ICON_SIZE: u32 = 28;

pub fn decode_notification_icon_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(8 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let resized = img.resize_exact(
        NOTIF_ICON_SIZE,
        NOTIF_ICON_SIZE,
        image::imageops::FilterType::Triangle,
    );
    drop(img);
    Some(resized.into_rgba8().into_raw())
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn decode_raw_notification_image(
    width: i32,
    height: i32,
    rowstride: i32,
    has_alpha: bool,
    bits_per_sample: i32,
    channels: i32,
    data: &[u8],
) -> Option<Vec<u8>> {
    if width <= 0
        || height <= 0
        || width > 1024
        || height > 1024
        || bits_per_sample != 8
        || rowstride <= 0
    {
        return None;
    }
    let expected_channels = if has_alpha { 4 } else { 3 };
    if channels != expected_channels {
        return None;
    }
    let w = width as usize;
    let h = height as usize;
    let stride = rowstride as usize;
    let ch = channels as usize;
    if stride < w.checked_mul(ch)? || data.len() < stride.checked_mul(h - 1)?.checked_add(w * ch)? {
        return None;
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let row = &data[y * stride..y * stride + w * ch];
        for px in row.chunks_exact(ch) {
            let a = if has_alpha { px[3] } else { 255 };
            rgba.extend_from_slice(&[px[0], px[1], px[2], a]);
        }
    }
    let img = image::RgbaImage::from_raw(width as u32, height as u32, rgba)?;
    let resized = image::imageops::resize(
        &img,
        NOTIF_ICON_SIZE,
        NOTIF_ICON_SIZE,
        image::imageops::FilterType::Triangle,
    );
    Some(resized.into_raw())
}

pub fn decode_album_art(bytes: &[u8]) -> Option<Arc<AlbumArt>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    // Cover URLs are commonly 1280–1500 px (YouTube Music maxres, Apple Music, Tidal), so
    // rejecting them here made Linux covers disappear. Keep the old decode ceiling; the RAM
    // saving comes from the 128×128 output, not from refusing valid sources.
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let resized = img.resize(128, 128, image::imageops::FilterType::Triangle);
    drop(img);
    let rgba_img = resized.into_rgba8();
    let width = rgba_img.width() as usize;
    let height = rgba_img.height() as usize;
    let rgba = rgba_img.into_raw();
    let dominant_rgb = extract_dominant_accent(&rgba);
    Some(Arc::new(AlbumArt {
        width,
        height,
        rgba,
        dominant_rgb,
    }))
}

pub fn extract_dominant_accent(rgba: &[u8]) -> Option<[u8; 3]> {
    let mut sum_r = 0.0f64;
    let mut sum_g = 0.0f64;
    let mut sum_b = 0.0f64;
    let mut weight_sum = 0.0f64;

    for &[r, g, b, a] in rgba.as_chunks::<4>().0.iter().step_by(4) {
        if a < 180 {
            continue;
        }
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        if max_c < 45 {
            continue;
        }
        let sat = (max_c - min_c) as f64 / max_c as f64;
        if sat < 0.22 {
            continue;
        }
        let w = sat * (max_c as f64 / 255.0);
        sum_r += r as f64 * w;
        sum_g += g as f64 * w;
        sum_b += b as f64 * w;
        weight_sum += w;
    }

    if weight_sum <= 0.0 {
        return None;
    }

    let mut r = sum_r / weight_sum;
    let mut g = sum_g / weight_sum;
    let mut b = sum_b / weight_sum;
    let peak = r.max(g).max(b);
    if peak > 0.0 && peak < 180.0 {
        let boost = 180.0 / peak;
        r = (r * boost).min(255.0);
        g = (g * boost).min(255.0);
        b = (b * boost).min(255.0);
    }

    Some([r.round() as u8, g.round() as u8, b.round() as u8])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaCommand {
    TogglePlayPause,
    Next,
    Previous,
    SetShuffle(bool),
    SetRepeat(RepeatMode),
    SeekMs(u64),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullscreenState {
    pub exclusive: bool,
    pub windowed: bool,
    pub app_name: String,
    pub pid: Option<u32>,
    pub is_game: bool,
    pub xwayland: bool,
    pub x11_window_id: Option<u32>,
}

static LATEST_FOREGROUND: std::sync::OnceLock<std::sync::Mutex<FullscreenState>> =
    std::sync::OnceLock::new();

#[allow(dead_code)]
pub fn update_foreground_cache(fs: FullscreenState) {
    let lock = LATEST_FOREGROUND.get_or_init(|| std::sync::Mutex::new(FullscreenState::default()));
    if let Ok(mut guard) = lock.lock() {
        *guard = fs;
    }
}

pub fn snapshot_foreground() -> FullscreenState {
    LATEST_FOREGROUND
        .get_or_init(|| std::sync::Mutex::new(FullscreenState::default()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

const NON_GAME_APPS: &[&str] = &[
    "firefox",
    "chrome",
    "chromium",
    "brave",
    "msedge",
    "edge",
    "opera",
    "vivaldi",
    "zen-browser",
    "zenbrowser",
    "vlc",
    "mpv",
    "celluloid",
    "totem",
    "obs",
    "obs64",
    "obs32",
    "discord",
    "slack",
    "telegram",
    "whatsapp",
    "teams",
    "ms-teams",
    "zoom",
    "code",
    "cursor",
    "zed",
    "devenv",
    "rider64",
    "idea64",
    "clion64",
    "kitty",
    "alacritty",
    "wezterm",
    "wezterm-gui",
    "foot",
    "konsole",
    "gnome-terminal",
    "windowsterminal",
    "explorer",
    "dolphin",
    "nautilus",
    "thunar",
    "libreoffice",
    "soffice",
    "winword",
    "excel",
    "powerpnt",
    "notepad",
    "notepad++",
    "gimp",
    "blender",
    "inkscape",
    "resolve",
    "premiere",
    "spotify",
    "dwm",
    "taskmgr",
    "mmc",
    "searchhost",
    "shellexperiencehost",
    "startmenuexperiencehost",
    "applicationframehost",
    "systemsettings",
    "steamwebhelper",
    "epicwebhelper",
    "riotclientux",
    "rtss",
    "msiafterburner",
    "liebert-dynamic-island",
];

/// Returns whether `app_name` (process image name or WM_CLASS) is a known desktop/non-game utility.
pub fn is_known_non_game_app(app_name: &str) -> bool {
    let app_lc = app_name.trim().to_ascii_lowercase();
    if app_lc.is_empty() {
        return false;
    }
    let stem = app_lc.strip_suffix(".exe").unwrap_or(&app_lc);
    // Avoid substring false positives like "zen" matching "ZenlessZoneZero.exe" or
    // "foot" matching "eFootball.exe"; match whole stem or delimited prefixes only.
    NON_GAME_APPS.iter().any(|&ng| {
        stem == ng
            || stem.starts_with(&format!("{ng}-"))
            || stem.starts_with(&format!("{ng}_"))
            || stem.starts_with(&format!("{ng} "))
    }) || matches!(app_lc.as_str(), "zen" | "zen.exe")
}

pub fn is_game_process(
    app_name: &str,
    exe_or_cmdline: &str,
    title: &str,
    exclusive: bool,
    d3d_fullscreen: bool,
) -> bool {
    if is_known_non_game_app(app_name) {
        return false;
    }
    if d3d_fullscreen {
        return true;
    }
    let app_lc = app_name.trim().to_ascii_lowercase();
    let cmd_lc = exe_or_cmdline.to_ascii_lowercase();
    let title_lc = title.to_ascii_lowercase();

    const GAME_MARKERS: &[&str] = &[
        "steam_app_",
        "steamapps\\common",
        "steamapps/common",
        "epic games",
        "riot games",
        "hoyoverse",
        "mihoyo",
        "gog galaxy",
        "gog games",
        "xboxgames",
        "ea games",
        "ubisoft",
        "rockstar games",
        "battle.net",
        "games\\",
        "\\games\\",
        "/games/",
        "\\game\\",
        "-win64-shipping",
        "-win32-shipping",
        "proton",
        "wine",
        "gamescope",
        "lutris",
        "heroic",
        "mangohud",
        "dxvk",
        "vkd3d",
        "pcsx2",
        "rpcs3",
        "dolphin-emu",
        "ryujinx",
        "cemu",
        "retroarch",
        "minecraft",
        "cs2",
        "dota2",
        "valorant",
        "eldenring",
        "sekiro",
        "darksouls",
        "cyberpunk",
        "genshin",
        "yuanshen",
        "starrail",
        "honkai",
        "zenless",
        "wuthering",
        "client-win64",
        "fortnite",
        "overwatch",
        "r5apex",
        "league of legends",
        "helldivers",
        "bg3",
        "palworld",
        "rocketleague",
        "terraria",
        "stardew",
        "factorio",
        "hollow_knight",
        "osu!",
        "osu",
        "roblox",
        "pubg",
        "gta5",
        "rdr2",
        "fivem",
        "naraka",
        "marvelrivals",
        "thefinals",
        "deltaforce",
        "pathofexile",
        "diablo",
        "warframe",
        "destiny2",
        "rustclient",
        "escapefromtarkov",
        "beamng",
        "forza",
        "efootball",
        "fc24",
        "fc25",
        "balatro",
        "phasmophobia",
        "lethal company",
        "monsterhunter",
        "mhwilds",
        "hl2",
        "left4dead",
        "portal2",
    ];
    if GAME_MARKERS
        .iter()
        .any(|&m| app_lc.contains(m) || cmd_lc.contains(m) || title_lc.contains(m))
    {
        return true;
    }
    exclusive && !app_lc.is_empty()
}

pub fn app_matches_exclusion_list(app_name: &str, excluded: &[String]) -> bool {
    let app_lc = app_name.trim().to_ascii_lowercase();
    if app_lc.is_empty() {
        return false;
    }
    let app_stem = app_lc.strip_suffix(".exe").unwrap_or(&app_lc);
    excluded.iter().any(|item| {
        let ex_lc = item.trim().to_ascii_lowercase();
        if ex_lc.is_empty() {
            return false;
        }
        let ex_stem = ex_lc.strip_suffix(".exe").unwrap_or(&ex_lc);
        app_lc == ex_lc || app_stem == ex_stem || app_lc.contains(&ex_lc)
    })
}

pub fn should_hide_for_fullscreen_state(
    hide_exclusive: bool,
    hide_windowed: bool,
    keep_visible_in_games: bool,
    excluded_apps: &[String],
    fs: &FullscreenState,
    recording: bool,
) -> bool {
    if !hide_exclusive || recording {
        return false;
    }
    if keep_visible_in_games && fs.is_game {
        return false;
    }
    if app_matches_exclusion_list(&fs.app_name, excluded_apps) {
        return false;
    }
    fs.exclusive || (hide_windowed && fs.windowed)
}

#[derive(Debug, Clone)]
pub enum PlatformEvent {
    Notification(NotificationItem),
    Removed(String),
    Status(ListenerStatus),
    Media(Option<MediaTrack>),
    Fullscreen(FullscreenState),
    LyricsLoaded {
        artist: String,
        title: String,
        lyrics: LyricsData,
    },
    CalendarUpdated(Result<Vec<CalendarEvent>, String>),
    #[cfg_attr(not(windows), allow(dead_code))]
    SystemMetrics(crate::sysmon::SystemMetrics),
    PrivacyActivity {
        mic_active: bool,
        camera_active: bool,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct TaskbarGeometry {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub tray_left: Option<i32>,
    pub dpi_scale: f32,
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn query_taskbar_geometry() -> Option<TaskbarGeometry> {
    #[cfg(windows)]
    return windows::query_taskbar_geometry();

    #[cfg(not(windows))]
    None
}

#[derive(Debug, Clone, Copy)]
pub struct CursorScreenInfo {
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub screen_x: f32,
    pub screen_y: f32,
    pub screen_w: f32,
    pub screen_h: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct HoverPollInput<'a> {
    pub window_title: &'a str,
    pub ctx_hovered: bool,
    pub pointer_busy: bool,
    pub currently_hovered: bool,
    pub visible: bool,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub animating: bool,
    pub top_offset_px: f32,
    pub trigger_width_px: f32,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub pixels_per_point: f32,
}

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub mod windows_overlay;

#[cfg(windows)]
pub mod windows_settings;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "linux")]
pub mod wayland_layer;

#[cfg(target_os = "linux")]
pub mod wayland_settings;

pub fn spawn_listener(tx: mpsc::Sender<PlatformEvent>, on_wake: Arc<dyn Fn() + Send + Sync>) {
    #[cfg(windows)]
    windows::spawn_listener(tx, on_wake);

    #[cfg(target_os = "linux")]
    linux::spawn_listener(tx, on_wake);

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = tx.send(PlatformEvent::Status(ListenerStatus::Error(
            "Unsupported OS".to_owned(),
        )));
        on_wake();
    }
}

pub fn spawn_media_listener(
    tx: mpsc::Sender<PlatformEvent>,
    cmd_rx: mpsc::Receiver<MediaCommand>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    #[cfg(windows)]
    windows::spawn_media_listener(tx, cmd_rx, on_wake);

    #[cfg(target_os = "linux")]
    linux::spawn_media_listener(tx, cmd_rx, on_wake);

    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (tx, cmd_rx, on_wake);
}

pub fn spawn_fullscreen_watcher(
    tx: mpsc::Sender<PlatformEvent>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    #[cfg(windows)]
    windows::spawn_fullscreen_watcher(tx, on_wake);

    #[cfg(target_os = "linux")]
    linux::spawn_fullscreen_watcher(tx, on_wake);

    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (tx, on_wake);
}

pub fn run_notification_spike() -> Result<String, String> {
    #[cfg(windows)]
    return windows::run_notification_spike();

    #[cfg(target_os = "linux")]
    return linux::run_notification_spike();

    #[cfg(not(any(windows, target_os = "linux")))]
    Err("Notification spike is only supported on Windows and Linux".to_owned())
}

#[cfg_attr(windows, allow(dead_code))]
pub fn overlay_resizable() -> bool {
    #[cfg(target_os = "linux")]
    return true;

    #[cfg(not(target_os = "linux"))]
    false
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn should_send_outer_position() -> bool {
    #[cfg(target_os = "linux")]
    return linux::should_send_outer_position();

    #[cfg(not(target_os = "linux"))]
    true
}

pub fn primary_monitor_logical_width(pixels_per_point: f32) -> f32 {
    #[cfg(windows)]
    return windows::primary_monitor_logical_width(pixels_per_point);

    #[cfg(target_os = "linux")]
    return linux::primary_monitor_logical_width(pixels_per_point);

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = pixels_per_point;
        1920.0
    }
}

#[cfg_attr(windows, allow(dead_code))]
pub fn prepare_overlay_rules(window_title: &str, top_offset_px: f32) {
    #[cfg(target_os = "linux")]
    linux::prepare_overlay_rules(window_title, top_offset_px);

    #[cfg(not(target_os = "linux"))]
    let _ = (window_title, top_offset_px);
}

pub fn apply_overlay_window_setup(window_title: &str) -> bool {
    #[cfg(windows)]
    {
        windows::apply_no_activate_hook(window_title);
        true
    }

    #[cfg(target_os = "linux")]
    {
        linux::apply_no_activate_hook(window_title)
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = window_title;
        true
    }
}

// Legacy eframe-era helper; the native Windows layered overlay manages visibility itself.
#[allow(dead_code)]
pub fn set_overlay_visible(window_title: &str, visible: bool) -> bool {
    #[cfg(windows)]
    {
        windows::set_overlay_visible(window_title, visible);
        true
    }

    #[cfg(not(windows))]
    {
        let _ = (window_title, visible);
        false
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn set_overlay_click_through(window_title: &str, passthrough: bool) {
    #[cfg(windows)]
    windows::set_overlay_click_through(window_title, passthrough);

    #[cfg(not(windows))]
    let _ = (window_title, passthrough);
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn pin_window_top_y(window_title: &str, target_y_px: i32) {
    #[cfg(windows)]
    windows::pin_window_top_y(window_title, target_y_px);

    #[cfg(not(windows))]
    let _ = (window_title, target_y_px);
}

pub fn ensure_overlay_topmost(window_title: &str, force: bool) {
    #[cfg(target_os = "linux")]
    linux::ensure_overlay_topmost(window_title, force);

    #[cfg(not(target_os = "linux"))]
    let _ = (window_title, force);
}

/// Floats/pins the docked guide browser over the expanded card. Only Hyprland exposes a
/// scriptable foreign-window API; other Linux compositors keep the Chromium-provided
/// geometry, and Windows positions the HWND directly, so this facade is Linux-only.
#[cfg(target_os = "linux")]
pub fn dock_guide_browser(pid: u32, x: f32, y: f32, width: f32, height: f32) {
    linux::dock_guide_browser(pid, x, y, width, height);
}

pub fn sync_overlay_window(
    window_title: &str,
    x_logical: f32,
    y_logical: f32,
    w_logical: f32,
    h_logical: f32,
    notch_dock_mode: bool,
) {
    #[cfg(windows)]
    windows::sync_overlay_window(
        window_title,
        x_logical,
        y_logical,
        w_logical,
        h_logical,
        notch_dock_mode,
    );

    #[cfg(target_os = "linux")]
    linux::sync_overlay_window(
        window_title,
        x_logical,
        y_logical,
        w_logical,
        h_logical,
        notch_dock_mode,
    );

    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (
        window_title,
        x_logical,
        y_logical,
        w_logical,
        h_logical,
        notch_dock_mode,
    );
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_cursor_in_screen_rect(
    left_px: i32,
    top_px: i32,
    right_px: i32,
    bottom_px: i32,
) -> Option<bool> {
    #[cfg(windows)]
    return windows::is_cursor_in_screen_rect(left_px, top_px, right_px, bottom_px);

    #[cfg(not(windows))]
    {
        let _ = (left_px, top_px, right_px, bottom_px);
        None
    }
}

pub fn cursor_screen_info(pixels_per_point: f32) -> Option<CursorScreenInfo> {
    #[cfg(windows)]
    return windows::cursor_screen_info(pixels_per_point);

    #[cfg(target_os = "linux")]
    return linux::cursor_screen_info(pixels_per_point);

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = pixels_per_point;
        None
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_cursor_in_top_trigger(
    top_offset_px: f32,
    trigger_width_px: f32,
    pixels_per_point: f32,
) -> Option<bool> {
    #[cfg(windows)]
    return windows::is_cursor_in_top_trigger(top_offset_px, trigger_width_px, pixels_per_point);

    #[cfg(target_os = "linux")]
    return linux::is_cursor_in_top_trigger(top_offset_px, trigger_width_px, pixels_per_point);

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (top_offset_px, trigger_width_px, pixels_per_point);
        None
    }
}

/// Dispatches pending OS window/tray messages on the current thread (needed by Windows headless daemon).
pub fn pump_os_events() {
    #[cfg(windows)]
    windows::pump_os_events();
}

#[cfg_attr(windows, allow(dead_code))]
pub fn detect_overlay_hover(input: HoverPollInput<'_>) -> bool {
    #[cfg(windows)]
    return windows::detect_overlay_hover(input);

    #[cfg(target_os = "linux")]
    return linux::detect_overlay_hover(input);

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        input.visible && (input.pointer_busy || input.ctx_hovered)
    }
}

#[allow(dead_code)] // Polled asynchronously by Windows fullscreen watcher; retained for Linux compatibility.
pub fn is_foreground_fullscreen() -> bool {
    #[cfg(windows)]
    return windows::is_foreground_fullscreen();

    #[cfg(target_os = "linux")]
    return linux::is_foreground_fullscreen();

    #[cfg(not(any(windows, target_os = "linux")))]
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_dominant_accent_picks_vibrant_color_and_skips_grayscale() {
        let mut rgba = Vec::new();
        for _ in 0..80 {
            rgba.extend_from_slice(&[250, 250, 250, 255]);
        }
        for _ in 0..20 {
            rgba.extend_from_slice(&[215, 70, 78, 255]);
        }
        let accent = extract_dominant_accent(&rgba).expect("red accent");
        assert!(accent[0] > 180 && accent[1] < 110 && accent[2] < 120);

        let gray = [180, 180, 180, 255].repeat(32);
        assert_eq!(extract_dominant_accent(&gray), None);
    }

    #[test]
    fn decode_album_art_accepts_common_large_cover_resolutions() {
        // YouTube Music `maxresdefault.jpg` is 1280x720; a 1024 px decode cap made
        // Linux album covers disappear entirely.
        let rgb = image::RgbImage::from_fn(1280, 720, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])
        });
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode(rgb.as_raw(), 1280, 720, image::ColorType::Rgb8.into())
            .expect("encode jpeg");
        let art = decode_album_art(&bytes).expect("decode 1280x720 cover");
        assert_eq!((art.width, art.height), (128, 72));
        assert_eq!(art.rgba.len(), 128 * 72 * 4);
    }

    #[test]
    fn fullscreen_exclusions_and_game_detection_behave_accurately() {
        assert!(is_game_process(
            "cs2.exe",
            r"C:\Games\steamapps\common\cs2.exe",
            "Counter-Strike 2",
            true,
            true
        ));
        assert!(!is_game_process(
            "firefox",
            "/usr/bin/firefox",
            "YouTube",
            true,
            false
        ));
        assert!(!is_game_process(
            "mpv",
            "/usr/bin/mpv movie.mkv",
            "mpv",
            true,
            false
        ));

        let game_fs = FullscreenState {
            exclusive: true,
            windowed: true,
            app_name: "cs2.exe".to_owned(),
            pid: Some(4242),
            is_game: true,
            xwayland: false,
            x11_window_id: None,
        };
        assert!(should_hide_for_fullscreen_state(
            true,
            true,
            false,
            &[],
            &game_fs,
            false
        ));
        assert!(!should_hide_for_fullscreen_state(
            true,
            true,
            false,
            &["cs2".to_owned()],
            &game_fs,
            false
        ));
        assert!(!should_hide_for_fullscreen_state(
            true,
            true,
            true,
            &[],
            &game_fs,
            false
        ));

        assert!(is_game_process(
            "ZenlessZoneZero.exe",
            r"C:\Games\HoYoverse\ZenlessZoneZero.exe",
            "Zenless Zone Zero",
            false,
            false
        ));
        assert!(is_game_process(
            "eFootball.exe",
            r"D:\SteamLibrary\steamapps\common\eFootball\eFootball.exe",
            "eFootball",
            false,
            false
        ));
        assert!(is_game_process(
            "MyCustom-Win64-Shipping.exe",
            r"C:\Temp\MyCustom-Win64-Shipping.exe",
            "MyCustom",
            false,
            false
        ));
        assert!(is_game_process("", "", "VALORANT  ", false, false));
        assert!(!is_game_process(
            "Code.exe",
            r"C:\Users\u\AppData\Local\Programs\Microsoft VS Code\Code.exe",
            "project - Visual Studio Code",
            true,
            false
        ));
    }
}
