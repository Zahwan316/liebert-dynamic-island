pub mod desktop_clock;
pub mod dock;
pub mod fonts;
mod icons;
mod settings;
#[cfg(not(windows))]
pub mod settings_eframe;
#[cfg(test)]
pub use fonts::apply_configured_fonts;
pub use fonts::apply_taskbar_fonts_light;
pub use fonts::{
    apply_configured_fonts_light, find_bold_sibling_font, load_font_blob, load_font_spec,
    lyrics_bold_family, lyrics_bold_font, ui_bold_font,
};
pub(crate) use icons::NeutralRamp;
pub(crate) use icons::{IconKind, icon_button};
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
use crate::clock::format_clock_with_date;
use crate::config::{
    BackgroundMaterial, Config, IdleDisplayMode, IdlePillIcon, IdlePillModule, KaraokeAnimation,
    KaraokeLyricMode, LyricLayout, SliderShape, TextAlign, ThemeMode,
};
use crate::controls::{ControlsCommand, SystemControlsSnapshot};
use crate::game_guide::{
    GENSHIN_MARKER_CHIPS, GENSHIN_REGIONS, GameGuideGame, GuideBrowserPlacement,
    GuideBrowserSession, VALORANT_AGENTS, VALORANT_MAPS, ValorantGuideResult,
    ValorantSearchOutcome, ValorantSearchSource, build_genshin_map_url,
    build_valorant_fallback_url, open_embedded_app_window, open_external_url,
    spawn_valorant_search,
};
use crate::ipc::{DaemonSnapshot, UiToDaemon};
use crate::lyrics::{LyricsData, LyricsRequest, active_karaoke};
use crate::platform::{
    self, CjkScript, ExtraScript, FullscreenState, HoverPollInput, InstalledFont, MediaCommand,
    MediaTrack, PlatformEvent, RepeatMode,
};
use crate::pomodoro::{PomodoroPhase, PomodoroTimer};
use crate::sound;
use crate::state::{IslandState, IslandVisualState, ListenerStatus, NotificationItem};
use crate::sysmon::{SysmonCommand, SystemMetrics};
use crate::todo::TodoStore;
use crate::tray::{TrayAction, TrayController};
use crate::ui::icons::{
    MascotMusicMotion, SettingsTab, paint_icon, paint_mascot_fx, paint_mascot_music,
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
    GameGuide,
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
            Self::GameGuide => "GAME GUIDE",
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
            Self::GameGuide => IconKind::Gamepad,
            Self::Discord => IconKind::Discord,
            Self::System => IconKind::Cpu,
            Self::Battery => IconKind::Battery,
        }
    }

    /// Idle pill mode synchronized to the tab the user currently opened.
    /// `Overview` (`HOME`) preserves the configured `config.idle_display`, while tabs
    /// without a dedicated idle widget default to `IdleDisplayMode::Clock`.
    fn idle_mode_override(self) -> Option<IdleDisplayMode> {
        match self {
            Self::Overview => None,
            Self::Music => Some(IdleDisplayMode::Lyrics),
            Self::Calendar => Some(IdleDisplayMode::NextEvent),
            Self::Pomodoro => Some(IdleDisplayMode::Pomodoro),
            Self::System => Some(IdleDisplayMode::System),
            Self::Battery => Some(IdleDisplayMode::Battery),
            Self::Notifications
            | Self::Controls
            | Self::Screenshot
            | Self::Todo
            | Self::GameGuide
            | Self::Discord => Some(IdleDisplayMode::Clock),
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
    if config.show_game_guide {
        tabs.push(IslandTab::GameGuide);
    }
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
/// Expanded Game Guide card height while the docked browser tab is visible.
const GUIDE_BROWSER_CARD_HEIGHT: f32 = 452.0;

pub fn permanent_canvas_size(config: &Config) -> Vec2 {
    let s = config.scale;
    let ear_pad = (12.0 * s).ceil() * 2.0;
    let max_card_w = config.expanded_width.max(468.0);
    Vec2::new(
        (max_card_w * s + ear_pad).ceil(),
        (GUIDE_BROWSER_CARD_HEIGHT * s + config.top_offset_px.max(12.0)).ceil(),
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
const OSD_DISPLAY_MS: u64 = 1800;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SystemOsdKind {
    Volume(u8, bool),
    Brightness(u8),
}

#[derive(Debug, Clone, Copy)]
struct SystemOsdState {
    kind: SystemOsdKind,
    started_at: Instant,
    expires_at: Instant,
    fill_frac: f32,
}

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
    album_art_blur_tex: Option<TextureHandle>,
    album_art_blur_key: Option<(Option<u64>, u8)>,
    gradient_tex: Option<TextureHandle>,
    gradient_key: Option<([u8; 4], [u8; 3], bool)>,
    loaded_cjk_scripts: u8,
    loaded_extra_scripts: u8,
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
    tab_swipe_accum: f32,
    tab_swipe_cooldown_until: Option<Instant>,
    tab_swipe_drag_consumed: bool,
    slider_dock_hover: f32,
    volume_popup_open: bool,
    lyrics_volume_popup_open: bool,
    screenshot_hide_until: Option<Instant>,
    controls_modal: Option<ControlsModal>,
    controls_modal_at: Option<Instant>,
    controls_modal_closing: Option<(ControlsModal, Instant)>,
    controls_wifi_pw_target: Option<String>,
    controls_wifi_pw_input: String,
    sys_selected_metric: usize,
    discord: Option<crate::discord::DiscordHandle>,
    discord_snap: crate::discord::DiscordSnapshot,
    discord_config: Option<(String, String, String, String, bool)>,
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
    last_fullscreen_app: String,
    last_fullscreen_is_game: bool,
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
    clock_width_cache: Option<(String, bool, f32, f32)>,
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
    notif_expanded_groups: HashSet<String>,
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
    sys_storage_expanded: bool,
    last_config_idle_display: IdleDisplayMode,
    last_sysmon_enabled: Option<bool>,
    privacy_badge_hovered: bool,
    uses_permanent_canvas: bool,
    tab_swipe_origin: Option<Pos2>,
    #[cfg(not(windows))]
    dock_state: dock::DockRuntimeState,
    guide_game: GameGuideGame,
    guide_game_selected: bool,
    guide_genshin_region: usize,
    guide_genshin_marker_query: String,
    guide_genshin_status: Option<String>,
    guide_val_source: ValorantSearchSource,
    guide_val_agent: String,
    guide_val_map: String,
    guide_val_picker: Option<ValorantFilterPicker>,
    guide_val_query: String,
    guide_val_results: Vec<ValorantGuideResult>,
    guide_val_loading: bool,
    guide_val_error: Option<String>,
    guide_val_fallback_url: Option<String>,
    guide_val_query_id: u64,
    guide_val_tx: mpsc::Sender<ValorantSearchOutcome>,
    guide_val_rx: mpsc::Receiver<ValorantSearchOutcome>,
    guide_browser: Option<GuideBrowserSession>,
    pending_guide_browser: Option<(String, Instant)>,
    guide_browser_opened_at: Option<Instant>,
    mascot_alert_started_at: Option<Instant>,
    expand_entered_at: Option<Instant>,
    osd_state: Option<SystemOsdState>,
    last_osd_sample: Option<(u8, Option<u8>, bool)>,
    dual_activity_anim: f32,
    dual_activity_vel: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValorantFilterPicker {
    Agent,
    Map,
}

#[derive(Debug, Clone, Copy)]
struct GuideThemeStyle {
    accent: Color32,
    text_col: Color32,
    muted: Color32,
    is_light: bool,
    s: f32,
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
        state.set_fullscreen_peek(config.fullscreen_peek);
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
                    config.idle_mascot_gap,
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
        let last_config_idle_display = config.idle_display;
        let (update_tx, update_rx) = mpsc::channel();
        let (guide_val_tx, guide_val_rx) = mpsc::channel();
        dock::register_shared_media_sender(channels.media_cmd_tx.clone());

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
            album_art_blur_tex: None,
            album_art_blur_key: None,
            gradient_tex: None,
            gradient_key: None,
            loaded_cjk_scripts: 0,
            loaded_extra_scripts: 0,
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
            tab_swipe_accum: 0.0,
            tab_swipe_cooldown_until: None,
            tab_swipe_drag_consumed: false,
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
            last_fullscreen_app: String::new(),
            last_fullscreen_is_game: false,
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
            notif_expanded_groups: HashSet::new(),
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
            controls_modal_closing: None,
            controls_wifi_pw_target: None,
            controls_wifi_pw_input: String::new(),
            sys_selected_metric: 2,
            discord: None,
            discord_snap: crate::discord::DiscordSnapshot::default(),
            discord_config: None,
            last_visual_state: IslandVisualState::Idle,
            sys_storage_expanded: false,
            last_config_idle_display,
            last_sysmon_enabled: None,
            privacy_badge_hovered: false,
            uses_permanent_canvas: false,
            tab_swipe_origin: None,
            #[cfg(not(windows))]
            dock_state: dock::DockRuntimeState::default(),
            guide_game: GameGuideGame::default(),
            guide_game_selected: false,
            guide_genshin_region: 0,
            guide_genshin_marker_query: String::new(),
            guide_genshin_status: None,
            guide_val_source: ValorantSearchSource::default(),
            guide_val_agent: VALORANT_AGENTS[0].to_owned(),
            guide_val_map: VALORANT_MAPS[0].to_owned(),
            guide_val_picker: None,
            guide_val_query: String::new(),
            guide_val_results: Vec::new(),
            guide_val_loading: false,
            guide_val_error: None,
            guide_val_fallback_url: None,
            guide_val_query_id: 0,
            guide_val_tx,
            guide_val_rx,
            guide_browser: None,
            pending_guide_browser: None,
            guide_browser_opened_at: None,
            mascot_alert_started_at: None,
            expand_entered_at: None,
            osd_state: None,
            last_osd_sample: None,
            dual_activity_anim: 0.0,
            dual_activity_vel: 0.0,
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
            IdleDisplayMode::Custom => {
                !self.state.paused
                    && self
                        .config
                        .idle_custom_modules
                        .contains(&IdlePillModule::Mascot)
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

    pub fn is_any_fullscreen_active(&self) -> bool {
        self.last_fullscreen_exclusive || self.last_fullscreen_windowed
    }

    fn sync_shared_widget_media(&self, now: Instant) {
        if !(self.config.widget_visualizer_enabled
            || self.config.widget_lyric_enabled
            || self.config.dock_show_media)
        {
            return;
        }
        let mut snap = desktop_clock::SharedWidgetMedia::default();
        if let Some(m) = &self.media {
            snap.active = true;
            snap.playing = m.is_playing;
            snap.title = m.title.clone();
            snap.artist = m.artist.clone();
            snap.position_ms = if m.is_playing {
                m.position_ms + now.saturating_duration_since(m.updated_at).as_millis() as u64
            } else {
                m.position_ms
            };
            if m.duration_ms > 0 {
                snap.position_ms = snap.position_ms.min(m.duration_ms);
            }
            snap.duration_ms = m.duration_ms;
            snap.updated_epoch_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            snap.karaoke_anim = self.config.karaoke_animation;
            if let Some(art) = &m.album_art {
                snap.album_color = art.dominant_rgb;
                let key = format!("{}|{}|{}x{}", m.artist, m.title, art.width, art.height);
                let prev = desktop_clock::read_shared_widget_media();
                if prev.cover_key == key && prev.cover_rgba.is_some() {
                    snap.cover_key = key;
                    snap.cover_rgba = prev.cover_rgba;
                } else if art.width > 0 && art.height > 0 && !art.rgba.is_empty() {
                    // Downsample to 48x48 for lightweight widget/dock cover thumbnails
                    let tw = 48u32.min(art.width as u32);
                    let th = 48u32.min(art.height as u32);
                    let mut out = Vec::with_capacity((tw * th * 4) as usize);
                    for y in 0..th {
                        let sy = (y as usize * art.height) / th as usize;
                        for x in 0..tw {
                            let sx = (x as usize * art.width) / tw as usize;
                            let idx = (sy * art.width + sx) * 4;
                            if idx + 4 <= art.rgba.len() {
                                out.extend_from_slice(&art.rgba[idx..idx + 4]);
                            } else {
                                out.extend_from_slice(&[0, 0, 0, 0]);
                            }
                        }
                    }
                    snap.cover_key = key;
                    snap.cover_rgba = Some((tw, th, out));
                }
            }
            let pos = (snap.position_ms as i64 + self.config.lyric_offset_ms).max(0) as u64;
            if let Some(k) = active_karaoke(&self.lyrics, pos) {
                snap.line_index = k.line_index;
                snap.line_progress_x1000 = (k.progress.clamp(0.0, 1.0) * 1000.0).round() as u16;
                snap.current_line = k.text.to_owned();
                snap.current_romaji = k.romaji.unwrap_or("").to_owned();
                snap.current_translation = k.translation.unwrap_or("").to_owned();
                snap.next_line = k.next_text.unwrap_or("").to_owned();
                if let LyricsData::Synced(lines) = &self.lyrics
                    && k.line_index > 0
                {
                    snap.prev_line = lines[k.line_index - 1].text.clone();
                }
            } else if let LyricsData::Plain(lines) = &self.lyrics
                && !lines.is_empty()
            {
                snap.current_line = lines[0].text.clone();
                snap.current_romaji = lines[0].romaji.clone().unwrap_or_default();
                snap.current_translation = lines[0].translation.clone().unwrap_or_default();
                if let Some(next) = lines.get(1) {
                    snap.next_line = next.text.clone();
                }
            }
        }
        desktop_clock::update_shared_widget_media(snap);
    }

    fn effective_idle_mode(&self) -> IdleDisplayMode {
        if let Some(tab_mode) = self.active_tab.idle_mode_override() {
            return tab_mode;
        }
        if self.config.system_pill_show_fps_in_games && self.system_metrics.game_active {
            return IdleDisplayMode::System;
        }
        let non_game_fps_fallback = self.config.idle_display == IdleDisplayMode::System
            && self.config.system_pill_show_fps_in_games
            && !self.system_metrics.game_active
            && !self.last_fullscreen_is_game;
        let effective = if non_game_fps_fallback {
            IdleDisplayMode::Auto
        } else {
            self.config.idle_display
        };
        match effective {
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
        if self.is_fullscreen_peek_strip() {
            return 0.0;
        }
        let ear_factor = ((self.notch_morph - 0.5) * 2.0).clamp(0.0, 1.0);
        12.0 * self.config.scale * ear_factor
    }

    fn effective_top_offset(&self) -> f32 {
        if self.state.fullscreen_peek && self.state.fullscreen_active {
            return 0.0;
        }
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
            self.mascot_alert_started_at = Some(now);
        }
    }

    fn trigger_system_osd(&mut self, kind: SystemOsdKind, now: Instant) {
        let initial_frac = self.osd_state.map_or(match kind {
            SystemOsdKind::Volume(v, muted) => if muted { 0.0 } else { f32::from(v) / 100.0 },
            SystemOsdKind::Brightness(b) => f32::from(b) / 100.0,
        }, |prev| prev.fill_frac);
        self.osd_state = Some(SystemOsdState {
            kind,
            started_at: now,
            expires_at: now + Duration::from_millis(OSD_DISPLAY_MS),
            fill_frac: initial_frac,
        });
    }

    fn has_dual_activity(&self) -> bool {
        self.state.visual == IslandVisualState::Idle
            && self.state.active.is_none()
            && !self.state.paused
            && !self.is_fullscreen_peek_strip()
            && self.pomodoro.running
            && (self.media.as_ref().is_some_and(|m| m.is_playing)
                || self.osd_state.is_some())
    }

    fn mascot_alert_bounce_dy(&self, now: Instant) -> f32 {
        if self.config.reduced_motion {
            return 0.0;
        }
        let Some(started) = self.mascot_alert_started_at else {
            return 0.0;
        };
        let t = now.saturating_duration_since(started).as_secs_f32();
        if t >= 0.55 {
            return 0.0;
        }
        let s = self.config.scale;
        -4.2 * s * (t * std::f32::consts::TAU * 1.4).sin().abs() * (-5.2 * t).exp()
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

    fn should_hide_for_fullscreen(config: &Config, fs: &FullscreenState, recording: bool) -> bool {
        platform::should_hide_for_fullscreen_state(
            config.hide_in_fullscreen,
            config.hide_in_windowed_fullscreen,
            config.fullscreen_keep_visible_in_games || config.system_pill_show_fps_in_games,
            &config.fullscreen_excluded_apps,
            fs,
            recording,
        )
    }

    fn should_hide_active_fullscreen(&self, fs: &FullscreenState) -> bool {
        if self.active_tab != IslandTab::Overview {
            return false;
        }
        Self::should_hide_for_fullscreen(&self.config, fs, self.controls.recording)
    }

    fn clock_pill_target_size(&self, s: f32) -> Vec2 {
        let with_mascot = self.config.show_idle_mascot && !self.state.paused;
        let h = if with_mascot { 34.0 } else { 30.0 };
        let w = self.clock_auto_width.unwrap_or_else(|| {
            let (time_str, tz_opt) = clock_display_parts(&self.config);
            estimate_clock_pill_width(
                &time_str,
                tz_opt.as_deref(),
                s,
                with_mascot,
                self.config.idle_mascot_gap,
            )
        });
        Vec2::new(w, h * s)
    }

    fn current_fullscreen_state(&self) -> FullscreenState {
        FullscreenState {
            exclusive: self.last_fullscreen_exclusive,
            windowed: self.last_fullscreen_windowed,
            app_name: self.last_fullscreen_app.clone(),
            pid: None,
            is_game: self.last_fullscreen_is_game,
            xwayland: false,
            x11_window_id: None,
        }
    }

    fn external_privacy_padding(&self) -> (f32, f32) {
        let s = self.config.scale;
        let mut pad_x = 0.0f32;
        let mut pad_y = 0.0f32;
        if self.state.visual != IslandVisualState::Expanded
            && !self.state.paused
            && !self.is_fullscreen_peek_strip()
        {
            if self.config.pill_show_privacy_indicators {
                let mic = self.system_metrics.mic_active;
                let cam = self.system_metrics.camera_active;
                if mic || cam {
                    let badge_w = if mic && cam { 53.0 * s } else { 24.0 * s };
                    let gap = 6.0 * s;
                    pad_x += gap + badge_w + 4.0 * s;
                    if self.privacy_badge_hovered {
                        pad_y = 26.0 * s;
                    }
                }
            }
            if self.dual_activity_anim > 0.02 {
                pad_x += (74.0 * s) * self.dual_activity_anim.clamp(0.0, 1.0);
            }
        }
        (pad_x, pad_y)
    }

    fn is_fullscreen_peek_strip(&self) -> bool {
        self.state.fullscreen_peek
            && self.state.fullscreen_active
            && self.state.active.is_none()
            && !self.state.peeking
            && self.state.visual == IslandVisualState::Idle
    }

    fn target_size(&self) -> Vec2 {
        let s = self.config.scale;
        if self.is_fullscreen_peek_strip() {
            return Vec2::new(self.config.idle_width.clamp(140.0, 200.0) * s, 8.0 * s);
        }
        let ear_pad = self.notch_ear_width() * 2.0;
        let mut size = match self.state.visual {
            IslandVisualState::Idle => {
                if self.osd_state.is_some() {
                    Vec2::new(self.config.idle_width.max(236.0) * s, 32.0 * s)
                } else if matches!(self.state.listener_status, ListenerStatus::AccessDenied(_)) {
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
                        IdleDisplayMode::Lyrics => self.clock_pill_target_size(s),
                        IdleDisplayMode::NextEvent if self.config.show_calendar => {
                            let now_utc = chrono::Utc::now().timestamp();
                            if upcoming_events(&self.calendar_events, now_utc, 1).is_empty() {
                                self.clock_pill_target_size(s)
                            } else {
                                Vec2::new(self.config.idle_width.max(220.0) * s, 30.0 * s)
                            }
                        }
                        IdleDisplayMode::NextEvent => self.clock_pill_target_size(s),
                        IdleDisplayMode::Mascot => {
                            Vec2::new(self.config.idle_width.clamp(92.0, 128.0) * s, 38.0 * s)
                        }
                        IdleDisplayMode::Clock => self.clock_pill_target_size(s),
                        IdleDisplayMode::Minimal => {
                            let h = if self.config.show_idle_mascot && !self.state.paused {
                                34.0
                            } else {
                                30.0
                            };
                            Vec2::new(self.config.idle_width * s, h * s)
                        }
                        IdleDisplayMode::System => {
                            if self.config.system_pill_show_fps_in_games
                                && self.system_metrics.game_active
                            {
                                Vec2::new(self.config.idle_width.max(304.0) * s, 32.0 * s)
                            } else {
                                Vec2::new(self.config.idle_width.max(158.0) * s, 30.0 * s)
                            }
                        }
                        IdleDisplayMode::Custom => self.custom_pill_target_size(s),
                        _ => Vec2::new(self.config.idle_width * s, 30.0 * s),
                    }
                }
            }
            IslandVisualState::Compact => Vec2::new(372.0 * s, 76.0 * s),
            IslandVisualState::Expanded => {
                // One width for every expanded tab: switching tabs must not shift the card
                // sideways. Active notifications get a focused split card height; regular tabs
                // include a 22pt bottom strip for the interactive slider dot dock.
                let h = if self.state.active.is_some() {
                    142.0
                } else if self.active_tab == IslandTab::Music && self.media.is_some() {
                    336.0
                } else if self.active_tab == IslandTab::Overview {
                    230.0
                } else if self.active_tab == IslandTab::System {
                    if self.sys_storage_expanded {
                        372.0
                    } else {
                        260.0
                    }
                } else if self.active_tab == IslandTab::GameGuide {
                    if self.guide_browser.is_some() || self.pending_guide_browser.is_some() {
                        GUIDE_BROWSER_CARD_HEIGHT
                    } else {
                        276.0
                    }
                } else if self.active_tab == IslandTab::Todo
                    || self.active_tab == IslandTab::Notifications
                {
                    236.0
                } else if matches!(
                    self.active_tab,
                    IslandTab::Calendar | IslandTab::Controls | IslandTab::Discord
                ) {
                    224.0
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
        if self.loaded_cjk_scripts == 0b11 && self.loaded_extra_scripts == 0b111 {
            return;
        }
        let mut need_jp_han = false;
        let mut need_kr = false;
        let mut need_emoji = false;
        let mut need_symbols = false;
        let mut need_thai = false;
        for ch in text.chars() {
            match ch as u32 {
                0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => need_kr = true,
                0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF => need_jp_han = true,
                0x0E00..=0x0E7F => need_thai = true,
                0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0xFE0F => need_emoji = true,
                0x2000..=0x2BFF if !matches!(ch, '·' | '•' | '–' | '—' | '…' | '×') => {
                    need_symbols = true
                }
                _ => {}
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
        if need_emoji && (self.loaded_extra_scripts & 0b001) == 0 {
            self.loaded_extra_scripts |= 0b001;
            for spec in platform::extra_fallback_fonts_for(ExtraScript::Emoji) {
                load_font_spec(ctx, &spec, FontPriority::Lowest);
            }
        }
        if need_symbols && (self.loaded_extra_scripts & 0b010) == 0 {
            self.loaded_extra_scripts |= 0b010;
            for spec in platform::extra_fallback_fonts_for(ExtraScript::Symbols) {
                load_font_spec(ctx, &spec, FontPriority::Lowest);
            }
        }
        if need_thai && (self.loaded_extra_scripts & 0b100) == 0 {
            self.loaded_extra_scripts |= 0b100;
            for spec in platform::extra_fallback_fonts_for(ExtraScript::Thai) {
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
            LyricsData::Synced(lines) => lines
                .iter()
                .flat_map(|l| {
                    std::iter::once(l.text.clone())
                        .chain(l.romaji.clone())
                        .chain(l.translation.clone())
                })
                .collect(),
            LyricsData::Plain(lines) => lines
                .iter()
                .flat_map(|l| {
                    std::iter::once(l.text.clone())
                        .chain(l.romaji.clone())
                        .chain(l.translation.clone())
                })
                .collect(),
            _ => return,
        };
        for text in lines_iter {
            self.ensure_cjk_font_loaded_for_text(ctx, &text);
            if self.loaded_cjk_scripts == 0b11 && self.loaded_extra_scripts == 0b111 {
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

    fn lyric_fetch_opts(&self) -> (bool, bool, KaraokeLyricMode, bool, String, crate::config::LyricSource) {
        (
            self.config.show_lyrics,
            self.config.romaji_lyrics,
            self.config.karaoke_lyric_mode,
            self.config.translate_lyrics,
            self.config.lyric_translate_lang.clone(),
            self.config.lyric_source,
        )
    }

    fn needs_lyrics_translation(&self) -> bool {
        (self.config.translate_lyrics
            || self.config.karaoke_lyric_mode == KaraokeLyricMode::Translate)
            && !self.config.lyric_translate_lang.trim().is_empty()
    }

    fn request_lyrics_for_current(&mut self) {
        if !self.config.show_lyrics {
            self.lyrics = LyricsData::NotFound;
            self.lyric_height_cache = None;
            return;
        }
        let Some((artist, title)) = self.last_lyrics_key.clone() else {
            return;
        };
        let translate_lang = self
            .needs_lyrics_translation()
            .then(|| self.config.lyric_translate_lang.clone());
        let duration_secs = self
            .media
            .as_ref()
            .and_then(|m| (m.duration_ms > 0).then_some(m.duration_ms / 1000));
        self.lyrics = LyricsData::Loading;
        self.lyric_height_cache = None;
        self.cjk_scanned_key = None;
        let _ = self.channels.lyrics_req_tx.send(LyricsRequest {
            artist,
            title,
            duration_secs,
            translate_lang,
            need_romaji: self.config.romaji_lyrics
                || self.config.karaoke_lyric_mode == KaraokeLyricMode::Romaji,
            source: self.config.lyric_source,
        });
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn system_metrics(&self) -> &SystemMetrics {
        &self.system_metrics
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn config(&self) -> &Config {
        &self.config
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn config_mut(&mut self) -> &mut Config {
        &mut self.config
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
            k.translation
                .filter(|t| !t.trim().eq_ignore_ascii_case(main_text.trim()))
                .map(str::to_owned)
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
                        self.ensure_cjk_font_loaded_for_text(ctx, &item.title);
                        self.ensure_cjk_font_loaded_for_text(ctx, &item.body);
                        self.record_notification(item, now);
                    }
                }
                PlatformEvent::Removed(id) => self.state.remove_by_id(&id, now),
                PlatformEvent::Status(status) => {
                    self.state.listener_status = status;
                    status_changed = true;
                }
                PlatformEvent::Fullscreen(fs_state) => {
                    platform::update_foreground_cache(fs_state.clone());
                    self.last_fullscreen_exclusive = fs_state.exclusive;
                    self.last_fullscreen_windowed = fs_state.windowed;
                    self.last_fullscreen_app = fs_state.app_name;
                    self.last_fullscreen_is_game = fs_state.is_game;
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
                    let key_matches = self.last_lyrics_key.as_ref().is_some_and(|(a, t)| {
                        a.trim().eq_ignore_ascii_case(artist.trim())
                            && t.trim().eq_ignore_ascii_case(title.trim())
                    });
                    if media_matches && key_matches {
                        // Progressive enrichment sends the same lines with more fields filled
                        // in. Keep the measured layout and font scan when the text is unchanged
                        // so partial updates do not flicker or re-scan every batch.
                        let same_lines = match (&self.lyrics, &lyrics) {
                            (LyricsData::Synced(a), LyricsData::Synced(b)) => {
                                a.len() == b.len()
                                    && a.iter().zip(b.iter()).all(|(x, y)| x.text == y.text)
                            }
                            (LyricsData::Plain(a), LyricsData::Plain(b)) => {
                                a.len() == b.len()
                                    && a.iter().zip(b.iter()).all(|(x, y)| x.text == y.text)
                            }
                            _ => false,
                        };
                        self.lyrics = lyrics;
                        if !same_lines {
                            self.lyric_height_cache = None;
                            self.cjk_scanned_key = None;
                        }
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
                PlatformEvent::PrivacyActivity {
                    mic_active,
                    camera_active,
                } => {
                    self.system_metrics.mic_active = mic_active;
                    self.system_metrics.camera_active = camera_active;
                }
            }
        }
        self.sync_shared_widget_media(now);

        let want_controls_polling =
            matches!(self.active_tab, IslandTab::Controls | IslandTab::Screenshot);
        if want_controls_polling != self.controls_polling_active {
            self.controls_polling_active = want_controls_polling;
            if let Some(tx) = self.channels.controls_cmd_tx.as_ref() {
                let _ = tx.send(ControlsCommand::SetPollingActive(want_controls_polling));
            }
        }

        if let Some(rx) = self.channels.controls_snap_rx.as_ref() {
            let mut latest_snap = None;
            while let Ok(snap) = rx.try_recv() {
                latest_snap = Some(snap);
            }
            if let Some(snap) = latest_snap {
                if let Some((prev_v, prev_b, prev_m)) = self.last_osd_sample {
                    if snap.muted != prev_m || snap.volume_pct != prev_v {
                        self.trigger_system_osd(
                            SystemOsdKind::Volume(snap.volume_pct, snap.muted),
                            now,
                        );
                    } else if snap.brightness_pct != prev_b
                        && let Some(b) = snap.brightness_pct
                    {
                        self.trigger_system_osd(SystemOsdKind::Brightness(b), now);
                    }
                }
                self.last_osd_sample = Some((snap.volume_pct, snap.brightness_pct, snap.muted));
                self.controls = snap;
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
                UpdateWorkerMsg::InstallProgress(progress) => {
                    self.update_status = Some(progress.status_text());
                }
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
        while let Ok(outcome) = self.guide_val_rx.try_recv() {
            if outcome.query_id == self.guide_val_query_id {
                self.guide_val_loading = false;
                self.guide_val_fallback_url = Some(outcome.fallback_url);
                self.guide_val_error = outcome.error;
                self.guide_val_results = outcome.results;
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
            self.lyric_height_cache = None;
            self.cjk_scanned_key = None;
            self.ensure_cjk_fonts_for_lyrics(ctx);
            let missing_tr = self.needs_lyrics_translation()
                && match &self.lyrics {
                    LyricsData::Synced(lines) => {
                        !lines.is_empty() && lines.iter().all(|l| l.translation.is_none())
                    }
                    LyricsData::Plain(lines) => {
                        !lines.is_empty() && lines.iter().all(|l| l.translation.is_none())
                    }
                    _ => false,
                };
            if missing_tr {
                self.request_lyrics_for_current();
            }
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
        platform::update_foreground_cache(snap.fullscreen.clone());
        self.last_fullscreen_exclusive = snap.fullscreen.exclusive;
        self.last_fullscreen_windowed = snap.fullscreen.windowed;
        self.last_fullscreen_app = snap.fullscreen.app_name;
        self.last_fullscreen_is_game = snap.fullscreen.is_game;
        self.sync_shared_widget_media(now);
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
            self.album_art_blur_tex = None;
            self.album_art_blur_key = None;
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
        let key_changed = self.album_art_key.as_ref().is_none_or(|prev| {
            prev.0 != track.artist || prev.1 != track.title || prev.2 != art_key
        });
        if key_changed {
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

        let blur_px = self.config.lyrics_album_blur.min(40);
        let showing_music_expanded =
            self.state.visual == IslandVisualState::Expanded && self.active_tab == IslandTab::Music;
        let need_blur = showing_music_expanded
            && self.config.expanded_lyrics_album_background
            && self.config.show_lyrics
            && blur_px > 0;
        if let (true, Some(art), Some(hash)) = (need_blur, track.album_art.as_ref(), art_key) {
            let want_key = (Some(hash), blur_px);
            if self.album_art_blur_key != Some(want_key) || self.album_art_blur_tex.is_none() {
                let ([bw, bh], blurred_rgba) =
                    blur_album_cover_rgba(&art.rgba, art.width, art.height, blur_px);
                let img = ColorImage::from_rgba_unmultiplied([bw, bh], &blurred_rgba);
                if let Some(tex) = &mut self.album_art_blur_tex {
                    tex.set(img, TextureOptions::LINEAR);
                } else {
                    self.album_art_blur_tex =
                        Some(ctx.load_texture("album_art_blur", img, TextureOptions::LINEAR));
                }
                self.album_art_blur_key = Some(want_key);
            }
        } else {
            self.album_art_blur_tex = None;
            self.album_art_blur_key = None;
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

    fn sysmon_should_poll(&self) -> bool {
        let custom_needs_sysmon = self.effective_idle_mode() == IdleDisplayMode::Custom
            && self.config.idle_custom_modules.iter().any(|m| {
                matches!(
                    m,
                    IdlePillModule::Battery
                        | IdlePillModule::Temperature
                        | IdlePillModule::Usage
                        | IdlePillModule::Fps
                        | IdlePillModule::Network
                )
            });
        self.config.taskbar_monitor_enabled
            || custom_needs_sysmon
            || matches!(
                self.effective_idle_mode(),
                IdleDisplayMode::System | IdleDisplayMode::Battery
            )
            || (self.config.system_pill_show_fps_in_games
                && (self.system_metrics.game_active || self.last_fullscreen_is_game))
            || (self.state.visual == IslandVisualState::Expanded
                && matches!(self.active_tab, IslandTab::System | IslandTab::Battery))
    }

    fn push_sysmon_config_if_needed(&mut self, force: bool) {
        let enabled = self.sysmon_should_poll();
        if !force && self.last_sysmon_enabled == Some(enabled) {
            return;
        }
        self.last_sysmon_enabled = Some(enabled);
        if let Some(tx) = &self.channels.sysmon_cmd_tx {
            let _ = tx.send(SysmonCommand::SetConfig {
                enabled,
                interval_ms: self.config.taskbar_interval_ms,
                collect_disk: self.config.taskbar_show_disk,
                collect_net: self.config.taskbar_show_network,
            });
        }
    }

    fn sync_discord_worker(&mut self, ctx: &egui::Context) {
        if !self.config.show_discord_tab {
            return;
        }
        let client_id = self.config.discord_client_id.trim().to_owned();
        let configured = !client_id.is_empty();
        let want_cfg = (
            client_id,
            self.config.discord_client_secret.clone(),
            self.config.discord_redirect_uri.clone(),
            self.config.discord_access_token.clone(),
            self.config.discord_auto_link,
        );
        if self.discord_config.as_ref() != Some(&want_cfg) {
            if let Some(handle) = &self.discord {
                let _ = handle
                    .cmd_tx
                    .send(crate::discord::DiscordCommand::UpdateConfig {
                        client_id: want_cfg.0.clone(),
                        client_secret: want_cfg.1.clone(),
                        redirect_uri: want_cfg.2.clone(),
                        access_token: want_cfg.3.clone(),
                        auto_link: want_cfg.4,
                    });
                if !configured {
                    let _ = handle
                        .cmd_tx
                        .send(crate::discord::DiscordCommand::Disconnect);
                }
            }
            self.discord_config = Some(want_cfg);
        }
        if (configured || self.config.discord_auto_link) && self.discord.is_none() {
            let wake_ctx = ctx.clone();
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
            self.discord = Some(crate::discord::DiscordHandle::spawn(
                self.config.discord_client_id.clone(),
                self.config.discord_client_secret.clone(),
                self.config.discord_redirect_uri.clone(),
                self.config.discord_access_token.clone(),
                self.config.discord_auto_link,
                wake,
            ));
        }
        let mut token_update: Option<String> = None;
        if let Some(handle) = &self.discord {
            while let Ok(mut snap) = handle.snap_rx.try_recv() {
                if let Some(tok) = snap.saved_access_token.take() {
                    token_update = Some(tok);
                }
                self.discord_snap = snap;
            }
        }
        if let Some(tok) = token_update
            && self.config.discord_access_token != tok
        {
            self.config.discord_access_token = tok.clone();
            self.config.discord_username = if tok.is_empty() {
                String::new()
            } else {
                self.discord_snap.username.clone().unwrap_or_default()
            };
            self.discord_config = Some((
                self.config.discord_client_id.trim().to_owned(),
                self.config.discord_client_secret.clone(),
                self.config.discord_redirect_uri.clone(),
                self.config.discord_access_token.clone(),
                self.config.discord_auto_link,
            ));
            let _ = self.config.save();
            if let Some(tx) = &self.channels.daemon_tx {
                let _ = tx.send(UiToDaemon::ConfigSaved(self.config.clone()));
            }
        }
    }

    fn sync_runtime_config(
        &mut self,
        ctx: &egui::Context,
        prev_lyric_opts: (bool, bool, KaraokeLyricMode, bool, String, crate::config::LyricSource),
        now: Instant,
    ) {
        if !visible_tabs(&self.config).contains(&self.active_tab) {
            self.active_tab = IslandTab::Overview;
        }
        if self.config.idle_display != self.last_config_idle_display {
            self.last_config_idle_display = self.config.idle_display;
            self.active_tab = IslandTab::Overview;
        }
        self.push_sysmon_config_if_needed(true);
        if self.lyric_fetch_opts() != prev_lyric_opts {
            self.request_lyrics_for_current();
        }
        if self.config.font_name != self.applied_font_name {
            self.applied_font_name = self.config.font_name.clone();
            apply_configured_fonts_light(ctx, &self.applied_font_name);
            self.bold_fonts_loaded = false;
            self.loaded_cjk_scripts = 0;
            self.loaded_extra_scripts = 0;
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
        self.state.set_fullscreen_peek(self.config.fullscreen_peek);
        let fs_state = self.current_fullscreen_state();
        self.state
            .set_fullscreen_active(self.should_hide_active_fullscreen(&fs_state));
        self.state
            .set_collapse_timeout(Duration::from_secs(self.config.collapse_timeout_secs));
        if let Some(tray) = &self.tray {
            tray.set_auto_hide_checked(self.config.auto_hide_when_idle);
            tray.update_dock_mode(self.config.notch_dock_mode);
        }
    }

    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    pub fn apply_external_config(&mut self, cfg: Config, ctx: &egui::Context) {
        let prev_lyric_opts = self.lyric_fetch_opts();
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
        let (next_morph, next_morph_vel) = if self.config.reduced_motion {
            let alpha = (dt / 0.12).min(1.0);
            (self.notch_morph + (target_morph - self.notch_morph) * alpha, 0.0)
        } else {
            step_spring(
                self.notch_morph,
                self.notch_morph_vel,
                target_morph,
                18.0,
                1.0,
                dt,
            )
        };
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

        let fs_state = self.current_fullscreen_state();
        let fs = self.should_hide_active_fullscreen(&fs_state);
        let fs_changed = self.state.set_fullscreen_active(fs);
        self.sync_discord_worker(ctx);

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
        let peek_mode = self.state.fullscreen_peek
            && self.state.fullscreen_active
            && self.state.active.is_none()
            && self.state.visual == IslandVisualState::Idle;
        let raw_hovered = if self.state.hide_in_fullscreen
            && self.state.fullscreen_active
            && self.state.active.is_none()
            && !self.state.fullscreen_peek
        {
            false
        } else if cfg!(windows) {
            let top_trigger = platform::is_cursor_in_top_trigger(top_y, trigger_w, ppp);
            if !self.last_visible {
                top_trigger.unwrap_or(false)
            } else {
                let pill_x = ((screen_w - self.current_size.x) * 0.5).max(0.0);
                let pad = if peek_mode {
                    10.0
                } else if self.state.hovered {
                    8.0
                } else {
                    2.0
                };
                let over_pill = platform::is_cursor_in_screen_rect(
                    ((pill_x - pad) * ppp) as i32,
                    ((top_y - pad) * ppp).max(0.0) as i32,
                    ((pill_x + self.current_size.x + pad) * ppp) as i32,
                    ((top_y + self.current_size.y + pad) * ppp) as i32,
                )
                .unwrap_or(self.last_egui_hovered);
                over_pill || ((self.state.hovered || peek_mode) && top_trigger.unwrap_or(false))
            }
        } else {
            let pointer_busy = ctx.input(|i| i.pointer.any_down());
            let privacy_only_hover = self.privacy_badge_hovered
                && !self.last_egui_hovered
                && self.state.visual == IslandVisualState::Idle;
            let ctx_hovered = !privacy_only_hover
                && (external_hovered
                    || self.last_egui_hovered
                    || ctx.input(|i| i.pointer.hover_pos().is_some()));
            let over = platform::detect_overlay_hover(HoverPollInput {
                window_title: WINDOW_TITLE,
                ctx_hovered,
                pointer_busy,
                currently_hovered: self.state.hovered,
                visible: self.last_visible,
                animating: is_animating_prev || morphing,
                top_offset_px: top_y,
                trigger_width_px: trigger_w,
                pixels_per_point: ppp,
            });
            over || (peek_mode
                && platform::is_cursor_in_top_trigger(top_y, trigger_w, ppp).unwrap_or(false))
        };

        self.state.set_peeking(raw_hovered);
        let mut hover_dwell_until: Option<Instant> = None;
        let hovered = if self.guide_browser.is_some() || self.pending_guide_browser.is_some() {
            // The attached browser tab lives outside the Island window, so hovering it would
            // otherwise collapse the card behind the page. Keep the card expanded until the
            // user closes the tab or switches away from Game Guide.
            true
        } else if self.state.hovered {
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
        self.push_sysmon_config_if_needed(false);

        if self.state.visual != self.last_visual_state {
            let prev_v = self.last_visual_state;
            self.last_visual_state = self.state.visual;
            if self.state.visual == IslandVisualState::Expanded {
                self.expand_entered_at = Some(now);
            } else {
                self.expand_entered_at = None;
            }
            if prev_v == IslandVisualState::Expanded && self.state.visual == IslandVisualState::Idle
            {
                self.close_game_guide_browser();
                self.lyric_height_cache = None;
                self.pending_tab_switch = None;
                self.guide_val_picker = None;
                ctx.forget_all_images();
                platform::trim_heap();
            }
        }
        if let Some(mut osd) = self.osd_state {
            if now >= osd.expires_at || self.state.visual != IslandVisualState::Idle || self.state.active.is_some() {
                self.osd_state = None;
            } else {
                let target_frac = match osd.kind {
                    SystemOsdKind::Volume(v, muted) => if muted { 0.0 } else { f32::from(v) / 100.0 },
                    SystemOsdKind::Brightness(b) => f32::from(b) / 100.0,
                };
                let speed = if self.config.reduced_motion { 26.0 } else { 18.0 };
                osd.fill_frac += (target_frac - osd.fill_frac) * (1.0 - (-speed * dt).exp());
                self.osd_state = Some(osd);
            }
        }
        let dual_target = if self.has_dual_activity() { 1.0 } else { 0.0 };
        let (next_da, next_da_vel) = if self.config.reduced_motion {
            let alpha = (dt / 0.12).min(1.0);
            (self.dual_activity_anim + (dual_target - self.dual_activity_anim) * alpha, 0.0)
        } else {
            step_spring(self.dual_activity_anim, self.dual_activity_vel, dual_target, 22.0, 0.72, dt)
        };
        self.dual_activity_anim = next_da.clamp(0.0, 1.08);
        self.dual_activity_vel = if (dual_target - self.dual_activity_anim).abs() < 0.005 && next_da_vel.abs() < 0.02 {
            self.dual_activity_anim = dual_target;
            0.0
        } else {
            next_da_vel
        };
        let dual_animating = (dual_target - self.dual_activity_anim).abs() >= 0.005 || self.dual_activity_vel.abs() >= 0.02;
        if let Some(alert_at) = self.mascot_alert_started_at
            && now.saturating_duration_since(alert_at) >= Duration::from_millis(550)
        {
            self.mascot_alert_started_at = None;
        }
        if let Some((ref url, requested_at)) = self.pending_guide_browser {
            let morph_ready = self.config.reduced_motion
                || (self.state.visual == IslandVisualState::Expanded
                    && self.current_size.y >= (GUIDE_BROWSER_CARD_HEIGHT - 8.0) * self.config.scale)
                || now.saturating_duration_since(requested_at) >= Duration::from_millis(380);
            if morph_ready {
                let target_url = url.clone();
                self.pending_guide_browser = None;
                self.spawn_guide_browser_now(&target_url, ctx, now);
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
            if !visible {
                self.album_art_blur_tex = None;
                platform::trim_heap();
            }
        }
        if self.state.visual != IslandVisualState::Expanded && self.album_art_blur_tex.is_some() {
            self.album_art_blur_tex = None;
            platform::trim_heap();
        }
        if mode == OverlayBackendMode::Eframe {
            // While the docked browser tab is open it has to stay above this always-on-top
            // overlay, otherwise re-raising the Island would paint the card over the page.
            let guide_browser_active = self.guide_browser.is_some();
            if became_visible {
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
                if !guide_browser_active {
                    platform::ensure_overlay_topmost(WINDOW_TITLE, true);
                }
            } else if visible
                && !guide_browser_active
                && !(self.state.hide_in_fullscreen && self.state.fullscreen_active)
            {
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

        let mut target = self.target_size();
        // Hover Anticipation (Item 4): subtle +4.5% width & +2px height micro-expansion before click/expand
        if raw_hovered
            && self.state.visual != IslandVisualState::Expanded
            && !self.config.reduced_motion
        {
            target.x = (target.x * 1.045).round();
            target.y = (target.y + 2.0 * self.config.scale).round();
        }
        if became_visible {
            if self.config.reduced_motion {
                self.current_size = target;
            } else {
                let s = self.config.scale;
                self.current_size = Vec2::new(
                    (target.x * 0.78).max(48.0 * s),
                    (target.y * 0.62).max(18.0 * s),
                );
            }
            self.size_velocity = Vec2::ZERO;
        }
        let expanding_x = target.x > self.current_size.x + 1.0;
        let expanding_y = target.y > self.current_size.y + 1.0;
        // Critically damped ease-out (zeta = 1.0) settles cleanly without bouncy overshoot.
        let (omega_x, zeta_x) = if expanding_x {
            (20.0, 1.0)
        } else {
            (18.5, 1.0)
        };
        let (omega_y, zeta_y) = if expanding_y {
            (18.5, 1.0)
        } else {
            (17.0, 1.0)
        };

        let (nx, vx, ny, vy) = if self.config.reduced_motion {
            let alpha = (dt / 0.12).min(1.0);
            (
                self.current_size.x + (target.x - self.current_size.x) * alpha,
                0.0,
                self.current_size.y + (target.y - self.current_size.y) * alpha,
                0.0,
            )
        } else {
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
            (nx, vx, ny, vy)
        };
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

        self.uses_permanent_canvas = mode == OverlayBackendMode::Eframe && cfg!(windows);
        let (priv_pad_x, priv_pad_y) = self.external_privacy_padding();
        let rounded_size = Vec2::new(
            (self.current_size.x + priv_pad_x * 2.0).round(),
            (self.current_size.y + priv_pad_y).round(),
        );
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
            && (self.effective_idle_mode() == IdleDisplayMode::Clock
                || (self.effective_idle_mode() == IdleDisplayMode::Custom
                    && self
                        .config
                        .idle_custom_modules
                        .contains(&IdlePillModule::Clock)))
            && self.config.clock_show_seconds;
        let pomodoro_running = self.pomodoro.running;
        let battery_charging_animating = self.active_tab == IslandTab::Battery
            && self.system_metrics.battery.is_some_and(|bat| {
                matches!(
                    bat.status,
                    crate::battery::BatteryStatus::Charging | crate::battery::BatteryStatus::Full
                )
            });
        let idle_battery_animating = visible
            && !self.state.paused
            && self.state.visual == IslandVisualState::Idle
            && self.effective_idle_mode() == IdleDisplayMode::Battery
            && self.system_metrics.battery.is_some();

        let notif_countdown_animating = visible
            && self.state.active.is_some()
            && !self.state.hovered
            && self.state.collapse_remaining_frac(now).is_some();
        let dock_animating = self.slider_dock_hover > 0.01 && self.slider_dock_hover < 0.99;

        let privacy_pulse = visible
            && self.config.pill_show_privacy_indicators
            && !self.state.paused
            && (self.system_metrics.mic_active || self.system_metrics.camera_active);
        let osd_animating = self.osd_state.is_some();
        let mascot_alerting = self.mascot_alert_started_at.is_some();
        let expand_animating = self
            .expand_entered_at
            .is_some_and(|st| now.saturating_duration_since(st) < Duration::from_millis(240));
        let browser_shimmering = self.pending_guide_browser.is_some()
            || self
                .guide_browser_opened_at
                .is_some_and(|st| now.saturating_duration_since(st) < Duration::from_millis(1600));
        let mut repaint_after = if animating
            || morphing
            || vis_animating
            || hover_changed
            || fs_changed
            || pill_lyric_animating
            || tab_switching
            || gooey_animating
            || dock_animating
            || privacy_pulse
            || osd_animating
            || dual_animating
            || mascot_alerting
            || expand_animating
            || browser_shimmering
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
        } else if idle_battery_animating {
            Duration::from_millis(40)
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

        if self.config.dock_enabled {
            let mut counts: std::collections::HashMap<String, usize> =
                std::collections::HashMap::new();
            if let Some(active) = &self.state.active {
                *counts.entry(active.app_name.clone()).or_insert(0) += 1;
            }
            for item in &self.state.queue {
                *counts.entry(item.app_name.clone()).or_insert(0) += 1;
            }
            dock::update_shared_dock_notifications(counts);
            dock::update_shared_dock_calendar(self.calendar_events.clone());
        }

        if dock::take_dock_open_settings_request() {
            self.show_settings = true;
            self.settings_focus_requested = true;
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
            if !typing {
                let scroll = ui.input(|i| i.smooth_scroll_delta);
                let ready = self
                    .tab_swipe_cooldown_until
                    .is_none_or(|until| now >= until);
                if ready && scroll.x.abs() > 1.0 && scroll.x.abs() >= scroll.y.abs() * 1.25 {
                    self.tab_swipe_accum += scroll.x;
                    if self.tab_swipe_accum.abs() >= 70.0 * self.config.scale {
                        let dir = if self.tab_swipe_accum < 0.0 { 1 } else { -1 };
                        let next = navigate_tab(self.active_tab, dir, &self.config);
                        self.tab_swipe_accum = 0.0;
                        self.tab_swipe_cooldown_until = Some(now + Duration::from_millis(260));
                        self.switch_tab(next, dir as f32, &ctx);
                    }
                } else if scroll.length_sq() > 0.01 {
                    self.tab_swipe_accum *= 0.6;
                    if self.tab_swipe_accum.abs() < 0.5 {
                        self.tab_swipe_accum = 0.0;
                    }
                }
            }
        } else {
            self.tab_swipe_accum = 0.0;
            self.tab_swipe_drag_consumed = false;
            // Postel's Law + Item 20: scroll wheel over the Idle pill adjusts system volume & opens OSD morph.
            if self.state.visual == IslandVisualState::Idle
                && self.state.active.is_none()
                && self.last_egui_hovered
            {
                let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() >= 1.5 {
                    let step = if scroll_y > 0.0 { 3i16 } else { -3i16 };
                    let next_vol = (self.controls.volume_pct as i16 + step).clamp(0, 100) as u8;
                    self.controls.volume_pct = next_vol;
                    if next_vol > 0 {
                        self.controls.muted = false;
                    }
                    self.last_osd_sample =
                        Some((self.controls.volume_pct, self.controls.brightness_pct, self.controls.muted));
                    self.trigger_system_osd(
                        SystemOsdKind::Volume(self.controls.volume_pct, self.controls.muted),
                        now,
                    );
                    if let Some(tx) = &self.channels.controls_cmd_tx {
                        let _ = tx.send(ControlsCommand::SetVolume(next_vol));
                    }
                }
            }
        }
        if (self.guide_browser.is_some() || self.pending_guide_browser.is_some())
            && ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.close_game_guide_browser();
        }

        if self.effective_idle_mode() == IdleDisplayMode::Clock {
            let s = self.config.scale;
            let with_mascot = self.config.show_idle_mascot && !self.state.paused;
            let (time_str, tz_opt) = clock_display_parts(&self.config);
            let stable_time = stabilized_clock_measure_text(&time_str);
            let mascot_gap = self.config.idle_mascot_gap;
            if self
                .clock_width_cache
                .as_ref()
                .is_none_or(|(cached, cached_m, cached_gap, _)| {
                    cached != &stable_time
                        || *cached_m != with_mascot
                        || (*cached_gap - mascot_gap).abs() > 0.05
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
                    (20.0 * s) + (mascot_gap.max(0.0) * s)
                } else {
                    (4.2 * s) * 4.0
                };
                let chrome_and_pad = 26.0 + 16.0 * s;
                let measured = (lead_and_gap + text_w + chrome_and_pad)
                    .ceil()
                    .max(96.0 * s);
                self.clock_width_cache = Some((stable_time, with_mascot, mascot_gap, measured));
            }
            let measured = self
                .clock_width_cache
                .as_ref()
                .map(|(_, _, _, w)| *w)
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

        if !allow_inline_settings {
            self.installed_fonts = None;
        }
        let ear_w = self.notch_ear_width();
        let vis = self.visibility_anim.clamp(0.0, 1.0);
        if vis <= 0.005 {
            self.privacy_badge_hovered = false;
        }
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
                        let card_y = if self.uses_permanent_canvas {
                            canvas.top() + top_y + slide_y
                        } else {
                            canvas.top() + slide_y
                        };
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
                        let [br, bg, bb, ba] = if self.config.custom_card_bg_enabled {
                            self.config.custom_card_bg_color
                        } else {
                            self.config.bg_color
                        };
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
                        let has_album_backdrop = self.config.expanded_lyrics_album_background
                            && self.config.show_lyrics
                            && self
                                .album_art_blur_tex
                                .as_ref()
                                .or(self.album_art_tex.as_ref())
                                .is_some();
                        let [sr, sg, sb] = if is_light_color(self.text_color32()) {
                            [
                                lerp_u8(br, 8, 0.65),
                                lerp_u8(bg, 10, 0.65),
                                lerp_u8(bb, 15, 0.65),
                            ]
                        } else {
                            [
                                lerp_u8(br, 244, 0.65),
                                lerp_u8(bg, 246, 0.65),
                                lerp_u8(bb, 250, 0.65),
                            ]
                        };
                        if has_album_backdrop
                            && let Some(tex) = self
                                .album_art_blur_tex
                                .as_ref()
                                .or(self.album_art_tex.as_ref())
                        {
                            let cover_tint = Color32::from_rgba_unmultiplied(
                                255,
                                255,
                                255,
                                (236.0 * vis).round() as u8,
                            );
                            let dim_frac = (f32::from(self.config.lyrics_album_dim.min(85))
                                / 100.0)
                                .clamp(0.0, 0.85);
                            let scrim_alpha = (dim_frac * 255.0 * vis).round() as u8;
                            let scrim_col =
                                Color32::from_rgba_unmultiplied(sr, sg, sb, scrim_alpha);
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
                        let [br, bg, bb, ba] = if self.config.custom_card_bg_enabled
                            && self.state.visual == IslandVisualState::Expanded
                        {
                            self.config.custom_card_bg_color
                        } else {
                            self.config.bg_color
                        };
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
                        let enter_t = if self.state.visual == IslandVisualState::Expanded {
                            self.expand_entered_at.map_or(1.0, |st| {
                                let dur = if self.config.reduced_motion { 0.12 } else { 0.22 };
                                (now.saturating_duration_since(st).as_secs_f32() / dur).clamp(0.0, 1.0)
                            })
                        } else {
                            1.0
                        };
                        let blur_scale = if self.state.visual == IslandVisualState::Expanded
                            && !self.config.reduced_motion
                        {
                            let ease = 1.0 - (1.0 - enter_t).powi(3);
                            0.95 + 0.05 * ease
                        } else {
                            1.0
                        };
                        let scaled_inner = Rect::from_center_size(
                            inner_rect.center(),
                            inner_rect.size() * blur_scale,
                        );
                        ui.scope_builder(egui::UiBuilder::new().max_rect(scaled_inner), |ui| {
                            ui.set_clip_rect(card_rect);
                            ui.multiply_opacity(vis);
                            match self.state.visual {
                                IslandVisualState::Expanded => {
                                    let expand_alpha = (((card_rect.height()
                                        - 30.0 * self.config.scale)
                                        / (32.0 * self.config.scale))
                                        .clamp(0.0, 1.0))
                                        * (0.20 + 0.80 * enter_t);
                                    if expand_alpha > 0.02 {
                                        ui.multiply_opacity(expand_alpha);
                                        self.render_expanded(ui, &ctx, now, card_rect);
                                    }
                                }
                                IslandVisualState::Compact => {
                                    self.render_compact(ui, now, gooey_t);
                                }
                                IslandVisualState::Idle => self.render_idle(ui, &ctx, now),
                            }
                        });
                        self.render_external_privacy_indicator(ui, card_rect, vis, now);
                        self.render_dual_activity_pill(ui, card_rect, vis, now);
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

        let prev_lyric_opts = self.lyric_fetch_opts();
        let mut config_dirty = false;
        let mut test_notif_req = false;
        let mut exit_for_update = false;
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
                exit_for_update: &mut exit_for_update,
            },
        );
        if exit_for_update {
            self.allow_close = true;
            if let Some(tx) = &self.channels.daemon_tx {
                let _ = tx.send(UiToDaemon::ExitDaemon);
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if test_notif_req {
            self.push_test_notification(now);
            ctx.request_repaint();
        }
        if config_dirty {
            self.sync_runtime_config(&ctx, prev_lyric_opts, now);
            self.push_sysmon_config_if_needed(true);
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

        #[cfg(not(windows))]
        self.render_eframe_aux_widgets(&ctx, now);
    }
}

#[cfg(not(windows))]
impl IslandApp {
    fn render_eframe_aux_widgets(&mut self, ctx: &egui::Context, now: Instant) {
        let mut aux_config_dirty = false;
        let ppp = ctx.pixels_per_point().max(1.0);
        let mon_size = ctx
            .input(|i| i.viewport().monitor_size)
            .unwrap_or_else(|| Vec2::new(platform::primary_monitor_logical_width(ppp), 900.0));

        self.sync_shared_widget_media(now);
        for kind in desktop_clock::DesktopWidgetKind::ALL {
            if !kind.is_enabled(&self.config) {
                continue;
            }
            let sz = desktop_clock::estimate_single_widget_size(&self.config, kind);
            let (wx, wy) = kind.position(&self.config);
            let vp_id = egui::ViewportId::from_hash_of(kind.id_salt());
            let builder = egui::ViewportBuilder::default()
                .with_title("Liebert Desktop Widget")
                .with_app_id(kind.id_salt())
                .with_decorations(false)
                .with_transparent(true)
                .with_taskbar(false)
                .with_active(false)
                .with_resizable(false)
                .with_window_level(egui::WindowLevel::AlwaysOnBottom)
                .with_inner_size(sz)
                .with_position(Pos2::new(wx, wy));
            let cfg_ref = &mut self.config;
            ctx.show_viewport_immediate(vp_id, builder, |ui, _| {
                let out = desktop_clock::render_single_widget_ui(ui, cfg_ref, kind);
                if let Some(delta) = out.drag_delta {
                    let (cur_x, cur_y) = kind.position(cfg_ref);
                    let nx = (cur_x + delta.x).clamp(0.0, (mon_size.x - sz.x).max(0.0));
                    let ny = (cur_y + delta.y).clamp(0.0, (mon_size.y - sz.y).max(0.0));
                    kind.set_position(cfg_ref, nx, ny);
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(nx, ny)));
                }
                if out.drag_stopped {
                    aux_config_dirty = true;
                }
                if let Some(ctx_act) = out.context_action
                    && desktop_clock::apply_widget_context_action(ctx_act, cfg_ref)
                {
                    aux_config_dirty = true;
                }
                ui.ctx().request_repaint_after(Duration::from_millis(
                    if matches!(
                        kind,
                        desktop_clock::DesktopWidgetKind::Visualizer
                            | desktop_clock::DesktopWidgetKind::Lyric
                    ) {
                        33
                    } else if cfg_ref.desktop_clock_show_seconds {
                        500
                    } else {
                        5000
                    },
                ));
            });
        }

        if self.config.dock_enabled && !self.is_any_fullscreen_active() {
            if crate::dock::poll_super_key_tap() {
                dock::trigger_super_all_apps(&mut self.dock_state);
            }
            self.dock_state.refresh_running_if_due(now);
            let sz = dock::estimate_dock_bar_size(&self.config, &self.dock_state);
            let dock_x = ((mon_size.x - sz.x) * 0.5).max(0.0);
            let dock_y = (mon_size.y - sz.y - 8.0).max(0.0);
            let vp_id = egui::ViewportId::from_hash_of("liebert_dock");
            let builder = egui::ViewportBuilder::default()
                .with_title("Liebert Dock")
                .with_app_id("liebert-dock")
                .with_decorations(false)
                .with_transparent(true)
                .with_taskbar(false)
                .with_active(false)
                .with_resizable(false)
                .with_window_level(egui::WindowLevel::AlwaysOnTop)
                .with_inner_size(sz)
                .with_position(Pos2::new(dock_x, dock_y));
            let cfg_ref = &mut self.config;
            let ds_ref = &mut self.dock_state;
            ctx.show_viewport_immediate(vp_id, builder, |ui, _| {
                let act = dock::render_dock_bar(ui, cfg_ref, ds_ref);
                if dock::apply_dock_ui_action(act, ds_ref) {
                    aux_config_dirty = true;
                }
                ui.ctx().request_repaint_after(Duration::from_millis(900));
            });

            if self.dock_state.all_apps_open {
                let pop_sz = dock::ALL_APPS_POPUP_SIZE;
                let pop_pos = dock::compute_all_apps_popup_pos(
                    &self.config,
                    mon_size.x,
                    mon_size.y,
                    self.config.dock_icon_size + 26.0,
                );
                let pop_id = egui::ViewportId::from_hash_of("liebert_dock_apps");
                let pop_builder = egui::ViewportBuilder::default()
                    .with_title("Liebert All Apps")
                    .with_app_id("liebert-dock-apps")
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_taskbar(false)
                    .with_active(true)
                    .with_resizable(false)
                    .with_window_level(egui::WindowLevel::AlwaysOnTop)
                    .with_inner_size(pop_sz)
                    .with_position(pop_pos);
                let cfg_ref = &mut self.config;
                let ds_ref = &mut self.dock_state;
                ctx.show_viewport_immediate(pop_id, pop_builder, |ui, _| {
                    let act = dock::render_all_apps_popup(ui, cfg_ref, ds_ref);
                    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        ds_ref.all_apps_open = false;
                        ds_ref.free_popup_cache();
                        ds_ref.all_apps_ctx_menu = None;
                    }
                    if dock::apply_dock_ui_action(act, ds_ref) {
                        aux_config_dirty = true;
                    }
                });
            }
        } else if self.dock_state.all_apps_open {
            self.dock_state.all_apps_open = false;
            self.dock_state.free_popup_cache();
        }

        if aux_config_dirty {
            if let Some(tx) = &self.channels.daemon_tx {
                let _ = tx.send(UiToDaemon::ConfigSaved(self.config.clone()));
            } else {
                let _ = self.config.save();
            }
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

        if let Some(osd) = self.osd_state {
            let is_light = self.is_light_surface();
            let track_col = surface_tint(is_light, 28);
            let remaining = osd
                .expires_at
                .saturating_duration_since(now)
                .as_secs_f32()
                / (OSD_DISPLAY_MS as f32 / 1000.0);
            let enter = (now.saturating_duration_since(osd.started_at).as_secs_f32() / 0.14)
                .clamp(0.0, 1.0);
            let alpha = (enter * (remaining * 4.5).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let (icon_kind, pct_val, icon_col) = match osd.kind {
                SystemOsdKind::Volume(v, muted_v) => (
                    if muted_v || v == 0 {
                        IconKind::Muted
                    } else {
                        IconKind::Volume
                    },
                    v,
                    if muted_v || v == 0 { muted } else { accent },
                ),
                SystemOsdKind::Brightness(b) => (IconKind::Sun, b, accent),
            };
            ui.multiply_opacity(alpha);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 7.0 * s;
                let (ico_r, _) = ui.allocate_exact_size(Vec2::splat(15.0 * s), Sense::hover());
                paint_icon(ui.painter(), ico_r, icon_kind, icon_col);
                let pct_txt = format!("{pct_val}%");
                let pct_galley = ui.painter().layout_no_wrap(
                    pct_txt,
                    ui_bold_font(10.0 * s),
                    text_col,
                );
                let bar_w = (ui.available_width() - pct_galley.size().x - 8.0 * s).max(40.0 * s);
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(bar_w, 6.0 * s), Sense::hover());
                let bar_r = CornerRadius::same(3);
                ui.painter().rect_filled(bar_rect, bar_r, track_col);
                let fill_w = (bar_rect.width() * osd.fill_frac.clamp(0.0, 1.0)).max(0.0);
                if fill_w > 0.5 {
                    ui.painter().rect_filled(
                        Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height())),
                        bar_r,
                        icon_col,
                    );
                }
                ui.label(
                    RichText::new(format!("{pct_val}%"))
                        .font(ui_bold_font(10.0 * s))
                        .color(text_col),
                );
            });
            return;
        }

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

        let mascot_bounce_dy = self.mascot_alert_bounce_dy(now);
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
                                    let m_rect = m_rect.translate(Vec2::new(0.0, mascot_bounce_dy));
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
                                        if let Some((_ease, _out_frac, _in_frac)) = lyric_anim {
                                            let avail_w = ui.available_width().max(24.0);
                                            let (row_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(avail_w, 16.0 * s),
                                                Sense::hover(),
                                            );
                                            let tr_t = self
                                                .pill_lyric_anim
                                                .started_at
                                                .map_or(1.0, |st| {
                                                    (now.saturating_duration_since(st).as_secs_f32()
                                                        / Duration::from_millis(PILL_LYRIC_TRANSITION_MS).as_secs_f32())
                                                    .clamp(0.0, 1.0)
                                                });
                                            let tr = desktop_clock::eval_lyric_line_transition(
                                                self.config.lyric_line_transition,
                                                tr_t,
                                                self.pill_lyric_anim.direction,
                                                avail_w,
                                                11.0 * s,
                                            );
                                            if let Some(prev) = &self.pill_lyric_anim.prev_text
                                                && tr.out_alpha > 0.02
                                            {
                                                let out_dim = scale_color_alpha(muted, tr.out_alpha);
                                                let out_lit =
                                                    scale_color_alpha(text_col, tr.out_alpha);
                                                let prev_prog = if self.config.karaoke_lyrics {
                                                    self.pill_lyric_anim.prev_progress
                                                } else {
                                                    1.0
                                                };
                                                let out_rect = row_rect.translate(Vec2::new(tr.out_offset.x, 0.0));
                                                paint_karaoke_in_rect(
                                                    ui.painter(),
                                                    out_rect,
                                                    prev,
                                                    prev_prog,
                                                    font.clone(),
                                                    out_dim,
                                                    out_lit,
                                                    tr.out_offset.y,
                                                    align,
                                                    if self.config.karaoke_lyrics {
                                                        karaoke_style
                                                    } else {
                                                        calm_karaoke
                                                    },
                                                );
                                            }
                                            let in_dim = scale_color_alpha(muted, tr.in_alpha);
                                            let in_lit = scale_color_alpha(text_col, tr.in_alpha);
                                            let prog = if self.config.karaoke_lyrics {
                                                k.progress
                                            } else {
                                                1.0
                                            };
                                            let in_rect = row_rect.translate(Vec2::new(tr.in_offset.x, 0.0));
                                            let in_font = lyrics_bold_font(11.5 * s * tr.in_scale);
                                            let clip_rect = Rect::from_min_size(
                                                in_rect.min,
                                                Vec2::new(
                                                    (in_rect.width() * tr.clip_frac).max(1.0),
                                                    in_rect.height(),
                                                ),
                                            );
                                            let p_clip = ui.painter().with_clip_rect(clip_rect);
                                            paint_karaoke_in_rect(
                                                &p_clip,
                                                in_rect,
                                                lyric_text,
                                                prog,
                                                in_font,
                                                in_dim,
                                                in_lit,
                                                tr.in_offset.y,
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
            IdleDisplayMode::Lyrics => {
                self.render_idle_clock_pill(ui, accent, text_col, muted, s, now);
                return;
            }
            IdleDisplayMode::Mascot => {
                let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                let m_sz = (rect.height() * 0.88).clamp(16.0 * s, 28.0 * s);
                let m_rect = Rect::from_center_size(rect.center(), Vec2::splat(m_sz))
                    .translate(Vec2::new(0.0, mascot_bounce_dy));
                let col = if self.state.paused { muted } else { text_col };
                let playing =
                    !self.state.paused && self.media.as_ref().is_some_and(|m| m.is_playing);
                let glow = playing.then(|| mascot_glow_color(accent, col));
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
                self.render_idle_clock_pill(ui, accent, text_col, muted, s, now);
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
                } else {
                    self.render_idle_clock_pill(ui, accent, text_col, muted, s, now);
                }
                return;
            }
            IdleDisplayMode::NextEvent => {
                self.render_idle_clock_pill(ui, accent, text_col, muted, s, now);
                return;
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
                self.render_idle_battery_pill(ui, accent, text_col, muted, align, s);
                return;
            }
            IdleDisplayMode::Custom => {
                self.render_idle_custom_pill(ui, [accent, text_col, muted], align, s, now);
                return;
            }
            IdleDisplayMode::System => {
                let m = &self.system_metrics;
                let fps_mode = self.config.system_pill_show_fps_in_games && m.game_active;
                let (dot_col, job) = if fps_mode {
                    let fps_val = m.fps.unwrap_or(0.0);
                    let avg_val = m.fps_avg.unwrap_or(fps_val);
                    let ft_val = m.frametime_ms.unwrap_or(0.0);
                    let dot = if m.fps.is_none() {
                        accent
                    } else if fps_val >= 55.0 {
                        Color32::from_rgb(86, 206, 134)
                    } else if fps_val >= 30.0 {
                        Color32::from_rgb(232, 184, 92)
                    } else {
                        Color32::from_rgb(226, 102, 108)
                    };
                    let mut job = LayoutJob::default();
                    if m.fps.is_some() {
                        job.append(
                            &format!("{fps_val:.0} FPS"),
                            0.0,
                            TextFormat {
                                font_id: ui_bold_font(10.8 * s),
                                color: text_col,
                                ..Default::default()
                            },
                        );
                        let minmax = match (m.fps_min, m.fps_max) {
                            (Some(mn), Some(mx)) => format!(" {mn:.0}-{mx:.0}"),
                            _ => String::new(),
                        };
                        job.append(
                            &format!("  AVG {avg_val:.0}{minmax}  {ft_val:.1}ms"),
                            0.0,
                            TextFormat {
                                font_id: FontId::monospace(9.2 * s),
                                color: muted,
                                ..Default::default()
                            },
                        );
                    } else {
                        let gname = if m.game_name.trim().is_empty() {
                            "Game"
                        } else {
                            m.game_name.as_str()
                        };
                        job.append(
                            &format!("{gname}  FPS --"),
                            0.0,
                            TextFormat {
                                font_id: ui_bold_font(10.2 * s),
                                color: text_col,
                                ..Default::default()
                            },
                        );
                        let gpu_part = m
                            .gpu_pct
                            .map_or_else(String::new, |g| format!("  GPU {g:.0}%"));
                        job.append(
                            &format!("  CPU {:.0}%{gpu_part}", m.cpu_pct),
                            0.0,
                            TextFormat {
                                font_id: FontId::monospace(9.2 * s),
                                color: muted,
                                ..Default::default()
                            },
                        );
                    }
                    (dot, job)
                } else {
                    let dot = if m.cpu_pct >= 85.0 || m.ram_pct >= 90.0 {
                        Color32::from_rgb(226, 110, 108)
                    } else {
                        accent
                    };
                    let mut job = LayoutJob::default();
                    job.append(
                        &format!("CPU {:.0}%", m.cpu_pct),
                        0.0,
                        TextFormat {
                            font_id: FontId::monospace(10.5 * s),
                            color: text_col,
                            ..Default::default()
                        },
                    );
                    job.append(
                        &format!("  RAM {:.0}%", m.ram_pct),
                        0.0,
                        TextFormat {
                            font_id: FontId::monospace(10.0 * s),
                            color: muted,
                            ..Default::default()
                        },
                    );
                    (dot, job)
                };
                render_dot_label(ui, dot_col, 3.0 * s, job, align);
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
                self.config.idle_mascot_gap * s,
                self.mascot_eye_offset,
                self.mascot_eye_open,
                music.is_some().then(|| mascot_glow_color(accent, text_col)),
                text_col,
                music,
                job,
                egui::Align::Center,
            );
        } else {
            render_dot_label(ui, dot_color, 4.2 * s, job, egui::Align::Center);
        }
    }

    fn render_idle_battery_pill(
        &self,
        ui: &mut egui::Ui,
        accent: Color32,
        text_col: Color32,
        muted: Color32,
        align: egui::Align,
        s: f32,
    ) {
        let Some(bat) = self.system_metrics.battery else {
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
            return;
        };

        let status = bat.status;
        let charging = matches!(status, crate::battery::BatteryStatus::Charging);
        let plugged = matches!(
            status,
            crate::battery::BatteryStatus::Charging
                | crate::battery::BatteryStatus::Full
                | crate::battery::BatteryStatus::PluggedNotCharging
        );
        let low = !plugged && bat.percent <= self.config.battery_warn_pct;
        let fill = match status {
            crate::battery::BatteryStatus::Charging | crate::battery::BatteryStatus::Full => {
                Color32::from_rgb(96, 186, 150)
            }
            _ if bat.percent <= self.config.battery_critical_pct => {
                Color32::from_rgb(206, 116, 110)
            }
            _ if bat.percent <= self.config.battery_warn_pct => Color32::from_rgb(214, 168, 112),
            _ => accent,
        };
        let label = match status {
            crate::battery::BatteryStatus::Charging => "Charging",
            crate::battery::BatteryStatus::Full => "Full",
            crate::battery::BatteryStatus::PluggedNotCharging => "Plugged",
            crate::battery::BatteryStatus::Discharging => "Battery",
        };
        let time = if self.state.paused {
            0.0
        } else {
            ui.input(|i| i.time) as f32
        };

        let mut job = LayoutJob::default();
        job.append(
            &format!("{}%", bat.percent),
            0.0,
            TextFormat {
                font_id: FontId::monospace(12.0 * s),
                color: text_col,
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
        job.append(
            &format!("  {label}"),
            0.0,
            TextFormat {
                font_id: FontId::proportional(9.5 * s),
                color: if low { fill } else { muted },
                valign: egui::Align::Center,
                ..Default::default()
            },
        );
        let galley = ui.painter().layout_job(job);
        let glyph_w = 24.0 * s;
        let glyph_h = 12.0 * s;
        let gap = 7.0 * s;
        let total_w = glyph_w + gap + galley.size().x;
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let start_x = aligned_galley_x(rect.left(), rect.width(), total_w, align);
        let cy = rect.center().y;
        let glyph_rect = Rect::from_center_size(
            Pos2::new(start_x + glyph_w * 0.5, cy),
            Vec2::new(glyph_w, glyph_h),
        );
        paint_idle_battery_glyph(
            ui.painter(),
            glyph_rect,
            bat.percent as f32 / 100.0,
            fill,
            text_col,
            muted,
            time,
            charging,
            low,
            s,
        );
        ui.painter().galley(
            Pos2::new(start_x + glyph_w + gap, cy - galley.size().y * 0.5),
            galley,
            Color32::TRANSPARENT,
        );
    }

    fn render_idle_clock_pill(
        &self,
        ui: &mut egui::Ui,
        accent: Color32,
        text_col: Color32,
        muted: Color32,
        s: f32,
        now: Instant,
    ) {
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
                self.config.idle_mascot_gap * s,
                self.mascot_eye_offset,
                self.mascot_eye_open,
                music.is_some().then(|| mascot_glow_color(accent, text_col)),
                text_col,
                music,
                job,
                egui::Align::Center,
            );
        } else {
            render_dot_label(ui, dot_color, 4.2 * s, job, egui::Align::Center);
        }
    }

    fn custom_pill_modules(&self) -> &[IdlePillModule] {
        const FALLBACK: &[IdlePillModule] = &[IdlePillModule::CustomText];
        if self.config.idle_custom_modules.is_empty() {
            FALLBACK
        } else {
            &self.config.idle_custom_modules
        }
    }

    fn custom_pill_target_size(&self, s: f32) -> Vec2 {
        let modules = self.custom_pill_modules();
        let has_mascot = modules.contains(&IdlePillModule::Mascot) && !self.state.paused;
        let mut content_w = 0.0_f32;
        for (idx, &module) in modules.iter().enumerate() {
            if idx > 0 {
                content_w += 10.0 * s;
            }
            let mw = match module {
                IdlePillModule::Mascot => 20.0 * s,
                IdlePillModule::Clock => {
                    let (t, tz) = clock_display_parts(&self.config);
                    let len = stabilized_clock_measure_text(&t).len()
                        + tz.as_ref().map_or(0, |z| z.len() + 1);
                    (len as f32 * 6.8 + 14.0) * s
                }
                IdlePillModule::Battery => 50.0 * s,
                IdlePillModule::Temperature => {
                    if self.system_metrics.cpu_temp_c.is_some()
                        && self.system_metrics.gpu_temp_c.is_some()
                    {
                        72.0 * s
                    } else {
                        48.0 * s
                    }
                }
                IdlePillModule::Usage => 78.0 * s,
                IdlePillModule::Fps => {
                    if self.system_metrics.game_active && self.system_metrics.fps.is_some() {
                        62.0 * s
                    } else {
                        54.0 * s
                    }
                }
                IdlePillModule::Network => 86.0 * s,
                IdlePillModule::Pomodoro => 54.0 * s,
                IdlePillModule::Music => {
                    if self.media.is_some() {
                        116.0 * s
                    } else {
                        62.0 * s
                    }
                }
                IdlePillModule::NextEvent => 92.0 * s,
                IdlePillModule::Todo => 58.0 * s,
                IdlePillModule::CustomText => {
                    let txt = self.config.idle_custom_text.trim();
                    let chars = if txt.is_empty() {
                        7
                    } else {
                        txt.chars().count()
                    };
                    (18.0 + chars.min(20) as f32 * 6.2) * s
                }
            };
            content_w += mw;
        }
        let w = (content_w + 30.0 * s)
            .max(self.config.idle_width * s)
            .clamp(112.0 * s, 540.0 * s);
        let h = if has_mascot { 34.0 * s } else { 30.0 * s };
        Vec2::new(w, h)
    }

    fn render_idle_custom_pill(
        &self,
        ui: &mut egui::Ui,
        palette: [Color32; 3],
        align: egui::Align,
        s: f32,
        now: Instant,
    ) {
        let [accent, text_col, muted] = palette;
        #[derive(Clone)]
        enum Seg {
            Mascot,
            IconText {
                icon: IconKind,
                icon_col: Color32,
                text: String,
                bold: bool,
                mono: bool,
                text_col: Color32,
            },
        }

        let m = &self.system_metrics;
        let modules = self.custom_pill_modules();
        let mut segs: Vec<Seg> = Vec::with_capacity(modules.len());

        for &module in modules {
            match module {
                IdlePillModule::Mascot => {
                    if !self.state.paused {
                        segs.push(Seg::Mascot);
                    }
                }
                IdlePillModule::Clock => {
                    let (t, tz) = clock_display_parts(&self.config);
                    let txt = if let Some(z) = tz {
                        format!("{t} {z}")
                    } else {
                        t
                    };
                    segs.push(Seg::IconText {
                        icon: IconKind::Clock,
                        icon_col: accent,
                        text: txt,
                        bold: true,
                        mono: true,
                        text_col,
                    });
                }
                IdlePillModule::Battery => {
                    let (txt, col) = match m.battery {
                        Some(bat) => {
                            let col = match bat.status {
                                crate::battery::BatteryStatus::Charging
                                | crate::battery::BatteryStatus::Full => {
                                    Color32::from_rgb(96, 206, 146)
                                }
                                _ if bat.percent <= self.config.battery_critical_pct => {
                                    Color32::from_rgb(226, 102, 108)
                                }
                                _ if bat.percent <= self.config.battery_warn_pct => {
                                    Color32::from_rgb(232, 184, 92)
                                }
                                _ => accent,
                            };
                            let bolt =
                                if matches!(bat.status, crate::battery::BatteryStatus::Charging) {
                                    "+"
                                } else {
                                    ""
                                };
                            (format!("{}%{bolt}", bat.percent), col)
                        }
                        None => ("AC".to_owned(), muted),
                    };
                    segs.push(Seg::IconText {
                        icon: IconKind::Battery,
                        icon_col: col,
                        text: txt,
                        bold: false,
                        mono: true,
                        text_col,
                    });
                }
                IdlePillModule::Temperature => {
                    let txt = match (m.cpu_temp_c, m.gpu_temp_c) {
                        (Some(c), Some(g)) => format!("{c:.0}°/{g:.0}°"),
                        (Some(c), None) => format!("{c:.0}°C"),
                        (None, Some(g)) => format!("{g:.0}°C"),
                        (None, None) => "--°C".to_owned(),
                    };
                    let peak = match (m.cpu_temp_c, m.gpu_temp_c) {
                        (Some(c), Some(g)) => Some(c.max(g)),
                        (c, g) => c.or(g),
                    };
                    let col = match peak {
                        Some(v) if v >= 83.0 => Color32::from_rgb(232, 98, 102),
                        Some(v) if v >= 66.0 => Color32::from_rgb(236, 178, 84),
                        Some(_) => Color32::from_rgb(98, 214, 146),
                        None => muted,
                    };
                    segs.push(Seg::IconText {
                        icon: IconKind::Thermometer,
                        icon_col: col,
                        text: txt,
                        bold: false,
                        mono: true,
                        text_col,
                    });
                }
                IdlePillModule::Usage => {
                    let col = if m.cpu_pct >= 85.0 || m.ram_pct >= 90.0 {
                        Color32::from_rgb(226, 110, 108)
                    } else {
                        Color32::from_rgb(104, 152, 245)
                    };
                    segs.push(Seg::IconText {
                        icon: IconKind::Cpu,
                        icon_col: col,
                        text: format!("{:.0}%/{:.0}%", m.cpu_pct, m.ram_pct),
                        bold: false,
                        mono: true,
                        text_col,
                    });
                }
                IdlePillModule::Fps => {
                    let (txt, col) = if let Some(fps) = m.fps.filter(|_| m.game_active) {
                        let col = if fps >= 55.0 {
                            Color32::from_rgb(86, 206, 134)
                        } else if fps >= 30.0 {
                            Color32::from_rgb(232, 184, 92)
                        } else {
                            Color32::from_rgb(226, 102, 108)
                        };
                        (format!("{fps:.0} FPS"), col)
                    } else if let Some(gpu) = m.gpu_pct {
                        (format!("GPU {gpu:.0}%"), accent)
                    } else {
                        ("-- FPS".to_owned(), muted)
                    };
                    segs.push(Seg::IconText {
                        icon: IconKind::Gamepad,
                        icon_col: col,
                        text: txt,
                        bold: true,
                        mono: true,
                        text_col,
                    });
                }
                IdlePillModule::Network => {
                    segs.push(Seg::IconText {
                        icon: IconKind::Wifi,
                        icon_col: Color32::from_rgb(84, 194, 212),
                        text: format!(
                            "↓{} ↑{}",
                            crate::sysmon::format_speed_bps(m.net_down_bps),
                            crate::sysmon::format_speed_bps(m.net_up_bps)
                        ),
                        bold: false,
                        mono: true,
                        text_col,
                    });
                }
                IdlePillModule::Pomodoro => {
                    let secs = self.pomodoro.remaining_secs;
                    let txt = format!("{:02}:{:02}", secs / 60, secs % 60);
                    segs.push(Seg::IconText {
                        icon: IconKind::Timer,
                        icon_col: if self.pomodoro.running { accent } else { muted },
                        text: txt,
                        bold: self.pomodoro.running,
                        mono: true,
                        text_col: if self.pomodoro.running {
                            text_col
                        } else {
                            muted
                        },
                    });
                }
                IdlePillModule::Music => {
                    let txt = if let Some(track) = &self.media {
                        let lyric = active_karaoke(&self.lyrics, self.current_lyric_ms(now))
                            .map(|k| k.text)
                            .unwrap_or("");
                        let raw = if !lyric.is_empty() {
                            lyric.to_owned()
                        } else if !track.title.is_empty() {
                            track.title.clone()
                        } else {
                            "Playing".to_owned()
                        };
                        truncate_with_ellipsis(&raw, |c| c.chars().count() <= 18)
                    } else {
                        "Idle".to_owned()
                    };
                    segs.push(Seg::IconText {
                        icon: IconKind::MusicNote,
                        icon_col: if self.media.as_ref().is_some_and(|t| t.is_playing) {
                            accent
                        } else {
                            muted
                        },
                        text: txt,
                        bold: false,
                        mono: false,
                        text_col: if self.media.is_some() {
                            text_col
                        } else {
                            muted
                        },
                    });
                }
                IdlePillModule::NextEvent => {
                    let now_utc = chrono::Utc::now().timestamp();
                    let txt = if let Some(ev) =
                        upcoming_events(&self.calendar_events, now_utc, 1).first()
                    {
                        format!(
                            "{} {}",
                            truncate_with_ellipsis(&ev.summary, |c| c.chars().count() <= 10),
                            format_countdown(ev.start_utc, ev.end_utc, now_utc)
                        )
                    } else {
                        "No events".to_owned()
                    };
                    segs.push(Seg::IconText {
                        icon: IconKind::Calendar,
                        icon_col: accent,
                        text: txt,
                        bold: false,
                        mono: false,
                        text_col,
                    });
                }
                IdlePillModule::Todo => {
                    let pending = self.todos.pending_count();
                    segs.push(Seg::IconText {
                        icon: IconKind::TodoCheck,
                        icon_col: if pending > 0 { accent } else { muted },
                        text: format!("{pending} todo"),
                        bold: false,
                        mono: true,
                        text_col: if pending > 0 { text_col } else { muted },
                    });
                }
                IdlePillModule::CustomText => {
                    let label = if self.config.idle_custom_text.trim().is_empty() {
                        "Liebert".to_owned()
                    } else {
                        truncate_with_ellipsis(self.config.idle_custom_text.trim(), |c| {
                            c.chars().count() <= 20
                        })
                    };
                    segs.push(Seg::IconText {
                        icon: idle_pill_icon_kind(self.config.idle_custom_icon),
                        icon_col: accent,
                        text: label,
                        bold: false,
                        mono: false,
                        text_col,
                    });
                }
            }
        }

        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let p = ui.painter();
        let icon_sz = 11.5 * s;
        let icon_gap = 4.0 * s;
        let seg_gap = 10.0 * s;
        let mascot_sz = 18.0 * s;

        enum Measured {
            Mascot(f32),
            IconText {
                icon: IconKind,
                icon_col: Color32,
                galley: Arc<egui::Galley>,
                total_w: f32,
            },
        }
        let mut measured: Vec<Measured> = Vec::with_capacity(segs.len());
        let mut total_w = 0.0_f32;
        for (i, seg) in segs.into_iter().enumerate() {
            if i > 0 {
                total_w += seg_gap;
            }
            match seg {
                Seg::Mascot => {
                    total_w += mascot_sz;
                    measured.push(Measured::Mascot(mascot_sz));
                }
                Seg::IconText {
                    icon,
                    icon_col,
                    text,
                    bold,
                    mono,
                    text_col: col,
                } => {
                    let font = if mono {
                        FontId::monospace(10.2 * s)
                    } else if bold {
                        ui_bold_font(10.4 * s)
                    } else {
                        FontId::proportional(10.4 * s)
                    };
                    let galley = p.layout_no_wrap(text, font, col);
                    let w = icon_sz + icon_gap + galley.size().x;
                    total_w += w;
                    measured.push(Measured::IconText {
                        icon,
                        icon_col,
                        galley,
                        total_w: w,
                    });
                }
            }
        }

        let mut x = aligned_galley_x(rect.left(), rect.width(), total_w, align);
        let cy = rect.center().y;
        let play_secs = self.play_elapsed_secs(now);
        let music = self
            .media
            .as_ref()
            .is_some_and(|t| t.is_playing)
            .then(|| mascot_music_motion(play_secs));

        for (i, item) in measured.into_iter().enumerate() {
            if i > 0 {
                p.circle_filled(
                    Pos2::new(x + seg_gap * 0.5, cy),
                    1.2 * s,
                    scale_color_alpha(muted, 0.55),
                );
                x += seg_gap;
            }
            match item {
                Measured::Mascot(w) => {
                    let m_rect = Rect::from_center_size(Pos2::new(x + w * 0.5, cy), Vec2::splat(w));
                    let glow = music.is_some().then(|| mascot_glow_color(accent, text_col));
                    if let Some(motion) = music {
                        paint_mascot_music(
                            p,
                            m_rect,
                            self.mascot_eye_offset,
                            self.mascot_eye_open,
                            glow,
                            text_col,
                            motion,
                        );
                    } else {
                        paint_mascot_fx(
                            p,
                            m_rect,
                            self.mascot_eye_offset,
                            self.mascot_eye_open,
                            glow,
                            text_col,
                        );
                    }
                    x += w;
                }
                Measured::IconText {
                    icon,
                    icon_col,
                    galley,
                    total_w: w,
                } => {
                    paint_icon(
                        p,
                        Rect::from_center_size(
                            Pos2::new(x + icon_sz * 0.5, cy),
                            Vec2::splat(icon_sz),
                        ),
                        icon,
                        icon_col,
                    );
                    p.galley(
                        Pos2::new(x + icon_sz + icon_gap, cy - galley.size().y * 0.5),
                        galley,
                        Color32::TRANSPARENT,
                    );
                    x += w;
                }
            }
        }
    }

    fn render_external_privacy_indicator(
        &mut self,
        ui: &mut egui::Ui,
        card_rect: Rect,
        vis: f32,
        _now: Instant,
    ) {
        if !self.config.pill_show_privacy_indicators {
            self.privacy_badge_hovered = false;
            return;
        }
        let mic = self.system_metrics.mic_active;
        let cam = self.system_metrics.camera_active;
        if (!mic && !cam)
            || self.state.paused
            || self.state.visual == IslandVisualState::Expanded
            || self.is_fullscreen_peek_strip()
        {
            self.privacy_badge_hovered = false;
            return;
        }
        let s = self.config.scale;
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f32();
        let pulse = 0.76 + 0.24 * ((t * 4.6).sin() * 0.5 + 0.5);
        let gap = 6.0 * s;
        let circle_d = 24.0 * s.min(card_rect.height()).max(18.0 * s);
        let circle_r = circle_d * 0.5;
        let circle_gap = 5.0 * s;
        let total_w = if mic && cam {
            circle_d * 2.0 + circle_gap
        } else {
            circle_d
        };
        let badge_rect = Rect::from_center_size(
            Pos2::new(
                card_rect.right() + gap + total_w * 0.5,
                card_rect.center().y,
            ),
            Vec2::new(total_w, circle_d),
        );
        let max_rect = ui.max_rect();
        if badge_rect.right() > max_rect.right() + 1.0 {
            self.privacy_badge_hovered = false;
            return;
        }

        let resp = ui
            .interact(
                badge_rect,
                ui.scope_id().with("privacy_ext_badge"),
                Sense::hover(),
            )
            .on_hover_cursor(CursorIcon::Default);
        self.privacy_badge_hovered = resp.hovered();

        let [br, bg, bb, ba] = self.config.bg_color;
        let fill =
            Color32::from_rgba_unmultiplied(br, bg, bb, ((ba.max(222) as f32) * vis).round() as u8);
        let p = ui.painter();
        let icon_sz = 12.0 * s;
        let cy = badge_rect.center().y;
        let mut cx = badge_rect.left() + circle_r;

        if mic {
            let center = Pos2::new(cx, cy);
            p.circle_filled(center, circle_r, fill);
            let mic_col = scale_color_alpha(Color32::from_rgb(255, 114, 114), pulse * vis);
            p.circle_filled(
                center,
                circle_r * 0.72,
                scale_color_alpha(Color32::from_rgb(255, 100, 100), 0.16 * pulse * vis),
            );
            paint_icon(
                p,
                Rect::from_center_size(center, Vec2::splat(icon_sz)),
                IconKind::Microphone,
                mic_col,
            );
            cx += circle_d + circle_gap;
        }
        if cam {
            let center = Pos2::new(cx, cy);
            p.circle_filled(center, circle_r, fill);
            let cam_col = scale_color_alpha(Color32::from_rgb(96, 214, 152), pulse * vis);
            p.circle_filled(
                center,
                circle_r * 0.72,
                scale_color_alpha(Color32::from_rgb(96, 214, 152), 0.16 * pulse * vis),
            );
            paint_icon(
                p,
                Rect::from_center_size(center, Vec2::splat(icon_sz)),
                IconKind::Camera,
                cam_col,
            );
        }

        if resp.hovered() {
            let tip = match (mic, cam) {
                (true, true) => "Mic & Camera active",
                (true, false) => "Microphone active",
                (false, true) => "Camera active",
                (false, false) => "",
            };
            if !tip.is_empty() {
                let text_col = self.text_color32();
                let galley =
                    p.layout_no_wrap(tip.to_owned(), FontId::proportional(9.5 * s), text_col);
                let tip_w = galley.size().x + 12.0 * s;
                let tip_h = 18.0 * s;
                let tip_x = (badge_rect.center().x - tip_w * 0.5).clamp(
                    max_rect.left() + 2.0,
                    (max_rect.right() - tip_w - 2.0).max(max_rect.left() + 2.0),
                );
                let tip_y = badge_rect.bottom() + 4.0 * s;
                if tip_y + tip_h <= max_rect.bottom() + 1.0 {
                    let tip_rect =
                        Rect::from_min_size(Pos2::new(tip_x, tip_y), Vec2::new(tip_w, tip_h));
                    let tip_r = CornerRadius::same(6);
                    p.rect_filled(tip_rect, tip_r, fill);
                    p.galley(
                        Pos2::new(
                            tip_rect.center().x - galley.size().x * 0.5,
                            tip_rect.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        Color32::TRANSPARENT,
                    );
                }
            }
        }
    }

    /// Item 6: Split / Dual-Activity Pill — elastic secondary mini-pill alongside the main pill
    /// when Pomodoro is running simultaneously with active music or system OSD.
    fn render_dual_activity_pill(
        &mut self,
        ui: &mut egui::Ui,
        card_rect: Rect,
        vis: f32,
        _now: Instant,
    ) {
        let anim = self.dual_activity_anim.clamp(0.0, 1.08);
        if anim <= 0.02
            || self.state.visual == IslandVisualState::Expanded
            || self.state.paused
            || self.is_fullscreen_peek_strip()
        {
            return;
        }
        let s = self.config.scale;
        let gap = 6.0 * s;
        let privacy_offset = if self.config.pill_show_privacy_indicators
            && (self.system_metrics.mic_active || self.system_metrics.camera_active)
        {
            let bw = if self.system_metrics.mic_active && self.system_metrics.camera_active {
                53.0 * s
            } else {
                24.0 * s
            };
            gap + bw
        } else {
            0.0
        };
        let pill_w = 64.0 * s * anim;
        let pill_h = card_rect.height().min(28.0 * s).max(20.0 * s);
        let pill_rect = Rect::from_center_size(
            Pos2::new(
                card_rect.right() + gap + privacy_offset + pill_w * 0.5,
                card_rect.center().y,
            ),
            Vec2::new(pill_w.max(12.0 * s), pill_h),
        );
        if pill_rect.right() > ui.max_rect().right() + 2.0 {
            return;
        }
        let [br, bg, bb, ba] = self.config.bg_color;
        let alpha = ((ba.max(222) as f32) * vis * anim.min(1.0)).round() as u8;
        let fill = Color32::from_rgba_unmultiplied(br, bg, bb, alpha);
        let rad = CornerRadius::same((pill_h * 0.5).round() as u8);
        let p = ui.painter();
        p.rect_filled(pill_rect, rad, fill);
        let rem_secs = self.pomodoro.remaining_secs;
        let mins = rem_secs / 60;
        let secs = rem_secs % 60;
        let accent = scale_color_alpha(self.effective_accent(), vis * anim.min(1.0));
        let text_col = scale_color_alpha(self.text_color32(), vis * anim.min(1.0));
        let ico_sz = 10.5 * s;
        let ico_r = Rect::from_center_size(
            Pos2::new(pill_rect.left() + 11.0 * s, pill_rect.center().y),
            Vec2::splat(ico_sz),
        );
        paint_icon(p, ico_r, IconKind::Timer, accent);
        let txt = format!("{mins:02}:{secs:02}");
        p.with_clip_rect(pill_rect).text(
            Pos2::new(ico_r.right() + 4.0 * s, pill_rect.center().y),
            Align2::LEFT_CENTER,
            txt,
            ui_bold_font(9.5 * s),
            text_col,
        );
    }

    fn render_compact(&self, ui: &mut egui::Ui, now: Instant, gooey_t: Option<f32>) {
        let Some(item) = &self.state.active else {
            return;
        };
        let accent = self.effective_accent();
        let is_light = self.is_light_surface();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let body_col = notif_body_color32(text_col);
        let track_col = surface_tint(is_light, 22);
        // Notification layout always stays cleanly left-aligned regardless of config.text_align.
        let align = egui::Align::Min;
        let s = self.config.scale;
        let queued = self.state.queued_count();
        let bar_frac = self.state.collapse_remaining_frac(now);
        let now_unix = chrono::Utc::now().timestamp().max(0) as u64;
        let age_lbl = format_notif_age(now_unix, item.timestamp);
        let full_w = ui.available_width().max(80.0);
        let total_h = ui.available_height().max(36.0 * s);
        let bar_reserve = if bar_frac.is_some() { 5.0 * s } else { 0.0 };
        let body_h = (total_h - bar_reserve).max(30.0 * s);

        let content_alpha = gooey_t.map_or(1.0, |t| ((t - 0.24) / 0.50).clamp(0.0, 1.0));
        let drop_glide = gooey_t.map_or(1.0, |t| smoothstep01((t - 0.10) / 0.56));
        let icon_well_sz = 38.0 * s;
        let icon_sz = 28.0 * s;
        if let Some(t) = gooey_t
            && content_alpha < 0.99
        {
            let row_r = ui.max_rect();
            let target_cx = row_r.left() + icon_well_sz * 0.5;
            let start_cx = row_r.center().x;
            let cx = start_cx + (target_cx - start_cx) * drop_glide;
            let cy = row_r.center().y - (1.0 - smoothstep01(t / 0.55)) * 6.0 * s;
            let icon_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(icon_sz));
            ui.painter().circle_filled(
                Pos2::new(cx, cy),
                icon_well_sz * 0.5,
                scale_color_alpha(accent, 0.16 * (1.0 - content_alpha)),
            );
            paint_notif_avatar_in_rect(
                ui.painter(),
                icon_rect,
                &item.app_name,
                self.lookup_notif_icon(item),
                accent,
                s,
            );
        }

        ui.scope_builder(egui::UiBuilder::new(), |ui| {
            ui.multiply_opacity(content_alpha);
            ui.allocate_ui_with_layout(
                Vec2::new(full_w, body_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0 * s, 2.0 * s);
                    let (well_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(icon_well_sz), Sense::hover());
                    if gooey_t.is_none() || content_alpha >= 0.99 {
                        ui.painter().rect_filled(
                            well_rect,
                            CornerRadius::same((11.0 * s).round() as u8),
                            scale_color_alpha(accent, 0.14),
                        );
                        let icon_box =
                            Rect::from_center_size(well_rect.center(), Vec2::splat(icon_sz));
                        paint_notif_avatar_in_rect(
                            ui.painter(),
                            icon_box,
                            &item.app_name,
                            self.lookup_notif_icon(item),
                            accent,
                            s,
                        );
                        ui.painter().circle_filled(
                            Pos2::new(well_rect.right() - 4.0 * s, well_rect.bottom() - 4.0 * s),
                            3.0 * s,
                            accent,
                        );
                    }
                    let queue_w = if queued > 0 { 36.0 * s } else { 0.0 };
                    let text_w = (ui.available_width() - queue_w).max(70.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(text_w, body_h),
                        egui::Layout::top_down(align),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect());
                            ui.spacing_mut().item_spacing.y = 2.0 * s;
                            let show_app = !item.app_name.is_empty()
                                && !item.app_name.eq_ignore_ascii_case(&item.title);
                            let title_font = ui_bold_font(12.5 * s);
                            let app_font = FontId::proportional(9.0 * s);
                            let age_font = FontId::monospace(8.8 * s);
                            let age_w = ui
                                .painter()
                                .layout_no_wrap(age_lbl.clone(), age_font.clone(), muted)
                                .size()
                                .x
                                + 6.0 * s;
                            let app_badge_w = if show_app {
                                let raw_w = ui
                                    .painter()
                                    .layout_no_wrap(item.app_name.clone(), app_font.clone(), muted)
                                    .size()
                                    .x;
                                (raw_w + 12.0 * s).min(text_w * 0.42)
                            } else {
                                0.0
                            };
                            let right_meta_w =
                                age_w + if show_app { app_badge_w + 4.0 * s } else { 0.0 };
                            let title_budget = (text_w - right_meta_w - 6.0 * s).max(36.0);
                            let shown_title = truncate_with_ellipsis(&item.title, |t| {
                                ui.painter()
                                    .layout_no_wrap(t.to_owned(), title_font.clone(), text_col)
                                    .size()
                                    .x
                                    <= title_budget
                            });
                            ui.allocate_ui_with_layout(
                                Vec2::new(text_w, 17.0 * s),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0 * s;
                                    ui.label(
                                        RichText::new(shown_title).font(title_font).color(text_col),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0 * s;
                                            ui.label(
                                                RichText::new(&age_lbl).font(age_font).color(muted),
                                            );
                                            if show_app {
                                                let (badge_rect, _) = ui.allocate_exact_size(
                                                    Vec2::new(app_badge_w, 15.0 * s),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    badge_rect,
                                                    CornerRadius::same(7),
                                                    surface_tint(is_light, 18),
                                                );
                                                let clip_lbl =
                                                    truncate_with_ellipsis(&item.app_name, |t| {
                                                        ui.painter()
                                                            .layout_no_wrap(
                                                                t.to_owned(),
                                                                app_font.clone(),
                                                                muted,
                                                            )
                                                            .size()
                                                            .x
                                                            <= (app_badge_w - 10.0 * s).max(16.0)
                                                    });
                                                ui.painter().text(
                                                    badge_rect.center(),
                                                    Align2::CENTER_CENTER,
                                                    clip_lbl,
                                                    app_font,
                                                    muted,
                                                );
                                            }
                                        },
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
                                FontId::proportional(11.0 * s),
                                body_col,
                                text_w,
                                align,
                            );
                            body_job.wrap.max_rows = 2;
                            body_job.wrap.break_anywhere = false;
                            let body_gal = ui.painter().layout_job(body_job);
                            let (b_rect, _) = ui.allocate_exact_size(
                                Vec2::new(text_w, body_gal.size().y.min(31.0 * s)),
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
                        let q_text_col = readable_brand_color_for_bg(accent, is_light);
                        ui.allocate_ui_with_layout(
                            Vec2::new(30.0 * s, 22.0 * s),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let (qr, _) = ui.allocate_exact_size(
                                    Vec2::new(28.0 * s, 19.0 * s),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(
                                    qr,
                                    CornerRadius::same(9),
                                    scale_color_alpha(accent, 0.20),
                                );
                                ui.painter().text(
                                    qr.center(),
                                    Align2::CENTER_CENTER,
                                    format!("+{queued}"),
                                    FontId::monospace(9.8 * s),
                                    q_text_col,
                                );
                            },
                        );
                    }
                },
            );

            if let Some(frac) = bar_frac {
                let track_h = 2.4 * s;
                let track_w = (full_w * 0.92).max(40.0);
                let (row_rect, _) =
                    ui.allocate_exact_size(Vec2::new(full_w, track_h + 2.0 * s), Sense::hover());
                let track_rect = Rect::from_center_size(
                    Pos2::new(row_rect.center().x, row_rect.bottom() - track_h * 0.5),
                    Vec2::new(track_w, track_h),
                );
                let r = CornerRadius::same(2);
                ui.painter().rect_filled(track_rect, r, track_col);
                let fill_w = (track_w * frac).max(0.0);
                if fill_w > 0.5 {
                    let fill_rect =
                        Rect::from_center_size(track_rect.center(), Vec2::new(fill_w, track_h));
                    ui.painter().rect_filled(fill_rect, r, accent);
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
        if next != IslandTab::GameGuide {
            self.close_game_guide_browser();
        }
        self.volume_popup_open = false;
        self.lyrics_volume_popup_open = false;
        self.controls_modal = None;
        self.controls_modal_at = None;
        self.controls_modal_closing = None;
        self.controls_wifi_pw_target = None;
        self.controls_wifi_pw_input.clear();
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

    fn render_expanded(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        now: Instant,
        outer_card: Rect,
    ) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let s = self.config.scale;
        let nav_card = ui.max_rect();
        let swipe_allowed = self.state.active.is_none()
            && !(self.active_tab == IslandTab::Controls && self.controls_modal.is_some())
            && !ctx.egui_wants_keyboard_input();
        if swipe_allowed {
            let (pressed, down, press_origin, latest_pos) = ui.input(|i| {
                (
                    i.pointer.primary_pressed(),
                    i.pointer.primary_down(),
                    i.pointer.press_origin(),
                    i.pointer.latest_pos(),
                )
            });
            if pressed {
                self.tab_swipe_origin = press_origin.filter(|p| nav_card.contains(*p));
                self.tab_swipe_drag_consumed = false;
            }
            if down
                && !self.tab_swipe_drag_consumed
                && ctx.dragged_id().is_none()
                && let (Some(origin), Some(pos)) = (self.tab_swipe_origin, latest_pos)
            {
                let delta = pos - origin;
                if delta.x.abs() >= 44.0 * s && delta.x.abs() >= delta.y.abs() * 1.4 {
                    self.tab_swipe_drag_consumed = true;
                    let dir = if delta.x < 0.0 { 1 } else { -1 };
                    let next = navigate_tab(self.active_tab, dir, &self.config);
                    self.switch_tab(next, dir as f32, ctx);
                }
            }
            if !down {
                self.tab_swipe_origin = None;
                self.tab_swipe_drag_consumed = false;
            }
        } else {
            self.tab_swipe_origin = None;
            self.tab_swipe_drag_consumed = false;
        }
        let (tab_opacity, tab_dx) = match self.tab_switch {
            Some(sw) => {
                let (ease, slide) = tab_transition_state(&sw, now).unwrap_or((1.0, 0.0));
                let dx = if self.config.reduced_motion { 0.0 } else { slide * 12.0 * s };
                (ease.clamp(0.15, 1.0), dx)
            }
            None => (1.0, 0.0),
        };

        if let Some(item) = &self.state.active {
            let body_col = notif_body_color32(text_col);
            let is_update_notif =
                item.id.starts_with("update-v") && self.available_update.is_some();
            let now_unix = chrono::Utc::now().timestamp().max(0) as u64;
            let age_lbl = format_notif_age(now_unix, item.timestamp);
            let queued = self.state.queued_count();
            let bar_frac = self.state.collapse_remaining_frac(now);
            let mut open_settings_clicked = false;
            let mut open_inbox_clicked = false;
            let mut dismiss_clicked = false;
            let mut install_update_clicked = false;

            // Asymmetric Hero Split: Left emblem & queue column, right message & action dock.
            let full_w = ui.available_width().max(180.0);
            let full_h = ui.available_height().max(90.0 * s);
            let hero_w = (82.0 * s).min(full_w * 0.24);
            let col_gap = 12.0 * s;
            let right_w = (full_w - hero_w - col_gap).max(120.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(hero_w, full_h),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.set_clip_rect(ui.max_rect());
                        ui.add_space(4.0 * s);
                        let sq_sz = 52.0 * s;
                        let (sq_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(sq_sz), Sense::hover());
                        let [br, bg, bb, _] = self.config.bg_color;
                        let [ar, ag, ab, _] = accent.to_srgba_unmultiplied();
                        let well_col = Color32::from_rgb(
                            lerp_u8(br, ar, 0.14),
                            lerp_u8(bg, ag, 0.14),
                            lerp_u8(bb, ab, 0.14),
                        );
                        ui.painter().rect_filled(
                            sq_rect,
                            CornerRadius::same((14.0 * s).round() as u8),
                            well_col,
                        );
                        paint_notif_avatar_in_rect(
                            ui.painter(),
                            Rect::from_center_size(sq_rect.center(), Vec2::splat(34.0 * s)),
                            &item.app_name,
                            self.lookup_notif_icon(item),
                            accent,
                            s,
                        );
                        ui.painter().circle_filled(
                            Pos2::new(sq_rect.right() - 5.0 * s, sq_rect.bottom() - 5.0 * s),
                            3.0 * s,
                            accent,
                        );

                        ui.add_space(5.0 * s);
                        let app_font = ui_bold_font(10.0 * s);
                        let clipped_app = truncate_with_ellipsis(&item.app_name, |t| {
                            ui.painter()
                                .layout_no_wrap(t.to_owned(), app_font.clone(), text_col)
                                .size()
                                .x
                                <= hero_w - 4.0 * s
                        });
                        ui.label(RichText::new(clipped_app).font(app_font).color(text_col));
                        ui.label(
                            RichText::new(&age_lbl)
                                .font(FontId::monospace(9.0 * s))
                                .color(muted),
                        );
                        if queued > 0 {
                            ui.add_space(3.0 * s);
                            let q_text_col = readable_brand_color_for_bg(accent, is_light);
                            let (qp_rect, qp_resp) = ui.allocate_exact_size(
                                Vec2::new((hero_w - 8.0 * s).max(48.0), 17.0 * s),
                                Sense::click(),
                            );
                            let qp_resp = qp_resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Open notification queue");
                            ui.painter().rect_filled(
                                qp_rect,
                                CornerRadius::same(8),
                                scale_color_alpha(
                                    accent,
                                    if qp_resp.hovered() { 0.30 } else { 0.18 },
                                ),
                            );
                            ui.painter().text(
                                qp_rect.center(),
                                Align2::CENTER_CENTER,
                                format!("+{queued} queued"),
                                FontId::monospace(8.8 * s),
                                q_text_col,
                            );
                            if qp_resp.clicked() {
                                open_inbox_clicked = true;
                            }
                        }
                    },
                );

                ui.add_space(col_gap);

                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, full_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_clip_rect(ui.max_rect());
                        let timer_h = if bar_frac.is_some() { 6.0 * s } else { 0.0 };
                        let dock_h = 28.0 * s;
                        let msg_h = (full_h - dock_h - timer_h - 6.0 * s).max(46.0 * s);

                        egui::ScrollArea::vertical()
                            .id_salt("active_notif_body_scroll")
                            .max_height(msg_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                render_aligned_wrapped_text(
                                    ui,
                                    &item.title,
                                    ui_bold_font(14.5 * s),
                                    text_col,
                                    right_w,
                                    egui::Align::Min,
                                );
                                if !item.body.is_empty() {
                                    ui.add_space(5.0 * s);
                                    render_aligned_wrapped_text(
                                        ui,
                                        &item.body,
                                        FontId::proportional(12.0 * s),
                                        body_col,
                                        right_w,
                                        egui::Align::Min,
                                    );
                                }
                            });

                        if let Some(frac) = bar_frac {
                            let (rail_box, _) =
                                ui.allocate_exact_size(Vec2::new(right_w, timer_h), Sense::hover());
                            let rail_r = Rect::from_center_size(
                                rail_box.center(),
                                Vec2::new(right_w, 2.2 * s),
                            );
                            ui.painter().rect_filled(
                                rail_r,
                                CornerRadius::same(2),
                                surface_tint(is_light, 16),
                            );
                            if frac > 0.01 {
                                let fill_r = Rect::from_min_max(
                                    rail_r.min,
                                    Pos2::new(
                                        rail_r.left() + rail_r.width() * frac,
                                        rail_r.bottom(),
                                    ),
                                );
                                ui.painter()
                                    .rect_filled(fill_r, CornerRadius::same(2), accent);
                            }
                        }

                        ui.add_space(4.0 * s);
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, dock_h),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 5.0 * s;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Inbox")
                                                .font(FontId::proportional(10.5 * s))
                                                .color(text_col),
                                        )
                                        .min_size(Vec2::new(50.0 * s, 25.0 * s))
                                        .fill(surface_tint(is_light, 14))
                                        .corner_radius(CornerRadius::same(8)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    open_inbox_clicked = true;
                                }
                                if icon_button(
                                    ui,
                                    IconKind::Settings,
                                    Vec2::splat(25.0 * s),
                                    12.5 * s,
                                    muted,
                                    surface_tint(is_light, 14),
                                    CornerRadius::same(8),
                                )
                                .on_hover_text("Notification settings")
                                .clicked()
                                {
                                    open_settings_clicked = true;
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0 * s;
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Dismiss")
                                                        .font(FontId::proportional(10.8 * s))
                                                        .color(text_col),
                                                )
                                                .min_size(Vec2::new(70.0 * s, 25.0 * s))
                                                .fill(surface_tint(is_light, 22))
                                                .corner_radius(CornerRadius::same(8)),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            dismiss_clicked = true;
                                        }
                                        if is_update_notif
                                            && ui
                                                .add_enabled(
                                                    !self.update_installing,
                                                    egui::Button::new(
                                                        RichText::new(if self.update_installing {
                                                            "Updating..."
                                                        } else {
                                                            "Install update"
                                                        })
                                                        .font(ui_bold_font(10.8 * s))
                                                        .color(contrast_fg(accent)),
                                                    )
                                                    .min_size(Vec2::new(90.0 * s, 25.0 * s))
                                                    .fill(accent)
                                                    .corner_radius(CornerRadius::same(8)),
                                                )
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .clicked()
                                        {
                                            install_update_clicked = true;
                                        }
                                    },
                                );
                            },
                        );
                    },
                );
            });

            if open_settings_clicked {
                self.open_settings(SettingsTab::Notifications, ctx);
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
        let dock_h = if is_music_card { 16.0 * s } else { 22.0 * s };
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
        let controls_modal_blocking =
            self.active_tab == IslandTab::Controls && self.controls_modal.is_some();
        let controls_modal_visible = self.active_tab == IslandTab::Controls
            && (self.controls_modal.is_some() || self.controls_modal_closing.is_some());

        ui.scope_builder(
            egui::UiBuilder::new().max_rect(content_rect.translate(Vec2::new(tab_dx, 0.0))),
            |ui| {
                if controls_modal_blocking {
                    ui.disable();
                }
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
                    ui_bold_font(11.5 * s),
                    text_col,
                );
                if self.active_tab != IslandTab::Overview {
                    let (time_str, date_str, _) = clock_display_parts_with_date(&self.config);
                    paint_expanded_header_clock(
                        ui.painter(),
                        hdr_rect,
                        &time_str,
                        &date_str,
                        text_col,
                        muted,
                        s,
                    );
                }
                let gear_sz = Vec2::splat(24.0 * s);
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
                    surface_tint(is_light, 28)
                } else {
                    surface_tint(is_light, 12)
                };
                ui.painter()
                    .rect_filled(gear_rect, CornerRadius::same(6), gear_bg);
                paint_icon(
                    ui.painter(),
                    Rect::from_center_size(gear_rect.center(), Vec2::splat(13.0 * s)),
                    IconKind::Settings,
                    muted,
                );
                if gear_resp.clicked() {
                    self.open_settings(SettingsTab::Appearance, ctx);
                }
                // The docked browser covers the tab body, so its Close control has to live in
                // the header strip that stays above the browser window.
                if self.guide_browser.is_some() {
                    let close_sz = Vec2::new(50.0 * s, 20.0 * s);
                    let close_rect = Rect::from_center_size(
                        Pos2::new(
                            gear_rect.left() - 6.0 * s - close_sz.x * 0.5,
                            hdr_rect.center().y,
                        ),
                        close_sz,
                    );
                    let close_resp = ui
                        .interact(
                            close_rect,
                            ui.scope_id().with("hdr_guide_close_btn"),
                            Sense::click(),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text("Close docked browser tab");
                    ui.painter()
                        .rect_filled(close_rect, CornerRadius::same(6), accent);
                    ui.painter().text(
                        close_rect.center(),
                        Align2::CENTER_CENTER,
                        "Close",
                        ui_bold_font(9.0 * s),
                        contrast_fg(accent),
                    );
                    if close_resp.clicked() {
                        self.close_game_guide_browser();
                    }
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
                    IslandTab::GameGuide => self.render_game_guide_tab(ui, ctx),
                    IslandTab::Discord => self.render_discord_tab(ui, ctx),
                    IslandTab::System => self.render_system_tab(ui, ctx),
                    IslandTab::Battery => self.render_battery_tab(ui, ctx),
                }
            },
        );
        ui.add_enabled_ui(!controls_modal_blocking, |ui| {
            self.draw_side_nav(ui, ctx, nav_card);
            self.draw_bottom_slider_dots(ui, ctx, nav_card, dock_h);
        });
        if controls_modal_visible {
            self.render_controls_modal(ui, ctx, outer_card, now);
        }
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
        let muted = self.muted_color32();
        let text_col = self.text_color32();
        let btn = Vec2::new(20.0 * s, 28.0 * s);
        let y = card.center().y - btn.y * 0.5;
        for (kind, dir, x) in [
            (IconKind::ChevronLeft, -1, card.min.x + 2.0 * s),
            (IconKind::ChevronRight, 1, card.max.x - btn.x - 2.0 * s),
        ] {
            let rect = Rect::from_min_size(Pos2::new(x, y), btn);
            let resp = ui
                .interact(
                    rect,
                    ui.scope_id().with(format!("side_nav_{dir}")),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let bg = surface_tint(is_light, if resp.hovered() { 34 } else { 18 });
            let fg = if resp.hovered() { text_col } else { muted };
            ui.painter()
                .rect_filled(rect, CornerRadius::same((6.0 * s).round() as u8), bg);
            paint_icon(
                ui.painter(),
                Rect::from_center_size(rect.center(), Vec2::splat(12.0 * s)),
                kind,
                fg,
            );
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

        let prev_lyric_opts = self.lyric_fetch_opts();
        let total = self.notification_history.len();

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0 * s;
            ui.label(
                RichText::new(format!("{total} recent"))
                    .font(FontId::monospace(10.5 * s))
                    .color(muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0 * s;
                if total > 0
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new("Clear")
                                    .font(FontId::proportional(9.8 * s))
                                    .color(muted),
                            )
                            .fill(surface_tint(is_light, 14))
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                {
                    self.notification_history.clear();
                    self.notif_icon_cache.clear();
                    self.notif_expanded_groups.clear();
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Test")
                                .font(FontId::proportional(9.8 * s))
                                .color(text_col),
                        )
                        .fill(surface_tint(is_light, 18))
                        .corner_radius(CornerRadius::same(6)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.push_test_notification(now);
                }
                let paused = self.state.paused;
                let dnd_fill = if paused {
                    accent
                } else {
                    surface_tint(is_light, 14)
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if paused { "DND on" } else { "DND" })
                                .font(FontId::proportional(9.8 * s))
                                .color(if paused { contrast_fg(accent) } else { muted }),
                        )
                        .fill(dnd_fill)
                        .corner_radius(CornerRadius::same(6)),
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
                    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36)
                } else {
                    surface_tint(is_light, 14)
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if popups_on { "Popups on" } else { "Popups off" })
                                .font(FontId::proportional(9.8 * s))
                                .color(if popups_on { accent } else { muted }),
                        )
                        .fill(pop_fill)
                        .corner_radius(CornerRadius::same(6)),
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
                CornerRadius::same((8.0 * s).round() as u8),
                surface_tint(is_light, 10),
            );
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.center().y - 10.0 * s),
                    Vec2::splat(16.0 * s),
                ),
                IconKind::Bell,
                muted,
            );
            ui.painter().text(
                Pos2::new(rect.center().x, rect.center().y + 10.0 * s),
                Align2::CENTER_CENTER,
                "No notifications yet",
                FontId::proportional(11.0 * s),
                muted,
            );
            return;
        }

        let now_unix = chrono::Utc::now().timestamp().max(0) as u64;
        let card_bg = surface_tint(is_light, 14);
        let card_rad = CornerRadius::same((8.0 * s).round() as u8);
        let row_w = ui.available_width().max(120.0);

        let mut remove_id: Option<String> = None;
        let mut clear_group_key: Option<String> = None;
        let mut toggle_group_key: Option<String> = None;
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

        // Owned group snapshots avoid holding an immutable borrow on `self.notification_history`
        // across mutable `self.notif_swipe` and icon-texture lookups.
        let history_items: Vec<NotificationItem> =
            self.notification_history.iter().cloned().collect();
        let groups = group_notifications(&history_items);

        // Notification list stays strictly left-aligned regardless of config.text_align.
        egui::ScrollArea::vertical()
            .id_salt("notif_history_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0 * s;
                    for group in &groups {
                        if group.items.len() <= 1 {
                            if let Some(item) = group.items.first() {
                                let icon_tex = self.lookup_notif_icon(item);
                                render_notif_item_card(
                                    ui,
                                    ctx,
                                    item,
                                    icon_tex,
                                    row_w,
                                    now_unix,
                                    pointer_delta,
                                    accent,
                                    text_col,
                                    muted,
                                    body_col,
                                    card_bg,
                                    card_rad,
                                    s,
                                    &mut self.notif_swipe,
                                    &mut remove_id,
                                );
                            }
                            continue;
                        }

                        let expanded = self.notif_expanded_groups.contains(&group.key);
                        let latest = group.items[0];
                        let latest_tex = self.lookup_notif_icon(latest);
                        let count = group.items.len();

                        if !expanded {
                            let stack_gap = 4.0 * s;
                            let front_h = if latest.body.is_empty() {
                                46.0 * s
                            } else {
                                60.0 * s
                            };
                            let (slot_rect, card_resp) = ui.allocate_exact_size(
                                Vec2::new(row_w, front_h + stack_gap),
                                Sense::click(),
                            );
                            let card_resp = card_resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Click to expand group");
                            let front_rect =
                                Rect::from_min_size(slot_rect.min, Vec2::new(row_w, front_h));
                            let back_rect = front_rect
                                .translate(Vec2::new(0.0, stack_gap))
                                .shrink2(Vec2::new(6.0 * s, 0.0));
                            let p = ui.painter();
                            p.rect_filled(back_rect, card_rad, surface_tint(is_light, 9));
                            p.rect_filled(
                                front_rect,
                                card_rad,
                                surface_tint(is_light, if card_resp.hovered() { 20 } else { 15 }),
                            );

                            let close_btn = Rect::from_center_size(
                                Pos2::new(
                                    front_rect.right() - 15.0 * s,
                                    front_rect.top() + 14.0 * s,
                                ),
                                Vec2::splat(16.0 * s),
                            );
                            let close_resp = ui
                                .interact(
                                    close_btn.expand(3.0 * s),
                                    ui.scope_id().with(("notif_grp_clr", &group.key)),
                                    Sense::click(),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Clear group");
                            if close_resp.hovered() {
                                ui.painter().circle_filled(
                                    close_btn.center(),
                                    7.5 * s,
                                    Color32::from_rgba_unmultiplied(210, 64, 72, 46),
                                );
                            }
                            paint_icon(
                                ui.painter(),
                                close_btn.shrink(4.0 * s),
                                IconKind::Close,
                                if close_resp.hovered() {
                                    Color32::from_rgb(240, 128, 130)
                                } else {
                                    muted
                                },
                            );

                            let inner = front_rect.shrink2(Vec2::new(10.0 * s, 7.0 * s));
                            let cp = ui.painter().with_clip_rect(front_rect);
                            let icon_sz = 24.0 * s;
                            let icon_rect = Rect::from_min_size(
                                Pos2::new(inner.left(), inner.center().y - icon_sz * 0.5),
                                Vec2::splat(icon_sz),
                            );
                            paint_notif_avatar_in_rect(
                                &cp,
                                icon_rect,
                                group.app_name,
                                latest_tex,
                                accent,
                                s,
                            );
                            let text_left = icon_rect.right() + 8.0 * s;
                            let text_right = (close_btn.left() - 6.0 * s).max(text_left + 40.0);
                            let text_w = text_right - text_left;

                            let badge_txt = format!("{count} alerts");
                            let age_lbl = format_notif_age(now_unix, latest.timestamp);
                            let meta_txt = format!("+{count}  {age_lbl}");
                            let meta_gal = cp.layout_no_wrap(
                                meta_txt,
                                FontId::proportional(9.2 * s),
                                readable_brand_color_for_bg(accent, is_light),
                            );
                            let app_font = ui_bold_font(11.4 * s);
                            let app_budget = (text_w - meta_gal.size().x - 8.0 * s).max(28.0);
                            let shown_app = truncate_with_ellipsis(group.app_name, |t| {
                                cp.layout_no_wrap(t.to_owned(), app_font.clone(), text_col)
                                    .size()
                                    .x
                                    <= app_budget
                            });
                            let app_gal = cp.layout_no_wrap(shown_app, app_font, text_col);
                            cp.galley(
                                Pos2::new(text_left, inner.top()),
                                app_gal,
                                Color32::TRANSPARENT,
                            );
                            cp.galley(
                                Pos2::new(text_right - meta_gal.size().x, inner.top() + 1.5 * s),
                                meta_gal,
                                Color32::TRANSPARENT,
                            );

                            let summary_txt = if latest.body.is_empty() {
                                format!("{} — {badge_txt}", latest.title)
                            } else {
                                format!("{} — {}", latest.title, latest.body)
                            };
                            let sum_font = FontId::proportional(10.1 * s);
                            let shown_sum = truncate_with_ellipsis(&summary_txt, |t| {
                                cp.layout_no_wrap(t.to_owned(), sum_font.clone(), body_col)
                                    .size()
                                    .x
                                    <= text_w
                            });
                            cp.text(
                                Pos2::new(text_left, inner.top() + 17.5 * s),
                                Align2::LEFT_TOP,
                                shown_sum,
                                sum_font,
                                body_col,
                            );

                            if close_resp.clicked() {
                                clear_group_key = Some(group.key.clone());
                            } else if card_resp.clicked() {
                                toggle_group_key = Some(group.key.clone());
                            }
                        } else {
                            let hdr_h = 26.0 * s;
                            let (hdr_rect, hdr_resp) =
                                ui.allocate_exact_size(Vec2::new(row_w, hdr_h), Sense::click());
                            let hdr_resp = hdr_resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Click to collapse group");
                            ui.painter().rect_filled(
                                hdr_rect,
                                CornerRadius::same((7.0 * s).round() as u8),
                                surface_tint(is_light, if hdr_resp.hovered() { 22 } else { 18 }),
                            );
                            let inner_h = hdr_rect.shrink2(Vec2::new(8.0 * s, 4.0 * s));
                            let av_rect = Rect::from_center_size(
                                Pos2::new(inner_h.left() + 8.0 * s, hdr_rect.center().y),
                                Vec2::splat(16.0 * s),
                            );
                            paint_notif_avatar_in_rect(
                                ui.painter(),
                                av_rect,
                                group.app_name,
                                latest_tex,
                                accent,
                                s,
                            );
                            ui.painter().text(
                                Pos2::new(av_rect.right() + 6.0 * s, hdr_rect.center().y),
                                Align2::LEFT_CENTER,
                                format!("{}  ({count})", group.app_name),
                                ui_bold_font(10.6 * s),
                                text_col,
                            );

                            let clr_btn = Rect::from_center_size(
                                Pos2::new(inner_h.right() - 8.0 * s, hdr_rect.center().y),
                                Vec2::splat(16.0 * s),
                            );
                            let clr_resp = ui
                                .interact(
                                    clr_btn.expand(3.0 * s),
                                    ui.scope_id().with(("notif_exp_clr", &group.key)),
                                    Sense::click(),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Clear group");
                            paint_icon(
                                ui.painter(),
                                clr_btn.shrink(4.0 * s),
                                IconKind::Close,
                                if clr_resp.hovered() {
                                    Color32::from_rgb(240, 128, 130)
                                } else {
                                    muted
                                },
                            );
                            ui.painter().text(
                                Pos2::new(clr_btn.left() - 8.0 * s, hdr_rect.center().y),
                                Align2::RIGHT_CENTER,
                                "Collapse",
                                FontId::proportional(9.2 * s),
                                readable_brand_color_for_bg(accent, is_light),
                            );

                            if clr_resp.clicked() {
                                clear_group_key = Some(group.key.clone());
                            } else if hdr_resp.clicked() {
                                toggle_group_key = Some(group.key.clone());
                            }

                            let gutter_w = 10.0 * s;
                            let child_w = (row_w - gutter_w).max(100.0);
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                let (bar_r, _) = ui.allocate_exact_size(
                                    Vec2::new(gutter_w, 12.0 * s),
                                    Sense::hover(),
                                );
                                let list_resp = ui.allocate_ui_with_layout(
                                    Vec2::new(child_w, 10.0),
                                    egui::Layout::top_down(egui::Align::Min),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0 * s;
                                        for item in &group.items {
                                            let child_tex = self.lookup_notif_icon(item);
                                            render_notif_item_card(
                                                ui,
                                                ctx,
                                                item,
                                                child_tex,
                                                child_w,
                                                now_unix,
                                                pointer_delta,
                                                accent,
                                                text_col,
                                                muted,
                                                body_col,
                                                card_bg,
                                                card_rad,
                                                s,
                                                &mut self.notif_swipe,
                                                &mut remove_id,
                                            );
                                        }
                                    },
                                );
                                let spine = Rect::from_min_max(
                                    Pos2::new(
                                        bar_r.center().x - 1.0 * s,
                                        list_resp.response.rect.top() + 4.0 * s,
                                    ),
                                    Pos2::new(
                                        bar_r.center().x + 1.0 * s,
                                        list_resp.response.rect.bottom() - 4.0 * s,
                                    ),
                                );
                                if spine.height() > 4.0 {
                                    ui.painter().rect_filled(
                                        spine,
                                        CornerRadius::same(1),
                                        scale_color_alpha(accent, 0.55),
                                    );
                                }
                            });
                        }
                    }
                });
            });

        if let Some(key) = toggle_group_key {
            if !self.notif_expanded_groups.remove(&key) {
                self.notif_expanded_groups.insert(key);
            }
            ctx.request_repaint();
        }
        if let Some(key) = clear_group_key {
            self.notification_history
                .retain(|n| notif_group_key(&n.app_name) != key);
            self.notif_expanded_groups.remove(&key);
            ctx.request_repaint();
        }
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

        let avail_w = ui.available_width().max(220.0 * s);
        let avail_h = ui.available_height().max(132.0 * s);
        let gap = 8.0 * s;

        let card_bg = surface_tint(is_light, 12);
        let card_hover = surface_tint(is_light, 22);
        let card_rad = CornerRadius::same((10.0 * s).round() as u8);
        let sub_rad = CornerRadius::same((8.0 * s).round() as u8);

        let mut switch_target: Option<IslandTab> = None;
        self.sync_album_art_texture(&ctx);

        let (time_str, tz_opt) = clock_display_parts(&self.config);
        let date_str = chrono::Local::now().format("%a, %b %-d").to_string();
        let now_utc = chrono::Utc::now().timestamp();
        let next_event = upcoming_events(&self.calendar_events, now_utc, 1);

        let top_h = ((avail_h - gap) * 0.56).round().max(68.0 * s);
        let bot_h = (avail_h - top_h - gap).max(48.0 * s);
        let hero_w = ((avail_w - gap) * 0.44).round().max(110.0 * s);
        let stack_w = (avail_w - hero_w - gap).max(110.0 * s);

        let (root_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, avail_h), Sense::hover());
        let p = ui.painter();

        // Top-left hero clock block (not clickable; anchors the screen cleanly).
        let clock_rect = Rect::from_min_size(root_rect.min, Vec2::new(hero_w, top_h));
        p.rect_filled(clock_rect, card_rad, card_bg);
        let c_in = clock_rect.shrink2(Vec2::new(12.0 * s, 8.0 * s));
        let cp = p.with_clip_rect(c_in);
        paint_icon(
            &cp,
            Rect::from_min_size(c_in.min, Vec2::splat(11.0 * s)),
            IconKind::Clock,
            muted,
        );
        let tz_tag = tz_opt
            .as_deref()
            .filter(|t| !t.is_empty())
            .map_or(date_str.clone(), |t| format!("{date_str} · {t}"));
        cp.text(
            Pos2::new(c_in.left() + 15.0 * s, c_in.top() + 5.5 * s),
            Align2::LEFT_CENTER,
            tz_tag,
            FontId::proportional(9.5 * s),
            muted,
        );
        if self.config.show_idle_mascot {
            let m_sz = 20.0 * s;
            let m_rect = Rect::from_min_size(
                Pos2::new(c_in.right() - m_sz, c_in.bottom() - m_sz),
                Vec2::splat(m_sz),
            );
            let col = if self.state.paused { muted } else { text_col };
            if !self.state.paused && self.media.as_ref().is_some_and(|m| m.is_playing) {
                let secs = self.play_elapsed_secs(now);
                paint_mascot_music(
                    &cp,
                    m_rect,
                    self.mascot_eye_offset,
                    self.mascot_eye_open,
                    None,
                    col,
                    mascot_music_motion(secs),
                );
            } else {
                paint_mascot_fx(
                    &cp,
                    m_rect,
                    self.mascot_eye_offset,
                    self.mascot_eye_open,
                    None,
                    col,
                );
            }
        }
        let time_font = ui_bold_font((22.0 * s).min((c_in.width() * 0.22).max(14.0 * s)));
        cp.text(
            Pos2::new(c_in.left(), c_in.bottom() - 2.0 * s),
            Align2::LEFT_BOTTOM,
            &time_str,
            time_font,
            text_col,
        );

        // Top-right contextual stack: Now playing (or Notifications) + Upcoming Schedule (or Focus).
        let stack_x = clock_rect.right() + gap;
        let row_h = ((top_h - 4.0 * s) * 0.5).max(28.0 * s);
        let row_a_rect = Rect::from_min_size(
            Pos2::new(stack_x, root_rect.top()),
            Vec2::new(stack_w, row_h),
        );
        let row_b_rect = Rect::from_min_size(
            Pos2::new(stack_x, row_a_rect.bottom() + 4.0 * s),
            Vec2::new(stack_w, row_h),
        );

        // Slot A: Media (if enabled) otherwise Notifications.
        let slot_a_tab = if self.config.show_lyrics {
            IslandTab::Music
        } else {
            IslandTab::Notifications
        };
        let resp_a = ui
            .interact(row_a_rect, ui.scope_id().with("home_row_a"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        p.rect_filled(
            row_a_rect,
            sub_rad,
            if resp_a.hovered() {
                card_hover
            } else {
                card_bg
            },
        );
        let a_in = row_a_rect.shrink2(Vec2::new(8.0 * s, 6.0 * s));
        let ap = p.with_clip_rect(a_in);
        if self.config.show_lyrics {
            let icon_sz = a_in.height().min(24.0 * s);
            let a_rect = Rect::from_min_size(
                Pos2::new(a_in.left(), a_in.center().y - icon_sz * 0.5),
                Vec2::splat(icon_sz),
            );
            let a_cr = CornerRadius::same((6.0 * s).round() as u8);
            if let Some(track) = &self.media {
                if let Some(tex) = &self.album_art_tex {
                    ap.add(
                        RectShape::filled(a_rect, a_cr, Color32::WHITE).with_texture(
                            tex.id(),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        ),
                    );
                } else {
                    ap.rect_filled(a_rect, a_cr, surface_tint(is_light, 20));
                    paint_icon(
                        &ap,
                        Rect::from_center_size(a_rect.center(), Vec2::splat(12.0 * s)),
                        IconKind::MusicNote,
                        accent,
                    );
                }
                let status_lbl = if track.is_playing {
                    "Playing"
                } else {
                    "Paused"
                };
                let st_col = if track.is_playing { accent } else { muted };
                let st_gal =
                    ap.layout_no_wrap(status_lbl.to_owned(), FontId::proportional(9.0 * s), st_col);
                let tx_x = a_rect.right() + 8.0 * s;
                let tx_w = (a_in.right() - tx_x - st_gal.size().x - 8.0 * s).max(20.0);
                let title_font = ui_bold_font(10.2 * s);
                let shown_t = truncate_with_ellipsis(&track.title, |t| {
                    ap.layout_no_wrap(t.to_owned(), title_font.clone(), text_col)
                        .size()
                        .x
                        <= tx_w
                });
                let sub_txt = if track.artist.is_empty() {
                    "Music"
                } else {
                    track.artist.as_str()
                };
                let sub_font = FontId::proportional(8.8 * s);
                let shown_s = truncate_with_ellipsis(sub_txt, |t| {
                    ap.layout_no_wrap(t.to_owned(), sub_font.clone(), muted)
                        .size()
                        .x
                        <= (a_in.right() - tx_x).max(20.0)
                });
                ap.text(
                    Pos2::new(tx_x, a_in.center().y - 5.5 * s),
                    Align2::LEFT_CENTER,
                    shown_t,
                    title_font,
                    text_col,
                );
                ap.text(
                    Pos2::new(tx_x, a_in.center().y + 6.0 * s),
                    Align2::LEFT_CENTER,
                    shown_s,
                    sub_font,
                    muted,
                );
                ap.galley(
                    Pos2::new(a_in.right() - st_gal.size().x, a_in.top() + 1.0 * s),
                    st_gal,
                    Color32::TRANSPARENT,
                );
            } else {
                ap.rect_filled(a_rect, a_cr, surface_tint(is_light, 18));
                paint_icon(
                    &ap,
                    Rect::from_center_size(a_rect.center(), Vec2::splat(12.0 * s)),
                    IconKind::MusicNote,
                    muted,
                );
                ap.text(
                    Pos2::new(a_rect.right() + 8.0 * s, a_in.center().y),
                    Align2::LEFT_CENTER,
                    "No media playing",
                    FontId::proportional(10.0 * s),
                    muted,
                );
            }
        } else {
            paint_icon(
                &ap,
                Rect::from_min_size(
                    Pos2::new(a_in.left(), a_in.center().y - 6.0 * s),
                    Vec2::splat(12.0 * s),
                ),
                IconKind::Bell,
                if self.notification_history.is_empty() {
                    muted
                } else {
                    accent
                },
            );
            let txt = self
                .notification_history
                .front()
                .map(|n| n.title.as_str())
                .unwrap_or("No recent alerts");
            ap.text(
                Pos2::new(a_in.left() + 18.0 * s, a_in.center().y),
                Align2::LEFT_CENTER,
                truncate_with_ellipsis(txt, |t| t.chars().count() <= 26),
                FontId::proportional(10.0 * s),
                text_col,
            );
        }
        if resp_a.clicked() {
            switch_target = Some(slot_a_tab);
        }

        // Slot B: Next Calendar event (if enabled) or Focus timer or Alerts.
        let slot_b_tab = if self.config.show_calendar {
            IslandTab::Calendar
        } else if self.config.show_pomodoro {
            IslandTab::Pomodoro
        } else {
            IslandTab::Notifications
        };
        let resp_b = ui
            .interact(row_b_rect, ui.scope_id().with("home_row_b"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter();
        p.rect_filled(
            row_b_rect,
            sub_rad,
            if resp_b.hovered() {
                card_hover
            } else {
                card_bg
            },
        );
        let b_in = row_b_rect.shrink2(Vec2::new(8.0 * s, 6.0 * s));
        let bp = p.with_clip_rect(b_in);
        if self.config.show_calendar {
            paint_icon(
                &bp,
                Rect::from_min_size(
                    Pos2::new(b_in.left(), b_in.center().y - 6.0 * s),
                    Vec2::splat(12.0 * s),
                ),
                IconKind::Calendar,
                if next_event.is_empty() { muted } else { accent },
            );
            let tx_x = b_in.left() + 18.0 * s;
            if let Some(ev) = next_event.first() {
                let cd = format_countdown(ev.start_utc, ev.end_utc, now_utc);
                let cd_gal = bp.layout_no_wrap(cd, FontId::monospace(9.2 * s), accent);
                let tx_w = (b_in.right() - tx_x - cd_gal.size().x - 8.0 * s).max(20.0);
                let e_font = ui_bold_font(10.0 * s);
                let shown = truncate_with_ellipsis(&ev.summary, |t| {
                    bp.layout_no_wrap(t.to_owned(), e_font.clone(), text_col)
                        .size()
                        .x
                        <= tx_w
                });
                bp.text(
                    Pos2::new(tx_x, b_in.center().y - 5.0 * s),
                    Align2::LEFT_CENTER,
                    shown,
                    e_font,
                    text_col,
                );
                bp.text(
                    Pos2::new(tx_x, b_in.center().y + 5.5 * s),
                    Align2::LEFT_CENTER,
                    format_local_time(ev.start_utc),
                    FontId::monospace(8.8 * s),
                    muted,
                );
                bp.galley(
                    Pos2::new(b_in.right() - cd_gal.size().x, b_in.top() + 1.0 * s),
                    cd_gal,
                    Color32::TRANSPARENT,
                );
            } else {
                let msg = if self.config.google_calendar_ics_url.is_empty() {
                    "Calendar not linked"
                } else {
                    "No upcoming events"
                };
                bp.text(
                    Pos2::new(tx_x, b_in.center().y),
                    Align2::LEFT_CENTER,
                    msg,
                    FontId::proportional(10.0 * s),
                    muted,
                );
            }
        } else if self.config.show_pomodoro {
            paint_icon(
                &bp,
                Rect::from_min_size(
                    Pos2::new(b_in.left(), b_in.center().y - 6.0 * s),
                    Vec2::splat(12.0 * s),
                ),
                IconKind::Timer,
                if self.pomodoro.running { accent } else { muted },
            );
            bp.text(
                Pos2::new(b_in.left() + 18.0 * s, b_in.center().y),
                Align2::LEFT_CENTER,
                format!(
                    "{} · {}",
                    self.pomodoro.phase.short_label(),
                    self.pomodoro.format_mm_ss()
                ),
                FontId::monospace(10.2 * s),
                text_col,
            );
        } else {
            paint_icon(
                &bp,
                Rect::from_min_size(
                    Pos2::new(b_in.left(), b_in.center().y - 6.0 * s),
                    Vec2::splat(12.0 * s),
                ),
                IconKind::Bell,
                muted,
            );
            bp.text(
                Pos2::new(b_in.left() + 18.0 * s, b_in.center().y),
                Align2::LEFT_CENTER,
                format!("{} alerts saved", self.notification_history.len()),
                FontId::proportional(10.0 * s),
                muted,
            );
        }
        if resp_b.clicked() {
            switch_target = Some(slot_b_tab);
        }

        // Bottom asymmetric utility cards for quick jumps (max 4, no all-caps headers).
        #[derive(Clone, Copy)]
        enum BottomItem {
            Notifications,
            Todo,
            Pomodoro,
            System,
            Battery,
        }
        let mut items = vec![BottomItem::Notifications];
        if self.config.show_todo {
            items.push(BottomItem::Todo);
        }
        if self.config.show_pomodoro && self.config.show_calendar {
            items.push(BottomItem::Pomodoro);
        }
        items.push(BottomItem::System);
        if self.config.show_battery && items.len() < 4 {
            items.push(BottomItem::Battery);
        }
        items.truncate(4);

        let n = items.len().max(1);
        let cell_w = ((avail_w - gap * (n.saturating_sub(1) as f32)) / n as f32).max(60.0 * s);
        let bot_y = clock_rect.bottom() + gap;

        for (i, item) in items.into_iter().enumerate() {
            let rect = Rect::from_min_size(
                Pos2::new(root_rect.left() + (i as f32) * (cell_w + gap), bot_y),
                Vec2::new(cell_w, bot_h),
            );
            let target = match item {
                BottomItem::Notifications => IslandTab::Notifications,
                BottomItem::Todo => IslandTab::Todo,
                BottomItem::Pomodoro => IslandTab::Pomodoro,
                BottomItem::System => IslandTab::System,
                BottomItem::Battery => IslandTab::Battery,
            };
            let resp = ui
                .interact(rect, ui.scope_id().with(("home_bot", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let p = ui.painter();
            p.rect_filled(
                rect,
                sub_rad,
                if resp.hovered() { card_hover } else { card_bg },
            );
            let bi = rect.shrink2(Vec2::new(10.0 * s, 8.0 * s));
            let cp = p.with_clip_rect(bi);

            let (icon, title, value, detail, highlight): (IconKind, &str, String, String, bool) =
                match item {
                    BottomItem::Notifications => {
                        let count = self.notification_history.len();
                        let latest = self
                            .notification_history
                            .front()
                            .map(|n| n.app_name.clone())
                            .unwrap_or_else(|| "Empty".to_owned());
                        (
                            IconKind::Bell,
                            "Alerts",
                            count.to_string(),
                            latest,
                            count > 0,
                        )
                    }
                    BottomItem::Todo => {
                        let pending = self.todos.pending_count();
                        let total = self.todos.items.len();
                        let done = total.saturating_sub(pending);
                        (
                            IconKind::TodoCheck,
                            "Tasks",
                            format!("{pending}"),
                            if total == 0 {
                                "No tasks".to_owned()
                            } else {
                                format!("{done}/{total} done")
                            },
                            pending > 0,
                        )
                    }
                    BottomItem::Pomodoro => (
                        IconKind::Timer,
                        "Focus",
                        self.pomodoro.format_mm_ss(),
                        if self.pomodoro.running {
                            "Running".to_owned()
                        } else {
                            self.pomodoro.phase.short_label().to_owned()
                        },
                        self.pomodoro.running,
                    ),
                    BottomItem::System => {
                        let m = &self.system_metrics;
                        (
                            IconKind::Cpu,
                            "System",
                            format!("{:.0}%", m.cpu_pct),
                            format!("RAM {:.0}%", m.ram_pct),
                            false,
                        )
                    }
                    BottomItem::Battery => {
                        if let Some(b) = self.system_metrics.battery {
                            (
                                IconKind::Battery,
                                "Power",
                                format!("{}%", b.percent),
                                b.status.label().to_owned(),
                                matches!(b.status, crate::battery::BatteryStatus::Charging),
                            )
                        } else {
                            (
                                IconKind::Battery,
                                "Power",
                                "AC".to_owned(),
                                "No battery".to_owned(),
                                false,
                            )
                        }
                    }
                };

            paint_icon(
                &cp,
                Rect::from_min_size(bi.min, Vec2::splat(11.0 * s)),
                icon,
                if highlight { accent } else { muted },
            );
            cp.text(
                Pos2::new(bi.left() + 15.0 * s, bi.top() + 5.5 * s),
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(9.8 * s),
                muted,
            );
            cp.text(
                Pos2::new(bi.left(), bi.center().y + 1.0 * s),
                Align2::LEFT_CENTER,
                &value,
                FontId::monospace(14.0 * s),
                text_col,
            );
            cp.text(
                Pos2::new(bi.left(), bi.bottom() - 1.0 * s),
                Align2::LEFT_BOTTOM,
                truncate_with_ellipsis(&detail, |t| t.chars().count() <= 14),
                FontId::proportional(8.8 * s),
                muted,
            );

            if resp.clicked() {
                switch_target = Some(target);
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
        let ring_pts: Vec<Pos2> = (0..56)
            .map(|i| {
                let a = (i as f32 / 56.0) * std::f32::consts::TAU;
                center + Vec2::new(a.cos(), a.sin()) * radius
            })
            .collect();
        painter.add(Shape::closed_line(ring_pts, Stroke::new(thickness, track)));
        let frac = frac.clamp(0.0, 1.0);
        if frac > 0.002 {
            let steps = (56.0 * frac).ceil().max(4.0) as usize;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let angle = -TAU / 4.0 + TAU * frac * (i as f32 / steps as f32);
                    center + Vec2::new(angle.cos(), angle.sin()) * radius
                })
                .collect();
            if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
                painter.add(Shape::line(pts, Stroke::new(thickness, fill)));
                let cap_r = thickness * 0.5;
                painter.circle_filled(first, cap_r, fill);
                painter.circle_filled(last, cap_r, fill);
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
                let w = s * 0.62;
                let h = s * 0.44;
                painter.rect_filled(
                    Rect::from_center_size(c, Vec2::new(w, h)),
                    CornerRadius::same(1),
                    color,
                );
            }
            SliderShape::Google => {
                let colors = [
                    Color32::from_rgb(66, 133, 244),
                    Color32::from_rgb(234, 67, 53),
                    Color32::from_rgb(251, 188, 5),
                    Color32::from_rgb(52, 168, 83),
                ];
                let use_brand = color.a() >= 180;
                for (i, dx) in [-0.30, -0.10, 0.10, 0.30].into_iter().enumerate() {
                    let dot_c = if use_brand { colors[i] } else { color };
                    painter.circle_filled(c + Vec2::new(dx * rect.width(), 0.0), r * 0.62, dot_c);
                }
            }
            SliderShape::Heart => {
                let lobe_r = r * 0.78;
                let lobe_y = c.y - r * 0.46;
                painter.circle_filled(Pos2::new(c.x - lobe_r * 0.74, lobe_y), lobe_r, color);
                painter.circle_filled(Pos2::new(c.x + lobe_r * 0.74, lobe_y), lobe_r, color);
                fan(
                    painter,
                    Pos2::new(c.x, c.y + r * 0.15),
                    &[
                        Pos2::new(c.x - lobe_r * 1.46, lobe_y + lobe_r * 0.25),
                        Pos2::new(c.x + lobe_r * 1.46, lobe_y + lobe_r * 0.25),
                        Pos2::new(c.x, c.y + r * 1.48),
                    ],
                    color,
                );
            }
            SliderShape::Comet => {
                painter.circle_filled(c + Vec2::new(r * 1.25, 0.0), r * 0.96, color);
                for (i, (dx, sc, af)) in [
                    (-0.22_f32, 0.72_f32, 0.78_f32),
                    (-0.52, 0.50, 0.50),
                    (-0.78, 0.34, 0.30),
                ]
                .into_iter()
                .enumerate()
                {
                    let _ = i;
                    painter.circle_filled(
                        c + Vec2::new(dx * s, 0.0),
                        r * sc,
                        scale_color_alpha(color, af),
                    );
                }
            }
            SliderShape::Hearts => {
                for dx in [-0.26, 0.26] {
                    let h = c + Vec2::new(dx * s, 0.0);
                    let lr = r * 0.44;
                    painter.circle_filled(h + Vec2::new(-lr * 0.72, -lr * 0.55), lr, color);
                    painter.circle_filled(h + Vec2::new(lr * 0.72, -lr * 0.55), lr, color);
                    fan(
                        painter,
                        h,
                        &[
                            h + Vec2::new(-lr * 1.42, -lr * 0.3),
                            h + Vec2::new(lr * 1.42, -lr * 0.3),
                            h + Vec2::new(0.0, lr * 1.65),
                        ],
                        color,
                    );
                }
            }
            SliderShape::Wave => {
                let stroke = Stroke::new((s * 0.13).max(1.2), color);
                let w_span = rect.width().max(s) * 0.78;
                let pts: Vec<Pos2> = (0..=10)
                    .map(|i| {
                        let t = i as f32 / 10.0;
                        let x = c.x - w_span * 0.5 + t * w_span;
                        let y = c.y - (t * std::f32::consts::TAU * 1.5).sin() * (s * 0.16);
                        Pos2::new(x, y)
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, stroke));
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
            SliderShape::Bolt => {
                painter.add(Shape::convex_polygon(
                    vec![
                        c + Vec2::new(s * 0.12, -s * 0.44),
                        c + Vec2::new(-s * 0.28, s * 0.04),
                        c + Vec2::new(s * 0.06, s * 0.04),
                    ],
                    color,
                    Stroke::NONE,
                ));
                painter.add(Shape::convex_polygon(
                    vec![
                        c + Vec2::new(-s * 0.06, -s * 0.04),
                        c + Vec2::new(s * 0.28, -s * 0.04),
                        c + Vec2::new(-s * 0.12, s * 0.44),
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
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

    fn open_controls_modal(
        &mut self,
        modal: ControlsModal,
        now: Instant,
        tx: &mpsc::Sender<ControlsCommand>,
    ) {
        self.controls_modal_closing = None;
        self.controls_modal = Some(modal);
        self.controls_modal_at = Some(now);
        self.controls_wifi_pw_target = None;
        self.controls_wifi_pw_input.clear();
        let cmd = match modal {
            ControlsModal::Wifi => ControlsCommand::RefreshWifi,
            ControlsModal::Bluetooth => ControlsCommand::RefreshBluetooth,
            ControlsModal::Output => ControlsCommand::RefreshAudioOutputs,
        };
        let _ = tx.send(cmd);
    }

    fn close_controls_modal(&mut self, now: Instant) {
        if let Some(m) = self.controls_modal.take() {
            self.controls_modal_at = None;
            self.controls_modal_closing = Some((m, now));
        }
        self.controls_wifi_pw_target = None;
        self.controls_wifi_pw_input.clear();
    }

    #[allow(clippy::too_many_arguments)]
    fn connectivity_split_pill(
        ui: &mut egui::Ui,
        rect: Rect,
        id: &str,
        icon: IconKind,
        title: &str,
        sub: &str,
        active: bool,
        available: bool,
        modal_open: bool,
        accent: Color32,
        text_col: Color32,
        muted: Color32,
        is_light: bool,
        s: f32,
    ) -> (bool, bool) {
        let sense = if modal_open {
            Sense::hover()
        } else {
            Sense::click()
        };
        let toggle_w = (32.0 * s).min(rect.width() * 0.28);
        let main_rect =
            Rect::from_min_max(rect.min, Pos2::new(rect.right() - toggle_w, rect.bottom()));
        let toggle_rect =
            Rect::from_min_max(Pos2::new(rect.right() - toggle_w, rect.top()), rect.max);

        let main_resp = ui
            .interact(main_rect, ui.scope_id().with((id, "main")), sense)
            .on_hover_cursor(if modal_open {
                CursorIcon::Default
            } else {
                CursorIcon::PointingHand
            });
        let tog_resp = ui
            .interact(toggle_rect, ui.scope_id().with((id, "toggle")), sense)
            .on_hover_cursor(if modal_open {
                CursorIcon::Default
            } else {
                CursorIcon::PointingHand
            })
            .on_hover_text(if active { "Turn off" } else { "Turn on" });

        let bg = if active {
            scale_color_alpha(accent, if main_resp.hovered() { 0.22 } else { 0.14 })
        } else if main_resp.hovered() {
            surface_tint(is_light, 22)
        } else {
            surface_tint(is_light, 12)
        };
        let rad = CornerRadius::same((11.0 * s).round() as u8);
        ui.painter().rect_filled(rect, rad, bg);

        let badge_c = Pos2::new(rect.left() + 19.0 * s, rect.center().y);
        ui.painter().circle_filled(
            badge_c,
            11.0 * s,
            if active {
                accent
            } else {
                surface_tint(is_light, 22)
            },
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(badge_c, Vec2::splat(12.5 * s)),
            icon,
            if active {
                contrast_fg(accent)
            } else {
                text_col
            },
        );

        let text_left = rect.left() + 36.0 * s;
        let text_max_w = (main_rect.right() - text_left - 4.0 * s).max(24.0);
        let title_font = ui_bold_font(10.5 * s);
        let sub_font = FontId::proportional(9.0 * s);
        let sub_label = if !available {
            "Unavailable".to_owned()
        } else {
            truncate_with_ellipsis(sub, |t| {
                ui.painter()
                    .layout_no_wrap(t.to_owned(), sub_font.clone(), muted)
                    .size()
                    .x
                    <= text_max_w
            })
        };
        ui.painter().text(
            Pos2::new(text_left, rect.center().y - 6.5 * s),
            Align2::LEFT_CENTER,
            title,
            title_font,
            text_col,
        );
        ui.painter().text(
            Pos2::new(text_left, rect.center().y + 6.5 * s),
            Align2::LEFT_CENTER,
            sub_label,
            sub_font,
            if active { text_col } else { muted },
        );

        let sw_rect = Rect::from_center_size(toggle_rect.center(), Vec2::new(22.0 * s, 13.0 * s));
        let sw_bg = if active {
            accent
        } else if tog_resp.hovered() {
            surface_tint(is_light, 34)
        } else {
            surface_tint(is_light, 24)
        };
        ui.painter()
            .rect_filled(sw_rect, CornerRadius::same(7), sw_bg);
        let knob_x = if active {
            sw_rect.right() - 6.5 * s
        } else {
            sw_rect.left() + 6.5 * s
        };
        ui.painter().circle_filled(
            Pos2::new(knob_x, sw_rect.center().y),
            4.5 * s,
            if active {
                contrast_fg(accent)
            } else {
                Color32::from_white_alpha(220)
            },
        );

        (
            !modal_open && main_resp.clicked(),
            !modal_open && tog_resp.clicked(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn action_capsule_tile(
        ui: &mut egui::Ui,
        rect: Rect,
        idx: usize,
        icon: IconKind,
        title: &str,
        sub: &str,
        active: bool,
        badge_col: Color32,
        modal_open: bool,
        text_col: Color32,
        muted: Color32,
        is_light: bool,
        s: f32,
    ) -> bool {
        let resp = ui
            .interact(
                rect,
                ui.scope_id().with(("ctrl_cap", idx)),
                if modal_open {
                    Sense::hover()
                } else {
                    Sense::click()
                },
            )
            .on_hover_cursor(if modal_open {
                CursorIcon::Default
            } else {
                CursorIcon::PointingHand
            });
        let bg = if active {
            scale_color_alpha(badge_col, if resp.hovered() { 0.24 } else { 0.16 })
        } else if resp.hovered() && !modal_open {
            surface_tint(is_light, 22)
        } else {
            surface_tint(is_light, 12)
        };
        let rad = CornerRadius::same((11.0 * s).round() as u8);
        ui.painter().rect_filled(rect, rad, bg);
        let badge_c = Pos2::new(rect.left() + 17.0 * s, rect.center().y);
        ui.painter().circle_filled(
            badge_c,
            10.0 * s,
            if active {
                badge_col
            } else {
                surface_tint(is_light, 22)
            },
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(badge_c, Vec2::splat(11.5 * s)),
            icon,
            if active {
                contrast_fg(badge_col)
            } else {
                text_col
            },
        );
        let tx = rect.left() + 33.0 * s;
        let max_w = (rect.right() - tx - 6.0 * s).max(20.0);
        let sub_font = FontId::proportional(8.8 * s);
        let shown_sub = truncate_with_ellipsis(sub, |t| {
            ui.painter()
                .layout_no_wrap(t.to_owned(), sub_font.clone(), muted)
                .size()
                .x
                <= max_w
        });
        ui.painter().text(
            Pos2::new(tx, rect.center().y - 6.0 * s),
            Align2::LEFT_CENTER,
            title,
            ui_bold_font(10.0 * s),
            text_col,
        );
        ui.painter().text(
            Pos2::new(tx, rect.center().y + 6.0 * s),
            Align2::LEFT_CENTER,
            shown_sub,
            sub_font,
            if active { text_col } else { muted },
        );
        !modal_open && resp.clicked()
    }

    fn paint_wifi_signal_bars(
        painter: &egui::Painter,
        rect: Rect,
        signal_pct: u8,
        active_col: Color32,
        dim_col: Color32,
    ) {
        let levels = if signal_pct >= 75 {
            4
        } else if signal_pct >= 50 {
            3
        } else if signal_pct >= 25 {
            2
        } else {
            1
        };
        let bar_w = (rect.width() / 6.0).max(2.0);
        let gap = (rect.width() - bar_w * 4.0) / 3.0;
        for i in 0..4 {
            let h = rect.height() * (0.32 + 0.22 * i as f32);
            let x = rect.left() + i as f32 * (bar_w + gap);
            let r = Rect::from_min_max(
                Pos2::new(x, rect.bottom() - h),
                Pos2::new(x + bar_w, rect.bottom()),
            );
            painter.rect_filled(
                r,
                CornerRadius::same(1),
                if i < levels { active_col } else { dim_col },
            );
        }
    }

    fn render_controls_tab(&mut self, ui: &mut egui::Ui) {
        let s = self.config.scale;
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let snap = self.controls.clone();
        let tx = self.channels.controls_cmd_tx.clone().unwrap_or_else(|| {
            let (tx, _rx) = mpsc::channel();
            tx
        });
        let modal_open = self.controls_modal.is_some();

        let avail = ui.available_size();
        let gap = 10.0 * s;
        let sliders_w = (avail.x * 0.29).clamp(102.0 * s, 128.0 * s);
        let right_w = (avail.x - sliders_w - gap).max(180.0 * s);
        let status_h = if !modal_open && snap.status_message.is_some() {
            18.0 * s
        } else {
            4.0 * s
        };
        let panel_h = (avail.y - status_h).max(122.0 * s);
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
            snap.brightness_available && !modal_open,
            snap.brightness_available,
            accent,
            muted,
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
            !modal_open,
            !snap.muted,
            accent,
            muted,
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
        let row_gap = 6.5 * s;
        let strip_h = (panel_h * 0.36).clamp(43.0 * s, 50.0 * s);
        let out_h = 33.0 * s;
        let cap_h = (panel_h - strip_h - out_h - row_gap * 2.0).max(36.0 * s);
        let strip_w = ((right_rect.width() - row_gap) * 0.5).max(90.0 * s);

        let wifi_sub = if snap.wifi_enabled {
            snap.wifi_active_ssid.as_deref().unwrap_or("On · Select")
        } else {
            "Off"
        };
        let bt_sub = if snap.bt_enabled {
            snap.bt_active_device.as_deref().unwrap_or("On · Devices")
        } else {
            "Off"
        };

        let wifi_rect = Rect::from_min_size(right_rect.min, Vec2::new(strip_w, strip_h));
        let bt_rect = Rect::from_min_size(
            Pos2::new(right_rect.min.x + strip_w + row_gap, right_rect.min.y),
            Vec2::new(strip_w, strip_h),
        );

        let (wifi_open, wifi_tog) = Self::connectivity_split_pill(
            ui,
            wifi_rect,
            "ctrl_wifi",
            IconKind::Wifi,
            "Wi-Fi",
            wifi_sub,
            snap.wifi_enabled,
            snap.wifi_available || cfg!(windows),
            modal_open,
            accent,
            text_col,
            muted,
            is_light,
            s,
        );
        if wifi_open {
            self.open_controls_modal(ControlsModal::Wifi, now, &tx);
        } else if wifi_tog {
            self.controls.wifi_enabled = !self.controls.wifi_enabled;
            let _ = tx.send(ControlsCommand::ToggleWifi);
        }

        let (bt_open, bt_tog) = Self::connectivity_split_pill(
            ui,
            bt_rect,
            "ctrl_bt",
            IconKind::Bluetooth,
            "Bluetooth",
            bt_sub,
            snap.bt_enabled,
            snap.bt_available || cfg!(windows),
            modal_open,
            accent,
            text_col,
            muted,
            is_light,
            s,
        );
        if bt_open {
            self.open_controls_modal(ControlsModal::Bluetooth, now, &tx);
        } else if bt_tog {
            self.controls.bt_enabled = !self.controls.bt_enabled;
            let _ = tx.send(ControlsCommand::ToggleBluetooth);
        }

        // Row 2: dedicated full-width Audio Output switcher strip.
        let out_top = right_rect.top() + strip_h + row_gap;
        let out_rect = Rect::from_min_size(
            Pos2::new(right_rect.left(), out_top),
            Vec2::new(right_rect.width(), out_h),
        );
        let out_resp = ui
            .interact(
                out_rect,
                ui.scope_id().with("ctrl_output_bar"),
                if modal_open {
                    Sense::hover()
                } else {
                    Sense::click()
                },
            )
            .on_hover_cursor(if modal_open {
                CursorIcon::Default
            } else {
                CursorIcon::PointingHand
            });
        let out_bg = if out_resp.hovered() && !modal_open {
            surface_tint(is_light, 22)
        } else {
            surface_tint(is_light, 12)
        };
        ui.painter().rect_filled(
            out_rect,
            CornerRadius::same((10.0 * s).round() as u8),
            out_bg,
        );
        let out_badge_c = Pos2::new(out_rect.left() + 17.0 * s, out_rect.center().y);
        ui.painter().circle_filled(
            out_badge_c,
            10.0 * s,
            scale_color_alpha(accent, if is_light { 0.16 } else { 0.22 }),
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(out_badge_c, Vec2::splat(11.0 * s)),
            IconKind::MusicNote,
            readable_brand_color_for_bg(accent, is_light),
        );
        let out_dev = snap
            .audio_outputs
            .iter()
            .find(|d| d.is_default)
            .map(|d| d.name.as_str())
            .unwrap_or("Default Output");
        ui.painter().text(
            Pos2::new(out_rect.left() + 33.0 * s, out_rect.center().y),
            Align2::LEFT_CENTER,
            "Audio Output",
            ui_bold_font(10.0 * s),
            text_col,
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(out_rect.right() - 12.0 * s, out_rect.center().y),
                Vec2::splat(10.0 * s),
            ),
            IconKind::ChevronRight,
            muted,
        );
        let out_max_w = (out_rect.width() - 134.0 * s).max(40.0);
        let out_font = FontId::proportional(9.4 * s);
        let clipped_out = truncate_with_ellipsis(out_dev, |t| {
            ui.painter()
                .layout_no_wrap(t.to_owned(), out_font.clone(), muted)
                .size()
                .x
                <= out_max_w
        });
        ui.painter().text(
            Pos2::new(out_rect.right() - 22.0 * s, out_rect.center().y),
            Align2::RIGHT_CENTER,
            clipped_out,
            out_font,
            muted,
        );
        if !modal_open && out_resp.clicked() {
            self.open_controls_modal(ControlsModal::Output, now, &tx);
        }

        // Row 3: 3-column utility pills (Night Light, Sound Mute, Battery or Focus).
        let cap_top = out_top + out_h + row_gap;
        let night_col = Color32::from_rgb(240, 168, 72);
        let mute_col = Color32::from_rgb(225, 86, 94);
        let green_col = Color32::from_rgb(76, 196, 118);

        let (has_bat, third_icon, third_title, third_sub, third_active, third_col) =
            if let Some(bat) = self.system_metrics.battery {
                let plugged = matches!(
                    bat.status,
                    crate::battery::BatteryStatus::Charging | crate::battery::BatteryStatus::Full
                );
                (
                    true,
                    IconKind::Battery,
                    format!("{}%", bat.percent),
                    if plugged { "Charging" } else { "Battery" }.to_owned(),
                    plugged,
                    if plugged { green_col } else { accent },
                )
            } else {
                (
                    false,
                    IconKind::Timer,
                    "Focus".to_owned(),
                    if self.pomodoro.running {
                        self.pomodoro.format_mm_ss()
                    } else {
                        self.pomodoro.phase.short_label().to_owned()
                    },
                    self.pomodoro.running,
                    accent,
                )
            };

        let capsules = [
            (
                IconKind::Moon,
                "Night",
                if snap.night_light_enabled {
                    "Warm"
                } else {
                    "Off"
                },
                snap.night_light_enabled,
                night_col,
            ),
            (
                if snap.muted {
                    IconKind::Muted
                } else {
                    IconKind::Volume
                },
                "Sound",
                if snap.muted { "Muted" } else { "Active" },
                snap.muted,
                mute_col,
            ),
            (
                third_icon,
                third_title.as_str(),
                third_sub.as_str(),
                third_active,
                third_col,
            ),
        ];

        let tile3_w = ((right_rect.width() - row_gap * 2.0) / 3.0).max(58.0 * s);
        for (idx, (icon, title, sub, active, badge_col)) in capsules.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(
                    right_rect.left() + (idx as f32) * (tile3_w + row_gap),
                    cap_top,
                ),
                Vec2::new(tile3_w, cap_h),
            );
            if Self::action_capsule_tile(
                ui, r, idx, *icon, title, sub, *active, *badge_col, modal_open, text_col, muted,
                is_light, s,
            ) {
                match idx {
                    0 => {
                        self.controls.night_light_enabled = !self.controls.night_light_enabled;
                        let _ = tx.send(ControlsCommand::ToggleNightLight);
                    }
                    1 => {
                        self.controls.muted = !self.controls.muted;
                        let _ = tx.send(ControlsCommand::ToggleMute);
                    }
                    _ => {
                        if has_bat && self.config.show_battery {
                            self.switch_tab(IslandTab::Battery, 1.0, &ctx);
                        } else if !has_bat && self.config.show_pomodoro {
                            self.switch_tab(IslandTab::Pomodoro, 1.0, &ctx);
                        } else {
                            self.switch_tab(IslandTab::System, 1.0, &ctx);
                        }
                    }
                }
            }
        }

        if !modal_open && let Some(msg) = snap.status_message.as_deref() {
            ui.add_space(3.0 * s);
            ui.add(egui::Label::new(RichText::new(msg).color(muted).size(9.2 * s)).truncate());
        }
    }

    fn render_controls_modal(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        nav_card: Rect,
        now: Instant,
    ) {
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

        // Animated sheet modal (open cubic ease-out 180ms + close ease-in 130ms).
        if self.controls_modal.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close_controls_modal(now);
        }
        let modal_render = if let Some(modal) = self.controls_modal {
            let started = *self.controls_modal_at.get_or_insert(now);
            let raw = (now.saturating_duration_since(started).as_secs_f32() / 0.18).clamp(0.0, 1.0);
            if raw < 1.0 {
                ctx.request_repaint();
            }
            let ease = 1.0 - (1.0 - raw).powi(3);
            Some((modal, ease, false))
        } else if let Some((modal, closed_at)) = self.controls_modal_closing {
            let raw =
                (now.saturating_duration_since(closed_at).as_secs_f32() / 0.13).clamp(0.0, 1.0);
            if raw >= 1.0 {
                self.controls_modal_closing = None;
                None
            } else {
                ctx.request_repaint();
                Some((modal, (1.0 - smoothstep01(raw)).clamp(0.0, 1.0), true))
            }
        } else {
            None
        };

        if let Some((modal, ease, is_closing)) = modal_render {
            let ear_w = self.notch_ear_width();
            let body_w = (nav_card.width() - ear_w * 2.0).max(1.0);
            let max_r = ((nav_card.height() * 0.5)
                .floor()
                .min((body_w * 0.5).floor()))
            .clamp(0.0, 28.0) as u8;
            let bot_r = self.config.corner_radius.min(26).min(max_r);
            let top_factor = (1.0 - self.notch_morph * 2.0).clamp(0.0, 1.0);
            let top_r = ((bot_r as f32) * top_factor).round() as u8;

            let scrim_alpha = if is_light {
                (118.0 * ease).round() as u8
            } else {
                (166.0 * ease).round() as u8
            };
            let scrim_col = if is_light {
                Color32::from_rgba_unmultiplied(18, 24, 36, scrim_alpha)
            } else {
                Color32::from_black_alpha(scrim_alpha)
            };
            if ear_w > 0.5 {
                ui.painter().add(Shape::mesh(build_notch_surface_mesh(
                    nav_card, ear_w, bot_r, scrim_col, None,
                )));
            } else {
                ui.painter().rect_filled(
                    nav_card,
                    CornerRadius {
                        nw: top_r,
                        ne: top_r,
                        sw: bot_r,
                        se: bot_r,
                    },
                    scrim_col,
                );
            }

            let modal_rect = Rect::from_min_max(
                Pos2::new(
                    nav_card.left() + ear_w + 18.0 * s,
                    nav_card.top() + 26.0 * s,
                ),
                Pos2::new(
                    nav_card.right() - ear_w - 18.0 * s,
                    nav_card.bottom() - 22.0 * s,
                ),
            );
            let pop = Rect::from_center_size(
                modal_rect.center(),
                modal_rect.size() * (0.93 + 0.07 * ease),
            )
            .translate(Vec2::new(0.0, (1.0 - ease) * 12.0 * s));
            let rad = CornerRadius::same((14.0 * s).round() as u8);

            if !is_closing {
                let bg_resp = ui.interact(
                    nav_card,
                    ui.scope_id().with("controls_modal_backdrop"),
                    Sense::click(),
                );
                if bg_resp.clicked()
                    && let Some(pt) = bg_resp.interact_pointer_pos()
                    && !pop.contains(pt)
                {
                    self.close_controls_modal(now);
                }
            }

            ui.painter().rect_filled(
                pop.translate(Vec2::new(0.0, 4.0 * s)).expand(3.5 * s),
                CornerRadius::same((16.0 * s).round() as u8),
                Color32::from_black_alpha((84.0 * ease) as u8),
            );
            let [br, bg, bb, _] = self.config.bg_color;
            let modal_bg = if is_light {
                Color32::from_rgba_unmultiplied(
                    lerp_u8(br, 255, 0.72),
                    lerp_u8(bg, 255, 0.72),
                    lerp_u8(bb, 255, 0.72),
                    255,
                )
            } else {
                Color32::from_rgba_unmultiplied(
                    lerp_u8(br, 24, 0.35),
                    lerp_u8(bg, 27, 0.35),
                    lerp_u8(bb, 36, 0.35),
                    255,
                )
            };
            ui.painter().rect_filled(pop, rad, modal_bg);

            let inner = pop.shrink(10.0 * s);
            let mut m_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("controls_device_modal", modal as u8))
                    .max_rect(inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            m_ui.set_clip_rect(pop);
            m_ui.set_opacity(ease);
            m_ui.set_max_width(inner.width());
            m_ui.add_enabled_ui(!is_closing, |ui| {
                let (m_icon, heading) = match modal {
                    ControlsModal::Wifi => (IconKind::Wifi, "Wi-Fi Networks"),
                    ControlsModal::Bluetooth => (IconKind::Bluetooth, "Bluetooth Devices"),
                    ControlsModal::Output => (IconKind::MusicNote, "Audio Outputs"),
                };
                let mut close_req = false;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(22.0 * s), Sense::hover());
                    ui.painter().circle_filled(
                        ic_r.center(),
                        10.5 * s,
                        scale_color_alpha(accent, 0.20),
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(ic_r.center(), Vec2::splat(11.5 * s)),
                        m_icon,
                        accent,
                    );
                    ui.label(
                        RichText::new(heading)
                            .font(ui_bold_font(11.5 * s))
                            .color(text_col),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0 * s;
                        if icon_button(
                            ui,
                            IconKind::Close,
                            Vec2::splat(22.0 * s),
                            11.5 * s,
                            text_col,
                            surface_tint(is_light, 18),
                            CornerRadius::same(11),
                        )
                        .on_hover_text("Close (Esc)")
                        .clicked()
                        {
                            close_req = true;
                        }
                        let refresh_cmd = match modal {
                            ControlsModal::Wifi => ControlsCommand::RefreshWifi,
                            ControlsModal::Bluetooth => ControlsCommand::RefreshBluetooth,
                            ControlsModal::Output => ControlsCommand::RefreshAudioOutputs,
                        };
                        if icon_button(
                            ui,
                            IconKind::Refresh,
                            Vec2::splat(22.0 * s),
                            11.5 * s,
                            muted,
                            surface_tint(is_light, 14),
                            CornerRadius::same(11),
                        )
                        .on_hover_text("Scan / Refresh")
                        .clicked()
                        {
                            let _ = tx.send(refresh_cmd);
                        }
                        if matches!(modal, ControlsModal::Wifi | ControlsModal::Bluetooth) {
                            let is_on = if modal == ControlsModal::Wifi {
                                snap.wifi_enabled
                            } else {
                                snap.bt_enabled
                            };
                            let tog_lbl = if is_on { "On" } else { "Off" };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tog_lbl)
                                            .font(ui_bold_font(9.8 * s))
                                            .color(if is_on { contrast_fg(accent) } else { muted }),
                                    )
                                    .min_size(Vec2::new(38.0 * s, 22.0 * s))
                                    .fill(if is_on {
                                        accent
                                    } else {
                                        surface_tint(is_light, 16)
                                    })
                                    .corner_radius(CornerRadius::same(11)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                let cmd = if modal == ControlsModal::Wifi {
                                    self.controls.wifi_enabled = !is_on;
                                    ControlsCommand::ToggleWifi
                                } else {
                                    self.controls.bt_enabled = !is_on;
                                    ControlsCommand::ToggleBluetooth
                                };
                                let _ = tx.send(cmd);
                            }
                        }
                    });
                });

                if let Some(msg) = snap.status_message.as_deref() {
                    ui.add_space(4.0 * s);
                    let (banner_r, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 20.0 * s),
                        Sense::hover(),
                    );
                    ui.painter().rect_filled(
                        banner_r,
                        CornerRadius::same(7),
                        scale_color_alpha(accent, 0.14),
                    );
                    let msg_font = FontId::proportional(9.5 * s);
                    let clipped = truncate_with_ellipsis(msg, |t| {
                        ui.painter()
                            .layout_no_wrap(t.to_owned(), msg_font.clone(), text_col)
                            .size()
                            .x
                            <= (banner_r.width() - 14.0 * s).max(20.0)
                    });
                    ui.painter().text(
                        Pos2::new(banner_r.left() + 8.0 * s, banner_r.center().y),
                        Align2::LEFT_CENTER,
                        clipped,
                        msg_font,
                        text_col,
                    );
                }

                if modal == ControlsModal::Wifi
                    && let Some(target_ssid) = self.controls_wifi_pw_target.clone()
                {
                    ui.add_space(4.0 * s);
                    let mut submit_pw = false;
                    let mut cancel_pw = false;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0 * s;
                        let btn_group_w = 92.0 * s;
                        let field_w = (ui.available_width() - btn_group_w - 6.0 * s).max(80.0);
                        let input_bg = surface_tint(is_light, 16);
                        let hint_col = if is_light {
                            Color32::from_rgb(92, 98, 112)
                        } else {
                            Color32::from_rgb(168, 174, 188)
                        };
                        let resp = ui
                            .scope(|ui| {
                                ui.visuals_mut().widgets.inactive.weak_bg_fill = input_bg;
                                ui.visuals_mut().widgets.hovered.weak_bg_fill =
                                    surface_tint(is_light, 22);
                                ui.visuals_mut().widgets.active.weak_bg_fill =
                                    surface_tint(is_light, 22);
                                ui.visuals_mut().weak_text_color = Some(hint_col);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.controls_wifi_pw_input)
                                        .password(true)
                                        .background_color(input_bg)
                                        .text_color(text_col)
                                        .margin(egui::Margin::symmetric(8, 5))
                                        .desired_width(field_w)
                                        .hint_text(
                                            RichText::new(format!("Password for {target_ssid}"))
                                                .color(hint_col)
                                                .size(10.0 * s),
                                        ),
                                )
                            })
                            .inner;
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            submit_pw = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Join")
                                        .size(9.8 * s)
                                        .strong()
                                        .color(contrast_fg(accent)),
                                )
                                .min_size(Vec2::new(40.0 * s, 21.0 * s))
                                .fill(accent)
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .clicked()
                        {
                            submit_pw = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Cancel").size(9.5 * s).color(text_col),
                                )
                                .min_size(Vec2::new(44.0 * s, 21.0 * s))
                                .fill(surface_tint(is_light, 20))
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .clicked()
                        {
                            cancel_pw = true;
                        }
                    });
                    if submit_pw {
                        if let Some(net) = snap
                            .wifi_networks
                            .iter()
                            .find(|n| n.ssid == target_ssid)
                            .cloned()
                        {
                            let pw = std::mem::take(&mut self.controls_wifi_pw_input);
                            let _ = tx.send(ControlsCommand::ConnectWifiSecured {
                                network: net,
                                password: pw,
                            });
                        }
                        self.controls_wifi_pw_target = None;
                    } else if cancel_pw {
                        self.controls_wifi_pw_target = None;
                        self.controls_wifi_pw_input.clear();
                    }
                }

                ui.add_space(5.0 * s);
                egui::ScrollArea::vertical()
                    .id_salt("controls_modal_list")
                    .max_height((pop.bottom() - ui.cursor().top() - 6.0 * s).max(32.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0 * s;
                        let list_w = ui.available_width();
                        match modal {
                            ControlsModal::Wifi => {
                                if snap.wifi_networks.is_empty() {
                                    ui.add_space(8.0 * s);
                                    ui.label(
                                        RichText::new(if snap.wifi_enabled {
                                            "Scanning for Wi-Fi networks..."
                                        } else {
                                            "Wi-Fi is turned off"
                                        })
                                        .color(muted)
                                        .size(10.2 * s),
                                    );
                                }
                                for net in &snap.wifi_networks {
                                    let row_h = 26.0 * s;
                                    let (rr, _) = ui.allocate_exact_size(
                                        Vec2::new(list_w, row_h),
                                        Sense::hover(),
                                    );
                                    let row_fill = if net.connected {
                                        scale_color_alpha(accent, 0.14)
                                    } else {
                                        surface_tint(is_light, 10)
                                    };
                                    ui.painter()
                                        .rect_filled(rr, CornerRadius::same(8), row_fill);
                                    let sig_r = Rect::from_center_size(
                                        Pos2::new(rr.left() + 14.0 * s, rr.center().y),
                                        Vec2::new(12.0 * s, 10.0 * s),
                                    );
                                    Self::paint_wifi_signal_bars(
                                        ui.painter(),
                                        sig_r,
                                        net.signal,
                                        if net.connected { accent } else { text_col },
                                        surface_tint(is_light, 28),
                                    );
                                    let action_reserve = if !net.connected && net.secured {
                                        110.0 * s
                                    } else {
                                        80.0 * s
                                    };
                                    let sig_txt = if net.connected {
                                        "Active".to_owned()
                                    } else {
                                        format!("{}%", net.signal)
                                    };
                                    let sig_font = FontId::monospace(8.5 * s);
                                    let sig_w = ui
                                        .painter()
                                        .layout_no_wrap(sig_txt.clone(), sig_font.clone(), muted)
                                        .size()
                                        .x
                                        + 10.0 * s;
                                    let ssid_left = rr.left() + 26.0 * s;
                                    let ssid_budget =
                                        (rr.right() - action_reserve - sig_w - ssid_left - 8.0 * s)
                                            .max(40.0);
                                    let ssid_font = if net.connected {
                                        ui_bold_font(10.2 * s)
                                    } else {
                                        FontId::proportional(10.2 * s)
                                    };
                                    let shown_ssid = truncate_with_ellipsis(&net.ssid, |t| {
                                        ui.painter()
                                            .layout_no_wrap(
                                                t.to_owned(),
                                                ssid_font.clone(),
                                                text_col,
                                            )
                                            .size()
                                            .x
                                            <= ssid_budget
                                    });
                                    ui.painter().text(
                                        Pos2::new(ssid_left, rr.center().y),
                                        Align2::LEFT_CENTER,
                                        shown_ssid,
                                        ssid_font,
                                        if net.connected { text_col } else { muted },
                                    );
                                    ui.painter().text(
                                        Pos2::new(
                                            rr.right() - action_reserve - 6.0 * s,
                                            rr.center().y,
                                        ),
                                        Align2::RIGHT_CENTER,
                                        sig_txt,
                                        sig_font,
                                        if net.connected { accent } else { muted },
                                    );

                                    let mut row_ui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .id_salt(("wifi_row_act", &net.ssid))
                                            .max_rect(Rect::from_min_max(
                                                Pos2::new(rr.right() - action_reserve, rr.top()),
                                                rr.max,
                                            ))
                                            .layout(egui::Layout::right_to_left(
                                                egui::Align::Center,
                                            )),
                                    );
                                    row_ui.add_space(6.0 * s);
                                    row_ui.spacing_mut().item_spacing.x = 4.0 * s;
                                    let lbl = if net.connected {
                                        "Disconnect"
                                    } else {
                                        "Connect"
                                    };
                                    if row_ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(lbl).size(9.5 * s).color(
                                                    if net.connected {
                                                        text_col
                                                    } else {
                                                        contrast_fg(accent)
                                                    },
                                                ),
                                            )
                                            .min_size(Vec2::new(62.0 * s, 20.0 * s))
                                            .fill(if net.connected {
                                                surface_tint(is_light, 22)
                                            } else {
                                                accent
                                            })
                                            .corner_radius(CornerRadius::same(7)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        if net.connected {
                                            let _ = tx.send(ControlsCommand::DisconnectWifi(
                                                net.ssid.clone(),
                                            ));
                                        } else if net.secured && net.profile_name.is_empty() {
                                            self.controls_wifi_pw_target = Some(net.ssid.clone());
                                            self.controls_wifi_pw_input.clear();
                                        } else {
                                            let _ =
                                                tx.send(ControlsCommand::ConnectWifi(net.clone()));
                                        }
                                    }
                                    if !net.connected
                                        && net.secured
                                        && row_ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Key").size(8.8 * s).color(muted),
                                                )
                                                .min_size(Vec2::new(28.0 * s, 20.0 * s))
                                                .fill(surface_tint(is_light, 16))
                                                .corner_radius(CornerRadius::same(7)),
                                            )
                                            .on_hover_text("Enter Wi-Fi passphrase")
                                            .clicked()
                                    {
                                        self.controls_wifi_pw_target = Some(net.ssid.clone());
                                        self.controls_wifi_pw_input.clear();
                                    }
                                }
                            }
                            ControlsModal::Bluetooth => {
                                if snap.bt_devices.is_empty() {
                                    ui.add_space(8.0 * s);
                                    ui.label(
                                        RichText::new(if snap.bt_enabled {
                                            "No paired Bluetooth devices found"
                                        } else {
                                            "Bluetooth is turned off"
                                        })
                                        .color(muted)
                                        .size(10.2 * s),
                                    );
                                }
                                for dev in &snap.bt_devices {
                                    let row_h = 28.0 * s;
                                    let (rr, _) = ui.allocate_exact_size(
                                        Vec2::new(list_w, row_h),
                                        Sense::hover(),
                                    );
                                    let row_fill = if dev.connected {
                                        scale_color_alpha(accent, 0.14)
                                    } else {
                                        surface_tint(is_light, 10)
                                    };
                                    ui.painter()
                                        .rect_filled(rr, CornerRadius::same(8), row_fill);
                                    ui.painter().circle_filled(
                                        Pos2::new(rr.left() + 13.0 * s, rr.center().y),
                                        3.2 * s,
                                        if dev.connected {
                                            accent
                                        } else {
                                            surface_tint(is_light, 32)
                                        },
                                    );
                                    let act_w = 78.0 * s;
                                    let name_font = if dev.connected {
                                        ui_bold_font(10.2 * s)
                                    } else {
                                        FontId::proportional(10.2 * s)
                                    };
                                    let shown_name = truncate_with_ellipsis(&dev.name, |t| {
                                        ui.painter()
                                            .layout_no_wrap(
                                                t.to_owned(),
                                                name_font.clone(),
                                                text_col,
                                            )
                                            .size()
                                            .x
                                            <= (rr.width() - act_w - 30.0 * s).max(40.0)
                                    });
                                    ui.painter().text(
                                        Pos2::new(rr.left() + 24.0 * s, rr.center().y),
                                        Align2::LEFT_CENTER,
                                        shown_name,
                                        name_font,
                                        if dev.connected { text_col } else { muted },
                                    );
                                    let mut row_ui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .id_salt(("bt_row_act", &dev.id))
                                            .max_rect(Rect::from_min_max(
                                                Pos2::new(rr.right() - act_w, rr.top()),
                                                rr.max,
                                            ))
                                            .layout(egui::Layout::right_to_left(
                                                egui::Align::Center,
                                            )),
                                    );
                                    row_ui.add_space(6.0 * s);
                                    let lbl = if dev.connected {
                                        "Disconnect"
                                    } else {
                                        "Connect"
                                    };
                                    if row_ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(lbl).size(9.5 * s).color(
                                                    if dev.connected {
                                                        text_col
                                                    } else {
                                                        contrast_fg(accent)
                                                    },
                                                ),
                                            )
                                            .min_size(Vec2::new(66.0 * s, 20.0 * s))
                                            .fill(if dev.connected {
                                                surface_tint(is_light, 22)
                                            } else {
                                                accent
                                            })
                                            .corner_radius(CornerRadius::same(7)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        let cmd = if dev.connected {
                                            ControlsCommand::DisconnectBluetooth(dev.id.clone())
                                        } else {
                                            ControlsCommand::ConnectBluetooth(dev.id.clone())
                                        };
                                        let _ = tx.send(cmd);
                                    }
                                }
                            }
                            ControlsModal::Output => {
                                if snap.audio_outputs.is_empty() {
                                    ui.add_space(8.0 * s);
                                    ui.label(
                                        RichText::new("No audio output devices found")
                                            .color(muted)
                                            .size(10.2 * s),
                                    );
                                }
                                for dev in &snap.audio_outputs {
                                    let row_h = 28.0 * s;
                                    let (rr, _) = ui.allocate_exact_size(
                                        Vec2::new(list_w, row_h),
                                        Sense::hover(),
                                    );
                                    let row_fill = if dev.is_default {
                                        scale_color_alpha(accent, 0.14)
                                    } else {
                                        surface_tint(is_light, 10)
                                    };
                                    ui.painter()
                                        .rect_filled(rr, CornerRadius::same(8), row_fill);
                                    ui.painter().circle_filled(
                                        Pos2::new(rr.left() + 13.0 * s, rr.center().y),
                                        3.2 * s,
                                        if dev.is_default {
                                            accent
                                        } else {
                                            surface_tint(is_light, 32)
                                        },
                                    );
                                    let act_w = 68.0 * s;
                                    let name_font = if dev.is_default {
                                        ui_bold_font(10.2 * s)
                                    } else {
                                        FontId::proportional(10.2 * s)
                                    };
                                    let shown_name = truncate_with_ellipsis(&dev.name, |t| {
                                        ui.painter()
                                            .layout_no_wrap(
                                                t.to_owned(),
                                                name_font.clone(),
                                                text_col,
                                            )
                                            .size()
                                            .x
                                            <= (rr.width() - act_w - 30.0 * s).max(40.0)
                                    });
                                    ui.painter().text(
                                        Pos2::new(rr.left() + 24.0 * s, rr.center().y),
                                        Align2::LEFT_CENTER,
                                        shown_name,
                                        name_font,
                                        if dev.is_default { text_col } else { muted },
                                    );
                                    let mut row_ui = ui.new_child(
                                        egui::UiBuilder::new()
                                            .id_salt(("out_row_act", &dev.id))
                                            .max_rect(Rect::from_min_max(
                                                Pos2::new(rr.right() - act_w, rr.top()),
                                                rr.max,
                                            ))
                                            .layout(egui::Layout::right_to_left(
                                                egui::Align::Center,
                                            )),
                                    );
                                    row_ui.add_space(6.0 * s);
                                    if dev.is_default {
                                        let (chk_r, _) = row_ui.allocate_exact_size(
                                            Vec2::new(54.0 * s, 20.0 * s),
                                            Sense::hover(),
                                        );
                                        row_ui.painter().rect_filled(
                                            chk_r,
                                            CornerRadius::same(7),
                                            scale_color_alpha(accent, 0.22),
                                        );
                                        row_ui.painter().text(
                                            chk_r.center(),
                                            Align2::CENTER_CENTER,
                                            "Active",
                                            ui_bold_font(9.2 * s),
                                            readable_brand_color_for_bg(accent, is_light),
                                        );
                                    } else if row_ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Select")
                                                    .size(9.5 * s)
                                                    .color(text_col),
                                            )
                                            .min_size(Vec2::new(54.0 * s, 20.0 * s))
                                            .fill(surface_tint(is_light, 20))
                                            .corner_radius(CornerRadius::same(7)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        let _ = tx.send(ControlsCommand::SelectAudioOutput(
                                            dev.id.clone(),
                                        ));
                                    }
                                }
                            }
                        }
                    });
                if close_req {
                    self.close_controls_modal(now);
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
        interact_enabled: bool,
        visually_active: bool,
        accent: Color32,
        muted: Color32,
        is_light: bool,
        s: f32,
    ) -> bool {
        let resp = ui
            .interact(
                rect,
                ui.scope_id().with(id),
                if interact_enabled {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                },
            )
            .on_hover_cursor(if interact_enabled {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Default
            });
        let mut changed = false;
        if interact_enabled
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
        let rad = CornerRadius::same((13.0 * s).round() as u8);
        ui.painter()
            .rect_filled(rect, rad, surface_tint(is_light, 12));

        let frac = if visually_active {
            (*value as f32 / 100.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let fill_h = (rect.height() * frac).max(if visually_active { 26.0 * s } else { 0.0 });
        let fill_rect =
            Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - fill_h), rect.max);
        let [ar, ag, ab, _] = accent.to_srgba_unmultiplied();
        let (slider_fill, slider_fg, pct_fg) = if !visually_active {
            (surface_tint(is_light, 16), muted, muted)
        } else if is_light {
            let fill = Color32::from_rgb(
                lerp_u8(224, ar, 0.24),
                lerp_u8(228, ag, 0.24),
                lerp_u8(236, ab, 0.24),
            );
            let fg = Color32::from_rgb(24, 28, 38);
            (fill, fg, fg)
        } else {
            let fill = Color32::from_rgb(
                lerp_u8(46, ar, 0.28),
                lerp_u8(50, ag, 0.28),
                lerp_u8(62, ab, 0.28),
            );
            let fg = Color32::from_rgb(242, 244, 250);
            (fill, fg, Color32::from_rgb(228, 232, 242))
        };
        if fill_h > 0.5 {
            ui.painter()
                .with_clip_rect(rect)
                .rect_filled(fill_rect, rad, slider_fill);
            let cap_y = (rect.bottom() - fill_h + 1.5 * s).min(rect.bottom() - 3.0 * s);
            ui.painter().with_clip_rect(rect).rect_filled(
                Rect::from_center_size(
                    Pos2::new(rect.center().x, cap_y),
                    Vec2::new(rect.width() * 0.44, 2.0 * s),
                ),
                CornerRadius::same(1),
                scale_color_alpha(accent, if is_light { 0.72 } else { 0.85 }),
            );
        }
        let pct_text = if !visually_active && icon == IconKind::Sun {
            "--".to_owned()
        } else {
            format!("{}%", *value)
        };
        ui.painter().text(
            Pos2::new(rect.center().x, rect.top() + 14.0 * s),
            Align2::CENTER_CENTER,
            pct_text,
            FontId::monospace(9.5 * s),
            pct_fg,
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.center().x, rect.bottom() - 14.0 * s),
                Vec2::splat(14.0 * s),
            ),
            icon,
            slider_fg,
        );
        changed
    }

    #[allow(clippy::too_many_arguments)]
    fn capture_action_row(
        ui: &mut egui::Ui,
        id: &str,
        w: f32,
        h: f32,
        icon: IconKind,
        title: &str,
        subtitle: &str,
        active: bool,
        accent: Color32,
        text_col: Color32,
        muted: Color32,
        is_light: bool,
        s: f32,
    ) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        let fill = if active {
            scale_color_alpha(accent, if resp.hovered() { 0.28 } else { 0.20 })
        } else if resp.hovered() {
            surface_tint(is_light, 22)
        } else {
            surface_tint(is_light, 12)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same((10.0 * s).round() as u8), fill);
        let badge_c = Pos2::new(rect.left() + 19.0 * s, rect.center().y);
        ui.painter().circle_filled(
            badge_c,
            11.0 * s,
            if active {
                accent
            } else {
                surface_tint(is_light, 22)
            },
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(badge_c, Vec2::splat(12.0 * s)),
            icon,
            if active {
                contrast_fg(accent)
            } else {
                text_col
            },
        );
        let clip = ui.painter().with_clip_rect(rect);
        let title_left = rect.left() + 36.0 * s;
        let max_text_w = (rect.right() - title_left - 6.0 * s).max(20.0);
        let t_font = ui_bold_font(10.3 * s);
        let s_font = FontId::proportional(8.8 * s);
        let clip_t = truncate_with_ellipsis(title, |t| {
            clip.layout_no_wrap(t.to_owned(), t_font.clone(), text_col)
                .size()
                .x
                <= max_text_w
        });
        let clip_s = truncate_with_ellipsis(subtitle, |t| {
            clip.layout_no_wrap(t.to_owned(), s_font.clone(), muted)
                .size()
                .x
                <= max_text_w
        });
        clip.text(
            Pos2::new(title_left, rect.center().y - 6.0 * s),
            Align2::LEFT_CENTER,
            clip_t,
            t_font,
            text_col,
        );
        clip.text(
            Pos2::new(title_left, rect.center().y + 6.5 * s),
            Align2::LEFT_CENTER,
            clip_s,
            s_font,
            if active { text_col } else { muted },
        );
        let _ = id;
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
        let rec_red = Color32::from_rgb(226, 68, 76);

        let avail = ui.available_size();
        let gap = 10.0 * s;
        let left_w = ((avail.x - gap) * 0.46).clamp(146.0 * s, 188.0 * s);
        let right_w = (avail.x - left_w - gap).max(150.0 * s);
        let status_h = 16.0 * s;
        let body_h = (avail.y - status_h - 4.0 * s).max(106.0 * s);
        let row_h = ((body_h - 22.0 * s) * 0.5).clamp(38.0 * s, 46.0 * s);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, body_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    ui.label(
                        RichText::new("Capture")
                            .font(ui_bold_font(10.2 * s))
                            .color(muted),
                    );
                    ui.add_space(4.0 * s);
                    if Self::capture_action_row(
                        ui,
                        "cap_area",
                        left_w,
                        row_h,
                        IconKind::Crop,
                        "Capture Area",
                        "Select custom region",
                        true,
                        accent,
                        text_col,
                        muted,
                        is_light,
                        s,
                    ) {
                        self.screenshot_hide_until =
                            Some(Instant::now() + Duration::from_millis(1200));
                        self.state.set_hovered(false, Instant::now());
                        let _ = tx.send(ControlsCommand::CaptureArea);
                        ui.ctx().request_repaint();
                    }
                    ui.add_space(6.0 * s);
                    if Self::capture_action_row(
                        ui,
                        "cap_full",
                        left_w,
                        row_h,
                        IconKind::Monitor,
                        "Full Screen",
                        "Instant desktop PNG",
                        false,
                        accent,
                        text_col,
                        muted,
                        is_light,
                        s,
                    ) {
                        self.screenshot_hide_until =
                            Some(Instant::now() + Duration::from_millis(700));
                        self.state.set_hovered(false, Instant::now());
                        let _ = tx.send(ControlsCommand::CaptureFullscreen);
                        ui.ctx().request_repaint();
                    }
                },
            );

            ui.add_space(gap);

            ui.allocate_ui_with_layout(
                Vec2::new(right_w, body_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0 * s;
                        ui.label(
                            RichText::new("Recorder")
                                .font(ui_bold_font(10.2 * s))
                                .color(if snap.recording { rec_red } else { muted }),
                        );
                        if snap.recording {
                            let (dr, _) =
                                ui.allocate_exact_size(Vec2::splat(7.0 * s), Sense::hover());
                            ui.painter().circle_filled(dr.center(), 3.2 * s, rec_red);
                        }
                    });
                    ui.add_space(4.0 * s);

                    let half_w = ((right_w - 6.0 * s) * 0.5).max(66.0 * s);
                    if snap.recording {
                        if Self::capture_action_row(
                            ui,
                            "rec_stop",
                            right_w,
                            row_h,
                            IconKind::Stop,
                            "Stop Recording",
                            if snap.recording_area {
                                "Capturing selection..."
                            } else {
                                "Capturing screen..."
                            },
                            true,
                            rec_red,
                            text_col,
                            muted,
                            is_light,
                            s,
                        ) {
                            let _ = tx.send(ControlsCommand::StopRecording);
                        }
                    } else {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0 * s;
                            if Self::capture_action_row(
                                ui,
                                "rec_area",
                                half_w,
                                row_h,
                                IconKind::Crop,
                                "Rec Area",
                                "Region",
                                false,
                                rec_red,
                                text_col,
                                muted,
                                is_light,
                                s,
                            ) {
                                self.screenshot_hide_until =
                                    Some(Instant::now() + Duration::from_millis(1200));
                                self.state.set_hovered(false, Instant::now());
                                let _ = tx.send(ControlsCommand::StartRecording { area: true });
                                ui.ctx().request_repaint();
                            }
                            if Self::capture_action_row(
                                ui,
                                "rec_full",
                                half_w,
                                row_h,
                                IconKind::Record,
                                "Rec Screen",
                                "Full MP4",
                                false,
                                rec_red,
                                text_col,
                                muted,
                                is_light,
                                s,
                            ) {
                                self.screenshot_hide_until =
                                    Some(Instant::now() + Duration::from_millis(450));
                                self.state.set_hovered(false, Instant::now());
                                let _ = tx.send(ControlsCommand::StartRecording { area: false });
                                ui.ctx().request_repaint();
                            }
                        });
                    }

                    ui.add_space(6.0 * s);
                    let tog_h = (row_h - 4.0 * s).max(32.0 * s);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0 * s;
                        if Self::capture_action_row(
                            ui,
                            "rec_mic",
                            half_w,
                            tog_h,
                            IconKind::Microphone,
                            if snap.record_mic { "Mic On" } else { "Mic Off" },
                            "Input audio",
                            snap.record_mic,
                            accent,
                            text_col,
                            muted,
                            is_light,
                            s,
                        ) {
                            let _ = tx.send(ControlsCommand::SetRecordMic(!snap.record_mic));
                        }
                        if Self::capture_action_row(
                            ui,
                            "rec_sys",
                            half_w,
                            tog_h,
                            IconKind::Volume,
                            if snap.record_output {
                                "System On"
                            } else {
                                "System Off"
                            },
                            "Loopback",
                            snap.record_output,
                            accent,
                            text_col,
                            muted,
                            is_light,
                            s,
                        ) {
                            let _ = tx.send(ControlsCommand::SetRecordOutput(!snap.record_output));
                        }
                    });
                },
            );
        });

        ui.add_space(4.0 * s);
        let note = snap
            .status_message
            .as_deref()
            .unwrap_or("Saves to Pictures/Screenshots");
        ui.add(egui::Label::new(RichText::new(note).color(muted).size(9.3 * s)).truncate());
    }

    fn render_discord_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.sync_discord_worker(ctx);
        let s = self.config.scale;
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let configured = !self.config.discord_client_id.trim().is_empty();
        let dtx = self.discord.as_ref().map(|h| h.cmd_tx.clone());
        let snap = self.discord_snap.clone();
        let live_col = if snap.connected && snap.authenticated {
            Color32::from_rgb(86, 196, 126)
        } else if snap.desktop_detected {
            Color32::from_rgb(232, 184, 92)
        } else {
            muted
        };

        let mut persist_cfg = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0 * s;
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0 * s), Sense::hover());
            ui.painter().circle_filled(
                badge_rect.center(),
                12.5 * s,
                if snap.connected {
                    scale_color_alpha(accent, 0.22)
                } else {
                    surface_tint(is_light, 18)
                },
            );
            paint_icon(
                ui.painter(),
                badge_rect.shrink(4.5 * s),
                IconKind::Discord,
                if snap.connected { accent } else { muted },
            );
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0 * s;
                    ui.label(
                        RichText::new("Discord")
                            .font(ui_bold_font(11.5 * s))
                            .color(text_col),
                    );
                    let handle = snap
                        .username
                        .as_deref()
                        .filter(|u| !u.is_empty())
                        .or_else(|| {
                            (!self.config.discord_username.is_empty())
                                .then_some(self.config.discord_username.as_str())
                        });
                    if let Some(user) = handle {
                        ui.label(
                            RichText::new(format!("@{user}"))
                                .size(9.5 * s)
                                .color(readable_brand_color_for_bg(accent, is_light)),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0 * s;
                    let (dr, _) = ui.allocate_exact_size(Vec2::splat(6.0 * s), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 2.6 * s, live_col);
                    ui.add(
                        egui::Label::new(RichText::new(&snap.status).size(9.2 * s).color(muted))
                            .truncate(),
                    );
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 5.0 * s;
                if configured {
                    if (snap.authenticated || !self.config.discord_access_token.is_empty())
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Logout").size(9.2 * s).color(muted),
                                )
                                .min_size(Vec2::new(48.0 * s, 22.0 * s))
                                .fill(surface_tint(is_light, 12))
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                    {
                        self.config.discord_access_token.clear();
                        self.config.discord_username.clear();
                        persist_cfg = true;
                        if let Some(tx) = &dtx {
                            let _ = tx.send(crate::discord::DiscordCommand::Logout);
                        }
                    }
                    let (lbl, fill, fg, cmd) = if snap.connected && snap.authenticated {
                        (
                            "Disconnect",
                            surface_tint(is_light, 16),
                            text_col,
                            crate::discord::DiscordCommand::Disconnect,
                        )
                    } else if !snap.authenticated {
                        (
                            "Sign in",
                            accent,
                            contrast_fg(accent),
                            crate::discord::DiscordCommand::LoginWithDiscord,
                        )
                    } else {
                        (
                            "Connect",
                            accent,
                            contrast_fg(accent),
                            crate::discord::DiscordCommand::Connect,
                        )
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(lbl).size(9.5 * s).color(fg))
                                .min_size(Vec2::new(58.0 * s, 22.0 * s))
                                .fill(fill)
                                .corner_radius(CornerRadius::same(7)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                        && let Some(tx) = &dtx
                    {
                        let _ = tx.send(cmd);
                    }
                }
            });
        });

        ui.add_space(7.0 * s);

        if !configured {
            let full_w = ui.available_width().max(180.0);
            let card_h = ui.available_height().max(90.0 * s);
            let (card_r, _) = ui.allocate_exact_size(Vec2::new(full_w, card_h), Sense::hover());
            ui.painter().rect_filled(
                card_r,
                CornerRadius::same((11.0 * s).round() as u8),
                surface_tint(is_light, 10),
            );
            let mut inner_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("discord_unconfigured")
                    .max_rect(card_r.shrink(12.0 * s)),
            );
            inner_ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0 * s;
                let (em_r, _) = ui.allocate_exact_size(Vec2::splat(40.0 * s), Sense::hover());
                ui.painter().circle_filled(
                    em_r.center(),
                    19.0 * s,
                    scale_color_alpha(accent, 0.18),
                );
                paint_icon(
                    ui.painter(),
                    Rect::from_center_size(em_r.center(), Vec2::splat(19.0 * s)),
                    IconKind::Discord,
                    accent,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0 * s;
                    ui.label(
                        RichText::new("Link Discord OAuth & Auto-Link")
                            .font(ui_bold_font(11.2 * s))
                            .color(text_col),
                    );
                    render_aligned_wrapped_text(
                        ui,
                        if snap.desktop_detected {
                            "Discord Desktop detected! Enter your Application Client ID to sign in via OAuth2 & auto-link voice."
                        } else {
                            "Enter your Discord Application Client ID below or in Features settings, then sign in with Discord."
                        },
                        FontId::proportional(9.4 * s),
                        muted,
                        (card_r.width() - 88.0 * s).max(120.0),
                        egui::Align::Min,
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0 * s;
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.config.discord_client_id)
                                .desired_width((card_r.width() - 210.0 * s).max(110.0))
                                .hint_text("Discord Client ID"),
                        );
                        if resp.changed() {
                            persist_cfg = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Settings")
                                        .size(9.5 * s)
                                        .color(contrast_fg(accent))
                                        .strong(),
                                )
                                .min_size(Vec2::new(68.0 * s, 23.0 * s))
                                .fill(accent)
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.open_settings(SettingsTab::Expanded, ctx);
                        }
                    });
                });
            });
            if persist_cfg {
                let _ = self.config.save();
                if let Some(tx) = &self.channels.daemon_tx {
                    let _ = tx.send(UiToDaemon::ConfigSaved(self.config.clone()));
                }
            }
            return;
        }

        let avail = ui.available_size();
        let gap = 10.0 * s;
        let left_w = ((avail.x - gap) * 0.58).max(170.0 * s);
        let right_w = (avail.x - left_w - gap).max(110.0 * s);
        let stage_h = avail.y.max(96.0 * s);
        let danger_fg = if is_light {
            Color32::from_rgb(176, 36, 46)
        } else {
            Color32::from_rgb(240, 118, 124)
        };
        let danger_bg = Color32::from_rgba_unmultiplied(206, 56, 66, 36);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, stage_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let ch_name = snap
                        .channel_name
                        .as_deref()
                        .unwrap_or("No active voice channel");
                    let guild_name =
                        snap.guild_name
                            .as_deref()
                            .unwrap_or(if !snap.desktop_detected {
                                "Start Discord Desktop to auto-link"
                            } else if !snap.authenticated {
                                "Sign in with Discord to sync voice"
                            } else {
                                "Join a voice channel in Discord"
                            });
                    let (ch_r, _) =
                        ui.allocate_exact_size(Vec2::new(left_w, 42.0 * s), Sense::hover());
                    ui.painter().rect_filled(
                        ch_r,
                        CornerRadius::same((10.0 * s).round() as u8),
                        surface_tint(is_light, 12),
                    );
                    let hp_c = Pos2::new(ch_r.left() + 20.0 * s, ch_r.center().y);
                    ui.painter().circle_filled(
                        hp_c,
                        11.5 * s,
                        if snap.connected && snap.authenticated {
                            scale_color_alpha(accent, 0.22)
                        } else {
                            surface_tint(is_light, 20)
                        },
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(hp_c, Vec2::splat(12.5 * s)),
                        IconKind::Headphones,
                        if snap.connected && snap.authenticated {
                            accent
                        } else {
                            muted
                        },
                    );
                    let ch_max_w = (ch_r.width() - 44.0 * s).max(60.0);
                    let ch_font = ui_bold_font(10.8 * s);
                    let clip_ch = truncate_with_ellipsis(ch_name, |t| {
                        ui.painter()
                            .layout_no_wrap(t.to_owned(), ch_font.clone(), text_col)
                            .size()
                            .x
                            <= ch_max_w
                    });
                    let g_font = FontId::proportional(9.2 * s);
                    let clip_g = truncate_with_ellipsis(guild_name, |t| {
                        ui.painter()
                            .layout_no_wrap(t.to_owned(), g_font.clone(), muted)
                            .size()
                            .x
                            <= ch_max_w
                    });
                    ui.painter().text(
                        Pos2::new(ch_r.left() + 38.0 * s, ch_r.center().y - 6.5 * s),
                        Align2::LEFT_CENTER,
                        clip_ch,
                        ch_font,
                        text_col,
                    );
                    ui.painter().text(
                        Pos2::new(ch_r.left() + 38.0 * s, ch_r.center().y + 6.5 * s),
                        Align2::LEFT_CENTER,
                        clip_g,
                        g_font,
                        muted,
                    );

                    ui.add_space(6.0 * s);
                    let voice_active =
                        snap.connected && snap.authenticated && snap.channel_name.is_some();
                    let dis_bg = surface_tint(is_light, 10);
                    let dis_fg = scale_color_alpha(muted, 0.65);
                    let b_gap = 6.0 * s;
                    let w3 = ((left_w - b_gap * 2.0) / 3.0).max(52.0 * s);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = b_gap;
                        let (mic_bg, mic_fg) = if !voice_active {
                            (dis_bg, dis_fg)
                        } else if snap.mic_on {
                            (surface_tint(is_light, 16), text_col)
                        } else {
                            (danger_bg, danger_fg)
                        };
                        if ui
                            .add_enabled(
                                voice_active,
                                egui::Button::new(
                                    RichText::new(if snap.mic_on { "Mic On" } else { "Muted" })
                                        .size(9.8 * s)
                                        .strong()
                                        .color(mic_fg),
                                )
                                .min_size(Vec2::new(w3, 27.0 * s))
                                .fill(mic_bg)
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(if voice_active {
                                CursorIcon::PointingHand
                            } else {
                                CursorIcon::Default
                            })
                            .clicked()
                            && let Some(tx) = &dtx
                        {
                            let _ = tx.send(crate::discord::DiscordCommand::ToggleMic);
                        }
                        let (aud_bg, aud_fg) = if !voice_active {
                            (dis_bg, dis_fg)
                        } else if snap.audio_on {
                            (surface_tint(is_light, 16), text_col)
                        } else {
                            (danger_bg, danger_fg)
                        };
                        if ui
                            .add_enabled(
                                voice_active,
                                egui::Button::new(
                                    RichText::new(if snap.audio_on { "Audio" } else { "Deaf" })
                                        .size(9.8 * s)
                                        .strong()
                                        .color(aud_fg),
                                )
                                .min_size(Vec2::new(w3, 27.0 * s))
                                .fill(aud_bg)
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(if voice_active {
                                CursorIcon::PointingHand
                            } else {
                                CursorIcon::Default
                            })
                            .clicked()
                            && let Some(tx) = &dtx
                        {
                            let _ = tx.send(crate::discord::DiscordCommand::ToggleAudio);
                        }
                        let (lv_bg, lv_fg) = if voice_active {
                            (danger_bg, danger_fg)
                        } else {
                            (dis_bg, dis_fg)
                        };
                        if ui
                            .add_enabled(
                                voice_active,
                                egui::Button::new(
                                    RichText::new("Leave").size(9.8 * s).strong().color(lv_fg),
                                )
                                .min_size(Vec2::new(w3, 27.0 * s))
                                .fill(lv_bg)
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(if voice_active {
                                CursorIcon::PointingHand
                            } else {
                                CursorIcon::Default
                            })
                            .clicked()
                            && let Some(tx) = &dtx
                        {
                            let _ = tx.send(crate::discord::DiscordCommand::LeaveVoice);
                        }
                    });

                    ui.add_space(5.0 * s);
                    let w2 = ((left_w - b_gap) * 0.5).max(74.0 * s);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = b_gap;
                        let auto_on = self.config.discord_auto_link;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if auto_on {
                                        "Auto-link: On"
                                    } else {
                                        "Auto-link: Off"
                                    })
                                    .size(9.3 * s)
                                    .color(if auto_on {
                                        readable_brand_color_for_bg(accent, is_light)
                                    } else {
                                        muted
                                    }),
                                )
                                .min_size(Vec2::new(w2, 24.0 * s))
                                .fill(if auto_on {
                                    scale_color_alpha(accent, 0.16)
                                } else {
                                    surface_tint(is_light, 12)
                                })
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.config.discord_auto_link = !self.config.discord_auto_link;
                            persist_cfg = true;
                        }
                        let (sec_lbl, sec_fill, sec_fg, open_cfg) = if !snap.authenticated {
                            ("Sign in w/ Discord", accent, contrast_fg(accent), false)
                        } else if !snap.connected {
                            ("Reconnect IPC", accent, contrast_fg(accent), false)
                        } else {
                            (
                                "Discord Settings",
                                surface_tint(is_light, 12),
                                text_col,
                                true,
                            )
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(sec_lbl).size(9.3 * s).color(sec_fg),
                                )
                                .min_size(Vec2::new(w2, 24.0 * s))
                                .fill(sec_fill)
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            if open_cfg {
                                self.open_settings(SettingsTab::Discord, ctx);
                            } else if let Some(tx) = &dtx {
                                let cmd = if !snap.authenticated {
                                    crate::discord::DiscordCommand::LoginWithDiscord
                                } else {
                                    crate::discord::DiscordCommand::Connect
                                };
                                let _ = tx.send(cmd);
                            }
                        }
                    });
                },
            );

            ui.add_space(gap);

            let (mem_rect, _) = ui.allocate_exact_size(Vec2::new(right_w, stage_h), Sense::hover());
            ui.painter().rect_filled(
                mem_rect,
                CornerRadius::same((10.0 * s).round() as u8),
                surface_tint(is_light, 10),
            );
            let inner_mem = mem_rect.shrink2(Vec2::new(9.0 * s, 7.0 * s));
            let mut m_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("discord_members_panel")
                    .max_rect(inner_mem)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            m_ui.set_clip_rect(mem_rect);
            m_ui.set_max_width(inner_mem.width());
            m_ui.horizontal(|ui| {
                ui.label(
                    RichText::new("In Voice")
                        .font(ui_bold_font(9.8 * s))
                        .color(text_col),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}", snap.members.len()))
                            .font(FontId::monospace(9.5 * s))
                            .color(readable_brand_color_for_bg(accent, is_light)),
                    );
                });
            });
            m_ui.add_space(4.0 * s);
            if snap.members.is_empty() {
                let empty_msg = if !snap.desktop_detected {
                    "Discord Desktop not detected. Auto-link connects as soon as Discord opens."
                } else if !snap.authenticated {
                    "Click Sign in to authorize OAuth2 & show voice members."
                } else if !snap.connected {
                    "Click Connect or enable Auto-link to sync your live Discord session."
                } else if snap.channel_name.is_none() {
                    "Join a voice channel in Discord to manage voice & see speakers."
                } else {
                    "No active speakers"
                };
                render_aligned_wrapped_text(
                    &mut m_ui,
                    empty_msg,
                    FontId::proportional(9.1 * s),
                    muted,
                    inner_mem.width().max(60.0),
                    egui::Align::Min,
                );
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("discord_members_scroll")
                    .max_height((mem_rect.height() - 32.0 * s).max(24.0))
                    .auto_shrink([false, false])
                    .show(&mut m_ui, |ui| {
                        for member in &snap.members {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0 * s;
                                let (dr, _) =
                                    ui.allocate_exact_size(Vec2::splat(6.0 * s), Sense::hover());
                                let dot_c = if member.deafened || member.muted {
                                    danger_fg
                                } else if member.speaking {
                                    Color32::from_rgb(86, 196, 126)
                                } else {
                                    surface_tint(is_light, 26)
                                };
                                ui.painter().circle_filled(dr.center(), 2.6 * s, dot_c);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&member.username).size(9.6 * s).color(
                                            if member.speaking && !member.muted {
                                                text_col
                                            } else {
                                                muted
                                            },
                                        ),
                                    )
                                    .truncate(),
                                );
                                if member.deafened || member.muted {
                                    let tag = if member.deafened { "D" } else { "M" };
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(tag)
                                                    .font(FontId::monospace(8.2 * s))
                                                    .color(danger_fg),
                                            );
                                        },
                                    );
                                }
                            });
                        }
                    });
            }
        });

        if persist_cfg {
            let _ = self.config.save();
            if let Some(tx) = &self.channels.daemon_tx {
                let _ = tx.send(UiToDaemon::ConfigSaved(self.config.clone()));
            }
            self.sync_discord_worker(ctx);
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
                ui.add_space(16.0 * s);
                ui.label(
                    RichText::new("No battery detected")
                        .font(FontId::proportional(11.5 * s))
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
            let (rect, _) = ui.allocate_exact_size(Vec2::new(88.0 * s, 88.0 * s), Sense::hover());
            let center = rect.center();
            let radius = 32.0 * s;
            Self::paint_donut(
                ui,
                center,
                radius,
                5.5 * s,
                bat.percent as f32 / 100.0,
                accent,
                charging.then_some(time * 0.35),
            );
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                format!("{}%", bat.percent),
                FontId::monospace(17.0 * s),
                text_col,
            );
            if charging {
                let angle = -TAU / 4.0 + time * 2.2;
                let dot = center + Vec2::new(angle.cos(), angle.sin()) * radius;
                ui.painter().circle_filled(dot, 3.0 * s, accent);
            }
        });

        ui.add_space(4.0 * s);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(bat.status.label())
                    .font(FontId::proportional(11.5 * s))
                    .color(if charging { accent } else { text_col }),
            );
            if let Some(secs) = bat.remaining_secs {
                ui.label(
                    RichText::new(format!("{} left", crate::battery::format_remaining(secs)))
                        .font(FontId::monospace(10.0 * s))
                        .color(muted),
                );
            }
        });

        ui.add_space(8.0 * s);
        ui.vertical_centered(|ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Battery settings")
                            .font(FontId::proportional(10.0 * s))
                            .color(muted),
                    )
                    .fill(surface_tint(is_light, 14))
                    .corner_radius(CornerRadius::same(6)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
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
        let storage_lbl = if self.sys_storage_expanded {
            "Storage ▾"
        } else {
            "Storage ▸"
        };

        let cards = [
            (
                IconKind::Cpu,
                m.cpu_temp_c
                    .map_or_else(|| "CPU".to_owned(), |t| format!("CPU {t:.0}°")),
                format!("{:.0}%", m.cpu_pct),
                (m.cpu_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(104, 152, 245),
            ),
            (
                IconKind::Gpu,
                m.gpu_temp_c
                    .map_or_else(|| "GPU".to_owned(), |t| format!("GPU {t:.0}°")),
                m.gpu_pct
                    .map_or_else(|| "N/A".to_owned(), |g| format!("{g:.0}%")),
                (gpu_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(176, 118, 245),
            ),
            (
                IconKind::Memory,
                "Memory".to_owned(),
                format!("{:.0}%", m.ram_pct),
                (m.ram_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(84, 194, 212),
            ),
            (
                IconKind::Disk,
                storage_lbl.to_owned(),
                format!("{disk_pct:.0}%"),
                (disk_pct / 100.0).clamp(0.0, 1.0),
                Color32::from_rgb(228, 178, 92),
            ),
            (
                IconKind::Battery,
                "Battery".to_owned(),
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
                let resp = if idx == 3 {
                    resp.on_hover_text("Click to expand all system disks")
                } else {
                    resp
                };
                if resp.clicked() {
                    if idx == 3 {
                        self.sys_storage_expanded = if self.sys_selected_metric == 3 {
                            !self.sys_storage_expanded
                        } else {
                            true
                        };
                    } else {
                        self.sys_storage_expanded = false;
                    }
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
                    label.as_str(),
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
        let base_summary = match self.sys_selected_metric {
            0 => format!(
                "CPU {:.1}% · {}",
                m.cpu_pct,
                m.cpu_temp_c
                    .map_or_else(|| "--°C".to_owned(), |t| format!("{t:.0}°C"))
            ),
            1 => format!(
                "GPU {} · {} · VRAM {}",
                m.gpu_pct
                    .map_or_else(|| "N/A".to_owned(), |g| format!("{g:.0}%")),
                m.gpu_temp_c
                    .map_or_else(|| "--°C".to_owned(), |t| format!("{t:.0}°C")),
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
        let summary = if m.game_active {
            let game = if m.game_name.trim().is_empty() {
                "Game"
            } else {
                m.game_name.as_str()
            };
            if let (Some(fps), Some(ft)) = (m.fps, m.frametime_ms) {
                let avg = m.fps_avg.unwrap_or(fps);
                let minmax = match (m.fps_min, m.fps_max) {
                    (Some(mn), Some(mx)) => format!(" · {mn:.0}-{mx:.0}"),
                    _ => String::new(),
                };
                format!("{game} · {fps:.0} FPS · AVG {avg:.0}{minmax} · {ft:.1}ms")
            } else {
                format!("{game} active · {base_summary}")
            }
        } else {
            base_summary
        };
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(summary).size(10.0 * s).color(muted));
        });
        ui.add_space(4.0 * s);

        let mut collapse_storage = false;
        if self.sys_storage_expanded {
            let storage_col = Color32::from_rgb(228, 178, 92);
            let m = &self.system_metrics;
            let (all_used, all_total) = if !m.disks.is_empty() {
                m.disks.iter().fold((0.0_f32, 0.0_f32), |(u, t), d| {
                    (u + d.used_gb, t + d.total_gb)
                })
            } else {
                (
                    m.disk_used_gb.unwrap_or(0.0),
                    m.disk_total_gb.unwrap_or(0.0),
                )
            };
            let all_free = (all_total - all_used).max(0.0);
            let all_pct = if all_total > 0.0 {
                (all_used / all_total) * 100.0
            } else {
                m.disk_used_pct.unwrap_or(0.0)
            };
            egui::Frame::NONE
                .fill(surface_tint(is_light, 12))
                .corner_radius(CornerRadius::same((8.0 * s).round() as u8))
                .inner_margin(egui::Margin::symmetric(
                    (8.0 * s).round() as i8,
                    (6.0 * s).round() as i8,
                ))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("All System Disks")
                                .font(ui_bold_font(10.0 * s))
                                .color(storage_col),
                        );
                        if !m.disks.is_empty() {
                            ui.label(
                                RichText::new(format!("{} drives", m.disks.len()))
                                    .font(FontId::monospace(8.5 * s))
                                    .color(muted),
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Hide").size(8.5 * s).color(muted),
                                    )
                                    .fill(surface_tint(is_light, 16))
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(Vec2::new(28.0 * s, 14.0 * s)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                collapse_storage = true;
                            }
                            if all_total > 0.0 {
                                ui.label(
                                    RichText::new(format!(
                                        "{all_used:.1}/{all_total:.1} GB ({all_pct:.0}%) · {all_free:.1} free"
                                    ))
                                    .font(FontId::monospace(9.0 * s))
                                    .color(text_col),
                                );
                            }
                        });
                    });
                    ui.add_space(3.0 * s);
                    if m.disks.is_empty() {
                        ui.label(
                            RichText::new("Scanning mounted disks...")
                                .size(9.0 * s)
                                .color(muted),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("sys_all_disks_scroll")
                            .max_height(82.0 * s)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                for disk in &m.disks {
                                    let title = disk.name.as_str();
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(title)
                                                .font(ui_bold_font(9.2 * s))
                                                .color(text_col),
                                        );
                                        if !disk.mount.is_empty() && disk.mount != disk.name {
                                            ui.label(
                                                RichText::new(&disk.mount)
                                                    .font(FontId::monospace(8.2 * s))
                                                    .color(muted),
                                            );
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{:.1}/{:.1} GB · {:.1} free ({:.0}%)",
                                                        disk.used_gb,
                                                        disk.total_gb,
                                                        disk.free_gb,
                                                        disk.used_pct
                                                    ))
                                                    .font(FontId::monospace(8.6 * s))
                                                    .color(muted),
                                                );
                                            },
                                        );
                                    });
                                    let bar_w = ui.available_width().max(24.0);
                                    let (bar_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(bar_w, 3.5 * s),
                                        Sense::hover(),
                                    );
                                    ui.painter().rect_filled(
                                        bar_rect,
                                        CornerRadius::same(2),
                                        surface_tint(is_light, 24),
                                    );
                                    let frac = (disk.used_pct / 100.0).clamp(0.0, 1.0);
                                    if frac > 0.01 {
                                        let bar_col = if disk.used_pct >= 90.0 {
                                            Color32::from_rgb(226, 102, 108)
                                        } else {
                                            storage_col
                                        };
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(
                                                bar_rect.min,
                                                Vec2::new((bar_rect.width() * frac).max(3.0 * s), bar_rect.height()),
                                            ),
                                            CornerRadius::same(2),
                                            bar_col,
                                        );
                                    }
                                    ui.add_space(3.0 * s);
                                }
                            });
                    }
                });
            ui.add_space(4.0 * s);
        }
        if collapse_storage {
            self.sys_storage_expanded = false;
        }

        let m = &self.system_metrics;
        let peak_temp = match (m.cpu_temp_c, m.gpu_temp_c) {
            (Some(c), Some(g)) => Some(c.max(g)),
            (c, g) => c.or(g),
        };
        let temp_col = match peak_temp {
            Some(t) if t >= 83.0 => Color32::from_rgb(232, 98, 102),
            Some(t) if t >= 66.0 => Color32::from_rgb(236, 178, 84),
            Some(_) => Color32::from_rgb(98, 214, 146),
            None => muted,
        };
        let temp_val = format!(
            "CPU {} · GPU {}",
            m.cpu_temp_c
                .map_or_else(|| "--°C".to_owned(), |t| format!("{t:.0}°C")),
            m.gpu_temp_c
                .map_or_else(|| "--°C".to_owned(), |t| format!("{t:.0}°C")),
        );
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
            (IconKind::Thermometer, "Temperature", temp_val, temp_col),
            (
                IconKind::Cpu,
                "Processor",
                if m.cpu_brand.is_empty() {
                    format!("{} cores · {} threads", m.cpu_cores, m.cpu_threads)
                } else {
                    format!("{} · {}C/{}T", m.cpu_brand, m.cpu_cores, m.cpu_threads)
                },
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

    fn trigger_valorant_search(&mut self, ctx: &egui::Context) {
        self.guide_val_query_id = self.guide_val_query_id.wrapping_add(1);
        let qid = self.guide_val_query_id;
        let source = self.guide_val_source;
        let agent = self.guide_val_agent.clone();
        let map = self.guide_val_map.clone();
        let query = self.guide_val_query.clone();
        self.guide_val_picker = None;
        self.guide_val_loading = true;
        self.guide_val_error = None;
        self.guide_val_fallback_url =
            Some(build_valorant_fallback_url(source, &agent, &map, &query));
        let wake_ctx = ctx.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
        spawn_valorant_search(
            qid,
            source,
            agent,
            map,
            query,
            self.guide_val_tx.clone(),
            wake,
        );
    }

    fn paint_genshin_teyvat_minimap(
        &mut self,
        ui: &mut egui::Ui,
        size: Vec2,
        is_light: bool,
        accent: Color32,
        s: f32,
    ) -> Option<String> {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let resp = resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Click a Teyvat region · Double-click to open interactive map");
        let p = ui.painter().with_clip_rect(rect);
        let rad = CornerRadius::same((9.0 * s).round() as u8);
        let ocean_bg = if is_light {
            Color32::from_rgb(206, 224, 240)
        } else {
            Color32::from_rgb(16, 28, 44)
        };
        let land_col = if is_light {
            Color32::from_rgba_unmultiplied(128, 174, 152, 160)
        } else {
            Color32::from_rgba_unmultiplied(44, 78, 76, 175)
        };
        let grid_col = if is_light {
            Color32::from_rgba_unmultiplied(80, 120, 160, 40)
        } else {
            Color32::from_rgba_unmultiplied(110, 168, 220, 26)
        };
        p.rect_filled(rect, rad, ocean_bg);

        let pt = |nx: f32, ny: f32| {
            Pos2::new(
                rect.left() + nx * rect.width(),
                rect.top() + ny * rect.height(),
            )
        };

        // Subtle tactical map grid lines.
        for step in [0.25_f32, 0.5, 0.75] {
            p.line_segment([pt(step, 0.04), pt(step, 0.96)], Stroke::new(1.0, grid_col));
            p.line_segment([pt(0.04, step), pt(0.96, step)], Stroke::new(1.0, grid_col));
        }

        // Stylized Teyvat continent landmasses (zero bitmap memory).
        let west_mainland = vec![
            pt(0.09, 0.48),
            pt(0.24, 0.27),
            pt(0.45, 0.24),
            pt(0.49, 0.44),
            pt(0.47, 0.70),
            pt(0.28, 0.72),
            pt(0.11, 0.64),
        ];
        let east_mainland = vec![
            pt(0.46, 0.30),
            pt(0.68, 0.14),
            pt(0.87, 0.18),
            pt(0.84, 0.46),
            pt(0.68, 0.69),
            pt(0.49, 0.73),
        ];
        let inazuma_archipelago = vec![
            pt(0.76, 0.73),
            pt(0.91, 0.71),
            pt(0.94, 0.91),
            pt(0.80, 0.93),
        ];
        for poly in [west_mainland, east_mainland, inazuma_archipelago] {
            p.add(Shape::convex_polygon(poly, land_col, Stroke::NONE));
        }

        let hover_pos = resp.hover_pos();
        let click_pos = resp.interact_pointer_pos();
        let mut clicked_idx: Option<usize> = None;
        let mut best_click_d2 = f32::MAX;
        for (idx, region) in GENSHIN_REGIONS.iter().enumerate() {
            if idx == 0 {
                continue;
            }
            let center = pt(region.map_pos.0, region.map_pos.1);
            let selected = self.guide_genshin_region == idx;
            let hovered = hover_pos.is_some_and(|hp| hp.distance_sq(center) <= (14.0 * s).powi(2));
            let col = Color32::from_rgb(region.rgb[0], region.rgb[1], region.rgb[2]);

            if selected {
                p.circle_stroke(center, 9.5 * s, Stroke::new(1.5 * s, col));
            } else if hovered {
                p.circle_stroke(center, 7.5 * s, Stroke::new(1.0, Color32::WHITE));
            }
            p.circle_filled(center, if selected { 4.2 * s } else { 3.0 * s }, col);

            if selected || hovered {
                let lbl_pos = Pos2::new(
                    center
                        .x
                        .clamp(rect.left() + 28.0 * s, rect.right() - 28.0 * s),
                    (center.y - 12.0 * s).max(rect.top() + 8.0 * s),
                );
                p.text(
                    lbl_pos,
                    Align2::CENTER_CENTER,
                    region.label,
                    ui_bold_font(8.5 * s),
                    if is_light {
                        Color32::from_gray(24)
                    } else {
                        Color32::WHITE
                    },
                );
            }

            if resp.clicked()
                && let Some(cp) = click_pos
            {
                let d2 = cp.distance_sq(center);
                if d2 <= (18.0 * s).powi(2) && d2 < best_click_d2 {
                    best_click_d2 = d2;
                    clicked_idx = Some(idx);
                }
            }
        }

        // Top-left "All Teyvat" reset pill on the map canvas.
        let all_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 6.0 * s, rect.top() + 5.0 * s),
            Vec2::new(42.0 * s, 15.0 * s),
        );
        let all_selected = self.guide_genshin_region == 0;
        p.rect_filled(
            all_rect,
            CornerRadius::same(4),
            if all_selected {
                accent
            } else {
                Color32::from_rgba_unmultiplied(15, 22, 34, 180)
            },
        );
        p.text(
            all_rect.center(),
            Align2::CENTER_CENTER,
            "Teyvat",
            ui_bold_font(8.0 * s),
            if all_selected {
                contrast_fg(accent)
            } else {
                Color32::from_gray(230)
            },
        );

        if resp.clicked() {
            if let Some(cp) = click_pos
                && all_rect.expand(4.0 * s).contains(cp)
            {
                self.guide_genshin_region = 0;
                self.guide_genshin_status = None;
            } else if let Some(idx) = clicked_idx {
                self.guide_genshin_region = idx;
                self.guide_genshin_status = None;
            }
        }
        p.rect_stroke(
            rect,
            rad,
            Stroke::new(1.0, surface_tint(is_light, 28)),
            egui::StrokeKind::Inside,
        );

        if resp.double_clicked() {
            Some(build_genshin_map_url(
                self.guide_genshin_region,
                &self.guide_genshin_marker_query,
            ))
        } else {
            None
        }
    }

    fn render_genshin_guide_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        style: GuideThemeStyle,
    ) {
        let GuideThemeStyle {
            accent,
            text_col,
            muted,
            is_light,
            s,
        } = style;
        let mut launch_embedded: Option<String> = None;
        let mut launch_browser: Option<String> = None;
        let mut copy_url: Option<String> = None;

        let total_w = ui.available_width();
        let map_w = (total_w * 0.37).clamp(146.0 * s, 174.0 * s);
        let map_h = 148.0 * s;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0 * s;
            if let Some(url) =
                self.paint_genshin_teyvat_minimap(ui, Vec2::new(map_w, map_h), is_light, accent, s)
            {
                launch_embedded = Some(url);
            }

            let right_w = ui.available_width().max(160.0 * s);
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, map_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let region =
                        &GENSHIN_REGIONS[self.guide_genshin_region.min(GENSHIN_REGIONS.len() - 1)];
                    let region_col = Color32::from_rgb(region.rgb[0], region.rgb[1], region.rgb[2]);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(region.label)
                                .font(ui_bold_font(11.0 * s))
                                .color(region_col),
                        );
                        ui.label(
                            RichText::new("Interactive Map")
                                .font(FontId::proportional(9.5 * s))
                                .color(muted),
                        );
                    });

                    ui.add_space(3.0 * s);
                    let te_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.guide_genshin_marker_query)
                            .desired_width(right_w - 6.0 * s)
                            .hint_text("Marker filter (Anemoculus, Chest...)"),
                    );
                    if (te_resp.has_focus() || te_resp.lost_focus())
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        launch_embedded = Some(build_genshin_map_url(
                            self.guide_genshin_region,
                            &self.guide_genshin_marker_query,
                        ));
                    }

                    ui.add_space(4.0 * s);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0 * s, 4.0 * s);
                        for &(chip_lbl, chip_names) in GENSHIN_MARKER_CHIPS {
                            let active = self.guide_genshin_marker_query.trim() == chip_names
                                && !(chip_names.is_empty() && self.guide_genshin_region != 0);
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(chip_lbl).size(8.8 * s).color(
                                        if active {
                                            contrast_fg(accent)
                                        } else {
                                            text_col
                                        },
                                    ))
                                    .fill(if active {
                                        accent
                                    } else {
                                        surface_tint(is_light, 16)
                                    })
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(0.0, 17.0 * s)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.guide_genshin_marker_query = chip_names.to_owned();
                                self.guide_genshin_status = None;
                            }
                        }
                    });

                    let current_url = build_genshin_map_url(
                        self.guide_genshin_region,
                        &self.guide_genshin_marker_query,
                    );
                    ui.add_space(5.0 * s);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&current_url)
                                .font(FontId::monospace(8.2 * s))
                                .color(muted),
                        )
                        .truncate(),
                    );

                    ui.add_space(5.0 * s);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0 * s;
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Open Embedded Map")
                                        .font(ui_bold_font(9.5 * s))
                                        .color(contrast_fg(accent)),
                                )
                                .fill(accent)
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(110.0 * s, 22.0 * s)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(
                                "Open interactive AppSample map in a dedicated overlay window",
                            )
                            .clicked()
                        {
                            launch_embedded = Some(current_url.clone());
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Browser").size(9.0 * s).color(text_col),
                                )
                                .fill(surface_tint(is_light, 18))
                                .corner_radius(CornerRadius::same(7))
                                .min_size(Vec2::new(52.0 * s, 22.0 * s)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            launch_browser = Some(current_url.clone());
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Copy").size(9.0 * s).color(muted))
                                    .fill(surface_tint(is_light, 14))
                                    .corner_radius(CornerRadius::same(7))
                                    .min_size(Vec2::new(38.0 * s, 22.0 * s)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            copy_url = Some(current_url);
                        }
                    });

                    if let Some(status) = &self.guide_genshin_status {
                        ui.add_space(2.0 * s);
                        ui.label(RichText::new(status).size(8.5 * s).color(accent));
                    }
                },
            );
        });

        if let Some(url) = launch_embedded {
            self.open_game_guide_browser(&url, ctx);
            self.guide_genshin_status = Some("Opened map in docked browser tab".to_owned());
        } else if let Some(url) = launch_browser {
            open_external_url(&url);
            self.guide_genshin_status = Some("Opened in browser".to_owned());
        } else if let Some(url) = copy_url {
            ctx.copy_text(url);
            self.guide_genshin_status = Some("URL copied to clipboard".to_owned());
        }
    }

    fn render_valorant_guide_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        style: GuideThemeStyle,
    ) {
        let GuideThemeStyle {
            accent,
            text_col,
            muted,
            is_light,
            s,
        } = style;
        let mut trigger_search = false;
        let mut open_app_url: Option<String> = None;
        let mut open_ext_url: Option<String> = None;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0 * s;
            for src in [ValorantSearchSource::YouTube, ValorantSearchSource::Web] {
                let active = self.guide_val_source == src;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(src.label())
                                .font(ui_bold_font(9.2 * s))
                                .color(if active {
                                    contrast_fg(accent)
                                } else {
                                    text_col
                                }),
                        )
                        .fill(if active {
                            accent
                        } else {
                            surface_tint(is_light, 16)
                        })
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(56.0 * s, 19.0 * s)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                    && self.guide_val_source != src
                {
                    self.guide_val_source = src;
                    if !self.guide_val_results.is_empty()
                        || !self.guide_val_query.trim().is_empty()
                        || self.guide_val_agent != VALORANT_AGENTS[0]
                        || self.guide_val_map != VALORANT_MAPS[0]
                    {
                        trigger_search = true;
                    }
                }
            }

            ui.add_space(4.0 * s);
            let agent_active = self.guide_val_picker == Some(ValorantFilterPicker::Agent);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("{} ▾", self.guide_val_agent))
                            .size(9.0 * s)
                            .color(if agent_active {
                                contrast_fg(accent)
                            } else {
                                text_col
                            }),
                    )
                    .fill(if agent_active {
                        accent
                    } else {
                        surface_tint(is_light, 16)
                    })
                    .corner_radius(CornerRadius::same(6))
                    .min_size(Vec2::new(0.0, 19.0 * s)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                self.guide_val_picker = (!agent_active).then_some(ValorantFilterPicker::Agent);
            }

            let map_active = self.guide_val_picker == Some(ValorantFilterPicker::Map);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("{} ▾", self.guide_val_map))
                            .size(9.0 * s)
                            .color(if map_active {
                                contrast_fg(accent)
                            } else {
                                text_col
                            }),
                    )
                    .fill(if map_active {
                        accent
                    } else {
                        surface_tint(is_light, 16)
                    })
                    .corner_radius(CornerRadius::same(6))
                    .min_size(Vec2::new(0.0, 19.0 * s)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                self.guide_val_picker = (!map_active).then_some(ValorantFilterPicker::Map);
            }
        });

        ui.add_space(4.0 * s);
        let avail_w = ui.available_width();
        let search_btn_w = 54.0 * s;
        let open_btn_w = 46.0 * s;
        let input_w = (avail_w - search_btn_w - open_btn_w - 10.0 * s).max(120.0 * s);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0 * s;
            let te_resp = ui.add(
                egui::TextEdit::singleline(&mut self.guide_val_query)
                    .desired_width(input_w)
                    .hint_text("Search lineup (e.g. A site post plant dart)..."),
            );
            if (te_resp.has_focus() || te_resp.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter))
            {
                trigger_search = true;
            }
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Search")
                            .font(ui_bold_font(9.2 * s))
                            .color(contrast_fg(accent)),
                    )
                    .fill(accent)
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(search_btn_w, 21.0 * s)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                trigger_search = true;
            }
            let direct_url = build_valorant_fallback_url(
                self.guide_val_source,
                &self.guide_val_agent,
                &self.guide_val_map,
                &self.guide_val_query,
            );
            if ui
                .add(
                    egui::Button::new(RichText::new("Web").size(9.0 * s).color(text_col))
                        .fill(surface_tint(is_light, 16))
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(open_btn_w, 21.0 * s)),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Open search page in embedded window")
                .clicked()
            {
                open_app_url = Some(direct_url);
            }
        });

        ui.add_space(5.0 * s);
        let body_h = 114.0 * s;
        if let Some(picker) = self.guide_val_picker {
            let options = match picker {
                ValorantFilterPicker::Agent => VALORANT_AGENTS,
                ValorantFilterPicker::Map => VALORANT_MAPS,
            };
            egui::Frame::NONE
                .fill(surface_tint(is_light, 11))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same((6.0 * s).round() as i8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("val_picker_scroll")
                        .max_height(body_h - 12.0 * s)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0 * s, 4.0 * s);
                                for &opt in options {
                                    let selected = match picker {
                                        ValorantFilterPicker::Agent => self.guide_val_agent == opt,
                                        ValorantFilterPicker::Map => self.guide_val_map == opt,
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(opt).size(9.0 * s).color(
                                                    if selected {
                                                        contrast_fg(accent)
                                                    } else {
                                                        text_col
                                                    },
                                                ),
                                            )
                                            .fill(if selected {
                                                accent
                                            } else {
                                                surface_tint(is_light, 18)
                                            })
                                            .corner_radius(CornerRadius::same(6))
                                            .min_size(Vec2::new(0.0, 18.0 * s)),
                                        )
                                        .on_hover_cursor(CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        match picker {
                                            ValorantFilterPicker::Agent => {
                                                self.guide_val_agent = opt.to_owned();
                                            }
                                            ValorantFilterPicker::Map => {
                                                self.guide_val_map = opt.to_owned();
                                            }
                                        }
                                        self.guide_val_picker = None;
                                        trigger_search = true;
                                    }
                                }
                            });
                        });
                });
        } else if self.guide_val_loading {
            ui.allocate_ui_with_layout(
                Vec2::new(avail_w, body_h),
                egui::Layout::centered_and_justified(egui::Direction::TopDown),
                |ui| {
                    ui.label(
                        RichText::new(format!(
                            "Searching {} lineups...",
                            self.guide_val_source.label()
                        ))
                        .size(10.0 * s)
                        .color(muted),
                    );
                },
            );
        } else if self.guide_val_results.is_empty() {
            ui.allocate_ui_with_layout(
                Vec2::new(avail_w, body_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    if let Some(err) = &self.guide_val_error {
                        ui.label(
                            RichText::new(err)
                                .size(9.5 * s)
                                .color(Color32::from_rgb(232, 132, 128)),
                        );
                        ui.add_space(4.0 * s);
                    } else {
                        ui.label(
                            RichText::new(
                                "Pick an Agent, Map, or type keywords to find YouTube or Web lineup guides.",
                            )
                            .size(9.5 * s)
                            .color(muted),
                        );
                        ui.add_space(6.0 * s);
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(5.0 * s, 5.0 * s);
                        for (label, agent, map, query) in [
                            ("Sova · Ascent A", "Sova", "Ascent", "A site recon"),
                            ("Viper · Bind Post-Plant", "Viper", "Bind", "post plant snake bite"),
                            ("Killjoy · Haven C", "Killjoy", "Haven", "C site setup"),
                        ] {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(label).size(9.0 * s).color(text_col),
                                    )
                                    .fill(surface_tint(is_light, 16))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(0.0, 20.0 * s)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.guide_val_agent = agent.to_owned();
                                self.guide_val_map = map.to_owned();
                                self.guide_val_query = query.to_owned();
                                trigger_search = true;
                            }
                        }
                    });
                    if let Some(fallback) = self.guide_val_fallback_url.clone() {
                        ui.add_space(6.0 * s);
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!(
                                        "Open {} Search Directly",
                                        self.guide_val_source.label()
                                    ))
                                    .size(9.2 * s)
                                    .color(accent),
                                )
                                .fill(surface_tint(is_light, 14))
                                .corner_radius(CornerRadius::same(6)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            open_app_url = Some(fallback);
                        }
                    }
                },
            );
        } else {
            egui::ScrollArea::vertical()
                .id_salt("val_guide_results_scroll")
                .max_height(body_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for item in &self.guide_val_results {
                        egui::Frame::NONE
                            .fill(surface_tint(is_light, 11))
                            .corner_radius(CornerRadius::same(7))
                            .inner_margin(egui::Margin::symmetric(
                                (7.0 * s).round() as i8,
                                (4.0 * s).round() as i8,
                            ))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let text_w = (ui.available_width() - 78.0 * s).max(120.0 * s);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(text_w, 26.0 * s),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&item.title)
                                                        .font(ui_bold_font(9.5 * s))
                                                        .color(text_col),
                                                )
                                                .truncate(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format!(
                                                        "{} · {}",
                                                        item.source_label, item.subtitle
                                                    ))
                                                    .size(8.4 * s)
                                                    .color(muted),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("↗")
                                                            .size(9.0 * s)
                                                            .color(muted),
                                                    )
                                                    .fill(surface_tint(is_light, 16))
                                                    .corner_radius(CornerRadius::same(5))
                                                    .min_size(Vec2::new(20.0 * s, 20.0 * s)),
                                                )
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .on_hover_text("Open in browser")
                                                .clicked()
                                            {
                                                open_ext_url = Some(item.url.clone());
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Open")
                                                            .font(ui_bold_font(8.8 * s))
                                                            .color(contrast_fg(accent)),
                                                    )
                                                    .fill(accent)
                                                    .corner_radius(CornerRadius::same(5))
                                                    .min_size(Vec2::new(40.0 * s, 20.0 * s)),
                                                )
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                open_app_url = Some(item.url.clone());
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(3.0 * s);
                    }
                });
        }

        if trigger_search {
            self.trigger_valorant_search(ctx);
        }
        if let Some(url) = open_app_url {
            self.open_game_guide_browser(&url, ctx);
        } else if let Some(url) = open_ext_url {
            open_external_url(&url);
        }
    }

    /// Item 10 (WebView Safe-Sync): morph container first, then mount Chromium tab on arrival;
    /// closing immediately hides/destroys the WebView on frame 1 so the card collapses smoothly.
    fn open_game_guide_browser(&mut self, url: &str, ctx: &egui::Context) {
        self.close_game_guide_browser();
        let now = Instant::now();
        if self.config.reduced_motion
            || (self.state.visual == IslandVisualState::Expanded
                && self.current_size.y >= (GUIDE_BROWSER_CARD_HEIGHT - 8.0) * self.config.scale)
        {
            self.spawn_guide_browser_now(url, ctx, now);
        } else {
            self.pending_guide_browser = Some((url.to_owned(), now));
        }
        ctx.request_repaint();
    }

    fn spawn_guide_browser_now(&mut self, url: &str, ctx: &egui::Context, now: Instant) {
        let s = self.config.scale;
        let ppp = ctx.pixels_per_point().max(1.0);
        let screen_w = ctx
            .input(|i| i.viewport().monitor_size.map(|m| m.x))
            .filter(|w| *w > 100.0)
            .unwrap_or_else(|| platform::primary_monitor_logical_width(ppp));
        let ear_w = self.notch_ear_width();
        let card_w = self.config.expanded_width.max(468.0) * s + ear_w * 2.0;
        let card_h = GUIDE_BROWSER_CARD_HEIGHT * s;
        // Matches the expanded header row (2pt inset + 24pt row + 4pt gap) so the browser
        // window starts exactly where the tab body begins instead of exposing a sliver.
        let header_h = 30.0 * s;
        let x = ((screen_w - card_w) * 0.5).max(0.0) + ear_w;
        let y = self.effective_top_offset() + header_h;
        let body_w = (card_w - ear_w * 2.0).max(1.0);
        let body_h = (card_h - header_h).max(1.0);
        let placement = GuideBrowserPlacement {
            x_px: (x * ppp).round() as i32,
            y_px: (y * ppp).round() as i32,
            width_px: (body_w * ppp).round().max(1.0) as u32,
            height_px: (body_h * ppp).round().max(1.0) as u32,
            x_logical: x,
            y_logical: y,
            width_logical: body_w,
            height_logical: body_h,
        };
        if let Some(session) = self.guide_browser.take() {
            session.close();
        }
        self.guide_browser = open_embedded_app_window(url, Some(placement));
        self.guide_browser_opened_at = Some(now);
        ctx.request_repaint();
    }

    fn close_game_guide_browser(&mut self) {
        self.pending_guide_browser = None;
        self.guide_browser_opened_at = None;
        if let Some(session) = self.guide_browser.take() {
            session.close();
        }
    }

    fn render_game_guide_browser_tab(&mut self, ui: &mut egui::Ui, s: f32) {
        let url = if let Some(b) = self.guide_browser.as_ref() {
            b.url().to_owned()
        } else if let Some((pending_url, _)) = self.pending_guide_browser.as_ref() {
            pending_url.clone()
        } else {
            return;
        };
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let mut close = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("◀").font(ui_bold_font(10.0 * s)).color(muted));
            let short = url
                .strip_prefix("https://")
                .or_else(|| url.strip_prefix("http://"))
                .unwrap_or(&url);
            ui.add(egui::Label::new(RichText::new(short).size(8.8 * s).color(text_col)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Close")
                                .font(ui_bold_font(8.8 * s))
                                .color(contrast_fg(accent)),
                        )
                        .fill(accent)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 19.0 * s)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    close = true;
                }
            });
        });
        // Item 11: Thin top loading shimmer bar while browser opens / initializes.
        let loading_frac = if self.pending_guide_browser.is_some() {
            Some(0.35)
        } else {
            self.guide_browser_opened_at.and_then(|st| {
                let e = st.elapsed().as_secs_f32();
                (e < 1.6).then_some((e / 1.6).clamp(0.0, 1.0))
            })
        };
        if let Some(frac) = loading_frac {
            let (shim_r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.0 * s), Sense::hover());
            let phase = (ui.input(|i| i.time) as f32 * 1.45).fract();
            let bar_w = (shim_r.width() * 0.34).max(24.0 * s);
            let bx = shim_r.left() - bar_w + (shim_r.width() + bar_w * 2.0) * phase;
            let fade = (1.0 - frac).max(0.25);
            ui.painter()
                .rect_filled(shim_r, CornerRadius::same(1), Color32::from_white_alpha(26));
            let active_r = Rect::from_min_size(Pos2::new(bx, shim_r.top()), Vec2::new(bar_w, 2.0 * s))
                .intersect(shim_r);
            if active_r.width() > 0.5 {
                ui.painter().rect_filled(
                    active_r,
                    CornerRadius::same(1),
                    Color32::from_rgba_unmultiplied(242, 242, 242, (200.0 * fade) as u8),
                );
            }
        }
        ui.add_space(4.0 * s);
        egui::Frame::NONE
            .fill(surface_tint(is_light, 10))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric((10.0 * s) as i8, (10.0 * s) as i8))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0 * s);
                    ui.label(
                        RichText::new(if self.pending_guide_browser.is_some() {
                            "Expanding container..."
                        } else {
                            "Browser tab docked below this header"
                        })
                            .font(ui_bold_font(10.0 * s))
                            .color(text_col),
                    );
                    ui.add_space(2.0 * s);
                    ui.label(
                        RichText::new("Use the attached Chromium tab, then press Close to return.")
                            .size(8.8 * s)
                            .color(muted),
                    );
                    ui.add_space(4.0 * s);
                });
            });
        if close {
            self.close_game_guide_browser();
        }
    }

    fn render_game_guide_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let accent = self.effective_accent();
        let text_col = self.text_color32();
        let muted = self.muted_color32();
        let is_light = self.is_light_surface();
        let s = self.config.scale;

        if self.guide_browser.is_some() || self.pending_guide_browser.is_some() {
            self.render_game_guide_browser_tab(ui, s);
            return;
        }

        if !self.guide_game_selected {
            ui.label(
                RichText::new("Game guides")
                    .font(ui_bold_font(10.5 * s))
                    .color(text_col),
            );
            ui.label(
                RichText::new("Select a game to browse maps, builds, or lineups inside the Island")
                    .size(9.0 * s)
                    .color(muted),
            );
            ui.add_space(8.0 * s);
            let avail_w = ui.available_width();
            let card_w = ((avail_w - 8.0 * s) * 0.5).max(120.0);
            egui::Grid::new("game_guide_grid")
                .num_columns(2)
                .spacing(Vec2::new(8.0 * s, 8.0 * s))
                .show(ui, |ui| {
                    for (idx, game) in GameGuideGame::ALL.iter().enumerate() {
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(card_w, 68.0 * s), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let bg = if resp.hovered() {
                            surface_tint(is_light, 24)
                        } else {
                            surface_tint(is_light, 12)
                        };
                        let border = if resp.hovered() {
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 110)
                        } else {
                            surface_tint(is_light, 28)
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(12),
                            Stroke::new(1.0, border),
                            egui::StrokeKind::Inside,
                        );
                        let inner = rect.shrink2(Vec2::new(12.0 * s, 10.0 * s));
                        ui.painter().circle_filled(
                            Pos2::new(inner.right() - 4.0 * s, inner.top() + 8.0 * s),
                            if resp.hovered() { 3.0 * s } else { 2.2 * s },
                            if resp.hovered() { accent } else { surface_tint(is_light, 42) },
                        );
                        ui.painter().text(
                            Pos2::new(inner.left(), inner.top() + 8.0 * s),
                            Align2::LEFT_CENTER,
                            game.label(),
                            ui_bold_font(11.0 * s),
                            text_col,
                        );
                        let sub_galley = ui.painter().layout(
                            game.subtitle().to_owned(),
                            FontId::proportional(8.8 * s),
                            muted,
                            (inner.width() - 4.0 * s).max(40.0),
                        );
                        ui.painter().galley(
                            Pos2::new(inner.left(), inner.bottom() - sub_galley.size().y - 1.0 * s),
                            sub_galley,
                            Color32::TRANSPARENT,
                        );
                        if resp.clicked() {
                            self.guide_game = *game;
                            self.guide_game_selected = true;
                            self.guide_val_picker = None;
                        }
                        if (idx + 1) % 2 == 0 {
                            ui.end_row();
                        }
                    }
                });
            return;
        }

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0 * s;
            let (back_rect, back_resp) =
                ui.allocate_exact_size(Vec2::new(64.0 * s, 22.0 * s), Sense::click());
            let back_resp = back_resp.on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().rect_filled(
                back_rect,
                CornerRadius::same(7),
                if back_resp.hovered() {
                    surface_tint(is_light, 24)
                } else {
                    surface_tint(is_light, 14)
                },
            );
            paint_icon(
                ui.painter(),
                Rect::from_center_size(
                    Pos2::new(back_rect.left() + 11.0 * s, back_rect.center().y),
                    Vec2::splat(10.0 * s),
                ),
                IconKind::Previous,
                text_col,
            );
            ui.painter().text(
                Pos2::new(back_rect.left() + 20.0 * s, back_rect.center().y),
                Align2::LEFT_CENTER,
                "Games",
                ui_bold_font(9.2 * s),
                text_col,
            );
            if back_resp.clicked() {
                self.guide_game_selected = false;
                self.guide_val_picker = None;
                return;
            }
            for game in GameGuideGame::ALL {
                let active = self.guide_game == game;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(game.label())
                                .font(ui_bold_font(9.8 * s))
                                .color(if active {
                                    contrast_fg(accent)
                                } else {
                                    text_col
                                }),
                        )
                        .fill(if active {
                            accent
                        } else {
                            surface_tint(is_light, 16)
                        })
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(0.0, 21.0 * s)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.guide_game = game;
                    self.guide_val_picker = None;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(self.guide_game.subtitle())
                            .size(8.8 * s)
                            .color(muted),
                    )
                    .truncate(),
                );
            });
        });

        let style = GuideThemeStyle {
            accent,
            text_col,
            muted,
            is_light,
            s,
        };
        ui.add_space(5.0 * s);
        match self.guide_game {
            GameGuideGame::GenshinImpact => {
                self.render_genshin_guide_tab(ui, ctx, style);
            }
            GameGuideGame::Valorant => {
                self.render_valorant_guide_tab(ui, ctx, style);
            }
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
            PomodoroPhase::ShortBreak => Color32::from_rgb(86, 188, 148),
            PomodoroPhase::LongBreak => Color32::from_rgb(132, 156, 224),
        };
        let avail = ui.available_size();
        let gap = 12.0 * s;
        let dial_w = (avail.x * 0.40).clamp(124.0 * s, 160.0 * s);
        let deck_w = (avail.x - dial_w - gap).max(160.0 * s);
        let body_h = avail.y.max(118.0 * s);
        let prog = self.pomodoro.progress();

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                Vec2::new(dial_w, body_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    let size = dial_w.min(body_h).min(126.0 * s);
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                    let center = rect.center();
                    let ring_r = size * 0.39;
                    let ring_thick = 7.5 * s;
                    Self::paint_donut(ui, center, ring_r, ring_thick, prog, phase_col, None);
                    if prog > 0.01 {
                        let angle = -FRAC_PI_2 + prog * std::f32::consts::TAU;
                        let tip = center + Vec2::new(angle.cos(), angle.sin()) * ring_r;
                        ui.painter().circle_filled(
                            tip,
                            ring_thick * 0.72,
                            scale_color_alpha(phase_col, 0.32),
                        );
                        ui.painter()
                            .circle_filled(tip, ring_thick * 0.45, contrast_fg(phase_col));
                    }
                    ui.painter().text(
                        center - Vec2::new(0.0, 5.0 * s),
                        Align2::CENTER_CENTER,
                        self.pomodoro.format_mm_ss(),
                        FontId::monospace(19.5 * s),
                        text_col,
                    );
                    let phase_fg = readable_brand_color_for_bg(phase_col, is_light);
                    ui.painter().text(
                        center + Vec2::new(0.0, 16.0 * s),
                        Align2::CENTER_CENTER,
                        self.pomodoro.phase.label(),
                        ui_bold_font(9.5 * s),
                        phase_fg,
                    );
                },
            );

            ui.add_space(gap);

            ui.allocate_ui_with_layout(
                Vec2::new(deck_w, body_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    ui.spacing_mut().item_spacing.y = 7.0 * s;

                    let phases = [
                        (PomodoroPhase::Focus, "Focus"),
                        (PomodoroPhase::ShortBreak, "Break"),
                        (PomodoroPhase::LongBreak, "Long"),
                    ];
                    let seg_h = 24.0 * s;
                    let (seg_rect, _) =
                        ui.allocate_exact_size(Vec2::new(deck_w, seg_h), Sense::hover());
                    ui.painter().rect_filled(
                        seg_rect,
                        CornerRadius::same(9),
                        surface_tint(is_light, 12),
                    );
                    let seg_w = seg_rect.width() / 3.0;
                    for (idx, (ph, label)) in phases.iter().enumerate() {
                        let r = Rect::from_min_size(
                            Pos2::new(seg_rect.left() + idx as f32 * seg_w, seg_rect.top()),
                            Vec2::new(seg_w, seg_h),
                        )
                        .shrink(2.0 * s);
                        let resp = ui
                            .interact(r, ui.scope_id().with(("pomo_ph", idx)), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        let active = self.pomodoro.phase == *ph;
                        if active {
                            ui.painter()
                                .rect_filled(r, CornerRadius::same(7), phase_col);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::same(7),
                                surface_tint(is_light, 20),
                            );
                        }
                        ui.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            *label,
                            if active {
                                ui_bold_font(9.8 * s)
                            } else {
                                FontId::proportional(9.8 * s)
                            },
                            if active {
                                contrast_fg(phase_col)
                            } else {
                                muted
                            },
                        );
                        if resp.clicked() && !active {
                            self.pomodoro.set_phase(*ph);
                            ui.ctx().request_repaint();
                        }
                    }

                    let cycle_done = (self.pomodoro.completed_focus % 4) as usize;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0 * s;
                        let pip_w = ((deck_w - 76.0 * s) / 4.0).clamp(14.0 * s, 28.0 * s);
                        for i in 0..4 {
                            let (pr, _) =
                                ui.allocate_exact_size(Vec2::new(pip_w, 5.0 * s), Sense::hover());
                            let lit = i < cycle_done;
                            ui.painter().rect_filled(
                                pr,
                                CornerRadius::same(3),
                                if lit {
                                    phase_col
                                } else {
                                    surface_tint(is_light, 18)
                                },
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{} done", self.pomodoro.completed_focus))
                                    .font(FontId::monospace(9.2 * s))
                                    .color(muted),
                            );
                        });
                    });

                    let toggle_lbl = if self.pomodoro.running {
                        "Pause"
                    } else {
                        "Start Focus"
                    };
                    let (cta_rect, cta_resp) =
                        ui.allocate_exact_size(Vec2::new(deck_w, 29.0 * s), Sense::click());
                    let cta_resp = cta_resp.on_hover_cursor(CursorIcon::PointingHand);
                    let cta_fill = if cta_resp.hovered() {
                        Color32::from_rgb(
                            phase_col.r().saturating_add(12),
                            phase_col.g().saturating_add(12),
                            phase_col.b().saturating_add(12),
                        )
                    } else {
                        phase_col
                    };
                    ui.painter()
                        .rect_filled(cta_rect, CornerRadius::same(10), cta_fill);
                    ui.painter().text(
                        cta_rect.center(),
                        Align2::CENTER_CENTER,
                        toggle_lbl,
                        ui_bold_font(11.5 * s),
                        contrast_fg(phase_col),
                    );
                    if cta_resp.clicked() {
                        self.pomodoro.toggle(now);
                        ui.ctx().request_repaint();
                    }

                    let u_gap = 6.0 * s;
                    let u_w = ((deck_w - u_gap * 2.0) / 3.0).max(46.0 * s);
                    let phase_fg = readable_brand_color_for_bg(phase_col, is_light);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = u_gap;
                        if ui
                            .add_sized(
                                [u_w, 24.0 * s],
                                egui::Button::new(
                                    RichText::new("Reset")
                                        .font(FontId::proportional(10.0 * s))
                                        .color(text_col),
                                )
                                .fill(surface_tint(is_light, 18))
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.pomodoro.reset();
                            ui.ctx().request_repaint();
                        }
                        if ui
                            .add_sized(
                                [u_w, 24.0 * s],
                                egui::Button::new(
                                    RichText::new("Skip")
                                        .font(FontId::proportional(10.0 * s))
                                        .color(muted),
                                )
                                .fill(surface_tint(is_light, 14))
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.pomodoro.skip();
                            ui.ctx().request_repaint();
                        }
                        if ui
                            .add_sized(
                                [u_w, 24.0 * s],
                                egui::Button::new(
                                    RichText::new("+1m")
                                        .font(FontId::monospace(9.8 * s))
                                        .strong()
                                        .color(phase_fg),
                                )
                                .fill(scale_color_alpha(phase_col, 0.20))
                                .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_text("Add 1 minute to current session")
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.pomodoro.add_minutes(1);
                            ui.ctx().request_repaint();
                        }
                    });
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
        let play_secs = self.play_elapsed_secs(now);
        let layout = self.config.lyric_layout;

        self.ensure_bold_lyrics_fonts_loaded(ctx);
        self.ensure_lyrics_requested_for_media(ctx);
        self.ensure_cjk_fonts_for_lyrics(ctx);
        self.sync_album_art_texture(ctx);
        let pos_ms = self.current_playback_ms(now);
        let lyric_ms = self.current_lyric_ms(now);
        let Some(track_ref) = self.media.as_ref() else {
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

        let title = track_ref.title.clone();
        let artist = track_ref.artist.clone();
        let duration_ms = track_ref.duration_ms;
        let is_playing = track_ref.is_playing;
        let shuffle = track_ref.shuffle;
        let repeat = track_ref.repeat;
        let track_key = (artist.clone(), title.clone());
        if layout == LyricLayout::VinylDeck && is_playing {
            ctx.request_repaint_after(Duration::from_millis(33));
        }

        let mut new_scroll_focus: Option<(String, String, usize)> = None;
        let mut pending_seek: Option<u64> = None;
        let mut pending_shuffle: Option<bool> = None;
        let mut pending_repeat: Option<RepeatMode> = None;
        let mut retry_lyrics = false;
        let total_w = ui.available_width();
        let body_h = ui.available_height().max(140.0 * s);
        let mut h_cache_opt = self.lyric_height_cache.take();

        let reduced_motion = self.config.reduced_motion;
        let stagger_alpha = |idx: usize| -> f32 {
            if reduced_motion {
                return 1.0;
            }
            let Some(st) = self.expand_entered_at else {
                return 1.0;
            };
            let elapsed_ms = now.saturating_duration_since(st).as_secs_f32() * 1000.0;
            let delay = (idx as f32) * 25.0;
            ((elapsed_ms - delay) / 110.0).clamp(0.15, 1.0)
        };
        let draw_art = |ui: &mut egui::Ui, size: f32, round_px: f32, vinyl: bool| {
            let (base_rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            // Item 18: Album Art Play/Pause Scale (0.88x paused -> 1.0x playing with smooth spring/tint)
            let play_scale_t = ui.ctx().animate_bool_with_time(
                ui.scope_id().with("album_art_play_scale"),
                is_playing,
                if reduced_motion { 0.1 } else { 0.22 },
            );
            let scale_f = if reduced_motion {
                1.0
            } else {
                0.88 + 0.12 * play_scale_t
            };
            let art_rect = Rect::from_center_size(base_rect.center(), base_rect.size() * scale_f);
            let tint_v = (205.0 + 50.0 * play_scale_t).round() as u8;
            let cover_tint = Color32::from_rgba_unmultiplied(tint_v, tint_v, tint_v, 255);
            if vinyl {
                let rot = if is_playing { play_secs * 1.35 } else { 0.35 };
                paint_vinyl_disc(
                    ui.painter(),
                    art_rect,
                    self.album_art_tex.as_ref(),
                    accent,
                    is_light,
                    is_playing,
                    rot,
                    s,
                );
            } else {
                let art_radius = CornerRadius::same(round_px.round() as u8);
                if let Some(tex) = &self.album_art_tex {
                    ui.painter().rect_filled(
                        art_rect.translate(Vec2::new(0.0, 2.5 * s)).expand(1.5 * s),
                        CornerRadius::same((round_px + 2.0 * s).round() as u8),
                        Color32::from_black_alpha(if is_light { 36 } else { 88 }),
                    );
                    if play_scale_t > 0.05 {
                        ui.painter().rect_filled(
                            art_rect.expand(2.5 * s),
                            CornerRadius::same((round_px + 2.0 * s).round() as u8),
                            scale_color_alpha(accent, 0.14 * play_scale_t),
                        );
                    }
                    let shape = RectShape::filled(art_rect, art_radius, cover_tint)
                        .with_texture(
                            tex.id(),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        );
                    ui.painter().add(shape);
                } else {
                    ui.painter()
                        .rect_filled(art_rect, art_radius, surface_tint(is_light, 22));
                    ui.painter().circle_filled(
                        art_rect.center(),
                        size * 0.25 * scale_f,
                        scale_color_alpha(accent, 0.16),
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(
                            art_rect.center(),
                            Vec2::splat((size * 0.28).max(13.0 * s) * scale_f),
                        ),
                        IconKind::MusicNote,
                        accent,
                    );
                }
            }
        };

        let media_cmd_tx = &self.channels.media_cmd_tx;
        let controls_cmd_tx = self.channels.controls_cmd_tx.as_ref();
        let slider_shape = self.config.slider_shape;
        let bg_color = self.config.bg_color;
        let lyrics_data = &self.lyrics;
        let scroll_focus_key = &self.music_scroll_focus_key;
        let show_karaoke = self.config.karaoke_lyrics;
        let karaoke_anim = self.config.karaoke_animation;
        let karaoke_mode = self.config.karaoke_lyric_mode;
        let romaji_lyrics = self.config.romaji_lyrics;
        let translate_lyrics = self.config.translate_lyrics;
        let translate_lang = &self.config.lyric_translate_lang;
        let ctrl_state = &mut self.controls;

        let draw_playbar = |ui: &mut egui::Ui, pending_seek: &mut Option<u64>| {
            if let Some(seek_ms) = render_playbar(
                ui,
                pos_ms,
                duration_ms,
                is_playing,
                anim_time_secs,
                accent,
                text_col,
                muted,
                is_light,
                bg_color,
                s,
                slider_shape,
            ) {
                let _ = media_cmd_tx.send(MediaCommand::SeekMs(seek_ms));
                *pending_seek = Some(seek_ms);
            }
        };

        let draw_transport =
            |ui: &mut egui::Ui,
             compact: bool,
             pending_shuffle: &mut Option<bool>,
             pending_repeat: &mut Option<RepeatMode>| {
                render_music_transport_row(
                    ui,
                    media_cmd_tx,
                    is_playing,
                    shuffle,
                    repeat,
                    accent,
                    text_col,
                    muted,
                    is_light,
                    s,
                    compact,
                    pending_shuffle,
                    pending_repeat,
                );
            };

        let draw_lyrics = |ui: &mut egui::Ui,
                           wrap_w: f32,
                           pane_h: f32,
                           lyric_align: egui::Align,
                           h_cache_opt: &mut Option<LyricHeightCache>,
                           new_scroll_focus: &mut Option<(String, String, usize)>,
                           retry_lyrics: &mut bool| {
            let effective_w = wrap_w.max(52.0);
            let pane_h = pane_h.max(80.0);
            ui.allocate_ui_with_layout(
                Vec2::new(effective_w, pane_h),
                egui::Layout::top_down(lyric_align),
                |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    render_music_lyrics_scroller(
                        ui,
                        lyrics_data,
                        &track_key,
                        effective_w,
                        pane_h,
                        lyric_align,
                        lyric_ms,
                        anim_time_secs,
                        accent,
                        text_col,
                        muted,
                        is_light,
                        show_karaoke,
                        karaoke_anim,
                        karaoke_mode,
                        romaji_lyrics,
                        translate_lyrics,
                        translate_lang,
                        scroll_focus_key,
                        h_cache_opt,
                        new_scroll_focus,
                        retry_lyrics,
                        s,
                    );
                },
            );
        };

        match layout {
            LyricLayout::Default | LyricLayout::Mirrored | LyricLayout::VinylDeck => {
                let col_gap = 12.0 * s;
                let left_frac = match layout {
                    LyricLayout::VinylDeck => 0.48,
                    _ => 0.50,
                };
                let player_w = ((total_w - col_gap) * left_frac).max(146.0 * s);
                let lyrics_w = (total_w - player_w - col_gap).max(120.0 * s);
                let draw_player_col =
                    |ui: &mut egui::Ui,
                     ctrl_state: &mut crate::controls::SystemControlsSnapshot,
                     pending_seek: &mut Option<u64>,
                     pending_shuffle: &mut Option<bool>,
                     pending_repeat: &mut Option<RepeatMode>| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(player_w, body_h),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                ui.set_clip_rect(ui.max_rect());
                                let art_size = (player_w - 26.0 * s).clamp(84.0 * s, 118.0 * s);
                                draw_art(ui, art_size, 13.0 * s, layout == LyricLayout::VinylDeck);
                                ui.add_space(6.0 * s);
                                let title_col = scale_color_alpha(text_col, stagger_alpha(1));
                                render_marquee_text(
                                    ui,
                                    &title,
                                    ui_bold_font(13.2 * s),
                                    title_col,
                                    egui::Align::Center,
                                    anim_time_secs,
                                    reduced_motion,
                                );
                                if !artist.is_empty() {
                                    render_aligned_truncated_text(
                                        ui,
                                        &artist,
                                        FontId::proportional(10.8 * s),
                                        scale_color_alpha(muted, stagger_alpha(2)),
                                        egui::Align::Center,
                                    );
                                }
                                ui.add_space(5.0 * s);
                                ui.multiply_opacity(stagger_alpha(2));
                                draw_playbar(ui, pending_seek);
                                ui.add_space(4.0 * s);
                                ui.multiply_opacity(stagger_alpha(3));
                                draw_transport(ui, false, pending_shuffle, pending_repeat);
                                ui.add_space(4.0 * s);
                                render_music_volume_row(
                                    ui,
                                    ctrl_state,
                                    controls_cmd_tx,
                                    accent,
                                    text_col,
                                    muted,
                                    is_light,
                                    s,
                                );
                            },
                        );
                    };

                ui.horizontal_top(|ui| {
                    if layout == LyricLayout::Mirrored {
                        ui.allocate_ui_with_layout(
                            Vec2::new(lyrics_w, body_h),
                            egui::Layout::top_down(align),
                            |ui| {
                                ui.set_clip_rect(ui.max_rect());
                                draw_lyrics(
                                    ui,
                                    lyrics_w,
                                    body_h,
                                    align,
                                    &mut h_cache_opt,
                                    &mut new_scroll_focus,
                                    &mut retry_lyrics,
                                );
                            },
                        );
                        ui.add_space(col_gap);
                        draw_player_col(
                            ui,
                            ctrl_state,
                            &mut pending_seek,
                            &mut pending_shuffle,
                            &mut pending_repeat,
                        );
                    } else {
                        draw_player_col(
                            ui,
                            ctrl_state,
                            &mut pending_seek,
                            &mut pending_shuffle,
                            &mut pending_repeat,
                        );
                        ui.add_space(col_gap);
                        ui.allocate_ui_with_layout(
                            Vec2::new(lyrics_w, body_h),
                            egui::Layout::top_down(align),
                            |ui| {
                                ui.set_clip_rect(ui.max_rect());
                                draw_lyrics(
                                    ui,
                                    lyrics_w,
                                    body_h,
                                    align,
                                    &mut h_cache_opt,
                                    &mut new_scroll_focus,
                                    &mut retry_lyrics,
                                );
                            },
                        );
                    }
                });
            }
            LyricLayout::CinemaWide => {
                let col_gap = 10.0 * s;
                let left_w = ((total_w - col_gap) * 0.34).max(118.0 * s);
                let right_w = (total_w - left_w - col_gap).max(160.0 * s);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, body_h),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect());
                            let art_sz = (left_w - 8.0 * s).clamp(74.0 * s, 124.0 * s);
                            draw_art(ui, art_sz, 12.0 * s, false);
                            ui.add_space(6.0 * s);
                            render_marquee_text(
                                ui,
                                &title,
                                ui_bold_font(11.8 * s),
                                text_col,
                                egui::Align::Center,
                                anim_time_secs,
                                reduced_motion,
                            );
                            if !artist.is_empty() {
                                render_aligned_truncated_text(
                                    ui,
                                    &artist,
                                    FontId::proportional(9.8 * s),
                                    muted,
                                    egui::Align::Center,
                                );
                            }
                            ui.add_space(5.0 * s);
                            draw_playbar(ui, &mut pending_seek);
                            ui.add_space(5.0 * s);
                            draw_transport(ui, true, &mut pending_shuffle, &mut pending_repeat);
                            ui.add_space(5.0 * s);
                            render_music_volume_row(
                                ui,
                                ctrl_state,
                                controls_cmd_tx,
                                accent,
                                text_col,
                                muted,
                                is_light,
                                s,
                            );
                        },
                    );
                    ui.add_space(col_gap);
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, body_h),
                        egui::Layout::top_down(align),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect());
                            draw_lyrics(
                                ui,
                                right_w,
                                body_h,
                                align,
                                &mut h_cache_opt,
                                &mut new_scroll_focus,
                                &mut retry_lyrics,
                            );
                        },
                    );
                });
            }
            LyricLayout::CompactCard => {
                let col_gap = 12.0 * s;
                let left_w = ((total_w - col_gap) * 0.46).max(144.0 * s);
                let right_w = (total_w - left_w - col_gap).max(130.0 * s);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect());
                            let (hdr_r, _) =
                                ui.allocate_exact_size(Vec2::new(left_w, 56.0 * s), Sense::hover());
                            ui.painter().rect_filled(
                                hdr_r,
                                CornerRadius::same((11.0 * s).round() as u8),
                                surface_tint(is_light, 14),
                            );
                            let mut hdr_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .id_salt("music_compact_hdr")
                                    .max_rect(hdr_r.shrink2(Vec2::new(8.0 * s, 7.0 * s))),
                            );
                            hdr_ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0 * s;
                                draw_art(ui, 40.0 * s, 8.0 * s, false);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0 * s;
                                    render_aligned_truncated_text(
                                        ui,
                                        &title,
                                        ui_bold_font(12.2 * s),
                                        text_col,
                                        egui::Align::Min,
                                    );
                                    if !artist.is_empty() {
                                        render_aligned_truncated_text(
                                            ui,
                                            &artist,
                                            FontId::proportional(10.0 * s),
                                            muted,
                                            egui::Align::Min,
                                        );
                                    }
                                });
                            });

                            ui.add_space(7.0 * s);
                            let deck_h = (body_h - 65.0 * s).max(110.0 * s);
                            let (deck_r, _) =
                                ui.allocate_exact_size(Vec2::new(left_w, deck_h), Sense::hover());
                            ui.painter().rect_filled(
                                deck_r,
                                CornerRadius::same((11.0 * s).round() as u8),
                                surface_tint(is_light, 10),
                            );
                            let mut deck_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .id_salt("music_compact_deck")
                                    .max_rect(deck_r.shrink2(Vec2::new(9.0 * s, 10.0 * s)))
                                    .layout(egui::Layout::top_down(egui::Align::Center)),
                            );
                            draw_playbar(&mut deck_ui, &mut pending_seek);
                            deck_ui.add_space(8.0 * s);
                            draw_transport(
                                &mut deck_ui,
                                true,
                                &mut pending_shuffle,
                                &mut pending_repeat,
                            );
                            deck_ui.add_space(8.0 * s);
                            render_music_volume_row(
                                &mut deck_ui,
                                ctrl_state,
                                controls_cmd_tx,
                                accent,
                                text_col,
                                muted,
                                is_light,
                                s,
                            );
                        },
                    );
                    ui.add_space(col_gap);
                    ui.allocate_ui_with_layout(
                        Vec2::new(right_w, body_h),
                        egui::Layout::top_down(align),
                        |ui| {
                            ui.set_clip_rect(ui.max_rect());
                            draw_lyrics(
                                ui,
                                right_w,
                                body_h,
                                align,
                                &mut h_cache_opt,
                                &mut new_scroll_focus,
                                &mut retry_lyrics,
                            );
                        },
                    );
                });
            }
            LyricLayout::StackedHero => {
                let hero_h = 74.0 * s;
                ui.allocate_ui_with_layout(
                    Vec2::new(total_w, hero_h),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0 * s;
                        draw_art(ui, 66.0 * s, 10.0 * s, false);
                        let info_w = (total_w - 78.0 * s).max(160.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(info_w, hero_h),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.spacing_mut().item_spacing.y = 3.0 * s;
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.set_max_width((info_w * 0.56).max(90.0));
                                        render_aligned_truncated_text(
                                            ui,
                                            &title,
                                            ui_bold_font(12.2 * s),
                                            text_col,
                                            egui::Align::Min,
                                        );
                                        if !artist.is_empty() {
                                            render_aligned_truncated_text(
                                                ui,
                                                &artist,
                                                FontId::proportional(9.8 * s),
                                                muted,
                                                egui::Align::Min,
                                            );
                                        }
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            draw_transport(
                                                ui,
                                                true,
                                                &mut pending_shuffle,
                                                &mut pending_repeat,
                                            );
                                        },
                                    );
                                });
                                draw_playbar(ui, &mut pending_seek);
                            },
                        );
                    },
                );
                ui.add_space(6.0 * s);
                let lyr_h = ui.available_height().max(96.0 * s);
                draw_lyrics(
                    ui,
                    total_w,
                    lyr_h,
                    align,
                    &mut h_cache_opt,
                    &mut new_scroll_focus,
                    &mut retry_lyrics,
                );
            }
            LyricLayout::CenteredStage => {
                ui.vertical_centered(|ui| {
                    draw_art(ui, 42.0 * s, 9.0 * s, false);
                    ui.add_space(3.0 * s);
                    let meta = if artist.is_empty() {
                        title.clone()
                    } else {
                        format!("{title}  —  {artist}")
                    };
                    render_aligned_truncated_text(
                        ui,
                        &meta,
                        ui_bold_font(11.6 * s),
                        text_col,
                        egui::Align::Center,
                    );
                });
                ui.add_space(4.0 * s);
                let footer_h = 56.0 * s;
                let lyr_h = (ui.available_height() - footer_h).max(96.0 * s);
                ui.allocate_ui_with_layout(
                    Vec2::new(total_w, lyr_h),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        ui.set_clip_rect(ui.max_rect());
                        draw_lyrics(
                            ui,
                            total_w,
                            lyr_h,
                            egui::Align::Center,
                            &mut h_cache_opt,
                            &mut new_scroll_focus,
                            &mut retry_lyrics,
                        );
                    },
                );
                ui.add_space(4.0 * s);
                draw_playbar(ui, &mut pending_seek);
                ui.add_space(3.0 * s);
                draw_transport(ui, true, &mut pending_shuffle, &mut pending_repeat);
            }
            LyricLayout::MinimalFocus => {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((total_w * 0.56).max(110.0));
                        render_aligned_truncated_text(
                            ui,
                            &title,
                            ui_bold_font(12.0 * s),
                            text_col,
                            egui::Align::Min,
                        );
                        if !artist.is_empty() {
                            render_aligned_truncated_text(
                                ui,
                                &artist,
                                FontId::proportional(9.8 * s),
                                muted,
                                egui::Align::Min,
                            );
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        draw_transport(ui, true, &mut pending_shuffle, &mut pending_repeat);
                    });
                });
                ui.add_space(3.0 * s);
                draw_playbar(ui, &mut pending_seek);
                ui.add_space(5.0 * s);
                let lyr_h = ui.available_height().max(96.0 * s);
                draw_lyrics(
                    ui,
                    total_w,
                    lyr_h,
                    align,
                    &mut h_cache_opt,
                    &mut new_scroll_focus,
                    &mut retry_lyrics,
                );
            }
        }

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

        let total = self.todos.items.len();
        let pending = self.todos.pending_count();
        let done = total.saturating_sub(pending);

        let mut add_task_req = false;
        let mut clear_done_req = false;
        let mut manage_req = false;
        let mut toggle_id = None;
        let mut remove_id = None;
        let mut dirty = false;

        let avail = ui.available_size();
        let gap = 10.0 * s;
        let left_w = ((avail.x - gap) * 0.42).clamp(168.0 * s, 206.0 * s);
        let right_w = (avail.x - left_w - gap).max(150.0 * s);
        let panel_h = avail.y.max(120.0 * s);
        let card_rad = CornerRadius::same((11.0 * s).round() as u8);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            let (left_rect, _) = ui.allocate_exact_size(Vec2::new(left_w, panel_h), Sense::hover());
            ui.painter()
                .rect_filled(left_rect, card_rad, surface_tint(is_light, 11));
            let mut l_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("todo_left_panel")
                    .max_rect(left_rect.shrink2(Vec2::new(10.0 * s, 9.0 * s)))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            l_ui.spacing_mut().button_padding = Vec2::new(5.0 * s, 3.0 * s);
            l_ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let inner_lw = l_ui.available_width();

            l_ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0 * s;
                let ring_sz = 36.0 * s;
                let (ring_r, _) = ui.allocate_exact_size(Vec2::splat(ring_sz), Sense::hover());
                let frac = if total == 0 {
                    0.0
                } else {
                    done as f32 / total as f32
                };
                Self::paint_donut(ui, ring_r.center(), 14.5 * s, 3.2 * s, frac, accent, None);
                let pct = (frac * 100.0).round() as u8;
                ui.painter().text(
                    ring_r.center(),
                    Align2::CENTER_CENTER,
                    format!("{pct}%"),
                    FontId::monospace(8.6 * s),
                    text_col,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0 * s;
                    ui.label(
                        RichText::new(if pending == 0 && total > 0 {
                            "All done".to_owned()
                        } else {
                            format!("{pending} left")
                        })
                        .font(ui_bold_font(12.2 * s))
                        .color(text_col),
                    );
                    ui.label(
                        RichText::new(format!("{done}/{total} done"))
                            .font(FontId::monospace(9.5 * s))
                            .color(muted),
                    );
                });
            });

            l_ui.add_space(7.0 * s);
            l_ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0 * s;
                let btn_w = 24.0 * s;
                let input_w = (inner_lw - btn_w - 4.0 * s).max(76.0);
                let te_resp = ui.add(
                    egui::TextEdit::singleline(&mut self.new_todo_input)
                        .desired_width(input_w)
                        .hint_text("Add task..."),
                );
                if (te_resp.lost_focus() || te_resp.has_focus())
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !self.new_todo_input.trim().is_empty()
                {
                    add_task_req = true;
                }
                let can_add = !self.new_todo_input.trim().is_empty();
                if ui
                    .add_enabled(
                        can_add,
                        egui::Button::new(
                            RichText::new("+")
                                .font(ui_bold_font(12.0 * s))
                                .color(if can_add { contrast_fg(accent) } else { muted }),
                        )
                        .min_size(Vec2::new(btn_w, 22.0 * s))
                        .fill(if can_add {
                            accent
                        } else {
                            surface_tint(is_light, 14)
                        })
                        .corner_radius(CornerRadius::same(7)),
                    )
                    .on_hover_cursor(if can_add {
                        CursorIcon::PointingHand
                    } else {
                        CursorIcon::Default
                    })
                    .on_hover_text("Add task")
                    .clicked()
                {
                    add_task_req = true;
                }
            });

            l_ui.add_space(6.0 * s);
            let f_gap = 4.0 * s;
            let f_w = ((inner_lw - f_gap * 2.0) / 3.0).max(36.0 * s);
            l_ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = f_gap;
                for (flt, label) in [
                    (TodoFilter::All, "All"),
                    (TodoFilter::Active, "Active"),
                    (TodoFilter::Done, "Done"),
                ] {
                    let active = self.todo_filter == flt;
                    let fill = if active {
                        scale_color_alpha(accent, 0.22)
                    } else {
                        surface_tint(is_light, 14)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(label)
                                    .font(FontId::proportional(9.4 * s))
                                    .color(if active {
                                        readable_brand_color_for_bg(accent, is_light)
                                    } else {
                                        muted
                                    }),
                            )
                            .fill(fill)
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(f_w, 21.0 * s)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.todo_filter = flt;
                    }
                }
            });

            l_ui.add_space(6.0 * s);
            let b2_w = ((inner_lw - 5.0 * s) * 0.5).max(50.0 * s);
            l_ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0 * s;
                if ui
                    .add_enabled(
                        done > 0,
                        egui::Button::new(
                            RichText::new("Clear done")
                                .font(FontId::proportional(9.4 * s))
                                .color(if done > 0 { text_col } else { muted }),
                        )
                        .min_size(Vec2::new(b2_w, 22.0 * s))
                        .fill(surface_tint(is_light, 14))
                        .corner_radius(CornerRadius::same(7)),
                    )
                    .on_hover_cursor(if done > 0 {
                        CursorIcon::PointingHand
                    } else {
                        CursorIcon::Default
                    })
                    .clicked()
                {
                    clear_done_req = true;
                }
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Settings")
                                .font(FontId::proportional(9.5 * s))
                                .strong()
                                .color(contrast_fg(accent)),
                        )
                        .min_size(Vec2::new(b2_w, 22.0 * s))
                        .fill(accent)
                        .corner_radius(CornerRadius::same(7)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    manage_req = true;
                }
            });

            ui.add_space(gap);

            let (right_rect, _) =
                ui.allocate_exact_size(Vec2::new(right_w, panel_h), Sense::hover());
            ui.painter()
                .rect_filled(right_rect, card_rad, surface_tint(is_light, 8));
            let mut r_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("todo_right_deck")
                    .max_rect(right_rect.shrink2(Vec2::new(8.0 * s, 8.0 * s)))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );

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

            let list_h = r_ui.available_height().max(76.0 * s);
            egui::ScrollArea::vertical()
                .id_salt("todo_items_scroll")
                .max_height(list_h)
                .auto_shrink([false, false])
                .show(&mut r_ui, |ui| {
                    if filtered.is_empty() {
                        let msg = if self.todos.items.is_empty() {
                            "No tasks yet"
                        } else {
                            "No matching tasks"
                        };
                        let sub = if self.todos.items.is_empty() {
                            "Type in Quick add on the left to create a task"
                        } else {
                            "Switch filter or add a new task"
                        };
                        egui::Frame::new()
                            .fill(surface_tint(is_light, 8))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(egui::Margin::symmetric(12, 22))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical_centered(|ui| {
                                    let (ic_r, _) = ui
                                        .allocate_exact_size(Vec2::splat(22.0 * s), Sense::hover());
                                    paint_icon(ui.painter(), ic_r, IconKind::TodoCheck, muted);
                                    ui.add_space(4.0 * s);
                                    ui.label(
                                        RichText::new(msg)
                                            .font(ui_bold_font(11.2 * s))
                                            .color(text_col),
                                    );
                                    ui.label(
                                        RichText::new(sub)
                                            .font(FontId::proportional(9.5 * s))
                                            .color(muted),
                                    );
                                });
                            });
                        return;
                    }

                    let row_w = ui.available_width().max(110.0 * s);
                    for (row_idx, item) in filtered.iter().enumerate() {
                        let row_h = 28.0 * s;
                        let (card_rect, row_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                        let hovered = row_resp.hovered();
                        let row_cr = CornerRadius::same(8);
                        let row_bg = if item.done {
                            surface_tint(is_light, if hovered { 14 } else { 8 })
                        } else {
                            surface_tint(is_light, if hovered { 22 } else { 14 })
                        };
                        ui.painter().rect_filled(card_rect, row_cr, row_bg);

                        let chk_rect = Rect::from_center_size(
                            Pos2::new(card_rect.left() + 14.0 * s, card_rect.center().y),
                            Vec2::splat(14.0 * s),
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
                            p.circle_filled(chk_rect.center(), 6.5 * s, accent);
                            let c = chk_rect.center();
                            let st = Stroke::new(1.5, contrast_fg(accent));
                            p.line_segment(
                                [
                                    Pos2::new(c.x - 2.8 * s, c.y + 0.3 * s),
                                    Pos2::new(c.x - 0.5 * s, c.y + 2.5 * s),
                                ],
                                st,
                            );
                            p.line_segment(
                                [
                                    Pos2::new(c.x - 0.5 * s, c.y + 2.5 * s),
                                    Pos2::new(c.x + 3.2 * s, c.y - 2.2 * s),
                                ],
                                st,
                            );
                        } else {
                            let fill_col = if hovered || chk_resp.hovered() {
                                Color32::from_rgba_unmultiplied(
                                    accent.r(),
                                    accent.g(),
                                    accent.b(),
                                    56,
                                )
                            } else {
                                surface_tint(is_light, 26)
                            };
                            p.circle_filled(chk_rect.center(), 6.5 * s, fill_col);
                        }

                        let del_rect = Rect::from_center_size(
                            Pos2::new(card_rect.right() - 14.0 * s, card_rect.center().y),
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
                        if del_resp.hovered() {
                            ui.painter().circle_filled(
                                del_rect.center(),
                                8.0 * s,
                                Color32::from_rgba_unmultiplied(210, 64, 72, 48),
                            );
                        }
                        paint_icon(
                            ui.painter(),
                            del_rect.shrink(4.0 * s),
                            IconKind::Close,
                            if del_resp.hovered() {
                                Color32::from_rgb(240, 128, 130)
                            } else {
                                muted
                            },
                        );

                        let text_left = chk_rect.right() + 8.0 * s;
                        let text_right = (del_rect.left() - 6.0 * s).max(text_left + 16.0);
                        let text_w = text_right - text_left;
                        let font = FontId::proportional(11.0 * s);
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
                        ui.add_space(4.0 * s);
                    }
                });
        });

        if add_task_req {
            let text = self.new_todo_input.trim().to_owned();
            if self.todos.add(&text).is_some() {
                self.new_todo_input.clear();
                dirty = true;
            }
        }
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

        let cal_configured = !self.config.google_calendar_ics_url.trim().is_empty()
            || !self.config.google_oauth_refresh_token.trim().is_empty();

        let avail_w = ui.available_width().max(260.0 * s);
        let avail_h = ui.available_height().max(122.0 * s);
        let gap = 10.0 * s;
        let cal_w = (avail_w * 0.45).clamp(162.0 * s, 198.0 * s);
        let right_w = (avail_w - cal_w - gap).max(140.0 * s);
        let card_bg = surface_tint(is_light, 10);
        let card_rad = CornerRadius::same((12.0 * s).round() as u8);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // Left column: tactile matte month matrix.
            let (cal_rect, _) = ui.allocate_exact_size(Vec2::new(cal_w, avail_h), Sense::hover());
            ui.painter().rect_filled(cal_rect, card_rad, card_bg);
            let cal_inner = cal_rect.shrink2(Vec2::new(9.0 * s, 7.0 * s));

            let nav_h = 20.0 * s;
            let prev_rect = Rect::from_min_size(cal_inner.min, Vec2::new(20.0 * s, nav_h));
            let next_rect = Rect::from_min_size(
                Pos2::new(cal_inner.right() - 20.0 * s, cal_inner.top()),
                Vec2::new(20.0 * s, nav_h),
            );
            let prev_resp = ui
                .interact(prev_rect, ui.scope_id().with("cal_prev"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let next_resp = ui
                .interact(next_rect, ui.scope_id().with("cal_next"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if prev_resp.hovered() {
                ui.painter()
                    .circle_filled(prev_rect.center(), 9.0 * s, surface_tint(is_light, 18));
            }
            if next_resp.hovered() {
                ui.painter()
                    .circle_filled(next_rect.center(), 9.0 * s, surface_tint(is_light, 18));
            }
            paint_icon(
                ui.painter(),
                prev_rect.shrink(4.0 * s),
                IconKind::ChevronLeft,
                if prev_resp.hovered() { text_col } else { muted },
            );
            paint_icon(
                ui.painter(),
                next_rect.shrink(4.0 * s),
                IconKind::ChevronRight,
                if next_resp.hovered() { text_col } else { muted },
            );

            let off_today = vy != today.year()
                || vm != today.month()
                || self.calendar_selected_day.is_some();
            let month_title = format!("{} {}", month_short_name(vm), vy);
            let title_rect = Rect::from_min_max(
                Pos2::new(prev_rect.right(), cal_inner.top()),
                Pos2::new(next_rect.left(), cal_inner.top() + nav_h),
            );
            let title_resp = ui
                .interact(title_rect, ui.scope_id().with("cal_today"), Sense::click())
                .on_hover_text(if off_today {
                    "Return to today"
                } else {
                    "Select today"
                })
                .on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().text(
                title_rect.center(),
                Align2::CENTER_CENTER,
                month_title,
                ui_bold_font(10.5 * s),
                if title_resp.hovered() { accent } else { text_col },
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

            let wk_top = cal_inner.top() + nav_h + 4.0 * s;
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
            let row_h = ((cal_inner.bottom() - grid_top) / 6.0).clamp(12.0 * s, 21.0 * s);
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
                let pill_sz =
                    Vec2::new((cell_w - 2.0 * s).max(11.0), (row_h - 1.5 * s).max(11.0));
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
                let r_cr = CornerRadius::same(7);
                if is_selected {
                    ui.painter().rect_filled(pill_rect, r_cr, accent);
                } else if is_today {
                    ui.painter().rect_filled(
                        pill_rect,
                        r_cr,
                        scale_color_alpha(accent, 0.22),
                    );
                } else if d_resp.hovered() {
                    ui.painter()
                        .rect_filled(pill_rect, r_cr, surface_tint(is_light, 20));
                }
                let sel_fg = contrast_fg(accent);
                let has_dot = event_days.contains(&day);
                let digit_offset = if has_dot { 1.5 * s } else { 0.4 * s };
                ui.painter().text(
                    pill_rect.center() - Vec2::new(0.0, digit_offset),
                    Align2::CENTER_CENTER,
                    day.to_string(),
                    FontId::monospace(8.5 * s),
                    if is_selected {
                        sel_fg
                    } else if is_today {
                        readable_brand_color_for_bg(accent, is_light)
                    } else {
                        text_col
                    },
                );
                if has_dot {
                    ui.painter().circle_filled(
                        Pos2::new(pill_rect.center().x, pill_rect.bottom() - 2.6 * s),
                        1.45 * s,
                        if is_selected {
                            sel_fg
                        } else {
                            readable_brand_color_for_bg(accent, is_light)
                        },
                    );
                }
                if d_resp.clicked() {
                    let target = (vy, vm, day);
                    self.calendar_selected_day = if is_selected { None } else { Some(target) };
                }
            }

            // Right column: schedule timetable + sync control.
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, avail_h),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    ui.horizontal(|ui| {
                        let right_title = if let Some((sy, sm, sd)) = self.calendar_selected_day {
                            if sy == today.year() && sm == today.month() && sd == today.day() {
                                format!("Today · {} {sd}", month_short_name(sm))
                            } else {
                                format!("{} {sd}", month_short_name(sm))
                            }
                        } else {
                            "Upcoming".to_owned()
                        };
                        ui.label(
                            RichText::new(right_title)
                                .font(ui_bold_font(11.0 * s))
                                .color(text_col),
                        );
                        if cal_configured {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    IconKind::Refresh,
                                    Vec2::splat(22.0 * s),
                                    11.5 * s,
                                    text_col,
                                    surface_tint(is_light, 16),
                                    CornerRadius::same(7),
                                )
                                .on_hover_text("Sync calendar")
                                .clicked()
                                {
                                    let _ = self
                                        .channels
                                        .calendar_cmd_tx
                                        .send(CalendarCommand::Refresh);
                                }
                            });
                        }
                    });
                    ui.add_space(5.0 * s);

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
                                .take(6)
                                .collect()
                        } else {
                            upcoming_events(&self.calendar_events, now_utc, 5)
                        };

                    if !cal_configured && shown_events.is_empty() {
                        let (empty_r, _) = ui.allocate_exact_size(
                            Vec2::new(right_w, (avail_h - 32.0 * s).max(74.0 * s)),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            empty_r,
                            CornerRadius::same(10),
                            surface_tint(is_light, 10),
                        );
                        let mut e_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt("calendar_empty_prompt")
                                .max_rect(empty_r.shrink(10.0 * s)),
                        );
                        e_ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0 * s;
                            ui.label(
                                RichText::new("No calendar connected")
                                    .font(ui_bold_font(10.5 * s))
                                    .color(text_col),
                            );
                            render_aligned_wrapped_text(
                                ui,
                                "Connect Google Calendar or a private .ics feed to track upcoming events here.",
                                FontId::proportional(9.5 * s),
                                muted,
                                (empty_r.width() - 20.0 * s).max(80.0),
                                egui::Align::Min,
                            );
                            ui.add_space(2.0 * s);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Connect Calendar")
                                            .size(9.8 * s)
                                            .strong()
                                            .color(contrast_fg(accent)),
                                    )
                                    .min_size(Vec2::new(112.0 * s, 23.0 * s))
                                    .fill(accent)
                                    .corner_radius(CornerRadius::same(8)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                self.open_settings(SettingsTab::Calendar, ui.ctx());
                            }
                        });
                    } else if shown_events.is_empty() {
                        ui.add_space(8.0 * s);
                        ui.label(
                            RichText::new(if self.calendar_selected_day.is_some() {
                                "No events on this day"
                            } else {
                                "Clear schedule ahead"
                            })
                            .font(FontId::proportional(10.5 * s))
                            .color(muted),
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("calendar_agenda_scroll")
                            .max_height((avail_h - 30.0 * s).max(40.0))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0 * s;
                                for ev in shown_events {
                                    let row_w = ui.available_width();
                                    let (rr, _) = ui.allocate_exact_size(
                                        Vec2::new(row_w, 26.0 * s),
                                        Sense::hover(),
                                    );
                                    let soon = ev.start_utc >= now_utc - 60
                                        && ev.start_utc <= now_utc + 1800;
                                    ui.painter().rect_filled(
                                        rr,
                                        CornerRadius::same(8),
                                        if soon {
                                            scale_color_alpha(accent, 0.14)
                                        } else {
                                            surface_tint(is_light, 10)
                                        },
                                    );
                                    let time_txt = format_local_time(ev.start_utc);
                                    let time_w = 38.0 * s;
                                    let cd_txt = format_countdown(ev.start_utc, ev.end_utc, now_utc);
                                    let cd_w = 46.0 * s;
                                    let soon_fg = readable_brand_color_for_bg(accent, is_light);
                                    ui.painter().text(
                                        Pos2::new(rr.left() + 8.0 * s, rr.center().y),
                                        Align2::LEFT_CENTER,
                                        time_txt,
                                        FontId::monospace(9.0 * s),
                                        if soon { soon_fg } else { text_col },
                                    );
                                    let sum_max = (rr.width() - time_w - cd_w - 14.0 * s).max(40.0);
                                    let sum_font = FontId::proportional(10.2 * s);
                                    let shown_sum = truncate_with_ellipsis(&ev.summary, |t| {
                                        ui.painter()
                                            .layout_no_wrap(
                                                t.to_owned(),
                                                sum_font.clone(),
                                                text_col,
                                            )
                                            .size()
                                            .x
                                            <= sum_max
                                    });
                                    ui.painter().text(
                                        Pos2::new(rr.left() + 8.0 * s + time_w, rr.center().y),
                                        Align2::LEFT_CENTER,
                                        shown_sum,
                                        sum_font,
                                        text_col,
                                    );
                                    let cd_box = Rect::from_min_max(
                                        Pos2::new(rr.right() - cd_w - 6.0 * s, rr.top() + 4.0 * s),
                                        Pos2::new(rr.right() - 6.0 * s, rr.bottom() - 4.0 * s),
                                    );
                                    ui.painter().rect_filled(
                                        cd_box,
                                        CornerRadius::same(6),
                                        if soon {
                                            scale_color_alpha(accent, 0.22)
                                        } else {
                                            surface_tint(is_light, 16)
                                        },
                                    );
                                    ui.painter().text(
                                        cd_box.center(),
                                        Align2::CENTER_CENTER,
                                        cd_txt,
                                        FontId::monospace(8.6 * s),
                                        if soon { soon_fg } else { muted },
                                    );
                                }
                            });
                    }
                },
            );
        });
    }
}

fn clock_display_parts(config: &Config) -> (String, Option<String>) {
    let (time_str, _, tz_opt) = clock_display_parts_with_date(config);
    (time_str, tz_opt)
}

fn clock_display_parts_with_date(config: &Config) -> (String, String, Option<String>) {
    let (time_str, date_str, tz_label) = format_clock_with_date(
        chrono::Utc::now(),
        &config.clock_timezone,
        config.clock_24h,
        config.clock_show_seconds,
    );
    let show_tz = !config.clock_timezone.eq_ignore_ascii_case("local") && !tz_label.is_empty();
    (time_str, date_str, show_tz.then_some(tz_label))
}

fn paint_expanded_header_clock(
    painter: &egui::Painter,
    hdr_rect: Rect,
    time_str: &str,
    date_str: &str,
    text_col: Color32,
    muted: Color32,
    scale: f32,
) {
    let mut job = LayoutJob::default();
    job.append(
        time_str,
        0.0,
        TextFormat {
            font_id: ui_bold_font(10.0 * scale),
            color: text_col,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    job.append(
        &format!("  {date_str}"),
        0.0,
        TextFormat {
            font_id: FontId::proportional(8.8 * scale),
            color: muted,
            valign: egui::Align::Center,
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let max_w = (hdr_rect.width() * 0.5 - 52.0 * scale).max(70.0 * scale);
    if galley.size().x <= max_w {
        painter.galley(
            Pos2::new(
                hdr_rect.left() + 2.0 * scale,
                hdr_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            Color32::TRANSPARENT,
        );
    }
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
    mascot_gap: f32,
) -> f32 {
    let lead_and_gap = if with_mascot {
        (20.0 + mascot_gap.max(0.0)) * scale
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
    }
    .filter(|r| !r.trim().eq_ignore_ascii_case(primary.trim()));
    let secondary_trans = if !translate_primary && show_translate {
        translation
    } else {
        None
    }
    .filter(|t| !t.trim().eq_ignore_ascii_case(primary.trim()));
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

#[allow(clippy::too_many_arguments)]
fn paint_vinyl_disc(
    painter: &egui::Painter,
    rect: Rect,
    tex: Option<&TextureHandle>,
    accent: Color32,
    is_light: bool,
    is_playing: bool,
    rot_rad: f32,
    s: f32,
) {
    let center = rect.center();
    let r = (rect.width().min(rect.height()) * 0.48).max(16.0);
    if is_playing {
        painter.circle_filled(center, r + 3.0 * s, scale_color_alpha(accent, 0.16));
    }
    painter.circle_filled(
        center + Vec2::new(0.0, 2.0 * s),
        r,
        Color32::from_black_alpha(if is_light { 44 } else { 96 }),
    );
    painter.circle_filled(center, r, Color32::from_rgb(18, 20, 26));
    for frac in [0.88, 0.78, 0.68] {
        painter.circle_stroke(
            center,
            r * frac,
            Stroke::new(0.9, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
        );
    }
    // Rotating sheen spoke gives clear motion feedback even if the track lacks cover art.
    for offset in [0.0f32, std::f32::consts::PI] {
        let a = rot_rad + offset;
        let p0 = center + Vec2::new(a.cos(), a.sin()) * (r * 0.62);
        let p1 = center + Vec2::new(a.cos(), a.sin()) * (r * 0.92);
        painter.line_segment(
            [p0, p1],
            Stroke::new(2.2 * s, Color32::from_rgba_unmultiplied(255, 255, 255, 34)),
        );
    }

    let label_r = r * 0.56;
    if let Some(tex) = tex {
        use egui::epaint::{Mesh, Vertex};
        let mut mesh = Mesh::with_texture(tex.id());
        let steps = 32usize;
        mesh.vertices.push(Vertex {
            pos: center,
            uv: Pos2::new(0.5, 0.5),
            color: Color32::WHITE,
        });
        for i in 0..=steps {
            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
            let uv_a = a - rot_rad;
            mesh.vertices.push(Vertex {
                pos: center + Vec2::new(a.cos(), a.sin()) * label_r,
                uv: Pos2::new(0.5 + 0.5 * uv_a.cos(), 0.5 + 0.5 * uv_a.sin()),
                color: Color32::WHITE,
            });
        }
        for i in 1..=steps {
            mesh.add_triangle(0, i as u32, (i + 1) as u32);
        }
        painter.add(Shape::mesh(mesh));
    } else {
        painter.circle_filled(center, label_r, accent);
    }
    painter.circle_filled(
        center,
        (r * 0.14).max(3.5 * s),
        Color32::from_rgb(18, 20, 26),
    );
    painter.circle_filled(
        center,
        (r * 0.06).max(1.6 * s),
        Color32::from_rgba_unmultiplied(255, 255, 255, 90),
    );
}

#[allow(clippy::too_many_arguments)]
fn render_music_transport_row(
    ui: &mut egui::Ui,
    media_cmd_tx: &std::sync::mpsc::Sender<MediaCommand>,
    is_playing: bool,
    shuffle: bool,
    repeat: RepeatMode,
    accent: Color32,
    text_col: Color32,
    muted: Color32,
    is_light: bool,
    s: f32,
    compact: bool,
    pending_shuffle: &mut Option<bool>,
    pending_repeat: &mut Option<RepeatMode>,
) {
    let row_w = ui.available_width();
    let btn_sz = if compact {
        Vec2::splat(22.0 * s)
    } else {
        Vec2::splat(25.0 * s)
    };
    let play_sz = if compact {
        Vec2::splat(25.0 * s)
    } else {
        Vec2::splat(29.0 * s)
    };
    let gap = if compact { 3.5 * s } else { 5.0 * s };
    let controls_w = btn_sz.x * 4.0 + play_sz.x + gap * 4.0;
    let side = ((row_w - controls_w) * 0.5).max(0.0);
    let ico_sz = if compact { 12.0 * s } else { 14.0 * s };
    let play_ico = if compact { 13.5 * s } else { 15.5 * s };
    let btn_rad = CornerRadius::same((9.0 * s).round() as u8);

    ui.allocate_ui_with_layout(
        Vec2::new(row_w, play_sz.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(side);

            let shuf_col = if shuffle { accent } else { muted };
            let shuf_bg = if shuffle {
                scale_color_alpha(accent, 0.18)
            } else {
                Color32::TRANSPARENT
            };
            if icon_button(
                ui,
                IconKind::Shuffle,
                btn_sz,
                ico_sz,
                shuf_col,
                shuf_bg,
                btn_rad,
            )
            .on_hover_text("Shuffle")
            .clicked()
            {
                let next_shuf = !shuffle;
                let _ = media_cmd_tx.send(MediaCommand::SetShuffle(next_shuf));
                *pending_shuffle = Some(next_shuf);
            }

            ui.add_space(gap);
            if icon_button(
                ui,
                IconKind::Previous,
                btn_sz,
                ico_sz,
                text_col,
                surface_tint(is_light, 10),
                btn_rad,
            )
            .on_hover_text("Previous")
            .clicked()
            {
                let _ = media_cmd_tx.send(MediaCommand::Previous);
            }

            ui.add_space(gap);
            let play_kind = if is_playing {
                IconKind::Pause
            } else {
                IconKind::Play
            };
            let (play_fg, play_bg) = if is_playing {
                (contrast_fg(accent), accent)
            } else {
                (text_col, surface_tint(is_light, 28))
            };
            if icon_button(
                ui,
                play_kind,
                play_sz,
                play_ico,
                play_fg,
                play_bg,
                CornerRadius::same((play_sz.y * 0.5).round() as u8),
            )
            .on_hover_text("Play / Pause")
            .clicked()
            {
                let _ = media_cmd_tx.send(MediaCommand::TogglePlayPause);
            }

            ui.add_space(gap);
            if icon_button(
                ui,
                IconKind::Next,
                btn_sz,
                ico_sz,
                text_col,
                surface_tint(is_light, 10),
                btn_rad,
            )
            .on_hover_text("Next")
            .clicked()
            {
                let _ = media_cmd_tx.send(MediaCommand::Next);
            }

            ui.add_space(gap);
            let (rep_kind, rep_col, rep_bg) = match repeat {
                RepeatMode::Off => (IconKind::Repeat, muted, Color32::TRANSPARENT),
                RepeatMode::All => (IconKind::Repeat, accent, scale_color_alpha(accent, 0.18)),
                RepeatMode::One => (IconKind::RepeatOne, accent, scale_color_alpha(accent, 0.22)),
            };
            if icon_button(ui, rep_kind, btn_sz, ico_sz, rep_col, rep_bg, btn_rad)
                .on_hover_text("Repeat (Off / All / One)")
                .clicked()
            {
                let next_rep = repeat.next();
                let _ = media_cmd_tx.send(MediaCommand::SetRepeat(next_rep));
                *pending_repeat = Some(next_rep);
            }
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn render_music_volume_row(
    ui: &mut egui::Ui,
    controls: &mut crate::controls::SystemControlsSnapshot,
    controls_cmd_tx: Option<&std::sync::mpsc::Sender<ControlsCommand>>,
    accent: Color32,
    text_col: Color32,
    muted: Color32,
    is_light: bool,
    s: f32,
) {
    let volume = controls.volume_pct;
    let muted_vol = controls.muted;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0 * s;
        let step_w = 24.0 * s;
        let btn_h = 22.0 * s;
        let mid_w = (ui.available_width() - step_w * 2.0 - 8.0 * s).max(52.0 * s);
        let rad = CornerRadius::same((8.0 * s).round() as u8);
        if ui
            .add_sized(
                [step_w, btn_h],
                egui::Button::new(RichText::new("-").size(11.0 * s).strong().color(text_col))
                    .fill(surface_tint(is_light, 16))
                    .corner_radius(rad),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            let next = volume.saturating_sub(5);
            controls.volume_pct = next;
            if let Some(tx) = controls_cmd_tx {
                let _ = tx.send(ControlsCommand::SetVolume(next));
            }
        }

        let (vol_rect, vol_resp) =
            ui.allocate_exact_size(Vec2::new(mid_w, btn_h), Sense::click_and_drag());
        let vol_resp = vol_resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Click to mute / drag to adjust volume");
        if vol_resp.dragged()
            && let Some(pos) = vol_resp.interact_pointer_pos()
        {
            let f = ((pos.x - vol_rect.left()) / vol_rect.width().max(1.0)).clamp(0.0, 1.0);
            let next = (f * 100.0).round() as u8;
            if next != volume {
                controls.volume_pct = next;
                if let Some(tx) = controls_cmd_tx {
                    let _ = tx.send(ControlsCommand::SetVolume(next));
                }
            }
        } else if vol_resp.clicked()
            && let Some(tx) = controls_cmd_tx
        {
            let _ = tx.send(ControlsCommand::ToggleMute);
        }

        let base_fill = surface_tint(is_light, if vol_resp.hovered() { 22 } else { 15 });
        ui.painter().rect_filled(vol_rect, rad, base_fill);
        let vol_frac = if muted_vol {
            0.0
        } else {
            (f32::from(volume) / 100.0).clamp(0.0, 1.0)
        };
        if vol_frac > 0.01 {
            let fill_r = Rect::from_min_max(
                vol_rect.min,
                Pos2::new(
                    vol_rect.left() + vol_rect.width() * vol_frac,
                    vol_rect.bottom(),
                ),
            );
            ui.painter().with_clip_rect(vol_rect).rect_filled(
                fill_r,
                rad,
                scale_color_alpha(accent, if vol_resp.hovered() { 0.44 } else { 0.32 }),
            );
        }
        let label = if muted_vol {
            "Muted".to_owned()
        } else {
            format!("Vol {volume}%")
        };
        ui.painter().text(
            vol_rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::monospace(9.8 * s),
            if muted_vol { muted } else { text_col },
        );

        if ui
            .add_sized(
                [step_w, btn_h],
                egui::Button::new(RichText::new("+").size(11.0 * s).strong().color(text_col))
                    .fill(surface_tint(is_light, 16))
                    .corner_radius(rad),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            let next = (volume + 5).min(100);
            controls.volume_pct = next;
            if let Some(tx) = controls_cmd_tx {
                let _ = tx.send(ControlsCommand::SetVolume(next));
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_music_lyrics_scroller(
    ui: &mut egui::Ui,
    lyrics: &LyricsData,
    track_key: &(String, String),
    wrap_w: f32,
    body_h: f32,
    align: egui::Align,
    lyric_ms: u64,
    anim_time_secs: f32,
    accent: Color32,
    text_col: Color32,
    muted: Color32,
    is_light: bool,
    karaoke_lyrics: bool,
    karaoke_animation: KaraokeAnimation,
    karaoke_lyric_mode: KaraokeLyricMode,
    romaji_lyrics: bool,
    translate_lyrics: bool,
    lyric_translate_lang: &str,
    music_scroll_focus_key: &Option<(String, String, usize)>,
    h_cache_opt: &mut Option<LyricHeightCache>,
    new_scroll_focus: &mut Option<(String, String, usize)>,
    retry_lyrics: &mut bool,
    s: f32,
) {
    let wrap_w = wrap_w.max(60.0);
    let pane_h = body_h.max(80.0);
    egui::ScrollArea::vertical()
        .id_salt("music_lyrics_scroll")
        .max_height(pane_h)
        .min_scrolled_height(pane_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_min_width(wrap_w);
            ui.set_min_height(pane_h);
            ui.with_layout(egui::Layout::top_down(align), |ui| match lyrics {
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
                        *retry_lyrics = true;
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
                    let active = active_karaoke(lyrics, lyric_ms);
                    let curr_idx = active.as_ref().map(|k| k.line_index);
                    let active_prog = active.as_ref().map(|k| k.progress).unwrap_or(0.0);
                    let dim_white = Color32::from_rgba_unmultiplied(
                        text_col.r(),
                        text_col.g(),
                        text_col.b(),
                        if is_light { 132 } else { 112 },
                    );
                    let lit_romaji = readable_brand_color_for_bg(accent, is_light);
                    let dim_romaji = scale_color_alpha(lit_romaji, 0.56);
                    let orig_prog = if karaoke_lyrics { active_prog } else { 1.0 };
                    let karaoke_style = KaraokePaintStyle {
                        anim: karaoke_animation,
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
                        karaoke_lyric_mode,
                        romaji_lyrics,
                        translate_lyrics,
                        lyric_translate_lang.to_owned(),
                        true,
                    );
                    let heights = match h_cache_opt {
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
                    ui.add_space(4.0 * s);
                    for (idx, line) in lines.iter().enumerate() {
                        let is_active_line = Some(idx) == curr_idx;
                        let need_scroll = is_active_line
                            && music_scroll_focus_key
                                .as_ref()
                                .is_none_or(|(a, t, prev_i)| {
                                    a != &track_key.0 || t != &track_key.1 || *prev_i != idx
                                });
                        let cached_h = heights.get(idx).copied().unwrap_or(0.0);
                        let row_y0 = ui.cursor().top();
                        if cached_h > 0.5
                            && !is_active_line
                            && !need_scroll
                            && (row_y0 + cached_h < view_clip.top() || row_y0 > view_clip.bottom())
                        {
                            ui.allocate_space(Vec2::new(wrap_w, cached_h));
                            continue;
                        }

                        let (primary, romaji_sub, trans_sub) = resolve_lyric_line_texts(
                            line.text.as_str(),
                            line.romaji.as_deref(),
                            line.translation.as_deref(),
                            karaoke_lyric_mode,
                            romaji_lyrics,
                            translate_lyrics,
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
                                if karaoke_lyrics {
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
                                *new_scroll_focus =
                                    Some((track_key.0.clone(), track_key.1.clone(), idx));
                            }
                        } else {
                            let dist = curr_idx.map_or(1, |c| idx.abs_diff(c));
                            let fade = match dist {
                                1 => 0.72,
                                2 => 0.52,
                                _ => 0.36,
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
                        if !is_active_line && let Some(slot) = heights.get_mut(idx) {
                            *slot = (ui.cursor().top() - row_y0).max(1.0);
                        }
                    }
                    ui.add_space(8.0 * s);
                }
                LyricsData::Plain(lines) => {
                    let lit_romaji = readable_brand_color_for_bg(accent, is_light);
                    let cache_key = (
                        track_key.0.clone(),
                        track_key.1.clone(),
                        (wrap_w * 10.0).round() as u32,
                        (s * 10.0).round() as u32,
                        lines.len(),
                        karaoke_lyric_mode,
                        romaji_lyrics,
                        translate_lyrics,
                        lyric_translate_lang.to_owned(),
                        false,
                    );
                    let heights = match h_cache_opt {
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
                            && (row_y0 + cached_h < view_clip.top() || row_y0 > view_clip.bottom())
                        {
                            ui.allocate_space(Vec2::new(wrap_w, cached_h));
                            continue;
                        }
                        let (primary, romaji_sub, trans_sub) = resolve_lyric_line_texts(
                            line.text.as_str(),
                            line.romaji.as_deref(),
                            line.translation.as_deref(),
                            karaoke_lyric_mode,
                            romaji_lyrics,
                            translate_lyrics,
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
            });
        });
}

struct NotifAppGroup<'a> {
    key: String,
    app_name: &'a str,
    items: Vec<&'a NotificationItem>,
}

fn notif_group_key(app_name: &str) -> String {
    let trimmed = app_name.trim();
    if trimmed.is_empty() {
        "notification".to_owned()
    } else {
        trimmed.to_ascii_lowercase()
    }
}

fn group_notifications(items: &[NotificationItem]) -> Vec<NotifAppGroup<'_>> {
    let mut groups: Vec<NotifAppGroup<'_>> = Vec::new();
    for item in items {
        let key = notif_group_key(&item.app_name);
        if let Some(g) = groups.iter_mut().find(|g| g.key == key) {
            g.items.push(item);
        } else {
            let app_name = if item.app_name.trim().is_empty() {
                "Notification"
            } else {
                item.app_name.trim()
            };
            groups.push(NotifAppGroup {
                key,
                app_name,
                items: vec![item],
            });
        }
    }
    groups
}

#[allow(clippy::too_many_arguments)]
fn render_notif_item_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    item: &NotificationItem,
    icon_tex: Option<TextureId>,
    row_w: f32,
    now_unix: u64,
    pointer_delta: Vec2,
    accent: Color32,
    text_col: Color32,
    muted: Color32,
    body_col: Color32,
    card_bg: Color32,
    card_rad: CornerRadius,
    s: f32,
    notif_swipe: &mut Option<(String, f32)>,
    remove_id: &mut Option<String>,
) {
    let age_lbl = format_notif_age(now_unix, item.timestamp);
    let has_body = !item.body.is_empty();
    let card_h = if has_body { 56.0 * s } else { 38.0 * s };
    let (slot_rect, resp) =
        ui.allocate_exact_size(Vec2::new(row_w, card_h), Sense::click_and_drag());

    let active_swipe = notif_swipe.as_ref().is_some_and(|(id, _)| id == &item.id);
    if resp.dragged() {
        if active_swipe
            || (pointer_delta.x.abs() > pointer_delta.y.abs() * 1.15 && pointer_delta.x.abs() > 1.2)
        {
            let prev_dx = notif_swipe
                .as_ref()
                .filter(|(id, _)| id == &item.id)
                .map_or(0.0, |(_, dx)| *dx);
            let next_dx = (prev_dx + resp.drag_delta().x).clamp(-row_w, row_w);
            *notif_swipe = Some((item.id.clone(), next_dx));
            ctx.request_repaint();
        }
    } else if resp.drag_stopped() && active_swipe {
        let dx = notif_swipe.as_ref().map_or(0.0, |(_, d)| *d);
        if dx.abs() >= (row_w * 0.28).clamp(48.0, 108.0) {
            *remove_id = Some(item.id.clone());
        }
        *notif_swipe = None;
        ctx.request_repaint();
    }

    let dx = notif_swipe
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
            Color32::from_rgba_unmultiplied(190, 60, 68, reveal_alpha),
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
            Color32::from_rgba_unmultiplied(255, 255, 255, reveal_alpha.saturating_add(70)),
        );
    }

    let cp = p.with_clip_rect(slot_rect);
    cp.rect_filled(card_rect, card_rad, scale_color_alpha(card_bg, fade));
    let inner = card_rect.shrink2(Vec2::new(10.0 * s, 6.0 * s));
    let icon_sz = 24.0 * s;
    let icon_rect = Rect::from_min_size(
        Pos2::new(inner.left(), inner.center().y - icon_sz * 0.5),
        Vec2::splat(icon_sz),
    );
    paint_notif_avatar_in_rect(
        &cp,
        icon_rect,
        &item.app_name,
        icon_tex,
        scale_color_alpha(accent, fade),
        s,
    );
    let text_left = icon_rect.right() + 8.0 * s;
    let text_w = (inner.right() - text_left).max(40.0);

    let meta_lbl = format!("{} · {age_lbl}", item.app_name);
    let meta_gal = cp.layout_no_wrap(
        meta_lbl,
        FontId::proportional(9.5 * s),
        scale_color_alpha(muted, fade),
    );
    let title_budget = (text_w - meta_gal.size().x - 8.0 * s).max(28.0);
    let title_font = ui_bold_font(11.6 * s);
    let title_faded = scale_color_alpha(text_col, fade);
    let shown_title = truncate_with_ellipsis(&item.title, |t| {
        cp.layout_no_wrap(t.to_owned(), title_font.clone(), title_faded)
            .size()
            .x
            <= title_budget
    });
    let title_galley = cp.layout_no_wrap(shown_title, title_font, title_faded);
    let row1_y = inner.top();
    cp.with_clip_rect(inner).galley(
        Pos2::new(text_left, row1_y),
        title_galley,
        Color32::TRANSPARENT,
    );
    cp.galley(
        Pos2::new(inner.right() - meta_gal.size().x, row1_y + 1.0 * s),
        meta_gal,
        Color32::TRANSPARENT,
    );

    if has_body {
        let body_font = FontId::proportional(10.4 * s);
        let body_faded = scale_color_alpha(body_col, fade);
        let mut body_job =
            make_aligned_job(&item.body, body_font, body_faded, text_w, egui::Align::Min);
        body_job.wrap.max_rows = 2;
        body_job.wrap.break_anywhere = false;
        let body_galley = cp.layout_job(body_job);
        let row2_y = row1_y + 16.0 * s;
        let body_clip = Rect::from_min_max(
            Pos2::new(text_left, row2_y),
            Pos2::new(inner.right(), inner.bottom()),
        );
        cp.with_clip_rect(body_clip).galley(
            Pos2::new(text_left, row2_y),
            body_galley,
            Color32::TRANSPARENT,
        );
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

    for (row_idx, placed_lit) in gm_lit.rows.iter_mut().enumerate() {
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

/// Produces a compact downsampled Gaussian-approximated blurred copy of album artwork
/// purely on CPU so `SoftCanvas` (Wayland/Windows) and GL share identical blur without shaders.
fn blur_album_cover_rgba(
    rgba: &[u8],
    width: usize,
    height: usize,
    blur_px: u8,
) -> ([usize; 2], Vec<u8>) {
    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return ([1, 1], vec![0, 0, 0, 0]);
    }
    let max_dim = match blur_px {
        0 => 160usize,
        1..=8 => 128usize,
        9..=18 => 96usize,
        _ => 72usize,
    };
    let (tw, th) = if width >= height {
        let h = ((height as f32 / width as f32) * max_dim as f32)
            .round()
            .clamp(16.0, max_dim as f32) as usize;
        (max_dim.min(width.max(16)), h)
    } else {
        let w = ((width as f32 / height as f32) * max_dim as f32)
            .round()
            .clamp(16.0, max_dim as f32) as usize;
        (w, max_dim.min(height.max(16)))
    };

    let mut cur = vec![[0u16; 4]; tw * th];
    for y in 0..th {
        let sy =
            ((y as f32 + 0.5) * height as f32 / th as f32 - 0.5).clamp(0.0, (height - 1) as f32);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(height - 1);
        let fy = sy - y0 as f32;
        for x in 0..tw {
            let sx =
                ((x as f32 + 0.5) * width as f32 / tw as f32 - 0.5).clamp(0.0, (width - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(width - 1);
            let fx = sx - x0 as f32;
            let idx00 = (y0 * width + x0) * 4;
            let idx10 = (y0 * width + x1) * 4;
            let idx01 = (y1 * width + x0) * 4;
            let idx11 = (y1 * width + x1) * 4;
            let mut px = [0u16; 4];
            for c in 0..4 {
                let top = rgba[idx00 + c] as f32 * (1.0 - fx) + rgba[idx10 + c] as f32 * fx;
                let bot = rgba[idx01 + c] as f32 * (1.0 - fx) + rgba[idx11 + c] as f32 * fx;
                px[c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u16;
            }
            cur[y * tw + x] = px;
        }
    }

    if blur_px == 0 {
        let mut out = Vec::with_capacity(tw * th * 4);
        for px in cur {
            out.push(px[0].min(255) as u8);
            out.push(px[1].min(255) as u8);
            out.push(px[2].min(255) as u8);
            out.push(px[3].min(255) as u8);
        }
        return ([tw, th], out);
    }

    let raw_radius = (blur_px as f32) * (tw.max(th) as f32 / 340.0);
    let sharp_backup = if raw_radius < 1.0 {
        Some(cur.clone())
    } else {
        None
    };
    let radius = raw_radius.round().clamp(1.0, 14.0) as usize;
    let win = (radius * 2 + 1) as u32;
    let mut tmp = vec![[0u16; 4]; tw * th];

    for _pass in 0..3 {
        // Horizontal box pass (clamp edge pixels so borders stay rich, never darkening).
        for y in 0..th {
            let row = y * tw;
            let mut acc = [0u32; 4];
            for k in -(radius as isize)..=(radius as isize) {
                let cx = k.clamp(0, tw as isize - 1) as usize;
                let p = cur[row + cx];
                for c in 0..4 {
                    acc[c] += p[c] as u32;
                }
            }
            for x in 0..tw {
                tmp[row + x] = [
                    (acc[0] / win) as u16,
                    (acc[1] / win) as u16,
                    (acc[2] / win) as u16,
                    (acc[3] / win) as u16,
                ];
                let old_x = (x as isize - radius as isize).clamp(0, tw as isize - 1) as usize;
                let new_x = (x as isize + radius as isize + 1).clamp(0, tw as isize - 1) as usize;
                let p_old = cur[row + old_x];
                let p_new = cur[row + new_x];
                for c in 0..4 {
                    acc[c] = acc[c] + p_new[c] as u32 - p_old[c] as u32;
                }
            }
        }
        // Vertical box pass.
        for x in 0..tw {
            let mut acc = [0u32; 4];
            for k in -(radius as isize)..=(radius as isize) {
                let cy = k.clamp(0, th as isize - 1) as usize;
                let p = tmp[cy * tw + x];
                for c in 0..4 {
                    acc[c] += p[c] as u32;
                }
            }
            for y in 0..th {
                cur[y * tw + x] = [
                    (acc[0] / win) as u16,
                    (acc[1] / win) as u16,
                    (acc[2] / win) as u16,
                    (acc[3] / win) as u16,
                ];
                let old_y = (y as isize - radius as isize).clamp(0, th as isize - 1) as usize;
                let new_y = (y as isize + radius as isize + 1).clamp(0, th as isize - 1) as usize;
                let p_old = tmp[old_y * tw + x];
                let p_new = tmp[new_y * tw + x];
                for c in 0..4 {
                    acc[c] = acc[c] + p_new[c] as u32 - p_old[c] as u32;
                }
            }
        }
    }

    let mut out = Vec::with_capacity(tw * th * 4);
    if let Some(orig) = sharp_backup {
        let blend = raw_radius.clamp(0.15, 1.0);
        for (px, op) in cur.into_iter().zip(orig) {
            for c in 0..4 {
                let v = op[c] as f32 * (1.0 - blend) + px[c] as f32 * blend;
                out.push(v.round().clamp(0.0, 255.0) as u8);
            }
        }
    } else {
        for px in cur {
            out.push(px[0].min(255) as u8);
            out.push(px[1].min(255) as u8);
            out.push(px[2].min(255) as u8);
            out.push(px[3].min(255) as u8);
        }
    }
    ([tw, th], out)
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

/// Ensures brand badge hues maintain clear contrast over dark or light card backgrounds.
fn readable_brand_color_for_bg(brand: Color32, is_light: bool) -> Color32 {
    let [r, g, b, _] = brand.to_srgba_unmultiplied();
    let lum = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
    if is_light {
        if lum <= 115.0 {
            brand
        } else {
            let mix = ((lum - 102.0) / 150.0).clamp(0.40, 0.72);
            Color32::from_rgb(
                lerp_u8(r, 18, mix),
                lerp_u8(g, 22, mix),
                lerp_u8(b, 34, mix),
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

#[cfg_attr(not(test), allow(dead_code))]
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

fn render_marquee_text(
    ui: &mut egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    align: egui::Align,
    time_secs: f32,
    reduced_motion: bool,
) {
    let max_w = ui.available_width().max(24.0);
    let full = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), color);
    let text_w = full.size().x;
    if text_w <= max_w + 1.0 || reduced_motion {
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
        ui.painter()
            .with_clip_rect(rect)
            .galley(Pos2::new(x, rect.top()), galley, Color32::TRANSPARENT);
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::new(max_w, full.size().y), Sense::hover());
    let overflow = (text_w - max_w + 12.0).max(1.0);
    let pause_s = 1.1;
    let speed = 28.0; // logical px per second
    let travel_s = (overflow / speed).clamp(1.2, 12.0);
    let cycle = pause_s * 2.0 + travel_s * 2.0;
    let t = time_secs.rem_euclid(cycle);
    let frac = if t < pause_s {
        0.0
    } else if t < pause_s + travel_s {
        smoothstep01((t - pause_s) / travel_s)
    } else if t < pause_s * 2.0 + travel_s {
        1.0
    } else {
        1.0 - smoothstep01((t - (pause_s * 2.0 + travel_s)) / travel_s)
    };
    let shift_x = overflow * frac;
    let pos = Pos2::new(rect.left() + 6.0 - shift_x, rect.top());
    ui.painter()
        .with_clip_rect(rect)
        .galley(pos, full, Color32::TRANSPARENT);
    ui.ctx().request_repaint_after(Duration::from_millis(33));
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

#[allow(clippy::too_many_arguments)]
fn paint_idle_battery_glyph(
    painter: &egui::Painter,
    rect: Rect,
    frac: f32,
    fill: Color32,
    text_col: Color32,
    muted: Color32,
    time: f32,
    charging: bool,
    low: bool,
    s: f32,
) {
    let h = rect.height();
    let tip_w = (2.2 * s).max(1.8);
    let body = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.right() - tip_w - s.max(1.0), rect.bottom()),
    );
    let tip = Rect::from_min_max(
        Pos2::new(
            body.right() + (s * 0.75).max(0.8),
            rect.center().y - h * 0.18,
        ),
        Pos2::new(rect.right(), rect.center().y + h * 0.18),
    );
    let stroke_w = (h * 0.11).clamp(1.25, 1.6);
    let stroke_col = scale_color_alpha(muted, 0.82);
    painter.rect_stroke(
        body,
        CornerRadius::same((2.0 * s).round().max(1.0) as u8),
        Stroke::new(stroke_w, stroke_col),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(tip, CornerRadius::same(1), stroke_col);

    let pulse = if charging {
        0.82 + 0.18 * (0.5 + 0.5 * (time * TAU / 1.35).sin())
    } else if low {
        0.72 + 0.28 * (0.5 + 0.5 * (time * TAU / 1.05).sin())
    } else {
        0.90 + 0.10 * (0.5 + 0.5 * (time * TAU / 4.6).sin())
    };
    let fill_col = scale_color_alpha(fill, pulse);
    let inset = (stroke_w * 1.75).max(2.0 * s);
    let inner = body.shrink2(Vec2::new(inset, inset));
    let fill_w = inner.width() * frac.clamp(0.0, 1.0);
    if fill_w > 0.4 {
        let fill_rect = Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height()));
        painter.rect_filled(fill_rect, CornerRadius::same(1), fill_col);
        if charging {
            let phase = (time * 0.72).fract();
            let band_w = (fill_rect.width() * 0.34).clamp(3.0 * s, 8.0 * s);
            let x = fill_rect.left() - band_w + (fill_rect.width() + band_w * 2.0) * phase;
            let band = Rect::from_min_size(
                Pos2::new(x, fill_rect.top()),
                Vec2::new(band_w, fill_rect.height()),
            );
            painter.with_clip_rect(fill_rect).rect_filled(
                band,
                CornerRadius::same(1),
                scale_color_alpha(contrast_fg(fill), 0.38),
            );
        }
    }

    if charging {
        let c = body.center();
        let b = h * 0.68;
        let edge = Stroke::new(
            (s * 0.55).max(0.45),
            scale_color_alpha(contrast_fg(text_col), 0.72),
        );
        for points in [
            [
                c + Vec2::new(b * 0.12, -b * 0.44),
                c + Vec2::new(-b * 0.28, b * 0.04),
                c + Vec2::new(b * 0.06, b * 0.04),
            ],
            [
                c + Vec2::new(-b * 0.06, -b * 0.04),
                c + Vec2::new(b * 0.28, -b * 0.04),
                c + Vec2::new(-b * 0.12, b * 0.44),
            ],
        ] {
            painter.add(Shape::convex_polygon(points.to_vec(), text_col, edge));
        }
    }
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
    gap: f32,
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
    let gap = gap.max(0.0);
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

fn idle_pill_icon_kind(icon: IdlePillIcon) -> IconKind {
    match icon {
        IdlePillIcon::Spark => IconKind::Spark,
        IdlePillIcon::Clock => IconKind::Clock,
        IdlePillIcon::Battery => IconKind::Battery,
        IdlePillIcon::Cpu => IconKind::Cpu,
        IdlePillIcon::Gpu => IconKind::Gpu,
        IdlePillIcon::MusicNote => IconKind::MusicNote,
        IdlePillIcon::Calendar => IconKind::Calendar,
        IdlePillIcon::Timer => IconKind::Timer,
        IdlePillIcon::Microphone => IconKind::Microphone,
        IdlePillIcon::Camera => IconKind::Camera,
        IdlePillIcon::Heart => IconKind::Heart,
        IdlePillIcon::Star => IconKind::Star,
        IdlePillIcon::Bolt => IconKind::Bolt,
        IdlePillIcon::Flame => IconKind::Flame,
        IdlePillIcon::Leaf => IconKind::Leaf,
        IdlePillIcon::Crown => IconKind::Crown,
        IdlePillIcon::Monitor => IconKind::Monitor,
        IdlePillIcon::Gamepad => IconKind::Gamepad,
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

#[cfg(test)]
fn progress_cell_count(bar_w: f32, scale: f32) -> usize {
    ((bar_w / (11.0 * scale)).ceil() as usize).max(1)
}

#[allow(clippy::too_many_arguments)]
fn paint_shaped_progress_bar(
    painter: &egui::Painter,
    bar_rect: Rect,
    fill_w: f32,
    shape: SliderShape,
    filled: Color32,
    empty: Color32,
    contrast_backing: Color32,
    scale: f32,
    time_secs: f32,
    is_playing: bool,
    interactive: bool,
) {
    let s = scale.max(0.5);
    let cy = bar_rect.center().y;
    let fill_edge = (bar_rect.left() + fill_w).clamp(bar_rect.left(), bar_rect.right());
    let head_pos = Pos2::new(fill_edge, cy);
    let active_w = (fill_edge - bar_rect.left()).max(0.0);
    let boost = if interactive { 1.18 } else { 1.0 };

    match shape {
        SliderShape::Pixel => {
            let block_w = (4.2 * s).max(3.0);
            let gap = (2.0 * s).max(1.2);
            let step = block_w + gap;
            let count = ((bar_rect.width() / step).floor() as usize).max(1);
            let bh = (if interactive { 5.2 } else { 4.2 }) * s;
            for i in 0..count {
                let x = bar_rect.left() + i as f32 * step;
                let blk = Rect::from_center_size(
                    Pos2::new(x + block_w * 0.5, cy),
                    Vec2::new(block_w, bh),
                );
                let lit = blk.center().x <= fill_edge;
                let col = if lit { filled } else { empty };
                painter.rect_filled(blk, CornerRadius::same(1), col);
            }
            let head_sz = Vec2::new(5.5 * s * boost, 10.5 * s * boost);
            painter.rect_filled(
                Rect::from_center_size(head_pos, head_sz + Vec2::splat(2.0 * s)),
                CornerRadius::same(2),
                scale_color_alpha(filled, 0.28),
            );
            painter.rect_filled(
                Rect::from_center_size(head_pos, head_sz),
                CornerRadius::same(2),
                filled,
            );
            painter.rect_filled(
                Rect::from_center_size(head_pos, Vec2::new(2.2 * s, 5.5 * s)),
                CornerRadius::same(1),
                contrast_backing,
            );
        }
        SliderShape::Wave => {
            let rail_h = (2.4 * s).max(1.5);
            if fill_edge < bar_rect.right() - 1.0 {
                let rem = Rect::from_min_max(
                    Pos2::new(fill_edge, cy - rail_h * 0.5),
                    Pos2::new(bar_rect.right(), cy + rail_h * 0.5),
                );
                painter.rect_filled(rem, CornerRadius::same(2), empty);
            }
            if active_w > 3.0 {
                let samples = ((active_w / (2.5 * s)).ceil() as usize).clamp(4, 52);
                let amp = (if interactive { 3.3 } else { 2.7 }) * s;
                let phase = if is_playing { time_secs * 5.2 } else { 0.0 };
                let freq = 0.24 / s;
                let pts: Vec<Pos2> = (0..=samples)
                    .map(|i| {
                        let t = i as f32 / samples as f32;
                        let x = bar_rect.left() + active_w * t;
                        let env = (t * 8.0).min(1.0) * ((1.0 - t) * 8.0).min(1.0);
                        let y = cy + ((x - bar_rect.left()) * freq - phase).sin() * amp * env;
                        Pos2::new(x, y)
                    })
                    .collect();
                painter.add(Shape::line(
                    pts.clone(),
                    Stroke::new((4.6 * s).max(2.5), scale_color_alpha(filled, 0.22)),
                ));
                painter.add(Shape::line(pts, Stroke::new((2.3 * s).max(1.5), filled)));
            }
            let cap_h = 10.5 * s * boost;
            painter.rect_filled(
                Rect::from_center_size(head_pos, Vec2::new(3.6 * s * boost, cap_h)),
                CornerRadius::same(2),
                contrast_backing,
            );
            painter.rect_filled(
                Rect::from_center_size(head_pos, Vec2::new(2.4 * s * boost, cap_h * 0.85)),
                CornerRadius::same(2),
                filled,
            );
        }
        SliderShape::Google => {
            let g_colors = [
                Color32::from_rgb(66, 133, 244),
                Color32::from_rgb(234, 67, 53),
                Color32::from_rgb(251, 188, 5),
                Color32::from_rgb(52, 168, 83),
            ];
            let step = (8.5 * s).max(6.0);
            let count = ((bar_rect.width() / step).floor() as usize).max(2);
            for i in 0..count {
                let x = bar_rect.left() + (i as f32 + 0.5) * (bar_rect.width() / count as f32);
                let lit = x <= fill_edge;
                let col = if lit {
                    g_colors[i % g_colors.len()]
                } else {
                    empty
                };
                let rad = if lit { 2.4 * s } else { 1.6 * s };
                painter.circle_filled(Pos2::new(x, cy), rad, col);
            }
            let idx_active = (((fill_w / bar_rect.width().max(1.0)) * 4.0) as usize) % 4;
            let knob_col = g_colors[idx_active];
            painter.circle_filled(head_pos, 5.4 * s * boost, scale_color_alpha(knob_col, 0.30));
            painter.circle_filled(head_pos, 4.2 * s * boost, contrast_backing);
            painter.circle_filled(head_pos, 3.0 * s * boost, knob_col);
        }
        SliderShape::Hearts => {
            let step = (10.5 * s).max(7.5);
            let count = ((bar_rect.width() / step).floor() as usize).max(2);
            let dx_step = bar_rect.width() / count as f32;
            for i in 0..count {
                let center = Pos2::new(bar_rect.left() + dx_step * (i as f32 + 0.5), cy);
                if (center.x - fill_edge).abs() < 7.8 * s {
                    continue;
                }
                let col = if center.x <= fill_edge { filled } else { empty };
                paint_slider_shape(
                    painter,
                    Rect::from_center_size(center, Vec2::splat(7.6 * s)),
                    SliderShape::Heart,
                    col,
                );
            }
            painter.circle_filled(head_pos, 6.2 * s * boost, scale_color_alpha(filled, 0.25));
            paint_slider_shape(
                painter,
                Rect::from_center_size(head_pos, Vec2::splat(11.5 * s * boost)),
                SliderShape::Heart,
                filled,
            );
        }
        SliderShape::Bubble => {
            let rail_h = (2.4 * s).max(1.5);
            painter.rect_filled(
                Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), rail_h)),
                CornerRadius::same(2),
                empty,
            );
            let step = (8.0 * s).max(5.5);
            let count = (active_w / step).floor() as usize;
            for i in 0..count {
                let x = bar_rect.left() + step * (i as f32 + 0.5);
                let r = (2.2 + ((i % 3) as f32) * 0.75) * s;
                let dy = if i % 2 == 0 { -1.2 * s } else { 1.2 * s };
                painter.circle_filled(Pos2::new(x, cy + dy), r, scale_color_alpha(filled, 0.85));
            }
            painter.circle_filled(head_pos, 5.2 * s * boost, scale_color_alpha(filled, 0.30));
            painter.circle_filled(head_pos, 4.0 * s * boost, contrast_backing);
            painter.circle_stroke(
                head_pos,
                3.4 * s * boost,
                Stroke::new((1.6 * s).max(1.2), filled),
            );
        }
        SliderShape::Comet => {
            let rail_h = (2.6 * s).max(1.5);
            painter.rect_filled(
                Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), rail_h)),
                CornerRadius::same(2),
                empty,
            );
            if active_w > 1.0 {
                let tail_segs = 5;
                for i in 0..tail_segs {
                    let f0 = i as f32 / tail_segs as f32;
                    let f1 = (i + 1) as f32 / tail_segs as f32;
                    let r = Rect::from_min_max(
                        Pos2::new(
                            bar_rect.left() + active_w * f0,
                            cy - (rail_h * (0.45 + 0.35 * f1)),
                        ),
                        Pos2::new(
                            bar_rect.left() + active_w * f1,
                            cy + (rail_h * (0.45 + 0.35 * f1)),
                        ),
                    );
                    painter.rect_filled(
                        r,
                        CornerRadius::same(2),
                        scale_color_alpha(filled, 0.32 + 0.68 * f1),
                    );
                }
            }
            painter.circle_filled(head_pos, 6.2 * s * boost, scale_color_alpha(filled, 0.32));
            painter.circle_filled(head_pos, 3.8 * s * boost, contrast_backing);
            painter.circle_filled(head_pos, 2.3 * s * boost, filled);
        }
        SliderShape::Bolt => {
            let rail_h = (2.2 * s).max(1.4);
            if fill_edge < bar_rect.right() - 1.0 {
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(fill_edge, cy - rail_h * 0.5),
                        Pos2::new(bar_rect.right(), cy + rail_h * 0.5),
                    ),
                    CornerRadius::same(2),
                    empty,
                );
            }
            if active_w > 2.0 {
                let zig_step = (10.0 * s).max(7.0);
                let segs = ((active_w / zig_step).ceil() as usize).clamp(2, 24);
                let dx = active_w / segs as f32;
                let amp = (if interactive { 3.0 } else { 2.4 }) * s;
                let pts: Vec<Pos2> = (0..=segs)
                    .map(|i| {
                        let env = if i == 0 || i == segs {
                            0.0
                        } else if i % 2 == 1 {
                            1.0
                        } else {
                            -1.0
                        };
                        Pos2::new(bar_rect.left() + dx * i as f32, cy + amp * env)
                    })
                    .collect();
                painter.add(Shape::line(
                    pts.clone(),
                    Stroke::new((4.0 * s).max(2.2), scale_color_alpha(filled, 0.24)),
                ));
                painter.add(Shape::line(pts, Stroke::new((2.1 * s).max(1.4), filled)));
            }
            let badge_r = (if interactive { 6.8 } else { 5.8 }) * s;
            painter.circle_filled(head_pos, badge_r + 1.8 * s, scale_color_alpha(filled, 0.28));
            painter.circle_filled(head_pos, badge_r, contrast_backing);
            paint_slider_shape(
                painter,
                Rect::from_center_size(head_pos, Vec2::splat(badge_r * 1.65)),
                shape,
                filled,
            );
        }
        SliderShape::Star | SliderShape::Spark => {
            let rail_h = (2.6 * s).max(1.6);
            let rad = CornerRadius::same(2);
            painter.rect_filled(
                Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), rail_h)),
                rad,
                empty,
            );
            if active_w > 1.0 {
                let fill_rect = Rect::from_min_max(
                    Pos2::new(bar_rect.left(), cy - rail_h * 0.5),
                    Pos2::new(fill_edge, cy + rail_h * 0.5),
                );
                painter.rect_filled(fill_rect, rad, scale_color_alpha(filled, 0.85));
                let glint_step = (16.0 * s).max(11.0);
                let count = ((active_w - 6.0 * s).max(0.0) / glint_step).floor() as usize;
                for i in 1..=count {
                    let gx = bar_rect.left() + i as f32 * glint_step;
                    let sz = if shape == SliderShape::Spark {
                        5.4 * s
                    } else {
                        4.8 * s
                    };
                    paint_slider_shape(
                        painter,
                        Rect::from_center_size(Pos2::new(gx, cy), Vec2::splat(sz)),
                        shape,
                        contrast_backing,
                    );
                }
            }
            let badge_r = (if interactive { 6.8 } else { 5.8 }) * s;
            painter.circle_filled(head_pos, badge_r + 2.0 * s, scale_color_alpha(filled, 0.26));
            painter.circle_filled(head_pos, badge_r, contrast_backing);
            paint_slider_shape(
                painter,
                Rect::from_center_size(head_pos, Vec2::splat(badge_r * 1.65)),
                shape,
                filled,
            );
        }
        SliderShape::Diamond | SliderShape::Crown => {
            let step = (12.0 * s).max(8.5);
            let count = ((bar_rect.width() / step).floor() as usize).max(3);
            let dx_step = bar_rect.width() / count as f32;
            let rail_h = (2.0 * s).max(1.4);
            painter.rect_filled(
                Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), rail_h)),
                CornerRadius::same(1),
                empty,
            );
            if active_w > 1.0 {
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(bar_rect.left(), cy - rail_h * 0.5),
                        Pos2::new(fill_edge, cy + rail_h * 0.5),
                    ),
                    CornerRadius::same(1),
                    filled,
                );
            }
            for i in 0..count {
                let cx = bar_rect.left() + dx_step * (i as f32 + 0.5);
                if (cx - fill_edge).abs() < 7.5 * s {
                    continue;
                }
                let lit = cx <= fill_edge;
                let node_sz = if lit { 5.6 * s } else { 4.2 * s };
                let col = if lit { filled } else { empty };
                paint_slider_shape(
                    painter,
                    Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(node_sz)),
                    SliderShape::Diamond,
                    col,
                );
            }
            let badge_r = (if interactive { 6.8 } else { 5.8 }) * s;
            painter.circle_filled(head_pos, badge_r + 2.0 * s, scale_color_alpha(filled, 0.26));
            painter.circle_filled(head_pos, badge_r, contrast_backing);
            paint_slider_shape(
                painter,
                Rect::from_center_size(head_pos, Vec2::splat(badge_r * 1.65)),
                shape,
                filled,
            );
        }
        SliderShape::Flame | SliderShape::Heart | SliderShape::Leaf => {
            let rail_h = (if interactive { 4.2 } else { 3.2 }) * s;
            let rad = CornerRadius::same((rail_h * 0.5).ceil().max(2.0) as u8);
            painter.rect_filled(
                Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), rail_h)),
                rad,
                empty,
            );
            if active_w > 1.5 {
                let segs = 4usize;
                for i in 0..segs {
                    let f0 = i as f32 / segs as f32;
                    let f1 = (i + 1) as f32 / segs as f32;
                    let h = rail_h * (0.65 + 0.45 * f1);
                    let r = Rect::from_min_max(
                        Pos2::new(bar_rect.left() + active_w * f0, cy - h * 0.5),
                        Pos2::new(bar_rect.left() + active_w * f1, cy + h * 0.5),
                    );
                    let alpha = match shape {
                        SliderShape::Flame => 0.42 + 0.58 * f1,
                        SliderShape::Leaf => 0.55 + 0.45 * f1,
                        _ => 0.50 + 0.50 * f1,
                    };
                    painter.rect_filled(r, rad, scale_color_alpha(filled, alpha));
                }
            }
            let badge_r = (if interactive { 6.8 } else { 5.8 }) * s;
            painter.circle_filled(head_pos, badge_r + 2.2 * s, scale_color_alpha(filled, 0.28));
            painter.circle_filled(head_pos, badge_r, contrast_backing);
            paint_slider_shape(
                painter,
                Rect::from_center_size(head_pos, Vec2::splat(badge_r * 1.65)),
                shape,
                filled,
            );
        }
        SliderShape::Circle | SliderShape::Ring => {
            let rail_h = (if interactive { 4.4 } else { 3.4 }) * s;
            let rad = CornerRadius::same((rail_h * 0.5).ceil().max(2.0) as u8);
            painter.rect_filled(
                Rect::from_center_size(bar_rect.center(), Vec2::new(bar_rect.width(), rail_h)),
                rad,
                empty,
            );
            if active_w > 1.0 {
                let fill_rect = Rect::from_min_max(
                    Pos2::new(bar_rect.left(), cy - rail_h * 0.5),
                    Pos2::new(fill_edge, cy + rail_h * 0.5),
                );
                painter.rect_filled(
                    fill_rect.expand2(Vec2::new(0.0, 1.4 * s)),
                    rad,
                    scale_color_alpha(filled, 0.22),
                );
                painter.rect_filled(fill_rect, rad, filled);
            }
            let badge_r = (if interactive { 6.2 } else { 5.2 }) * s;
            painter.circle_filled(head_pos, badge_r + 2.0 * s, scale_color_alpha(filled, 0.25));
            painter.circle_filled(head_pos, badge_r, contrast_backing);
            if shape == SliderShape::Ring {
                painter.circle_stroke(
                    head_pos,
                    badge_r * 0.68,
                    Stroke::new((2.0 * s).max(1.5), filled),
                );
            } else {
                painter.circle_filled(head_pos, badge_r * 0.65, filled);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_playbar(
    ui: &mut egui::Ui,
    pos_ms: u64,
    duration_ms: u64,
    is_playing: bool,
    time_secs: f32,
    accent: Color32,
    text_col: Color32,
    muted: Color32,
    is_light: bool,
    bg_color: [u8; 4],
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
    let time_w = 35.0 * scale;
    let gap = 5.0 * scale;
    let bar_w = (row_w - time_w * 2.0 - gap * 2.0).max(40.0);
    let row_h = 18.0 * scale;

    if is_playing
        && matches!(
            shape,
            SliderShape::Wave | SliderShape::Comet | SliderShape::Bubble
        )
    {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }

    ui.allocate_ui_with_layout(
        Vec2::new(row_w, row_h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let (bar_probe_w, hit_pos) = (bar_w, ui.cursor().left() + time_w + gap);
            let seeking_hint = ui.rect_contains_pointer(Rect::from_min_size(
                Pos2::new(hit_pos, ui.cursor().top()),
                Vec2::new(bar_probe_w, row_h),
            ));
            ui.allocate_ui_with_layout(
                Vec2::new(time_w, row_h),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(format_mm_ss(clamped_pos))
                            .font(FontId::monospace(9.5 * scale))
                            .color(if seeking_hint || is_playing {
                                text_col
                            } else {
                                muted
                            }),
                    );
                },
            );

            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(bar_w, row_h), Sense::click_and_drag());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let cy = rect.center().y;
            let track_h = 4.0 * scale;
            let track_rect =
                Rect::from_center_size(Pos2::new(rect.center().x, cy), Vec2::new(bar_w, track_h));
            let interactive = resp.hovered() || resp.dragged();
            let shown_frac = if interactive
                && resp.dragged()
                && duration_ms > 0
                && let Some(pointer) = resp.interact_pointer_pos()
            {
                ((pointer.x - rect.left()) / bar_w).clamp(0.0, 1.0)
            } else {
                frac
            };
            let backing = Color32::from_rgb(bg_color[0], bg_color[1], bg_color[2]);
            paint_shaped_progress_bar(
                ui.painter(),
                track_rect,
                bar_w * shown_frac,
                shape,
                accent,
                surface_tint(is_light, if interactive { 36 } else { 24 }),
                backing,
                scale,
                time_secs,
                is_playing,
                interactive,
            );

            if duration_ms > 0
                && (resp.clicked() || resp.dragged())
                && let Some(pointer) = resp.interact_pointer_pos()
            {
                let ratio = ((pointer.x - rect.left()) / bar_w).clamp(0.0, 1.0);
                seek_target = Some((duration_ms as f64 * ratio as f64).round() as u64);
            }

            ui.allocate_ui_with_layout(
                Vec2::new(time_w, row_h),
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
    fn show_fps_in_games_keeps_island_visible_in_fullscreen_game() {
        let cfg = Config {
            hide_in_fullscreen: true,
            fullscreen_keep_visible_in_games: false,
            system_pill_show_fps_in_games: true,
            ..Config::default()
        };
        let fs = FullscreenState {
            exclusive: true,
            windowed: false,
            app_name: "game.exe".to_owned(),
            pid: Some(1234),
            is_game: true,
            xwayland: false,
            x11_window_id: None,
        };
        assert!(!IslandApp::should_hide_for_fullscreen(&cfg, &fs, false));
    }

    #[test]
    fn recording_keeps_island_interactive_in_fullscreen() {
        let mut cfg = Config {
            hide_in_fullscreen: true,
            hide_in_windowed_fullscreen: true,
            ..Config::default()
        };
        let ex = FullscreenState {
            exclusive: true,
            windowed: false,
            app_name: "vlc".to_owned(),
            ..Default::default()
        };
        let win = FullscreenState {
            exclusive: false,
            windowed: true,
            app_name: "vlc".to_owned(),
            ..Default::default()
        };
        assert!(IslandApp::should_hide_for_fullscreen(&cfg, &ex, false));
        assert!(IslandApp::should_hide_for_fullscreen(&cfg, &win, false));
        assert!(!IslandApp::should_hide_for_fullscreen(&cfg, &ex, true));
        assert!(!IslandApp::should_hide_for_fullscreen(&cfg, &win, true));
        cfg.hide_in_fullscreen = false;
        assert!(!IslandApp::should_hide_for_fullscreen(&cfg, &ex, false));
    }

    #[test]
    fn clock_width_scales_automatically_and_stabilizes_digits() {
        let short = estimate_clock_pill_width("12:34", None, 1.0, false, 7.0);
        let secs = estimate_clock_pill_width("12:34:56", None, 1.0, false, 7.0);
        let full_tz = estimate_clock_pill_width("11:34:56 PM", Some("WIB"), 1.0, false, 7.0);
        let with_mascot = estimate_clock_pill_width("12:34", None, 1.0, true, 7.0);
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

    #[test]
    fn album_cover_blur_softens_contrast_without_black_borders() {
        let (w, h) = (32usize, 32usize);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let bright = if x < w / 2 { 240 } else { 20 };
                rgba[i] = bright;
                rgba[i + 1] = 100;
                rgba[i + 2] = 180;
                rgba[i + 3] = 255;
            }
        }
        let ([bw, bh], blurred) = blur_album_cover_rgba(&rgba, w, h, 24);
        assert!(bw >= 16 && bh >= 16);
        assert_eq!(blurred.len(), bw * bh * 4);
        // Middle seam softens between 20 and 240, while outer corners keep full alpha.
        let mid_idx = ((bh / 2) * bw + (bw / 2)) * 4;
        assert!(blurred[mid_idx] > 40 && blurred[mid_idx] < 220);
        assert_eq!(blurred[3], 255);

        // Sharp blur (0px) preserves high-contrast edge without smearing.
        let ([sw, sh], sharp) = blur_album_cover_rgba(&rgba, w, h, 0);
        assert!(sw >= bw && sh >= bh);
        assert_eq!(sharp[3], 255);
        assert!(sharp[(sh / 2 * sw + 1) * 4] > 230);
    }

    #[test]
    fn resolve_lyric_line_texts_deduplicates_identical_subtitles() {
        let (p, r, t) = resolve_lyric_line_texts(
            "Hello world",
            Some("hello world "),
            Some("Hello world"),
            KaraokeLyricMode::Original,
            true,
            true,
        );
        assert_eq!(p, "Hello world");
        assert_eq!(r, None);
        assert_eq!(t, None);

        let (p2, r2, t2) = resolve_lyric_line_texts(
            "夜の街",
            Some("Yoru no machi"),
            Some("City of night"),
            KaraokeLyricMode::Original,
            true,
            true,
        );
        assert_eq!(p2, "夜の街");
        assert_eq!(r2, Some("Yoru no machi"));
        assert_eq!(t2, Some("City of night"));
    }

    #[test]
    fn all_slider_shapes_render_progress_bars_without_panicking() {
        let ctx = egui::Context::default();
        for shape in SliderShape::ALL {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                paint_shaped_progress_bar(
                    ui.painter(),
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(140.0, 4.0)),
                    72.0,
                    shape,
                    Color32::from_rgb(90, 165, 255),
                    Color32::from_gray(70),
                    Color32::from_rgb(18, 20, 26),
                    1.0,
                    1.25,
                    true,
                    false,
                );
            });
            assert!(
                !out.shapes.is_empty(),
                "shape {:?} produced no geometry",
                shape
            );
            out.textures_delta.clear();
        }
    }

    #[test]
    fn group_notifications_aggregates_by_app_preserving_recency() {
        let n1 = NotificationItem {
            id: "1".into(),
            app_name: "Discord".into(),
            title: "Alice".into(),
            body: "yo".into(),
            icon_rgba: None,
            timestamp: 30,
        };
        let n2 = NotificationItem {
            id: "2".into(),
            app_name: "Spotify".into(),
            title: "Track".into(),
            body: String::new(),
            icon_rgba: None,
            timestamp: 20,
        };
        let n3 = NotificationItem {
            id: "3".into(),
            app_name: "discord".into(),
            title: "Bob".into(),
            body: "ping".into(),
            icon_rgba: None,
            timestamp: 10,
        };
        let items = [n1, n2, n3];
        let groups = group_notifications(&items);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].key, "discord");
        assert_eq!(groups[0].items.len(), 2);
        assert_eq!(groups[1].key, "spotify");
        assert_eq!(groups[1].items.len(), 1);
    }

    #[test]
    fn music_lyrics_scroller_spans_full_height_and_renders_translation() {
        let ctx = egui::Context::default();
        let lines: Vec<crate::lyrics::LyricLine> = (0..12)
            .map(|i| crate::lyrics::LyricLine {
                time_ms: (i as u64 + 1) * 3_000,
                end_ms: Some((i as u64 + 2) * 3_000),
                text: format!("Original line {i}"),
                romaji: None,
                translation: Some(format!("Terjemahan {i}")),
                words: Vec::new(),
            })
            .collect();
        let lyrics = LyricsData::Synced(Arc::from(lines));
        let key = ("Artist".to_owned(), "Track".to_owned());
        let body_h = 290.0;
        let mut h_cache = None;
        let mut scroll_focus = Some((key.0.clone(), key.1.clone(), 0));
        let mut retry = false;
        let raw_in = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(260.0, 320.0))),
            ..Default::default()
        };
        let mut pane_rect = Rect::NOTHING;
        let mut out = ctx.run_ui(raw_in, |ui| {
            let mut resp_rect = Rect::NOTHING;
            ui.allocate_ui_with_layout(
                Vec2::new(220.0, body_h),
                egui::Layout::top_down(egui::Align::Center),
                |ui| {
                    render_music_lyrics_scroller(
                        ui,
                        &lyrics,
                        &key,
                        220.0,
                        body_h,
                        egui::Align::Center,
                        4_000,
                        1.0,
                        Color32::from_rgb(90, 165, 255),
                        Color32::WHITE,
                        Color32::from_gray(170),
                        false,
                        true,
                        KaraokeAnimation::Classic,
                        KaraokeLyricMode::Original,
                        false,
                        true,
                        "id",
                        &Some((key.0.clone(), key.1.clone(), 0)),
                        &mut h_cache,
                        &mut scroll_focus,
                        &mut retry,
                        1.0,
                    );
                    resp_rect = ui.min_rect();
                },
            );
            pane_rect = resp_rect;
        });
        assert!(
            pane_rect.height() >= body_h - 1.0,
            "lyrics scroller height {} should span full body_h {}",
            pane_rect.height(),
            body_h
        );
        assert!(out.shapes.len() > 10, "expected lyric + translation shapes");
        out.textures_delta.clear();
    }

    #[test]
    fn tab_selection_syncs_idle_mode_and_fullscreen_visibility() {
        let cfg = Config {
            idle_display: IdleDisplayMode::Mascot,
            hide_in_fullscreen: true,
            show_game_guide: true,
            ..Config::default()
        };

        assert!(visible_tabs(&cfg).contains(&IslandTab::GameGuide));
        assert_eq!(IslandTab::Overview.idle_mode_override(), None);
        assert_eq!(
            IslandTab::Music.idle_mode_override(),
            Some(IdleDisplayMode::Lyrics)
        );
        assert_eq!(
            IslandTab::Calendar.idle_mode_override(),
            Some(IdleDisplayMode::NextEvent)
        );
        assert_eq!(
            IslandTab::Pomodoro.idle_mode_override(),
            Some(IdleDisplayMode::Pomodoro)
        );
        assert_eq!(
            IslandTab::System.idle_mode_override(),
            Some(IdleDisplayMode::System)
        );
        assert_eq!(
            IslandTab::Battery.idle_mode_override(),
            Some(IdleDisplayMode::Battery)
        );
        for clock_tab in [
            IslandTab::Notifications,
            IslandTab::Controls,
            IslandTab::Screenshot,
            IslandTab::Todo,
            IslandTab::Discord,
            IslandTab::GameGuide,
        ] {
            assert_eq!(clock_tab.idle_mode_override(), Some(IdleDisplayMode::Clock));
        }

        let (_tx, rx) = mpsc::channel();
        let (l_tx, _l_rx) = mpsc::channel();
        let (m_tx, _m_rx) = mpsc::channel();
        let (c_tx, _c_rx) = mpsc::channel();
        let mut app = IslandApp::new(
            cfg,
            AppChannels {
                event_rx: rx,
                lyrics_req_tx: l_tx,
                media_cmd_tx: m_tx,
                calendar_cmd_tx: c_tx,
                ui_ctrl_rx: None,
                daemon_tx: None,
                sysmon_cmd_tx: None,
                controls_cmd_tx: None,
                controls_snap_rx: None,
            },
            None,
            false,
        );
        let video_fs = FullscreenState {
            exclusive: true,
            windowed: false,
            app_name: "mpv".into(),
            pid: None,
            is_game: false,
            xwayland: false,
            x11_window_id: None,
        };
        assert_eq!(app.effective_idle_mode(), IdleDisplayMode::Mascot);
        assert!(app.should_hide_active_fullscreen(&video_fs));

        app.active_tab = IslandTab::Music;
        assert_eq!(app.effective_idle_mode(), IdleDisplayMode::Lyrics);
        assert!(!app.should_hide_active_fullscreen(&video_fs));

        app.active_tab = IslandTab::Notifications;
        assert_eq!(app.effective_idle_mode(), IdleDisplayMode::Clock);
        assert!(!app.should_hide_active_fullscreen(&video_fs));
    }

    #[test]
    fn external_privacy_padding_stays_outside_pill_and_hides_in_expanded() {
        let mut cfg = Config {
            idle_display: IdleDisplayMode::Custom,
            idle_custom_modules: vec![
                IdlePillModule::Mascot,
                IdlePillModule::Clock,
                IdlePillModule::Temperature,
            ],
            ..Config::default()
        };
        let (_tx, rx) = mpsc::channel();
        let (l_tx, _l_rx) = mpsc::channel();
        let (m_tx, _m_rx) = mpsc::channel();
        let (c_tx, _c_rx) = mpsc::channel();
        let mut app = IslandApp::new(
            cfg.clone(),
            AppChannels {
                event_rx: rx,
                lyrics_req_tx: l_tx,
                media_cmd_tx: m_tx,
                calendar_cmd_tx: c_tx,
                ui_ctrl_rx: None,
                daemon_tx: None,
                sysmon_cmd_tx: None,
                controls_cmd_tx: None,
                controls_snap_rx: None,
            },
            None,
            false,
        );
        assert!(app.sysmon_should_poll());
        assert_eq!(app.external_privacy_padding(), (0.0, 0.0));

        app.system_metrics.mic_active = true;
        let (pad_x_one, _) = app.external_privacy_padding();
        assert!(pad_x_one > 20.0);

        app.system_metrics.camera_active = true;
        let (pad_x_both, _) = app.external_privacy_padding();
        assert!(pad_x_both > pad_x_one);

        app.privacy_badge_hovered = true;
        let (_, pad_y_tip) = app.external_privacy_padding();
        assert!(pad_y_tip > 20.0);

        // Expanded mode must not reserve privacy padding or paint beside Settings icon.
        app.state.visual = IslandVisualState::Expanded;
        assert_eq!(app.external_privacy_padding(), (0.0, 0.0));

        // Custom idle pill width scales with selected modules.
        cfg.idle_custom_modules = vec![IdlePillModule::Battery];
        let small_custom = app.custom_pill_target_size(1.0);
        app.config.idle_custom_modules.push(IdlePillModule::Network);
        app.config.idle_custom_modules.push(IdlePillModule::Usage);
        let wide_custom = app.custom_pill_target_size(1.0);
        assert!(wide_custom.x >= small_custom.x);
    }
}
