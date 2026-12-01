pub mod fonts;
mod icons;
mod settings;
#[cfg(not(windows))]
pub mod settings_eframe;
#[cfg(test)]
pub use fonts::apply_configured_fonts;
pub use fonts::{
    apply_configured_fonts_light, find_bold_sibling_font, load_font_blob, load_font_spec,
    lyrics_bold_family, lyrics_bold_font, ui_bold_font,
};
pub use settings::{SETTINGS_WINDOW_TITLE, SettingsIpcTarget, StandaloneSettingsApp};
pub mod soft_render;
pub mod taskbar;

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashSet, VecDeque};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use chrono::Datelike;
use egui::{
    self, Align2, Color32, ColorImage, CornerRadius, CursorIcon, FontId, Mesh, Pos2, Rect,
    RichText, Sense, Shape, Stroke, TextureHandle, TextureId, TextureOptions, Vec2,
    ViewportCommand,
    text::{LayoutJob, TextFormat},
};
use epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use epaint::{RectShape, Vertex, WHITE_UV};

use crate::battery::BatteryAlertTracker;
use crate::calendar::{
    CalendarCommand, CalendarEvent, format_countdown, format_local_time, upcoming_events,
};
use crate::clock::format_clock;
use crate::config::{
    BackgroundMaterial, Config, IdleDisplayMode, KaraokeAnimation, KaraokeLyricMode, SliderShape,
    TextAlign, ThemeMode,
};
use crate::controls::{ControlsCommand, SystemControlsSnapshot};
use crate::ipc::{DaemonSnapshot, UiToDaemon};
use crate::lyrics::{LyricsData, LyricsRequest, active_karaoke};
use crate::platform::{
    self, CjkScript, HoverPollInput, InstalledFont, MediaCommand, MediaTrack, PlatformEvent,
    RepeatMode,
};
use crate::pomodoro::{PomodoroPhase, PomodoroTimer};
use crate::sound;
use crate::state::{IslandState, IslandVisualState, ListenerStatus, NotificationItem};
use crate::sysmon::{SysmonCommand, SystemMetrics};
use crate::todo::TodoStore;
use crate::tray::{TrayAction, TrayController};
use crate::ui::icons::SettingsTab;
use crate::ui::icons::{
    IconKind, MascotMusicMotion, icon_button, paint_icon, paint_mascot_fx, paint_mascot_music,
};
pub use crate::ui::settings::run_standalone_settings;
use crate::ui::settings::{SettingsWindowState, render_settings_viewport};
use crate::updater::{
    self, UpdateCheckOutcome, UpdateInstallAction, UpdateReleaseInfo, UpdateWorkerMsg,
};

pub const WINDOW_TITLE: &str = "Liebert Dynamic Island";

pub fn app_icon_data() -> Arc<egui::IconData> {
    static ICON: std::sync::OnceLock<Arc<egui::IconData>> = std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        let image =
            image::load_from_memory(include_bytes!("../../assets/liebert-dynamic-island.png"))
                .expect("bundled app icon")
                .into_rgba8();
        let (width, height) = image.dimensions();
        Arc::new(egui::IconData {
            rgba: image.into_raw(),
            width,
            height,
        })
    })
    .clone()
}

/// Keep fired calendar alert keys for one day; recurring events must not grow the set forever.
const ALERT_RETENTION_SECS: i64 = 86_400;

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayBackendMode {
    Eframe,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    WaylandLayerShell,
    #[cfg_attr(not(windows), allow(dead_code))]
    WindowsLayered,
}

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub struct OverlayStep {
    pub visible: bool,
    pub size: Vec2,
    pub top_y: f32,
    pub repaint_after: Duration,
    pub want_exit: bool,
    pub open_settings_requested: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlsModal {
    Wifi,
    Bluetooth,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IslandTab {
    Overview,
    Notifications,
    Music,
    Todo,
    Calendar,
    Pomodoro,
    Controls,
    Screenshot,
    Discord,
    System,
    Battery,
}

impl IslandTab {
    fn label(self) -> &'static str {
        match self {
            Self::Overview => "HOME",
            Self::Notifications => "NOTIFICATIONS",
            Self::Music => "MUSIC",
            Self::Todo => "TASKS",
            Self::Calendar => "CALENDAR",
            Self::Pomodoro => "TIMER",
            Self::Controls => "CONTROLS",
            Self::Screenshot => "SCREENSHOT",
            Self::Discord => "DISCORD",
            Self::System => "SYSTEM",
            Self::Battery => "BATTERY",
        }
    }

    fn icon(self) -> IconKind {
        match self {
            Self::Overview => IconKind::Home,
            Self::Notifications => IconKind::Bell,
            Self::Music => IconKind::MusicNote,
            Self::Todo => IconKind::TodoCheck,
            Self::Calendar => IconKind::Calendar,
            Self::Pomodoro => IconKind::Timer,
            Self::Controls => IconKind::Controls,
            Self::Screenshot => IconKind::Screenshot,
            Self::Discord => IconKind::Discord,
            Self::System => IconKind::Cpu,
            Self::Battery => IconKind::Battery,
        }
    }
}

/// Tabs available in the current configuration, in Left/Right arrow order.
fn visible_tabs(config: &Config) -> Vec<IslandTab> {
    let mut tabs = vec![IslandTab::Overview, IslandTab::Notifications];
    if config.show_lyrics {
        tabs.push(IslandTab::Music);
    }
    if config.show_todo {
        tabs.push(IslandTab::Todo);
    }
    if config.show_calendar {
        tabs.push(IslandTab::Calendar);
    }
    if config.show_pomodoro {
        tabs.push(IslandTab::Pomodoro);
    }
    tabs.push(IslandTab::Controls);
    tabs.push(IslandTab::Screenshot);
    if config.show_discord_tab {
        tabs.push(IslandTab::Discord);
    }
    if config.show_battery {
        tabs.push(IslandTab::Battery);
    }
    tabs.push(IslandTab::System);
    tabs
}

fn navigate_tab(current: IslandTab, direction: i32, config: &Config) -> IslandTab {
    let tabs = visible_tabs(config);
    let Some(pos) = tabs.iter().position(|t| *t == current) else {
        return tabs[0];
    };
    let len = tabs.len() as i32;
    let next = (pos as i32 + direction).rem_euclid(len) as usize;
    tabs[next]
}

/// Fixed transparent window size big enough for the largest card, so hover/notch animations
/// never resize the OS window (the cause of open/close flicker).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn permanent_canvas_size(config: &Config) -> Vec2 {
    let s = config.scale;
    let ear_pad = (12.0 * s).ceil() * 2.0;
    let max_card_w = config.expanded_width.max(468.0);
    Vec2::new(
        (max_card_w * s + ear_pad).ceil(),
        (316.0 * s + config.top_offset_px.max(12.0)).ceil(),
    )
}

pub enum UiControlEvent {
    ConfigUpdated(Box<Config>),
    SetPaused(bool),
    OpenSettings,
    TestNotification,
    Shutdown,
}

pub struct AppChannels {
    pub event_rx: mpsc::Receiver<PlatformEvent>,
    pub lyrics_req_tx: mpsc::Sender<LyricsRequest>,
    pub media_cmd_tx: mpsc::Sender<MediaCommand>,
    pub calendar_cmd_tx: mpsc::Sender<CalendarCommand>,
    pub ui_ctrl_rx: Option<mpsc::Receiver<UiControlEvent>>,
    pub daemon_tx: Option<mpsc::Sender<UiToDaemon>>,
    pub sysmon_cmd_tx: Option<mpsc::Sender<SysmonCommand>>,
    pub controls_cmd_tx: Option<mpsc::Sender<ControlsCommand>>,
    pub controls_snap_rx: Option<mpsc::Receiver<SystemControlsSnapshot>>,
}

#[derive(Debug, Clone, Default)]
struct PillLyricTransition {
    active_key: Option<(String, String, usize, String)>,
    prev_text: Option<String>,
    prev_progress: f32,
    prev_translation: Option<String>,
    curr_progress: f32,
    curr_translation: Option<String>,
    started_at: Option<Instant>,
    direction: f32,
}

const PILL_LYRIC_TRANSITION_MS: u64 = 240;
const NOTIF_GOOEY_MS: u64 = 460;

/// Short fade/slide applied to incoming tab content after a next/prev switch.
#[derive(Debug, Clone, Copy)]
struct TabSwitch {
    direction: f32,
    started_at: Instant,
}

#[derive(Debug, Clone, Copy)]
struct PendingTabSwitch {
    target: IslandTab,
    direction: f32,
    ready_at: Instant,
}

const TAB_TRANSITION_MS: u64 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum TodoFilter {
    #[default]
    All,
    Active,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
struct LyricHeightCache {
    key: (
        String,
        String,
        u32,
        u32,
        usize,
        KaraokeLyricMode,
        bool,
        bool,
        String,
        bool,
    ),
    heights: Vec<f32>,
}

pub(crate) fn paint_slider_shape(
    painter: &egui::Painter,
    rect: Rect,
    shape: SliderShape,
    color: Color32,
) {
    IslandApp::paint_slider_shape(painter, rect, shape, color);
}

pub struct IslandApp {
    config: Config,
    state: IslandState,
    channels: AppChannels,
    tray: Option<TrayController>,
    media: Option<MediaTrack>,
    lyrics: LyricsData,
    last_lyrics_key: Option<(String, String)>,
    last_lyrics_had_duration: bool,
    album_art_tex: Option<TextureHandle>,
    album_art_key: Option<(String, String, Option<u64>)>,
    album_art_fingerprint: Option<(usize, usize, u64, u64)>,
    album_art_hash: Option<u64>,
    gradient_tex: Option<TextureHandle>,
    gradient_key: Option<([u8; 4], [u8; 3], bool)>,
    loaded_cjk_scripts: u8,
    cjk_scanned_key: Option<(String, String, usize)>,
    lyric_height_cache: Option<LyricHeightCache>,
    todos: TodoStore,
    todo_filter: TodoFilter,
    calendar_events: Vec<CalendarEvent>,
    calendar_status: String,
    alerted_events: HashSet<(String, i64)>,
    active_tab: IslandTab,
    tab_switch: Option<TabSwitch>,
    pending_tab_switch: Option<PendingTabSwitch>,
    slider_dock_hover: f32,
    volume_popup_open: bool,
    lyrics_volume_popup_open: bool,
    screenshot_hide_until: Option<Instant>,
    controls_modal: Option<ControlsModal>,
    controls_modal_at: Option<Instant>,
    sys_selected_metric: usize,
    discord: Option<crate::discord::DiscordHandle>,
    discord_snap: crate::discord::DiscordSnapshot,
    discord_config: Option<(String, String)>,
    show_settings: bool,
    settings_focus_requested: bool,
    settings_os_focus_pending: bool,
    settings_tab: SettingsTab,
    new_todo_input: String,
    calendar_url_input: String,
    current_size: Vec2,
    size_velocity: Vec2,
    #[cfg_attr(not(windows), allow(dead_code))]
    applied_window_size: Vec2,
    #[cfg_attr(not(windows), allow(dead_code))]
    last_passthrough: Option<bool>,
    applied_size: Vec2,
    notch_morph: f32,
    visibility_anim: f32,
    notch_morph_vel: f32,
    applied_top_y: f32,
    test_notif_seq: u32,
    last_frame: Instant,
    last_fullscreen_exclusive: bool,
    last_fullscreen_windowed: bool,
    no_activate_applied: bool,
    last_visible: bool,
    last_egui_hovered: bool,
    demo_deadline: Option<Instant>,
    pomodoro: PomodoroTimer,
    installed_fonts: Option<Vec<InstalledFont>>,
    font_search: String,
    applied_font_name: String,
    hidden_since: Option<Instant>,
    allow_close: bool,
    pill_lyric_anim: PillLyricTransition,
    system_metrics: SystemMetrics,
    battery_alerts: BatteryAlertTracker,
    clock_auto_width: Option<f32>,
    clock_width_cache: Option<(String, bool, f32)>,
    music_scroll_focus_key: Option<(String, String, usize)>,
    bold_fonts_loaded: bool,
    mascot_eye_offset: Vec2,
    mascot_eye_target: Vec2,
    mascot_last_cursor: Option<(f32, f32)>,
    mascot_cursor_moved_at: Option<Instant>,
    mascot_blink_next_at: Instant,
    mascot_blink_started_at: Option<Instant>,
    mascot_eye_open: f32,
    notification_history: VecDeque<NotificationItem>,
    notif_icon_cache: Vec<(String, u64, TextureHandle)>,
    acrylic_grain_tex: Option<TextureHandle>,
    calendar_view_ym: (i32, u32),
    calendar_selected_day: Option<(i32, u32, u32)>,
    notif_swipe: Option<(String, f32)>,
    pending_user_seek_until: Option<Instant>,
    hover_dwell_since: Option<Instant>,
    music_play_started_at: Option<Instant>,
    notif_gooey_started_at: Option<Instant>,
    update_tx: mpsc::Sender<UpdateWorkerMsg>,
    update_rx: mpsc::Receiver<UpdateWorkerMsg>,
    available_update: Option<UpdateReleaseInfo>,
    update_status: Option<String>,
    update_installing: bool,
    auto_update_started: bool,
    controls: SystemControlsSnapshot,
    controls_polling_active: bool,
    last_visual_state: IslandVisualState,
}

impl IslandApp {
    pub fn new(
        config: Config,
        channels: AppChannels,
        tray: Option<TrayController>,
        demo_mode: bool,
    ) -> Self {
        let timeout = Duration::from_secs(config.collapse_timeout_secs.max(1));
        let mut state = IslandState::new(config.auto_hide_when_idle, timeout);
        state.set_auto_hide_delay(Duration::from_secs(config.auto_hide_delay_secs));
        state.set_hide_in_fullscreen(config.hide_in_fullscreen);
        let now = Instant::now();
        let calendar_url_input = config.google_calendar_ics_url.clone();
        let ear_pad = if config.notch_dock_mode {
            (12.0 * config.scale).round() * 2.0
        } else {
            0.0
        };
        let initial_idle_w = match config.idle_display {
            IdleDisplayMode::Mascot => config.idle_width.clamp(92.0, 128.0) * config.scale,
            IdleDisplayMode::Auto | IdleDisplayMode::Clock => {
                let (time_str, tz_opt) = clock_display_parts(&config);
                estimate_clock_pill_width(
                    &time_str,
                    tz_opt.as_deref(),
                    config.scale,
                    config.show_idle_mascot,
                )
            }
            _ => config.idle_width * config.scale,
        };
        let initial_w = initial_idle_w + ear_pad;
        let initial_h = match config.idle_display {
            IdleDisplayMode::Mascot => 38.0 * config.scale,
            IdleDisplayMode::Auto | IdleDisplayMode::Clock | IdleDisplayMode::Minimal
                if config.show_idle_mascot =>
            {
                34.0 * config.scale
            }
            _ => 30.0 * config.scale,
        };
        let initial_size = Vec2::new(initial_w, initial_h);
        let notch_morph = if config.notch_dock_mode { 1.0 } else { 0.0 };
        let pomodoro = PomodoroTimer::new(
            config.pomodoro_focus_mins,
            config.pomodoro_short_break_mins,
            config.pomodoro_long_break_mins,
        );
        let applied_font_name = config.font_name.clone();
        let (update_tx, update_rx) = mpsc::channel();

        Self {
            config,
            state,
            channels,
            tray,
            media: None,
            lyrics: LyricsData::NotFound,
            last_lyrics_key: None,
            last_lyrics_had_duration: false,
            album_art_tex: None,
            album_art_key: None,
            album_art_fingerprint: None,
            album_art_hash: None,
            gradient_tex: None,
            gradient_key: None,
            loaded_cjk_scripts: 0,
            cjk_scanned_key: None,
            lyric_height_cache: None,
            todos: TodoStore::load(),
            todo_filter: TodoFilter::All,
            calendar_events: Vec::new(),
            calendar_status: if calendar_url_input.is_empty() {
                "Not configured".to_owned()
            } else {
                "Syncing...".to_owned()
            },
            alerted_events: HashSet::new(),
            system_metrics: SystemMetrics::default(),
            battery_alerts: BatteryAlertTracker::default(),
            active_tab: IslandTab::Overview,
            tab_switch: None,
            pending_tab_switch: None,
            slider_dock_hover: 0.0,
            show_settings: false,
            settings_focus_requested: false,
            settings_os_focus_pending: false,
            settings_tab: SettingsTab::Appearance,
            new_todo_input: String::new(),
            calendar_url_input,
            current_size: initial_size,
            size_velocity: Vec2::ZERO,
            applied_window_size: Vec2::ZERO,
            last_passthrough: None,
            applied_size: Vec2::ZERO,
            notch_morph,
            visibility_anim: 1.0,
            notch_morph_vel: 0.0,
            applied_top_y: -1.0,
            test_notif_seq: 0,
            last_frame: now,
            last_fullscreen_exclusive: false,
            last_fullscreen_windowed: false,
            no_activate_applied: false,
            last_visible: true,
            last_egui_hovered: false,
            demo_deadline: demo_mode.then(|| now + Duration::from_secs(1)),
            pomodoro,
            installed_fonts: None,
            font_search: String::new(),
            applied_font_name,
            hidden_since: None,
            allow_close: false,
            pill_lyric_anim: PillLyricTransition::default(),
            clock_auto_width: None,
            clock_width_cache: None,
            music_scroll_focus_key: None,
            bold_fonts_loaded: false,
            mascot_eye_offset: Vec2::ZERO,
            mascot_eye_target: Vec2::ZERO,
            mascot_last_cursor: None,
            mascot_cursor_moved_at: None,
            mascot_blink_next_at: now + Duration::from_secs(4),
            mascot_blink_started_at: None,
            mascot_eye_open: 1.0,
            notification_history: VecDeque::new(),
            notif_icon_cache: Vec::new(),
            acrylic_grain_tex: None,
            calendar_view_ym: {
                let today = chrono::Local::now().date_naive();
                (today.year(), today.month())
            },
            calendar_selected_day: None,
            notif_swipe: None,
            pending_user_seek_until: None,
            hover_dwell_since: None,
            music_play_started_at: None,
            notif_gooey_started_at: None,
            update_tx,
            update_rx,
            available_update: None,
            update_status: None,
            update_installing: false,
            auto_update_started: false,
            controls: SystemControlsSnapshot::default(),
            controls_polling_active: false,
            volume_popup_open: false,
            lyrics_volume_popup_open: false,
            screenshot_hide_until: None,
            controls_modal: None,
            controls_modal_at: None,
            sys_selected_metric: 2,
            discord: None,
            discord_snap: crate::discord::DiscordSnapshot::default(),
            discord_config: None,
            last_visual_state: IslandVisualState::Idle,
        }
    }

    fn is_mascot_visible_in_idle(&self) -> bool {
        if self.state.visual != IslandVisualState::Idle
            || self.state.active.is_some()
            || matches!(self.state.listener_status, ListenerStatus::AccessDenied(_))
        {
            return false;
        }
        match self.effective_idle_mode() {
            IdleDisplayMode::Mascot => true,
            IdleDisplayMode::Clock | IdleDisplayMode::Minimal => {
                self.config.show_idle_mascot && !self.state.paused
            }
            IdleDisplayMode::Lyrics => {
                self.config.show_idle_mascot
                    && !self.state.paused
                    && self.config.show_lyrics
                    && self.media.as_ref().is_some_and(|m| m.is_playing)
            }
            _ => false,
        }
    }

    fn ensure_bold_lyrics_fonts_loaded(&mut self, ctx: &egui::Context) {
        if self.bold_fonts_loaded {
            return;
        }
        self.bold_fonts_loaded = true;
        if !self.config.font_name.trim().is_empty() {
            let installed = platform::list_installed_fonts();
            if let Some(bold_sib) = find_bold_sibling_font(&installed, self.config.font_name.trim())
                && let Some(blob) = load_font_blob(&bold_sib.path)
            {
                let font_data = egui::FontData::from_blob(blob, 0);
                ctx.add_font(FontInsert::new(
                    "user_selected_bold_font",
                    font_data,
                    vec![InsertFontFamily {
                        family: lyrics_bold_family(),
                        priority: FontPriority::Highest,
                    }],
                ));
            }
        }
        for spec in platform::bold_fallback_fonts() {
            load_font_spec(ctx, &spec, FontPriority::Highest);
        }
    }

    fn effective_idle_mode(&self) -> IdleDisplayMode {
        match self.config.idle_display {
            IdleDisplayMode::Auto => {
                if self.config.show_lyrics && self.media.is_some() {
                    IdleDisplayMode::Lyrics
                } else if self.config.show_pomodoro && self.pomodoro.running {
                    IdleDisplayMode::Pomodoro
                } else {
                    IdleDisplayMode::Clock
                }
            }
            other => other,
        }
    }

    fn notch_ear_width(&self) -> f32 {
        let ear_factor = ((self.notch_morph - 0.5) * 2.0).clamp(0.0, 1.0);
        12.0 * self.config.scale * ear_factor
    }

    fn effective_top_offset(&self) -> f32 {
        self.config.top_offset_px * (1.0 - self.notch_morph)
    }

    fn toggle_dock_mode(&mut self) {
        self.config.notch_dock_mode = !self.config.notch_dock_mode;
        if let Some(tray) = &self.tray {
            tray.update_dock_mode(self.config.notch_dock_mode);
        }
        if let Err(err) = self.config.save() {
            eprintln!("Failed to save config: {err}");
        }
    }

    fn push_test_notification(&mut self, now: Instant) {
        if self.state.paused {
            self.state.set_paused(false);
            self.sync_tray();
        }
        let samples = [
            (
                "WhatsApp",
                "Budi",
                "Meeting jam 14:00 jadi pindah ke Discord?",
            ),
            (
                "Discord",
                "#general — Alex",
                "Deploy staging barusan sukses, cek log!",
            ),
            ("Gmail", "GitHub", "[liebert-dynamic-island] PR #12 merged"),
            (
                "Google Chrome",
                "Download Complete",
                "release-v0.1.3-x86_64.zip siap dibuka",
            ),
        ];
        let idx = (self.test_notif_seq as usize) % samples.len();
        self.test_notif_seq = self.test_notif_seq.wrapping_add(1);
        let (app_name, title, body) = samples[idx];
        self.record_notification(
            NotificationItem {
                id: format!("test-{}-{}", self.test_notif_seq, app_name),
                app_name: app_name.to_owned(),
                title: title.to_owned(),
                body: body.to_owned(),
                icon_rgba: None,
                timestamp: 0,
            },
            now,
        );
    }

    fn record_notification(&mut self, mut item: NotificationItem, now: Instant) {
        if item.timestamp == 0 {
            item.timestamp = chrono::Utc::now().timestamp().max(0) as u64;
        }
        let is_new_id = self.state.active.as_ref().is_none_or(|a| a.id != item.id)
            && !self.state.queue.iter().any(|q| q.id == item.id);
        let prev_active_id = self.state.active.as_ref().map(|a| a.id.clone());
        push_notification_history(&mut self.notification_history, item.clone());
        self.state.push_notification(item, now);
        if !self.state.paused && is_new_id {
            if self.config.notification_sound {
                sound::play_notification_sound();
            }
            if self.state.active.as_ref().map(|a| &a.id) != prev_active_id.as_ref() {
                self.notif_gooey_started_at = Some(now);
            }
        }
    }

    fn sync_notif_icon_textures(&mut self, ctx: &egui::Context) {
        let side = crate::platform::NOTIF_ICON_SIZE as usize;
        let expected_len = side * side * 4;
        let items: Vec<(String, Vec<u8>)> = self
            .state
            .active
            .iter()
            .chain(self.notification_history.iter())
            .take(12)
            .filter_map(|item| {
                let rgba = item.icon_rgba.as_ref()?;
                if rgba.len() == expected_len {
                    Some((item.app_name.clone(), rgba.clone()))
                } else {
                    None
                }
            })
            .collect();
        for (app_name, rgba) in items {
            let hash = hash_notif_icon(&app_name, &rgba);
            if self
                .notif_icon_cache
                .iter()
                .any(|(cached_app, cached_hash, _)| *cached_hash == hash && cached_app == &app_name)
            {
                continue;
            }
            let img = ColorImage::from_rgba_unmultiplied([side, side], &rgba);
            let tex = ctx.load_texture(
                format!("notif_icon_{hash:016x}"),
                img,
                TextureOptions::LINEAR,
            );
            self.notif_icon_cache.push((app_name, hash, tex));
            if self.notif_icon_cache.len() > 24 {
                let _ = self.notif_icon_cache.remove(0);
            }
        }
    }

    fn lookup_notif_icon(&self, item: &NotificationItem) -> Option<TextureId> {
        let rgba = item.icon_rgba.as_ref()?;
        let hash = hash_notif_icon(&item.app_name, rgba);
        self.notif_icon_cache
            .iter()
            .find(|(cached_app, cached_hash, _)| {
                *cached_hash == hash && cached_app == &item.app_name
            })
            .map(|(_, _, tex)| tex.id())
    }

    fn ensure_acrylic_grain_texture(&mut self, ctx: &egui::Context) {
        if self.acrylic_grain_tex.is_some() {
            return;
        }
        const SIZE: usize = 32;
        let mut pixels = Vec::with_capacity(SIZE * SIZE);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let mut v =
                    (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
                v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
                let byte = (v >> 24) as u8;
                let lum = if byte > 136 { 255 } else { 190 };
                let alpha = match byte % 5 {
                    0 => 18,
                    1 | 2 => 10,
                    _ => 4,
                };
                pixels.push(Color32::from_rgba_unmultiplied(lum, lum, lum, alpha));
            }
        }
        let img = ColorImage::new([SIZE, SIZE], pixels);
        self.acrylic_grain_tex = Some(ctx.load_texture(
            "acrylic_grain_tile",
            img,
            TextureOptions {
                wrap_mode: egui::TextureWrapMode::Repeat,
                ..TextureOptions::NEAREST
            },
        ));
    }

    fn should_hide_for_fullscreen(
        hide_exclusive: bool,
        hide_windowed: bool,
        exclusive: bool,
        windowed: bool,
        recording: bool,
    ) -> bool {
        // Keep the island interactive while a recording is running: the recorded app is
        // usually foregrounded and would otherwise trip the fullscreen auto-hide gate.
        hide_exclusive && !recording && (exclusive || (hide_windowed && windowed))
    }

    fn target_size(&self) -> Vec2 {
        let s = self.config.scale;
        let ear_pad = self.notch_ear_width() * 2.0;
        let mut size = match self.state.visual {
            IslandVisualState::Idle => {
                if matches!(self.state.listener_status, ListenerStatus::AccessDenied(_)) {
                    Vec2::new(330.0 * s, 44.0 * s)
                } else {
                    match self.effective_idle_mode() {
                        IdleDisplayMode::Lyrics
                            if self.config.show_lyrics && self.media.is_some() =>
                        {
                            let karaoke = active_karaoke(
                                &self.lyrics,
                                self.current_lyric_ms(self.last_frame),
                            );
                            let has_tr = self.config.show_pill_translation
                                && self.config.translate_lyrics
                                && karaoke.and_then(|k| k.translation).is_some();
                            let h = if has_tr { 44.0 } else { 32.0 };
                            let w = if self.config.auto_width {
                                let lyric = karaoke
                                    .map(|k| {
                                        resolve_lyric_line_texts(
                                            k.text,
                                            k.romaji,
                                            k.translation,
                                            self.config.karaoke_lyric_mode,
                                            self.config.romaji_lyrics,
                                            self.config.translate_lyrics,
                                        )
                                        .0
                                    })
                                    .unwrap_or("");
                                estimate_pill_lyric_width(lyric, s, has_tr, self.config.idle_width)
                            } else {
                                self.config.idle_width.max(255.0) * s
                            };
                            Vec2::new(w, h * s)
                        }
                        IdleDisplayMode::NextEvent if self.config.show_calendar => {
                            let now_utc = chrono::Utc::now().timestamp();
                            if upcoming_events(&self.calendar_events, now_utc, 1).is_empty() {
                                Vec2::new(self.config.idle_width * s, 30.0 * s)
                            } else {
                                Vec2::new(self.config.idle_width.max(220.0) * s, 30.0 * s)
                            }
                        }
                        IdleDisplayMode::Mascot => {
                            Vec2::new(self.config.idle_width.clamp(92.0, 128.0) * s, 38.0 * s)
                        }
                        IdleDisplayMode::Clock => {
                            let with_mascot = self.config.show_idle_mascot && !self.state.paused;
                            let h = if with_mascot { 34.0 } else { 30.0 };
                            let w = self.clock_auto_width.unwrap_or_else(|| {
                                let (time_str, tz_opt) = clock_display_parts(&self.config);
                                estimate_clock_pill_width(
                                    &time_str,
                                    tz_opt.as_deref(),
                                    s,
                                    with_mascot,
                                )
                            });
                            Vec2::new(w, h * s)
                        }
                        IdleDisplayMode::Minimal => {
                            let h = if self.config.show_idle_mascot && !self.state.paused {
                                34.0
                            } else {
                                30.0
                            };
                            Vec2::new(self.config.idle_width * s, h * s)
                        }
                        _ => Vec2::new(self.config.idle_width * s, 30.0 * s),
                    }
                }
            }
            IslandVisualState::Compact => Vec2::new(358.0 * s, 68.0 * s),
            IslandVisualState::Expanded => {
                // One width for every expanded tab: switching tabs must not shift the card
                // sideways. Active notifications get a focused card height; regular tabs include
                // a 22pt bottom strip for the interactive slider dot dock.
                let h = if self.state.active.is_some() {
                    152.0
                } else if self.active_tab == IslandTab::Music && self.media.is_some() {
                    336.0
                } else if self.active_tab == IslandTab::Overview {
                    230.0
                } else if self.active_tab == IslandTab::System {
                    244.0
                } else if self.active_tab == IslandTab::Todo
                    || self.active_tab == IslandTab::Notifications
                {
                    236.0
                } else {
                    206.0
                };
                let base_w = self.config.expanded_width.max(468.0) * s;
                Vec2::new(base_w, h * s)
            }
        };
        size.x += ear_pad;
        size
    }

    fn ensure_cjk_font_loaded_for_text(&mut self, ctx: &egui::Context, text: &str) {
        if self.loaded_cjk_scripts == 0b11 {
            return;
        }
        let mut need_jp_han = false;
        let mut need_kr = false;
        for ch in text.chars() {
            match ch as u32 {
                0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => need_kr = true,
                0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF => need_jp_han = true,
                _ => {}
            }
            if need_jp_han && need_kr {
                break;
            }
        }
        if need_jp_han && (self.loaded_cjk_scripts & 0b01) == 0 {
            self.loaded_cjk_scripts |= 0b01;
            for spec in platform::cjk_fallback_fonts_for(CjkScript::JapaneseOrHan) {
                load_font_spec(ctx, &spec, FontPriority::Lowest);
            }
        }
        if need_kr && (self.loaded_cjk_scripts & 0b10) == 0 {
            self.loaded_cjk_scripts |= 0b10;
            for spec in platform::cjk_fallback_fonts_for(CjkScript::Korean) {
                load_font_spec(ctx, &spec, FontPriority::Lowest);
            }
        }
    }

    fn ensure_cjk_fonts_for_lyrics(&mut self, ctx: &egui::Context) {
        let len = match &self.lyrics {
            LyricsData::Synced(lines) => lines.len(),
            LyricsData::Plain(lines) => lines.len(),
            _ => return,
        };
        let key = self
            .last_lyrics_key
            .as_ref()
            .map(|(a, t)| (a.clone(), t.clone(), len));
        if key.is_some() && key == self.cjk_scanned_key {
            return;
        }
        self.cjk_scanned_key = key;
        let lines_iter: Vec<String> = match &self.lyrics {
            LyricsData::Synced(lines) => lines.iter().map(|l| l.text.clone()).collect(),
            LyricsData::Plain(lines) => lines.iter().map(|l| l.text.clone()).collect(),
            _ => return,
        };
        for text in lines_iter {
            self.ensure_cjk_font_loaded_for_text(ctx, &text);
            if self.loaded_cjk_scripts == 0b11 {
                break;
            }
        }
    }

    fn ensure_lyrics_requested_for_media(&mut self, ctx: &egui::Context) {
        let Some((artist, title, has_dur)) = self
            .media
            .as_ref()
            .map(|t| (t.artist.clone(), t.title.clone(), t.duration_ms > 0))
        else {
            return;
        };
        let key = (artist.clone(), title.clone());
        let key_changed = self.last_lyrics_key.as_ref() != Some(&key);
        let duration_arrived = !key_changed
            && has_dur
            && !self.last_lyrics_had_duration
            && matches!(self.lyrics, LyricsData::NotFound | LyricsData::Plain(_));
        if key_changed || duration_arrived {
            self.ensure_cjk_font_loaded_for_text(ctx, &title);
            self.ensure_cjk_font_loaded_for_text(ctx, &artist);
            self.last_lyrics_key = Some(key);
            self.last_lyrics_had_duration = has_dur;
            self.request_lyrics_for_current();
        }
    }

    fn request_lyrics_for_current(&mut self) {
        let Some((artist, title)) = self.last_lyrics_key.clone() else {
            return;
        };
        let translate_lang = (self.config.translate_lyrics
            || self.config.karaoke_lyric_mode == KaraokeLyricMode::Translate)
            .then(|| self.config.lyric_translate_lang.clone());
        let duration_secs = self
            .media
            .as_ref()
            .and_then(|m| (m.duration_ms > 0).then_some(m.duration_ms / 1000));
        self.lyrics = LyricsData::Loading;
        let _ = self.channels.lyrics_req_tx.send(LyricsRequest {
            artist,
            title,
            duration_secs,
            translate_lang,
            need_romaji: self.config.romaji_lyrics
                || self.config.karaoke_lyric_mode == KaraokeLyricMode::Romaji,
        });
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn system_metrics(&self) -> &SystemMetrics {
        &self.system_metrics
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn config(&self) -> &Config {
        &self.config
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn is_fullscreen_hidden(&self) -> bool {
        self.state.hide_in_fullscreen && self.state.fullscreen_active
    }

    fn sync_tray(&self) {
        if let Some(tray) = &self.tray {
            tray.update_status(&self.state.listener_status, self.state.paused);
        }
    }

    fn prune_alerted_events(&mut self, now_utc: i64) {
        retain_recent_alerts(&mut self.alerted_events, now_utc);
    }

    fn current_playback_ms(&self, now: Instant) -> u64 {
        let Some(track) = &self.media else {
            return 0;
        };
        let raw = if track.is_playing {
            track.position_ms + now.saturating_duration_since(track.updated_at).as_millis() as u64
        } else {
            track.position_ms
        };
        if track.duration_ms > 0 {
            raw.min(track.duration_ms)
        } else {
            raw
        }
    }

    fn current_lyric_ms(&self, now: Instant) -> u64 {
        let base = self.current_playback_ms(now) as i64;
        (base + self.config.lyric_offset_ms).max(0) as u64
    }

    fn current_pill_lyric_snapshot(
        &self,
        now: Instant,
    ) -> Option<(String, String, usize, String, f32, Option<String>)> {
        let track = self.media.as_ref()?;
        let k = active_karaoke(&self.lyrics, self.current_lyric_ms(now))?;
        let main_text = match self.config.karaoke_lyric_mode {
            KaraokeLyricMode::Romaji => k.romaji.unwrap_or(k.text),
            KaraokeLyricMode::Translate => k.translation.unwrap_or(k.text),
            KaraokeLyricMode::Original => k.text,
        };
        let tr_text = if self.config.show_pill_translation && self.config.translate_lyrics {
            k.translation.map(str::to_owned)
        } else {
            None
        };
        let prog = if self.config.karaoke_lyrics {
            k.progress
        } else {
            1.0
        };
        Some((
            track.artist.clone(),
            track.title.clone(),
            k.line_index,
            main_text.to_owned(),
            prog,
            tr_text,
        ))
    }

    fn update_pill_lyric_transition(&mut self, now: Instant) -> bool {
        let Some((artist, title, line_index, text, progress, translation)) =
            self.current_pill_lyric_snapshot(now)
        else {
            self.pill_lyric_anim = PillLyricTransition::default();
            return false;
        };

        let key = (artist, title, line_index, text);
        if let Some(prev_key) = &self.pill_lyric_anim.active_key {
            if prev_key != &key {
                let same_song = prev_key.0 == key.0 && prev_key.1 == key.1;
                if same_song {
                    self.pill_lyric_anim.prev_text = Some(prev_key.3.clone());
                    self.pill_lyric_anim.prev_progress = self.pill_lyric_anim.curr_progress;
                    self.pill_lyric_anim.prev_translation =
                        self.pill_lyric_anim.curr_translation.take();
                    self.pill_lyric_anim.started_at = Some(now);
                    self.pill_lyric_anim.direction =
                        if line_index < prev_key.2 { -1.0 } else { 1.0 };
                } else {
                    self.pill_lyric_anim.prev_text = None;
                    self.pill_lyric_anim.prev_progress = 1.0;
                    self.pill_lyric_anim.prev_translation = None;
                    self.pill_lyric_anim.started_at = None;
                }
                self.pill_lyric_anim.active_key = Some(key);
            }
        } else {
            self.pill_lyric_anim.active_key = Some(key);
        }
        self.pill_lyric_anim.curr_progress = progress;
        self.pill_lyric_anim.curr_translation = translation;

        let active_anim = lyric_transition_state(
            self.pill_lyric_anim.started_at,
            self.pill_lyric_anim.direction,
            now,
        )
        .is_some();
        if !active_anim {
            self.pill_lyric_anim.prev_text = None;
            self.pill_lyric_anim.prev_translation = None;
            self.pill_lyric_anim.started_at = None;
        }
        active_anim
    }

    fn handle_events(&mut self, ctx: &egui::Context, now: Instant) -> (bool, bool) {
        let mut want_exit = false;
        let mut open_settings_req = false;
        if let Some(demo_at) = self.demo_deadline
            && now >= demo_at
        {
            self.demo_deadline = None;
            self.record_notification(
                NotificationItem {
                    id: "demo-1".to_owned(),
                    app_name: "Liebert Demo".to_owned(),
                    title: "Dynamic Island Ready".to_owned(),
                    body: "Hover untuk expand, lihat Lyrics/Todo/Calendar, atau klik Dismiss."
                        .to_owned(),
                    icon_rgba: None,
                    timestamp: 0,
                },
                now,
            );
        }

        let mut status_changed = false;
        while let Ok(ev) = self.channels.event_rx.try_recv() {
            match ev {
                PlatformEvent::Notification(item) => {
                    if self.config.show_notifications {
                        self.record_notification(item, now);
                    }
                }
                PlatformEvent::Removed(id) => self.state.remove_by_id(&id, now),
                PlatformEvent::Status(status) => {
                    self.state.listener_status = status;
                    status_changed = true;
                }
                PlatformEvent::Fullscreen(exclusive, windowed) => {
                    self.last_fullscreen_exclusive = exclusive;
                    self.last_fullscreen_windowed = windowed;
                }
                PlatformEvent::Media(track) => {
                    let next_track = track.map(|mut t| {
                        // Suppress small backward timeline jitter from WinRT SMTC / MPRIS2 polls
                        // on the same playing track so white karaoke highlight never blinks backward.
                        if t.is_playing
                            && self
                                .pending_user_seek_until
                                .is_none_or(|until| now >= until)
                            && let Some(prev) = &self.media
                            && prev.is_playing
                            && prev.artist == t.artist
                            && prev.title == t.title
                        {
                            let prev_ms = self.current_playback_ms(now);
                            if t.position_ms < prev_ms && prev_ms - t.position_ms < 750 {
                                t.position_ms = prev_ms;
                                t.updated_at = now;
                            }
                        }
                        t
                    });
                    let track_changed = match (&self.media, &next_track) {
                        (Some(prev), Some(next)) => {
                            !prev.artist.eq_ignore_ascii_case(&next.artist)
                                || !prev.title.eq_ignore_ascii_case(&next.title)
                        }
                        (None, Some(_)) => true,
                        _ => false,
                    };
                    self.media = next_track;
                    if track_changed {
                        self.lyrics = LyricsData::Loading;
                        self.music_scroll_focus_key = None;
                    }
                    if self.media.is_some() {
                        self.ensure_bold_lyrics_fonts_loaded(ctx);
                        self.ensure_lyrics_requested_for_media(ctx);
                    } else {
                        self.last_lyrics_key = None;
                        self.last_lyrics_had_duration = false;
                        self.lyrics = LyricsData::NotFound;
                        self.music_scroll_focus_key = None;
                        self.lyric_height_cache = None;
                        self.gradient_tex = None;
                        self.gradient_key = None;
                        self.album_art_tex = None;
                        self.album_art_key = None;
                        self.album_art_fingerprint = None;
                        platform::trim_heap();
                    }
                }
                PlatformEvent::LyricsLoaded {
                    artist,
                    title,
                    lyrics,
                } => {
                    let media_matches = self.media.as_ref().is_some_and(|m| {
                        m.artist.trim().eq_ignore_ascii_case(artist.trim())
                            && m.title.trim().eq_ignore_ascii_case(title.trim())
                    });
                    if media_matches && self.last_lyrics_key.as_ref() == Some(&(artist, title)) {
                        self.lyrics = lyrics;
                        self.ensure_cjk_fonts_for_lyrics(ctx);
                    }
                }
                PlatformEvent::CalendarUpdated(res) => match res {
                    Ok(events) => {
                        self.calendar_status = format!("Synced ({} events)", events.len());
                        self.prune_alerted_events(chrono::Utc::now().timestamp());
                        self.calendar_events = events;
                    }
                    Err(err) => {
                        self.calendar_status = err;
                    }
                },
                PlatformEvent::SystemMetrics(metrics) => {
                    if let Some((title, body)) = self.battery_alerts.check(
                        metrics.battery,
                        self.config.battery_low_alerts,
                        self.config.battery_warn_pct,
                        self.config.battery_critical_pct,
                    ) {
                        self.record_notification(
                            NotificationItem {
                                id: format!(
                                    "battery-low-{}",
                                    metrics.battery.map_or(0, |b| b.percent)
                                ),
                                app_name: "Battery".to_owned(),
                                title: title.to_owned(),
                                body,
                                icon_rgba: None,
                                timestamp: 0,
                            },
                            now,
                        );
                    }
                    self.system_metrics = metrics;
                }
            }
        }

        let want_controls_polling =
            matches!(self.active_tab, IslandTab::Controls | IslandTab::Screenshot);
        if want_controls_polling != self.controls_polling_active {
            self.controls_polling_active = want_controls_polling;
            if let Some(tx) = self.channels.controls_cmd_tx.as_ref() {
                let _ = tx.send(ControlsCommand::SetPollingActive(want_controls_polling));
            }
        }

        if let Some(rx) = self.channels.controls_snap_rx.as_ref() {
            let mut changed = false;
            while let Ok(snap) = rx.try_recv() {
                self.controls = snap;
                changed = true;
            }
            if changed {
                ctx.request_repaint();
            }
        }

        let tray_events = self
            .tray
            .as_ref()
            .map(|tray| (tray.poll_actions(), tray.is_auto_hide_checked()));
        if let Some((actions, auto_hide_checked)) = tray_events {
            for action in actions {
                match action {
                    TrayAction::OpenSettings => {
                        self.open_settings(SettingsTab::Appearance, ctx);
                        open_settings_req = true;
                    }
                    TrayAction::ToggleDockMode => {
                        self.toggle_dock_mode();
                        ctx.request_repaint();
                    }
                    TrayAction::TestNotification => {
                        self.push_test_notification(now);
                        ctx.request_repaint();
                    }
                    TrayAction::TogglePause => {
                        self.state.set_paused(!self.state.paused);
                        status_changed = true;
                    }
                    TrayAction::ToggleAutoHide => {
                        self.state.set_auto_hide(auto_hide_checked, now);
                        self.config.auto_hide_when_idle = auto_hide_checked;
                        if let Err(err) = self.config.save() {
                            eprintln!("Failed to save config: {err}");
                        }
                    }
                    TrayAction::Exit => {
                        want_exit = true;
                    }
                }
            }
        }

        if self.config.show_calendar && !self.calendar_events.is_empty() {
            let now_utc = chrono::Utc::now().timestamp();
            let mut pending_cal_alerts = Vec::new();
            for ev in upcoming_events(&self.calendar_events, now_utc, 3) {
                let secs_until = ev.start_utc - now_utc;
                if (0..=300).contains(&secs_until) {
                    let key = (ev.summary.clone(), ev.start_utc);
                    if self.alerted_events.insert(key) {
                        pending_cal_alerts.push(NotificationItem {
                            id: format!("cal-{}-{}", ev.start_utc, ev.summary),
                            app_name: "Google Calendar".to_owned(),
                            title: ev.summary.clone(),
                            body: format!(
                                "{} • {}",
                                format_local_time(ev.start_utc),
                                format_countdown(ev.start_utc, ev.end_utc, now_utc)
                            ),
                            icon_rgba: None,
                            timestamp: now_utc.max(0) as u64,
                        });
                    }
                }
            }
            for item in pending_cal_alerts {
                self.record_notification(item, now);
            }
        }

        if status_changed {
            self.sync_tray();
        }
        if let Some(ctrl_rx) = &self.channels.ui_ctrl_rx {
            let mut pending = Vec::new();
            while let Ok(ev) = ctrl_rx.try_recv() {
                pending.push(ev);
            }
            for ev in pending {
                match ev {
                    UiControlEvent::ConfigUpdated(cfg) => {
                        self.apply_external_config(*cfg, ctx);
                    }
                    UiControlEvent::SetPaused(paused) => {
                        self.state.set_paused(paused);
                    }
                    UiControlEvent::OpenSettings => {
                        self.open_settings(SettingsTab::Appearance, ctx);
                        open_settings_req = true;
                    }
                    UiControlEvent::TestNotification => {
                        self.push_test_notification(now);
                        ctx.request_repaint();
                    }
                    UiControlEvent::Shutdown => {
                        want_exit = true;
                        self.allow_close = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
        }
        let mut update_msgs = Vec::new();
        while let Ok(msg) = self.update_rx.try_recv() {
            update_msgs.push(msg);
        }
        for msg in update_msgs {
            match msg {
                UpdateWorkerMsg::Checked(outcome) => match outcome {
                    UpdateCheckOutcome::UpToDate { latest_version } => {
                        self.available_update = None;
                        self.update_status = Some(format!("Up to date (v{latest_version})"));
                    }
                    UpdateCheckOutcome::UpdateAvailable(info) => {
                        self.update_status = Some(format!("Update v{} available", info.version));
                        let notif = NotificationItem {
                            id: format!("update-v{}", info.version),
                            app_name: "Liebert Update".to_owned(),
                            title: format!("Update v{} Available", info.version),
                            body: format!(
                                "{} Hover to Install Update or manage Auto-Update in Settings.",
                                info.notes
                            ),
                            icon_rgba: None,
                            timestamp: 0,
                        };
                        self.available_update = Some(info);
                        self.record_notification(notif, now);
                    }
                    UpdateCheckOutcome::Error(err) => {
                        self.update_status = Some(err);
                    }
                },
                UpdateWorkerMsg::InstallFinished(res) => {
                    self.update_installing = false;
                    match res {
                        Ok(UpdateInstallAction::RelaunchedAndShouldExit(msg)) => {
                            self.update_status = Some(msg);
                            want_exit = true;
                        }
                        Ok(UpdateInstallAction::DownloadedOrOpened(msg)) => {
                            self.update_status = Some(msg.clone());
                            self.record_notification(
                                NotificationItem {
                                    id: format!("update-info-{}", now.elapsed().as_millis()),
                                    app_name: "Liebert Update".to_owned(),
                                    title: "Update Ready".to_owned(),
                                    body: msg,
                                    icon_rgba: None,
                                    timestamp: 0,
                                },
                                now,
                            );
                        }
                        Err(err) => {
                            self.update_status = Some(err.clone());
                            self.record_notification(
                                NotificationItem {
                                    id: format!("update-err-{}", now.elapsed().as_millis()),
                                    app_name: "Liebert Update".to_owned(),
                                    title: "Update Failed".to_owned(),
                                    body: err,
                                    icon_rgba: None,
                                    timestamp: 0,
                                },
                                now,
                            );
                        }
                    }
                }
            }
        }
        (want_exit, open_settings_req)
    }

    pub fn apply_snapshot(&mut self, snap: DaemonSnapshot, ctx: &egui::Context) {
        let now = Instant::now();
        self.apply_external_config(snap.config, ctx);
        self.state.set_paused(snap.paused);
        self.state.listener_status = snap.listener_status;
        if let Some(item) = snap.active_notification {
            self.record_notification(item, now);
        }
        self.media = snap.media.map(MediaTrack::from);
        if let Some((title, artist)) = self
            .media
            .as_ref()
            .map(|t| (t.title.clone(), t.artist.clone()))
        {
            self.ensure_bold_lyrics_fonts_loaded(ctx);
            self.ensure_cjk_font_loaded_for_text(ctx, &title);
            self.ensure_cjk_font_loaded_for_text(ctx, &artist);
        }
        let snap_matches_media = self.media.as_ref().is_some_and(|m| {
            snap.lyrics_key.as_ref().is_some_and(|(a, t)| {
                a.trim().eq_ignore_ascii_case(m.artist.trim())
                    && t.trim().eq_ignore_ascii_case(m.title.trim())
            })
        });
        if snap_matches_media {
            self.last_lyrics_key = snap.lyrics_key;
            self.lyrics = LyricsData::from(snap.lyrics);
            self.ensure_cjk_fonts_for_lyrics(ctx);
        } else {
            self.last_lyrics_key = None;
            self.last_lyrics_had_duration = false;
            self.lyrics = LyricsData::NotFound;
            if self.media.is_some() {
                self.ensure_lyrics_requested_for_media(ctx);
            }
        }
        self.calendar_events = snap.calendar_events;
        self.calendar_status = snap.calendar_status;
        self.last_fullscreen_exclusive = snap.fullscreen_exclusive;
        self.last_fullscreen_windowed = snap.fullscreen_windowed;
        if snap.open_settings {
            self.open_settings(SettingsTab::Appearance, ctx);
        }
        if snap.test_notification {
            self.push_test_notification(now);
        }
        ctx.request_repaint();
    }

    fn open_settings(&mut self, tab: SettingsTab, ctx: &egui::Context) {
        self.settings_tab = tab;
        self.show_settings = true;
        self.settings_focus_requested = true;
        self.settings_os_focus_pending = true;
        ctx.request_repaint();
    }

    fn effective_accent_rgb(&self) -> [u8; 3] {
        if self.config.dynamic_album_color
            && let Some(track) = &self.media
            && let Some(art) = &track.album_art
            && let Some(dom) = art.dominant_rgb
        {
            return dom;
        }
        self.config.accent_color
    }

    fn effective_accent(&self) -> Color32 {
        let [r, g, b] = self.effective_accent_rgb();
        Color32::from_rgb(r, g, b)
    }

    fn ensure_gradient_texture(
        &mut self,
        ctx: &egui::Context,
        base_bg: [u8; 4],
        accent: [u8; 3],
        pill_mode: bool,
    ) {
        let key = gradient_cache_key(base_bg, accent, pill_mode);
        if self.gradient_key == Some(key) && self.gradient_tex.is_some() {
            return;
        }
        // Tone-map loud album/user colors toward a neutral slate with a brightness cap so
        // the bottom wash stays pleasant behind bright pill text. Cache key remains on the
        // raw color; the mapping is deterministic, so animation uploads are unchanged.
        let soft = soft_accent_rgb(accent);
        let pixels = if pill_mode {
            // Dark neutral base with a gentle wash starting a bit earlier.
            build_vertical_gradient_pixels(base_bg, soft, 0.25, 0.55)
        } else {
            // Cool neutral highlight instead of a forced rose tint; keeps the user's hue.
            let glow = [
                lerp_u8(soft[0], 214, 0.22),
                lerp_u8(soft[1], 210, 0.22),
                lerp_u8(soft[2], 208, 0.22),
            ];
            build_vertical_gradient_pixels(base_bg, glow, 0.30, 0.55)
        };
        let img = ColorImage::new([1, pixels.len()], pixels);
        if let Some(tex) = &mut self.gradient_tex {
            tex.set(img, TextureOptions::LINEAR);
        } else {
            self.gradient_tex =
                Some(ctx.load_texture("music_bg_grad", img, TextureOptions::LINEAR));
        }
        self.gradient_key = Some(key);
    }

    fn sync_album_art_texture(&mut self, ctx: &egui::Context) {
        let Some(track) = &self.media else {
            self.album_art_tex = None;
            self.album_art_key = None;
            self.album_art_fingerprint = None;
            self.album_art_hash = None;
            self.gradient_tex = None;
            self.gradient_key = None;
            return;
        };
        // IPC delivers a fresh Arc for every media update, so pointer identity alone is not a
        // reliable cache key. Cache the full hash by a cheap pointer+edge-byte fingerprint to
        // avoid re-hashing the same cover on every repaint.
        let fingerprint = track.album_art.as_ref().map(|art| {
            let first = art
                .rgba
                .get(..8)
                .and_then(|b| b.try_into().ok())
                .map(u64::from_ne_bytes)
                .unwrap_or(0);
            let last = art
                .rgba
                .get(art.rgba.len().saturating_sub(8)..)
                .and_then(|b| b.try_into().ok())
                .map(u64::from_ne_bytes)
                .unwrap_or(0);
            (Arc::as_ptr(art) as usize, art.rgba.len(), first, last)
        });
        let art_key = if let Some(fp) = fingerprint {
            let hash = if self.album_art_fingerprint == Some(fp) {
                self.album_art_hash.unwrap_or(0)
            } else {
                use std::hash::{Hash, Hasher};
                let art = track
                    .album_art
                    .as_ref()
                    .expect("fingerprint implies album art");
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                art.width.hash(&mut hasher);
                art.height.hash(&mut hasher);
                hasher.write(&art.rgba);
                art.dominant_rgb.hash(&mut hasher);
                let hash = hasher.finish();
                self.album_art_fingerprint = Some(fp);
                self.album_art_hash = Some(hash);
                hash
            };
            Some(hash)
        } else {
            self.album_art_fingerprint = None;
            self.album_art_hash = None;
            None
        };
        if let Some(prev) = &self.album_art_key
            && prev.0 == track.artist
            && prev.1 == track.title
            && prev.2 == art_key
        {
            return;
        }
        self.album_art_key = Some((track.artist.clone(), track.title.clone(), art_key));
        if let Some(art) = &track.album_art {
            let img = ColorImage::from_rgba_unmultiplied([art.width, art.height], &art.rgba);
            if let Some(tex) = &mut self.album_art_tex {
                tex.set(img, TextureOptions::LINEAR);
            } else {
                self.album_art_tex =
                    Some(ctx.load_texture("album_art", img, TextureOptions::LINEAR));
            }
        } else {
            self.album_art_tex = None;
        }
    }

    fn is_light_surface(&self) -> bool {
        self.config.theme_mode == ThemeMode::Light
            || is_light_rgb([
                self.config.bg_color[0],
                self.config.bg_color[1],
                self.config.bg_color[2],
            ])
    }

    fn text_color32(&self) -> Color32 {
        let [r, g, b] = self.config.text_color;
        if self.config.background_material == BackgroundMaterial::Solid {
            Color32::from_rgb(r, g, b)
        } else if is_light_rgb([r, g, b]) {
            Color32::from_rgb(
                lerp_u8(r, 255, 0.14),
                lerp_u8(g, 255, 0.14),
                lerp_u8(b, 255, 0.14),
            )
        } else {
            Color32::from_rgb(
                lerp_u8(r, 12, 0.14),
                lerp_u8(g, 14, 0.14),
                lerp_u8(b, 18, 0.14),
            )
        }
    }

    fn muted_color32(&self) -> Color32 {
        let [r, g, b] = self.config.text_color;
        if self.config.background_material == BackgroundMaterial::Solid {
            Color32::from_rgba_unmultiplied(r, g, b, 178)
        } else if is_light_rgb([r, g, b]) {
            Color32::from_rgba_unmultiplied(
                lerp_u8(r, 240, 0.24),
                lerp_u8(g, 242, 0.24),
                lerp_u8(b, 248, 0.24),
                210,
            )
        } else {
            Color32::from_rgba_unmultiplied(
                lerp_u8(r, 30, 0.18),
                lerp_u8(g, 34, 0.18),
                lerp_u8(b, 44, 0.18),
                205,
            )
        }
    }

    fn text_align(&self) -> egui::Align {
        egui_align(self.config.text_align)
    }

    fn sync_runtime_config(
        &mut self,
        ctx: &egui::Context,
        prev_lyric_opts: (bool, KaraokeLyricMode, bool, String),
        now: Instant,
    ) {
        if let Some(tx) = &self.channels.sysmon_cmd_tx {
            let _ = tx.send(SysmonCommand::SetConfig {
                enabled: self.config.taskbar_monitor_enabled,
                interval_ms: self.config.taskbar_interval_ms,
                collect_disk: self.config.taskbar_show_disk,
                collect_net: self.config.taskbar_show_network,
            });
        }
        let new_lyric_opts = (
            self.config.romaji_lyrics,
            self.config.karaoke_lyric_mode,
            self.config.translate_lyrics,
            self.config.lyric_translate_lang.clone(),
        );
        if new_lyric_opts != prev_lyric_opts {
            self.request_lyrics_for_current();
        }
        if self.config.font_name != self.applied_font_name {
            self.applied_font_name = self.config.font_name.clone();
            apply_configured_fonts_light(ctx, &self.applied_font_name);
            self.bold_fonts_loaded = false;
            self.loaded_cjk_scripts = 0;
            if self.media.is_some() {
                self.ensure_bold_lyrics_fonts_loaded(ctx);
            }
        }
        self.pomodoro.sync_durations(
            self.config.pomodoro_focus_mins,
            self.config.pomodoro_short_break_mins,
            self.config.pomodoro_long_break_mins,
        );
        self.state
            .set_auto_hide(self.config.auto_hide_when_idle, now);
        self.state
            .set_auto_hide_delay(Duration::from_secs(self.config.auto_hide_delay_secs));
        self.state
            .set_hide_in_fullscreen(self.config.hide_in_fullscreen);
        self.state.set_fullscreen_active(
            self.config.hide_in_fullscreen
                && (self.last_fullscreen_exclusive
                    || (self.config.hide_in_windowed_fullscreen && self.last_fullscreen_windowed)),
        );
        self.state
            .set_collapse_timeout(Duration::from_secs(self.config.collapse_timeout_secs));
        if let Some(tray) = &self.tray {
            tray.set_auto_hide_checked(self.config.auto_hide_when_idle);
            tray.update_dock_mode(self.config.notch_dock_mode);
        }
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn apply_external_config(&mut self, cfg: Config, ctx: &egui::Context) {
        let prev_lyric_opts = (
            self.config.romaji_lyrics,
            self.config.karaoke_lyric_mode,
            self.config.translate_lyrics,
            self.config.lyric_translate_lang.clone(),
        );
        self.config = cfg;
        self.calendar_url_input = self.config.google_calendar_ics_url.clone();
        self.sync_runtime_config(ctx, prev_lyric_opts, Instant::now());
        ctx.request_repaint();
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn reload_todos(&mut self, ctx: &egui::Context) {
        self.todos = TodoStore::load();
        ctx.request_repaint();
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn trigger_test_notification(&mut self, ctx: &egui::Context) {
        self.push_test_notification(Instant::now());
        ctx.request_repaint();
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn send_calendar_command(&self, cmd: CalendarCommand) {
        let _ = self.channels.calendar_cmd_tx.send(cmd);
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn send_config_to_daemon(&self, cfg: Config) {
        if let Some(tx) = &self.channels.daemon_tx {
            let _ = tx.send(UiToDaemon::ConfigSaved(cfg));
        }
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn trigger_update_check(&mut self, ctx: &egui::Context, immediate: bool) {
        self.update_status = Some("Checking GitHub Releases...".to_owned());
        let wake_ctx = ctx.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
        if immediate {
            updater::spawn_update_check(
                env!("CARGO_PKG_VERSION"),
                Duration::ZERO,
                self.update_tx.clone(),
                wake,
            );
        } else {
            updater::spawn_release_listener(
                env!("CARGO_PKG_VERSION"),
                Duration::from_secs(3),
                self.update_tx.clone(),
                wake,
            );
        }
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn trigger_update_install(&mut self, ctx: &egui::Context) {
        if self.update_installing {
            return;
        }
        let Some(info) = self.available_update.clone() else {
            self.trigger_update_check(ctx, true);
            return;
        };
        self.update_installing = true;
        self.update_status = Some(format!("Downloading v{}...", info.version));
        let wake_ctx = ctx.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
        updater::spawn_update_install(info, self.update_tx.clone(), wake);
        ctx.request_repaint();
    }

    fn play_elapsed_secs(&self, now: Instant) -> f32 {
        self.music_play_started_at
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32())
    }

    pub fn step_logic(
        &mut self,
        ctx: &egui::Context,
        mode: OverlayBackendMode,
        external_hovered: bool,
    ) -> OverlayStep {
        if mode == OverlayBackendMode::Eframe
            && !self.no_activate_applied
            && platform::apply_overlay_window_setup(WINDOW_TITLE)
        {
            let screen_w = platform::primary_monitor_logical_width(ctx.pixels_per_point());
            let x = ((screen_w - self.current_size.x) * 0.5).max(0.0);
            let top_y = self.effective_top_offset();
            platform::sync_overlay_window(
                WINDOW_TITLE,
                x,
                top_y,
                self.current_size.x,
                self.current_size.y,
                self.config.notch_dock_mode,
            );
            self.no_activate_applied = true;
        }

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;

        if !self.auto_update_started {
            self.auto_update_started = true;
            if self.config.auto_update {
                self.trigger_update_check(ctx, false);
            }
        }

        let mut tab_delay_pending_until: Option<Instant> = None;
        if let Some(pending) = self.pending_tab_switch {
            if now >= pending.ready_at {
                self.pending_tab_switch = None;
                if self.active_tab != pending.target {
                    if self.active_tab == IslandTab::Music || pending.target == IslandTab::Music {
                        self.music_scroll_focus_key = None;
                    }
                    self.active_tab = pending.target;
                    self.tab_switch = Some(TabSwitch {
                        direction: pending.direction,
                        started_at: now,
                    });
                }
            } else {
                tab_delay_pending_until = Some(pending.ready_at);
            }
        }

        // Tab transitions only request fast repaints while in flight; idle cadence is untouched.
        let tab_switching = match self.tab_switch {
            Some(sw) if tab_transition_state(&sw, now).is_none() => {
                self.tab_switch = None;
                false
            }
            Some(_) => true,
            None => false,
        };

        let (want_exit, tray_open_settings) = self.handle_events(ctx, now);

        let target_morph = if self.config.notch_dock_mode {
            1.0
        } else {
            0.0
        };
        let (next_morph, next_morph_vel) = step_spring(
            self.notch_morph,
            self.notch_morph_vel,
            target_morph,
            14.5,
            0.76,
            dt,
        );
        self.notch_morph = next_morph.clamp(0.0, 1.0);
        self.notch_morph_vel =
            if (target_morph - self.notch_morph).abs() < 0.002 && next_morph_vel.abs() < 0.02 {
                self.notch_morph = target_morph;
                0.0
            } else {
                next_morph_vel
            };
        let morphing =
            (target_morph - self.notch_morph).abs() >= 0.002 || self.notch_morph_vel.abs() >= 0.02;

        let fs = Self::should_hide_for_fullscreen(
            self.config.hide_in_fullscreen,
            self.config.hide_in_windowed_fullscreen,
            self.last_fullscreen_exclusive,
            self.last_fullscreen_windowed,
            self.controls.recording,
        );
        let fs_changed = self.state.set_fullscreen_active(fs);

        if let Some(finished_phase) = self.pomodoro.tick(now) {
            let (title, body) = match finished_phase {
                PomodoroPhase::Focus => (
                    "Focus Session Complete",
                    format!(
                        "Completed {} focus session(s). Time for a {}!",
                        self.pomodoro.completed_focus,
                        self.pomodoro.phase.label()
                    ),
                ),
                PomodoroPhase::ShortBreak | PomodoroPhase::LongBreak => (
                    "Break Finished",
                    "Ready to start the next Focus session.".to_owned(),
                ),
            };
            self.record_notification(
                NotificationItem {
                    id: format!("pomodoro-{}", self.pomodoro.completed_focus),
                    app_name: "Pomodoro".to_owned(),
                    title: title.to_owned(),
                    body,
                    icon_rgba: None,
                    timestamp: chrono::Utc::now().timestamp().max(0) as u64,
                },
                now,
            );
        }

        // Win32 WS_EX_NOACTIVATE windows can drop pointer-hover events; poll exact drawn pill
        // bounds and top-edge trigger zone so envelope animations stay completely glitch-free.
        let top_y = self.effective_top_offset();
        let ppp = ctx.pixels_per_point().max(1.0);
        let screen_w = ctx
            .input(|i| i.viewport().monitor_size.map(|m| m.x))
            .filter(|w| *w > 100.0)
            .unwrap_or_else(|| platform::primary_monitor_logical_width(ppp));
        let trigger_w = self.config.idle_width.max(180.0) * self.config.scale;
        let is_animating_prev = (self.target_size() - self.current_size).length_sq() > 0.25;
        let raw_hovered = if self.state.hide_in_fullscreen
            && self.state.fullscreen_active
            && self.state.active.is_none()
        {
            false
        } else if cfg!(windows) {
            let top_trigger = platform::is_cursor_in_top_trigger(top_y, trigger_w, ppp);
            if !self.last_visible {
                top_trigger.unwrap_or(false)
            } else {
                let pill_x = ((screen_w - self.current_size.x) * 0.5).max(0.0);
                let pad = if self.state.hovered { 8.0 } else { 2.0 };
                let over_pill = platform::is_cursor_in_screen_rect(
                    ((pill_x - pad) * ppp) as i32,
                    ((top_y - pad) * ppp).max(0.0) as i32,
                    ((pill_x + self.current_size.x + pad) * ppp) as i32,
                    ((top_y + self.current_size.y + pad) * ppp) as i32,
                )
                .unwrap_or(self.last_egui_hovered);
                over_pill || (self.state.hovered && top_trigger.unwrap_or(false))
            }
        } else {
            let pointer_busy = ctx.input(|i| i.pointer.any_down());
            let ctx_hovered = external_hovered
                || self.last_egui_hovered
                || ctx.input(|i| i.pointer.hover_pos().is_some());
            platform::detect_overlay_hover(HoverPollInput {
                window_title: WINDOW_TITLE,
                ctx_hovered,
                pointer_busy,
                currently_hovered: self.state.hovered,
                visible: self.last_visible,
                animating: is_animating_prev || morphing,
                top_offset_px: top_y,
                trigger_width_px: trigger_w,
                pixels_per_point: ppp,
            })
        };

        self.state.set_peeking(raw_hovered);
        let mut hover_dwell_until: Option<Instant> = None;
        let hovered = if self.state.hovered {
            if raw_hovered {
                true
            } else {
                self.hover_dwell_since = None;
                false
            }
        } else if raw_hovered {
            if self.config.hover_delay_ms == 0 {
                true
            } else {
                let since = *self.hover_dwell_since.get_or_insert(now);
                let ready_at = since + Duration::from_millis(self.config.hover_delay_ms);
                if now >= ready_at {
                    true
                } else {
                    self.state.hold_collapse_during_hover(now);
                    hover_dwell_until = Some(ready_at);
                    false
                }
            }
        } else {
            self.hover_dwell_since = None;
            false
        };
        let hover_changed = self.state.set_hovered(hovered, now);

        self.state.tick(now);

        if self.state.visual != self.last_visual_state {
            let prev_v = self.last_visual_state;
            self.last_visual_state = self.state.visual;
            if prev_v == IslandVisualState::Expanded && self.state.visual == IslandVisualState::Idle
            {
                self.lyric_height_cache = None;
                self.pending_tab_switch = None;
                platform::trim_heap();
            }
        }

        let hiding_for_screenshot = self.screenshot_hide_until.is_some_and(|t| now < t);
        if !hiding_for_screenshot {
            self.screenshot_hide_until = None;
        }
        let want_visible = !hiding_for_screenshot && self.state.should_be_visible(now);
        let target_vis = if want_visible { 1.0 } else { 0.0 };
        let vis_diff = target_vis - self.visibility_anim;
        let vis_animating = !hiding_for_screenshot && vis_diff.abs() >= 0.004;
        if hiding_for_screenshot {
            self.visibility_anim = 0.0;
        } else if vis_animating {
            self.visibility_anim += vis_diff * (1.0 - (-15.0 * dt).exp());
            if (target_vis - self.visibility_anim).abs() < 0.004 {
                self.visibility_anim = target_vis;
            }
        } else {
            self.visibility_anim = target_vis;
        }
        let visible = want_visible || self.visibility_anim > 0.01;
        let became_visible = visible && !self.last_visible;
        let visibility_changed = visible != self.last_visible;
        if visibility_changed {
            self.last_visible = visible;
            // On Eframe (Windows/X11), keep the OS window shown and rely on transparent
            // rendering + WS_EX_TRANSPARENT passthrough (or 1x1 sizing on Linux) when hidden;
            // calling SW_HIDE suppresses WM_PAINT so request_repaint() cannot wake logic() again.
        }
        if mode == OverlayBackendMode::Eframe {
            if became_visible {
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
                platform::ensure_overlay_topmost(WINDOW_TITLE, true);
            } else if visible && !(self.state.hide_in_fullscreen && self.state.fullscreen_active) {
                platform::ensure_overlay_topmost(WINDOW_TITLE, false);
            }

            if self.show_settings
                && self.settings_os_focus_pending
                && !self.settings_focus_requested
            {
                if platform::bring_window_to_front(SETTINGS_WINDOW_TITLE) {
                    self.settings_os_focus_pending = false;
                } else {
                    ctx.request_repaint();
                }
            }
        }

        let target = self.target_size();
        if became_visible {
            let s = self.config.scale;
            self.current_size = Vec2::new(
                (target.x * 0.78).max(48.0 * s),
                (target.y * 0.62).max(18.0 * s),
            );
            self.size_velocity = Vec2::new(180.0 * s, 90.0 * s);
        }
        let expanding_x = target.x > self.current_size.x + 1.0;
        let expanding_y = target.y > self.current_size.y + 1.0;
        let (omega_x, zeta_x) = if expanding_x {
            (16.5, 0.68)
        } else {
            (15.5, 0.76)
        };
        let (omega_y, zeta_y) = if expanding_y {
            (14.8, 0.70)
        } else {
            (14.0, 0.78)
        };

        let (nx, vx) = step_spring(
            self.current_size.x,
            self.size_velocity.x,
            target.x,
            omega_x,
            zeta_x,
            dt,
        );
        let (ny, vy) = step_spring(
            self.current_size.y,
            self.size_velocity.y,
            target.y,
            omega_y,
            zeta_y,
            dt,
        );
        let min_w = (60.0 * self.config.scale).min(target.x);
        let min_h = (22.0 * self.config.scale).min(target.y);
        self.current_size = Vec2::new(nx.max(min_w), ny.max(min_h));
        self.size_velocity = Vec2::new(vx, vy);

        let animating =
            (target - self.current_size).length_sq() > 0.09 || self.size_velocity.length_sq() > 1.0;
        if !animating {
            self.current_size = target;
            self.size_velocity = Vec2::ZERO;
        }

        let rounded_size = Vec2::new(self.current_size.x.round(), self.current_size.y.round());
        if mode == OverlayBackendMode::Eframe {
            if cfg!(windows) {
                // On Windows, keep one permanent transparent canvas at y = 0: opening, closing and
                // notch morphing only repaint inside it, so the OS window is never resized mid-animation.
                let canvas_size = permanent_canvas_size(&self.config);
                if (canvas_size - self.applied_window_size).length_sq() > 0.25 {
                    self.applied_window_size = canvas_size;
                    let win_x = ((screen_w - canvas_size.x) * 0.5).max(0.0);
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(canvas_size));
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(win_x, 0.0)));
                }
                if visible {
                    platform::pin_window_top_y(WINDOW_TITLE, 0);
                }
                let passthrough = !want_visible || !raw_hovered;
                if self.last_passthrough != Some(passthrough) {
                    self.last_passthrough = Some(passthrough);
                    platform::set_overlay_click_through(WINDOW_TITLE, passthrough);
                }
            } else {
                let target_window_size = if visible {
                    rounded_size
                } else {
                    Vec2::splat(1.0)
                };
                if (target_window_size - self.applied_size).length_sq() > 0.25
                    || (top_y - self.applied_top_y).abs() > 0.25
                    || hover_changed
                    || became_visible
                    || visibility_changed
                {
                    self.applied_size = target_window_size;
                    self.applied_top_y = top_y;
                    let x = ((screen_w - rounded_size.x) * 0.5).max(0.0);
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(target_window_size));
                    if platform::should_send_outer_position() {
                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, top_y)));
                    }
                    if visible {
                        platform::sync_overlay_window(
                            WINDOW_TITLE,
                            x,
                            top_y,
                            rounded_size.x,
                            rounded_size.y,
                            self.config.notch_dock_mode,
                        );
                    }
                }
            }
        }

        self.sync_notif_icon_textures(ctx);
        if self.config.background_material == BackgroundMaterial::Acrylic {
            self.ensure_acrylic_grain_texture(ctx);
        }

        let mascot_in_home = visible
            && self.state.visual == IslandVisualState::Expanded
            && self.state.active.is_none()
            && self.active_tab == IslandTab::Overview
            && self.config.show_idle_mascot
            && !self.state.paused;
        let mascot_active = visible && self.is_mascot_visible_in_idle();
        let mascot_shown = mascot_active || mascot_in_home;
        let mut mascot_animating = false;
        let mut mascot_blinking = false;
        let mut mascot_cursor_recent = false;
        if mascot_shown {
            if let Some(info) = platform::cursor_screen_info(ppp) {
                let moved = self.mascot_last_cursor.is_none_or(|(px, py)| {
                    (px - info.cursor_x).abs() > 1.5 || (py - info.cursor_y).abs() > 1.5
                });
                if moved {
                    self.mascot_last_cursor = Some((info.cursor_x, info.cursor_y));
                    self.mascot_cursor_moved_at = Some(now);
                }
                let island_cx = info.screen_x + info.screen_w * 0.5;
                let island_cy = info.screen_y + top_y + self.current_size.y * 0.5;
                let dx = ((info.cursor_x - island_cx) / (info.screen_w * 0.34).max(120.0))
                    .clamp(-1.0, 1.0);
                let dy = ((info.cursor_y - island_cy) / (info.screen_h * 0.42).max(120.0))
                    .clamp(-1.0, 1.0);
                let v = Vec2::new(dx, dy);
                self.mascot_eye_target = if v.length() > 1.0 { v.normalized() } else { v };
            } else if let Some(local_pos) = ctx.input(|i| i.pointer.hover_pos()) {
                let center = self.current_size * 0.5;
                let dx = ((local_pos.x - center.x) / (self.current_size.x * 0.45).max(20.0))
                    .clamp(-1.0, 1.0);
                let dy = ((local_pos.y - center.y) / (self.current_size.y * 0.45).max(16.0))
                    .clamp(-1.0, 1.0);
                let v = Vec2::new(dx, dy);
                self.mascot_eye_target = if v.length() > 1.0 { v.normalized() } else { v };
                self.mascot_cursor_moved_at = Some(now);
            }

            let diff = self.mascot_eye_target - self.mascot_eye_offset;
            if diff.length() > 0.008 {
                let blend = 1.0 - (-18.0 * dt).exp();
                self.mascot_eye_offset += diff * blend;
                mascot_animating = true;
            } else {
                self.mascot_eye_offset = self.mascot_eye_target;
            }
            mascot_cursor_recent = self
                .mascot_cursor_moved_at
                .is_some_and(|at| now.saturating_duration_since(at) < Duration::from_millis(250));

            if let Some(started) = self.mascot_blink_started_at {
                let elapsed_ms = now.saturating_duration_since(started).as_secs_f32() * 1000.0;
                if elapsed_ms >= 170.0 {
                    self.mascot_blink_started_at = None;
                    self.mascot_eye_open = 1.0;
                    let jitter = ((now.saturating_duration_since(started).as_nanos()
                        ^ self.last_frame.elapsed().as_nanos())
                        % 1700) as u64;
                    self.mascot_blink_next_at = now + Duration::from_millis(3600 + jitter);
                } else {
                    self.mascot_eye_open = mascot_blink_open_factor(elapsed_ms);
                    mascot_blinking = true;
                }
            } else if now >= self.mascot_blink_next_at {
                self.mascot_blink_started_at = Some(now);
                self.mascot_eye_open = mascot_blink_open_factor(8.0);
                mascot_blinking = true;
            } else {
                self.mascot_eye_open = 1.0;
            }
        } else {
            self.mascot_blink_started_at = None;
            self.mascot_eye_open = 1.0;
        }

        let playing_music =
            self.config.show_lyrics && self.media.as_ref().is_some_and(|m| m.is_playing);
        if playing_music && !self.state.paused {
            let _ = self.music_play_started_at.get_or_insert(now);
        } else {
            self.music_play_started_at = None;
        }
        let gooey_animating =
            if self.state.active.is_some() && self.state.visual == IslandVisualState::Compact {
                match self.notif_gooey_started_at {
                    Some(started)
                        if now.saturating_duration_since(started)
                            < Duration::from_millis(NOTIF_GOOEY_MS) =>
                    {
                        true
                    }
                    Some(_) => {
                        self.notif_gooey_started_at = None;
                        false
                    }
                    None => false,
                }
            } else {
                self.notif_gooey_started_at = None;
                false
            };
        let playing_lyrics = playing_music && matches!(self.lyrics, LyricsData::Synced(_));
        let showing_idle_bars =
            (self.state.visual == IslandVisualState::Idle || mascot_in_home) && playing_music;
        let pill_lyric_animating = if self.config.show_lyrics
            && self.media.is_some()
            && self.state.visual == IslandVisualState::Idle
        {
            self.update_pill_lyric_transition(now)
        } else {
            let _ = self.update_pill_lyric_transition(now);
            false
        };
        let showing_live_seconds = self.state.visual == IslandVisualState::Idle
            && self.effective_idle_mode() == IdleDisplayMode::Clock
            && self.config.clock_show_seconds;
        let pomodoro_running = self.pomodoro.running;
        let battery_charging_animating = self.active_tab == IslandTab::Battery
            && self.system_metrics.battery.is_some_and(|bat| {
                matches!(
                    bat.status,
                    crate::battery::BatteryStatus::Charging | crate::battery::BatteryStatus::Full
                )
            });

        let notif_countdown_animating = visible
            && self.state.active.is_some()
            && !self.state.hovered
            && self.state.collapse_remaining_frac(now).is_some();
        let dock_animating = self.slider_dock_hover > 0.01 && self.slider_dock_hover < 0.99;

        let mut repaint_after = if animating
            || morphing
            || vis_animating
            || hover_changed
            || fs_changed
            || pill_lyric_animating
            || tab_switching
            || gooey_animating
            || dock_animating
        {
            Duration::ZERO
        } else if !visible {
            Duration::from_millis(250)
        } else if mascot_blinking || notif_countdown_animating {
            Duration::from_millis(16)
        } else if (playing_lyrics && self.config.karaoke_lyrics)
            || showing_idle_bars
            || battery_charging_animating
            || mascot_animating
        {
            Duration::from_millis(20)
        } else if mascot_shown && mascot_cursor_recent {
            Duration::from_millis(45)
        } else if mascot_shown {
            Duration::from_millis(90)
        } else if playing_lyrics || showing_live_seconds || pomodoro_running {
            Duration::from_millis(250)
        } else if let Some(deadline) = self
            .state
            .next_deadline()
            .or_else(|| self.state.auto_hide_deadline())
        {
            deadline
                .saturating_duration_since(now)
                .min(Duration::from_millis(80))
        } else if let Some(demo_at) = self.demo_deadline {
            demo_at.saturating_duration_since(now)
        } else {
            Duration::from_millis(80)
        };
        if let Some(until) = hover_dwell_until {
            repaint_after = repaint_after.min(until.saturating_duration_since(now));
        }
        if let Some(until) = tab_delay_pending_until {
            repaint_after = repaint_after.min(until.saturating_duration_since(now));
        }
        if mascot_shown && !mascot_blinking && self.mascot_blink_next_at > now {
            repaint_after =
                repaint_after.min(self.mascot_blink_next_at.saturating_duration_since(now));
        }

        let mut want_exit = want_exit;
        if mode == OverlayBackendMode::Eframe || mode == OverlayBackendMode::WindowsLayered {
            if self.channels.daemon_tx.is_some() {
                if !visible && !self.show_settings && self.demo_deadline.is_none() {
                    let since = *self.hidden_since.get_or_insert(now);
                    if now.duration_since(since) >= Duration::from_millis(1500) {
                        if let Some(tx) = &self.channels.daemon_tx {
                            let _ = tx.send(UiToDaemon::UiClosing);
                        }
                        self.allow_close = true;
                        want_exit = true;
                        if mode == OverlayBackendMode::Eframe {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    }
                } else {
                    self.hidden_since = None;
                }
            }
            if mode == OverlayBackendMode::Eframe {
                if repaint_after.is_zero() {
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(repaint_after);
                }
            }
        }

        let open_settings_requested = if mode != OverlayBackendMode::Eframe {
            let req = self.show_settings || tray_open_settings;
            self.show_settings = false;
            self.settings_focus_requested = false;
            self.settings_os_focus_pending = false;
            req
        } else {
            false
        };

        OverlayStep {
            visible,
            size: rounded_size,
            top_y,
            repaint_after,
            want_exit,
            open_settings_requested,
        }
    }

    pub fn render_island_ui(&mut self, ui: &mut egui::Ui, allow_inline_settings: bool) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let is_light = self.is_light_surface();
        let accent_rgb = self.effective_accent_rgb();
        apply_overlay_visuals(ui, is_light, accent_rgb, self.text_color32());

        // Left/Right arrows switch tabs in expanded mode. Skip when a text field owns focus.
        if self.state.visual == IslandVisualState::Expanded && self.state.active.is_none() {
            let left = ui.input(|i| i.key_pressed(egui::Key::ArrowLeft));
            let right = ui.input(|i| i.key_pressed(egui::Key::ArrowRight));
            let typing = ui.ctx().memory(|m| m.focused().is_some());
            if !typing && (left || right) {
                let dir = if left { -1 } else { 1 };
                let next = navigate_tab(self.active_tab, dir, &self.config);
                self.switch_tab(next, dir as f32, &ctx);
            }
        }

        if self.effective_idle_mode() == IdleDisplayMode::Clock {
            let s = self.config.scale;
            let with_mascot = self.config.show_idle_mascot && !self.state.paused;
            let (time_str, tz_opt) = clock_display_parts(&self.config);
            let stable_time = stabilized_clock_measure_text(&time_str);
            if self
                .clock_width_cache
                .as_ref()
                .is_none_or(|(cached, cached_m, _)| {
                    cached != &stable_time || *cached_m != with_mascot
                })
            {
                // Width changes at most once per displayed second; avoid re-laying out the
                // clock glyphs on every repaint (a per-frame allocation in the idle pill).
                let job = build_clock_layout_job(
                    &stable_time,
                    tz_opt.as_deref(),
                    Color32::WHITE,
                    Color32::WHITE,
                    s,
                );
                let text_w = ui.painter().layout_job(job).size().x;
                let lead_and_gap = if with_mascot {
                    (20.0 * s) + (7.0 * s)
                } else {
                    (4.2 * s) * 4.0
                };
                let chrome_and_pad = 26.0 + 16.0 * s;
                let measured = (lead_and_gap + text_w + chrome_and_pad)
                    .ceil()
                    .max(96.0 * s);
                self.clock_width_cache = Some((stable_time, with_mascot, measured));
            }
            let measured = self
                .clock_width_cache
                .as_ref()
                .map(|(_, _, w)| *w)
                .unwrap_or(96.0 * s);
            if self
                .clock_auto_width
                .is_none_or(|prev| (prev - measured).abs() > 0.5)
            {
                self.clock_auto_width = Some(measured);
                ctx.request_repaint();
            }
        }

        let is_music_card = self.state.visual == IslandVisualState::Expanded
            && self.state.active.is_none()
            && self.active_tab == IslandTab::Music
            && self.media.is_some();
        if is_music_card {
            self.sync_album_art_texture(&ctx);
        }

        let ear_w = self.notch_ear_width();
        let vis = self.visibility_anim.clamp(0.0, 1.0);
        if vis > 0.005 {
            let top_y = self.effective_top_offset();
            let slide_y = -((self.current_size.y + top_y) * (1.0 - vis)) * 0.65;

            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let canvas = ui.max_rect();
                    let card_rect = if canvas.width() > self.current_size.x + 2.0
                        || canvas.height() > self.current_size.y + 2.0
                    {
                        let card_x =
                            canvas.left() + ((canvas.width() - self.current_size.x) * 0.5).max(0.0);
                        let card_y = canvas.top() + top_y + slide_y;
                        Rect::from_min_size(Pos2::new(card_x, card_y), self.current_size)
                    } else {
                        canvas
                    };
                    self.last_egui_hovered = ui.rect_contains_pointer(card_rect);

                    let body_w = (card_rect.width() - ear_w * 2.0).max(1.0);
                    let max_r = ((card_rect.height() * 0.5)
                        .floor()
                        .min((body_w * 0.5).floor()))
                    .clamp(0.0, 28.0) as u8;
                    let pill_radius = (card_rect.height() * 0.5).clamp(12.0, 28.0);
                    let notch_radius = (14.0 * self.config.scale).clamp(10.0, 20.0);
                    let raw_bot_radius = if self.state.visual == IslandVisualState::Expanded {
                        self.config.corner_radius.min(26)
                    } else {
                        lerp_u8(
                            pill_radius.round() as u8,
                            notch_radius.round() as u8,
                            self.notch_morph,
                        )
                    };
                    let bot_radius = raw_bot_radius.min(max_r);
                    let top_corner_factor = (1.0 - self.notch_morph * 2.0).clamp(0.0, 1.0);
                    let top_radius = ((bot_radius as f32) * top_corner_factor).round() as u8;
                    let material = self.config.background_material;
                    let surface_accent = self.effective_accent();
                    let docked = ear_w > 0.5;
                    let gooey_t = if self.state.visual == IslandVisualState::Compact {
                        self.notif_gooey_started_at.and_then(|started| {
                            let dur = Duration::from_millis(NOTIF_GOOEY_MS).as_secs_f32();
                            let elapsed = now.saturating_duration_since(started).as_secs_f32();
                            (elapsed < dur).then_some((elapsed / dur).clamp(0.0, 1.0))
                        })
                    } else {
                        None
                    };
                    let idle_w_ref = self.config.idle_width * self.config.scale + ear_w * 2.0;

                    let (pad_x, pad_y) = if is_music_card {
                        let [br, bg, bb, ba] = self.config.bg_color;
                        let card_a = ((ba.max(228) as f32) * vis).round() as u8;
                        let raw_bg = Color32::from_rgba_unmultiplied(br, bg, bb, card_a);
                        let (fill, _) =
                            material_surface_colors(raw_bg, surface_accent, material, docked);
                        paint_island_surface(
                            ui.painter(),
                            card_rect,
                            SurfaceStyle {
                                ear_w,
                                top_radius,
                                bot_radius,
                                fill,
                                grad_tex: None,
                                grain_tex: self.acrylic_grain_tex.as_ref(),
                                accent: surface_accent,
                                material,
                                gooey_t: None,
                                gooey_idle_w: idle_w_ref,
                                scale: self.config.scale,
                            },
                        );
                        if self.config.expanded_lyrics_album_background
                            && self.config.show_lyrics
                            && let Some(tex) = self.album_art_tex.as_ref()
                        {
                            let cover_tint =
                                Color32::from_rgba_unmultiplied(255, 255, 255, (228.0 * vis) as u8);
                            let scrim_col = if is_light_color(self.text_color32()) {
                                Color32::from_rgba_unmultiplied(8, 9, 13, (128.0 * vis) as u8)
                            } else {
                                Color32::from_rgba_unmultiplied(244, 246, 250, (168.0 * vis) as u8)
                            };
                            let uv_rect = cover_fill_uv(tex.size_vec2(), card_rect.size());
                            let mut painter = ui.painter().clone();
                            painter.set_clip_rect(card_rect);
                            if ear_w > 0.5 {
                                painter.add(Shape::mesh(build_notch_surface_mesh_uv(
                                    card_rect,
                                    ear_w,
                                    bot_radius,
                                    cover_tint,
                                    Some((tex.id(), uv_rect)),
                                )));
                                painter.add(Shape::mesh(build_notch_surface_mesh(
                                    card_rect, ear_w, bot_radius, scrim_col, None,
                                )));
                            } else {
                                let radius = CornerRadius {
                                    nw: top_radius,
                                    ne: top_radius,
                                    sw: bot_radius,
                                    se: bot_radius,
                                };
                                painter.add(
                                    RectShape::filled(card_rect, radius, cover_tint)
                                        .with_texture(tex.id(), uv_rect),
                                );
                                painter.add(RectShape::filled(card_rect, radius, scrim_col));
                            }
                        }
                        (16.0 + ear_w, 2.0 * self.config.scale)
                    } else {
                        let [br, bg, bb, ba] = self.config.bg_color;
                        let raw_fill = Color32::from_rgba_unmultiplied(
                            br,
                            bg,
                            bb,
                            ((ba as f32) * vis).round() as u8,
                        );
                        let (fill, _) =
                            material_surface_colors(raw_fill, surface_accent, material, docked);
                        let pill_album_gradient = self.config.pill_album_cover_color
                            && self.config.show_lyrics
                            && self.state.visual == IslandVisualState::Idle
                            && self.effective_idle_mode() == IdleDisplayMode::Lyrics
                            && self.media.as_ref().is_some_and(|m| m.is_playing)
                            && self.album_art_tex.is_some();
                        let grad_tex = if pill_album_gradient {
                            let album_rgb = self
                                .media
                                .as_ref()
                                .and_then(|m| m.album_art.as_ref())
                                .and_then(|a| a.dominant_rgb)
                                .unwrap_or(accent_rgb);
                            self.ensure_gradient_texture(
                                &ctx,
                                fill.to_srgba_unmultiplied(),
                                album_rgb,
                                true,
                            );
                            self.gradient_tex.as_ref()
                        } else {
                            None
                        };

                        paint_island_surface(
                            ui.painter(),
                            card_rect,
                            SurfaceStyle {
                                ear_w,
                                top_radius,
                                bot_radius,
                                fill,
                                grad_tex,
                                grain_tex: self.acrylic_grain_tex.as_ref(),
                                accent: surface_accent,
                                material,
                                gooey_t,
                                gooey_idle_w: idle_w_ref,
                                scale: self.config.scale,
                            },
                        );
                        // Expanded content sits almost flush with the card top; the previous
                        // symmetric 9 px inset read as an empty strip above the header.
                        let py = match self.state.visual {
                            IslandVisualState::Expanded => 2.0 * self.config.scale,
                            IslandVisualState::Idle => 5.0,
                            IslandVisualState::Compact => 7.0 * self.config.scale,
                        };
                        (13.0 + ear_w, py)
                    };

                    let inner_rect = card_rect.shrink2(Vec2::new(pad_x, pad_y));
                    if inner_rect.width() >= 10.0 && inner_rect.height() >= 8.0 {
                        ui.scope_builder(egui::UiBuilder::new().max_rect(inner_rect), |ui| {
                            ui.set_clip_rect(card_rect);
                            ui.multiply_opacity(vis);
                            match self.state.visual {
                                IslandVisualState::Expanded => {
                                    let expand_alpha = ((card_rect.height()
                                        - 30.0 * self.config.scale)
                                        / (32.0 * self.config.scale))
                                        .clamp(0.0, 1.0);
                                    if expand_alpha > 0.02 {
                                        ui.multiply_opacity(expand_alpha);
                                        self.render_expanded(ui, &ctx, now);
                                    }
                                }
                                IslandVisualState::Compact => {
                                    self.render_compact(ui, now, gooey_t);
                                }
                                IslandVisualState::Idle => self.render_idle(ui, &ctx, now),
                            }
                        });
                    }
                });
        }

        if !allow_inline_settings {
            self.installed_fonts = None;
            return;
        }
        if !self.show_settings {
            self.installed_fonts = None;
        }

        let prev_lyric_opts = (
            self.config.romaji_lyrics,
            self.config.karaoke_lyric_mode,
            self.config.translate_lyrics,
            self.config.lyric_translate_lang.clone(),
        );
        let mut config_dirty = false;
        let mut test_notif_req = false;
        render_settings_viewport(
            &ctx,
            SettingsWindowState {
                open: &mut self.show_settings,
                focus_requested: &mut self.settings_focus_requested,
                tab: &mut self.settings_tab,
                config: &mut self.config,
                todos: &mut self.todos,
                new_todo_input: &mut self.new_todo_input,
                calendar_url_input: &mut self.calendar_url_input,
                calendar_events: &self.calendar_events,
                calendar_status: &self.calendar_status,
                calendar_cmd_tx: &self.channels.calendar_cmd_tx,
                config_dirty: &mut config_dirty,
                test_notification_requested: &mut test_notif_req,
                installed_fonts: &mut self.installed_fonts,
                font_search: &mut self.font_search,
            },
        );
        if test_notif_req {
            self.push_test_notification(now);
            ctx.request_repaint();
        }
        if config_dirty {
            self.sync_runtime_config(&ctx, prev_lyric_opts, now);
            if let Some(tx) = &self.channels.sysmon_cmd_tx {
                let _ = tx.send(SysmonCommand::SetConfig {
                    enabled: self.config.taskbar_monitor_enabled,
                    interval_ms: self.config.taskbar_interval_ms,
                    collect_disk: self.config.taskbar_show_disk,
                    collect_net: self.config.taskbar_show_network,
                });
            }
            if let Some(tx) = &self.channels.daemon_tx {
                let _ = tx.send(UiToDaemon::ConfigSaved(self.config.clone()));
            } else {
                if let Err(err) = self.config.save() {
                    eprintln!("Failed to save config: {err}");
                }
                if let Err(err) = platform::set_autostart(self.config.start_with_os) {
                    eprintln!("Failed to apply autostart setting: {err}");
                }
            }
            ctx.request_repaint();
        }
    }
}

#[cfg(not(windows))]
impl eframe::App for IslandApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let step = self.step_logic(ctx, OverlayBackendMode::Eframe, false);
        // Only the tray "Exit" or intentional on-demand UI close may terminate the viewport.
        if step.want_exit {
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.allow_close && ui.input(|i| i.viewport().close_requested()) {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
        }
        self.render_island_ui(ui, true);
    }
}

impl IslandApp {
    fn render_idle(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let align = self.text_align();
        let s = self.config.scale;

        if let ListenerStatus::AccessDenied(msg) = &self.state.listener_status {
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new("!")
                        .color(Color32::from_rgb(255, 190, 90))
                        .strong(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(msg)
                            .font(FontId::proportional(11.0 * s))
                            .color(text_col),
                    )
                    .truncate(),
                );
            });
            return;
        }

        match self.effective_idle_mode() {
            IdleDisplayMode::Lyrics if self.config.show_lyrics && self.media.is_some() => {
                self.sync_album_art_texture(ctx);
                if let Some(track) = &self.media {
                    let pos_ms = self.current_lyric_ms(now);
                    let active = active_karaoke(&self.lyrics, pos_ms);

                    let music_mascot =
                        track.is_playing && self.config.show_idle_mascot && !self.state.paused;
                    let badge_sz = 18.0 * s;
                    let bars_w = if music_mascot { 24.0 * s } else { 18.0 * s };
                    let box_h = if music_mascot { 22.0 * s } else { 20.0 * s };
                    let bars_reserve = if music_mascot { 28.0 * s } else { 22.0 * s };
                    let swapped = self.config.swap_pill_mascot_cover;
                    let play_secs = self.play_elapsed_secs(now);
                    let is_light = self.is_light_surface();
                    let karaoke_style = KaraokePaintStyle {
                        anim: self.config.karaoke_animation,
                        time_secs: ui.input(|i| i.time) as f32,
                        accent,
                        scale: s,
                    };
                    let calm_karaoke = KaraokePaintStyle {
                        anim: KaraokeAnimation::Classic,
                        ..karaoke_style
                    };
                    let paint_cover = |ui: &mut egui::Ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::splat(badge_sz), Sense::hover());
                        let rad = CornerRadius::same((5.0 * s).round() as u8);
                        ui.painter()
                            .rect_filled(rect, rad, surface_tint(is_light, 26));
                        if let Some(tex) = self.album_art_tex.as_ref() {
                            let mut p = ui.painter().clone();
                            p.set_clip_rect(rect);
                            p.add(RectShape::filled(rect, rad, Color32::WHITE).with_texture(
                                tex.id(),
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            ));
                        } else {
                            ui.painter()
                                .circle_filled(rect.center(), badge_sz * 0.34, text_col);
                            paint_icon(
                                ui.painter(),
                                Rect::from_center_size(rect.center(), Vec2::splat(10.0 * s)),
                                IconKind::MusicNote,
                                contrast_fg(text_col),
                            );
                        }
                    };
                    let paint_mascot = |ui: &mut egui::Ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(bars_w, box_h),
                            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                            |ui| {
                                let secs = ui.input(|i| i.time) as f32;
                                if music_mascot {
                                    let (m_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(bars_w, box_h),
                                        Sense::hover(),
                                    );
                                    paint_mascot_music(
                                        ui.painter(),
                                        m_rect,
                                        self.mascot_eye_offset,
                                        self.mascot_eye_open,
                                        Some(mascot_glow_color(accent, text_col)),
                                        text_col,
                                        mascot_music_motion(play_secs),
                                    );
                                } else {
                                    render_audio_bars(ui, secs, track.is_playing, text_col, s);
                                }
                            },
                        );
                    };
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0 * s;
                        if swapped {
                            paint_mascot(ui);
                        } else {
                            paint_cover(ui);
                        }
                        ui.add_space(3.0 * s);
                        let text_w = (ui.available_width() - bars_reserve).max(40.0);
                        let lyric_anim = lyric_transition_state(
                            self.pill_lyric_anim.started_at,
                            self.pill_lyric_anim.direction,
                            now,
                        );
                        let pill_tr =
                            if self.config.show_pill_translation && self.config.translate_lyrics {
                                active.and_then(|k| k.translation)
                            } else {
                                None
                            };
                        let has_tr_space = pill_tr.is_some()
                            || (lyric_anim.is_some()
                                && self.pill_lyric_anim.prev_translation.is_some());
                        let text_col_h = if has_tr_space { 32.0 * s } else { 20.0 * s };
                        let show_note = align == egui::Align::LEFT;
                        ui.allocate_ui_with_layout(
                            Vec2::new(text_w, text_col_h),
                            egui::Layout::top_down(align),
                            |ui| {
                                ui.set_clip_rect(ui.max_rect());
                                ui.spacing_mut().item_spacing.y = 1.0 * s;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0 * s;
                                    if show_note {
                                        let (note_rect, _) = ui.allocate_exact_size(
                                            Vec2::splat(11.0 * s),
                                            Sense::hover(),
                                        );
                                        paint_icon(
                                            ui.painter(),
                                            note_rect,
                                            IconKind::MusicNote,
                                            muted,
                                        );
                                    }
                                    if let Some(k) = active {
                                        let lyric_text = match self.config.karaoke_lyric_mode {
                                            KaraokeLyricMode::Romaji => k.romaji.unwrap_or(k.text),
                                            KaraokeLyricMode::Translate => {
                                                k.translation.unwrap_or(k.text)
                                            }
                                            KaraokeLyricMode::Original => k.text,
                                        };
                                        let font = lyrics_bold_font(11.5 * s);
                                        if let Some((ease, out_frac, in_frac)) = lyric_anim {
                                            let avail_w = ui.available_width().max(24.0);
                                            let (row_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(avail_w, 16.0 * s),
                                                Sense::hover(),
                                            );
                                            let shift_px = 11.0 * s;
                                            if let Some(prev) = &self.pill_lyric_anim.prev_text {
                                                let out_dim = scale_color_alpha(muted, 1.0 - ease);
                                                let out_lit =
                                                    scale_color_alpha(text_col, 1.0 - ease);
                                                let prev_prog = if self.config.karaoke_lyrics {
                                                    self.pill_lyric_anim.prev_progress
                                                } else {
                                                    1.0
                                                };
                                                paint_karaoke_in_rect(
                                                    ui.painter(),
                                                    row_rect,
                                                    prev,
                                                    prev_prog,
                                                    font.clone(),
                                                    out_dim,
                                                    out_lit,
                                                    out_frac * shift_px,
                                                    align,
                                                    if self.config.karaoke_lyrics {
                                                        karaoke_style
                                                    } else {
                                                        calm_karaoke
                                                    },
                                                );
                                            }
                                            let in_dim = scale_color_alpha(muted, ease);
                                            let in_lit = scale_color_alpha(text_col, ease);
                                            let prog = if self.config.karaoke_lyrics {
                                                k.progress
                                            } else {
                                                1.0
                                            };
                                            paint_karaoke_in_rect(
                                                ui.painter(),
                                                row_rect,
                                                lyric_text,
                                                prog,
                                                font,
                                                in_dim,
                                                in_lit,
                                                in_frac * shift_px,
                                                align,
                                                if self.config.karaoke_lyrics {
                                                    karaoke_style
                                                } else {
                                                    calm_karaoke
                                                },
                                            );
                                        } else if self.config.karaoke_lyrics {
                                            render_karaoke_line(
                                                ui,
                                                lyric_text,
                                                k.progress,
                                                font,
                                                muted,
                                                text_col,
                                                align,
                                                karaoke_style,
                                            );
                                        } else {
                                            render_aligned_truncated_text(
                                                ui, lyric_text, font, text_col, align,
                                            );
                                        }
                                    } else {
                                        let fallback = if track.artist.is_empty() {
                                            track.title.clone()
                                        } else {
                                            format!("{} — {}", track.artist, track.title)
                                        };
                                        render_aligned_truncated_text(
                                            ui,
                                            &fallback,
                                            FontId::proportional(11.5 * s),
                                            text_col,
                                            align,
                                        );
                                    }
                                });
                                if let Some((ease, out_frac, in_frac)) = lyric_anim {
                                    if self.pill_lyric_anim.prev_translation.is_some()
                                        || pill_tr.is_some()
                                    {
                                        let avail_w = ui.available_width().max(24.0);
                                        let (tr_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(avail_w, 12.0 * s),
                                            Sense::hover(),
                                        );
                                        let tr_font = FontId::proportional(9.5 * s);
                                        let tr_base = Color32::from_rgba_unmultiplied(
                                            text_col.r(),
                                            text_col.g(),
                                            text_col.b(),
                                            185,
                                        );
                                        let tr_shift = 8.0 * s;
                                        if let Some(prev_tr) =
                                            &self.pill_lyric_anim.prev_translation
                                        {
                                            let out_col = scale_color_alpha(tr_base, 1.0 - ease);
                                            paint_karaoke_in_rect(
                                                ui.painter(),
                                                tr_rect,
                                                prev_tr,
                                                1.0,
                                                tr_font.clone(),
                                                out_col,
                                                out_col,
                                                out_frac * tr_shift,
                                                align,
                                                calm_karaoke,
                                            );
                                        }
                                        if let Some(tr) = pill_tr {
                                            let in_col = scale_color_alpha(tr_base, ease);
                                            paint_karaoke_in_rect(
                                                ui.painter(),
                                                tr_rect,
                                                tr,
                                                1.0,
                                                tr_font,
                                                in_col,
                                                in_col,
                                                in_frac * tr_shift,
                                                align,
                                                calm_karaoke,
                                            );
                                        }
                                    }
                                } else if let Some(tr) = pill_tr {
                                    let tr_col = Color32::from_rgba_unmultiplied(
                                        text_col.r(),
                                        text_col.g(),
                                        text_col.b(),
                                        185,
                                    );
                                    render_aligned_truncated_text(
                                        ui,
                                        tr,
                                        FontId::proportional(9.5 * s),
                                        tr_col,
                                        align,
                                    );
                                }
                            },
                        );

                        ui.add_space(3.0 * s);
                        if swapped {
                            paint_cover(ui);
                        } else {
                            paint_mascot(ui);
                        }
                    });
                    return;
                }
            }
            IdleDisplayMode::Mascot => {
                let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                let m_sz = (rect.height() * 0.88).clamp(16.0 * s, 28.0 * s);
                let m_rect = Rect::from_center_size(rect.center(), Vec2::splat(m_sz));
                let col = if self.state.paused { muted } else { text_col };
                let glow = (!self.state.paused).then(|| mascot_glow_color(accent, col));
                let playing =
                    !self.state.paused && self.media.as_ref().is_some_and(|m| m.is_playing);
                if playing {
                    let play_secs = self.play_elapsed_secs(now);
                    paint_mascot_music(
                        ui.painter(),
                        m_rect,
                        self.mascot_eye_offset,
                        self.mascot_eye_open,
                        glow,
                        col,
                        mascot_music_motion(play_secs),
                    );
                } else {
                    paint_mascot_fx(
                        ui.painter(),
                        m_rect,
                        self.mascot_eye_offset,
                        self.mascot_eye_open,
                        glow,
                        col,
                    );
                }
                return;
            }
            IdleDisplayMode::Clock => {
                let (time_str, tz_opt) = clock_display_parts(&self.config);
                let dot_color = if self.state.paused {
                    Color32::from_gray(140)
                } else {
                    accent
                };
                let job = build_clock_layout_job(&time_str, tz_opt.as_deref(), text_col, muted, s);
                if self.config.show_idle_mascot && !self.state.paused {
                    let play_secs = self.play_elapsed_secs(now);
                    let music = self
                        .media
                        .as_ref()
                        .is_some_and(|m| m.is_playing)
                        .then(|| mascot_music_motion(play_secs));
                    render_mascot_label(
                        ui,
                        20.0 * s,
                        self.mascot_eye_offset,
                        self.mascot_eye_open,
                        Some(mascot_glow_color(accent, text_col)),
                        text_col,
                        music,
                        job,
                        egui::Align::Center,
                    );
                } else {
                    render_dot_label(ui, dot_color, 4.2 * s, job, egui::Align::Center);
                }
                return;
            }
            IdleDisplayMode::NextEvent if self.config.show_calendar => {
                let now_utc = chrono::Utc::now().timestamp();
                if let Some(ev) = upcoming_events(&self.calendar_events, now_utc, 1).first() {
                    let cd = format_countdown(ev.start_utc, ev.end_utc, now_utc);
                    let avail_w = ui.available_width().max(40.0);
                    let cd_font = FontId::proportional(10.5 * s);
                    let sum_font = FontId::proportional(11.0 * s);
                    let cd_w = ui
                        .painter()
                        .layout_no_wrap(format!("{cd}  "), cd_font.clone(), accent)
                        .size()
                        .x;
                    let sum_budget = (avail_w - cd_w).max(20.0);
                    let shown_summary = truncate_with_ellipsis(&ev.summary, |t| {
                        ui.painter()
                            .layout_no_wrap(t.to_owned(), sum_font.clone(), text_col)
                            .size()
                            .x
                            <= sum_budget
                    });
                    let mut job = LayoutJob::default();
                    job.append(
                        &cd,
                        0.0,
                        TextFormat {
                            font_id: cd_font,
                            color: accent,
                            valign: egui::Align::Center,
                            ..Default::default()
                        },
                    );
                    job.append(
                        &format!("  {shown_summary}"),
                        0.0,
                        TextFormat {
                            font_id: sum_font,
                            color: text_col,
                            valign: egui::Align::Center,
                            ..Default::default()
                        },
                    );
                    let galley = ui.painter().layout_job(job);
                    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                    let x = aligned_galley_x(rect.left(), rect.width(), galley.size().x, align);
                    let y = rect.center().y - galley.size().y * 0.5;
                    ui.painter().with_clip_rect(rect).galley(
                        Pos2::new(x, y),
                        galley,
                        Color32::TRANSPARENT,
                    );
                    return;
                }
            }
            IdleDisplayMode::Pomodoro if self.config.show_pomodoro => {
                let phase_col = match self.pomodoro.phase {
                    PomodoroPhase::Focus => accent,
                    PomodoroPhase::ShortBreak => Color32::from_rgb(96, 186, 150),
                    PomodoroPhase::LongBreak => Color32::from_rgb(136, 158, 214),
                };
                let dot_color = if self.pomodoro.running {
                    phase_col
                } else {
                    Color32::from_gray(145)
                };
                let mut job = LayoutJob::default();
                job.append(
                    &self.pomodoro.format_mm_ss(),
                    0.0,
                    TextFormat {
                        font_id: FontId::monospace(12.0 * s),
                        color: text_col,
                        ..Default::default()
                    },
                );
                job.append(
                    &format!("  {}", self.pomodoro.phase.short_label()),
                    0.0,
                    TextFormat {
                        font_id: FontId::proportional(9.5 * s),
                        color: muted,
                        ..Default::default()
                    },
                );
                render_dot_label(ui, dot_color, 3.0 * s, job, align);
                return;
            }
            IdleDisplayMode::Battery => {
                if let Some(bat) = self.system_metrics.battery {
                    let charging = matches!(
                        bat.status,
                        crate::battery::BatteryStatus::Charging
                            | crate::battery::BatteryStatus::Full
                            | crate::battery::BatteryStatus::PluggedNotCharging
                    );
                    let fill = match bat.status {
                        crate::battery::BatteryStatus::Charging
                        | crate::battery::BatteryStatus::Full => Color32::from_rgb(96, 186, 150),
                        _ if bat.percent <= self.config.battery_critical_pct => {
                            Color32::from_rgb(206, 116, 110)
                        }
                        _ if bat.percent <= self.config.battery_warn_pct => {
                            Color32::from_rgb(214, 168, 112)
                        }
                        _ => accent,
                    };
                    let mut job = LayoutJob::default();
                    job.append(
                        &format!("{}%", bat.percent),
                        0.0,
                        TextFormat {
                            font_id: FontId::monospace(12.0 * s),
                            color: text_col,
                            ..Default::default()
                        },
                    );
                    job.append(
                        &format!(
                            "  {}",
                            if charging {
                                bat.status.label()
                            } else {
                                "Battery"
                            }
                        ),
                        0.0,
                        TextFormat {
                            font_id: FontId::proportional(9.5 * s),
                            color: muted,
                            ..Default::default()
                        },
                    );
                    render_dot_label(ui, fill, 3.0 * s, job, align);
                } else {
                    let mut job = LayoutJob::default();
                    job.append(
                        "No battery",
                        0.0,
                        TextFormat {
                            font_id: FontId::proportional(11.0 * s),
                            color: muted,
                            valign: egui::Align::Center,
                            ..Default::default()
                        },
                    );
                    render_dot_label(ui, Color32::from_gray(140), 3.0 * s, job, align);
                }
                return;
            }
            _ => {}
        }

        let (dot_color, text) = if self.state.paused {
            (Color32::from_gray(140), "Paused")
        } else {
            (accent, "Liebert")
        };
        let mut job = LayoutJob::default();
        job.append(
            text,
            0.0,
            TextFormat {
                font_id: FontId::proportional(11.0 * s),
                color: muted,
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
        if self.config.show_idle_mascot && !self.state.paused {
            let play_secs = self.play_elapsed_secs(now);
            let music = self
                .media
                .as_ref()
                .is_some_and(|m| m.is_playing)
                .then(|| mascot_music_motion(play_secs));
            render_mascot_label(
                ui,
                19.0 * s,
                self.mascot_eye_offset,
                self.mascot_eye_open,
                Some(mascot_glow_color(accent, text_col)),
                text_col,
                music,
                job,
                egui::Align::Center,
            );
        } else {
            render_dot_label(ui, dot_color, 4.2 * s, job, egui::Align::Center);
        }
    }

    fn render_notif_icon(
        &self,
        ui: &mut egui::Ui,
        item: &NotificationItem,
        accent: Color32,
        size: f32,
        scale: f32,
    ) {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        paint_notif_avatar_in_rect(
            ui.painter(),
            rect,
            &item.app_name,
            self.lookup_notif_icon(item),
            accent,
            scale,
        );
    }

    fn render_compact(&self, ui: &mut egui::Ui, now: Instant, gooey_t: Option<f32>) {
        let Some(item) = &self.state.active else {
            return;
        };
        let accent = self.effective_accent();
        let brand = app_brand_color(&item.app_name, accent);
        let is_light = self.is_light_surface();
        let readable_brand = readable_brand_color_for_bg(brand, is_light);
        let text_col = self.text_color32();
        let body_col = notif_body_color32(text_col);
        let tint_28 = surface_tint(is_light, 28);
        // Notification layout always stays cleanly left-aligned regardless of config.text_align.
        let align = egui::Align::Min;
        let s = self.config.scale;
        let queued = self.state.queued_count();
        let bar_frac = self.state.collapse_remaining_frac(now);
        let full_w = ui.available_width().max(80.0);
        let total_h = ui.available_height().max(34.0 * s);
        let bar_reserve = if bar_frac.is_some() { 5.5 * s } else { 0.0 };
        let body_h = (total_h - bar_reserve).max(28.0 * s);

        let content_alpha = gooey_t.map_or(1.0, |t| ((t - 0.24) / 0.50).clamp(0.0, 1.0));
        let drop_glide = gooey_t.map_or(1.0, |t| smoothstep01((t - 0.10) / 0.56));
        if let Some(t) = gooey_t
            && content_alpha < 0.99
        {
            // During the gooey drop neck pinch, keep the avatar gliding cleanly from center into slot.
            let icon_sz = 28.0 * s;
            let row_r = ui.max_rect();
            let target_cx = row_r.left() + icon_sz * 0.5;
            let start_cx = row_r.center().x;
            let cx = start_cx + (target_cx - start_cx) * drop_glide;
            let cy = row_r.center().y - (1.0 - smoothstep01(t / 0.55)) * 6.0 * s;
            let icon_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(icon_sz));
            paint_notif_avatar_in_rect(
                ui.painter(),
                icon_rect,
                &item.app_name,
                self.lookup_notif_icon(item),
                brand,
                s,
            );
        }

        ui.scope_builder(egui::UiBuilder::new(), |ui| {
            ui.multiply_opacity(content_alpha);
            ui.allocate_ui_with_layout(
                Vec2::new(full_w, body_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0 * s, 2.0 * s);
                    if gooey_t.is_none() || content_alpha >= 0.99 {
                        self.render_notif_icon(ui, item, brand, 30.0 * s, s);
                    } else {
                        let _ = ui.allocate_exact_size(Vec2::splat(30.0 * s), Sense::hover());
                    }
                    let badge_reserve = if queued > 0 { 38.0 * s } else { 0.0 };
                    let text_w = (ui.available_width() - badge_reserve).max(60.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(text_w, body_h),
                        egui::Layout::top_down(align),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect());
                            ui.spacing_mut().item_spacing.y = 2.0 * s;
                            let show_app_badge = !item.app_name.eq_ignore_ascii_case(&item.title);
                            let app_font = ui_bold_font(9.2 * s);
                            let title_font = ui_bold_font(12.6 * s);
                            let badge_pad_x = 12.0;
                            let gap = 6.0 * s;
                            let badge_total_w = if show_app_badge {
                                let gw = ui
                                    .painter()
                                    .layout_no_wrap(
                                        item.app_name.clone(),
                                        app_font.clone(),
                                        readable_brand,
                                    )
                                    .size()
                                    .x;
                                gw + badge_pad_x + gap
                            } else {
                                0.0
                            };
                            let title_budget = (text_w - badge_total_w).max(20.0);
                            let shown_title = truncate_with_ellipsis(&item.title, |t| {
                                ui.painter()
                                    .layout_no_wrap(t.to_owned(), title_font.clone(), text_col)
                                    .size()
                                    .x
                                    <= title_budget
                            });
                            ui.allocate_ui_with_layout(
                                Vec2::new(text_w, 18.0 * s),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    if show_app_badge {
                                        egui::Frame::new()
                                            .fill(Color32::from_rgba_unmultiplied(
                                                brand.r(),
                                                brand.g(),
                                                brand.b(),
                                                52,
                                            ))
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(egui::Margin::symmetric(5, 1))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(&item.app_name)
                                                        .font(app_font)
                                                        .color(readable_brand),
                                                );
                                            });
                                        ui.add_space(gap);
                                    }
                                    ui.label(
                                        RichText::new(shown_title).font(title_font).color(text_col),
                                    );
                                },
                            );
                            let sub = if item.body.is_empty() {
                                &item.app_name
                            } else {
                                &item.body
                            };
                            let mut body_job = make_aligned_job(
                                sub,
                                FontId::proportional(11.3 * s),
                                body_col,
                                text_w,
                                align,
                            );
                            body_job.wrap.max_rows = 2;
                            body_job.wrap.break_anywhere = false;
                            let body_gal = ui.painter().layout_job(body_job);
                            let (b_rect, _) = ui.allocate_exact_size(
                                Vec2::new(text_w, body_gal.size().y.min(28.0 * s)),
                                Sense::hover(),
                            );
                            ui.painter().with_clip_rect(b_rect).galley(
                                galley_draw_pos(b_rect, text_w, &body_gal, align),
                                body_gal,
                                Color32::TRANSPARENT,
                            );
                        },
                    );
                    if queued > 0 {
                        ui.allocate_ui_with_layout(
                            Vec2::new(32.0 * s, 28.0 * s),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                egui::Frame::new()
                                    .fill(tint_28)
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(format!("+{queued}"))
                                                .font(ui_bold_font(10.2 * s))
                                                .color(text_col),
                                        );
                                    });
                            },
                        );
                    }
                },
            );

            if let Some(frac) = bar_frac {
                let track_h = 2.6 * s;
                let track_w = (full_w * 0.86).max(36.0);
                let (row_rect, _) =
                    ui.allocate_exact_size(Vec2::new(full_w, track_h + 1.5 * s), Sense::hover());
                let track_rect = Rect::from_center_size(
                    Pos2::new(row_rect.center().x, row_rect.bottom() - track_h * 0.5),
                    Vec2::new(track_w, track_h),
                );
                let r = CornerRadius::same((track_h * 0.5).ceil().clamp(1.0, 4.0) as u8);
                ui.painter().rect_filled(track_rect, r, tint_28);
                let fill_w = (track_w * frac).max(0.0);
                if fill_w > 0.5 {
                    let fill_rect =
                        Rect::from_center_size(track_rect.center(), Vec2::new(fill_w, track_h));
                    ui.painter().rect_filled(fill_rect, r, readable_brand);
                }
            }
        });
    }

    /// Single entry point for every tab change: keeps the transition delay, animation timer,
    /// and focus reset consistent across keyboard, side arrows, bottom slider dots, and Home.
    fn switch_tab(&mut self, next: IslandTab, direction: f32, ctx: &egui::Context) {
        let effective_current = self
            .pending_tab_switch
            .map_or(self.active_tab, |p| p.target);
        if next == effective_current {
            return;
        }
        self.volume_popup_open = false;
        self.lyrics_volume_popup_open = false;
        self.controls_modal = None;
        self.controls_modal_at = None;
        let dir = if direction < 0.0 { -1.0 } else { 1.0 };
        if self.config.tab_switch_delay_ms == 0 {
            if self.active_tab == IslandTab::Music || next == IslandTab::Music {
                self.music_scroll_focus_key = None;
            }
            self.pending_tab_switch = None;
            self.tab_switch = Some(TabSwitch {
                direction: dir,
                started_at: Instant::now(),
            });
            self.active_tab = next;
        } else {
            self.pending_tab_switch = Some(PendingTabSwitch {
                target: next,
                direction: dir,
                ready_at: Instant::now() + Duration::from_millis(self.config.tab_switch_delay_ms),
            });
        }
        // Input arrives in ui(), after step_logic() already chose the repaint cadence.
        ctx.request_repaint();
    }

    fn render_expanded(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let s = self.config.scale;
        let nav_card = ui.max_rect();
        let (tab_opacity, tab_dx) = match self.tab_switch {
            Some(sw) => {
                let (ease, slide) = tab_transition_state(&sw, now).unwrap_or((1.0, 0.0));
                (ease.clamp(0.15, 1.0), slide * 12.0 * s)
            }
            None => (1.0, 0.0),
        };

        if let Some(item) = &self.state.active {
            let brand = app_brand_color(&item.app_name, accent);
            let readable_brand = readable_brand_color_for_bg(brand, is_light);
            let body_col = notif_body_color32(text_col);
            let is_update_notif =
                item.id.starts_with("update-v") && self.available_update.is_some();
            let now_unix = chrono::Utc::now().timestamp().max(0) as u64;
            let age_lbl = format_notif_age(now_unix, item.timestamp);
            let row_h = 26.0 * s;
            let right_w = if is_update_notif {
                226.0 * s
            } else {
                170.0 * s
            };
            let left_w = (ui.available_width() - right_w - 6.0 * s).max(70.0);
            let mut open_settings_clicked = false;
            let mut open_inbox_clicked = false;
            let mut dismiss_clicked = false;
            let mut install_update_clicked = false;
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, row_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_clip_rect(ui.max_rect());
                        ui.spacing_mut().item_spacing.x = 6.0 * s;
                        self.render_notif_icon(ui, item, brand, 24.0 * s, s);
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(
                                brand.r(),
                                brand.g(),
                                brand.b(),
                                46,
                            ))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&item.app_name)
                                            .font(ui_bold_font(10.8 * s))
                                            .color(readable_brand),
                                    )
                                    .truncate(),
                                );
                            });
                        ui.label(
                            RichText::new(age_lbl)
                                .font(FontId::proportional(9.5 * s))
                                .color(muted),
                        );
                        let queued = self.state.queued_count();
                        if queued > 0 {
                            ui.label(
                                RichText::new(format!("+{queued}"))
                                    .font(ui_bold_font(10.0 * s))
                                    .color(text_col),
                            );
                        }
                    },
                );
                ui.add_space(6.0 * s);
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, row_h),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        ui.set_clip_rect(ui.max_rect());
                        ui.spacing_mut().item_spacing.x = 4.0 * s;
                        if icon_button(
                            ui,
                            IconKind::Settings,
                            Vec2::new(26.0 * s, 23.0 * s),
                            13.0 * s,
                            muted,
                            surface_tint(is_light, 16),
                            CornerRadius::same(10),
                        )
                        .on_hover_text("Open Settings")
                        .clicked()
                        {
                            open_settings_clicked = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Dismiss")
                                        .font(FontId::proportional(11.0 * s))
                                        .color(text_col),
                                )
                                .min_size(Vec2::new(56.0 * s, 23.0 * s))
                                .fill(surface_tint(is_light, 24))
                                .corner_radius(CornerRadius::same(10)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            dismiss_clicked = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("All")
                                        .font(FontId::proportional(10.5 * s))
                                        .color(text_col),
                                )
                                .min_size(Vec2::new(32.0 * s, 23.0 * s))
                                .fill(surface_tint(is_light, 16))
                                .corner_radius(CornerRadius::same(10)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("View all notifications")
                            .clicked()
                        {
                            open_inbox_clicked = true;
                        }
                        if is_update_notif
                            && ui
                                .add_enabled(
                                    !self.update_installing,
                                    egui::Button::new(
                                        RichText::new(if self.update_installing {
                                            "Updating..."
                                        } else {
                                            "Update"
                                        })
                                        .font(ui_bold_font(10.5 * s))
                                        .color(contrast_fg(accent)),
                                    )
                                    .min_size(Vec2::new(56.0 * s, 23.0 * s))
                                    .fill(accent)
                                    .corner_radius(CornerRadius::same(10)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                        {
                            install_update_clicked = true;
                        }
                    },
                );
            });
            ui.add_space(6.0 * s);
            let msg_frame = egui::Frame::new()
                .fill(surface_tint(is_light, 14))
                .corner_radius(CornerRadius::same((11.0 * s).round() as u8))
                .inner_margin(egui::Margin::symmetric(10, 8));
            msg_frame.show(ui, |ui| {
                ui.set_min_width((ui.available_width() - 2.0).max(60.0));
                let avail_w = ui.available_width();
                egui::ScrollArea::vertical()
                    .id_salt("active_notif_body_scroll")
                    .max_height((ui.available_height() - 4.0).max(40.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        // Notifications stay strictly left-aligned regardless of config.text_align.
                        render_aligned_wrapped_text(
                            ui,
                            &item.title,
                            ui_bold_font(13.8 * s),
                            text_col,
                            avail_w,
                            egui::Align::Min,
                        );
                        if !item.body.is_empty() {
                            ui.add_space(4.0 * s);
                            render_aligned_wrapped_text(
                                ui,
                                &item.body,
                                FontId::proportional(12.2 * s),
                                body_col,
                                avail_w,
                                egui::Align::Min,
                            );
                        }
                    });
            });
            if open_settings_clicked {
                self.open_settings(SettingsTab::Features, ctx);
            }
            if install_update_clicked {
                self.trigger_update_install(ctx);
            }
            if open_inbox_clicked {
                self.state.dismiss_active(now);
                if let Some(tx) = &self.channels.daemon_tx {
                    let _ = tx.send(UiToDaemon::DismissNotification);
                }
                self.switch_tab(IslandTab::Notifications, 1.0, ctx);
            } else if dismiss_clicked {
                self.state.dismiss_active(now);
                if let Some(tx) = &self.channels.daemon_tx {
                    let _ = tx.send(UiToDaemon::DismissNotification);
                }
                ctx.request_repaint();
            }
            self.music_scroll_focus_key = None;
            return;
        }

        let is_music_card = self.active_tab == IslandTab::Music && self.media.is_some();
        if !is_music_card {
            self.music_scroll_focus_key = None;
        }
        // Reserve left/right gutters matching side arrows and a bottom dock strip for slider dots.
        let reserve = 26.0 * s;
        let dock_h = 22.0 * s;
        let content_rect = Rect::from_min_max(
            Pos2::new(nav_card.min.x + reserve, nav_card.min.y),
            Pos2::new(
                (nav_card.max.x - reserve).max(nav_card.min.x + reserve),
                (nav_card.max.y - dock_h).max(nav_card.min.y + 40.0 * s),
            ),
        );
        let pending_fade = if self.pending_tab_switch.is_some() {
            0.76
        } else {
            1.0
        };
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(content_rect.translate(Vec2::new(tab_dx, 0.0))),
            |ui| {
                ui.set_clip_rect(content_rect);
                ui.multiply_opacity(tab_opacity * pending_fade);
                let row_h = 24.0 * s;
                let full_w = ui.available_width().max(80.0 * s);
                let (hdr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(full_w, row_h), Sense::hover());
                // True symmetric center aligned with content_rect.center().x and nav_card.center().x.
                ui.painter().text(
                    hdr_rect.center(),
                    Align2::CENTER_CENTER,
                    self.active_tab.label(),
                    ui_bold_font(11.0 * s),
                    text_col,
                );
                let gear_sz = Vec2::new(26.0 * s, 23.0 * s);
                let gear_rect = Rect::from_center_size(
                    Pos2::new(hdr_rect.right() - gear_sz.x * 0.5, hdr_rect.center().y),
                    gear_sz,
                );
                let gear_resp = ui
                    .interact(
                        gear_rect,
                        ui.scope_id().with("hdr_settings_btn"),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Open Settings");
                let gear_bg = if gear_resp.hovered() {
                    surface_tint(is_light, 34)
                } else {
                    surface_tint(is_light, 16)
                };
                ui.painter()
                    .rect_filled(gear_rect, CornerRadius::same(10), gear_bg);
                paint_icon(
                    ui.painter(),
                    Rect::from_center_size(gear_rect.center(), Vec2::splat(13.0 * s)),
                    IconKind::Settings,
                    muted,
                );
                if gear_resp.clicked() {
                    self.open_settings(SettingsTab::Appearance, ctx);
                }
                ui.add_space(if is_music_card { 2.0 * s } else { 4.0 * s });

                match self.active_tab {
                    IslandTab::Overview => self.render_overview_tab(ui, now),
                    IslandTab::Notifications => self.render_notifications_tab(ui, ctx, now),
                    IslandTab::Music => self.render_music_tab(ui, ctx, now),
                    IslandTab::Todo => self.render_todo_tab(ui),
                    IslandTab::Calendar => self.render_calendar_tab(ui),
                    IslandTab::Pomodoro => self.render_pomodoro_tab(ui, now),
                    IslandTab::Controls => self.render_controls_tab(ui),
                    IslandTab::Screenshot => self.render_screenshot_tab(ui),
                    IslandTab::Discord => self.render_discord_tab(ui, ctx),
                    IslandTab::System => self.render_system_tab(ui, ctx),
                    IslandTab::Battery => self.render_battery_tab(ui, ctx),
                }
            },
        );
        self.draw_side_nav(ui, ctx, nav_card);
        self.draw_bottom_slider_dots(ui, ctx, nav_card, dock_h);
    }

    fn draw_bottom_slider_dots(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        card: Rect,
        dock_h: f32,
    ) {
        let s = self.config.scale;
        let tabs = visible_tabs(&self.config);
        if tabs.is_empty() {
            return;
        }
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let display_active = self
            .pending_tab_switch
            .map_or(self.active_tab, |p| p.target);
        let cur_idx = tabs.iter().position(|t| *t == display_active).unwrap_or(0);

        let dock_rect = Rect::from_min_max(
            Pos2::new(card.min.x, (card.max.y - dock_h).max(card.min.y)),
            card.max,
        );
        let dock_hovered = ui.rect_contains_pointer(dock_rect.expand2(Vec2::new(0.0, 4.0 * s)));
        let dt = ui.input(|i| i.unstable_dt).clamp(0.004, 0.05);
        let target_h = if dock_hovered { 1.0 } else { 0.0 };
        let diff = target_h - self.slider_dock_hover;
        if diff.abs() > 0.005 {
            self.slider_dock_hover += diff * (1.0 - (-16.0 * dt).exp());
            if (target_h - self.slider_dock_hover).abs() < 0.005 {
                self.slider_dock_hover = target_h;
            }
            ctx.request_repaint();
        } else {
            self.slider_dock_hover = target_h;
        }
        let h = self.slider_dock_hover;

        let step = (10.5 + 14.5 * h) * s;
        let capsule_w = (tabs.len() as f32) * step + 12.0 * s;
        let capsule_h = (11.0 + 9.0 * h) * s;
        let capsule_rect = Rect::from_center_size(
            Pos2::new(card.center().x, dock_rect.center().y),
            Vec2::new(capsule_w, capsule_h),
        );
        let capsule_r = CornerRadius::same((capsule_h * 0.5).round().clamp(4.0, 14.0) as u8);
        let p = ui.painter();
        p.rect_filled(
            capsule_rect,
            capsule_r,
            surface_tint(is_light, (10.0 + 18.0 * h) as u8),
        );

        let dot_alpha = (1.0 - (h / 0.45)).clamp(0.0, 1.0);
        let icon_alpha = ((h - 0.18) / 0.55).clamp(0.0, 1.0);
        let mut clicked_tab: Option<(IslandTab, f32)> = None;

        for (idx, &tab) in tabs.iter().enumerate() {
            let cx = capsule_rect.left() + 6.0 * s + step * (idx as f32 + 0.5);
            let slot_rect = Rect::from_center_size(
                Pos2::new(cx, capsule_rect.center().y),
                Vec2::new(step, capsule_h),
            );
            let resp = ui
                .interact(
                    slot_rect,
                    ui.scope_id().with(("slider_dot", idx)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tab.label());
            let is_active = tab == display_active;
            let p = ui.painter();

            if dot_alpha > 0.02 {
                let dot_r = ((capsule_h - 4.0 * s) * 0.5).clamp(2.5 * s, 7.0 * s);
                let col = if is_active {
                    scale_color_alpha(accent, dot_alpha)
                } else {
                    let alpha = if resp.hovered() { 190.0 } else { 92.0 };
                    scale_color_alpha(text_col, (alpha / 255.0) * dot_alpha)
                };
                p.circle_filled(slot_rect.center(), dot_r, col);
            }

            if icon_alpha > 0.02 {
                let chip_rect = Rect::from_center_size(
                    slot_rect.center(),
                    Vec2::new((step - 3.0 * s).max(14.0 * s), capsule_h - 3.0 * s),
                );
                let chip_r = CornerRadius::same((chip_rect.height() * 0.45).round() as u8);
                if is_active {
                    p.rect_filled(
                        chip_rect,
                        chip_r,
                        Color32::from_rgba_unmultiplied(
                            accent.r(),
                            accent.g(),
                            accent.b(),
                            (64.0 * icon_alpha) as u8,
                        ),
                    );
                } else if resp.hovered() {
                    p.rect_filled(
                        chip_rect,
                        chip_r,
                        surface_tint(is_light, (28.0 * icon_alpha) as u8),
                    );
                }
                let icon_col = if is_active {
                    scale_color_alpha(accent, icon_alpha)
                } else if resp.hovered() {
                    scale_color_alpha(text_col, (240.0 / 255.0) * icon_alpha)
                } else {
                    scale_color_alpha(muted, icon_alpha)
                };
                paint_icon(
                    p,
                    Rect::from_center_size(slot_rect.center(), Vec2::splat(11.2 * s)),
                    tab.icon(),
                    icon_col,
                );
            }

            if resp.clicked() && tab != display_active {
                let dir = if idx < cur_idx { -1.0 } else { 1.0 };
                clicked_tab = Some((tab, dir));
            }
        }

        if let Some((tab, dir)) = clicked_tab {
            self.switch_tab(tab, dir, ctx);
        }
    }

    /// Left/Right tab controls sit at the vertical middle of the expanded card edges,
    /// replacing the old top tab strip and header chevrons.
    fn draw_side_nav(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, card: Rect) {
        let s = self.config.scale;
        let is_light = self.is_light_surface();
        let text_col = self.text_color32();
        let btn = Vec2::new(20.0 * s, 32.0 * s);
        let y = card.center().y - btn.y * 0.5;
        let col = Color32::from_rgba_unmultiplied(text_col.r(), text_col.g(), text_col.b(), 155);
        for (kind, dir, x) in [
            (IconKind::ChevronLeft, -1, card.min.x + 2.0 * s),
            (IconKind::ChevronRight, 1, card.max.x - btn.x - 2.0 * s),
        ] {
            let rect = Rect::from_min_size(Pos2::new(x, y), btn);
            let resp = ui.interact(
                rect,
                ui.scope_id().with(format!("side_nav_{dir}")),
                Sense::click(),
            );
            let bg = if resp.hovered() {
                surface_tint(is_light, 42)
            } else {
                surface_tint(is_light, 16)
            };
            ui.painter()
                .rect_filled(rect, CornerRadius::same((8.0 * s).round() as u8), bg);
            paint_icon(ui.painter(), rect, kind, col);
            if resp.clicked() {
                let next = navigate_tab(self.active_tab, dir, &self.config);
                self.switch_tab(next, dir as f32, ctx);
            }
        }
    }

    fn render_notifications_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let body_col = notif_body_color32(text_col);
        let is_light = self.is_light_surface();
        let s = self.config.scale;

        let prev_lyric_opts = (
            self.config.romaji_lyrics,
            self.config.karaoke_lyric_mode,
            self.config.translate_lyrics,
            self.config.lyric_translate_lang.clone(),
        );
        let total = self.notification_history.len();

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0 * s;
            ui.label(
                RichText::new(format!("{total} recent"))
                    .font(ui_bold_font(10.5 * s))
                    .color(text_col),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0 * s;
                if total > 0
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new("Clear")
                                    .font(FontId::proportional(9.5 * s))
                                    .color(text_col),
                            )
                            .fill(surface_tint(is_light, 16))
                            .corner_radius(CornerRadius::same(8)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                {
                    self.notification_history.clear();
                    self.notif_icon_cache.clear();
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Test")
                                .font(FontId::proportional(9.5 * s))
                                .color(text_col),
                        )
                        .fill(surface_tint(is_light, 22))
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.push_test_notification(now);
                }
                let paused = self.state.paused;
                let dnd_fill = if paused {
                    Color32::from_rgba_unmultiplied(230, 148, 96, 54)
                } else {
                    surface_tint(is_light, 16)
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if paused { "DND: On" } else { "DND: Off" })
                                .font(FontId::proportional(9.5 * s))
                                .color(if paused {
                                    if is_light {
                                        Color32::from_rgb(168, 78, 18)
                                    } else {
                                        Color32::from_rgb(255, 200, 145)
                                    }
                                } else {
                                    text_col
                                }),
                        )
                        .fill(dnd_fill)
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.state.set_paused(!paused);
                    if let Some(tx) = &self.channels.daemon_tx {
                        let _ = tx.send(UiToDaemon::TogglePause);
                    }
                    self.sync_tray();
                }
                let popups_on = self.config.show_notifications;
                let pop_fill = if popups_on {
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 52)
                } else {
                    surface_tint(is_light, 16)
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if popups_on {
                                "Popups: On"
                            } else {
                                "Popups: Off"
                            })
                            .font(FontId::proportional(9.5 * s))
                            .color(if popups_on {
                                text_col
                            } else {
                                muted
                            }),
                        )
                        .fill(pop_fill)
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.config.show_notifications = !self.config.show_notifications;
                    self.sync_runtime_config(ctx, prev_lyric_opts, now);
                    let _ = self.config.save();
                    self.sync_tray();
                }
            });
        });

        ui.add_space(4.0 * s);

        if self.notification_history.is_empty() {
            let empty_h = ui.available_height().max(72.0 * s);
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width().max(120.0), empty_h),
                Sense::hover(),
            );
            ui.painter().rect_filled(
                rect,
                CornerRadius::same((11.0 * s).round() as u8),
                surface_tint(is_light, 12),
            );
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.center().y - 12.0 * s),
                    Vec2::splat(18.0 * s),
                ),
                IconKind::Bell,
                muted,
            );
            ui.painter().text(
                Pos2::new(rect.center().x, rect.center().y + 10.0 * s),
                Align2::CENTER_CENTER,
                "No notifications captured yet",
                FontId::proportional(10.8 * s),
                body_col,
            );
            return;
        }

        let now_unix = chrono::Utc::now().timestamp().max(0) as u64;
        let card_bg = surface_tint(is_light, 18);
        let card_rad = CornerRadius::same((10.0 * s).round() as u8);
        let row_w = ui.available_width().max(120.0);

        let mut remove_id: Option<String> = None;
        let pointer_down = ctx.input(|i| i.pointer.primary_down());
        let pointer_delta = ctx.input(|i| i.pointer.delta());
        if !pointer_down && self.notif_swipe.is_some() {
            if let Some((ref id, dx)) = self.notif_swipe
                && dx.abs() >= (row_w * 0.28).clamp(48.0, 108.0)
            {
                remove_id = Some(id.clone());
            }
            self.notif_swipe = None;
        }

        // Notification list is strictly left-aligned regardless of config.text_align.
        egui::ScrollArea::vertical()
            .id_salt("notif_history_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0 * s;
                    for item in &self.notification_history {
                        let brand = app_brand_color(&item.app_name, accent);
                        let readable_brand = readable_brand_color_for_bg(brand, is_light);
                        let icon_tex = self.lookup_notif_icon(item);
                        let age_lbl = format_notif_age(now_unix, item.timestamp);
                        let has_body = !item.body.is_empty();
                        let card_h = if has_body { 62.0 * s } else { 42.0 * s };
                        let (slot_rect, resp) = ui
                            .allocate_exact_size(Vec2::new(row_w, card_h), Sense::click_and_drag());

                        let active_swipe = self
                            .notif_swipe
                            .as_ref()
                            .is_some_and(|(id, _)| id == &item.id);
                        if resp.dragged() {
                            if active_swipe
                                || (pointer_delta.x.abs() > pointer_delta.y.abs() * 1.15
                                    && pointer_delta.x.abs() > 1.2)
                            {
                                let prev_dx = self
                                    .notif_swipe
                                    .as_ref()
                                    .filter(|(id, _)| id == &item.id)
                                    .map_or(0.0, |(_, dx)| *dx);
                                let next_dx = (prev_dx + resp.drag_delta().x).clamp(-row_w, row_w);
                                self.notif_swipe = Some((item.id.clone(), next_dx));
                                ctx.request_repaint();
                            }
                        } else if resp.drag_stopped() && active_swipe {
                            let dx = self.notif_swipe.as_ref().map_or(0.0, |(_, d)| *d);
                            if dx.abs() >= (row_w * 0.28).clamp(48.0, 108.0) {
                                remove_id = Some(item.id.clone());
                            }
                            self.notif_swipe = None;
                            ctx.request_repaint();
                        }

                        let dx = self
                            .notif_swipe
                            .as_ref()
                            .filter(|(id, _)| id == &item.id)
                            .map_or(0.0, |(_, d)| *d);
                        let fade = (1.0 - (dx.abs() / (row_w * 0.58)).clamp(0.0, 0.78)).max(0.22);
                        let card_rect = slot_rect.translate(Vec2::new(dx, 0.0));

                        let p = ui.painter();
                        if dx.abs() > 4.0 {
                            let reveal_alpha = ((dx.abs() / (row_w * 0.28)).min(1.0) * 140.0) as u8;
                            p.rect_filled(
                                slot_rect,
                                card_rad,
                                Color32::from_rgba_unmultiplied(210, 64, 72, reveal_alpha),
                            );
                            let icon_x = if dx > 0.0 {
                                slot_rect.left() + 14.0 * s
                            } else {
                                slot_rect.right() - 14.0 * s
                            };
                            paint_icon(
                                p,
                                Rect::from_center_size(
                                    Pos2::new(icon_x, slot_rect.center().y),
                                    Vec2::splat(12.0 * s),
                                ),
                                IconKind::Close,
                                Color32::from_rgba_unmultiplied(
                                    255,
                                    255,
                                    255,
                                    reveal_alpha.saturating_add(70),
                                ),
                            );
                        }

                        let cp = p.with_clip_rect(slot_rect);
                        cp.rect_filled(card_rect, card_rad, scale_color_alpha(card_bg, fade));
                        let stripe_rect = Rect::from_min_size(
                            Pos2::new(card_rect.left() + 4.0 * s, card_rect.top() + 7.0 * s),
                            Vec2::new(2.8 * s, card_rect.height() - 14.0 * s),
                        );
                        cp.rect_filled(
                            stripe_rect,
                            CornerRadius::same(2),
                            scale_color_alpha(readable_brand, fade * 0.9),
                        );
                        let inner = card_rect.shrink2(Vec2::new(10.0 * s, 6.0 * s));
                        let inner = Rect::from_min_max(
                            Pos2::new(inner.left() + 3.0 * s, inner.top()),
                            inner.max,
                        );
                        let icon_sz = 26.0 * s;
                        let icon_rect = Rect::from_min_size(
                            Pos2::new(inner.left(), inner.center().y - icon_sz * 0.5),
                            Vec2::splat(icon_sz),
                        );
                        paint_notif_avatar_in_rect(
                            &cp,
                            icon_rect,
                            &item.app_name,
                            icon_tex,
                            scale_color_alpha(brand, fade),
                            s,
                        );
                        let text_left = icon_rect.right() + 9.0 * s;
                        let text_w = (inner.right() - text_left).max(40.0);

                        let age_galley = cp.layout_no_wrap(
                            age_lbl,
                            FontId::proportional(9.0 * s),
                            scale_color_alpha(body_col, fade * 0.85),
                        );
                        let app_budget = (text_w - age_galley.size().x - 16.0 * s).max(30.0);
                        let app_font = ui_bold_font(9.4 * s);
                        let brand_faded = scale_color_alpha(readable_brand, fade);
                        let shown_app = truncate_with_ellipsis(&item.app_name, |t| {
                            cp.layout_no_wrap(t.to_owned(), app_font.clone(), brand_faded)
                                .size()
                                .x
                                <= app_budget
                        });
                        let app_galley = cp.layout_no_wrap(shown_app, app_font, brand_faded);
                        let row1_y = inner.top();
                        let pill_rect = Rect::from_min_size(
                            Pos2::new(text_left, row1_y),
                            Vec2::new(app_galley.size().x + 8.0 * s, app_galley.size().y + 2.0 * s),
                        );
                        cp.rect_filled(
                            pill_rect,
                            CornerRadius::same(5),
                            Color32::from_rgba_unmultiplied(
                                brand.r(),
                                brand.g(),
                                brand.b(),
                                (48.0 * fade) as u8,
                            ),
                        );
                        cp.galley(
                            Pos2::new(pill_rect.left() + 4.0 * s, pill_rect.top() + 1.0 * s),
                            app_galley,
                            Color32::TRANSPARENT,
                        );
                        cp.galley(
                            Pos2::new(inner.right() - age_galley.size().x, row1_y + 1.0 * s),
                            age_galley,
                            Color32::TRANSPARENT,
                        );

                        let title_font = ui_bold_font(11.6 * s);
                        let title_faded = scale_color_alpha(text_col, fade);
                        let shown_title = truncate_with_ellipsis(&item.title, |t| {
                            cp.layout_no_wrap(t.to_owned(), title_font.clone(), title_faded)
                                .size()
                                .x
                                <= text_w
                        });
                        let title_galley = cp.layout_no_wrap(shown_title, title_font, title_faded);
                        let row2_y = pill_rect.bottom() + 2.5 * s;
                        cp.with_clip_rect(inner).galley(
                            Pos2::new(text_left, row2_y),
                            title_galley,
                            Color32::TRANSPARENT,
                        );

                        if has_body {
                            let body_font = FontId::proportional(10.4 * s);
                            let body_faded = scale_color_alpha(body_col, fade);
                            let mut body_job = make_aligned_job(
                                &item.body,
                                body_font,
                                body_faded,
                                text_w,
                                egui::Align::Min,
                            );
                            body_job.wrap.max_rows = 2;
                            body_job.wrap.break_anywhere = false;
                            let body_galley = cp.layout_job(body_job);
                            let row3_y = row2_y + 14.5 * s;
                            let body_clip = Rect::from_min_max(
                                Pos2::new(text_left, row3_y),
                                Pos2::new(inner.right(), inner.bottom()),
                            );
                            cp.with_clip_rect(body_clip).galley(
                                Pos2::new(text_left, row3_y),
                                body_galley,
                                Color32::TRANSPARENT,
                            );
                        }
                    }
                });
            });

        if let Some(id) = remove_id {
            self.notification_history.retain(|n| n.id != id);
            self.state.remove_by_id(&id, now);
            if let Some(tx) = &self.channels.daemon_tx {
                let _ = tx.send(UiToDaemon::DismissNotification);
            }
            ctx.request_repaint();
        }
    }

    fn render_overview_tab(&mut self, ui: &mut egui::Ui, now: Instant) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let s = self.config.scale;
        let ctx = ui.ctx().clone();

        let avail_w = ui.available_width().max(200.0 * s);
        let avail_h = ui.available_height().max(132.0 * s);
        let gap = 6.5 * s;

        let card_bg = surface_tint(is_light, 11);
        let card_hover = surface_tint(is_light, 22);
        let hero_well = surface_tint(is_light, 15);
        let track_col = surface_tint(is_light, 24);
        let radius = CornerRadius::same((12.0 * s).round() as u8);

        #[derive(Clone, Copy)]
        enum GalleryTile {
            Clock,
            Notifications,
            Music,
            System,
            Todo,
            Pomodoro,
            Calendar,
            Battery,
        }

        let mut tiles = vec![GalleryTile::Clock, GalleryTile::Notifications];
        if self.config.show_lyrics {
            tiles.push(GalleryTile::Music);
        }
        tiles.push(GalleryTile::System);
        if self.config.show_todo {
            tiles.push(GalleryTile::Todo);
        }
        if self.config.show_pomodoro {
            tiles.push(GalleryTile::Pomodoro);
        }
        if self.config.show_calendar {
            tiles.push(GalleryTile::Calendar);
        }
        if self.config.show_battery {
            tiles.push(GalleryTile::Battery);
        }

        let placements = gallery_grid_layout(tiles.len(), avail_w, avail_h, gap, s);
        let max_right = placements
            .iter()
            .map(|(_, r)| r.right())
            .fold(0.0_f32, f32::max);
        let grid_x_offset = ((avail_w - max_right) * 0.5).max(0.0);
        let (grid_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, avail_h), Sense::hover());

        let mut switch_target: Option<IslandTab> = None;
        self.sync_album_art_texture(&ctx);

        let (time_str, tz_opt) = clock_display_parts(&self.config);
        let now_utc = chrono::Utc::now().timestamp();
        let next_event = upcoming_events(&self.calendar_events, now_utc, 1);

        for (idx, rel_rect) in placements {
            let tile = tiles[idx];
            let rect = rel_rect.translate(grid_rect.min.to_vec2() + Vec2::new(grid_x_offset, 0.0));
            let target_tab = match tile {
                GalleryTile::Clock => None,
                GalleryTile::Notifications => Some(IslandTab::Notifications),
                GalleryTile::Music => Some(IslandTab::Music),
                GalleryTile::System => Some(IslandTab::System),
                GalleryTile::Todo => Some(IslandTab::Todo),
                GalleryTile::Pomodoro => Some(IslandTab::Pomodoro),
                GalleryTile::Calendar => Some(IslandTab::Calendar),
                GalleryTile::Battery => Some(IslandTab::Battery),
            };
            let sense = if target_tab.is_some() {
                Sense::click()
            } else {
                Sense::hover()
            };
            let resp = ui.interact(rect, ui.scope_id().with(("home_tile", idx)), sense);
            let hovered = target_tab.is_some() && resp.hovered();
            if target_tab.is_some() {
                let _ = resp.clone().on_hover_cursor(CursorIcon::PointingHand);
            }
            let bg = if hovered { card_hover } else { card_bg };

            let p = ui.painter();
            p.rect_filled(rect, radius, bg);

            let inner = rect.shrink2(Vec2::new(8.0 * s, 6.0 * s));
            if inner.width() < 24.0 || inner.height() < 24.0 {
                continue;
            }
            let clip = p.with_clip_rect(inner);

            // Uniform tile header strip
            let (hdr_icon, hdr_label, hdr_badge): (IconKind, &str, Option<(String, Color32)>) =
                match tile {
                    GalleryTile::Clock => (
                        IconKind::Timer,
                        "CLOCK",
                        Some((tz_opt.clone().unwrap_or_else(|| "Local".to_owned()), accent)),
                    ),
                    GalleryTile::Notifications => (
                        IconKind::Bell,
                        "ALERTS",
                        Some((
                            self.notification_history.len().to_string(),
                            if self.notification_history.is_empty() {
                                muted
                            } else {
                                accent
                            },
                        )),
                    ),
                    GalleryTile::Music => (
                        IconKind::MusicNote,
                        "MUSIC",
                        self.media.as_ref().map(|t| {
                            if t.is_playing {
                                ("LIVE".to_owned(), Color32::from_rgb(96, 186, 150))
                            } else {
                                ("PAUSE".to_owned(), Color32::from_gray(150))
                            }
                        }),
                    ),
                    GalleryTile::System => (
                        IconKind::Cpu,
                        "SYSTEM",
                        Some((format!("{:.0}%", self.system_metrics.cpu_pct), accent)),
                    ),
                    GalleryTile::Todo => {
                        let total = self.todos.items.len();
                        let done = total.saturating_sub(self.todos.pending_count());
                        (
                            IconKind::TodoCheck,
                            "TASKS",
                            Some((format!("{done}/{total}"), accent)),
                        )
                    }
                    GalleryTile::Pomodoro => {
                        let phase_col = match self.pomodoro.phase {
                            PomodoroPhase::Focus => accent,
                            PomodoroPhase::ShortBreak => Color32::from_rgb(96, 186, 150),
                            PomodoroPhase::LongBreak => Color32::from_rgb(136, 158, 214),
                        };
                        (
                            IconKind::Timer,
                            "FOCUS",
                            Some((
                                if self.pomodoro.running { "RUN" } else { "WAIT" }.to_owned(),
                                phase_col,
                            )),
                        )
                    }
                    GalleryTile::Calendar => (
                        IconKind::Calendar,
                        "EVENTS",
                        next_event.first().map(|ev| {
                            (format_countdown(ev.start_utc, ev.end_utc, now_utc), accent)
                        }),
                    ),
                    GalleryTile::Battery => (
                        IconKind::Dot,
                        "POWER",
                        self.system_metrics.battery.map(|b| {
                            (b.status.label().to_owned(), Color32::from_rgb(96, 186, 150))
                        }),
                    ),
                };

            let hdr_h = 13.0 * s;
            let hdr_rect =
                Rect::from_min_max(inner.min, Pos2::new(inner.max.x, inner.min.y + hdr_h));
            paint_gallery_header_in_rect(
                &clip,
                hdr_rect,
                hdr_icon,
                hdr_label,
                hdr_badge.as_ref().map(|(t, c)| (t.as_str(), *c)),
                accent,
                muted,
                s,
            );

            let has_bar = matches!(
                tile,
                GalleryTile::Music
                    | GalleryTile::Todo
                    | GalleryTile::Pomodoro
                    | GalleryTile::Battery
            );
            let bar_h = 4.0 * s;
            let body_bottom = if has_bar {
                (inner.bottom() - bar_h - 3.0 * s).max(hdr_rect.bottom() + 4.0 * s)
            } else {
                inner.bottom()
            };
            let body_rect = Rect::from_min_max(
                Pos2::new(inner.left(), hdr_rect.bottom() + 3.0 * s),
                Pos2::new(inner.right(), body_bottom),
            );
            let bar_rect = has_bar.then(|| {
                Rect::from_min_max(
                    Pos2::new(inner.left(), inner.bottom() - bar_h),
                    Pos2::new(inner.right(), inner.bottom()),
                )
            });

            match tile {
                GalleryTile::Clock => {
                    let well_sz = body_rect.height().min(28.0 * s).max(16.0 * s);
                    let w_rect = Rect::from_min_size(
                        Pos2::new(body_rect.left(), body_rect.center().y - well_sz * 0.5),
                        Vec2::splat(well_sz),
                    );
                    clip.rect_filled(
                        w_rect,
                        CornerRadius::same((8.0 * s).round() as u8),
                        hero_well,
                    );
                    if self.config.show_idle_mascot {
                        let glow =
                            (!self.state.paused).then(|| mascot_glow_color(accent, text_col));
                        let col = if self.state.paused { muted } else { text_col };
                        if !self.state.paused && self.media.as_ref().is_some_and(|m| m.is_playing) {
                            let secs = self.play_elapsed_secs(now);
                            paint_mascot_music(
                                &clip,
                                w_rect.shrink(3.5 * s),
                                self.mascot_eye_offset,
                                self.mascot_eye_open,
                                glow,
                                col,
                                mascot_music_motion(secs),
                            );
                        } else {
                            paint_mascot_fx(
                                &clip,
                                w_rect.shrink(3.5 * s),
                                self.mascot_eye_offset,
                                self.mascot_eye_open,
                                glow,
                                col,
                            );
                        }
                    } else {
                        paint_icon(
                            &clip,
                            Rect::from_center_size(w_rect.center(), Vec2::splat(well_sz * 0.5)),
                            IconKind::Timer,
                            accent,
                        );
                    }
                    let tx_x = w_rect.right() + 7.0 * s;
                    let tx_w = (body_rect.right() - tx_x).max(20.0);
                    let time_font = ui_bold_font((14.5 * s).min(tx_w * 0.28).max(10.0 * s));
                    let shown_time = truncate_with_ellipsis(&time_str, |t| {
                        clip.layout_no_wrap(t.to_owned(), time_font.clone(), text_col)
                            .size()
                            .x
                            <= tx_w
                    });
                    let t_galley = clip.layout_no_wrap(shown_time, time_font, text_col);
                    let sub_txt = if self.config.notch_dock_mode {
                        "Top Notch"
                    } else {
                        "Floating Pill"
                    };
                    let s_galley = clip.layout_no_wrap(
                        sub_txt.to_owned(),
                        FontId::proportional(8.3 * s),
                        muted,
                    );
                    let stack_h = t_galley.size().y + 1.0 * s + s_galley.size().y;
                    let top_y = (body_rect.center().y - stack_h * 0.5).max(body_rect.top());
                    clip.galley(Pos2::new(tx_x, top_y), t_galley, Color32::TRANSPARENT);
                    clip.galley(
                        Pos2::new(tx_x, top_y + stack_h - s_galley.size().y),
                        s_galley,
                        Color32::TRANSPARENT,
                    );
                }
                GalleryTile::Notifications => {
                    if let Some(latest) = self.notification_history.front() {
                        let brand = app_brand_color(&latest.app_name, accent);
                        let icon_sz = body_rect.height().min(22.0 * s).max(14.0 * s);
                        let i_rect = Rect::from_min_size(
                            Pos2::new(body_rect.left(), body_rect.center().y - icon_sz * 0.5),
                            Vec2::splat(icon_sz),
                        );
                        paint_notif_avatar_in_rect(
                            &clip,
                            i_rect,
                            &latest.app_name,
                            self.lookup_notif_icon(latest),
                            brand,
                            s,
                        );
                        let tx_x = i_rect.right() + 6.0 * s;
                        let tx_w = (body_rect.right() - tx_x).max(20.0);
                        let ttl_font = ui_bold_font(9.6 * s);
                        let shown_ttl = truncate_with_ellipsis(&latest.title, |t| {
                            clip.layout_no_wrap(t.to_owned(), ttl_font.clone(), text_col)
                                .size()
                                .x
                                <= tx_w
                        });
                        let ttl_gal = clip.layout_no_wrap(shown_ttl, ttl_font, text_col);
                        let sub_src = if latest.body.is_empty() {
                            &latest.app_name
                        } else {
                            &latest.body
                        };
                        let sub_font = FontId::proportional(8.4 * s);
                        let shown_sub = truncate_with_ellipsis(sub_src, |t| {
                            clip.layout_no_wrap(t.to_owned(), sub_font.clone(), muted)
                                .size()
                                .x
                                <= tx_w
                        });
                        let sub_gal = clip.layout_no_wrap(shown_sub, sub_font, muted);
                        let stack_h = ttl_gal.size().y + 1.5 * s + sub_gal.size().y;
                        let top_y = (body_rect.center().y - stack_h * 0.5).max(body_rect.top());
                        let ttl_h = ttl_gal.size().y;
                        clip.galley(Pos2::new(tx_x, top_y), ttl_gal, Color32::TRANSPARENT);
                        clip.galley(
                            Pos2::new(tx_x, top_y + ttl_h + 1.5 * s),
                            sub_gal,
                            Color32::TRANSPARENT,
                        );
                    } else {
                        let g = clip.layout_no_wrap(
                            "No recent alerts".to_owned(),
                            FontId::proportional(9.5 * s),
                            muted,
                        );
                        clip.galley(
                            Pos2::new(body_rect.left(), body_rect.center().y - g.size().y * 0.5),
                            g,
                            Color32::TRANSPARENT,
                        );
                    }
                }
                GalleryTile::Music => {
                    let art_sz = body_rect.height().min(24.0 * s).max(16.0 * s);
                    let a_rect = Rect::from_min_size(
                        Pos2::new(body_rect.left(), body_rect.center().y - art_sz * 0.5),
                        Vec2::splat(art_sz),
                    );
                    let a_rad = CornerRadius::same((6.0 * s).round() as u8);
                    let (headline, subline, frac) = if let Some(track) = &self.media {
                        if let Some(tex) = &self.album_art_tex {
                            clip.add(
                                RectShape::filled(a_rect, a_rad, Color32::WHITE).with_texture(
                                    tex.id(),
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                ),
                            );
                        } else {
                            clip.rect_filled(a_rect, a_rad, hero_well);
                            paint_icon(
                                &clip,
                                Rect::from_center_size(a_rect.center(), Vec2::splat(art_sz * 0.5)),
                                IconKind::MusicNote,
                                accent,
                            );
                        }
                        let pos_ms = self.current_playback_ms(now);
                        let frac = if track.duration_ms > 0 {
                            pos_ms as f32 / track.duration_ms as f32
                        } else {
                            0.0
                        };
                        let sub = if track.artist.is_empty() {
                            track.title.clone()
                        } else {
                            track.artist.clone()
                        };
                        (track.title.clone(), sub, frac)
                    } else {
                        clip.rect_filled(a_rect, a_rad, hero_well);
                        paint_icon(
                            &clip,
                            Rect::from_center_size(a_rect.center(), Vec2::splat(art_sz * 0.5)),
                            IconKind::MusicNote,
                            muted,
                        );
                        ("No media".to_owned(), "Idle".to_owned(), 0.0)
                    };
                    let tx_x = a_rect.right() + 6.0 * s;
                    let tx_w = (body_rect.right() - tx_x).max(20.0);
                    let h_font = ui_bold_font(9.5 * s);
                    let s_font = FontId::proportional(8.3 * s);
                    let h_gal = clip.layout_no_wrap(
                        truncate_with_ellipsis(&headline, |t| {
                            clip.layout_no_wrap(t.to_owned(), h_font.clone(), text_col)
                                .size()
                                .x
                                <= tx_w
                        }),
                        h_font,
                        text_col,
                    );
                    let s_gal = clip.layout_no_wrap(
                        truncate_with_ellipsis(&subline, |t| {
                            clip.layout_no_wrap(t.to_owned(), s_font.clone(), muted)
                                .size()
                                .x
                                <= tx_w
                        }),
                        s_font,
                        muted,
                    );
                    let stack_h = h_gal.size().y + 1.5 * s + s_gal.size().y;
                    let top_y = (body_rect.center().y - stack_h * 0.5).max(body_rect.top());
                    clip.galley(Pos2::new(tx_x, top_y), h_gal, Color32::TRANSPARENT);
                    clip.galley(
                        Pos2::new(tx_x, top_y + stack_h - s_gal.size().y),
                        s_gal,
                        Color32::TRANSPARENT,
                    );
                    if let Some(br) = bar_rect {
                        paint_pill_bar(&clip, br, frac, track_col, accent);
                    }
                }
                GalleryTile::System => {
                    let m = &self.system_metrics;
                    let dsk = m.disk_used_pct.or(m.disk_activity_pct).unwrap_or(0.0);
                    let cpu_val = if let Some(t) = m.cpu_temp_c {
                        format!("{:.0}% {t:.0}°", m.cpu_pct)
                    } else {
                        format!("{:.0}%", m.cpu_pct)
                    };
                    let (gpu_frac, gpu_val) = match (m.gpu_pct, m.gpu_temp_c) {
                        (Some(g), Some(t)) => (g / 100.0, format!("{g:.0}% {t:.0}°")),
                        (Some(g), None) => (g / 100.0, format!("{g:.0}%")),
                        (None, Some(t)) => (0.0, format!("{t:.0}°C")),
                        (None, None) => (0.0, "N/A".to_owned()),
                    };
                    let rows = [
                        ("CPU", m.cpu_pct / 100.0, accent, cpu_val),
                        ("GPU", gpu_frac, Color32::from_rgb(168, 138, 224), gpu_val),
                        (
                            "RAM",
                            m.ram_pct / 100.0,
                            Color32::from_rgb(126, 190, 160),
                            format!("{:.0}%", m.ram_pct),
                        ),
                        (
                            "DSK",
                            dsk / 100.0,
                            Color32::from_rgb(214, 168, 126),
                            format!("{dsk:.0}%"),
                        ),
                    ];
                    let slot_h = body_rect.height() / 4.0;
                    let lbl_w = 22.0 * s;
                    let val_w = 42.0 * s;
                    for (r_i, (lbl, frac, col, val_txt)) in rows.into_iter().enumerate() {
                        let cy = body_rect.top() + slot_h * (r_i as f32 + 0.5);
                        clip.text(
                            Pos2::new(body_rect.left(), cy),
                            Align2::LEFT_CENTER,
                            lbl,
                            FontId::proportional(7.6 * s),
                            muted,
                        );
                        clip.text(
                            Pos2::new(body_rect.right(), cy),
                            Align2::RIGHT_CENTER,
                            val_txt,
                            FontId::monospace(7.4 * s),
                            text_col,
                        );
                        let b_left = body_rect.left() + lbl_w;
                        let b_right = (body_rect.right() - val_w).max(b_left + 10.0);
                        paint_pill_bar(
                            &clip,
                            Rect::from_min_max(
                                Pos2::new(b_left, cy - 1.7 * s),
                                Pos2::new(b_right, cy + 1.7 * s),
                            ),
                            frac,
                            track_col,
                            col,
                        );
                    }
                }
                GalleryTile::Todo => {
                    let total = self.todos.items.len();
                    let pending = self.todos.pending_count();
                    let done = total.saturating_sub(pending);
                    let frac = if total > 0 {
                        done as f32 / total as f32
                    } else {
                        0.0
                    };
                    let next_task = self
                        .todos
                        .items
                        .iter()
                        .find(|t| !t.done)
                        .map(|t| t.text.as_str())
                        .unwrap_or(if total == 0 {
                            "No tasks yet"
                        } else {
                            "All tasks done"
                        });
                    let main_txt = if pending == 0 && total > 0 {
                        "Clear"
                    } else {
                        next_task
                    };
                    let t_font = ui_bold_font(9.6 * s);
                    let s_font = FontId::proportional(8.4 * s);
                    let t_gal = clip.layout_no_wrap(
                        truncate_with_ellipsis(main_txt, |t| {
                            clip.layout_no_wrap(t.to_owned(), t_font.clone(), text_col)
                                .size()
                                .x
                                <= body_rect.width()
                        }),
                        t_font,
                        if pending > 0 { text_col } else { muted },
                    );
                    let s_gal = clip.layout_no_wrap(format!("{pending} pending"), s_font, muted);
                    let stack_h = t_gal.size().y + 1.5 * s + s_gal.size().y;
                    let top_y = (body_rect.center().y - stack_h * 0.5).max(body_rect.top());
                    clip.galley(
                        Pos2::new(body_rect.left(), top_y),
                        t_gal,
                        Color32::TRANSPARENT,
                    );
                    clip.galley(
                        Pos2::new(body_rect.left(), top_y + stack_h - s_gal.size().y),
                        s_gal,
                        Color32::TRANSPARENT,
                    );
                    if let Some(br) = bar_rect {
                        paint_pill_bar(&clip, br, frac, track_col, accent);
                    }
                }
                GalleryTile::Pomodoro => {
                    let phase_col = match self.pomodoro.phase {
                        PomodoroPhase::Focus => accent,
                        PomodoroPhase::ShortBreak => Color32::from_rgb(96, 186, 150),
                        PomodoroPhase::LongBreak => Color32::from_rgb(136, 158, 214),
                    };
                    let t_gal = clip.layout_no_wrap(
                        self.pomodoro.format_mm_ss(),
                        ui_bold_font(13.5 * s),
                        text_col,
                    );
                    let s_gal = clip.layout_no_wrap(
                        self.pomodoro.phase.short_label().to_owned(),
                        FontId::proportional(8.4 * s),
                        muted,
                    );
                    let stack_h = t_gal.size().y + 1.0 * s + s_gal.size().y;
                    let top_y = (body_rect.center().y - stack_h * 0.5).max(body_rect.top());
                    clip.galley(
                        Pos2::new(body_rect.left(), top_y),
                        t_gal,
                        Color32::TRANSPARENT,
                    );
                    clip.galley(
                        Pos2::new(body_rect.left(), top_y + stack_h - s_gal.size().y),
                        s_gal,
                        Color32::TRANSPARENT,
                    );
                    if let Some(br) = bar_rect {
                        paint_pill_bar(&clip, br, self.pomodoro.progress(), track_col, phase_col);
                    }
                }
                GalleryTile::Calendar => {
                    if let Some(ev) = next_event.first() {
                        let e_font = ui_bold_font(9.6 * s);
                        let shown = truncate_with_ellipsis(&ev.summary, |t| {
                            clip.layout_no_wrap(t.to_owned(), e_font.clone(), text_col)
                                .size()
                                .x
                                <= body_rect.width()
                        });
                        let e_gal = clip.layout_no_wrap(shown, e_font, text_col);
                        let t_gal = clip.layout_no_wrap(
                            format_local_time(ev.start_utc),
                            FontId::proportional(8.4 * s),
                            accent,
                        );
                        let stack_h = e_gal.size().y + 1.5 * s + t_gal.size().y;
                        let top_y = (body_rect.center().y - stack_h * 0.5).max(body_rect.top());
                        clip.galley(
                            Pos2::new(body_rect.left(), top_y),
                            e_gal,
                            Color32::TRANSPARENT,
                        );
                        clip.galley(
                            Pos2::new(body_rect.left(), top_y + stack_h - t_gal.size().y),
                            t_gal,
                            Color32::TRANSPARENT,
                        );
                    } else {
                        let msg = if self.config.google_calendar_ics_url.is_empty() {
                            "Connect .ics"
                        } else {
                            "No events"
                        };
                        let g = clip.layout_no_wrap(
                            msg.to_owned(),
                            FontId::proportional(9.5 * s),
                            muted,
                        );
                        clip.galley(
                            Pos2::new(body_rect.left(), body_rect.center().y - g.size().y * 0.5),
                            g,
                            Color32::TRANSPARENT,
                        );
                    }
                }
                GalleryTile::Battery => {
                    if let Some(b) = self.system_metrics.battery {
                        let bat_col = Color32::from_rgb(96, 186, 150);
                        let b_gal = clip.layout_no_wrap(
                            format!("{}%", b.percent),
                            ui_bold_font(14.0 * s),
                            text_col,
                        );
                        let top_y =
                            (body_rect.center().y - b_gal.size().y * 0.5).max(body_rect.top());
                        clip.galley(
                            Pos2::new(body_rect.left(), top_y),
                            b_gal,
                            Color32::TRANSPARENT,
                        );
                        if let Some(br) = bar_rect {
                            paint_pill_bar(&clip, br, b.percent as f32 / 100.0, track_col, bat_col);
                        }
                    } else {
                        let g = clip.layout_no_wrap(
                            "AC / No battery".to_owned(),
                            FontId::proportional(9.2 * s),
                            muted,
                        );
                        clip.galley(
                            Pos2::new(body_rect.left(), body_rect.center().y - g.size().y * 0.5),
                            g,
                            Color32::TRANSPARENT,
                        );
                        if let Some(br) = bar_rect {
                            paint_pill_bar(&clip, br, 0.0, track_col, muted);
                        }
                    }
                }
            }

            if target_tab.is_some() && resp.clicked() {
                switch_target = target_tab;
            }
        }

        if let Some(next_tab) = switch_target {
            self.switch_tab(next_tab, 1.0, &ctx);
        }
    }

    /// Small vector ring used by CPU / RAM / Disk and the Battery tab.
    /// `highlight` optionally paints a moving segment (used while charging).
    fn paint_donut(
        ui: &egui::Ui,
        center: Pos2,
        radius: f32,
        thickness: f32,
        frac: f32,
        fill: Color32,
        highlight: Option<f32>,
    ) {
        let painter = ui.painter();
        let is_light = !ui.visuals().dark_mode;
        let track = surface_tint(is_light, 34);
        painter.circle_stroke(center, radius, Stroke::new(thickness, track));
        let frac = frac.clamp(0.0, 1.0);
        if frac > 0.0 {
            let steps = (48.0 * frac).ceil() as usize;
            let stroke = Stroke::new(thickness, fill);
            for i in 0..steps {
                let start = -TAU / 4.0 + TAU * frac * (i as f32 / steps as f32);
                let end = -TAU / 4.0 + TAU * frac * ((i + 1) as f32 / steps as f32);
                painter.line_segment(
                    [
                        center + Vec2::new(start.cos(), start.sin()) * radius,
                        center + Vec2::new(end.cos(), end.sin()) * radius,
                    ],
                    stroke,
                );
            }
        }
        if let Some(phase) = highlight {
            let angle = -TAU / 4.0 + TAU * phase.rem_euclid(1.0);
            let pos = center + Vec2::new(angle.cos(), angle.sin()) * radius;
            painter.circle_filled(pos, thickness * 0.85, ui.visuals().strong_text_color());
        }
    }

    pub(crate) fn paint_slider_shape(
        painter: &egui::Painter,
        rect: Rect,
        shape: SliderShape,
        color: Color32,
    ) {
        fn fan(painter: &egui::Painter, center: Pos2, points: &[Pos2], color: Color32) {
            for i in 0..points.len() {
                painter.add(Shape::convex_polygon(
                    vec![center, points[i], points[(i + 1) % points.len()]],
                    color,
                    Stroke::NONE,
                ));
            }
        }

        let c = rect.center();
        let s = rect.height().max(2.0);
        let r = s * 0.24;
        match shape {
            SliderShape::Pixel => {
                painter.rect_filled(
                    Rect::from_center_size(c, Vec2::new(s * 0.58, s * 0.42)),
                    CornerRadius::same(1),
                    color,
                );
            }
            SliderShape::Google => {
                for dx in [-0.27, -0.09, 0.09, 0.27] {
                    painter.circle_filled(c + Vec2::new(dx * rect.width(), 0.0), r * 0.68, color);
                }
            }
            SliderShape::Heart => {
                for dx in [-0.13, 0.13] {
                    painter.circle_filled(c + Vec2::new(dx * s, -r * 0.55), r * 0.72, color);
                }
                fan(
                    painter,
                    c,
                    &[
                        c + Vec2::new(-r * 1.25, -r * 0.25),
                        c + Vec2::new(r * 1.25, -r * 0.25),
                        c + Vec2::new(0.0, r * 1.45),
                    ],
                    color,
                );
            }
            SliderShape::Comet => {
                painter.circle_filled(c - Vec2::new(r * 1.5, 0.0), r, color);
                for (i, dx) in [-0.5_f32, 0.0, 0.5].into_iter().enumerate() {
                    painter.circle_filled(
                        c + Vec2::new(dx * s, 0.0),
                        r * (0.7 - i as f32 * 0.18),
                        color,
                    );
                }
            }
            SliderShape::Hearts => {
                for dx in [-0.28, 0.28] {
                    let h = c + Vec2::new(dx * s, 0.0);
                    painter.circle_filled(h + Vec2::new(-r * 0.35, -r * 0.25), r * 0.36, color);
                    painter.circle_filled(h + Vec2::new(r * 0.35, -r * 0.25), r * 0.36, color);
                    fan(
                        painter,
                        h,
                        &[
                            h + Vec2::new(-r * 0.62, -r * 0.1),
                            h + Vec2::new(r * 0.62, -r * 0.1),
                            h + Vec2::new(0.0, r * 0.75),
                        ],
                        color,
                    );
                }
            }
            SliderShape::Wave => {
                let stroke = Stroke::new((s * 0.12).max(1.0), color);
                for i in 0..2 {
                    let x0 = c.x - s * 0.42 + i as f32 * s * 0.42;
                    painter.line_segment(
                        [
                            Pos2::new(x0, c.y + s * 0.08),
                            Pos2::new(x0 + s * 0.21, c.y - s * 0.1),
                        ],
                        stroke,
                    );
                    painter.line_segment(
                        [
                            Pos2::new(x0 + s * 0.21, c.y - s * 0.1),
                            Pos2::new(x0 + s * 0.42, c.y + s * 0.08),
                        ],
                        stroke,
                    );
                }
            }
            SliderShape::Star => {
                let points: Vec<Pos2> = (0..10)
                    .map(|i| {
                        let a = -FRAC_PI_2 + i as f32 * PI / 5.0;
                        let rad = if i % 2 == 0 { s * 0.42 } else { s * 0.18 };
                        c + Vec2::new(a.cos() * rad, a.sin() * rad)
                    })
                    .collect();
                fan(painter, c, &points, color);
            }
            SliderShape::Diamond => fan(
                painter,
                c,
                &[
                    c + Vec2::new(0.0, -s * 0.42),
                    c + Vec2::new(s * 0.34, 0.0),
                    c + Vec2::new(0.0, s * 0.42),
                    c + Vec2::new(-s * 0.34, 0.0),
                ],
                color,
            ),
            SliderShape::Bolt => fan(
                painter,
                c,
                &[
                    c + Vec2::new(s * 0.08, -s * 0.45),
                    c + Vec2::new(-s * 0.28, s * 0.04),
                    c + Vec2::new(-s * 0.02, s * 0.04),
                    c + Vec2::new(-s * 0.12, s * 0.45),
                    c + Vec2::new(s * 0.3, -s * 0.08),
                    c + Vec2::new(s * 0.04, -s * 0.08),
                ],
                color,
            ),
            SliderShape::Circle => {
                painter.circle_filled(c, r * 1.35, color);
            }
            SliderShape::Ring => {
                painter.circle_stroke(c, r * 1.3, Stroke::new((s * 0.11).max(1.0), color));
            }
            SliderShape::Spark => {
                let points: Vec<Pos2> = (0..8)
                    .map(|i| {
                        let a = -FRAC_PI_2 + i as f32 * PI / 4.0;
                        let rad = if i % 2 == 0 { s * 0.44 } else { s * 0.12 };
                        c + Vec2::new(a.cos() * rad, a.sin() * rad)
                    })
                    .collect();
                fan(painter, c, &points, color);
            }
            SliderShape::Bubble => {
                painter.circle_filled(c + Vec2::new(-s * 0.22, s * 0.08), r * 0.8, color);
                painter.circle_filled(c + Vec2::new(s * 0.2, -s * 0.08), r * 1.1, color);
            }
            SliderShape::Flame => {
                painter.circle_filled(c + Vec2::new(0.0, s * 0.14), r * 1.15, color);
                fan(
                    painter,
                    c,
                    &[
                        c + Vec2::new(0.0, -s * 0.46),
                        c + Vec2::new(r * 1.1, s * 0.22),
                        c + Vec2::new(-r * 1.1, s * 0.22),
                    ],
                    color,
                );
            }
            SliderShape::Leaf => fan(
                painter,
                c,
                &[
                    c + Vec2::new(-s * 0.38, s * 0.3),
                    c + Vec2::new(-s * 0.12, -s * 0.36),
                    c + Vec2::new(s * 0.38, -s * 0.3),
                    c + Vec2::new(s * 0.12, s * 0.36),
                ],
                color,
            ),
            SliderShape::Crown => fan(
                painter,
                c,
                &[
                    c + Vec2::new(-s * 0.42, s * 0.24),
                    c + Vec2::new(-s * 0.32, -s * 0.3),
                    c + Vec2::new(-s * 0.1, s * 0.02),
                    c + Vec2::new(0.0, -s * 0.4),
                    c + Vec2::new(s * 0.1, s * 0.02),
                    c + Vec2::new(s * 0.32, -s * 0.3),
                    c + Vec2::new(s * 0.42, s * 0.24),
                ],
                color,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[allow(dead_code)]
    fn render_stat_donut(
        ui: &mut egui::Ui,
        icon: IconKind,
        label: &str,
        value: &str,
        sub: Option<&str>,
        frac: f32,
        col: Color32,
        s: f32,
    ) {
        let size = Vec2::new(76.0 * s, if sub.is_some() { 82.0 } else { 72.0 } * s);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let center = rect.min + Vec2::new(rect.width() * 0.5, 25.0 * s);
        Self::paint_donut(ui, center, 20.0 * s, 4.4 * s, frac, col, None);
        let painter = ui.painter();
        painter.text(
            center,
            Align2::CENTER_CENTER,
            value,
            ui_bold_font(9.8 * s),
            col,
        );
        let lbl_galley = painter.layout_no_wrap(
            label.to_owned(),
            FontId::proportional(9.5 * s),
            Color32::from_gray(205),
        );
        let icon_sz = 9.5 * s;
        let gap = 3.0 * s;
        let total_w = icon_sz + gap + lbl_galley.size().x;
        let x0 = rect.center().x - total_w * 0.5;
        let cy = rect.top() + 56.0 * s;
        paint_icon(
            painter,
            Rect::from_center_size(Pos2::new(x0 + icon_sz * 0.5, cy), Vec2::splat(icon_sz)),
            icon,
            col,
        );
        painter.galley(
            Pos2::new(x0 + icon_sz + gap, cy - lbl_galley.size().y * 0.5),
            lbl_galley,
            Color32::TRANSPARENT,
        );
        if let Some(sub_txt) = sub {
            painter.text(
                Pos2::new(rect.center().x, rect.top() + 72.0 * s),
                Align2::CENTER_CENTER,
                sub_txt,
                FontId::monospace(8.5 * s),
                Color32::from_gray(172),
            );
        }
    }

    #[allow(dead_code)]
    fn pill_slider(
        ui: &mut egui::Ui,
        value: &mut u8,
        label: &str,
        icon: IconKind,
        accent: Color32,
        s: f32,
    ) -> bool {
        let height = 42.0 * s;
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), height),
            Sense::click_and_drag(),
        );
        let track = rect.shrink2(Vec2::new(0.0, 2.0 * s));
        let radius = CornerRadius::same((height * 0.5) as u8);
        ui.painter().rect_filled(
            track,
            radius,
            Color32::from_rgba_unmultiplied(130, 136, 150, 36),
        );
        let frac = (*value as f32 / 100.0).clamp(0.0, 1.0);
        let usable = (track.width() - height).max(1.0);
        let fill_w = height + usable * frac;
        ui.painter().rect_filled(
            Rect::from_min_size(track.min, Vec2::new(fill_w, track.height())),
            radius,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150),
        );
        let knob_x = track.left() + height * 0.5 + usable * frac;
        let knob_col = contrast_fg(accent);
        ui.painter()
            .circle_filled(Pos2::new(knob_x, track.center().y), height * 0.34, knob_col);
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(track.left() + height * 0.5, track.center().y),
                Vec2::splat(height * 0.44),
            ),
            icon,
            contrast_fg(accent),
        );
        ui.painter().text(
            Pos2::new(knob_x, track.center().y),
            Align2::CENTER_CENTER,
            format!("{label} {value}%"),
            FontId::proportional(11.0 * s),
            contrast_fg(knob_col),
        );
        if (resp.dragged() || resp.clicked())
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            let next = (((pos.x - track.left() - height * 0.5) / usable) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8;
            if next != *value {
                *value = next;
                return true;
            }
        }
        false
    }

    #[cfg_attr(not(test), allow(dead_code))]
    fn volume_pill_button(
        ui: &mut egui::Ui,
        value: u8,
        icon: IconKind,
        accent: Color32,
        s: f32,
    ) -> (bool, Rect) {
        let height = 42.0 * s;
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
        let track = rect.shrink2(Vec2::new(0.0, 2.0 * s));
        let radius = CornerRadius::same((height * 0.5) as u8);
        ui.painter().rect_filled(
            track,
            radius,
            Color32::from_rgba_unmultiplied(130, 136, 150, 36),
        );
        let frac = (value as f32 / 100.0).clamp(0.0, 1.0);
        let usable = (track.width() - height).max(1.0);
        let fill_w = height + usable * frac;
        ui.painter().rect_filled(
            Rect::from_min_size(track.min, Vec2::new(fill_w, track.height())),
            radius,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150),
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(track.left() + height * 0.5, track.center().y),
                Vec2::splat(height * 0.44),
            ),
            icon,
            contrast_fg(accent),
        );
        ui.painter().text(
            track.center(),
            Align2::CENTER_CENTER,
            format!("Volume {value}%"),
            FontId::proportional(11.0 * s),
            contrast_fg(accent),
        );
        (resp.clicked(), rect)
    }

    #[allow(dead_code)]
    fn vertical_slider(
        ui: &mut egui::Ui,
        rect: Rect,
        value: &mut u8,
        icon: IconKind,
        accent: Color32,
        s: f32,
    ) -> bool {
        let radius = CornerRadius::same((rect.width() * 0.5).round() as u8);
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            radius,
            Color32::from_rgba_unmultiplied(130, 136, 150, 32),
        );
        let knob_d = (24.0 * s).min(rect.height() * 0.32);
        let usable = (rect.height() - knob_d).max(1.0);
        let frac = (*value as f32 / 100.0).clamp(0.0, 1.0);
        let knob_y = rect.bottom() - knob_d * 0.5 - usable * frac;
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left(), knob_y),
                Vec2::new(rect.width(), rect.bottom() - knob_y),
            ),
            radius,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 150),
        );
        painter.circle_filled(
            Pos2::new(rect.center().x, knob_y),
            knob_d * 0.5,
            contrast_fg(accent),
        );
        paint_icon(
            painter,
            Rect::from_center_size(
                Pos2::new(rect.center().x, rect.bottom() - knob_d * 0.5),
                Vec2::splat(knob_d),
            ),
            icon,
            Color32::from_gray(30),
        );
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        if (resp.dragged() || resp.clicked())
            && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
        {
            let next = (((rect.bottom() - knob_d * 0.5 - pos.y) / usable) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8;
            if next != *value {
                *value = next;
                return true;
            }
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn control_tile(
        ui: &mut egui::Ui,
        rect: Rect,
        id: usize,
        icon: IconKind,
        label: &str,
        active: bool,
        accent: Color32,
        text_col: Color32,
        is_light: bool,
        s: f32,
    ) -> bool {
        let resp = ui.interact(
            rect,
            ui.scope_id().with(("control_tile", id)),
            Sense::click(),
        );
        let radius = CornerRadius::same((12.0 * s).round() as u8);
        let painter = ui.painter();
        let bg = if active {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 40)
        } else if resp.hovered() {
            surface_tint(is_light, 26)
        } else {
            surface_tint(is_light, 14)
        };
        painter.rect_filled(rect, radius, bg);
        let col = if active { accent } else { text_col };
        let icon_size = (rect.height() * 0.40).min(30.0 * s);
        paint_icon(
            painter,
            Rect::from_center_size(
                Pos2::new(rect.center().x, rect.center().y - 5.0 * s),
                Vec2::splat(icon_size),
            ),
            icon,
            col,
        );
        painter.text(
            Pos2::new(rect.center().x, rect.bottom() - 9.0 * s),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.0 * s),
            col,
        );
        resp.clicked()
    }

    fn render_controls_tab(&mut self, ui: &mut egui::Ui) {
        let s = self.config.scale;
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let snap = self.controls.clone();
        let tx = self.channels.controls_cmd_tx.clone().unwrap_or_else(|| {
            let (tx, _rx) = mpsc::channel();
            tx
        });

        let avail = ui.available_size();
        let gap = 8.0 * s;
        let sliders_w = (avail.x * 0.34).clamp(112.0 * s, 148.0 * s);
        let right_w = (avail.x - sliders_w - gap).max(160.0 * s);
        let panel_h = (avail.y - 16.0 * s).max(122.0 * s);
        let pill_w = ((sliders_w - 6.0 * s) * 0.5).max(46.0 * s);

        let (row_rect, _) = ui.allocate_exact_size(Vec2::new(avail.x, panel_h), Sense::hover());
        let bright_rect = Rect::from_min_size(row_rect.min, Vec2::new(pill_w, panel_h));
        let vol_rect = Rect::from_min_size(
            Pos2::new(row_rect.min.x + pill_w + 6.0 * s, row_rect.min.y),
            Vec2::new(pill_w, panel_h),
        );

        let mut bright_val = snap.brightness_pct.unwrap_or(100);
        if Self::tall_pill_slider(
            ui,
            "ctrl_bright_pill",
            bright_rect,
            &mut bright_val,
            IconKind::Sun,
            snap.brightness_available,
            is_light,
            s,
        ) {
            self.controls.brightness_pct = Some(bright_val);
            let _ = tx.send(ControlsCommand::SetBrightness(bright_val));
        }

        let mut vol_val = snap.volume_pct;
        let vol_icon = if snap.muted {
            IconKind::Muted
        } else {
            IconKind::Volume
        };
        if Self::tall_pill_slider(
            ui,
            "ctrl_vol_pill",
            vol_rect,
            &mut vol_val,
            vol_icon,
            true,
            is_light,
            s,
        ) {
            self.controls.volume_pct = vol_val;
            let _ = tx.send(ControlsCommand::SetVolume(vol_val));
        }

        let right_rect = Rect::from_min_size(
            Pos2::new(row_rect.min.x + sliders_w + gap, row_rect.min.y),
            Vec2::new(right_w, panel_h),
        );
        let tile_gap = 6.0 * s;
        let tile_w = ((right_rect.width() - tile_gap * 2.0) / 3.0).max(52.0 * s);
        let tile_h = ((right_rect.height() - tile_gap) / 2.0).max(48.0 * s);

        let wifi_sub = if snap.wifi_enabled {
            snap.wifi_active_ssid.as_deref().unwrap_or("On")
        } else {
            "Off"
        };
        let bt_sub = if snap.bt_enabled {
            snap.bt_active_device.as_deref().unwrap_or("On")
        } else {
            "Off"
        };
        let night_sub = if snap.night_light_enabled {
            "On"
        } else {
            "Off"
        };
        let out_sub = snap
            .audio_outputs
            .iter()
            .find(|d| d.is_default)
            .map(|d| d.name.as_str())
            .unwrap_or("Default");
        let mute_sub = if snap.muted { "Muted" } else { "Sound on" };
        let (bat_title, bat_sub, bat_active, bat_col) =
            if let Some(bat) = self.system_metrics.battery {
                let plugged = matches!(
                    bat.status,
                    crate::battery::BatteryStatus::Charging | crate::battery::BatteryStatus::Full
                );
                (
                    format!("{}%", bat.percent),
                    if plugged { "Plugged in" } else { "Battery" },
                    plugged,
                    Color32::from_rgb(76, 196, 118),
                )
            } else {
                ("Focus".to_owned(), "Off", false, accent)
            };

        let tiles = [
            (
                IconKind::Wifi,
                "Wi-Fi",
                wifi_sub,
                snap.wifi_enabled,
                Color32::from_rgb(36, 132, 255),
            ),
            (
                IconKind::Bluetooth,
                "Bluetooth",
                bt_sub,
                snap.bt_enabled,
                Color32::from_rgb(36, 132, 255),
            ),
            (
                IconKind::Moon,
                "Night light",
                night_sub,
                snap.night_light_enabled,
                accent,
            ),
            (IconKind::MusicNote, "Output", out_sub, false, accent),
            (
                if snap.muted {
                    IconKind::Muted
                } else {
                    IconKind::Volume
                },
                "Mute",
                mute_sub,
                snap.muted,
                accent,
            ),
            (
                IconKind::Battery,
                bat_title.as_str(),
                bat_sub,
                bat_active,
                bat_col,
            ),
        ];

        for (idx, (icon, title, sub, active, badge_col)) in tiles.iter().enumerate() {
            let col = (idx % 3) as f32;
            let row = (idx / 3) as f32;
            let r = Rect::from_min_size(
                Pos2::new(
                    right_rect.left() + col * (tile_w + tile_gap),
                    right_rect.top() + row * (tile_h + tile_gap),
                ),
                Vec2::new(tile_w, tile_h),
            );
            if Self::modern_control_tile(
                ui, r, idx, *icon, title, sub, *active, *badge_col, text_col, muted, is_light, s,
            ) {
                match idx {
                    0 => {
                        self.controls_modal = Some(ControlsModal::Wifi);
                        let _ = tx.send(ControlsCommand::RefreshWifi);
                    }
                    1 => {
                        self.controls_modal = Some(ControlsModal::Bluetooth);
                        let _ = tx.send(ControlsCommand::RefreshBluetooth);
                    }
                    2 => {
                        let _ = tx.send(ControlsCommand::ToggleNightLight);
                    }
                    3 => {
                        self.controls_modal = Some(ControlsModal::Output);
                        let _ = tx.send(ControlsCommand::RefreshAudioOutputs);
                    }
                    4 => {
                        let _ = tx.send(ControlsCommand::ToggleMute);
                    }
                    _ => {}
                }
            }
        }

        if self.controls_modal.is_none() {
            self.controls_modal_at = None;
        }
        if let Some(modal) = self.controls_modal {
            let started = *self.controls_modal_at.get_or_insert_with(Instant::now);
            let t = (started.elapsed().as_secs_f32() / 0.16).clamp(0.0, 1.0);
            let ease = smoothstep01(t);
            if t < 1.0 {
                ui.ctx().request_repaint();
            }
            let modal_rect = row_rect.shrink(4.0 * s);
            let pop = Rect::from_center_size(
                modal_rect.center(),
                modal_rect.size() * (0.94 + 0.06 * ease),
            )
            .translate(Vec2::new(0.0, (1.0 - ease) * 6.0 * s));
            let rad = CornerRadius::same((14.0 * s).round() as u8);
            ui.painter().rect_filled(
                pop.expand(2.0 * s),
                rad,
                Color32::from_black_alpha((54.0 * ease) as u8),
            );
            let modal_bg = if is_light {
                Color32::from_rgba_unmultiplied(245, 247, 252, (248.0 * ease) as u8)
            } else {
                Color32::from_rgba_unmultiplied(18, 20, 27, (248.0 * ease) as u8)
            };
            ui.painter().rect_filled(pop, rad, modal_bg);
            let inner = pop.shrink(10.0 * s);
            let mut m_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("controls_device_modal")
                    .max_rect(inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            m_ui.set_clip_rect(pop);
            m_ui.set_opacity(ease);
            m_ui.set_max_width(inner.width());
            m_ui.horizontal(|ui| {
                let heading = match modal {
                    ControlsModal::Wifi => "Wi-Fi Networks",
                    ControlsModal::Bluetooth => "Bluetooth Devices",
                    ControlsModal::Output => "Audio Output Devices",
                };
                ui.add(
                    egui::Label::new(
                        RichText::new(heading)
                            .strong()
                            .size(12.0 * s)
                            .color(text_col),
                    )
                    .truncate(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        self.controls_modal = None;
                    }
                    match modal {
                        ControlsModal::Wifi => {
                            let lbl = if snap.wifi_enabled {
                                "Turn Off"
                            } else {
                                "Turn On"
                            };
                            if ui.small_button(lbl).clicked() {
                                let _ = tx.send(ControlsCommand::ToggleWifi);
                            }
                            if ui.small_button("Refresh").clicked() {
                                let _ = tx.send(ControlsCommand::RefreshWifi);
                            }
                        }
                        ControlsModal::Bluetooth => {
                            let lbl = if snap.bt_enabled {
                                "Turn Off"
                            } else {
                                "Turn On"
                            };
                            if ui.small_button(lbl).clicked() {
                                let _ = tx.send(ControlsCommand::ToggleBluetooth);
                            }
                            if ui.small_button("Refresh").clicked() {
                                let _ = tx.send(ControlsCommand::RefreshBluetooth);
                            }
                        }
                        ControlsModal::Output => {
                            if ui.small_button("Refresh").clicked() {
                                let _ = tx.send(ControlsCommand::RefreshAudioOutputs);
                            }
                        }
                    }
                });
            });
            m_ui.add_space(4.0 * s);
            egui::ScrollArea::vertical()
                .id_salt("controls_modal_list")
                .max_height((pop.height() - 44.0 * s).max(30.0))
                .auto_shrink([false, false])
                .show(&mut m_ui, |ui| match modal {
                    ControlsModal::Wifi => {
                        if snap.wifi_networks.is_empty() {
                            ui.label(
                                RichText::new("No Wi-Fi networks found")
                                    .color(muted)
                                    .size(10.5 * s),
                            );
                        }
                        for net in &snap.wifi_networks {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("{} ({}%)", net.ssid, net.signal))
                                            .color(if net.connected { text_col } else { muted })
                                            .size(10.5 * s),
                                    )
                                    .truncate(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let lbl = if net.connected {
                                            "Disconnect"
                                        } else {
                                            "Connect"
                                        };
                                        if ui.small_button(lbl).clicked() {
                                            let cmd = if net.connected {
                                                ControlsCommand::DisconnectWifi(net.ssid.clone())
                                            } else {
                                                ControlsCommand::ConnectWifi(net.clone())
                                            };
                                            let _ = tx.send(cmd);
                                        }
                                    },
                                );
                            });
                        }
                    }
                    ControlsModal::Bluetooth => {
                        if snap.bt_devices.is_empty() {
                            ui.label(
                                RichText::new("No Bluetooth devices found")
                                    .color(muted)
                                    .size(10.5 * s),
                            );
                        }
                        for dev in &snap.bt_devices {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&dev.name)
                                            .color(if dev.connected { text_col } else { muted })
                                            .size(10.5 * s),
                                    )
                                    .truncate(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let lbl = if dev.connected {
                                            "Disconnect"
                                        } else {
                                            "Connect"
                                        };
                                        if ui.small_button(lbl).clicked() {
                                            let cmd = if dev.connected {
                                                ControlsCommand::DisconnectBluetooth(dev.id.clone())
                                            } else {
                                                ControlsCommand::ConnectBluetooth(dev.id.clone())
                                            };
                                            let _ = tx.send(cmd);
                                        }
                                    },
                                );
                            });
                        }
                    }
                    ControlsModal::Output => {
                        if snap.audio_outputs.is_empty() {
                            ui.label(
                                RichText::new("No audio outputs found")
                                    .color(muted)
                                    .size(10.5 * s),
                            );
                        }
                        for dev in &snap.audio_outputs {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&dev.name)
                                            .color(if dev.is_default { text_col } else { muted })
                                            .size(10.5 * s),
                                    )
                                    .truncate(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if dev.is_default {
                                            ui.label(
                                                RichText::new("Active")
                                                    .color(accent)
                                                    .size(10.0 * s),
                                            );
                                        } else if ui.small_button("Select").clicked() {
                                            let _ = tx.send(ControlsCommand::SelectAudioOutput(
                                                dev.id.clone(),
                                            ));
                                        }
                                    },
                                );
                            });
                        }
                    }
                });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tall_pill_slider(
        ui: &mut egui::Ui,
        id: &str,
        rect: Rect,
        value: &mut u8,
        icon: IconKind,
        enabled: bool,
        is_light: bool,
        s: f32,
    ) -> bool {
        let resp = ui
            .interact(rect, ui.scope_id().with(id), Sense::click_and_drag())
            .on_hover_cursor(if enabled {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Default
            });
        let mut changed = false;
        if enabled
            && (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let frac = (1.0 - ((pos.y - rect.top()) / rect.height().max(1.0))).clamp(0.0, 1.0);
            let next = (frac * 100.0).round() as u8;
            if next != *value {
                *value = next;
                changed = true;
            }
        }
        let rad = CornerRadius::same((16.0 * s).round() as u8);
        ui.painter()
            .rect_filled(rect, rad, surface_tint(is_light, 22));
        let frac = (*value as f32 / 100.0).clamp(0.0, 1.0);
        let fill_h = (rect.height() * frac).max(24.0 * s);
        let fill_rect =
            Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - fill_h), rect.max);
        let slider_fill = if is_light {
            Color32::from_rgb(36, 42, 54)
        } else {
            Color32::from_rgb(242, 240, 236)
        };
        let slider_fg = if is_light {
            Color32::WHITE
        } else {
            Color32::from_rgb(30, 30, 34)
        };
        let pct_fg = if frac > 0.78 {
            slider_fg
        } else if is_light {
            Color32::from_rgb(36, 42, 54)
        } else {
            Color32::from_rgb(235, 237, 242)
        };
        ui.painter()
            .with_clip_rect(rect)
            .rect_filled(fill_rect, rad, slider_fill);
        ui.painter().text(
            Pos2::new(rect.center().x, rect.top() + 14.0 * s),
            Align2::CENTER_CENTER,
            format!("{}%", *value),
            FontId::proportional(9.5 * s),
            pct_fg,
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.center().x, rect.bottom() - 15.0 * s),
                Vec2::splat(16.0 * s),
            ),
            icon,
            slider_fg,
        );
        changed
    }

    #[allow(clippy::too_many_arguments)]
    fn modern_control_tile(
        ui: &mut egui::Ui,
        rect: Rect,
        idx: usize,
        icon: IconKind,
        title: &str,
        sub: &str,
        active: bool,
        badge_col: Color32,
        text_col: Color32,
        muted: Color32,
        is_light: bool,
        s: f32,
    ) -> bool {
        let resp = ui
            .interact(rect, ui.scope_id().with(("ctrl_tile", idx)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let bg = if active {
            Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 36)
        } else if resp.hovered() {
            surface_tint(is_light, 24)
        } else {
            surface_tint(is_light, 14)
        };
        let rad = CornerRadius::same((13.0 * s).round() as u8);
        ui.painter().rect_filled(rect, rad, bg);
        let badge_c = Pos2::new(rect.left() + 17.0 * s, rect.top() + 16.0 * s);
        ui.painter().circle_filled(
            badge_c,
            10.0 * s,
            if active {
                badge_col
            } else {
                surface_tint(is_light, 24)
            },
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(badge_c, Vec2::splat(11.0 * s)),
            icon,
            if active {
                contrast_fg(badge_col)
            } else {
                text_col
            },
        );
        ui.painter().text(
            Pos2::new(rect.left() + 8.0 * s, rect.bottom() - 21.0 * s),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(10.0 * s),
            text_col,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 8.0 * s, rect.bottom() - 9.5 * s),
            Align2::LEFT_CENTER,
            truncate_with_ellipsis(sub, |t| t.chars().count() <= 13),
            FontId::proportional(8.8 * s),
            muted,
        );
        resp.clicked()
    }

    fn render_screenshot_tab(&mut self, ui: &mut egui::Ui) {
        let s = self.config.scale;
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let snap = self.controls.clone();
        let tx = self.channels.controls_cmd_tx.clone().unwrap_or_else(|| {
            let (tx, _rx) = mpsc::channel();
            tx
        });

        egui::ScrollArea::vertical()
            .max_height(ui.available_height())
            .show(ui, |ui| {
                let avail = ui.available_size();
                let grid_h = (avail.y * 0.78).max(104.0 * s);
                let (grid, _) = ui.allocate_exact_size(Vec2::new(avail.x, grid_h), Sense::hover());
                let mut tiles: Vec<(IconKind, &str, ControlsCommand, bool)> = vec![
                    (IconKind::Crop, "Area", ControlsCommand::CaptureArea, false),
                    (
                        IconKind::Monitor,
                        "Fullscreen",
                        ControlsCommand::CaptureFullscreen,
                        false,
                    ),
                    (
                        IconKind::Record,
                        "Rec area",
                        ControlsCommand::StartRecording { area: true },
                        snap.recording,
                    ),
                    (
                        IconKind::Record,
                        "Rec full",
                        ControlsCommand::StartRecording { area: false },
                        snap.recording,
                    ),
                    (
                        IconKind::Microphone,
                        if snap.record_mic { "Mic on" } else { "Mic off" },
                        ControlsCommand::SetRecordMic(!snap.record_mic),
                        snap.record_mic,
                    ),
                    (
                        IconKind::MusicNote,
                        if snap.record_output {
                            "Audio on"
                        } else {
                            "Audio off"
                        },
                        ControlsCommand::SetRecordOutput(!snap.record_output),
                        snap.record_output,
                    ),
                ];
                if snap.recording {
                    tiles.push((
                        IconKind::Stop,
                        "Stop",
                        ControlsCommand::StopRecording,
                        false,
                    ));
                }
                let placements =
                    gallery_grid_layout(tiles.len(), grid.width(), grid.height(), 6.0 * s, s);
                for (idx, (icon, label, cmd, active)) in tiles.iter().enumerate() {
                    let rect = placements[idx].1.translate(grid.min.to_vec2());
                    if Self::control_tile(
                        ui, rect, idx, *icon, label, *active, accent, text_col, is_light, s,
                    ) {
                        if matches!(
                            cmd,
                            ControlsCommand::CaptureArea | ControlsCommand::CaptureFullscreen
                        ) {
                            let ms = if matches!(cmd, ControlsCommand::CaptureArea) {
                                1200
                            } else {
                                700
                            };
                            self.screenshot_hide_until =
                                Some(Instant::now() + Duration::from_millis(ms));
                            self.state.set_hovered(false, Instant::now());
                            ui.ctx().request_repaint();
                        }
                        let _ = tx.send(cmd.clone());
                    }
                }

                ui.add_space(4.0 * s);
                ui.label(
                    RichText::new("Screenshots and recordings are saved to Pictures/Screenshots.")
                        .color(muted)
                        .size(10.0 * s),
                );
                if let Some(msg) = &snap.status_message {
                    ui.label(RichText::new(msg).italics().color(muted).size(10.0 * s));
                }
            });
    }

    fn render_discord_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let s = self.config.scale;
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let client_id = self.config.discord_client_id.trim().to_owned();
        let configured = !client_id.is_empty();
        let want_cfg = (client_id, self.config.discord_client_secret.clone());
        if self.discord_config.as_ref() != Some(&want_cfg) {
            if let Some(handle) = &self.discord {
                let _ = handle
                    .cmd_tx
                    .send(crate::discord::DiscordCommand::UpdateConfig {
                        client_id: want_cfg.0.clone(),
                        client_secret: want_cfg.1.clone(),
                    });
                if !configured {
                    let _ = handle
                        .cmd_tx
                        .send(crate::discord::DiscordCommand::Disconnect);
                }
            }
            self.discord_config = Some(want_cfg);
        }
        if configured && self.discord.is_none() {
            let wake_ctx = ctx.clone();
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
            self.discord = Some(crate::discord::DiscordHandle::spawn(
                self.config.discord_client_id.clone(),
                self.config.discord_client_secret.clone(),
                wake,
            ));
        }
        if let Some(handle) = &self.discord {
            while let Ok(snap) = handle.snap_rx.try_recv() {
                self.discord_snap = snap;
            }
        }
        let dtx = self.discord.as_ref().map(|h| h.cmd_tx.clone());
        let snap = self.discord_snap.clone();
        let blurple = Color32::from_rgb(88, 101, 242);

        ui.horizontal(|ui| {
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0 * s), Sense::hover());
            ui.painter()
                .rect_filled(badge_rect, CornerRadius::same(7), blurple);
            paint_icon(
                ui.painter(),
                badge_rect.shrink(4.0 * s),
                IconKind::Discord,
                Color32::WHITE,
            );
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new("Discord")
                        .strong()
                        .size(12.5 * s)
                        .color(text_col),
                );
                let dot_col = if snap.connected {
                    Color32::from_rgb(76, 196, 118)
                } else {
                    muted
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0 * s;
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(6.0 * s), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 2.8 * s, dot_col);
                    ui.label(RichText::new(&snap.status).size(9.5 * s).color(muted));
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(
                    ui,
                    IconKind::Settings,
                    Vec2::splat(24.0 * s),
                    13.0 * s,
                    muted,
                    surface_tint(is_light, 16),
                    CornerRadius::same(7),
                )
                .on_hover_text("Open Discord Settings")
                .clicked()
                {
                    self.show_settings = true;
                    self.settings_tab = SettingsTab::Features;
                }
                if configured
                    && !snap.connected
                    && ui.small_button("Connect").clicked()
                    && let Some(tx) = &dtx
                {
                    let _ = tx.send(crate::discord::DiscordCommand::Connect);
                }
            });
        });

        if !configured {
            ui.add_space(10.0 * s);
            egui::Frame::new()
                .fill(surface_tint(is_light, 12))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Discord Client ID not set")
                            .strong()
                            .size(11.0 * s)
                            .color(text_col),
                    );
                    ui.label(
                        RichText::new(
                            "Add your Discord application Client ID in Settings to enable mic, audio, screen share and camera controls.",
                        )
                        .size(9.5 * s)
                        .color(muted),
                    );
                    ui.add_space(6.0 * s);
                    if ui.small_button("Open Settings").clicked() {
                        self.show_settings = true;
                        self.settings_tab = SettingsTab::Features;
                    }
                });
            return;
        }

        ui.add_space(6.0 * s);
        let ch_name = snap
            .channel_name
            .as_deref()
            .unwrap_or("No active voice channel");
        let guild_name = snap
            .guild_name
            .as_deref()
            .unwrap_or("Join a voice channel in Discord or set Client ID in Settings");
        egui::Frame::new()
            .fill(surface_tint(is_light, 14))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(24.0 * s), Sense::hover());
                    ui.painter().rect_filled(ir, CornerRadius::same(7), blurple);
                    paint_icon(
                        ui.painter(),
                        ir.shrink(5.0 * s),
                        IconKind::Headphones,
                        Color32::WHITE,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new(ch_name)
                                .strong()
                                .size(11.0 * s)
                                .color(text_col),
                        );
                        ui.label(RichText::new(guild_name).size(9.5 * s).color(muted));
                    });
                });
            });

        ui.add_space(5.0 * s);
        let row_w = ui.available_width();
        let gap = 5.0 * s;
        let btn_w3 = ((row_w - gap * 2.0) / 3.0).max(60.0 * s);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if ui
                .add_sized(
                    [btn_w3, 28.0 * s],
                    egui::Button::new(
                        RichText::new(if snap.mic_on { "Mic on" } else { "Mic off" })
                            .size(10.0 * s)
                            .color(text_col),
                    )
                    .fill(surface_tint(is_light, 16))
                    .corner_radius(CornerRadius::same(8)),
                )
                .clicked()
                && let Some(tx) = &dtx
            {
                let _ = tx.send(crate::discord::DiscordCommand::ToggleMic);
            }
            if ui
                .add_sized(
                    [btn_w3, 28.0 * s],
                    egui::Button::new(
                        RichText::new(if snap.audio_on {
                            "Audio on"
                        } else {
                            "Deafened"
                        })
                        .size(10.0 * s)
                        .color(text_col),
                    )
                    .fill(surface_tint(is_light, 16))
                    .corner_radius(CornerRadius::same(8)),
                )
                .clicked()
                && let Some(tx) = &dtx
            {
                let _ = tx.send(crate::discord::DiscordCommand::ToggleAudio);
            }
            if ui
                .add_sized(
                    [btn_w3, 28.0 * s],
                    egui::Button::new(RichText::new("Leave").size(10.0 * s).color(if is_light {
                        Color32::from_rgb(176, 36, 46)
                    } else {
                        Color32::from_rgb(235, 110, 110)
                    }))
                    .fill(Color32::from_rgba_unmultiplied(180, 48, 56, 48))
                    .corner_radius(CornerRadius::same(8)),
                )
                .clicked()
                && let Some(tx) = &dtx
            {
                let _ = tx.send(crate::discord::DiscordCommand::LeaveVoice);
            }
        });

        ui.add_space(4.0 * s);
        let btn_w2 = ((row_w - gap) * 0.5).max(80.0 * s);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if ui
                .add_sized(
                    [btn_w2, 24.0 * s],
                    egui::Button::new(
                        RichText::new(if snap.screen_share {
                            "Sharing screen"
                        } else {
                            "Share screen"
                        })
                        .size(9.8 * s)
                        .color(text_col),
                    )
                    .fill(surface_tint(is_light, 14))
                    .corner_radius(CornerRadius::same(8)),
                )
                .clicked()
                && let Some(tx) = &dtx
            {
                let _ = tx.send(crate::discord::DiscordCommand::ToggleScreenShare);
            }
            if ui
                .add_sized(
                    [btn_w2, 24.0 * s],
                    egui::Button::new(
                        RichText::new(if snap.camera_on {
                            "Camera on"
                        } else {
                            "Toggle camera"
                        })
                        .size(9.8 * s)
                        .color(text_col),
                    )
                    .fill(surface_tint(is_light, 14))
                    .corner_radius(CornerRadius::same(8)),
                )
                .clicked()
                && let Some(tx) = &dtx
            {
                let _ = tx.send(crate::discord::DiscordCommand::ToggleCamera);
            }
        });

        ui.add_space(5.0 * s);
        ui.horizontal(|ui| {
            ui.label(RichText::new("VOICE MEMBERS").size(9.0 * s).color(muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{}", snap.members.len()))
                        .size(9.0 * s)
                        .color(muted),
                );
            });
        });
        for member in snap.members.iter().take(4) {
            ui.label(
                RichText::new(format!(
                    "{}{}",
                    member.username,
                    if member.speaking { "  ●" } else { "" }
                ))
                .size(10.0 * s)
                .color(if member.speaking {
                    Color32::from_rgb(76, 196, 118)
                } else {
                    text_col
                }),
            );
        }
    }

    fn render_battery_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let s = self.config.scale;
        let Some(bat) = self.system_metrics.battery else {
            ui.vertical_centered(|ui| {
                ui.add_space(14.0 * s);
                ui.label(
                    RichText::new("No battery detected")
                        .font(FontId::proportional(12.0 * s))
                        .color(muted),
                );
            });
            return;
        };

        let charging = matches!(
            bat.status,
            crate::battery::BatteryStatus::Charging | crate::battery::BatteryStatus::Full
        );
        let time = ui.input(|i| i.time) as f32;
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(92.0 * s, 92.0 * s), Sense::hover());
            let center = rect.center();
            let radius = 34.0 * s;
            Self::paint_donut(
                ui,
                center,
                radius,
                7.0 * s,
                bat.percent as f32 / 100.0,
                accent,
                charging.then_some(time * 0.35),
            );
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                format!("{}%", bat.percent),
                FontId::proportional(18.0 * s),
                text_col,
            );
            if charging {
                // Orbiting dot makes the charging state visible even without a percentage change.
                let angle = -TAU / 4.0 + time * 2.6;
                let dot = center + Vec2::new(angle.cos(), angle.sin()) * radius;
                ui.painter()
                    .circle_filled(dot, 3.5 * s, Color32::from_rgb(226, 198, 144));
            }
        });

        ui.add_space(2.0 * s);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(bat.status.label())
                    .font(FontId::proportional(12.0 * s))
                    .color(if charging {
                        if is_light {
                            Color32::from_rgb(166, 114, 28)
                        } else {
                            Color32::from_rgb(220, 186, 132)
                        }
                    } else {
                        text_col
                    }),
            );
            if let Some(secs) = bat.remaining_secs {
                ui.label(
                    RichText::new(format!(
                        "{} remaining",
                        crate::battery::format_remaining(secs)
                    ))
                    .font(FontId::proportional(10.5 * s))
                    .color(muted),
                );
            }
        });

        ui.add_space(6.0 * s);
        ui.vertical_centered(|ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Settings")
                            .font(FontId::proportional(10.5 * s))
                            .color(muted),
                    )
                    .fill(surface_tint(is_light, 14))
                    .corner_radius(CornerRadius::same(10)),
                )
                .clicked()
            {
                self.open_settings(SettingsTab::Battery, ctx);
            }
        });
    }

    fn render_system_tab(&mut self, ui: &mut egui::Ui, _ctx: &egui::Context) {
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let s = self.config.scale;
        let m = &self.system_metrics;
        let gpu_pct = m.gpu_pct.unwrap_or(0.0);
        let disk_pct = m.disk_used_pct.or(m.disk_activity_pct).unwrap_or(0.0);
        let bat_pct = m.battery.map_or(0.0, |b| b.percent as f32);

        let cards = [
            (
                IconKind::Cpu,
                "CPU",
                format!("{:.0}%", m.cpu_pct),
                (m.cpu_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(104, 152, 245),
            ),
            (
                IconKind::Gpu,
                "GPU",
                m.gpu_pct
                    .map_or_else(|| "N/A".to_owned(), |g| format!("{g:.0}%")),
                (gpu_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(176, 118, 245),
            ),
            (
                IconKind::Memory,
                "Memory",
                format!("{:.0}%", m.ram_pct),
                (m.ram_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(84, 194, 212),
            ),
            (
                IconKind::Disk,
                "Storage",
                format!("{disk_pct:.0}%"),
                (disk_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(228, 178, 92),
            ),
            (
                IconKind::Battery,
                "Battery",
                m.battery
                    .map_or_else(|| "AC".to_owned(), |b| format!("{}%", b.percent)),
                (bat_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(94, 210, 128),
            ),
        ];

        let avail_w = ui.available_width();
        let gap = 5.0 * s;
        let card_w = ((avail_w - gap * 4.0) / 5.0).max(56.0 * s);
        let card_h = 62.0 * s;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (idx, (icon, label, val, frac, col)) in cards.iter().enumerate() {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                if resp.clicked() {
                    self.sys_selected_metric = idx;
                }
                let selected = self.sys_selected_metric == idx;
                let rad = CornerRadius::same((9.0 * s).round() as u8);
                ui.painter().rect_filled(
                    rect,
                    rad,
                    surface_tint(is_light, if selected { 26 } else { 12 }),
                );
                paint_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(rect.center().x, rect.top() + 12.0 * s),
                        Vec2::splat(13.0 * s),
                    ),
                    *icon,
                    *col,
                );
                ui.painter().text(
                    Pos2::new(rect.center().x, rect.top() + 28.0 * s),
                    Align2::CENTER_CENTER,
                    val,
                    FontId::proportional(13.0 * s),
                    text_col,
                );
                ui.painter().text(
                    Pos2::new(rect.center().x, rect.top() + 42.0 * s),
                    Align2::CENTER_CENTER,
                    *label,
                    FontId::proportional(9.0 * s),
                    muted,
                );
                let bar_rect = Rect::from_min_max(
                    Pos2::new(rect.left() + 8.0 * s, rect.bottom() - 8.0 * s),
                    Pos2::new(rect.right() - 8.0 * s, rect.bottom() - 5.0 * s),
                );
                ui.painter().rect_filled(
                    bar_rect,
                    CornerRadius::same(2),
                    surface_tint(is_light, 24),
                );
                if *frac > 0.01 {
                    let fw = (bar_rect.width() * *frac).max(3.0 * s);
                    ui.painter().rect_filled(
                        Rect::from_min_size(bar_rect.min, Vec2::new(fw, bar_rect.height())),
                        CornerRadius::same(2),
                        *col,
                    );
                }
            }
        });

        ui.add_space(4.0 * s);
        let summary = match self.sys_selected_metric {
            0 => format!(
                "CPU {:.1}% · {}",
                m.cpu_pct,
                m.cpu_temp_c
                    .map_or_else(|| "--°C".to_owned(), |t| format!("{t:.0}°C"))
            ),
            1 => format!(
                "GPU {} · VRAM {}",
                m.gpu_pct
                    .map_or_else(|| "N/A".to_owned(), |g| format!("{g:.0}%")),
                m.gpu_vram_used_mb.map_or_else(
                    || "N/A".to_owned(),
                    |u| crate::sysmon::format_vram_mb(u, m.gpu_vram_total_mb)
                )
            ),
            3 => match (m.disk_used_gb, m.disk_total_gb) {
                (Some(u), Some(t)) if t > 0.0 => {
                    format!("{u:.1} of {t:.1} GB used, {:.1} free", (t - u).max(0.0))
                }
                _ => "Storage telemetry unavailable".to_owned(),
            },
            4 => m.battery.map_or_else(
                || "AC power".to_owned(),
                |b| format!("{}% · {:?}", b.percent, b.status),
            ),
            _ => format!(
                "{:.1} of {:.1} GB used, {:.1} free",
                m.ram_used_gb,
                m.ram_total_gb,
                (m.ram_total_gb - m.ram_used_gb).max(0.0)
            ),
        };
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(summary).size(10.0 * s).color(muted));
        });
        ui.add_space(4.0 * s);

        let info_rows = [
            (
                IconKind::Monitor,
                "System",
                if m.os_name.is_empty() {
                    if cfg!(windows) { "Windows" } else { "Linux" }
                } else {
                    m.os_name.as_str()
                }
                .to_owned(),
                Color32::from_rgb(104, 152, 245),
            ),
            (
                IconKind::Cpu,
                "Processor",
                format!("{} cores · {} threads", m.cpu_cores, m.cpu_threads),
                Color32::from_rgb(168, 176, 200),
            ),
            (
                IconKind::Gpu,
                "Graphics",
                m.gpu_vram_total_mb.map_or_else(
                    || "Integrated / Shared".to_owned(),
                    |t| format!("{:.0} GB discrete", t / 1024.0),
                ),
                Color32::from_rgb(176, 118, 245),
            ),
            (
                IconKind::Timer,
                "Uptime",
                crate::sysmon::format_uptime(m.uptime_secs),
                Color32::from_rgb(228, 178, 92),
            ),
        ];
        for (icon, label, val, col) in info_rows {
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(13.0 * s), Sense::hover());
                paint_icon(ui.painter(), ir, icon, col);
                ui.add_sized(
                    [68.0 * s, 14.0 * s],
                    egui::Label::new(RichText::new(label).size(10.0 * s).color(muted)),
                );
                ui.label(RichText::new(val).size(10.0 * s).color(text_col));
            });
        }
    }

    fn render_pomodoro_tab(&mut self, ui: &mut egui::Ui, now: Instant) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let s = self.config.scale;
        let phase_col = match self.pomodoro.phase {
            PomodoroPhase::Focus => accent,
            PomodoroPhase::ShortBreak => Color32::from_rgb(96, 186, 150),
            PomodoroPhase::LongBreak => Color32::from_rgb(136, 158, 214),
        };
        let total_w = ui.available_width();
        let donut_w = (total_w * 0.46).clamp(112.0 * s, 176.0 * s);
        let btn_w = (total_w - donut_w - 8.0 * s).max(88.0 * s);

        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(donut_w, ui.available_height()),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    let size = donut_w.min(116.0 * s);
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                    let center = rect.center();
                    Self::paint_donut(
                        ui,
                        center,
                        size * 0.36,
                        8.0 * s,
                        self.pomodoro.progress(),
                        phase_col,
                        None,
                    );
                    ui.painter().text(
                        center - Vec2::new(0.0, 6.0 * s),
                        Align2::CENTER_CENTER,
                        self.pomodoro.format_mm_ss(),
                        FontId::monospace(17.0 * s),
                        text_col,
                    );
                    ui.painter().text(
                        center + Vec2::new(0.0, 14.0 * s),
                        Align2::CENTER_CENTER,
                        self.pomodoro.phase.label(),
                        FontId::proportional(9.5 * s),
                        phase_col,
                    );
                },
            );

            ui.add_space(8.0 * s);
            ui.allocate_ui_with_layout(
                Vec2::new(btn_w, ui.available_height()),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0 * s;
                    let btn_size = Vec2::new(btn_w.min(108.0 * s), 24.0 * s);
                    let toggle_label = if self.pomodoro.running {
                        "Pause"
                    } else {
                        "Start"
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(toggle_label)
                                    .font(FontId::proportional(11.5 * s))
                                    .color(contrast_fg(phase_col))
                                    .strong(),
                            )
                            .min_size(btn_size)
                            .fill(phase_col)
                            .corner_radius(CornerRadius::same(12)),
                        )
                        .clicked()
                    {
                        self.pomodoro.toggle(now);
                        ui.ctx().request_repaint();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Reset")
                                    .font(FontId::proportional(11.0 * s))
                                    .color(text_col),
                            )
                            .min_size(btn_size)
                            .fill(surface_tint(is_light, 22))
                            .corner_radius(CornerRadius::same(12)),
                        )
                        .clicked()
                    {
                        self.pomodoro.reset();
                        ui.ctx().request_repaint();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Skip")
                                    .font(FontId::proportional(11.0 * s))
                                    .color(muted),
                            )
                            .min_size(btn_size)
                            .fill(surface_tint(is_light, 14))
                            .corner_radius(CornerRadius::same(12)),
                        )
                        .clicked()
                    {
                        self.pomodoro.skip();
                        ui.ctx().request_repaint();
                    }
                    let cycle_done = self.pomodoro.completed_focus % 4;
                    ui.label(
                        RichText::new(format!(
                            "{} sessions · {}/4 cycle",
                            self.pomodoro.completed_focus, cycle_done
                        ))
                        .font(FontId::proportional(9.5 * s))
                        .color(muted),
                    );
                },
            );
        });
    }

    fn render_music_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let align = self.text_align();
        let s = self.config.scale;
        let anim_time_secs = ui.input(|i| i.time) as f32;

        self.ensure_bold_lyrics_fonts_loaded(ctx);
        self.ensure_lyrics_requested_for_media(ctx);
        self.sync_album_art_texture(ctx);
        let pos_ms = self.current_playback_ms(now);
        let lyric_ms = self.current_lyric_ms(now);
        let Some(track) = self.media.as_ref() else {
            let avail_w = ui.available_width();
            render_aligned_wrapped_text(
                ui,
                "Play a song on Spotify or any media app...",
                FontId::proportional(11.5 * s),
                muted,
                avail_w,
                align,
            );
            return;
        };

        let track_key = (track.artist.clone(), track.title.clone());
        let mut new_scroll_focus: Option<(String, String, usize)> = None;
        let mut pending_seek: Option<u64> = None;
        let mut pending_shuffle: Option<bool> = None;
        let mut pending_repeat: Option<RepeatMode> = None;
        let mut retry_lyrics = false;
        let total_w = ui.available_width();
        let col_gap = 14.0 * s;
        // Equal columns keep the two halves visually balanced regardless of card width.
        let left_w = ((total_w - col_gap) * 0.5).max(148.0 * s);
        let right_w = (total_w - left_w - col_gap).max(120.0 * s);
        let body_h = ui.available_height().max(140.0 * s);
        let mut h_cache_opt = self.lyric_height_cache.take();

        ui.horizontal_top(|ui| {
            // Left column: Album Art, centered Title & Artist, Playbar, and Transport Controls.
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, body_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    let art_size = (left_w - 26.0 * s).clamp(84.0 * s, 118.0 * s);
                    let (art_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(art_size), Sense::hover());
                    let art_radius = CornerRadius::same((12.0 * s).round() as u8);

                    if let Some(tex) = &self.album_art_tex {
                        let shape = RectShape::filled(art_rect, art_radius, Color32::WHITE)
                            .with_texture(
                                tex.id(),
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            );
                        ui.painter().add(shape);
                    } else {
                        ui.painter()
                            .rect_filled(art_rect, art_radius, surface_tint(is_light, 28));
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(art_rect.center(), Vec2::splat(22.0 * s)),
                            IconKind::MusicNote,
                            accent,
                        );
                    }

                    ui.add_space(6.0 * s);
                    render_aligned_truncated_text(
                        ui,
                        &track.title,
                        FontId::proportional(13.0 * s),
                        text_col,
                        egui::Align::Center,
                    );
                    if !track.artist.is_empty() {
                        render_aligned_truncated_text(
                            ui,
                            &track.artist,
                            FontId::proportional(11.0 * s),
                            muted,
                            egui::Align::Center,
                        );
                    }

                    ui.add_space(6.0 * s);
                    if let Some(seek_ms) = render_playbar(
                        ui,
                        pos_ms,
                        track.duration_ms,
                        accent,
                        muted,
                        s,
                        self.config.slider_shape,
                    ) {
                        let _ = self
                            .channels
                            .media_cmd_tx
                            .send(MediaCommand::SeekMs(seek_ms));
                        pending_seek = Some(seek_ms);
                    }

                    ui.add_space(4.0 * s);
                    let row_w = ui.available_width();
                    let btn_sz = Vec2::splat(25.0 * s);
                    let play_sz = Vec2::splat(29.0 * s);
                    let gap = 5.0 * s;
                    let controls_w = btn_sz.x * 4.0 + play_sz.x + gap * 4.0;
                    let side = ((row_w - controls_w) * 0.5).max(0.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(row_w, play_sz.y),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(side);

                            let shuf_col = if track.shuffle { accent } else { muted };
                            let btn_rad = CornerRadius::same((8.0 * s).round() as u8);
                            if icon_button(
                                ui,
                                IconKind::Shuffle,
                                btn_sz,
                                13.0 * s,
                                shuf_col,
                                Color32::TRANSPARENT,
                                btn_rad,
                            )
                            .on_hover_text("Shuffle")
                            .clicked()
                            {
                                let next_shuf = !track.shuffle;
                                let _ = self
                                    .channels
                                    .media_cmd_tx
                                    .send(MediaCommand::SetShuffle(next_shuf));
                                pending_shuffle = Some(next_shuf);
                            }

                            ui.add_space(gap);
                            if icon_button(
                                ui,
                                IconKind::Previous,
                                btn_sz,
                                14.0 * s,
                                text_col,
                                Color32::TRANSPARENT,
                                btn_rad,
                            )
                            .on_hover_text("Previous")
                            .clicked()
                            {
                                let _ = self.channels.media_cmd_tx.send(MediaCommand::Previous);
                            }

                            ui.add_space(gap);
                            let play_kind = if track.is_playing {
                                IconKind::Pause
                            } else {
                                IconKind::Play
                            };
                            if icon_button(
                                ui,
                                play_kind,
                                play_sz,
                                15.5 * s,
                                text_col,
                                surface_tint(is_light, 26),
                                CornerRadius::same((14.5 * s).round() as u8),
                            )
                            .on_hover_text("Play / Pause")
                            .clicked()
                            {
                                let _ = self
                                    .channels
                                    .media_cmd_tx
                                    .send(MediaCommand::TogglePlayPause);
                            }

                            ui.add_space(gap);
                            if icon_button(
                                ui,
                                IconKind::Next,
                                btn_sz,
                                14.0 * s,
                                text_col,
                                Color32::TRANSPARENT,
                                btn_rad,
                            )
                            .on_hover_text("Next")
                            .clicked()
                            {
                                let _ = self.channels.media_cmd_tx.send(MediaCommand::Next);
                            }

                            ui.add_space(gap);
                            let (rep_kind, rep_col) = match track.repeat {
                                RepeatMode::Off => (IconKind::Repeat, muted),
                                RepeatMode::All => (IconKind::Repeat, accent),
                                RepeatMode::One => (IconKind::RepeatOne, accent),
                            };
                            if icon_button(
                                ui,
                                rep_kind,
                                btn_sz,
                                13.0 * s,
                                rep_col,
                                Color32::TRANSPARENT,
                                btn_rad,
                            )
                            .on_hover_text("Repeat (Off / All / One)")
                            .clicked()
                            {
                                let next_rep = track.repeat.next();
                                let _ = self
                                    .channels
                                    .media_cmd_tx
                                    .send(MediaCommand::SetRepeat(next_rep));
                                pending_repeat = Some(next_rep);
                            }
                        },
                    );

                    ui.add_space(4.0 * s);
                    let volume = self.controls.volume_pct;
                    let muted_vol = self.controls.muted;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0 * s;
                        let step_w = 24.0 * s;
                        let btn_h = 22.0 * s;
                        let mid_w = (ui.available_width() - step_w * 2.0 - 8.0 * s).max(64.0 * s);
                        let rad = CornerRadius::same((7.0 * s).round() as u8);
                        if ui
                            .add_sized(
                                [step_w, btn_h],
                                egui::Button::new(
                                    RichText::new("-").size(11.0 * s).strong().color(text_col),
                                )
                                .fill(surface_tint(is_light, 16))
                                .corner_radius(rad),
                            )
                            .clicked()
                        {
                            let next = volume.saturating_sub(5);
                            self.controls.volume_pct = next;
                            if let Some(tx) = self.channels.controls_cmd_tx.as_ref() {
                                let _ = tx.send(ControlsCommand::SetVolume(next));
                            }
                        }
                        let label = if muted_vol {
                            "Muted".to_owned()
                        } else {
                            format!("Vol {volume}%")
                        };
                        if ui
                            .add_sized(
                                [mid_w, btn_h],
                                egui::Button::new(
                                    RichText::new(label)
                                        .size(10.5 * s)
                                        .strong()
                                        .color(if muted_vol { muted } else { text_col }),
                                )
                                .fill(surface_tint(is_light, 22))
                                .corner_radius(rad),
                            )
                            .on_hover_text("Click to mute / unmute")
                            .clicked()
                            && let Some(tx) = self.channels.controls_cmd_tx.as_ref()
                        {
                            let _ = tx.send(ControlsCommand::ToggleMute);
                        }
                        if ui
                            .add_sized(
                                [step_w, btn_h],
                                egui::Button::new(
                                    RichText::new("+").size(11.0 * s).strong().color(text_col),
                                )
                                .fill(surface_tint(is_light, 16))
                                .corner_radius(rad),
                            )
                            .clicked()
                        {
                            let next = (volume + 5).min(100);
                            self.controls.volume_pct = next;
                            if let Some(tx) = self.channels.controls_cmd_tx.as_ref() {
                                let _ = tx.send(ControlsCommand::SetVolume(next));
                            }
                        }
                    });
                },
            );

            ui.add_space(col_gap);

            // Right column: All lyrics with bold active karaoke focus & blurred prev/next lines.
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, body_h),
                egui::Layout::top_down(align),
                |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    // Pin the wrap width to the allocated column so a scrollbar appearing
                    // cannot shift centered lines sideways.
                    let wrap_w = right_w.max(60.0);
                    egui::ScrollArea::vertical()
                        .id_salt("music_lyrics_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.with_layout(egui::Layout::top_down(align), |ui| {
                                match &self.lyrics {
                                    LyricsData::Loading => {
                                        render_aligned_wrapped_text(
                                            ui,
                                            "Fetching lyrics...",
                                            FontId::proportional(12.0 * s),
                                            muted,
                                            wrap_w,
                                            align,
                                        );
                                    }
                                    LyricsData::NotFound => {
                                        render_aligned_wrapped_text(
                                            ui,
                                            "Lyrics not found for this track",
                                            FontId::proportional(12.0 * s),
                                            muted,
                                            wrap_w,
                                            align,
                                        );
                                        ui.add_space(6.0 * s);
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Retry Fetch")
                                                        .font(FontId::proportional(10.5 * s))
                                                        .color(text_col),
                                                )
                                                .fill(surface_tint(is_light, 18))
                                                .corner_radius(CornerRadius::same(7)),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            retry_lyrics = true;
                                        }
                                    }
                                    LyricsData::Synced(lines) => {
                                        if lines.is_empty() {
                                            render_aligned_wrapped_text(
                                                ui,
                                                "No synced lyrics for this track",
                                                FontId::proportional(12.0 * s),
                                                muted,
                                                wrap_w,
                                                align,
                                            );
                                            return;
                                        }
                                        let active = active_karaoke(&self.lyrics, lyric_ms);
                                        let curr_idx = active.as_ref().map(|k| k.line_index);
                                        let active_prog =
                                            active.as_ref().map(|k| k.progress).unwrap_or(0.0);
                                        let dim_white = Color32::from_rgba_unmultiplied(
                                            text_col.r(),
                                            text_col.g(),
                                            text_col.b(),
                                            105,
                                        );
                                        let lit_romaji =
                                            readable_brand_color_for_bg(accent, is_light);
                                        let dim_romaji = scale_color_alpha(lit_romaji, 0.52);
                                        let orig_prog = if self.config.karaoke_lyrics {
                                            active_prog
                                        } else {
                                            1.0
                                        };
                                        let karaoke_style = KaraokePaintStyle {
                                            anim: self.config.karaoke_animation,
                                            time_secs: anim_time_secs,
                                            accent: lit_romaji,
                                            scale: s,
                                        };
                                        let calm_karaoke = KaraokePaintStyle {
                                            anim: KaraokeAnimation::Classic,
                                            ..karaoke_style
                                        };
                                        let cache_key = (
                                            track_key.0.clone(),
                                            track_key.1.clone(),
                                            (wrap_w * 10.0).round() as u32,
                                            (s * 10.0).round() as u32,
                                            lines.len(),
                                            self.config.karaoke_lyric_mode,
                                            self.config.romaji_lyrics,
                                            self.config.translate_lyrics,
                                            self.config.lyric_translate_lang.clone(),
                                            true,
                                        );
                                        let heights = match &mut h_cache_opt {
                                            Some(c) if c.key == cache_key => &mut c.heights,
                                            slot => {
                                                *slot = Some(LyricHeightCache {
                                                    key: cache_key,
                                                    heights: vec![0.0; lines.len()],
                                                });
                                                &mut slot.as_mut().unwrap().heights
                                            }
                                        };
                                        let view_clip = ui.clip_rect().expand(90.0 * s);
                                        let pad_v = (body_h * 0.28).max(16.0 * s);
                                        ui.add_space(pad_v);
                                        for (idx, line) in lines.iter().enumerate() {
                                            let is_active_line = Some(idx) == curr_idx;
                                            let need_scroll = is_active_line
                                                && self.music_scroll_focus_key.as_ref().is_none_or(
                                                    |(a, t, prev_i)| {
                                                        a != &track_key.0
                                                            || t != &track_key.1
                                                            || *prev_i != idx
                                                    },
                                                );
                                            let cached_h = heights.get(idx).copied().unwrap_or(0.0);
                                            let row_y0 = ui.cursor().top();
                                            if cached_h > 0.5
                                                && !is_active_line
                                                && !need_scroll
                                                && (row_y0 + cached_h < view_clip.top()
                                                    || row_y0 > view_clip.bottom())
                                            {
                                                ui.allocate_space(Vec2::new(wrap_w, cached_h));
                                                continue;
                                            }

                                            let (primary, romaji_sub, trans_sub) =
                                                resolve_lyric_line_texts(
                                                    line.text.as_str(),
                                                    line.romaji.as_deref(),
                                                    line.translation.as_deref(),
                                                    self.config.karaoke_lyric_mode,
                                                    self.config.romaji_lyrics,
                                                    self.config.translate_lyrics,
                                                );
                                            if is_active_line {
                                                let resp = render_wrapped_karaoke(
                                                    ui,
                                                    primary,
                                                    orig_prog,
                                                    lyrics_bold_font(14.5 * s),
                                                    text_col,
                                                    dim_white,
                                                    wrap_w,
                                                    align,
                                                    if self.config.karaoke_lyrics {
                                                        karaoke_style
                                                    } else {
                                                        calm_karaoke
                                                    },
                                                );
                                                if let Some(sub) = romaji_sub {
                                                    ui.add_space(2.0 * s);
                                                    render_wrapped_karaoke(
                                                        ui,
                                                        sub,
                                                        orig_prog,
                                                        FontId::proportional(11.5 * s),
                                                        lit_romaji,
                                                        dim_romaji,
                                                        wrap_w,
                                                        align,
                                                        calm_karaoke,
                                                    );
                                                }
                                                if let Some(tr) = trans_sub {
                                                    ui.add_space(2.0 * s);
                                                    render_aligned_wrapped_text(
                                                        ui,
                                                        tr,
                                                        FontId::proportional(10.5 * s),
                                                        muted,
                                                        wrap_w,
                                                        align,
                                                    );
                                                }
                                                if need_scroll {
                                                    resp.scroll_to_me(Some(egui::Align::Center));
                                                    new_scroll_focus = Some((
                                                        track_key.0.clone(),
                                                        track_key.1.clone(),
                                                        idx,
                                                    ));
                                                }
                                            } else {
                                                let dist = curr_idx.map_or(1, |c| idx.abs_diff(c));
                                                let fade = match dist {
                                                    1 => 0.62,
                                                    2 => 0.42,
                                                    _ => 0.28,
                                                };
                                                render_blurred_aligned_text(
                                                    ui,
                                                    primary,
                                                    lyrics_bold_font(13.0 * s),
                                                    text_col,
                                                    wrap_w,
                                                    align,
                                                    fade,
                                                );
                                                if let Some(sub) = romaji_sub {
                                                    render_blurred_aligned_text(
                                                        ui,
                                                        sub,
                                                        FontId::proportional(10.5 * s),
                                                        lit_romaji,
                                                        wrap_w,
                                                        align,
                                                        fade * 0.85,
                                                    );
                                                }
                                                if let Some(tr) = trans_sub {
                                                    render_blurred_aligned_text(
                                                        ui,
                                                        tr,
                                                        FontId::proportional(10.0 * s),
                                                        muted,
                                                        wrap_w,
                                                        align,
                                                        fade * 0.80,
                                                    );
                                                }
                                            }
                                            ui.add_space(7.0 * s);
                                            if !is_active_line
                                                && let Some(slot) = heights.get_mut(idx)
                                            {
                                                *slot = (ui.cursor().top() - row_y0).max(1.0);
                                            }
                                        }
                                        ui.add_space(pad_v);
                                    }
                                    LyricsData::Plain(lines) => {
                                        let lit_romaji =
                                            readable_brand_color_for_bg(accent, is_light);
                                        let cache_key = (
                                            track_key.0.clone(),
                                            track_key.1.clone(),
                                            (wrap_w * 10.0).round() as u32,
                                            (s * 10.0).round() as u32,
                                            lines.len(),
                                            self.config.karaoke_lyric_mode,
                                            self.config.romaji_lyrics,
                                            self.config.translate_lyrics,
                                            self.config.lyric_translate_lang.clone(),
                                            false,
                                        );
                                        let heights = match &mut h_cache_opt {
                                            Some(c) if c.key == cache_key => &mut c.heights,
                                            slot => {
                                                *slot = Some(LyricHeightCache {
                                                    key: cache_key,
                                                    heights: vec![0.0; lines.len()],
                                                });
                                                &mut slot.as_mut().unwrap().heights
                                            }
                                        };
                                        let view_clip = ui.clip_rect().expand(90.0 * s);
                                        for (idx, line) in lines.iter().enumerate() {
                                            let cached_h = heights.get(idx).copied().unwrap_or(0.0);
                                            let row_y0 = ui.cursor().top();
                                            if cached_h > 0.5
                                                && (row_y0 + cached_h < view_clip.top()
                                                    || row_y0 > view_clip.bottom())
                                            {
                                                ui.allocate_space(Vec2::new(wrap_w, cached_h));
                                                continue;
                                            }
                                            let (primary, romaji_sub, trans_sub) =
                                                resolve_lyric_line_texts(
                                                    line.text.as_str(),
                                                    line.romaji.as_deref(),
                                                    line.translation.as_deref(),
                                                    self.config.karaoke_lyric_mode,
                                                    self.config.romaji_lyrics,
                                                    self.config.translate_lyrics,
                                                );
                                            render_aligned_wrapped_text(
                                                ui,
                                                primary,
                                                lyrics_bold_font(12.5 * s),
                                                text_col,
                                                wrap_w,
                                                align,
                                            );
                                            if let Some(sub) = romaji_sub {
                                                render_aligned_wrapped_text(
                                                    ui,
                                                    sub,
                                                    FontId::proportional(10.5 * s),
                                                    lit_romaji,
                                                    wrap_w,
                                                    align,
                                                );
                                            }
                                            if let Some(tr) = trans_sub {
                                                render_aligned_wrapped_text(
                                                    ui,
                                                    tr,
                                                    FontId::proportional(10.0 * s),
                                                    muted,
                                                    wrap_w,
                                                    align,
                                                );
                                            }
                                            ui.add_space(6.0 * s);
                                            if let Some(slot) = heights.get_mut(idx) {
                                                *slot = (ui.cursor().top() - row_y0).max(1.0);
                                            }
                                        }
                                    }
                                }
                            });
                        });
                },
            );
        });
        self.lyric_height_cache = h_cache_opt;
        if let Some(focus) = new_scroll_focus {
            self.music_scroll_focus_key = Some(focus);
        }
        if let Some(m) = &mut self.media {
            if let Some(seek_ms) = pending_seek {
                m.position_ms = seek_ms;
                m.updated_at = now;
                self.pending_user_seek_until = Some(now + Duration::from_millis(900));
            }
            if let Some(next_shuf) = pending_shuffle {
                m.shuffle = next_shuf;
            }
            if let Some(next_rep) = pending_repeat {
                m.repeat = next_rep;
            }
        }
        if retry_lyrics {
            self.request_lyrics_for_current();
        }
    }

    fn render_todo_tab(&mut self, ui: &mut egui::Ui) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let align = self.text_align();
        let s = self.config.scale;
        let done_green = Color32::from_rgb(96, 186, 150);

        let total = self.todos.items.len();
        let pending = self.todos.pending_count();
        let done = total.saturating_sub(pending);
        let pct = if total > 0 {
            done as f32 / total as f32
        } else {
            0.0
        };

        let mut clear_done_req = false;
        let mut manage_req = false;
        let mut toggle_id = None;
        let mut remove_id = None;
        let mut dirty = false;

        // Top hero summary card: completion donut, active/done pills, filter chips, and actions.
        let hero_bg = surface_tint(is_light, 12);
        egui::Frame::new()
            .fill(hero_bg)
            .corner_radius(CornerRadius::same((10.0 * s).round() as u8))
            .inner_margin(egui::Margin::symmetric(9, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0 * s;
                    let (ring_r, _) = ui.allocate_exact_size(Vec2::splat(34.0 * s), Sense::hover());
                    let ring_col = if total > 0 && pending == 0 {
                        done_green
                    } else {
                        accent
                    };
                    Self::paint_donut(ui, ring_r.center(), 13.5 * s, 3.4 * s, pct, ring_col, None);
                    ui.painter().text(
                        ring_r.center(),
                        Align2::CENTER_CENTER,
                        format!("{:.0}%", pct * 100.0),
                        ui_bold_font(8.5 * s),
                        text_col,
                    );

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0 * s;
                        let headline = if total == 0 {
                            "Task Workspace".to_owned()
                        } else if pending == 0 {
                            "All Tasks Completed".to_owned()
                        } else {
                            format!("{pending} Active Remaining")
                        };
                        ui.label(
                            RichText::new(headline)
                                .font(ui_bold_font(11.6 * s))
                                .color(text_col),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 5.0 * s;
                            let draw_chip = |ui: &mut egui::Ui, label: &str, col: Color32| {
                                egui::Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(
                                        col.r(),
                                        col.g(),
                                        col.b(),
                                        28,
                                    ))
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(egui::Margin::symmetric(6, 1))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(label)
                                                .font(FontId::proportional(9.2 * s))
                                                .color(col),
                                        );
                                    });
                            };
                            draw_chip(ui, &format!("{pending} active"), accent);
                            draw_chip(ui, &format!("{done} done"), done_green);
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0 * s;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("+ Manage")
                                        .font(ui_bold_font(10.0 * s))
                                        .color(contrast_fg(accent)),
                                )
                                .min_size(Vec2::new(66.0 * s, 22.0 * s))
                                .fill(accent)
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            manage_req = true;
                        }
                        if done > 0
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Clear")
                                            .font(FontId::proportional(9.8 * s))
                                            .color(muted),
                                    )
                                    .min_size(Vec2::new(42.0 * s, 22.0 * s))
                                    .fill(surface_tint(is_light, 16))
                                    .corner_radius(CornerRadius::same(8)),
                                )
                                .on_hover_text("Clear completed tasks")
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                        {
                            clear_done_req = true;
                        }
                    });
                });
            });

        ui.add_space(4.0 * s);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0 * s;
            for (flt, label) in [
                (TodoFilter::All, format!("All ({total})")),
                (TodoFilter::Active, format!("Active ({pending})")),
                (TodoFilter::Done, format!("Done ({done})")),
            ] {
                let active = self.todo_filter == flt;
                let fill = if active {
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 40)
                } else {
                    surface_tint(is_light, 12)
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(label)
                                .font(FontId::proportional(9.6 * s))
                                .color(if active { text_col } else { muted }),
                        )
                        .fill(fill)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(54.0 * s, 19.0 * s)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.todo_filter = flt;
                }
            }
        });
        ui.add_space(4.0 * s);

        let filtered: Vec<&crate::todo::TodoItem> = self
            .todos
            .items
            .iter()
            .filter(|item| match self.todo_filter {
                TodoFilter::All => true,
                TodoFilter::Active => !item.done,
                TodoFilter::Done => item.done,
            })
            .collect();

        let list_h = ui.available_height().max(76.0 * s);
        egui::ScrollArea::vertical()
            .id_salt("todo_items_scroll")
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filtered.is_empty() {
                    let msg = if self.todos.items.is_empty() {
                        "Your task list is clear"
                    } else {
                        "No tasks match this filter"
                    };
                    let sub = if self.todos.items.is_empty() {
                        "Click '+ Manage' to add tasks in Settings."
                    } else {
                        "Switch filter above or add a new task."
                    };
                    egui::Frame::new()
                        .fill(surface_tint(is_light, 10))
                        .corner_radius(CornerRadius::same((10.0 * s).round() as u8))
                        .inner_margin(egui::Margin::symmetric(12, 14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.vertical_centered(|ui| {
                                let (ic_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(26.0 * s), Sense::hover());
                                ui.painter().circle_filled(
                                    ic_r.center(),
                                    13.0 * s,
                                    Color32::from_rgba_unmultiplied(
                                        accent.r(),
                                        accent.g(),
                                        accent.b(),
                                        26,
                                    ),
                                );
                                paint_icon(
                                    ui.painter(),
                                    ic_r.shrink(5.5 * s),
                                    IconKind::TodoCheck,
                                    accent,
                                );
                                ui.add_space(4.0 * s);
                                ui.label(
                                    RichText::new(msg)
                                        .font(ui_bold_font(11.2 * s))
                                        .color(text_col),
                                );
                                ui.label(
                                    RichText::new(sub)
                                        .font(FontId::proportional(9.8 * s))
                                        .color(muted),
                                );
                            });
                        });
                    return;
                }

                let row_w = ui.available_width().max(120.0 * s);
                for (row_idx, item) in filtered.iter().enumerate() {
                    let row_h = 28.0 * s;
                    let (card_rect, row_resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                    let hovered = row_resp.hovered();
                    let row_cr = CornerRadius::same((9.0 * s).round() as u8);
                    let row_bg = if item.done {
                        surface_tint(is_light, if hovered { 14 } else { 8 })
                    } else {
                        surface_tint(is_light, if hovered { 24 } else { 15 })
                    };
                    let p = ui.painter();
                    p.rect_filled(card_rect, row_cr, row_bg);

                    // Left status accent pill bar.
                    let stripe_rect = Rect::from_min_size(
                        Pos2::new(card_rect.left() + 4.5 * s, card_rect.top() + 5.0 * s),
                        Vec2::new(2.8 * s, card_rect.height() - 10.0 * s),
                    );
                    p.rect_filled(
                        stripe_rect,
                        CornerRadius::same(2),
                        if item.done {
                            Color32::from_rgba_unmultiplied(
                                done_green.r(),
                                done_green.g(),
                                done_green.b(),
                                150,
                            )
                        } else {
                            accent
                        },
                    );

                    // Custom circular check target.
                    let chk_rect = Rect::from_center_size(
                        Pos2::new(card_rect.left() + 19.0 * s, card_rect.center().y),
                        Vec2::splat(15.0 * s),
                    );
                    let chk_resp = ui
                        .interact(
                            chk_rect.expand(4.0 * s),
                            ui.scope_id().with(("todo_chk", item.id, row_idx)),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let p = ui.painter();
                    if item.done {
                        p.circle_filled(chk_rect.center(), 6.8 * s, done_green);
                        let c = chk_rect.center();
                        let st = Stroke::new((1.6 * s).max(1.2), contrast_fg(done_green));
                        p.line_segment(
                            [
                                Pos2::new(c.x - 3.0 * s, c.y + 0.3 * s),
                                Pos2::new(c.x - 0.6 * s, c.y + 2.7 * s),
                            ],
                            st,
                        );
                        p.line_segment(
                            [
                                Pos2::new(c.x - 0.6 * s, c.y + 2.7 * s),
                                Pos2::new(c.x + 3.4 * s, c.y - 2.3 * s),
                            ],
                            st,
                        );
                    } else {
                        let fill_col = if hovered || chk_resp.hovered() {
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 64)
                        } else {
                            surface_tint(is_light, 28)
                        };
                        p.circle_filled(chk_rect.center(), 6.5 * s, fill_col);
                        if chk_resp.hovered() {
                            p.circle_filled(chk_rect.center(), 2.6 * s, accent);
                        }
                    }

                    // Delete button on the right.
                    let del_rect = Rect::from_center_size(
                        Pos2::new(card_rect.right() - 15.0 * s, card_rect.center().y),
                        Vec2::splat(18.0 * s),
                    );
                    let del_resp = ui
                        .interact(
                            del_rect.expand(2.0 * s),
                            ui.scope_id().with(("todo_del", item.id, row_idx)),
                            Sense::click(),
                        )
                        .on_hover_text("Remove task")
                        .on_hover_cursor(CursorIcon::PointingHand);
                    let del_bg = if del_resp.hovered() {
                        Color32::from_rgba_unmultiplied(236, 98, 102, 56)
                    } else {
                        surface_tint(is_light, 12)
                    };
                    let del_col = if del_resp.hovered() {
                        Color32::from_rgb(248, 148, 150)
                    } else {
                        muted
                    };
                    ui.painter()
                        .circle_filled(del_rect.center(), 8.5 * s, del_bg);
                    paint_icon(
                        ui.painter(),
                        del_rect.shrink(4.5 * s),
                        IconKind::Close,
                        del_col,
                    );

                    // Done status pill + truncated title text cleanly fitted between check & delete.
                    let pill_w = if item.done { 36.0 * s } else { 0.0 };
                    if item.done {
                        let badge_rect = Rect::from_center_size(
                            Pos2::new(del_rect.left() - 22.0 * s, card_rect.center().y),
                            Vec2::new(32.0 * s, 14.0 * s),
                        );
                        ui.painter().rect_filled(
                            badge_rect,
                            CornerRadius::same(6),
                            Color32::from_rgba_unmultiplied(
                                done_green.r(),
                                done_green.g(),
                                done_green.b(),
                                28,
                            ),
                        );
                        ui.painter().text(
                            badge_rect.center(),
                            Align2::CENTER_CENTER,
                            "DONE",
                            FontId::proportional(7.6 * s),
                            done_green,
                        );
                    }

                    let text_left = chk_rect.right() + 7.0 * s;
                    let text_right = (del_rect.left() - pill_w - 6.0 * s).max(text_left + 16.0);
                    let text_w = text_right - text_left;
                    let font = if item.done {
                        FontId::proportional(11.0 * s)
                    } else {
                        ui_bold_font(11.2 * s)
                    };
                    let t_col = if item.done { muted } else { text_col };
                    let shown = truncate_with_ellipsis(&item.text, |t| {
                        ui.painter()
                            .layout_no_wrap(t.to_owned(), font.clone(), t_col)
                            .size()
                            .x
                            <= text_w
                    });
                    let mut job = LayoutJob::default();
                    job.append(
                        &shown,
                        0.0,
                        TextFormat {
                            font_id: font,
                            color: t_col,
                            strikethrough: if item.done {
                                Stroke::new(1.0, muted)
                            } else {
                                Stroke::NONE
                            },
                            ..Default::default()
                        },
                    );
                    let gal = ui.painter().layout_job(job);
                    let gx = aligned_galley_x(text_left, text_w, gal.size().x, align);
                    let gy = card_rect.center().y - gal.size().y * 0.5;
                    ui.painter()
                        .with_clip_rect(Rect::from_min_max(
                            Pos2::new(text_left, card_rect.top()),
                            Pos2::new(text_right, card_rect.bottom()),
                        ))
                        .galley(Pos2::new(gx, gy), gal, Color32::TRANSPARENT);

                    if del_resp.clicked() {
                        remove_id = Some(item.id);
                    } else if chk_resp.clicked() || row_resp.clicked() {
                        toggle_id = Some(item.id);
                    }
                    ui.add_space(3.0 * s);
                }
            });

        if manage_req {
            self.open_settings(SettingsTab::Todo, ui.ctx());
        }
        if clear_done_req {
            self.todos.clear_done();
            dirty = true;
        }
        if let Some(id) = toggle_id {
            self.todos.toggle(id);
            dirty = true;
        }
        if let Some(id) = remove_id {
            self.todos.remove(id);
            dirty = true;
        }
        if dirty && let Err(err) = self.todos.save() {
            eprintln!("Failed to save todos: {err}");
        }
    }

    fn render_calendar_tab(&mut self, ui: &mut egui::Ui) {
        use chrono::TimeZone;

        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let s = self.config.scale;
        let now_utc = chrono::Utc::now().timestamp();
        let today = chrono::Local::now().date_naive();
        let (vy, vm) = self.calendar_view_ym;
        let (first_offset, days_in_month) = calendar_month_cells(vy, vm);

        let event_days: HashSet<u32> = self
            .calendar_events
            .iter()
            .filter_map(|ev| chrono::Local.timestamp_opt(ev.start_utc, 0).single())
            .filter_map(|dt| {
                let d = dt.date_naive();
                (d.year() == vy && d.month() == vm).then_some(d.day())
            })
            .collect();

        let avail_w = ui.available_width().max(260.0 * s);
        let avail_h = ui.available_height().max(118.0 * s);
        let gap = 10.0 * s;
        let cal_w = (avail_w * 0.45).clamp(156.0 * s, 198.0 * s);
        let right_w = (avail_w - cal_w - gap).max(120.0 * s);
        let card_bg = surface_tint(is_light, 12);
        let card_rad = CornerRadius::same((11.0 * s).round() as u8);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // Left Column: Interactive Month Calendar Component
            let (cal_rect, _) = ui.allocate_exact_size(Vec2::new(cal_w, avail_h), Sense::hover());
            ui.painter().rect_filled(cal_rect, card_rad, card_bg);
            let cal_inner = cal_rect.shrink2(Vec2::new(7.0 * s, 5.0 * s));

            let nav_h = 18.0 * s;
            let prev_rect = Rect::from_min_size(cal_inner.min, Vec2::new(18.0 * s, nav_h));
            let next_rect = Rect::from_min_size(
                Pos2::new(cal_inner.right() - 18.0 * s, cal_inner.top()),
                Vec2::new(18.0 * s, nav_h),
            );
            let prev_resp = ui
                .interact(prev_rect, ui.scope_id().with("cal_prev"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let next_resp = ui
                .interact(next_rect, ui.scope_id().with("cal_next"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            paint_icon(
                ui.painter(),
                prev_rect.shrink(3.5 * s),
                IconKind::ChevronLeft,
                if prev_resp.hovered() { text_col } else { muted },
            );
            paint_icon(
                ui.painter(),
                next_rect.shrink(3.5 * s),
                IconKind::ChevronRight,
                if next_resp.hovered() { text_col } else { muted },
            );

            let month_title = format!("{} {}", month_short_name(vm), vy);
            let title_rect = Rect::from_min_max(
                Pos2::new(prev_rect.right(), cal_inner.top()),
                Pos2::new(next_rect.left(), cal_inner.top() + nav_h),
            );
            let title_resp = ui
                .interact(title_rect, ui.scope_id().with("cal_today"), Sense::click())
                .on_hover_text("Jump to Today")
                .on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().text(
                title_rect.center(),
                Align2::CENTER_CENTER,
                month_title,
                ui_bold_font(10.2 * s),
                text_col,
            );

            if prev_resp.clicked() {
                self.calendar_view_ym = step_year_month(vy, vm, -1);
                self.calendar_selected_day = None;
            } else if next_resp.clicked() {
                self.calendar_view_ym = step_year_month(vy, vm, 1);
                self.calendar_selected_day = None;
            } else if title_resp.clicked() {
                self.calendar_view_ym = (today.year(), today.month());
                self.calendar_selected_day = Some((today.year(), today.month(), today.day()));
            }

            let wk_top = cal_inner.top() + nav_h + 2.0 * s;
            let wk_h = 12.0 * s;
            let cell_w = cal_inner.width() / 7.0;
            for (i, wk) in ["M", "T", "W", "T", "F", "S", "S"].iter().enumerate() {
                ui.painter().text(
                    Pos2::new(
                        cal_inner.left() + cell_w * (i as f32 + 0.5),
                        wk_top + wk_h * 0.5,
                    ),
                    Align2::CENTER_CENTER,
                    *wk,
                    ui_bold_font(7.8 * s),
                    muted,
                );
            }

            let grid_top = wk_top + wk_h + 2.0 * s;
            let row_h = ((cal_inner.bottom() - grid_top) / 6.0).clamp(11.0 * s, 19.0 * s);
            for day in 1..=days_in_month {
                let idx = first_offset + (day as usize - 1);
                let col = (idx % 7) as f32;
                let row = (idx / 7) as f32;
                if row >= 6.0 {
                    break;
                }
                let cell_rect = Rect::from_min_size(
                    Pos2::new(cal_inner.left() + col * cell_w, grid_top + row * row_h),
                    Vec2::new(cell_w, row_h),
                );
                let pill_sz = Vec2::new((cell_w - 2.0 * s).max(10.0), (row_h - 1.5 * s).max(10.0));
                let pill_rect = Rect::from_center_size(cell_rect.center(), pill_sz);
                let d_resp = ui
                    .interact(
                        cell_rect,
                        ui.scope_id().with(("cal_day", day)),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                let is_today = today.year() == vy && today.month() == vm && today.day() == day;
                let is_selected = self.calendar_selected_day == Some((vy, vm, day));
                let r_cr = CornerRadius::same((5.0 * s).round() as u8);
                if is_selected {
                    ui.painter().rect_filled(pill_rect, r_cr, accent);
                } else if is_today {
                    ui.painter().rect_filled(
                        pill_rect,
                        r_cr,
                        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 46),
                    );
                } else if d_resp.hovered() {
                    ui.painter()
                        .rect_filled(pill_rect, r_cr, surface_tint(is_light, 22));
                }
                let sel_fg = contrast_fg(accent);
                ui.painter().text(
                    pill_rect.center() - Vec2::new(0.0, 0.5 * s),
                    Align2::CENTER_CENTER,
                    day.to_string(),
                    if is_selected || is_today {
                        ui_bold_font(8.6 * s)
                    } else {
                        FontId::proportional(8.4 * s)
                    },
                    if is_selected {
                        sel_fg
                    } else if is_today {
                        accent
                    } else {
                        text_col
                    },
                );
                if event_days.contains(&day) {
                    ui.painter().circle_filled(
                        Pos2::new(pill_rect.center().x, pill_rect.bottom() - 2.0 * s),
                        1.4 * s,
                        if is_selected { sel_fg } else { accent },
                    );
                }
                if d_resp.clicked() {
                    let target = (vy, vm, day);
                    self.calendar_selected_day = if is_selected { None } else { Some(target) };
                }
            }

            // Right Column: Selected Day / Upcoming Events + Actions
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, avail_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    ui.horizontal(|ui| {
                        let right_title = if let Some((sy, sm, sd)) = self.calendar_selected_day {
                            if sy == vy && sm == vm {
                                format!("{} {sd}", month_short_name(sm))
                            } else {
                                "Selected Day".to_owned()
                            }
                        } else {
                            "Upcoming".to_owned()
                        };
                        ui.label(
                            RichText::new(right_title)
                                .font(ui_bold_font(10.5 * s))
                                .color(text_col),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0 * s;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Setup")
                                            .font(FontId::proportional(9.0 * s))
                                            .color(muted),
                                    )
                                    .fill(surface_tint(is_light, 14))
                                    .corner_radius(CornerRadius::same(7)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.open_settings(SettingsTab::Calendar, ui.ctx());
                            }
                            if !self.config.google_calendar_ics_url.is_empty()
                                && ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Sync")
                                                .font(FontId::proportional(9.0 * s))
                                                .color(text_col),
                                        )
                                        .fill(surface_tint(is_light, 18))
                                        .corner_radius(CornerRadius::same(7)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                            {
                                let _ =
                                    self.channels.calendar_cmd_tx.send(CalendarCommand::Refresh);
                            }
                        });
                    });
                    ui.add_space(4.0 * s);

                    let shown_events: Vec<&CalendarEvent> =
                        if let Some((sy, sm, sd)) = self.calendar_selected_day {
                            self.calendar_events
                                .iter()
                                .filter(|ev| {
                                    chrono::Local
                                        .timestamp_opt(ev.start_utc, 0)
                                        .single()
                                        .is_some_and(|dt| {
                                            let d = dt.date_naive();
                                            d.year() == sy && d.month() == sm && d.day() == sd
                                        })
                                })
                                .take(5)
                                .collect()
                        } else {
                            upcoming_events(&self.calendar_events, now_utc, 4)
                        };

                    if self.config.google_calendar_ics_url.is_empty() && shown_events.is_empty() {
                        ui.label(
                            RichText::new(
                                "Connect Google Calendar (.ics) in Setup to show live events.",
                            )
                            .font(FontId::proportional(10.0 * s))
                            .color(muted),
                        );
                    } else if shown_events.is_empty() {
                        ui.label(
                            RichText::new(if self.calendar_selected_day.is_some() {
                                "No events on this day."
                            } else {
                                "No upcoming events."
                            })
                            .font(FontId::proportional(10.0 * s))
                            .color(muted),
                        );
                    } else {
                        for ev in shown_events {
                            let row_w = ui.available_width();
                            let cd_w = 52.0 * s;
                            let left_w = (row_w - cd_w - 4.0 * s).max(70.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(row_w, 21.0 * s),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(left_w, 21.0 * s),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_clip_rect(ui.max_rect());
                                            ui.spacing_mut().item_spacing.x = 5.0 * s;
                                            ui.label(
                                                RichText::new(format_local_time(ev.start_utc))
                                                    .font(ui_bold_font(9.5 * s))
                                                    .color(accent),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&ev.summary)
                                                        .font(FontId::proportional(10.2 * s))
                                                        .color(text_col),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(cd_w, 21.0 * s),
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.set_clip_rect(ui.max_rect());
                                            ui.label(
                                                RichText::new(format_countdown(
                                                    ev.start_utc,
                                                    ev.end_utc,
                                                    now_utc,
                                                ))
                                                .font(FontId::proportional(9.0 * s))
                                                .color(muted),
                                            );
                                        },
                                    );
                                },
                            );
                        }
                    }
                },
            );
        });
    }
}

fn clock_display_parts(config: &Config) -> (String, Option<String>) {
    let (time_str, tz_label) = format_clock(
        chrono::Utc::now(),
        &config.clock_timezone,
        config.clock_24h,
        config.clock_show_seconds,
    );
    let show_tz = !config.clock_timezone.eq_ignore_ascii_case("local") && !tz_label.is_empty();
    (time_str, show_tz.then_some(tz_label))
}

fn stabilized_clock_measure_text(time_str: &str) -> String {
    let mut out: String = time_str
        .chars()
        .map(|c| if c.is_ascii_digit() { '8' } else { c })
        .collect();
    if out.ends_with(" AM") {
        let len = out.len();
        out.replace_range(len - 3.., " PM");
    }
    out
}

fn build_clock_layout_job(
    time_str: &str,
    tz_label: Option<&str>,
    time_col: Color32,
    muted_col: Color32,
    scale: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(
        time_str,
        0.0,
        TextFormat {
            font_id: ui_bold_font(12.5 * scale),
            color: time_col,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    if let Some(tz) = tz_label {
        job.append(
            &format!("  {tz}"),
            0.0,
            TextFormat {
                font_id: FontId::proportional(9.5 * scale),
                color: muted_col,
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
    }
    job
}

fn estimate_clock_pill_width(
    time_str: &str,
    tz_label: Option<&str>,
    scale: f32,
    with_mascot: bool,
) -> f32 {
    let lead_and_gap = if with_mascot {
        27.0 * scale
    } else {
        16.8 * scale
    };
    let time_w = (time_str.chars().count() as f32) * (7.6 * scale);
    let tz_w = tz_label
        .map(|tz| (2.0 + tz.chars().count() as f32) * (6.2 * scale))
        .unwrap_or(0.0);
    let chrome_and_pad = 26.0 + 16.0 * scale;
    (lead_and_gap + time_w + tz_w + chrome_and_pad)
        .ceil()
        .max(96.0 * scale)
}

fn estimate_pill_lyric_width(lyric: &str, scale: f32, has_translation: bool, floor: f32) -> f32 {
    let text_w = (lyric.chars().count() as f32) * 8.2;
    let chrome = 58.0 + if has_translation { 20.0 } else { 0.0 };
    (text_w + chrome).ceil().clamp(floor.max(180.0), 420.0) * scale
}

fn resolve_lyric_line_texts<'a>(
    text: &'a str,
    romaji: Option<&'a str>,
    translation: Option<&'a str>,
    mode: KaraokeLyricMode,
    show_romaji: bool,
    show_translate: bool,
) -> (&'a str, Option<&'a str>, Option<&'a str>) {
    let romaji_primary = mode == KaraokeLyricMode::Romaji && romaji.is_some();
    let translate_primary = mode == KaraokeLyricMode::Translate && translation.is_some();
    let primary = if romaji_primary {
        romaji.unwrap_or(text)
    } else if translate_primary {
        translation.unwrap_or(text)
    } else {
        text
    };
    let secondary_romaji = if romaji_primary || translate_primary {
        Some(text)
    } else if show_romaji {
        romaji
    } else {
        None
    };
    let secondary_trans = if !translate_primary && show_translate {
        translation
    } else {
        None
    };
    (primary, secondary_romaji, secondary_trans)
}

fn make_aligned_job(
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
    align: egui::Align,
) -> LayoutJob {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_width.max(40.0);
    job.halign = align;
    job
}

fn galley_draw_pos(rect: Rect, wrap_w: f32, galley: &egui::Galley, align: egui::Align) -> Pos2 {
    let desired_left = aligned_galley_x(rect.left(), wrap_w, galley.rect.width(), align);
    Pos2::new(
        desired_left - galley.rect.left(),
        rect.top() - galley.rect.top(),
    )
}

fn render_aligned_wrapped_text(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
    align: egui::Align,
) -> egui::Response {
    let wrap_w = max_width.max(40.0);
    let galley =
        ui.painter()
            .layout_job(make_aligned_job(text, font.clone(), color, wrap_w, align));
    let alloc_h = galley.size().y.max(font.size + 2.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(wrap_w, alloc_h), Sense::hover());
    if ui.is_rect_visible(rect) {
        let draw_pos = galley_draw_pos(rect, wrap_w, &galley, align);
        ui.painter()
            .with_clip_rect(ui.clip_rect())
            .galley(draw_pos, galley, Color32::TRANSPARENT);
    }
    resp
}

fn render_blurred_aligned_text(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    base_color: Color32,
    max_width: f32,
    align: egui::Align,
    opacity: f32,
) -> egui::Response {
    // Single crisp faded pass so adjacent lyric lines stay legible without horizontal ghosting.
    let wrap_w = max_width.max(40.0);
    let sharp_col = scale_color_alpha(base_color, opacity);
    let galley = ui.painter().layout_job(make_aligned_job(
        text,
        font.clone(),
        sharp_col,
        wrap_w,
        align,
    ));
    let alloc_h = galley.size().y.max(font.size + 2.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(wrap_w, alloc_h), Sense::hover());
    if ui.is_rect_visible(rect) {
        let draw_pos = galley_draw_pos(rect, wrap_w, &galley, align);
        ui.painter()
            .with_clip_rect(ui.clip_rect())
            .galley(draw_pos, galley, Color32::TRANSPARENT);
    }
    resp
}

fn is_light_rgb(rgb: [u8; 3]) -> bool {
    let lum = 0.299 * f32::from(rgb[0]) + 0.587 * f32::from(rgb[1]) + 0.114 * f32::from(rgb[2]);
    lum >= 145.0
}

fn is_light_color(c: Color32) -> bool {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    is_light_rgb([r, g, b])
}

fn contrast_fg(bg: Color32) -> Color32 {
    if is_light_color(bg) {
        Color32::from_rgb(16, 18, 26)
    } else {
        Color32::WHITE
    }
}

fn surface_tint(is_light: bool, alpha: u8) -> Color32 {
    if is_light {
        Color32::from_rgba_unmultiplied(18, 24, 38, alpha.saturating_add(4))
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
    }
}

fn apply_overlay_visuals(ui: &mut egui::Ui, is_light: bool, accent: [u8; 3], text_col: Color32) {
    let mut visuals = if is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    let accent_col = Color32::from_rgb(accent[0], accent[1], accent[2]);
    visuals.override_text_color = Some(text_col);
    visuals.window_stroke = Stroke::NONE;
    visuals.selection.bg_fill =
        Color32::from_rgba_unmultiplied(accent[0], accent[1], accent[2], 70);
    visuals.selection.stroke = Stroke::NONE;
    visuals.hyperlink_color = accent_col;
    visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.open.bg_stroke = Stroke::NONE;
    let tint = surface_tint(is_light, 16);
    let hover = surface_tint(is_light, 28);
    visuals.widgets.inactive.bg_fill = tint;
    visuals.widgets.inactive.weak_bg_fill = tint;
    visuals.widgets.hovered.bg_fill = hover;
    visuals.widgets.hovered.weak_bg_fill = hover;
    visuals.widgets.active.bg_fill = hover;
    visuals.widgets.active.weak_bg_fill = hover;
    ui.ctx().set_visuals(visuals);
}

#[derive(Clone, Copy, Debug)]
struct KaraokePaintStyle {
    anim: KaraokeAnimation,
    time_secs: f32,
    accent: Color32,
    scale: f32,
}

impl Default for KaraokePaintStyle {
    fn default() -> Self {
        Self {
            anim: KaraokeAnimation::Classic,
            time_secs: 0.0,
            accent: Color32::from_rgb(110, 195, 255),
            scale: 1.0,
        }
    }
}

fn hue_rgb(hue_turns: f32, sat: f32, val: f32) -> [u8; 3] {
    let h = hue_turns.rem_euclid(1.0) * 6.0;
    let i = h.floor() as u8;
    let f = h - h.floor();
    let p = val * (1.0 - sat);
    let q = val * (1.0 - f * sat);
    let t = val * (1.0 - (1.0 - f) * sat);
    let (r, g, b) = match i % 6 {
        0 => (val, t, p),
        1 => (q, val, p),
        2 => (p, val, t),
        3 => (p, q, val),
        4 => (t, p, val),
        _ => (val, p, q),
    };
    [
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [
        lerp_u8(a[0], b[0], t),
        lerp_u8(a[1], b[1], t),
        lerp_u8(a[2], b[2], t),
    ]
}

fn karaoke_halo_galley(
    src: &Arc<egui::Galley>,
    halo_col: Color32,
    offset: Vec2,
) -> Arc<egui::Galley> {
    let mut g = src.clone();
    let gm = Arc::make_mut(&mut g);
    for placed in &mut gm.rows {
        let row = Arc::make_mut(&mut placed.row);
        let range = row.visuals.glyph_vertex_range.clone();
        row.visuals.mesh_bounds = row.visuals.mesh_bounds.translate(offset).expand(2.0);
        for (vi, v) in row.visuals.mesh.vertices.iter_mut().enumerate() {
            if range.contains(&vi) {
                v.pos += offset;
                let a = ((f32::from(v.color.a()) / 255.0) * f32::from(halo_col.a()))
                    .round()
                    .clamp(0.0, 255.0) as u8;
                v.color =
                    Color32::from_rgba_unmultiplied(halo_col.r(), halo_col.g(), halo_col.b(), a);
            }
        }
    }
    g
}

fn apply_karaoke_galley_fx(
    lit_galley: &mut Arc<egui::Galley>,
    dim_galley: Option<&mut Arc<egui::Galley>>,
    style: KaraokePaintStyle,
    lit_base: Color32,
    progress: f32,
) -> Option<Arc<egui::Galley>> {
    if style.anim == KaraokeAnimation::Classic {
        return None;
    }
    let t = style.time_secs;
    let s = style.scale.max(0.6);
    let dark_bg = is_light_color(lit_base);
    let mut glyph_ordinal = 0usize;
    let total_glyphs: usize = lit_galley
        .rows
        .iter()
        .map(|r| {
            r.row
                .glyphs
                .iter()
                .filter(|g| !g.chr.is_whitespace())
                .count()
        })
        .sum::<usize>()
        .max(1);

    // Collect geometric displacement per (row_idx, vtx_idx) so dim_galley tracks lit_galley identically.
    let mut dim_mut = dim_galley;
    let gm_lit = Arc::make_mut(lit_galley);
    let row_count = gm_lit.rows.len();

    for row_idx in 0..row_count {
        let placed_lit = &mut gm_lit.rows[row_idx];
        let row_lit = Arc::make_mut(&mut placed_lit.row);
        let v_range = row_lit.visuals.glyph_vertex_range.clone();
        let glyphs_len = row_lit.glyphs.len();
        row_lit.visuals.mesh_bounds = row_lit.visuals.mesh_bounds.expand(5.0 * s);

        let mut offsets: Vec<(usize, usize, Vec2)> = Vec::with_capacity(glyphs_len);

        for gi in 0..glyphs_len {
            let glyph = row_lit.glyphs[gi];
            let v_start = (glyph.first_vertex as usize).clamp(v_range.start, v_range.end);
            let v_end = row_lit
                .glyphs
                .get(gi + 1)
                .map(|g| g.first_vertex as usize)
                .unwrap_or(v_range.end)
                .clamp(v_start, v_range.end);
            if v_start >= v_end {
                continue;
            }
            let gf = glyph_ordinal as f32;
            let frac = gf / total_glyphs as f32;
            glyph_ordinal += 1;

            let (dx, dy, col_opt) = match style.anim {
                KaraokeAnimation::Classic => (0.0, 0.0, None),
                KaraokeAnimation::NeonPulse => {
                    let pulse = 0.5 + 0.5 * (t * 4.4 - gf * 0.18).sin();
                    let base = [lit_base.r(), lit_base.g(), lit_base.b()];
                    let acc = [style.accent.r(), style.accent.g(), style.accent.b()];
                    let target = lerp_rgb(base, acc, 0.35 + 0.45 * pulse);
                    (0.0, 0.0, Some((target, 255)))
                }
                KaraokeAnimation::Rainbow => {
                    let sat = if dark_bg { 0.78 } else { 0.88 };
                    let val = if dark_bg { 1.0 } else { 0.72 };
                    let rgb = hue_rgb(gf * 0.065 - t * 0.55, sat, val);
                    (0.0, 0.0, Some((rgb, 255)))
                }
                KaraokeAnimation::Bounce => {
                    let cursor = progress.clamp(0.0, 1.0);
                    let dist = (frac - cursor).abs();
                    let crest = (1.0 - (dist * 5.2).clamp(0.0, 1.0)).powi(2);
                    let beat = (t * 6.5 - gf * 0.42).sin().max(0.0).powi(2) * 0.45;
                    let lift = -(crest * 3.4 + beat * 1.8) * s;
                    (0.0, lift, None)
                }
                KaraokeAnimation::Wave => {
                    let wy = (t * 4.6 + gf * 0.55).sin() * 2.3 * s;
                    let mix = 0.5 + 0.5 * (t * 3.2 - gf * 0.35).cos();
                    let base = [lit_base.r(), lit_base.g(), lit_base.b()];
                    let acc = [style.accent.r(), style.accent.g(), style.accent.b()];
                    (0.0, wy, Some((lerp_rgb(base, acc, mix * 0.45), 255)))
                }
                KaraokeAnimation::Shake => {
                    let active_band = 1.0 - ((frac - progress).abs() * 4.0).clamp(0.0, 1.0);
                    let amp = (0.45 + active_band * 0.95) * s;
                    let sx = (t * 29.0 + gf * 1.73).sin() * amp;
                    let sy = (t * 34.0 + gf * 2.41).cos() * amp;
                    (sx, sy, None)
                }
                KaraokeAnimation::Fire => {
                    let flicker = 0.5 + 0.5 * (t * 8.5 + gf * 0.85).sin();
                    let ember = if dark_bg {
                        lerp_rgb([255, 92, 42], [255, 224, 112], flicker)
                    } else {
                        lerp_rgb([188, 42, 16], [230, 118, 22], flicker)
                    };
                    let heat_dy = -((t * 10.0 + gf * 1.1).sin().max(0.0)) * 1.4 * s;
                    (0.0, heat_dy, Some((ember, 255)))
                }
                KaraokeAnimation::Ice => {
                    let frost = 0.5 + 0.5 * (t * 3.6 - gf * 0.48).cos();
                    let rgb = if dark_bg {
                        lerp_rgb([116, 208, 255], [238, 252, 255], frost)
                    } else {
                        lerp_rgb([28, 108, 178], [74, 166, 226], frost)
                    };
                    (0.0, 0.0, Some((rgb, 255)))
                }
                KaraokeAnimation::Gold => {
                    let sparkle_wave = ((gf * 0.14 - t * 0.95).rem_euclid(1.0) - 0.5).abs() * 2.0;
                    let glints = (1.0 - sparkle_wave).powi(3);
                    let rgb = if dark_bg {
                        lerp_rgb([245, 182, 54], [255, 248, 212], glints)
                    } else {
                        lerp_rgb([162, 108, 14], [218, 152, 24], glints)
                    };
                    (0.0, -glints * 1.2 * s, Some((rgb, 255)))
                }
                KaraokeAnimation::Ghost => {
                    let drift = (t * 2.4 + gf * 0.42).sin() * 1.8 * s;
                    let fade = (0.72 + 0.28 * (t * 3.0 - gf * 0.35).cos()).clamp(0.60, 1.0);
                    let base = [lit_base.r(), lit_base.g(), lit_base.b()];
                    let target = if dark_bg {
                        lerp_rgb(base, [205, 224, 255], 0.30)
                    } else {
                        lerp_rgb(base, [96, 108, 138], 0.30)
                    };
                    (0.0, drift, Some((target, (fade * 255.0).round() as u8)))
                }
            };

            let off = Vec2::new(dx, dy);
            if off != Vec2::ZERO {
                offsets.push((v_start, v_end, off));
            }
            for v in &mut row_lit.visuals.mesh.vertices[v_start..v_end] {
                v.pos += off;
                if !glyph.is_color
                    && let Some((rgb, mul_a)) = col_opt
                {
                    let a = ((f32::from(v.color.a()) / 255.0) * f32::from(mul_a))
                        .round()
                        .clamp(0.0, 255.0) as u8;
                    v.color = Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a);
                }
            }
        }

        if !offsets.is_empty()
            && let Some(dm) = dim_mut.as_deref_mut()
            && let Some(placed_dim) = Arc::make_mut(dm).rows.get_mut(row_idx)
        {
            let row_dim = Arc::make_mut(&mut placed_dim.row);
            row_dim.visuals.mesh_bounds = row_dim.visuals.mesh_bounds.expand(5.0 * s);
            let max_v = row_dim.visuals.mesh.vertices.len();
            for (v_start, v_end, off) in offsets {
                let s_idx = v_start.min(max_v);
                let e_idx = v_end.min(max_v);
                for v in &mut row_dim.visuals.mesh.vertices[s_idx..e_idx] {
                    v.pos += off;
                }
            }
        }
    }

    match style.anim {
        KaraokeAnimation::NeonPulse => {
            let pulse = 0.5 + 0.5 * (t * 4.4).sin();
            let halo_a = (62.0 + 44.0 * pulse).round() as u8;
            let acc = style.accent;
            Some(karaoke_halo_galley(
                lit_galley,
                Color32::from_rgba_unmultiplied(acc.r(), acc.g(), acc.b(), halo_a),
                Vec2::ZERO,
            ))
        }
        KaraokeAnimation::Ghost => {
            let trail = Color32::from_rgba_unmultiplied(
                lit_base.r(),
                lit_base.g(),
                lit_base.b(),
                if dark_bg { 48 } else { 34 },
            );
            Some(karaoke_halo_galley(
                lit_galley,
                trail,
                Vec2::new(-1.8 * s, 0.8 * s),
            ))
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_wrapped_karaoke(
    ui: &mut egui::Ui,
    text: &str,
    progress: f32,
    font: FontId,
    lit_color: Color32,
    dim_color: Color32,
    max_width: f32,
    align: egui::Align,
    karaoke: KaraokePaintStyle,
) -> egui::Response {
    let wrap_w = max_width.max(40.0);
    let mut dim_galley = ui.painter().layout_job(make_aligned_job(
        text,
        font.clone(),
        dim_color,
        wrap_w,
        align,
    ));
    let mut lit_galley = ui
        .painter()
        .layout_job(make_aligned_job(text, font, lit_color, wrap_w, align));
    let alloc_h = dim_galley.size().y.max(1.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(wrap_w, alloc_h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let halo_galley = apply_karaoke_galley_fx(
        &mut lit_galley,
        Some(&mut dim_galley),
        karaoke,
        lit_color,
        progress,
    );
    let draw_pos = galley_draw_pos(rect, wrap_w, &dim_galley, align);
    let pad_y = if karaoke.anim == KaraokeAnimation::Classic {
        2.0
    } else {
        5.0 * karaoke.scale.max(0.8)
    };
    let clip = ui.clip_rect().expand2(Vec2::new(3.0, pad_y));
    let p = progress.clamp(0.0, 1.0);

    if p <= 0.001 {
        ui.painter()
            .with_clip_rect(clip)
            .galley(draw_pos, dim_galley, Color32::TRANSPARENT);
        return resp;
    }
    if p >= 0.999 {
        let clipped = ui.painter().with_clip_rect(clip);
        if let Some(halo) = halo_galley {
            clipped.galley(draw_pos, halo, Color32::TRANSPARENT);
        }
        clipped.galley(draw_pos, lit_galley, Color32::TRANSPARENT);
        return resp;
    }

    let row_count = dim_galley.rows.len();
    let total_w: f32 = dim_galley.rows.iter().map(|r| r.rect().width()).sum();
    let mut rem = total_w * p;

    for (idx, placed) in dim_galley.rows.iter().enumerate() {
        let rr = placed.rect().translate(draw_pos.to_vec2());
        let band_top = if idx == 0 {
            rect.top().min(rr.top()) - pad_y
        } else {
            let prev_rr = dim_galley.rows[idx - 1]
                .rect()
                .translate(draw_pos.to_vec2());
            (prev_rr.bottom() + rr.top()) * 0.5
        };
        let band_bot = if idx + 1 >= row_count {
            rect.bottom().max(rr.bottom()) + pad_y
        } else {
            let next_rr = dim_galley.rows[idx + 1]
                .rect()
                .translate(draw_pos.to_vec2());
            (rr.bottom() + next_rr.top()) * 0.5
        };

        let rw = rr.width().max(0.0);
        let lit_w = rem.clamp(0.0, rw);
        rem = (rem - rw).max(0.0);

        if lit_w <= 0.5 {
            let dim_band = Rect::from_min_max(
                Pos2::new(rect.left().min(rr.left()) - 3.0, band_top),
                Pos2::new(rect.right().max(rr.right()) + 3.0, band_bot),
            )
            .intersect(clip);
            if dim_band.width() > 0.0 && dim_band.height() > 0.0 {
                ui.painter().with_clip_rect(dim_band).galley(
                    draw_pos,
                    dim_galley.clone(),
                    Color32::TRANSPARENT,
                );
            }
        } else if lit_w >= rw - 0.5 {
            let lit_band = Rect::from_min_max(
                Pos2::new(rect.left().min(rr.left()) - 3.0, band_top),
                Pos2::new(rect.right().max(rr.right()) + 3.0, band_bot),
            )
            .intersect(clip);
            if lit_band.width() > 0.0 && lit_band.height() > 0.0 {
                let cp = ui.painter().with_clip_rect(lit_band);
                if let Some(halo) = &halo_galley {
                    cp.galley(draw_pos, halo.clone(), Color32::TRANSPARENT);
                }
                cp.galley(draw_pos, lit_galley.clone(), Color32::TRANSPARENT);
            }
        } else {
            // Mutually exclusive split on the active row prevents alpha double-blending on edges.
            let split_x = rr.left() + lit_w;
            let lit_band = Rect::from_min_max(
                Pos2::new(rect.left().min(rr.left()) - 3.0, band_top),
                Pos2::new(split_x, band_bot),
            )
            .intersect(clip);
            if lit_band.width() > 0.0 && lit_band.height() > 0.0 {
                let cp = ui.painter().with_clip_rect(lit_band);
                if let Some(halo) = &halo_galley {
                    cp.galley(draw_pos, halo.clone(), Color32::TRANSPARENT);
                }
                cp.galley(draw_pos, lit_galley.clone(), Color32::TRANSPARENT);
            }
            let dim_band = Rect::from_min_max(
                Pos2::new(split_x, band_top),
                Pos2::new(rect.right().max(rr.right()) + 3.0, band_bot),
            )
            .intersect(clip);
            if dim_band.width() > 0.0 && dim_band.height() > 0.0 {
                ui.painter().with_clip_rect(dim_band).galley(
                    draw_pos,
                    dim_galley.clone(),
                    Color32::TRANSPARENT,
                );
            }
        }
    }
    resp
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    ((a as f32) + ((b as f32) - (a as f32)) * t).round() as u8
}

/// Pull loud album/accent colors toward a neutral slate and cap brightness so the
/// gradient wash stays comfortable to look at behind white text.
fn soft_accent_rgb(rgb: [u8; 3]) -> [u8; 3] {
    const NEUTRAL: [u8; 3] = [126, 132, 146];
    [
        lerp_u8(rgb[0], NEUTRAL[0], 0.30).min(190),
        lerp_u8(rgb[1], NEUTRAL[1], 0.30).min(190),
        lerp_u8(rgb[2], NEUTRAL[2], 0.30).min(190),
    ]
}

fn egui_align(align: TextAlign) -> egui::Align {
    match align {
        TextAlign::Left => egui::Align::LEFT,
        TextAlign::Center => egui::Align::Center,
        TextAlign::Right => egui::Align::RIGHT,
    }
}

fn quantize_channel(value: u8) -> u8 {
    (value / 8).saturating_mul(8)
}

/// Quantize animated colors so a notch spring does not re-upload the gradient texture every frame.
fn gradient_cache_key(
    base_bg: [u8; 4],
    accent: [u8; 3],
    pill_mode: bool,
) -> ([u8; 4], [u8; 3], bool) {
    (
        base_bg.map(quantize_channel),
        accent.map(quantize_channel),
        pill_mode,
    )
}

/// X position of a manually painted galley inside a column, clamped when it is wider than the column.
fn aligned_galley_x(origin: f32, available: f32, content: f32, align: egui::Align) -> f32 {
    origin + (available - content).max(0.0) * align.to_factor()
}

fn retain_recent_alerts(alerts: &mut HashSet<(String, i64)>, now_utc: i64) {
    let cutoff = now_utc - ALERT_RETENTION_SECS;
    alerts.retain(|(_, start_utc)| *start_utc >= cutoff);
}

/// Underdamped harmonic spring step (macOS/iOS Dynamic Island style bounce) with sub-stepping.
fn step_spring(pos: f32, vel: f32, target: f32, omega: f32, zeta: f32, dt: f32) -> (f32, f32) {
    const SUBSTEPS: usize = 4;
    let sub_dt = (dt / SUBSTEPS as f32).clamp(0.0, 0.02);
    let stiffness = omega * omega;
    let damping = 2.0 * zeta * omega;
    let mut p = pos;
    let mut v = vel;
    for _ in 0..SUBSTEPS {
        let accel = stiffness * (target - p) - damping * v;
        v += accel * sub_dt;
        p += v * sub_dt;
    }
    (p, v)
}

fn build_vertical_gradient_pixels(
    base_bg: [u8; 4],
    bottom_rgb: [u8; 3],
    start_norm: f32,
    max_strength: f32,
) -> Vec<Color32> {
    const H: usize = 64;
    let span = (1.0 - start_norm).max(0.01);
    let mut pixels = Vec::with_capacity(H);
    for y in 0..H {
        let norm = y as f32 / (H - 1) as f32;
        let t = ((norm - start_norm) / span).clamp(0.0, 1.0);
        let ease = t * t * (3.0 - 2.0 * t) * max_strength;
        let r = lerp_u8(base_bg[0], bottom_rgb[0], ease);
        let g = lerp_u8(base_bg[1], bottom_rgb[1], ease);
        let b = lerp_u8(base_bg[2], bottom_rgb[2], ease);
        pixels.push(Color32::from_rgba_unmultiplied(r, g, b, base_bg[3]));
    }
    pixels
}

struct SurfaceStyle<'a> {
    ear_w: f32,
    top_radius: u8,
    bot_radius: u8,
    fill: Color32,
    grad_tex: Option<&'a TextureHandle>,
    grain_tex: Option<&'a TextureHandle>,
    accent: Color32,
    material: BackgroundMaterial,
    gooey_t: Option<f32>,
    gooey_idle_w: f32,
    scale: f32,
}

fn material_surface_colors(
    base: Color32,
    accent: Color32,
    material: BackgroundMaterial,
    docked: bool,
) -> (Color32, u8) {
    let [br, bg, bb, ba] = base.to_srgba_unmultiplied();
    let [ar, ag, ab, _] = accent.to_srgba_unmultiplied();
    let a = f32::from(ba);
    let light_base = is_light_rgb([br, bg, bb]);
    // Keep the user's configured unmultiplied RGB hue intact across all materials & docked notch mode;
    // modulate opacity cleanly and apply only a subtle 4-8% frost/accent tint with zero border.
    match material {
        BackgroundMaterial::Solid => (base, 0),
        BackgroundMaterial::Acrylic => {
            let mul = if docked { 0.94 } else { 0.90 };
            let out_a = (a * mul).round().clamp(0.0, 248.0) as u8;
            let tinted = Color32::from_rgba_unmultiplied(
                lerp_u8(br, ar, 0.05),
                lerp_u8(bg, ag, 0.05),
                lerp_u8(bb, ab, 0.05),
                out_a,
            );
            (tinted, 0)
        }
        BackgroundMaterial::FrostedGlass => {
            let mul = if docked { 0.92 } else { 0.88 };
            let out_a = (a * mul).round().clamp(0.0, 244.0) as u8;
            let frost = if light_base {
                [248, 250, 255]
            } else {
                [218, 228, 244]
            };
            let tinted = Color32::from_rgba_unmultiplied(
                lerp_u8(br, frost[0], if light_base { 0.10 } else { 0.04 }),
                lerp_u8(bg, frost[1], if light_base { 0.10 } else { 0.04 }),
                lerp_u8(bb, frost[2], if light_base { 0.10 } else { 0.05 }),
                out_a,
            );
            (tinted, 0)
        }
        BackgroundMaterial::LiquidGlass => {
            let mul = if docked { 0.92 } else { 0.86 };
            let out_a = (a * mul).round().clamp(0.0, 242.0) as u8;
            let tinted = Color32::from_rgba_unmultiplied(
                lerp_u8(br, ar, 0.05),
                lerp_u8(bg, ag, 0.05),
                lerp_u8(bb, ab.max(42), 0.08),
                out_a,
            );
            (tinted, 0)
        }
        BackgroundMaterial::Glassmorphism => {
            let mul = if docked { 0.94 } else { 0.90 };
            let out_a = (a * mul).round().clamp(0.0, 246.0) as u8;
            let tinted = Color32::from_rgba_unmultiplied(
                lerp_u8(br, ar, 0.04),
                lerp_u8(bg, ag, 0.04),
                lerp_u8(bb, ab, 0.06),
                out_a,
            );
            (tinted, 0)
        }
    }
}

fn paint_material_surface_fx(
    painter: &egui::Painter,
    body_rect: Rect,
    body_corners: CornerRadius,
    grain_tex: Option<&TextureHandle>,
    fill: Color32,
    accent: Color32,
    material: BackgroundMaterial,
) {
    if body_rect.width() <= 2.0 || body_rect.height() <= 2.0 {
        return;
    }
    let light_bg = is_light_color(fill);
    let mist = |alpha: u8| {
        if light_bg {
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
        } else {
            Color32::from_rgba_unmultiplied(240, 244, 255, alpha / 2)
        }
    };
    match material {
        BackgroundMaterial::Solid => {}
        BackgroundMaterial::Acrylic => {
            if let Some(grain) = grain_tex {
                let u_rep = (body_rect.width() / 32.0).max(1.0);
                let v_rep = (body_rect.height() / 32.0).max(1.0);
                let shape = RectShape::filled(
                    body_rect,
                    body_corners,
                    Color32::from_rgba_unmultiplied(255, 255, 255, if light_bg { 26 } else { 14 }),
                )
                .with_texture(
                    grain.id(),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(u_rep, v_rep)),
                );
                painter.add(shape);
            }
        }
        BackgroundMaterial::FrostedGlass => {
            let clipped = painter.with_clip_rect(body_rect);
            let top_mist = Rect::from_min_max(
                body_rect.min,
                Pos2::new(body_rect.max.x, body_rect.min.y + body_rect.height() * 0.34),
            );
            clipped.rect_filled(top_mist, body_corners, mist(18));
        }
        BackgroundMaterial::LiquidGlass => {
            let clipped = painter.with_clip_rect(body_rect);
            let sheen_h = (body_rect.height() * 0.24).clamp(4.0, 28.0);
            let top_sheen = Rect::from_min_max(
                Pos2::new(body_rect.left() + 2.0, body_rect.top() + 1.0),
                Pos2::new(body_rect.right() - 2.0, body_rect.top() + sheen_h),
            );
            let sheen_r = CornerRadius {
                nw: body_corners.nw,
                ne: body_corners.ne,
                sw: (sheen_h * 0.4).min(12.0) as u8,
                se: (sheen_h * 0.4).min(12.0) as u8,
            };
            clipped.rect_filled(top_sheen, sheen_r, mist(22));
            let caustic_w = (body_rect.width() * 0.56).max(16.0);
            let caustic_cx = body_rect.left() + body_rect.width() * 0.36;
            clipped.rect_filled(
                Rect::from_min_max(
                    Pos2::new(caustic_cx - caustic_w * 0.5, body_rect.top() + 1.0),
                    Pos2::new(caustic_cx + caustic_w * 0.5, body_rect.top() + 2.8),
                ),
                CornerRadius::same(2),
                mist(64),
            );
            clipped.rect_filled(
                Rect::from_min_max(
                    Pos2::new(body_rect.left() + 8.0, body_rect.bottom() - 3.0),
                    Pos2::new(body_rect.right() - 8.0, body_rect.bottom() - 1.0),
                ),
                CornerRadius::same(2),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38),
            );
        }
        BackgroundMaterial::Glassmorphism => {
            let clipped = painter.with_clip_rect(body_rect);
            clipped.circle_filled(
                Pos2::new(
                    body_rect.left() + body_rect.width() * 0.16,
                    body_rect.top() + body_rect.height() * 0.22,
                ),
                (body_rect.height() * 0.65).max(20.0),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 24),
            );
            clipped.circle_filled(
                Pos2::new(
                    body_rect.right() - body_rect.width() * 0.14,
                    body_rect.bottom() - body_rect.height() * 0.18,
                ),
                (body_rect.height() * 0.60).max(18.0),
                Color32::from_rgba_unmultiplied(110, 175, 255, 20),
            );
            let spec_h = (body_rect.height() * 0.20).clamp(3.0, 20.0);
            clipped.rect_filled(
                Rect::from_min_max(
                    Pos2::new(body_rect.left() + 4.0, body_rect.top() + 1.0),
                    Pos2::new(body_rect.right() - 4.0, body_rect.top() + spec_h),
                ),
                CornerRadius::same(4),
                mist(20),
            );
        }
    }
}

#[derive(Clone, Copy)]
struct NotchSliceRow {
    y: f32,
    x_left: f32,
    x_right: f32,
    n_left: Vec2,
    n_right: Vec2,
}

fn build_notch_surface_mesh(
    rect: Rect,
    ear_w: f32,
    bot_radius: u8,
    fill: Color32,
    grad_tex_id: Option<TextureId>,
) -> Mesh {
    let tex_uv = grad_tex_id.map(|id| (id, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))));
    build_notch_surface_mesh_uv(rect, ear_w, bot_radius, fill, tex_uv)
}

fn build_notch_surface_mesh_uv(
    rect: Rect,
    ear_w: f32,
    bot_radius: u8,
    fill: Color32,
    tex_uv: Option<(TextureId, Rect)>,
) -> Mesh {
    let top_y = if cfg!(windows) {
        rect.top() - 1.0
    } else {
        rect.top()
    };
    // Leave 0.5px inside rect.bottom() for anti-aliasing fringe so GL viewport never clips it.
    let bottom_y = (rect.bottom() - 0.5).max(top_y + 1.0);
    let total_h = (bottom_y - top_y).max(1.0);
    let total_w = rect.width().max(1.0);
    let ear_r = ear_w
        .min(total_h * 0.45)
        .min((rect.width() * 0.25).max(0.0));
    let body_left = rect.left() + ear_w;
    let body_right = (rect.right() - ear_w).max(body_left + 1.0);
    let body_w = (body_right - body_left).max(1.0);
    let bot_r = (bot_radius as f32)
        .min((total_h - ear_r).max(0.0))
        .min(body_w * 0.5)
        .max(0.0);
    let feather = 0.75f32.min(ear_r * 0.5).max(0.0);

    const EAR_SEGS: usize = 16;
    const BOT_SEGS: usize = 16;
    let mut rows = Vec::with_capacity(EAR_SEGS + BOT_SEGS + 3);

    for i in 0..=EAR_SEGS {
        let t = i as f32 / EAR_SEGS as f32;
        let angle = -FRAC_PI_2 + FRAC_PI_2 * t;
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let y = top_y + ear_r * (1.0 + sin_a);
        let dx = ear_r * (1.0 - cos_a);
        rows.push(NotchSliceRow {
            y,
            x_left: body_left - dx,
            x_right: body_right + dx,
            n_left: Vec2::new(-cos_a, -sin_a),
            n_right: Vec2::new(cos_a, -sin_a),
        });
    }

    let straight_bottom_y = (bottom_y - bot_r).max(top_y + ear_r);
    if straight_bottom_y > top_y + ear_r + 0.25 {
        rows.push(NotchSliceRow {
            y: straight_bottom_y,
            x_left: body_left,
            x_right: body_right,
            n_left: Vec2::new(-1.0, 0.0),
            n_right: Vec2::new(1.0, 0.0),
        });
    }

    if bot_r > 0.5 {
        for i in 1..=BOT_SEGS {
            let t = i as f32 / BOT_SEGS as f32;
            let angle = FRAC_PI_2 * t;
            let cos_a = angle.cos();
            let sin_a = angle.sin();
            let y = straight_bottom_y + bot_r * sin_a;
            let inset = bot_r * (1.0 - cos_a);
            rows.push(NotchSliceRow {
                y,
                x_left: body_left + inset,
                x_right: body_right - inset,
                n_left: Vec2::new(-cos_a, sin_a),
                n_right: Vec2::new(cos_a, sin_a),
            });
        }
    }

    let (mut mesh, inner_color) = if let Some((tex_id, _)) = tex_uv {
        let col = if fill == Color32::WHITE {
            Color32::WHITE
        } else {
            fill
        };
        (Mesh::with_texture(tex_id), col)
    } else {
        (Mesh::default(), fill)
    };
    let uv_for_pos = |pos: Pos2| -> Pos2 {
        if let Some((_, uv_rect)) = tex_uv {
            let nx = ((pos.x - rect.left()) / total_w).clamp(0.0, 1.0);
            let ny = ((pos.y - top_y) / total_h).clamp(0.0, 1.0);
            Pos2::new(
                uv_rect.left() + uv_rect.width() * nx,
                uv_rect.top() + uv_rect.height() * ny,
            )
        } else {
            WHITE_UV
        }
    };

    for row in &rows {
        let p_li = Pos2::new(row.x_left, row.y);
        let p_ri = Pos2::new(row.x_right, row.y);
        let p_lo = Pos2::new(
            (row.x_left + feather * row.n_left.x).clamp(rect.left(), rect.right()),
            (row.y + feather * row.n_left.y).clamp(top_y, rect.bottom()),
        );
        let p_ro = Pos2::new(
            (row.x_right + feather * row.n_right.x).clamp(rect.left(), rect.right()),
            (row.y + feather * row.n_right.y).clamp(top_y, rect.bottom()),
        );
        let uv_li = uv_for_pos(p_li);
        let uv_ri = uv_for_pos(p_ri);
        let uv_lo = uv_for_pos(p_lo);
        let uv_ro = uv_for_pos(p_ro);

        mesh.vertices.push(Vertex {
            pos: p_lo,
            uv: uv_lo,
            color: Color32::TRANSPARENT,
        });
        mesh.vertices.push(Vertex {
            pos: p_li,
            uv: uv_li,
            color: inner_color,
        });
        mesh.vertices.push(Vertex {
            pos: p_ri,
            uv: uv_ri,
            color: inner_color,
        });
        mesh.vertices.push(Vertex {
            pos: p_ro,
            uv: uv_ro,
            color: Color32::TRANSPARENT,
        });
    }

    for k in 0..rows.len().saturating_sub(1) {
        let b0 = (k * 4) as u32;
        let b1 = ((k + 1) * 4) as u32;
        let (lo0, li0, ri0, ro0) = (b0, b0 + 1, b0 + 2, b0 + 3);
        let (lo1, li1, ri1, ro1) = (b1, b1 + 1, b1 + 2, b1 + 3);

        // Interior fill
        mesh.add_triangle(li0, ri0, ri1);
        mesh.add_triangle(li0, ri1, li1);

        // Left anti-aliasing fringe
        mesh.add_triangle(lo0, li0, li1);
        mesh.add_triangle(lo0, li1, lo1);

        // Right anti-aliasing fringe
        mesh.add_triangle(ri0, ro0, ro1);
        mesh.add_triangle(ri0, ro1, ri1);
    }

    if let Some(last) = rows.last() {
        let last_base = ((rows.len() - 1) * 4) as u32;
        let li_last = last_base + 1;
        let ri_last = last_base + 2;
        let bot_y_outer = (last.y + feather).min(rect.bottom());
        let p_bl = Pos2::new(last.x_left, bot_y_outer);
        let p_br = Pos2::new(last.x_right, bot_y_outer);
        let bl_out = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: p_bl,
            uv: uv_for_pos(p_bl),
            color: Color32::TRANSPARENT,
        });
        let br_out = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: p_br,
            uv: uv_for_pos(p_br),
            color: Color32::TRANSPARENT,
        });
        mesh.add_triangle(li_last, ri_last, br_out);
        mesh.add_triangle(li_last, br_out, bl_out);
    }

    mesh
}

/// UV rect that center-crops a texture to fill `dest` without stretching it.
fn cover_fill_uv(tex: Vec2, dest: Vec2) -> Rect {
    let full = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if tex.x <= 0.0 || tex.y <= 0.0 || dest.x <= 0.0 || dest.y <= 0.0 {
        return full;
    }
    let tex_aspect = tex.x / tex.y;
    let dest_aspect = dest.x / dest.y;
    if tex_aspect > dest_aspect {
        let w = dest_aspect / tex_aspect;
        let x0 = (1.0 - w) * 0.5;
        Rect::from_min_max(Pos2::new(x0, 0.0), Pos2::new(x0 + w, 1.0))
    } else {
        let h = tex_aspect / dest_aspect;
        let y0 = (1.0 - h) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, y0), Pos2::new(1.0, y0 + h))
    }
}

fn smoothstep01(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn build_gooey_drop_surface_mesh(rect: Rect, gooey_t: f32, style: &SurfaceStyle<'_>) -> Mesh {
    let ear_w = style.ear_w;
    let idle_w = style.gooey_idle_w;
    let bot_radius = style.bot_radius;
    let scale = style.scale;
    let fill = style.fill;
    let grad_tex_id = style.grad_tex.map(|tex| tex.id());
    let t = gooey_t.clamp(0.0, 1.0);
    let top_y = if cfg!(windows) && ear_w > 0.5 {
        rect.top() - 1.0
    } else {
        rect.top()
    };
    let bottom_y = (rect.bottom() - 0.5).max(top_y + 4.0);
    let total_h = (bottom_y - top_y).max(4.0);
    let cx = rect.center().x;

    let body_half = ((rect.width() - ear_w * 2.0) * 0.5).max(8.0);
    let idle_half = (((idle_w - ear_w * 2.0) * 0.5).max(18.0 * scale)).min(body_half);
    let top_half = idle_half + (body_half - idle_half) * smoothstep01((t - 0.30) / 0.68);
    let drop_start_half = (18.0 * scale).min(body_half);
    let bot_half =
        drop_start_half + (body_half - drop_start_half) * smoothstep01((t - 0.14) / 0.70);

    let pinch = (std::f32::consts::PI * ((t - 0.04) / 0.76).clamp(0.0, 1.0))
        .sin()
        .powf(1.1)
        * (1.0 - smoothstep01((t - 0.48) / 0.48));

    let ear_r = ear_w
        .min(total_h * 0.38)
        .min((rect.width() * 0.25).max(0.0));
    let top_r = if ear_w > 0.5 {
        0.0
    } else {
        ((14.0 * scale).min(total_h * 0.42)).min(top_half * 0.9)
    };
    let bot_r = ((bot_radius as f32).max(12.0 * scale))
        .min(total_h * 0.45)
        .min(bot_half * 0.95);

    const STEPS: usize = 34;
    let mut profile: Vec<(f32, f32)> = Vec::with_capacity(STEPS + 1);
    for i in 0..=STEPS {
        let u = i as f32 / STEPS as f32;
        let y = top_y + total_h * u;

        let base_half = if ear_w > 0.5 && (y - top_y) < ear_r {
            let frac = ((y - top_y) / ear_r.max(0.5)).clamp(0.0, 1.0);
            let angle = -FRAC_PI_2 + FRAC_PI_2 * frac;
            top_half + ear_r * (1.0 - angle.cos())
        } else {
            let blend = smoothstep01((u - 0.30) / 0.42);
            let mut hw = top_half + (bot_half - top_half) * blend;

            // Concave metaball neck pinching between upper anchor and descending drop.
            let waist_dist = (u - 0.44) / 0.18;
            let waist = (-waist_dist * waist_dist).exp();
            let min_neck = (9.5 * scale).min(hw * 0.42);
            hw -= (hw - min_neck).max(0.0) * waist * pinch;

            if top_r > 0.5 && (y - top_y) < top_r {
                let dy = top_r - (y - top_y);
                let inset = top_r - (top_r * top_r - dy * dy).max(0.0).sqrt();
                hw = (hw - inset).max(3.0);
            }
            if bot_r > 0.5 && (bottom_y - y) < bot_r {
                let dy = bot_r - (bottom_y - y);
                let inset = bot_r - (bot_r * bot_r - dy * dy).max(0.0).sqrt();
                hw = (hw - inset).max(3.0);
            }
            hw
        };

        let clamped_hw = base_half.clamp(3.0, rect.width() * 0.5);
        profile.push((y, clamped_hw));
    }

    let feather = 0.75f32.min(total_h * 0.2).max(0.0);
    let mut rows = Vec::with_capacity(profile.len());
    for i in 0..profile.len() {
        let (y, hw) = profile[i];
        let prev_i = i.saturating_sub(1);
        let next_i = (i + 1).min(profile.len() - 1);
        let dy = (profile[next_i].0 - profile[prev_i].0).max(0.01);
        let dhw = profile[next_i].1 - profile[prev_i].1;
        // Left edge x_left = cx - hw -> dx_left = -dhw; normal = (-dy, -dhw).normalized()
        let nl = Vec2::new(-dy, -dhw).normalized();
        // Right edge x_right = cx + hw -> dx_right = +dhw; normal = (dy, -dhw).normalized()
        let nr = Vec2::new(dy, -dhw).normalized();
        rows.push(NotchSliceRow {
            y,
            x_left: (cx - hw).clamp(rect.left(), rect.right()),
            x_right: (cx + hw).clamp(rect.left(), rect.right()),
            n_left: nl,
            n_right: nr,
        });
    }

    let (mut mesh, inner_color) = if let Some(tex_id) = grad_tex_id {
        (Mesh::with_texture(tex_id), Color32::WHITE)
    } else {
        (Mesh::default(), fill)
    };
    let uv_for_y = |y: f32| -> Pos2 {
        if grad_tex_id.is_some() {
            Pos2::new(0.5, ((y - top_y) / total_h).clamp(0.0, 1.0))
        } else {
            WHITE_UV
        }
    };

    for row in &rows {
        let p_li = Pos2::new(row.x_left, row.y);
        let p_ri = Pos2::new(row.x_right, row.y);
        let p_lo = Pos2::new(
            (row.x_left + feather * row.n_left.x).clamp(rect.left(), rect.right()),
            (row.y + feather * row.n_left.y).clamp(top_y, rect.bottom()),
        );
        let p_ro = Pos2::new(
            (row.x_right + feather * row.n_right.x).clamp(rect.left(), rect.right()),
            (row.y + feather * row.n_right.y).clamp(top_y, rect.bottom()),
        );
        mesh.vertices.push(Vertex {
            pos: p_lo,
            uv: uv_for_y(p_lo.y),
            color: Color32::TRANSPARENT,
        });
        mesh.vertices.push(Vertex {
            pos: p_li,
            uv: uv_for_y(row.y),
            color: inner_color,
        });
        mesh.vertices.push(Vertex {
            pos: p_ri,
            uv: uv_for_y(row.y),
            color: inner_color,
        });
        mesh.vertices.push(Vertex {
            pos: p_ro,
            uv: uv_for_y(p_ro.y),
            color: Color32::TRANSPARENT,
        });
    }

    for k in 0..rows.len().saturating_sub(1) {
        let b0 = (k * 4) as u32;
        let b1 = ((k + 1) * 4) as u32;
        let (lo0, li0, ri0, ro0) = (b0, b0 + 1, b0 + 2, b0 + 3);
        let (lo1, li1, ri1, ro1) = (b1, b1 + 1, b1 + 2, b1 + 3);
        mesh.add_triangle(li0, ri0, ri1);
        mesh.add_triangle(li0, ri1, li1);
        mesh.add_triangle(lo0, li0, li1);
        mesh.add_triangle(lo0, li1, lo1);
        mesh.add_triangle(ri0, ro0, ro1);
        mesh.add_triangle(ri0, ro1, ri1);
    }
    if let Some(last) = rows.last() {
        let last_base = ((rows.len() - 1) * 4) as u32;
        let bot_y_outer = (last.y + feather).min(rect.bottom());
        let uv_bot = uv_for_y(bot_y_outer);
        let bl_out = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: Pos2::new(last.x_left, bot_y_outer),
            uv: uv_bot,
            color: Color32::TRANSPARENT,
        });
        let br_out = mesh.vertices.len() as u32;
        mesh.vertices.push(Vertex {
            pos: Pos2::new(last.x_right, bot_y_outer),
            uv: uv_bot,
            color: Color32::TRANSPARENT,
        });
        mesh.add_triangle(last_base + 1, last_base + 2, br_out);
        mesh.add_triangle(last_base + 1, br_out, bl_out);
    }

    mesh
}

fn paint_island_surface(painter: &egui::Painter, rect: Rect, style: SurfaceStyle<'_>) {
    let SurfaceStyle {
        ear_w,
        top_radius,
        bot_radius,
        fill,
        grad_tex,
        grain_tex,
        accent,
        material,
        gooey_t,
        gooey_idle_w: _,
        scale: _,
    } = style;

    let max_r = ((rect.height() * 0.5)
        .floor()
        .min((rect.width() * 0.5).floor()))
    .clamp(0.0, 28.0) as u8;
    let clamped_bot = bot_radius.min(max_r);
    let clamped_top = top_radius.min(max_r);

    if let Some(t) = gooey_t {
        let mesh = build_gooey_drop_surface_mesh(rect, t, &style);
        painter.add(Shape::mesh(mesh));
        return;
    }

    if ear_w > 0.5 {
        let mesh =
            build_notch_surface_mesh(rect, ear_w, bot_radius, fill, grad_tex.map(|tex| tex.id()));
        painter.add(Shape::mesh(mesh));
        let inner_body = Rect::from_min_max(
            Pos2::new(rect.left() + ear_w, rect.top()),
            Pos2::new(rect.right() - ear_w, rect.bottom() - 0.5),
        );
        let notch_corners = CornerRadius {
            nw: 0,
            ne: 0,
            sw: clamped_bot,
            se: clamped_bot,
        };
        paint_material_surface_fx(
            painter,
            inner_body,
            notch_corners,
            grain_tex,
            fill,
            accent,
            material,
        );
        return;
    }

    let body_corners = CornerRadius {
        nw: clamped_top,
        ne: clamped_top,
        sw: clamped_bot,
        se: clamped_bot,
    };

    let body_rect = rect;

    if let Some(tex) = grad_tex {
        let shape = RectShape::filled(body_rect, body_corners, Color32::WHITE).with_texture(
            tex.id(),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        );
        painter.add(shape);
    } else {
        painter.rect_filled(body_rect, body_corners, fill);
    }

    paint_material_surface_fx(
        painter,
        body_rect,
        body_corners,
        grain_tex,
        fill,
        accent,
        material,
    );
}

fn app_brand_color(app_name: &str, fallback: Color32) -> Color32 {
    let lower = app_name.to_ascii_lowercase();
    if lower.contains("whatsapp") {
        Color32::from_rgb(37, 211, 102)
    } else if lower.contains("discord") {
        Color32::from_rgb(88, 101, 242)
    } else if lower.contains("gmail") || lower == "mail" {
        Color32::from_rgb(234, 67, 53)
    } else if lower.contains("outlook") {
        Color32::from_rgb(0, 120, 212)
    } else if lower.contains("chrome") {
        Color32::from_rgb(66, 133, 244)
    } else if lower.contains("edge") {
        Color32::from_rgb(0, 120, 215)
    } else if lower.contains("firefox") {
        Color32::from_rgb(255, 113, 57)
    } else if lower.contains("brave") {
        Color32::from_rgb(251, 84, 43)
    } else if lower.contains("telegram") {
        Color32::from_rgb(42, 171, 238)
    } else if lower.contains("slack") {
        Color32::from_rgb(224, 30, 90)
    } else if lower.contains("spotify") {
        Color32::from_rgb(29, 185, 84)
    } else {
        fallback
    }
}

/// Ensures brand badge hues maintain clear contrast over dark or light card backgrounds.
fn readable_brand_color_for_bg(brand: Color32, is_light: bool) -> Color32 {
    let [r, g, b, _] = brand.to_srgba_unmultiplied();
    let lum = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    if is_light {
        if lum <= 135.0 {
            brand
        } else {
            let mix = ((lum - 115.0) / 140.0).clamp(0.32, 0.65);
            Color32::from_rgb(
                lerp_u8(r, 20, mix),
                lerp_u8(g, 24, mix),
                lerp_u8(b, 36, mix),
            )
        }
    } else if lum >= 152.0 {
        brand
    } else {
        let mix = ((165.0 - lum) / 145.0).clamp(0.28, 0.58);
        Color32::from_rgb(
            lerp_u8(r, 245, mix),
            lerp_u8(g, 247, mix),
            lerp_u8(b, 255, mix),
        )
    }
}

/// High-contrast notification body color blended toward bright white or crisp ink.
fn notif_body_color32(text_col: Color32) -> Color32 {
    let [r, g, b, _] = text_col.to_srgba_unmultiplied();
    if is_light_rgb([r, g, b]) {
        Color32::from_rgba_unmultiplied(
            lerp_u8(r, 248, 0.25),
            lerp_u8(g, 250, 0.25),
            lerp_u8(b, 255, 0.25),
            228,
        )
    } else {
        Color32::from_rgba_unmultiplied(
            lerp_u8(r, 18, 0.22),
            lerp_u8(g, 22, 0.22),
            lerp_u8(b, 32, 0.22),
            232,
        )
    }
}

fn render_audio_bars(
    ui: &mut egui::Ui,
    time_secs: f32,
    is_playing: bool,
    color: Color32,
    scale: f32,
) {
    let bar_w = 2.4 * scale;
    let gap = 2.2 * scale;
    let total_w = bar_w * 3.0 + gap * 2.0;
    let max_h = 12.0 * scale;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, max_h), Sense::hover());
    let painter = ui.painter();

    for i in 0..3 {
        let h_frac = if is_playing {
            let phase = time_secs * (5.2 + i as f32 * 1.4) + i as f32 * 1.9;
            0.35 + 0.65 * (0.5 + 0.5 * phase.sin())
        } else {
            [0.35, 0.55, 0.35][i]
        };
        let h = (max_h * h_frac).max(3.0 * scale);
        let x = rect.left() + i as f32 * (bar_w + gap);
        let bar_rect = Rect::from_center_size(
            Pos2::new(x + bar_w * 0.5, rect.center().y),
            Vec2::new(bar_w, h),
        );
        painter.rect_filled(bar_rect, CornerRadius::same(2), color);
    }
}

fn paint_notif_avatar_in_rect(
    painter: &egui::Painter,
    rect: Rect,
    app_name: &str,
    tex_id: Option<TextureId>,
    accent: Color32,
    scale: f32,
) {
    let size = rect.width().min(rect.height()).max(8.0);
    if let Some(id) = tex_id {
        let cr = CornerRadius::same((size * 0.26).round().clamp(3.0, 9.0) as u8);
        painter.add(
            RectShape::filled(rect, cr, Color32::WHITE)
                .with_texture(id, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))),
        );
        return;
    }
    let initial = app_name
        .chars()
        .find(|c| c.is_alphanumeric())
        .unwrap_or('L')
        .to_uppercase()
        .to_string();
    let badge_fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 210);
    painter.circle_filled(rect.center(), size * 0.5, badge_fill);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        ui_bold_font((size * 0.46).max(8.5 * scale)),
        contrast_fg(accent),
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_gallery_header_in_rect(
    painter: &egui::Painter,
    rect: Rect,
    icon: IconKind,
    label: &str,
    badge: Option<(&str, Color32)>,
    accent: Color32,
    muted: Color32,
    scale: f32,
) {
    let icon_sz = 9.5 * scale;
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + icon_sz * 0.5, rect.center().y),
        Vec2::splat(icon_sz),
    );
    paint_icon(painter, icon_rect, icon, accent);

    let badge_w = if let Some((text, col)) = badge {
        let b_font = ui_bold_font(7.6 * scale);
        let b_gal = painter.layout_no_wrap(text.to_owned(), b_font, col);
        let pill_w = (b_gal.size().x + 8.0 * scale).min(rect.width() * 0.46);
        let pill_h = (b_gal.size().y + 2.0 * scale).min(rect.height());
        let pill_rect = Rect::from_min_size(
            Pos2::new(rect.right() - pill_w, rect.center().y - pill_h * 0.5),
            Vec2::new(pill_w, pill_h),
        );
        painter.rect_filled(
            pill_rect,
            CornerRadius::same((pill_h * 0.45).round().clamp(3.0, 7.0) as u8),
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 30),
        );
        painter.with_clip_rect(pill_rect).galley(
            Pos2::new(
                pill_rect.center().x - b_gal.size().x.min(pill_w) * 0.5,
                pill_rect.center().y - b_gal.size().y * 0.5,
            ),
            b_gal,
            Color32::TRANSPARENT,
        );
        pill_w + 4.0 * scale
    } else {
        0.0
    };

    let lbl_left = icon_rect.right() + 3.5 * scale;
    let lbl_max_w = (rect.right() - badge_w - lbl_left).max(10.0);
    let lbl_font = ui_bold_font(8.5 * scale);
    let shown_lbl = truncate_with_ellipsis(label, |t| {
        painter
            .layout_no_wrap(t.to_owned(), lbl_font.clone(), muted)
            .size()
            .x
            <= lbl_max_w
    });
    let lbl_gal = painter.layout_no_wrap(shown_lbl, lbl_font, muted);
    painter.galley(
        Pos2::new(lbl_left, rect.center().y - lbl_gal.size().y * 0.5),
        lbl_gal,
        Color32::TRANSPARENT,
    );
}

fn gallery_grid_layout(
    count: usize,
    avail_w: f32,
    avail_h: f32,
    gap: f32,
    scale: f32,
) -> Vec<(usize, Rect)> {
    if count == 0 {
        return Vec::new();
    }
    let cols = match count {
        1 => 1,
        2 | 4 => 2,
        3 | 5 | 6 => 3,
        _ => 4,
    };
    let rows = count.div_ceil(cols).max(1);
    let tile_h = ((avail_h - gap * (rows.saturating_sub(1) as f32)) / rows as f32)
        .floor()
        .max(54.0 * scale);
    let mut out = Vec::with_capacity(count);
    for r in 0..rows {
        let start = r * cols;
        let end = (start + cols).min(count);
        let row_len = end - start;
        let tile_w = ((avail_w - gap * (row_len.saturating_sub(1) as f32)) / row_len as f32)
            .floor()
            .max(60.0 * scale);
        let y = r as f32 * (tile_h + gap);
        for c in 0..row_len {
            let x = c as f32 * (tile_w + gap);
            out.push((
                start + c,
                Rect::from_min_size(Pos2::new(x, y), Vec2::new(tile_w, tile_h)),
            ));
        }
    }
    out
}

fn format_notif_age(now_unix: u64, ts_unix: u64) -> String {
    let diff = now_unix.saturating_sub(ts_unix);
    if diff < 45 {
        "now".to_owned()
    } else if diff < 3600 {
        format!("{}m", diff / 60)
    } else if diff < 86_400 {
        format!("{}h", diff / 3600)
    } else {
        format!("{}d", diff / 86_400)
    }
}

fn calendar_month_cells(year: i32, month: u32) -> (usize, u32) {
    let first = chrono::NaiveDate::from_ymd_opt(year, month, 1)
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    let (ny, nm) = step_year_month(year, month, 1);
    let last_day = chrono::NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map_or(30, |d| d.day());
    (first.weekday().num_days_from_monday() as usize, last_day)
}

fn step_year_month(year: i32, month: u32, delta_months: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta_months;
    let ny = total.div_euclid(12);
    let nm = total.rem_euclid(12) as u32 + 1;
    (ny, nm)
}

fn month_short_name(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

fn truncate_with_ellipsis(text: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(text) {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let cand: String = chars[..mid].iter().collect::<String>() + "…";
        if fits(&cand) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}

fn render_aligned_truncated_text(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    align: egui::Align,
) {
    let max_w = ui.available_width();
    let shown = truncate_with_ellipsis(text, |t| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), font.clone(), color)
            .size()
            .x
            <= max_w
    });
    let galley = ui.painter().layout_no_wrap(shown, font, color);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(max_w, galley.size().y), Sense::hover());
    let x = aligned_galley_x(rect.left(), max_w, galley.size().x, align);
    let pos = Pos2::new(x, rect.top());
    ui.painter()
        .with_clip_rect(rect)
        .galley(pos, galley, Color32::TRANSPARENT);
}

fn render_dot_label(
    ui: &mut egui::Ui,
    dot_color: Color32,
    dot_radius: f32,
    job: LayoutJob,
    align: egui::Align,
) {
    let galley = ui.painter().layout_job(job);
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let gap = dot_radius * 2.0;
    let total_w = dot_radius * 2.0 + gap + galley.size().x;
    let start_x = aligned_galley_x(rect.left(), rect.width(), total_w, align);
    let cy = rect.center().y;
    ui.painter()
        .circle_filled(Pos2::new(start_x + dot_radius, cy), dot_radius, dot_color);
    ui.painter().galley(
        Pos2::new(start_x + dot_radius * 2.0 + gap, cy - galley.size().y * 0.5),
        galley,
        Color32::TRANSPARENT,
    );
}

fn mascot_glow_color(accent: Color32, col: Color32) -> Color32 {
    Color32::from_rgb(
        lerp_u8(col.r(), accent.r().max(130), 0.42),
        lerp_u8(col.g(), accent.g().max(150), 0.42),
        lerp_u8(col.b(), accent.b().max(195), 0.42),
    )
}

fn mascot_music_motion(time_secs: f32) -> MascotMusicMotion {
    let t = time_secs.max(0.0);
    // Hold eyes still briefly on playback start (and between groove phrases) before snapping left/right.
    let cycle_len = 4.2_f32;
    let cycle = t % cycle_len;
    let cycle_idx = (t / cycle_len).floor() as u32;
    let dir = if cycle_idx.is_multiple_of(2) {
        1.0
    } else {
        -1.0
    };

    let (nod_x, pitch_x, yepii) = if (1.25..3.25).contains(&cycle) {
        let phase = (cycle - 1.25) / 2.0;
        let beat = phase * std::f32::consts::TAU * 1.5;
        let env = (phase / 0.14).clamp(0.0, 1.0) * ((1.0 - phase) / 0.18).clamp(0.0, 1.0);
        let nod = dir * env * ((beat.sin() * 2.1).tanh() / 2.1_f32.tanh());
        let pitch = env * (beat * 2.0).sin().max(0.0).powf(1.35);
        let yep = if (0.12..0.55).contains(&phase) {
            let yp = (phase - 0.12) / 0.43;
            (yp * std::f32::consts::PI).sin().powf(1.25)
        } else {
            0.0
        };
        (nod, pitch, yep)
    } else {
        (0.0, 0.0, 0.0)
    };

    let bars = [
        0.35 + 0.65 * (0.5 + 0.5 * (t * 5.2 + 0.0).sin()),
        0.35 + 0.65 * (0.5 + 0.5 * (t * 6.6 + 1.9).sin()),
        0.35 + 0.65 * (0.5 + 0.5 * (t * 8.0 + 3.8).sin()),
    ];
    let dot = 0.42 + 0.58 * (0.5 + 0.5 * (t * 7.4 + 1.1).sin());
    MascotMusicMotion {
        bars,
        dot,
        nod_x,
        pitch_x,
        yepii,
    }
}

fn mascot_blink_open_factor(elapsed_ms: f32) -> f32 {
    if elapsed_ms <= 0.0 || elapsed_ms >= 170.0 {
        1.0
    } else if elapsed_ms < 72.0 {
        let t = (elapsed_ms / 72.0).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        1.0 - smooth * 0.92
    } else if elapsed_ms < 96.0 {
        0.08
    } else {
        let t = ((elapsed_ms - 96.0) / 74.0).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        0.08 + smooth * 0.92
    }
}

fn push_notification_history(history: &mut VecDeque<NotificationItem>, mut item: NotificationItem) {
    if item.timestamp == 0 {
        item.timestamp = chrono::Utc::now().timestamp().max(0) as u64;
    }
    history.retain(|old| old.id != item.id);
    history.push_front(item);
    while history.len() > 30 {
        history.pop_back();
    }
}

fn hash_notif_icon(app_name: &str, rgba: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    app_name.hash(&mut h);
    rgba.hash(&mut h);
    h.finish()
}

#[allow(clippy::too_many_arguments)]
fn render_mascot_label(
    ui: &mut egui::Ui,
    mascot_size: f32,
    eye_offset: Vec2,
    eye_open: f32,
    glow_color: Option<Color32>,
    mascot_color: Color32,
    music: Option<MascotMusicMotion>,
    job: LayoutJob,
    align: egui::Align,
) {
    let galley = ui.painter().layout_job(job);
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let gap = (mascot_size * 0.35).max(5.0);
    let total_w = mascot_size + gap + galley.size().x;
    let start_x = aligned_galley_x(rect.left(), rect.width(), total_w, align);
    let cy = rect.center().y;
    let m_rect = Rect::from_center_size(
        Pos2::new(start_x + mascot_size * 0.5, cy),
        Vec2::splat(mascot_size),
    );
    if let Some(motion) = music {
        paint_mascot_music(
            ui.painter(),
            m_rect,
            eye_offset,
            eye_open,
            glow_color,
            mascot_color,
            motion,
        );
    } else {
        paint_mascot_fx(
            ui.painter(),
            m_rect,
            eye_offset,
            eye_open,
            glow_color,
            mascot_color,
        );
    }
    ui.painter().galley(
        Pos2::new(start_x + mascot_size + gap, cy - galley.size().y * 0.5),
        galley,
        Color32::TRANSPARENT,
    );
}

fn paint_pill_bar(
    painter: &egui::Painter,
    rect: Rect,
    frac: f32,
    track_col: Color32,
    fill_col: Color32,
) {
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let r = (rect.height() * 0.5).ceil().clamp(1.0, 16.0) as u8;
    let corner = CornerRadius::same(r);
    painter.rect_filled(rect, corner, track_col);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.01 {
        let fill_w = (rect.width() * f).max(rect.height().min(rect.width()));
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        painter.rect_filled(fill_rect, corner, fill_col);
    }
}

fn scale_color_alpha(color: Color32, alpha: f32) -> Color32 {
    let a = ((color.a() as f32) * alpha.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

/// Returns `(ease_0_to_1, incoming_x_frac)` while a tab switch is in flight.
/// The incoming content slides in from the direction the user navigated.
fn tab_transition_state(sw: &TabSwitch, now: Instant) -> Option<(f32, f32)> {
    let dur = Duration::from_millis(TAB_TRANSITION_MS).as_secs_f32();
    let elapsed = now.saturating_duration_since(sw.started_at).as_secs_f32();
    if elapsed >= dur {
        return None;
    }
    let t = (elapsed / dur).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    let dir = if sw.direction < 0.0 { -1.0 } else { 1.0 };
    Some((ease, -dir * (1.0 - ease)))
}

/// Returns `(ease_0_to_1, outgoing_y_frac, incoming_y_frac)` while a pill lyric transition is active.
fn lyric_transition_state(
    started_at: Option<Instant>,
    direction: f32,
    now: Instant,
) -> Option<(f32, f32, f32)> {
    let start = started_at?;
    let dur = Duration::from_millis(PILL_LYRIC_TRANSITION_MS).as_secs_f32();
    let elapsed = now.saturating_duration_since(start).as_secs_f32();
    if elapsed >= dur {
        return None;
    }
    let t = (elapsed / dur).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    let dir = if direction < 0.0 { -1.0 } else { 1.0 };
    Some((ease, -dir * ease, dir * (1.0 - ease)))
}

#[allow(clippy::too_many_arguments)]
fn paint_karaoke_in_rect(
    painter: &egui::Painter,
    rect: Rect,
    text: &str,
    progress: f32,
    font: FontId,
    dim_color: Color32,
    lit_color: Color32,
    y_offset: f32,
    align: egui::Align,
    karaoke: KaraokePaintStyle,
) {
    let avail_w = rect.width().max(24.0);
    let p = progress.clamp(0.0, 1.0);
    let mut lit_galley = painter.layout_no_wrap(text.to_owned(), font.clone(), lit_color);
    let full_w = lit_galley.size().x;
    let shown_w = full_w.min(avail_w);
    let scroll_x = if full_w > avail_w {
        let max_scroll = full_w - avail_w;
        -(max_scroll * p)
    } else {
        0.0
    };
    let draw_y = rect.center().y - lit_galley.size().y * 0.5 + y_offset;
    let draw_x = aligned_galley_x(rect.left(), avail_w, shown_w, align) + scroll_x;
    let draw_pos = Pos2::new(draw_x, draw_y);
    let expand_y = if karaoke.anim == KaraokeAnimation::Classic {
        0.0
    } else {
        4.0 * karaoke.scale.max(0.8)
    };
    let outer_rect = rect.expand2(Vec2::new(2.0, expand_y));
    let mut dim_galley = painter.layout_no_wrap(text.to_owned(), font, dim_color);
    let halo_galley = apply_karaoke_galley_fx(
        &mut lit_galley,
        Some(&mut dim_galley),
        karaoke,
        lit_color,
        p,
    );
    let clipped = painter.with_clip_rect(outer_rect);

    if p <= 0.001 {
        clipped.galley(draw_pos, dim_galley, Color32::TRANSPARENT);
        return;
    }
    if p >= 0.999 {
        if let Some(halo) = halo_galley {
            clipped.galley(draw_pos, halo, Color32::TRANSPARENT);
        }
        clipped.galley(draw_pos, lit_galley, Color32::TRANSPARENT);
        return;
    }

    // Use full unclipped galley width so scrolled long lines track the exact character
    // progress, and split mutually exclusively at split_x to prevent double-blended edges.
    let split_x = draw_x + full_w * p;
    let lit_clip = Rect::from_min_max(outer_rect.min, Pos2::new(split_x, outer_rect.bottom()))
        .intersect(outer_rect);
    if lit_clip.width() > 0.0 && lit_clip.height() > 0.0 {
        let cp = painter.with_clip_rect(lit_clip);
        if let Some(halo) = halo_galley {
            cp.galley(draw_pos, halo, Color32::TRANSPARENT);
        }
        cp.galley(draw_pos, lit_galley, Color32::TRANSPARENT);
    }
    let dim_clip = Rect::from_min_max(Pos2::new(split_x, outer_rect.top()), outer_rect.max)
        .intersect(outer_rect);
    if dim_clip.width() > 0.0 && dim_clip.height() > 0.0 {
        painter
            .with_clip_rect(dim_clip)
            .galley(draw_pos, dim_galley, Color32::TRANSPARENT);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_karaoke_line(
    ui: &mut egui::Ui,
    text: &str,
    progress: f32,
    font: FontId,
    dim_color: Color32,
    lit_color: Color32,
    align: egui::Align,
    karaoke: KaraokePaintStyle,
) {
    let avail_w = ui.available_width().max(24.0);
    let row_h = 16.0f32.max(font.size + 3.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, row_h), Sense::hover());
    paint_karaoke_in_rect(
        ui.painter(),
        rect,
        text,
        progress,
        font,
        dim_color,
        lit_color,
        0.0,
        align,
        karaoke,
    );
}

fn progress_cell_count(bar_w: f32, scale: f32) -> usize {
    ((bar_w / (11.0 * scale)).ceil() as usize).max(1)
}

fn paint_shaped_progress_bar(
    painter: &egui::Painter,
    bar_rect: Rect,
    fill_w: f32,
    shape: SliderShape,
    filled: Color32,
    empty: Color32,
    scale: f32,
) {
    let rail_h = (2.0 * scale).max(1.5);
    let rail_rect = Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), rail_h));
    painter.rect_filled(rail_rect, CornerRadius::same(1), empty);
    let count = progress_cell_count(bar_rect.width(), scale);
    let step = bar_rect.width() / count as f32;
    let cell_w = (step - 1.5 * scale).max(2.0 * scale);
    let fill_edge = (bar_rect.left() + fill_w).clamp(bar_rect.left(), bar_rect.right());
    for i in 0..count {
        let center = Pos2::new(
            bar_rect.left() + step * (i as f32 + 0.5),
            bar_rect.center().y,
        );
        let color = if center.x <= fill_edge { filled } else { empty };
        paint_slider_shape(
            painter,
            Rect::from_center_size(center, Vec2::new(cell_w, 12.0 * scale)),
            shape,
            color,
        );
    }
    let knob_col = if is_light_color(empty) {
        Color32::WHITE
    } else {
        Color32::from_rgb(24, 28, 38)
    };
    paint_slider_shape(
        painter,
        Rect::from_center_size(
            Pos2::new(fill_edge, bar_rect.center().y),
            Vec2::splat(11.0 * scale),
        ),
        shape,
        knob_col,
    );
}

fn render_playbar(
    ui: &mut egui::Ui,
    pos_ms: u64,
    duration_ms: u64,
    accent: Color32,
    muted: Color32,
    scale: f32,
    shape: SliderShape,
) -> Option<u64> {
    let mut seek_target = None;
    let clamped_pos = if duration_ms > 0 {
        pos_ms.min(duration_ms)
    } else {
        pos_ms
    };
    let frac = if duration_ms > 0 {
        (clamped_pos as f32 / duration_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let row_w = ui.available_width();
    let time_w = 32.0 * scale;
    let gap = 6.0 * scale;
    let bar_w = (row_w - time_w * 2.0 - gap * 2.0).max(40.0);

    ui.allocate_ui_with_layout(
        Vec2::new(row_w, 16.0 * scale),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(time_w, 16.0 * scale),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(format_mm_ss(clamped_pos))
                            .font(FontId::monospace(9.5 * scale))
                            .color(muted),
                    );
                },
            );

            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(bar_w, 16.0 * scale), Sense::click_and_drag());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let cy = rect.center().y;
            let track_h = 3.5 * scale;
            let track_rect =
                Rect::from_center_size(Pos2::new(rect.center().x, cy), Vec2::new(bar_w, track_h));
            paint_shaped_progress_bar(
                ui.painter(),
                track_rect,
                bar_w * frac,
                shape,
                accent,
                surface_tint(!is_light_color(muted), 44),
                scale,
            );

            if duration_ms > 0
                && (resp.clicked() || resp.dragged())
                && let Some(pointer) = resp.interact_pointer_pos()
            {
                let ratio = ((pointer.x - rect.left()) / bar_w).clamp(0.0, 1.0);
                seek_target = Some((duration_ms as f64 * ratio as f64).round() as u64);
            }

            ui.allocate_ui_with_layout(
                Vec2::new(time_w, 16.0 * scale),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(format_mm_ss(duration_ms))
                            .font(FontId::monospace(9.5 * scale))
                            .color(muted),
                    );
                },
            );
        },
    );

    seek_target
}

fn format_mm_ss(ms: u64) -> String {
    let total_secs = ms / 1000;
    format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_with_ellipsis_fits_budget_and_keeps_short_text() {
        assert_eq!(
            truncate_with_ellipsis("short", |t| t.chars().count() <= 8),
            "short"
        );
        let cut = truncate_with_ellipsis("a very long song title", |t| t.chars().count() <= 8);
        assert!(cut.ends_with('…') && cut.chars().count() <= 8, "got: {cut}");
        assert_eq!(truncate_with_ellipsis("abc", |t| t.is_empty()), "…");
    }

    #[test]
    fn aligned_galley_x_respects_left_center_right_and_overflow() {
        assert_eq!(aligned_galley_x(10.0, 100.0, 40.0, egui::Align::LEFT), 10.0);
        assert_eq!(
            aligned_galley_x(10.0, 100.0, 40.0, egui::Align::Center),
            40.0
        );
        assert_eq!(
            aligned_galley_x(10.0, 100.0, 40.0, egui::Align::RIGHT),
            70.0
        );
        assert_eq!(
            aligned_galley_x(10.0, 100.0, 140.0, egui::Align::RIGHT),
            10.0
        );
        assert_eq!(egui_align(TextAlign::Center), egui::Align::Center);
    }

    #[test]
    fn gradient_cache_key_quantizes_animated_colors() {
        let a = gradient_cache_key([16, 16, 20, 240], [110, 195, 255], false);
        let b = gradient_cache_key([19, 22, 21, 244], [111, 198, 251], false);
        assert_eq!(a, b);
    }

    #[test]
    fn alerted_events_are_pruned_to_the_retention_window() {
        let mut alerts = HashSet::new();
        alerts.insert(("old".to_owned(), 100));
        alerts.insert(("recent".to_owned(), 1_000_000));
        retain_recent_alerts(&mut alerts, 1_000_000);
        assert!(!alerts.iter().any(|(name, _)| name == "old"));
        assert!(alerts.iter().any(|(name, _)| name == "recent"));
    }

    #[test]
    fn app_brand_color_maps_known_apps_and_falls_back() {
        let fb = Color32::from_rgb(10, 20, 30);
        assert_eq!(
            app_brand_color("WhatsApp", fb),
            Color32::from_rgb(37, 211, 102)
        );
        assert_eq!(
            app_brand_color("Discord", fb),
            Color32::from_rgb(88, 101, 242)
        );
        assert_eq!(app_brand_color("Gmail", fb), Color32::from_rgb(234, 67, 53));
        assert_eq!(
            app_brand_color("Google Chrome", fb),
            Color32::from_rgb(66, 133, 244)
        );
        assert_eq!(app_brand_color("Unknown App", fb), fb);
    }

    #[test]
    fn notch_surface_mesh_has_valid_indices_and_bounds() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(164.0, 30.0));
        let mesh = build_notch_surface_mesh(
            rect,
            12.0,
            14,
            Color32::from_rgba_unmultiplied(7, 7, 9, 252),
            None,
        );
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0);
        for &idx in &mesh.indices {
            assert!((idx as usize) < mesh.vertices.len());
        }
        for v in &mesh.vertices {
            assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
            assert!(v.pos.x >= rect.left() && v.pos.x <= rect.right());
            assert!(v.pos.y >= rect.top() - 1.0 && v.pos.y <= rect.bottom());
        }

        let grad_mesh = build_notch_surface_mesh(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(492.0, 286.0)),
            12.0,
            22,
            Color32::WHITE,
            Some(TextureId::Managed(1)),
        );
        assert_eq!(grad_mesh.texture_id, TextureId::Managed(1));
        assert_eq!(grad_mesh.indices.len() % 3, 0);
    }

    #[test]
    fn pill_gradient_starts_black_and_reaches_album_color_at_bottom() {
        let pixels = build_vertical_gradient_pixels([0, 0, 0, 252], [200, 80, 120], 0.35, 0.85);
        assert_eq!(pixels.len(), 64);
        assert_eq!(pixels[0], Color32::from_rgba_unmultiplied(0, 0, 0, 252));
        let bottom = pixels[63].to_srgba_unmultiplied();
        assert_eq!(bottom[3], 252);
        assert!(bottom[0] >= 165 && bottom[1] >= 65 && bottom[2] >= 95);
    }

    #[test]
    fn soft_accent_mutes_loud_colors_without_losing_hue() {
        let soft = soft_accent_rgb([255, 20, 200]);
        assert!(soft.iter().all(|c| *c <= 190));
        assert!(soft[0] > soft[1], "red hue must remain dominant");
        assert!(soft[2] > soft[1], "blue hue must remain dominant");
    }

    #[test]
    fn macos_spring_overshoots_and_settles_smoothly() {
        let mut pos = 164.0;
        let mut vel = 0.0;
        let target = 454.0;
        let mut max_pos = pos;
        for _ in 0..90 {
            (pos, vel) = step_spring(pos, vel, target, 16.5, 0.68, 1.0 / 60.0);
            max_pos = max_pos.max(pos);
        }
        assert!(
            max_pos > target + 4.0,
            "expected bounce overshoot, got {max_pos}"
        );
        assert!(
            (pos - target).abs() < 0.5,
            "expected settle near target, got {pos}"
        );
        assert!(vel.abs() < 2.0);
    }

    #[test]
    fn lyric_transition_fades_up_and_down_and_finishes() {
        let t0 = Instant::now();
        let (ease_up, out_up, in_up) =
            lyric_transition_state(Some(t0), 1.0, t0 + Duration::from_millis(80))
                .expect("active fade-up");
        assert!(ease_up > 0.0 && ease_up < 1.0);
        assert!(out_up < 0.0, "outgoing line moves up, got {out_up}");
        assert!(in_up > 0.0, "incoming line enters from below, got {in_up}");

        let (_, out_down, in_down) =
            lyric_transition_state(Some(t0), -1.0, t0 + Duration::from_millis(80))
                .expect("active fade-down");
        assert!(out_down > 0.0, "outgoing line moves down, got {out_down}");
        assert!(
            in_down < 0.0,
            "incoming line enters from above, got {in_down}"
        );

        assert!(
            lyric_transition_state(
                Some(t0),
                1.0,
                t0 + Duration::from_millis(PILL_LYRIC_TRANSITION_MS + 10)
            )
            .is_none()
        );
    }

    #[test]
    fn tab_transition_slides_in_from_nav_side_and_finishes() {
        let t0 = Instant::now();
        let sw_right = TabSwitch {
            direction: 1.0,
            started_at: t0,
        };
        let (ease, slide) = tab_transition_state(&sw_right, t0 + Duration::from_millis(80))
            .expect("active forward transition");
        assert!(ease > 0.0 && ease < 1.0);
        assert!(slide < 0.0, "incoming content enters from the left");

        let sw_left = TabSwitch {
            direction: -1.0,
            started_at: t0,
        };
        let (_, slide_left) = tab_transition_state(&sw_left, t0 + Duration::from_millis(80))
            .expect("active backward transition");
        assert!(slide_left > 0.0, "incoming content enters from the right");

        assert!(
            tab_transition_state(
                &sw_right,
                t0 + Duration::from_millis(TAB_TRANSITION_MS + 10)
            )
            .is_none()
        );
    }

    #[test]
    fn automatic_width_follows_pill_lyric_content_only() {
        assert!(estimate_pill_lyric_width("short", 1.0, false, 140.0) >= 180.0);
        assert!(
            estimate_pill_lyric_width("a much longer lyric line here", 1.0, true, 140.0)
                > estimate_pill_lyric_width("short", 1.0, true, 140.0)
        );
        assert!(estimate_pill_lyric_width(&"lyric ".repeat(80), 1.0, false, 140.0) <= 420.0);
    }

    #[test]
    fn shaped_progress_tiles_cover_the_bar() {
        assert_eq!(progress_cell_count(110.0, 1.0), 10);
        assert_eq!(progress_cell_count(111.0, 1.0), 11);
        assert_eq!(progress_cell_count(220.0, 2.0), 10);
        assert_eq!(progress_cell_count(0.0, 1.0), 1);
    }

    #[test]
    fn album_background_uv_center_crops_without_stretching() {
        let wide = cover_fill_uv(Vec2::new(200.0, 100.0), Vec2::new(100.0, 100.0));
        assert!((wide.width() - 0.5).abs() < 1e-4);
        assert_eq!(wide.min.y, 0.0);
        assert!((wide.center().x - 0.5).abs() < 1e-4);

        let tall = cover_fill_uv(Vec2::new(100.0, 200.0), Vec2::new(100.0, 100.0));
        assert!((tall.height() - 0.5).abs() < 1e-4);
        assert_eq!(tall.min.x, 0.0);
        assert!((tall.center().y - 0.5).abs() < 1e-4);

        let empty = cover_fill_uv(Vec2::ZERO, Vec2::new(100.0, 100.0));
        assert_eq!(empty, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)));
    }

    #[test]
    fn volume_button_is_read_only_and_keeps_pill_height() {
        let ctx = egui::Context::default();
        apply_configured_fonts_light(&ctx, "");
        let value = 42u8;
        let mut captured = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            captured = Some(IslandApp::volume_pill_button(
                ui,
                value,
                IconKind::Volume,
                Color32::WHITE,
                1.0,
            ));
        });
        out.textures_delta.clear();
        let (clicked, rect) = captured.expect("volume button computed inside run_ui");
        assert!(!clicked);
        assert_eq!(value, 42);
        assert!((rect.height() - 42.0).abs() < 0.01);
    }

    #[test]
    fn recording_keeps_island_interactive_in_fullscreen() {
        let hide = IslandApp::should_hide_for_fullscreen;
        assert!(hide(true, true, true, false, false));
        assert!(hide(true, true, false, true, false));
        assert!(!hide(true, true, true, false, true));
        assert!(!hide(true, true, false, true, true));
        assert!(!hide(false, true, true, true, false));
    }

    #[test]
    fn clock_width_scales_automatically_and_stabilizes_digits() {
        let short = estimate_clock_pill_width("12:34", None, 1.0, false);
        let secs = estimate_clock_pill_width("12:34:56", None, 1.0, false);
        let full_tz = estimate_clock_pill_width("11:34:56 PM", Some("WIB"), 1.0, false);
        let with_mascot = estimate_clock_pill_width("12:34", None, 1.0, true);
        assert!(
            secs > short,
            "seconds should widen clock pill ({secs} <= {short})"
        );
        assert!(
            full_tz > secs,
            "12h+tz should widen clock pill ({full_tz} <= {secs})"
        );
        assert!(
            with_mascot > short,
            "mascot badge should widen clock pill ({with_mascot} <= {short})"
        );
        assert_eq!(stabilized_clock_measure_text("01:23:45 AM"), "88:88:88 PM");
        assert_eq!(stabilized_clock_measure_text("09:05"), "88:88");
    }

    #[test]
    fn galley_draw_pos_centers_single_and_wrapped_lines_in_column() {
        let ctx = egui::Context::default();
        apply_configured_fonts(&ctx, "");
        let rect = Rect::from_min_size(Pos2::new(20.0, 10.0), Vec2::new(200.0, 40.0));
        let mut actual_mid = None;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let wrapped_galley = ui.painter().layout_job(make_aligned_job(
                "Short line\nAnother longer wrapped lyric line",
                FontId::proportional(13.0),
                Color32::WHITE,
                200.0,
                egui::Align::Center,
            ));
            let draw_pos = galley_draw_pos(rect, 200.0, &wrapped_galley, egui::Align::Center);
            let placed = wrapped_galley.rect.translate(draw_pos.to_vec2());
            actual_mid = Some(placed.center().x);
        });
        out.textures_delta.clear();
        let expected_mid = rect.center().x;
        let actual_mid = actual_mid.expect("galley computed inside run_ui");
        assert!(
            (actual_mid - expected_mid).abs() < 1.5,
            "expected centered bbox around {expected_mid}, got {actual_mid}"
        );
    }

    #[test]
    fn mascot_and_karaoke_paint_without_empty_or_overlapping_clips() {
        let ctx = egui::Context::default();
        apply_configured_fonts_light(&ctx, "");
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(140.0, 24.0));
            crate::ui::icons::paint_mascot(
                ui.painter(),
                Rect::from_center_size(Pos2::new(12.0, 12.0), Vec2::splat(20.0)),
                Vec2::new(2.0, -2.0),
                Color32::WHITE,
            );
            paint_karaoke_in_rect(
                ui.painter(),
                rect,
                "A very long scrolling karaoke line that exceeds pill width by a large margin",
                0.45,
                FontId::proportional(12.0),
                Color32::GRAY,
                Color32::WHITE,
                0.0,
                egui::Align::LEFT,
                KaraokePaintStyle::default(),
            );
            render_wrapped_karaoke(
                ui,
                "Wrapped karaoke multi-line highlight check across two rows",
                0.55,
                FontId::proportional(13.0),
                Color32::WHITE,
                Color32::GRAY,
                140.0,
                egui::Align::Center,
                KaraokePaintStyle::default(),
            );
            for (idx, anim) in KaraokeAnimation::ALL.iter().enumerate() {
                let st = KaraokePaintStyle {
                    anim: *anim,
                    time_secs: 0.75 + idx as f32 * 0.2,
                    accent: Color32::from_rgb(110, 195, 255),
                    scale: 1.0,
                };
                render_karaoke_line(
                    ui,
                    "Lyrics FX",
                    0.6,
                    FontId::proportional(12.0),
                    Color32::GRAY,
                    Color32::WHITE,
                    egui::Align::Center,
                    st,
                );
            }
        });
        assert!(!out.shapes.is_empty());
        out.textures_delta.clear();
    }

    #[test]
    fn apply_configured_fonts_registers_bold_lyrics_family_and_line_resolution() {
        let ctx = egui::Context::default();
        apply_configured_fonts(&ctx, "");
        let mut has_bold_family = false;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            has_bold_family = ui.fonts(|f| !f.families().is_empty());
        });
        out.textures_delta.clear();
        assert!(has_bold_family);
        assert_eq!(lyrics_bold_font(14.0).family, lyrics_bold_family());

        let (p, r, t) = resolve_lyric_line_texts(
            "夜に駆ける",
            Some("Yoru ni kakeru"),
            Some("Racing into the night"),
            KaraokeLyricMode::Original,
            true,
            true,
        );
        assert_eq!(p, "夜に駆ける");
        assert_eq!(r, Some("Yoru ni kakeru"));
        assert_eq!(t, Some("Racing into the night"));
    }

    #[test]
    fn gallery_grid_and_calendar_and_blink_helpers_are_consistent() {
        let slots8 = gallery_grid_layout(8, 400.0, 160.0, 6.0, 1.0);
        assert_eq!(slots8.len(), 8);
        assert!((slots8[0].1.width() - slots8[7].1.width()).abs() < 1.0);
        assert!(slots8[4].1.top() > slots8[0].1.bottom());

        let (offset, days) = calendar_month_cells(2026, 2);
        assert_eq!(days, 28);
        assert!(offset < 7);
        assert_eq!(step_year_month(2026, 1, -1), (2025, 12));
        assert_eq!(step_year_month(2026, 12, 1), (2027, 1));

        assert!((mascot_blink_open_factor(0.0) - 1.0).abs() < f32::EPSILON);
        assert!(mascot_blink_open_factor(80.0) < 0.15);
        assert!((mascot_blink_open_factor(170.0) - 1.0).abs() < f32::EPSILON);

        let mut hist = VecDeque::new();
        for i in 0..35u32 {
            push_notification_history(
                &mut hist,
                NotificationItem {
                    id: format!("id-{i}"),
                    app_name: "Test".to_owned(),
                    title: format!("Title {i}"),
                    body: String::new(),
                    icon_rgba: None,
                    timestamp: 100 + i as u64,
                },
            );
        }
        assert_eq!(hist.len(), 30);
        assert_eq!(hist.front().map(|n| n.id.as_str()), Some("id-34"));

        let hold = mascot_music_motion(0.25);
        assert!(hold.nod_x.abs() < f32::EPSILON);
        assert!(hold.yepii.abs() < f32::EPSILON);
        let motion = mascot_music_motion(1.65);
        assert!(motion.yepii > 0.0);
        assert!(motion.nod_x.abs() > 0.5 && motion.nod_x.abs() <= 1.0);
        assert!((0.0..=1.0).contains(&motion.pitch_x));

        let gooey_style = SurfaceStyle {
            ear_w: 10.0,
            top_radius: 16,
            bot_radius: 18,
            fill: Color32::BLACK,
            grad_tex: None,
            grain_tex: None,
            accent: Color32::WHITE,
            material: BackgroundMaterial::Solid,
            gooey_t: Some(0.35),
            gooey_idle_w: 190.0,
            scale: 1.0,
        };
        let gooey_mid = build_gooey_drop_surface_mesh(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(310.0, 56.0)),
            0.35,
            &gooey_style,
        );
        assert!(!gooey_mid.vertices.is_empty());
        assert!(!gooey_mid.indices.is_empty());
        assert!(readable_brand_color_for_bg(Color32::from_rgb(0, 120, 212), false).g() > 140);
        assert!(readable_brand_color_for_bg(Color32::from_rgb(245, 245, 250), true).r() < 160);
        assert!(is_light_rgb([245, 242, 236]));
        assert!(!is_light_rgb([16, 16, 20]));
        assert_eq!(
            contrast_fg(Color32::from_rgb(245, 245, 250)),
            Color32::from_rgb(16, 18, 26)
        );
        let (glass_fill, glass_border) = material_surface_colors(
            Color32::from_rgba_unmultiplied(12, 13, 18, 220),
            Color32::from_rgb(96, 175, 255),
            BackgroundMaterial::Glassmorphism,
            false,
        );
        assert!(glass_fill.a() >= 196);
        assert_eq!(glass_border, 0);
        let (notch_light, notch_border) = material_surface_colors(
            Color32::from_rgba_unmultiplied(245, 238, 230, 240),
            Color32::from_rgb(110, 195, 255),
            BackgroundMaterial::FrostedGlass,
            true,
        );
        let [nr, ng, _, _] = notch_light.to_srgba_unmultiplied();
        assert!(nr >= 235 && ng >= 230);
        assert_eq!(notch_border, 0);
        let uv_mesh = build_notch_surface_mesh_uv(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 180.0)),
            10.0,
            18,
            Color32::WHITE,
            Some((
                TextureId::Managed(1),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            )),
        );
        assert!(!uv_mesh.vertices.is_empty());

        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(32.0));
            paint_mascot_music(
                ui.painter(),
                rect,
                Vec2::new(0.4, -0.2),
                0.85,
                Some(Color32::from_rgb(120, 200, 255)),
                Color32::WHITE,
                motion,
            );
        });
        assert!(!out.shapes.is_empty());
        out.textures_delta.clear();
    }
}
