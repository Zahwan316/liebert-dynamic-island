use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Stroke,
    Vec2,
};

use crate::config::{
    Config, DockAllAppsGrouping, DockAllAppsLayout, DockColorMode, DockLauncherIcon,
    DockLayoutStyle, DockPinnedApp, DockPopupPosition, DockPosition, DockTheme, ThemeMode,
    WidgetColorSource,
};
use crate::controls::{ControlsCommand, dispatch_widget_control, read_shared_snapshot};
use crate::dock::{
    DockAppEntry, DockRunningApp, PowerAction, capture_window_preview_rgba, close_running_app,
    current_os_username, discover_installed_apps, discover_windows_taskbar_pinned_apps,
    focus_running_app, force_close_running_app, launch_app, launch_app_as_admin,
    list_dock_tray_items, list_running_apps, load_app_icon_rgba, matches_pinned,
    open_app_location, show_desktop,
};
use crate::platform::MediaCommand;
use crate::ui::desktop_clock::read_shared_widget_media;
use crate::ui::icons::{IconKind, paint_icon};

static SHARED_DOCK_NOTIFICATIONS: OnceLock<Mutex<HashMap<String, usize>>> = OnceLock::new();
static SHARED_DOCK_CALENDAR: OnceLock<Mutex<Vec<crate::calendar_types::CalendarEvent>>> =
    OnceLock::new();
static SHARED_MEDIA_TX: OnceLock<Mutex<Option<mpsc::Sender<MediaCommand>>>> = OnceLock::new();

#[allow(dead_code)]
pub fn update_shared_dock_calendar(events: Vec<crate::calendar_types::CalendarEvent>) {
    if let Ok(mut guard) = SHARED_DOCK_CALENDAR
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
    {
        *guard = events;
    }
}

fn read_shared_dock_calendar() -> Vec<crate::calendar_types::CalendarEvent> {
    SHARED_DOCK_CALENDAR
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}
static DOCK_OPEN_SETTINGS_REQ: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn request_dock_open_settings() {
    DOCK_OPEN_SETTINGS_REQ.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn take_dock_open_settings_request() -> bool {
    DOCK_OPEN_SETTINGS_REQ.swap(false, std::sync::atomic::Ordering::Relaxed)
}

pub fn update_shared_dock_notifications(counts: HashMap<String, usize>) {
    let lock = SHARED_DOCK_NOTIFICATIONS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(mut g) = lock.lock() {
        *g = counts;
    }
}

fn read_shared_dock_notifications() -> HashMap<String, usize> {
    SHARED_DOCK_NOTIFICATIONS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

pub fn register_shared_media_sender(tx: mpsc::Sender<MediaCommand>) {
    let lock = SHARED_MEDIA_TX.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = lock.lock() {
        *g = Some(tx);
    }
}

fn dispatch_shared_media_command(cmd: MediaCommand) {
    if let Some(lock) = SHARED_MEDIA_TX.get()
        && let Ok(g) = lock.lock()
        && let Some(tx) = g.as_ref()
    {
        let _ = tx.send(cmd);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockTrayPopupKind {
    Tray,
    Wifi,
    Sounds,
    Calendar,
}

#[derive(Clone)]
pub struct AllAppsContextMenu {
    pub app: DockAppEntry,
    pub pos: Pos2,
}

#[derive(Clone)]
pub struct DockContextMenu {
    pub name: String,
    pub exec: String,
    pub wm_class: String,
    pub icon_name: String,
    pub pinned_idx: Option<usize>,
    pub running_id: Option<String>,
    pub running_pid: u32,
    pub anchor_x: f32,
}

#[derive(Default)]
pub struct DockRuntimeState {
    pub running: Vec<DockRunningApp>,
    pub last_running_refresh: Option<Instant>,
    pub all_apps_open: bool,
    pub installed_apps: Option<Vec<DockAppEntry>>,
    pub app_search: String,
    pub app_search_focus_pending: bool,
    pub confirm_power: Option<PowerAction>,
    pub hovered_tooltip: Option<String>,
    pub hovered_slot: Option<usize>,
    pub hover_leave_since: Option<Instant>,
    pub last_preview_rect: Option<Rect>,
    pub last_bar_rect: Option<Rect>,
    pub last_menu_rect: Option<Rect>,
    pub hover_scales: Vec<f32>,
    pub hover_vels: Vec<f32>,
    pub hovered_anchor_x: f32,
    pub hovered_anchor_y: f32,
    pub preview_spring: f32,
    pub preview_vel: f32,
    pub last_preview_slot: Option<usize>,
    pub dock_menu_open: bool,
    pub dock_menu_anchor_x: f32,
    pub dock_menu_anim: f32,
    pub tray_popup: Option<DockTrayPopupKind>,
    pub tray_popup_anchor_x: f32,
    pub tray_popup_anim: f32,
    pub tray_popup_vel: f32,
    pub bar_w_spring: f32,
    pub bar_w_vel: f32,
    pub media_cover_scale: f32,
    pub media_cover_vel: f32,
    pub all_apps_ctx_menu: Option<AllAppsContextMenu>,
    pub all_apps_category: Option<String>,
    pub power_menu_open: bool,
    pub tray_bg_apps: Option<(Instant, Vec<DockAppEntry>)>,
    pub tray_ctx_app: Option<DockAppEntry>,
    pub auto_hide_reveal: f32,
    pub auto_hide_leave_since: Option<Instant>,
    pub context_menu: Option<DockContextMenu>,
    pub closing_context_menu: Option<DockContextMenu>,
    pub ctx_menu_anim: f32,
    pub taskbar_synced: bool,
    icon_cache: HashMap<String, Option<egui::TextureHandle>>,
    window_thumbs: HashMap<String, (Instant, egui::TextureHandle)>,
    media_cover_cache: Option<(String, egui::TextureHandle)>,
    cached_groups_key: Option<(String, DockAllAppsGrouping, usize)>,
    cached_groups: Vec<(String, Vec<usize>)>,
}

impl DockRuntimeState {
    pub fn refresh_running_if_due(&mut self, now: Instant) -> bool {
        let due = self
            .last_running_refresh
            .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(850));
        if !due {
            return false;
        }
        self.last_running_refresh = Some(now);
        let fresh = list_running_apps();
        // Preserve first-seen window order so activating/focusing an app never moves its dock icon.
        let mut by_id: HashMap<String, DockRunningApp> =
            fresh.into_iter().map(|w| (w.id.clone(), w)).collect();
        let mut ordered = Vec::with_capacity(by_id.len());
        for existing in &self.running {
            if let Some(updated) = by_id.remove(&existing.id) {
                ordered.push(updated);
            }
        }
        let mut remaining: Vec<DockRunningApp> = by_id.into_values().collect();
        remaining.sort_by(|a, b| a.id.cmp(&b.id));
        ordered.extend(remaining);
        if ordered != self.running {
            self.running = ordered;
            true
        } else {
            false
        }
    }

    pub fn ensure_installed_loaded(&mut self) {
        if self.installed_apps.is_none() {
            self.installed_apps = Some(discover_installed_apps());
        }
    }

    pub fn free_popup_cache(&mut self) {
        self.installed_apps = None;
        self.app_search.clear();
        self.all_apps_category = None;
        self.power_menu_open = false;
        self.confirm_power = None;
        self.last_preview_rect = None;
        self.cached_groups_key = None;
        self.cached_groups.clear();
    }

    pub fn clear_icon_cache(&mut self) {
        self.icon_cache.clear();
        self.window_thumbs.clear();
        self.media_cover_cache = None;
    }

    pub fn needs_animation_tick(&self) -> bool {
        (self.auto_hide_reveal > 0.01 && self.auto_hide_reveal < 0.99)
            || self.hover_leave_since.is_some()
            || self.auto_hide_leave_since.is_some()
            || self.hover_vels.iter().any(|v| v.abs() > 0.01)
            || self.hover_scales.iter().any(|s| (*s - 1.0).abs() > 0.01)
            || self.bar_w_vel.abs() > 0.5
            || self.tray_popup_vel.abs() > 0.01
            || (self.tray_popup.is_some() && (self.tray_popup_anim - 1.0).abs() > 0.01)
            || (self.tray_popup.is_none() && self.tray_popup_anim > 0.01)
            || (self.context_menu.is_some() && (self.ctx_menu_anim - 1.0).abs() > 0.01)
            || (self.context_menu.is_none() && self.ctx_menu_anim > 0.01)
            || self.closing_context_menu.is_some()
            || self.media_cover_vel.abs() > 0.01
            || (self.hovered_slot.is_some()
                && ((self.preview_spring - 1.0).abs() > 0.01 || self.preview_vel.abs() > 0.01))
    }

    fn get_or_load_icon(
        &mut self,
        ctx: &egui::Context,
        icon_name: &str,
        exec: &str,
        wm_class: &str,
        app_name: &str,
    ) -> Option<egui::TextureId> {
        let mut load_state = (usize::MAX, false);
        load_icon_from_cache(
            &mut self.icon_cache,
            ctx,
            icon_name,
            exec,
            wm_class,
            app_name,
            &mut load_state,
        )
    }

    fn get_or_capture_preview(
        &mut self,
        ctx: &egui::Context,
        window_id: &str,
    ) -> Option<egui::TextureId> {
        let now = Instant::now();
        if let Some((ts, tex)) = self.window_thumbs.get(window_id)
            && now.duration_since(*ts) < Duration::from_millis(900)
        {
            return Some(tex.id());
        }
        if let Some((w, h, rgba)) = capture_window_preview_rgba(window_id) {
            if self.window_thumbs.len() >= 24 {
                self.window_thumbs.clear();
            }
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            let tex = ctx.load_texture(
                format!("dock_win_prev_{window_id}"),
                img,
                egui::TextureOptions::LINEAR,
            );
            let id = tex.id();
            self.window_thumbs.insert(window_id.to_owned(), (now, tex));
            return Some(id);
        }
        // Keep last captured thumbnail when a window is minimized so overview remains visible!
        self.window_thumbs.get(window_id).map(|(_, tex)| tex.id())
    }
}

fn load_icon_from_cache(
    cache: &mut HashMap<String, Option<egui::TextureHandle>>,
    ctx: &egui::Context,
    icon_name: &str,
    exec: &str,
    wm_class: &str,
    app_name: &str,
    load_state: &mut (usize, bool),
) -> Option<egui::TextureId> {
    let key = if !icon_name.is_empty() {
        format!("i:{icon_name}")
    } else if !wm_class.is_empty() {
        format!("w:{wm_class}")
    } else {
        format!("n:{app_name}")
    };
    if let Some(entry) = cache.get(&key) {
        return entry.as_ref().map(|t| t.id());
    }
    if load_state.0 == 0 {
        load_state.1 = true;
        return None;
    }
    load_state.0 -= 1;
    if cache.len() >= 256 {
        cache.clear();
    }
    let tex = load_app_icon_rgba(icon_name, exec, wm_class, app_name).map(|(w, h, rgba)| {
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        ctx.load_texture(format!("dock_icon_{key}"), img, egui::TextureOptions::LINEAR)
    });
    let id = tex.as_ref().map(|t| t.id());
    cache.insert(key, tex);
    id
}

#[derive(Default)]
pub struct DockUiAction {
    pub toggle_all_apps: bool,
    pub config_changed: bool,
    pub focus_window: Option<String>,
    pub launch_exec: Option<String>,
    pub launch_as_admin: Option<String>,
    pub show_desktop: bool,
    pub power_action: Option<PowerAction>,
    pub open_settings: bool,
    pub open_task_manager: bool,
}

/// Opens (or toggles closed) the Dock and All Apps Search overlay when the Super/Windows key is tapped.
pub fn trigger_super_all_apps(state: &mut DockRuntimeState) {
    state.context_menu = None;
    state.dock_menu_open = false;
    state.tray_popup = None;
    state.all_apps_ctx_menu = None;
    state.auto_hide_reveal = 1.0;
    state.auto_hide_leave_since = None;
    if state.all_apps_open {
        state.all_apps_open = false;
        state.free_popup_cache();
    } else {
        state.all_apps_open = true;
        state.app_search_focus_pending = true;
        state.ensure_installed_loaded();
    }
}

/// Applies a `DockUiAction` consistently across Windows, Wayland, and X11 dock backends.
/// Returns `true` if `config` was modified and should be persisted.
pub fn apply_dock_ui_action(action: DockUiAction, state: &mut DockRuntimeState) -> bool {
    if action.toggle_all_apps {
        state.all_apps_open = !state.all_apps_open;
        if state.all_apps_open {
            state.app_search_focus_pending = true;
            state.ensure_installed_loaded();
            state.tray_popup = None;
            state.context_menu = None;
            state.dock_menu_open = false;
        } else {
            state.free_popup_cache();
            state.all_apps_ctx_menu = None;
        }
    }
    if let Some(id) = action.focus_window {
        focus_running_app(&id);
    }
    if let Some(exec) = action.launch_exec {
        launch_app(&exec);
    }
    if let Some(exec) = action.launch_as_admin {
        launch_app_as_admin(&exec);
    }
    if action.show_desktop {
        show_desktop();
    }
    if let Some(pwr) = action.power_action {
        crate::dock::execute_power_action(pwr);
    }
    if action.open_task_manager {
        crate::dock::open_task_manager();
    }
    if action.open_settings {
        request_dock_open_settings();
    }
    action.config_changed
}

struct DockPalette {
    is_light: bool,
    is_modernize: bool,
    bar_fill: Color32,
    glass_sheen: Color32,
    inner_border: Color32,
    popup_fill: Color32,
    accent: Color32,
    text: Color32,
    muted: Color32,
    divider: Color32,
}

impl DockPalette {
    fn resolve(config: &Config) -> Self {
        let is_light = match config.dock_color_mode {
            DockColorMode::Auto => config.theme_mode == ThemeMode::Light,
            DockColorMode::Dark => false,
            DockColorMode::Light => true,
        };
        let is_modernize = config.dock_theme == DockTheme::Modernize;
        let [ar, ag, ab] = config.accent_color;
        let default_accent = Color32::from_rgb(ar, ag, ab);
        let blur_alpha = if config.dock_blur_enabled {
            let s = config.dock_blur_strength.clamp(0.0, 1.0);
            (238.0 - s * 78.0).round() as u8
        } else {
            246
        };

        let (mut base_rgb, mut accent, text_rgb) = match config.dock_theme {
            DockTheme::Auto => {
                let [br, bg, bb, _] = config.bg_color;
                let [tr, tg, tb] = config.text_color;
                ([br, bg, bb], default_accent, [tr, tg, tb])
            }
            DockTheme::Modernize => {
                // Quickshell ii/end4-pC colLayer0 & colOnLayer0 matte tonal surface
                if is_light {
                    ([242, 244, 249], Color32::from_rgb(48, 108, 214), [24, 28, 36])
                } else {
                    ([23, 25, 31], Color32::from_rgb(138, 180, 248), [228, 231, 239])
                }
            }
            DockTheme::NotchPill => {
                // Dynamic Island signature obsidian notch-pill aesthetic (#040404 / #F2F2F2)
                if is_light {
                    ([245, 246, 250], default_accent, [18, 20, 26])
                } else {
                    ([4, 4, 4], default_accent, [242, 242, 242])
                }
            }
            DockTheme::MacOSGlass => {
                if is_light {
                    ([240, 244, 250], Color32::from_rgb(0, 122, 255), [22, 26, 34])
                } else {
                    ([28, 30, 38], Color32::from_rgb(72, 168, 255), [244, 246, 252])
                }
            }
            DockTheme::MacOSSonoma => {
                if is_light {
                    ([228, 236, 248], Color32::from_rgb(28, 114, 232), [20, 26, 38])
                } else {
                    ([22, 30, 44], Color32::from_rgb(96, 178, 255), [240, 245, 255])
                }
            }
            DockTheme::MinimalMatte => {
                if is_light {
                    ([246, 246, 248], Color32::from_rgb(44, 48, 58), [20, 22, 26])
                } else {
                    ([18, 19, 22], Color32::from_rgb(220, 224, 234), [240, 242, 246])
                }
            }
            DockTheme::ObsidianSmoke => {
                if is_light {
                    ([232, 234, 238], Color32::from_rgb(76, 86, 106), [24, 26, 32])
                } else {
                    ([12, 13, 16], Color32::from_rgb(138, 168, 255), [242, 244, 248])
                }
            }
            DockTheme::NordicFrost => {
                if is_light {
                    ([232, 240, 248], Color32::from_rgb(56, 126, 184), [34, 46, 62])
                } else {
                    ([36, 44, 58], Color32::from_rgb(136, 192, 208), [236, 239, 244])
                }
            }
            DockTheme::RoseQuartz => {
                if is_light {
                    ([250, 236, 242], Color32::from_rgb(208, 72, 122), [48, 24, 34])
                } else {
                    ([38, 22, 30], Color32::from_rgb(244, 132, 174), [252, 238, 244])
                }
            }
            DockTheme::CyberNeon => {
                if is_light {
                    ([234, 244, 252], Color32::from_rgb(0, 152, 212), [16, 28, 42])
                } else {
                    ([14, 18, 30], Color32::from_rgb(48, 232, 214), [232, 248, 255])
                }
            }
            DockTheme::EmeraldMist => {
                if is_light {
                    ([234, 248, 240], Color32::from_rgb(24, 148, 98), [18, 40, 30])
                } else {
                    ([16, 32, 26], Color32::from_rgb(86, 214, 156), [236, 250, 242])
                }
            }
            DockTheme::WarmSand => {
                if is_light {
                    ([248, 242, 232], Color32::from_rgb(184, 112, 38), [44, 34, 24])
                } else {
                    ([34, 28, 22], Color32::from_rgb(240, 178, 92), [248, 242, 232])
                }
            }
        };

        let dynamic_rgb = match config.dock_color_source {
            WidgetColorSource::Settings => None,
            WidgetColorSource::Wallpaper => crate::ui::desktop_clock::current_wallpaper_accent_rgb(),
            WidgetColorSource::MediaPlayer => crate::ui::desktop_clock::current_media_accent_rgb(),
        };
        if let Some([dr, dg, db]) = dynamic_rgb {
            accent = Color32::from_rgb(dr, dg, db);
            base_rgb = crate::ui::desktop_clock::derive_tinted_surface_rgb([dr, dg, db], is_light);
        }

        let bar_fill = if dynamic_rgb.is_some() {
            Color32::from_rgba_unmultiplied(base_rgb[0], base_rgb[1], base_rgb[2], blur_alpha)
        } else if config.custom_card_bg_enabled {
            let [cr, cg, cb, ca] = config.custom_card_bg_color;
            Color32::from_rgba_unmultiplied(cr, cg, cb, ca)
        } else {
            Color32::from_rgba_unmultiplied(base_rgb[0], base_rgb[1], base_rgb[2], blur_alpha)
        };
        let popup_fill = if dynamic_rgb.is_some() {
            Color32::from_rgba_unmultiplied(
                base_rgb[0],
                base_rgb[1],
                base_rgb[2],
                blur_alpha.max(228),
            )
        } else if config.custom_card_bg_enabled {
            let [cr, cg, cb, ca] = config.custom_card_bg_color;
            Color32::from_rgba_unmultiplied(cr, cg, cb, ca.max(228))
        } else {
            Color32::from_rgba_unmultiplied(
                base_rgb[0],
                base_rgb[1],
                base_rgb[2],
                blur_alpha.max(228),
            )
        };
        let glass_sheen = if is_light {
            Color32::from_rgba_unmultiplied(255, 255, 255, 92)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 22)
        };
        let inner_border = if config.dock_theme == DockTheme::NotchPill && !is_light {
            Color32::from_rgb(36, 36, 36)
        } else if is_modernize {
            if is_light {
                Color32::from_rgba_unmultiplied(24, 28, 36, 28)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 24)
            }
        } else if is_light {
            Color32::from_rgba_unmultiplied(255, 255, 255, 130)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 32)
        };
        let text = Color32::from_rgb(text_rgb[0], text_rgb[1], text_rgb[2]);
        let muted = if config.dock_theme == DockTheme::NotchPill && !is_light {
            Color32::from_rgb(138, 138, 138)
        } else {
            Color32::from_rgba_unmultiplied(text_rgb[0], text_rgb[1], text_rgb[2], 172)
        };
        let divider = if is_light {
            Color32::from_rgba_unmultiplied(24, 28, 36, 36)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 34)
        };

        Self {
            is_light,
            is_modernize,
            bar_fill,
            glass_sheen,
            inner_border,
            popup_fill,
            accent,
            text,
            muted,
            divider,
        }
    }
}

struct DockSlot {
    name: String,
    tooltip: String,
    windows: Vec<DockRunningApp>,
    pinned_idx: Option<usize>,
    exec: String,
    icon_name: String,
    wm_class: String,
}

fn collect_dock_slots(config: &Config, running: &[DockRunningApp]) -> (Vec<DockSlot>, usize) {
    let mut slots: Vec<DockSlot> = Vec::new();
    let mut matched_running: Vec<bool> = vec![false; running.len()];

    for (p_idx, pinned) in config.dock_pinned_apps.iter().enumerate() {
        let mut windows = Vec::new();
        for (r_idx, r) in running.iter().enumerate() {
            if !matched_running[r_idx] && matches_pinned(pinned, r) {
                matched_running[r_idx] = true;
                windows.push(r.clone());
            }
        }
        let tooltip = if windows.is_empty() {
            pinned.name.clone()
        } else if windows.len() == 1 {
            windows[0].app_name.clone()
        } else {
            format!("{} ({})", pinned.name, windows.len())
        };
        slots.push(DockSlot {
            name: pinned.name.clone(),
            tooltip,
            windows,
            pinned_idx: Some(p_idx),
            exec: pinned.exec.clone(),
            icon_name: pinned.icon_name.clone(),
            wm_class: pinned.wm_class.clone(),
        });
    }

    let pinned_count = slots.len();
    for (r_idx, r) in running.iter().enumerate() {
        if matched_running[r_idx] {
            continue;
        }
        if slots.len() >= 18 {
            break;
        }
        if let Some(existing) = slots[pinned_count..].iter_mut().find(|s| {
            (!s.wm_class.is_empty() && s.wm_class.eq_ignore_ascii_case(&r.wm_class))
                || s.name.eq_ignore_ascii_case(&r.app_name)
        }) {
            existing.windows.push(r.clone());
            existing.tooltip = format!("{} ({})", existing.name, existing.windows.len());
            continue;
        }
        slots.push(DockSlot {
            name: r.app_name.clone(),
            tooltip: r.app_name.clone(),
            windows: vec![r.clone()],
            pinned_idx: None,
            exec: r.exec.clone(),
            icon_name: String::new(),
            wm_class: r.wm_class.clone(),
        });
    }

    (slots, pinned_count)
}

pub fn estimate_dock_bar_size(config: &Config, state: &DockRuntimeState) -> Vec2 {
    let icon_sz = config.dock_icon_size.clamp(26.0, 52.0);
    let pad_x = config.dock_padding.clamp(6.0, 24.0);
    let gap = config.dock_item_margin.clamp(2.0, 18.0);
    let mag_extra = if config.dock_animation_enabled {
        (icon_sz * (config.dock_magnification.clamp(1.0, 1.5) - 1.0)).max(6.0)
    } else {
        4.0
    };
    let (slots, pinned_count) = collect_dock_slots(config, &state.running);
    let has_running_extra = slots.len() > pinned_count && pinned_count > 0;
    let total_items = 1 + slots.len();
    let div_extra = if config.dock_layout_style == DockLayoutStyle::MinimalCapsule {
        0.0
    } else {
        (if !slots.is_empty() { 12.0 } else { 0.0 })
            + if has_running_extra { 12.0 } else { 0.0 }
    };
    let is_vertical = matches!(config.dock_position, DockPosition::Left | DockPosition::Right);
    let tray_extra = if is_vertical {
        if config.dock_show_tray { 76.0 } else { 24.0 }
    } else if config.dock_show_tray {
        202.0
    } else {
        26.0
    };
    let media_extra = if config.dock_show_media {
        if is_vertical { 72.0 } else { 208.0 }
    } else {
        0.0
    };
    let split_extra = if config.dock_layout_style == DockLayoutStyle::SplitIsland {
        22.0
    } else if config.dock_layout_style == DockLayoutStyle::CyberRail {
        36.0
    } else {
        0.0
    };
    let pin_btn_extra = if config.dock_theme == DockTheme::Modernize {
        32.0
    } else {
        0.0
    };
    let deck_extra = if config.dock_layout_style == DockLayoutStyle::CommandDeck {
        10.0
    } else {
        0.0
    };
    let span = ((total_items as f32) * icon_sz
        + ((total_items.saturating_sub(1)) as f32) * gap
        + div_extra
        + tray_extra
        + media_extra
        + split_extra
        + pin_btn_extra
        + pad_x * 2.0
        + mag_extra)
        .max(260.0);

    if is_vertical {
        let bar_w = if config.dock_auto_hide && state.auto_hide_reveal < 0.05 && !state.all_apps_open
        {
            14.0
        } else {
            icon_sz + 22.0 + deck_extra + mag_extra * 0.5 + 210.0
        };
        return Vec2::new(bar_w.round(), span.clamp(160.0, 960.0).round());
    }

    let popup_headroom = if state.tray_popup.is_some() || state.tray_popup_anim > 0.02 {
        256.0
    } else if state.context_menu.is_some()
        || state.closing_context_menu.is_some()
        || state.dock_menu_open
    {
        232.0
    } else {
        168.0
    };
    let bar_h = if config.dock_auto_hide && state.auto_hide_reveal < 0.05 && !state.all_apps_open {
        14.0
    } else {
        icon_sz + 20.0 + deck_extra + mag_extra * 0.5 + popup_headroom
    };
    Vec2::new(span.clamp(140.0, 1440.0).round(), bar_h.round())
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn dock_active_input_rects(config: &Config, state: &DockRuntimeState, win_w: f32, win_h: f32) -> Vec<Rect> {
    if config.dock_auto_hide && state.auto_hide_reveal < 0.08 && !state.all_apps_open {
        return match config.dock_position {
            DockPosition::Bottom => vec![Rect::from_min_max(
                Pos2::new(((win_w - 140.0) * 0.5).max(0.0), (win_h - 12.0).max(0.0)),
                Pos2::new(((win_w + 140.0) * 0.5).min(win_w), win_h),
            )],
            DockPosition::Left => vec![Rect::from_min_max(
                Pos2::new(0.0, ((win_h - 140.0) * 0.5).max(0.0)),
                Pos2::new(12.0, ((win_h + 140.0) * 0.5).min(win_h)),
            )],
            DockPosition::Right => vec![Rect::from_min_max(
                Pos2::new((win_w - 12.0).max(0.0), ((win_h - 140.0) * 0.5).max(0.0)),
                Pos2::new(win_w, ((win_h + 140.0) * 0.5).min(win_h)),
            )],
        };
    }
    let mut rects = Vec::with_capacity(3);
    if let Some(br) = state.last_bar_rect {
        rects.push(br.expand(2.0));
    } else {
        let icon_sz = config.dock_icon_size.clamp(26.0, 52.0);
        let bar_t = icon_sz + 18.0;
        match config.dock_position {
            DockPosition::Bottom => rects.push(Rect::from_min_max(
                Pos2::new(0.0, (win_h - bar_t).max(0.0)),
                Pos2::new(win_w, win_h),
            )),
            DockPosition::Left => rects.push(Rect::from_min_max(
                Pos2::ZERO,
                Pos2::new(bar_t, win_h),
            )),
            DockPosition::Right => rects.push(Rect::from_min_max(
                Pos2::new((win_w - bar_t).max(0.0), 0.0),
                Pos2::new(win_w, win_h),
            )),
        }
    }
    if let Some(pr) = state.last_preview_rect {
        rects.push(pr.expand(2.0));
    }
    if let Some(mr) = state.last_menu_rect {
        rects.push(mr.expand(2.0));
    }
    rects
}

/// Computes the screen-space `(x, y)` position for the All Applications modal across all 12 positions.
pub fn compute_all_apps_popup_pos(
    config: &Config,
    screen_w: f32,
    screen_h: f32,
    dock_h: f32,
) -> Pos2 {
    let pw = ALL_APPS_POPUP_SIZE.x;
    let ph = ALL_APPS_POPUP_SIZE.y;
    let margin = 14.0;
    let max_x = (screen_w - pw - margin).max(margin);
    let max_y = (screen_h - ph - margin).max(margin);
    let above_y = (screen_h - dock_h - ph - 16.0).clamp(margin, max_y);
    let center_x = ((screen_w - pw) * 0.5).clamp(margin, max_x);
    let center_y = ((screen_h - ph) * 0.5).clamp(margin, max_y);

    if config.dock_popup_position == DockPopupPosition::AboveDock {
        let edge_off = config.dock_edge_margin.clamp(0.0, 64.0) + dock_h + 12.0;
        return match config.dock_position {
            DockPosition::Bottom => Pos2::new(center_x, above_y),
            DockPosition::Left => Pos2::new(edge_off.clamp(margin, max_x), center_y),
            DockPosition::Right => Pos2::new((screen_w - pw - edge_off).clamp(margin, max_x), center_y),
        };
    }

    match config.dock_popup_position {
        DockPopupPosition::AboveDock => Pos2::new(center_x, above_y),
        DockPopupPosition::CenterScreen => Pos2::new(center_x, center_y),
        DockPopupPosition::TopLeft => Pos2::new(margin, margin + 28.0),
        DockPopupPosition::TopCenter => Pos2::new(center_x, margin + 28.0),
        DockPopupPosition::TopRight => Pos2::new(max_x, margin + 28.0),
        DockPopupPosition::LeftCenter => Pos2::new(margin, center_y),
        DockPopupPosition::RightCenter => Pos2::new(max_x, center_y),
        DockPopupPosition::BottomLeft => Pos2::new(margin, max_y),
        DockPopupPosition::BottomRight => Pos2::new(max_x, max_y),
        DockPopupPosition::AboveLeft => Pos2::new(margin, above_y),
        DockPopupPosition::AboveRight => Pos2::new(max_x, above_y),
        DockPopupPosition::NearTopBar => Pos2::new(center_x, 68.0_f32.min(max_y)),
    }
}

pub fn render_dock_bar(
    ui: &mut egui::Ui,
    config: &mut Config,
    state: &mut DockRuntimeState,
) -> DockUiAction {
    let mut action = DockUiAction::default();
    if cfg!(windows) && config.dock_sync_windows_taskbar && !state.taskbar_synced {
        state.taskbar_synced = true;
        let taskbar_pins = discover_windows_taskbar_pinned_apps();
        for pin in taskbar_pins {
            let exists = config.dock_pinned_apps.iter().any(|p| {
                p.name.eq_ignore_ascii_case(&pin.name)
                    || (!p.wm_class.is_empty() && p.wm_class.eq_ignore_ascii_case(&pin.wm_class))
            });
            if !exists {
                config.dock_pinned_apps.push(pin);
                action.config_changed = true;
            }
        }
    }

    let pal = DockPalette::resolve(config);
    let canvas = ui.max_rect();
    let hidden_catch_rect = match config.dock_position {
        DockPosition::Bottom => Rect::from_center_size(
            Pos2::new(canvas.center().x, canvas.bottom() - 6.0),
            Vec2::new(196.0, 14.0),
        ),
        DockPosition::Left => Rect::from_center_size(
            Pos2::new(canvas.left() + 6.0, canvas.center().y),
            Vec2::new(14.0, 196.0),
        ),
        DockPosition::Right => Rect::from_center_size(
            Pos2::new(canvas.right() - 6.0, canvas.center().y),
            Vec2::new(14.0, 196.0),
        ),
    };
    let pointer_inside = if config.dock_auto_hide && state.auto_hide_reveal < 0.08 {
        ui.rect_contains_pointer(hidden_catch_rect.expand(4.0))
    } else {
        state
            .last_bar_rect
            .is_some_and(|r| ui.rect_contains_pointer(r.expand(6.0)))
            || state
                .last_preview_rect
                .is_some_and(|r| ui.rect_contains_pointer(r.expand(8.0)))
            || state
                .last_menu_rect
                .is_some_and(|r| ui.rect_contains_pointer(r.expand(6.0)))
    };
    let now = Instant::now();
    let want_shown = !config.dock_auto_hide
        || pointer_inside
        || state.all_apps_open
        || state.context_menu.is_some()
        || state.dock_menu_open
        || state.tray_popup.is_some();

    let keep_shown = if want_shown {
        state.auto_hide_leave_since = None;
        true
    } else {
        let leave_at = *state.auto_hide_leave_since.get_or_insert(now);
        let delay = Duration::from_millis(config.dock_auto_hide_delay_ms);
        if now.duration_since(leave_at) < delay {
            ui.ctx().request_repaint_after(Duration::from_millis(40));
            true
        } else {
            false
        }
    };

    let target_reveal = if keep_shown { 1.0 } else { 0.0 };
    if (state.auto_hide_reveal - target_reveal).abs() > 0.01 {
        state.auto_hide_reveal += (target_reveal - state.auto_hide_reveal) * 0.42;
        ui.ctx().request_repaint();
    } else {
        state.auto_hide_reveal = target_reveal;
    }

    let is_vertical = matches!(config.dock_position, DockPosition::Left | DockPosition::Right);
    if config.dock_auto_hide && state.auto_hide_reveal < 0.08 {
        // Near-invisible edge hit-catcher so Windows layered alpha & Wayland pointer catch hover immediately.
        let catch_rect = match config.dock_position {
            DockPosition::Bottom => Rect::from_center_size(
                Pos2::new(canvas.center().x, canvas.bottom() - 5.0),
                Vec2::new(180.0, 10.0),
            ),
            DockPosition::Left => Rect::from_center_size(
                Pos2::new(canvas.left() + 5.0, canvas.center().y),
                Vec2::new(10.0, 180.0),
            ),
            DockPosition::Right => Rect::from_center_size(
                Pos2::new(canvas.right() - 5.0, canvas.center().y),
                Vec2::new(10.0, 180.0),
            ),
        };
        ui.painter().rect_filled(
            catch_rect,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(0, 0, 0, 2),
        );
        // Subtle glowing edge indicator pill so user always knows where the dock lives
        let strip = match config.dock_position {
            DockPosition::Bottom => Rect::from_center_size(
                Pos2::new(canvas.center().x, canvas.bottom() - 4.0),
                Vec2::new(140.0, 4.5),
            ),
            DockPosition::Left => Rect::from_center_size(
                Pos2::new(canvas.left() + 4.0, canvas.center().y),
                Vec2::new(4.5, 140.0),
            ),
            DockPosition::Right => Rect::from_center_size(
                Pos2::new(canvas.right() - 4.0, canvas.center().y),
                Vec2::new(4.5, 140.0),
            ),
        };
        ui.painter()
            .rect_filled(strip, CornerRadius::same(3), pal.inner_border);
        let accent_dot = match config.dock_position {
            DockPosition::Bottom => Rect::from_center_size(
                Pos2::new(canvas.center().x, canvas.bottom() - 4.0),
                Vec2::new(36.0, 2.5),
            ),
            DockPosition::Left => Rect::from_center_size(
                Pos2::new(canvas.left() + 4.0, canvas.center().y),
                Vec2::new(2.5, 36.0),
            ),
            DockPosition::Right => Rect::from_center_size(
                Pos2::new(canvas.right() - 4.0, canvas.center().y),
                Vec2::new(2.5, 36.0),
            ),
        };
        ui.painter().rect_filled(
            accent_dot,
            CornerRadius::same(2),
            Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 150),
        );
        state.hovered_slot = None;
        state.hover_leave_since = None;
        state.hovered_tooltip = None;
        state.last_preview_rect = None;
        state.last_bar_rect = None;
        state.last_menu_rect = None;
        return action;
    }

    let layout_style = config.dock_layout_style;
    let raw_icon_sz = config.dock_icon_size.clamp(26.0, 52.0);
    let raw_pad_x = config.dock_padding.clamp(6.0, 24.0);
    let raw_gap = config.dock_item_margin.clamp(2.0, 18.0);
    let mag_max = if config.dock_animation_enabled {
        config.dock_magnification.clamp(1.0, 1.5)
    } else {
        1.0
    };

    let (slots, pinned_count) = collect_dock_slots(config, &state.running);
    if state.hover_scales.len() != slots.len() {
        state.hover_scales.resize(slots.len(), 1.0);
        state.hover_vels.resize(slots.len(), 0.0);
    }

    let deck_extra = if layout_style == DockLayoutStyle::CommandDeck {
        10.0
    } else {
        0.0
    };
    let bar_t = raw_icon_sz + 20.0 + deck_extra;
    let has_running_extra = slots.len() > pinned_count && pinned_count > 0;
    let show_dividers = !matches!(
        layout_style,
        DockLayoutStyle::MinimalCapsule | DockLayoutStyle::QuietCapsule
    );
    let total_items = 1 + slots.len();
    let div_extra = if show_dividers {
        (if !slots.is_empty() { 12.0 } else { 0.0 })
            + if has_running_extra { 12.0 } else { 0.0 }
    } else {
        0.0
    };
    let tray_extra = if is_vertical {
        if config.dock_show_tray { 76.0 } else { 24.0 }
    } else if config.dock_show_tray {
        202.0
    } else {
        26.0
    };
    let media_extra = if config.dock_show_media {
        if is_vertical { 72.0 } else { 208.0 }
    } else {
        0.0
    };
    let split_extra = match layout_style {
        DockLayoutStyle::SplitIsland | DockLayoutStyle::IslandGroups => 22.0,
        DockLayoutStyle::CyberRail | DockLayoutStyle::SignalRail => 36.0,
        DockLayoutStyle::MediaFocus => 46.0,
        DockLayoutStyle::TrayCluster => 18.0,
        DockLayoutStyle::Workbench => 10.0,
        _ => 0.0,
    };
    let pin_btn_extra = if pal.is_modernize { 32.0 } else { 0.0 };

    // Responsive fit: scale icon size & gap smoothly if many windows would exceed canvas span
    let fixed_extra = div_extra + tray_extra + media_extra + split_extra + pin_btn_extra + raw_pad_x * 2.0;
    let raw_items_span = (total_items as f32) * raw_icon_sz + ((total_items.saturating_sub(1)) as f32) * raw_gap;
    let max_canvas_span = if is_vertical { canvas.height() } else { canvas.width() };
    let max_items_span = (max_canvas_span - fixed_extra - 8.0).max(80.0);
    let fit_ratio = if raw_items_span > max_items_span && raw_items_span > 0.0 {
        (max_items_span / raw_items_span).clamp(0.55, 1.0)
    } else {
        1.0
    };
    let icon_sz = (raw_icon_sz * fit_ratio).max(20.0);
    let gap = (raw_gap * fit_ratio).max(2.0);
    let pad_x = raw_pad_x;

    let target_bar_span = ((total_items as f32) * icon_sz
        + ((total_items.saturating_sub(1)) as f32) * gap
        + fixed_extra)
        .min(max_canvas_span);

    let dt_bar = ui.input(|i| i.unstable_dt).clamp(0.004, 0.05);
    let bar_span = if config.dock_animation_enabled && !config.reduced_motion {
        if state.bar_w_spring <= 1.0 {
            state.bar_w_spring = target_bar_span;
            state.bar_w_vel = 0.0;
        } else {
            let disp = target_bar_span - state.bar_w_spring;
            if disp.abs() > 0.35 || state.bar_w_vel.abs() > 0.5 {
                let accel = disp * 340.0 - state.bar_w_vel * 26.0;
                state.bar_w_vel += accel * dt_bar;
                state.bar_w_spring = (state.bar_w_spring + state.bar_w_vel * dt_bar)
                    .clamp(80.0, max_canvas_span);
                ui.ctx().request_repaint();
            } else {
                state.bar_w_spring = target_bar_span;
                state.bar_w_vel = 0.0;
            }
        }
        state.bar_w_spring
    } else {
        state.bar_w_spring = target_bar_span;
        state.bar_w_vel = 0.0;
        target_bar_span
    };

    let bar_h = bar_t;
    let bar_w = bar_span;
    let bar_rect = match config.dock_position {
        DockPosition::Bottom => {
            let bx = canvas.center().x - bar_span * 0.5;
            let bb = (canvas.bottom() - 4.0).max(canvas.top() + bar_t);
            Rect::from_min_max(Pos2::new(bx, (bb - bar_t).max(canvas.top())), Pos2::new(bx + bar_span, bb))
        }
        DockPosition::Left => {
            let by = canvas.center().y - bar_span * 0.5;
            let bl = canvas.left() + 4.0;
            Rect::from_min_max(Pos2::new(bl, by.max(canvas.top())), Pos2::new((bl + bar_t).min(canvas.right()), (by + bar_span).min(canvas.bottom())))
        }
        DockPosition::Right => {
            let by = canvas.center().y - bar_span * 0.5;
            let br = (canvas.right() - 4.0).max(canvas.left() + bar_t);
            Rect::from_min_max(Pos2::new((br - bar_t).max(canvas.left()), by.max(canvas.top())), Pos2::new(br, (by + bar_span).min(canvas.bottom())))
        }
    };
    state.last_bar_rect = Some(bar_rect);

    // Background painting per DockLayoutStyle (10 distinct structural layouts)
    let cr_u8 = match layout_style {
        DockLayoutStyle::MinimalDark => 16,
        DockLayoutStyle::MinimalCapsule
        | DockLayoutStyle::MacOsFloating
        | DockLayoutStyle::QuietCapsule => {
            if config.dock_theme == DockTheme::NotchPill {
                ((bar_h * 0.5).round() as u8).clamp(14, 28)
            } else {
                config.dock_corner_radius.clamp(8.0, 28.0).round() as u8
            }
        }
        DockLayoutStyle::Windows11Taskbar
        | DockLayoutStyle::CompactShelf
        | DockLayoutStyle::CompactStack => 12,
        DockLayoutStyle::UbuntuEdge
        | DockLayoutStyle::CyberRail
        | DockLayoutStyle::SignalRail => 6,
        DockLayoutStyle::CommandDeck | DockLayoutStyle::Workbench => 16,
        DockLayoutStyle::NotchBay
        | DockLayoutStyle::NotchRibbon
        | DockLayoutStyle::SplitIsland
        | DockLayoutStyle::IslandGroups
        | DockLayoutStyle::BentoTiles
        | DockLayoutStyle::IconGarden
        | DockLayoutStyle::MediaFocus
        | DockLayoutStyle::TrayCluster
        | DockLayoutStyle::ActiveLedge => 14,
    };
    let bar_r = match layout_style {
        DockLayoutStyle::NotchBay | DockLayoutStyle::NotchRibbon => CornerRadius {
            nw: cr_u8,
            ne: cr_u8,
            sw: 0,
            se: 0,
        },
        _ => CornerRadius::same(cr_u8),
    };

    let p = ui.painter();
    match layout_style {
        DockLayoutStyle::SplitIsland
        | DockLayoutStyle::IslandGroups
        | DockLayoutStyle::BentoTiles
        | DockLayoutStyle::IconGarden
        | DockLayoutStyle::TrayCluster => {
            if layout_style == DockLayoutStyle::SplitIsland
                || layout_style == DockLayoutStyle::IslandGroups
            {
                let left_w = pad_x + icon_sz + 10.0;
                let right_w: f32 = if config.dock_show_media || config.dock_show_tray {
                    (media_extra + tray_extra + 14.0).min(bar_w * 0.48)
                } else {
                    0.0
                };
                let left_rect = Rect::from_min_max(bar_rect.min, Pos2::new(bar_rect.left() + left_w, bar_rect.bottom()));
                let center_left = left_rect.right() + 8.0;
                let center_right = if right_w > 0.0 { bar_rect.right() - right_w - 8.0 } else { bar_rect.right() };
                let center_rect = Rect::from_min_max(Pos2::new(center_left, bar_rect.top()), Pos2::new(center_right.max(center_left + 40.0), bar_rect.bottom()));
                for sub in [left_rect, center_rect] {
                    p.rect_filled(sub, CornerRadius::same(cr_u8), pal.bar_fill);
                    p.rect_stroke(sub, CornerRadius::same(cr_u8), Stroke::new(1.0, pal.inner_border), egui::StrokeKind::Inside);
                }
                if right_w > 0.0 {
                    let right_rect = Rect::from_min_max(Pos2::new(bar_rect.right() - right_w, bar_rect.top()), bar_rect.max);
                    p.rect_filled(right_rect, CornerRadius::same(cr_u8), pal.bar_fill);
                    p.rect_stroke(right_rect, CornerRadius::same(cr_u8), Stroke::new(1.0, pal.inner_border), egui::StrokeKind::Inside);
                }
                if layout_style == DockLayoutStyle::IslandGroups {
                    let gap = 8.0;
                    for (start, width) in [
                        (bar_rect.left() + left_w + 4.0, (bar_rect.width() - left_w - right_w - 16.0).max(40.0)),
                        (bar_rect.right() - right_w + gap, (right_w - gap).max(32.0)),
                    ] {
                        let group = Rect::from_min_size(
                            Pos2::new(start, bar_rect.top() + 2.0),
                            Vec2::new(width, (bar_rect.height() - 4.0).max(12.0)),
                        );
                        p.rect_filled(group, CornerRadius::same(9), pal.popup_fill);
                    }
                }
            } else {
                p.rect_filled(
                    bar_rect,
                    CornerRadius::same(cr_u8),
                    Color32::from_rgba_unmultiplied(pal.bar_fill.r(), pal.bar_fill.g(), pal.bar_fill.b(), 110),
                );
                if layout_style == DockLayoutStyle::TrayCluster && config.dock_show_tray {
                    let tray_w = 82.0_f32.min(bar_rect.width() * 0.35);
                    let tray_rect = Rect::from_min_max(
                        Pos2::new(bar_rect.right() - tray_w - 5.0, bar_rect.top() + 3.0),
                        Pos2::new(bar_rect.right() - 5.0, bar_rect.bottom() - 3.0),
                    );
                    p.rect_filled(tray_rect, CornerRadius::same(9), pal.popup_fill);
                }
            }
        }
        DockLayoutStyle::CompactShelf | DockLayoutStyle::CompactStack => {
            let shelf_rect = Rect::from_min_max(
                Pos2::new(bar_rect.left() + 6.0, bar_rect.bottom() - 16.0),
                Pos2::new(bar_rect.right() - 6.0, bar_rect.bottom()),
            );
            p.rect_filled(shelf_rect, CornerRadius::same(8), pal.bar_fill);
            p.rect_stroke(shelf_rect, CornerRadius::same(8), Stroke::new(1.0, pal.inner_border), egui::StrokeKind::Inside);
            if layout_style == DockLayoutStyle::CompactStack {
                p.line_segment(
                    [Pos2::new(shelf_rect.left() + 10.0, shelf_rect.top() + 3.0), Pos2::new(shelf_rect.right() - 10.0, shelf_rect.top() + 3.0)],
                    Stroke::new(1.0, pal.accent),
                );
            }
        }
        DockLayoutStyle::CyberRail | DockLayoutStyle::SignalRail => {
            p.rect_filled(bar_rect, bar_r, pal.bar_fill);
            p.line_segment(
                [Pos2::new(bar_rect.left() + 8.0, bar_rect.top() + 1.0), Pos2::new(bar_rect.right() - 8.0, bar_rect.top() + 1.0)],
                Stroke::new(if layout_style == DockLayoutStyle::SignalRail { 2.0 } else { 1.5 }, pal.accent),
            );
            p.line_segment(
                [Pos2::new(bar_rect.left() + 8.0, bar_rect.bottom() - 1.0), Pos2::new(bar_rect.right() - 8.0, bar_rect.bottom() - 1.0)],
                Stroke::new(1.0, pal.inner_border),
            );
        }
        _ => {
            crate::ui::desktop_clock::paint_styled_surface(
                p,
                bar_rect,
                bar_r,
                pal.bar_fill,
                pal.inner_border,
                pal.glass_sheen,
                pal.accent,
                config,
                config.dock_theme != DockTheme::NotchPill,
                0.85,
            );
            if layout_style == DockLayoutStyle::NotchRibbon {
                p.line_segment(
                    [Pos2::new(bar_rect.left() + 14.0, bar_rect.bottom() - 1.5), Pos2::new(bar_rect.right() - 14.0, bar_rect.bottom() - 1.5)],
                    Stroke::new(2.0, pal.accent),
                );
            }
            if layout_style == DockLayoutStyle::Workbench {
                p.line_segment(
                    [Pos2::new(bar_rect.left() + 10.0, bar_rect.top() + 4.0), Pos2::new(bar_rect.left() + 10.0, bar_rect.bottom() - 4.0)],
                    Stroke::new(2.0, pal.accent),
                );
            }
        }
    }

    // Subtle bottom dock indicator line so user always sees the dock anchor
    let indicator_rect = Rect::from_center_size(
        Pos2::new(bar_rect.center().x, canvas.bottom() - 1.5),
        Vec2::new((bar_rect.width() * 0.28).clamp(48.0, 130.0), 2.5),
    );
    p.rect_filled(
        indicator_rect,
        CornerRadius::same(2),
        Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 110),
    );

    // Right-click background detector for Windows-style Dock Context Menu
    let bar_bg_resp = ui.interact(bar_rect, ui.scope_id().with("dock_bar_bg_ctx"), Sense::click());

    let mut new_tooltip: Option<(String, Pos2)> = None;
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let pointer_axis = pointer_pos.map(|pos| if is_vertical { pos.y } else { pos.x });
    let bar_hovered = ui.rect_contains_pointer(bar_rect.expand2(Vec2::new(8.0, 14.0)));
    let mut animating = false;
    let mut hovered_slot_now: Option<(usize, f32)> = None;
    let mut opened_item_ctx_this_frame = false;
    let notif_map = read_shared_dock_notifications();

    ui.scope_builder(egui::UiBuilder::new().max_rect(bar_rect), |ui| {
        ui.set_clip_rect(bar_rect);
        let mut axis = if is_vertical {
            bar_rect.top() + pad_x
        } else {
            bar_rect.left() + pad_x
        };
        let cross_c = if is_vertical {
            bar_rect.center().x
        } else if matches!(layout_style, DockLayoutStyle::CommandDeck | DockLayoutStyle::Workbench) {
            bar_rect.center().y + 1.0
        } else {
            bar_rect.center().y - 1.5
        };
        let slot_center = |a: f32| -> Pos2 {
            if is_vertical {
                Pos2::new(cross_c, a)
            } else {
                Pos2::new(a, cross_c)
            }
        };

        if matches!(layout_style, DockLayoutStyle::CommandDeck | DockLayoutStyle::Workbench) && !is_vertical {
            ui.painter().text(
                Pos2::new(bar_rect.left() + pad_x, bar_rect.top() + 7.0),
                Align2::LEFT_CENTER,
                format!("{} ACTIVE", state.running.len()),
                FontId::monospace(8.5),
                pal.muted,
            );
        } else if layout_style == DockLayoutStyle::CyberRail {
            ui.painter().text(
                slot_center(axis + 12.0),
                Align2::CENTER_CENTER,
                format!("{:02}", state.running.len()),
                FontId::monospace(11.0),
                pal.accent,
            );
            axis += 28.0;
        }

        // Optional Modernize (Quickshell) Pin / Auto-hide button
        if pal.is_modernize {
            let pin_rect = Rect::from_center_size(slot_center(axis + 12.0), Vec2::splat(24.0));
            let pin_resp = ui
                .interact(
                    pin_rect,
                    ui.scope_id().with("dock_modernize_pin"),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let pinned_on = !config.dock_auto_hide;
            let pin_bg = if pinned_on {
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 52)
            } else if pin_resp.hovered() {
                pal.glass_sheen
            } else {
                Color32::TRANSPARENT
            };
            ui.painter()
                .rect_filled(pin_rect, CornerRadius::same(7), pin_bg);
            let pcol = if pinned_on { pal.accent } else { pal.muted };
            let pc = pin_rect.center();
            ui.painter()
                .circle_filled(Pos2::new(pc.x, pc.y - 2.5), 3.5, pcol);
            ui.painter().line_segment(
                [Pos2::new(pc.x, pc.y + 1.0), Pos2::new(pc.x, pc.y + 6.0)],
                Stroke::new(1.5, pcol),
            );
            if pin_resp.hovered() {
                new_tooltip = Some((
                    if pinned_on {
                        "Pinned (Click for Auto-Hide)".to_owned()
                    } else {
                        "Auto-Hide (Click to Pin)".to_owned()
                    },
                    pin_rect.center_top(),
                ));
            }
            if pin_resp.clicked() {
                config.dock_auto_hide = !config.dock_auto_hide;
                action.config_changed = true;
            }
            axis += 32.0;
        }

        // All Apps button
        let apps_rect = Rect::from_center_size(slot_center(axis + icon_sz * 0.5), Vec2::splat(icon_sz));
        let apps_resp = ui
            .interact(
                apps_rect,
                ui.scope_id().with("dock_all_apps_btn"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let apps_bg = if layout_style == DockLayoutStyle::MinimalDark {
            pal.accent
        } else if state.all_apps_open {
            Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 72)
        } else if apps_resp.hovered() {
            pal.glass_sheen
        } else if pal.is_light {
            Color32::from_rgba_unmultiplied(20, 24, 34, 16)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 16)
        };
        let apps_draw_rect = if apps_resp.hovered() && config.dock_animation_enabled {
            let off = match config.dock_position {
                DockPosition::Bottom => Vec2::new(0.0, -2.5),
                DockPosition::Left => Vec2::new(2.5, 0.0),
                DockPosition::Right => Vec2::new(-2.5, 0.0),
            };
            apps_rect.expand(2.0).translate(off)
        } else {
            apps_rect
        };
        let apps_cr = if layout_style == DockLayoutStyle::UbuntuEdge {
            6
        } else if layout_style == DockLayoutStyle::MinimalDark {
            12
        } else {
            (icon_sz * 0.28).round() as u8
        };
        ui.painter()
            .rect_filled(apps_draw_rect, CornerRadius::same(apps_cr), apps_bg);
        paint_launcher_icon(
            ui.painter(),
            apps_draw_rect.shrink(icon_sz * 0.24),
            config.dock_launcher_icon,
            if layout_style == DockLayoutStyle::MinimalDark {
                crate::ui::desktop_clock::contrast_fg(pal.accent)
            } else if state.all_apps_open {
                pal.accent
            } else {
                pal.text
            },
        );
        if layout_style == DockLayoutStyle::MinimalDark && !is_vertical {
            ui.painter().circle_filled(
                Pos2::new(apps_rect.center().x, bar_rect.bottom() - 4.0),
                2.0,
                pal.accent,
            );
        }
        if apps_resp.hovered() {
            new_tooltip = Some(("All Apps & Power".to_owned(), apps_draw_rect.center_top()));
        }
        if apps_resp.clicked() {
            state.context_menu = None;
            state.dock_menu_open = false;
            state.app_search_focus_pending = true;
            action.toggle_all_apps = true;
        }
        axis += icon_sz + gap;

        if layout_style == DockLayoutStyle::SplitIsland {
            axis += 10.0;
        } else if show_dividers && !slots.is_empty() {
            if !is_vertical {
                paint_dock_divider(ui.painter(), axis + 3.0, cross_c, icon_sz * 0.60, pal.divider);
            }
            axis += 12.0;
        }

        let dt = ui.input(|i| i.unstable_dt).clamp(0.004, 0.05);
        for (idx, slot) in slots.iter().enumerate() {
            if show_dividers && idx == pinned_count && pinned_count > 0 {
                if !is_vertical {
                    paint_dock_divider(ui.painter(), axis + 3.0, cross_c, icon_sz * 0.60, pal.divider);
                }
                axis += 12.0;
            }
            let center_axis = axis + icon_sz * 0.5;
            let target_scale = if config.dock_animation_enabled && bar_hovered {
                if let Some(pa) = pointer_axis {
                    let dist = (pa - center_axis).abs();
                    let radius = (icon_sz + gap) * 1.9;
                    if dist < radius {
                        let t = 1.0 - (dist / radius);
                        1.0 + (mag_max - 1.0) * (t * t)
                    } else {
                        1.0
                    }
                } else {
                    1.0
                }
            } else {
                1.0
            };

            // Bouncy damped spring animation
            let cur_scale = state.hover_scales[idx];
            let mut vel = state.hover_vels[idx];
            let next_scale = if config.dock_animation_enabled {
                let disp = target_scale - cur_scale;
                if disp.abs() > 0.004 || vel.abs() > 0.01 {
                    let stiffness = 260.0;
                    let damping = 16.5;
                    let accel = disp * stiffness - vel * damping;
                    vel += accel * dt;
                    let next = (cur_scale + vel * dt).clamp(0.88, mag_max + 0.16);
                    animating = true;
                    next
                } else {
                    vel = 0.0;
                    target_scale
                }
            } else {
                vel = 0.0;
                1.0
            };
            state.hover_scales[idx] = next_scale;
            state.hover_vels[idx] = vel;

            let item_center = slot_center(center_axis);
            let item_rect = Rect::from_center_size(item_center, Vec2::splat(icon_sz));
            // Slightly generous hit area so right-clicking slightly off-center or on a magnified
            // tile never falls through to the bar background menu (Windows & Linux).
            let hit_rect = item_rect.expand2(Vec2::new((gap * 0.30).min(4.0), 6.0));
            let resp = ui
                .interact(
                    hit_rect,
                    ui.scope_id().with(("dock_item", idx)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);

            let press_scale = if resp.is_pointer_button_down_on() { 0.89 } else { 1.0 };
            let lift = (next_scale - 1.0) * icon_sz * 0.45;
            let tile_center = match config.dock_position {
                DockPosition::Bottom => Pos2::new(item_center.x, item_center.y - lift),
                DockPosition::Left => Pos2::new(item_center.x + lift, item_center.y),
                DockPosition::Right => Pos2::new(item_center.x - lift, item_center.y),
            };
            let tile_rect = Rect::from_center_size(tile_center, Vec2::splat(icon_sz * next_scale * press_scale));

            if layout_style == DockLayoutStyle::BentoTiles {
                let bento_bg = if resp.hovered() {
                    pal.glass_sheen
                } else {
                    Color32::from_rgba_unmultiplied(pal.popup_fill.r(), pal.popup_fill.g(), pal.popup_fill.b(), 190)
                };
                ui.painter()
                    .rect_filled(tile_rect.expand(3.0), CornerRadius::same(10), bento_bg);
            } else if layout_style == DockLayoutStyle::MinimalDark {
                let (_, bcol) = crate::ui::desktop_clock::theme_border_spec(config, pal.inner_border);
                let tile_bg = if resp.hovered() {
                    pal.glass_sheen
                } else if pal.is_light {
                    Color32::from_rgba_unmultiplied(20, 24, 34, 14)
                } else {
                    Color32::from_rgb(30, 30, 34)
                };
                ui.painter()
                    .rect_filled(tile_rect, CornerRadius::same(12), tile_bg);
                if bcol.a() > 0 {
                    ui.painter().rect_stroke(
                        tile_rect,
                        CornerRadius::same(12),
                        Stroke::new(1.0, bcol),
                        egui::StrokeKind::Inside,
                    );
                }
            }

            let is_focused = slot.windows.iter().any(|r| r.focused);
            let tex_id = state.get_or_load_icon(
                ui.ctx(),
                &slot.icon_name,
                &slot.exec,
                &slot.wm_class,
                &slot.name,
            );
            paint_dock_app_tile(
                ui.painter(),
                tile_rect,
                &slot.name,
                tex_id,
                is_focused.then_some(pal.accent),
                resp.hovered(),
            );

            // Notification pill badge on top-right of app icon
            let notif_count = match_notification_count(slot, &notif_map);
            if notif_count > 0 {
                let badge_txt = if notif_count > 9 {
                    "9+".to_owned()
                } else {
                    notif_count.to_string()
                };
                let badge_w = if badge_txt.len() > 1 { 17.0 } else { 13.0 };
                let badge_rect = Rect::from_center_size(
                    Pos2::new(tile_rect.right() - 4.0, tile_rect.top() + 4.0),
                    Vec2::new(badge_w, 13.0),
                );
                ui.painter().rect_filled(
                    badge_rect,
                    CornerRadius::same(7),
                    Color32::from_rgb(235, 68, 76),
                );
                ui.painter().text(
                    badge_rect.center(),
                    Align2::CENTER_CENTER,
                    badge_txt,
                    FontId::monospace(8.0),
                    Color32::WHITE,
                );
            }

            // Active running indicator (styled per DockLayoutStyle)
            if !slot.windows.is_empty() && !is_vertical {
                let dot_col = if is_focused { pal.accent } else { pal.muted };
                match layout_style {
                    DockLayoutStyle::MinimalDark => {
                        ui.painter().circle_filled(
                            Pos2::new(item_center.x, bar_rect.bottom() - 4.0),
                            2.0,
                            dot_col,
                        );
                    }
                    DockLayoutStyle::Windows11Taskbar | DockLayoutStyle::UbuntuEdge => {
                        let line_w = if is_focused { 16.0 } else { 6.0 };
                        ui.painter().rect_filled(
                            Rect::from_center_size(
                                Pos2::new(item_center.x, bar_rect.bottom() - 3.5),
                                Vec2::new(line_w, 3.0),
                            ),
                            CornerRadius::same(2),
                            dot_col,
                        );
                    }
                    _ if pal.is_modernize => {
                        let count = slot.windows.len().min(3);
                        let dot_w = if is_focused { 10.0 } else { 4.0 };
                        let total_dw = (count as f32) * dot_w + ((count.saturating_sub(1)) as f32) * 3.0;
                        let mut dx = item_center.x - total_dw * 0.5;
                        for _ in 0..count {
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(dx, bar_rect.bottom() - 5.5),
                                    Vec2::new(dot_w, 3.5),
                                ),
                                CornerRadius::same(2),
                                dot_col,
                            );
                            dx += dot_w + 3.0;
                        }
                    }
                    _ => {
                        let dot_w = if is_focused {
                            10.0
                        } else if slot.windows.len() > 1 {
                            7.0
                        } else {
                            4.5
                        };
                        ui.painter().rect_filled(
                            Rect::from_center_size(
                                Pos2::new(item_center.x, bar_rect.bottom() - 4.5),
                                Vec2::new(dot_w, 3.0),
                            ),
                            CornerRadius::same(2),
                            dot_col,
                        );
                    }
                }
            } else if !slot.windows.is_empty() && is_vertical {
                let dot_col = if is_focused { pal.accent } else { pal.muted };
                let dot_x = if config.dock_position == DockPosition::Left {
                    bar_rect.left() + 3.5
                } else {
                    bar_rect.right() - 3.5
                };
                ui.painter().rect_filled(
                    Rect::from_center_size(Pos2::new(dot_x, item_center.y), Vec2::new(3.0, if is_focused { 12.0 } else { 5.0 })),
                    CornerRadius::same(2),
                    dot_col,
                );
            }

            if resp.hovered() {
                hovered_slot_now = Some((idx, center_axis));
                state.hovered_anchor_x = item_center.x;
                state.hovered_anchor_y = item_center.y;
                new_tooltip = Some((slot.tooltip.clone(), tile_rect.center_top()));
            }
            if resp.clicked() {
                state.hover_vels[idx] = 2.8;
                state.context_menu = None;
                state.dock_menu_open = false;
                if let Some(win) = slot
                    .windows
                    .iter()
                    .find(|w| w.focused)
                    .or_else(|| slot.windows.first())
                {
                    action.focus_window = Some(win.id.clone());
                } else if !slot.exec.is_empty() {
                    action.launch_exec = Some(slot.exec.clone());
                }
            }
            if resp.secondary_clicked() {
                opened_item_ctx_this_frame = true;
                state.dock_menu_open = false;
                state.tray_popup = None;
                state.closing_context_menu = None;
                state.ctx_menu_anim = 1.0;
                let primary_win = slot
                    .windows
                    .iter()
                    .find(|w| w.focused)
                    .or_else(|| slot.windows.first());
                state.context_menu = Some(DockContextMenu {
                    name: slot.name.clone(),
                    exec: slot.exec.clone(),
                    wm_class: slot.wm_class.clone(),
                    icon_name: slot.icon_name.clone(),
                    pinned_idx: slot.pinned_idx,
                    running_id: primary_win.map(|w| w.id.clone()),
                    running_pid: primary_win.map_or(0, |w| w.pid),
                    anchor_x: item_center.x,
                });
                ui.ctx().request_repaint();
            }

            axis += icon_sz + gap;
        }

        // Integrated Dock Media Widget Wing (album cover, track info, controls, interactive progress bar)
        if config.dock_show_media && !is_vertical && axis + 140.0 <= bar_rect.right() - pad_x + 4.0 {
            if show_dividers {
                paint_dock_divider(ui.painter(), axis + 3.0, cross_c, icon_sz * 0.60, pal.divider);
                axis += 12.0;
            }
            let media_w = 196.0_f32.min((bar_rect.right() - pad_x - axis - tray_extra).max(120.0));
            let media_rect = Rect::from_center_size(
                Pos2::new(axis + media_w * 0.5, cross_c),
                Vec2::new(media_w, icon_sz.max(32.0)),
            );
            if layout_style == DockLayoutStyle::MinimalDark {
                let (_, bcol) = crate::ui::desktop_clock::theme_border_spec(config, pal.inner_border);
                let pill_fill = if pal.is_light {
                    Color32::from_rgba_unmultiplied(20, 24, 34, 14)
                } else {
                    Color32::from_rgb(30, 30, 34)
                };
                ui.painter().rect_filled(media_rect, CornerRadius::same(12), pill_fill);
                if bcol.a() > 0 {
                    ui.painter().rect_stroke(
                        media_rect,
                        CornerRadius::same(12),
                        Stroke::new(1.0, bcol),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            render_dock_media_wing(ui, media_rect.shrink2(Vec2::new(if layout_style == DockLayoutStyle::MinimalDark { 6.0 } else { 0.0 }, 0.0)), state, &pal, config.reduced_motion);
            axis += media_w + 6.0;
        }

        // Right System Controls (^ Tray, WiFi, Sound, Clock & Date) + Show Desktop
        if config.dock_show_tray && !is_vertical && axis + 80.0 <= bar_rect.right() {
            if show_dividers {
                paint_dock_divider(ui.painter(), axis + 3.0, cross_c, icon_sz * 0.60, pal.divider);
                axis += 12.0;
            }
            let snap = read_shared_snapshot();

            // 1) Tray Overflow Chevron (^)
            let chev_rect = Rect::from_center_size(Pos2::new(axis + 10.0, cross_c), Vec2::splat(22.0));
            let chev_resp = ui
                .interact(chev_rect, ui.scope_id().with("dock_tray_chev"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let chev_active = state.tray_popup == Some(DockTrayPopupKind::Tray);
            if chev_active || chev_resp.hovered() {
                ui.painter().rect_filled(chev_rect, CornerRadius::same(6), pal.glass_sheen);
            }
            if chev_resp.hovered() {
                new_tooltip = Some(("System Tray".to_owned(), chev_rect.center_top()));
            }
            let cc = chev_rect.center();
            let chev_col = if chev_active { pal.accent } else { pal.text };
            ui.painter().line_segment(
                [Pos2::new(cc.x - 4.0, cc.y + 1.8), Pos2::new(cc.x, cc.y - 2.2)],
                Stroke::new(1.5, chev_col),
            );
            ui.painter().line_segment(
                [Pos2::new(cc.x, cc.y - 2.2), Pos2::new(cc.x + 4.0, cc.y + 1.8)],
                Stroke::new(1.5, chev_col),
            );
            if chev_resp.clicked() {
                state.context_menu = None;
                state.dock_menu_open = false;
                if chev_active {
                    state.tray_popup = None;
                } else {
                    state.tray_popup = Some(DockTrayPopupKind::Tray);
                    state.tray_popup_anchor_x = chev_rect.center().x;
                    state.tray_popup_anim = 0.05;
                }
            }
            axis += 24.0;

            // 2) WiFi button
            let wifi_rect = Rect::from_center_size(Pos2::new(axis + 10.0, cross_c), Vec2::splat(22.0));
            let wifi_resp = ui
                .interact(wifi_rect, ui.scope_id().with("dock_tray_wifi"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let wifi_active = state.tray_popup == Some(DockTrayPopupKind::Wifi);
            if wifi_active || wifi_resp.hovered() {
                ui.painter().rect_filled(wifi_rect, CornerRadius::same(6), pal.glass_sheen);
            }
            if wifi_resp.hovered() {
                let lbl = snap
                    .wifi_active_ssid
                    .clone()
                    .unwrap_or_else(|| if snap.wifi_enabled { "Wi-Fi".to_owned() } else { "Wi-Fi Off".to_owned() });
                new_tooltip = Some((lbl, wifi_rect.center_top()));
            }
            let wifi_col = if wifi_active || snap.wifi_enabled {
                pal.text
            } else {
                pal.muted
            };
            paint_icon(ui.painter(), wifi_rect.shrink(4.0), IconKind::Wifi, wifi_col);
            if wifi_resp.clicked() {
                state.context_menu = None;
                state.dock_menu_open = false;
                if wifi_active {
                    state.tray_popup = None;
                } else {
                    state.tray_popup = Some(DockTrayPopupKind::Wifi);
                    state.tray_popup_anchor_x = wifi_rect.center().x;
                    state.tray_popup_anim = 0.05;
                    dispatch_widget_control(ControlsCommand::RefreshWifi);
                }
            }
            axis += 24.0;

            // 3) Sound button
            let snd_rect = Rect::from_center_size(Pos2::new(axis + 10.0, cross_c), Vec2::splat(22.0));
            let snd_resp = ui
                .interact(snd_rect, ui.scope_id().with("dock_tray_sound"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let snd_active = state.tray_popup == Some(DockTrayPopupKind::Sounds);
            if snd_active || snd_resp.hovered() {
                ui.painter().rect_filled(snd_rect, CornerRadius::same(6), pal.glass_sheen);
            }
            if snd_resp.hovered() {
                let lbl = if snap.muted {
                    "Muted".to_owned()
                } else {
                    format!("Volume: {}%", snap.volume_pct)
                };
                new_tooltip = Some((lbl, snd_rect.center_top()));
            }
            let snd_col = if snd_active {
                pal.accent
            } else if snap.muted {
                pal.muted
            } else {
                pal.text
            };
            paint_icon(ui.painter(), snd_rect.shrink(4.0), IconKind::Volume, snd_col);
            if snd_resp.clicked() {
                state.context_menu = None;
                state.dock_menu_open = false;
                if snd_active {
                    state.tray_popup = None;
                } else {
                    state.tray_popup = Some(DockTrayPopupKind::Sounds);
                    state.tray_popup_anchor_x = snd_rect.center().x;
                    state.tray_popup_anim = 0.05;
                    dispatch_widget_control(ControlsCommand::RefreshAudioOutputs);
                }
            }
            axis += 26.0;

            // 4) Clock & Date (12:00 / 11 September 2026) — click to open Calendar & Activities
            if axis + 78.0 <= bar_rect.right() - 22.0 {
                let now_local = chrono::Local::now();
                let time_str = now_local.format("%H:%M").to_string();
                let date_str = now_local.format("%-d %b %Y").to_string();
                let clock_rect = Rect::from_center_size(
                    Pos2::new(axis + 38.0, cross_c),
                    Vec2::new(76.0, 28.0),
                );
                let clock_resp = ui
                    .interact(clock_rect, ui.scope_id().with("dock_clock_btn"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let cal_active = state.tray_popup == Some(DockTrayPopupKind::Calendar);
                if cal_active || clock_resp.hovered() {
                    ui.painter()
                        .rect_filled(clock_rect, CornerRadius::same(7), pal.glass_sheen);
                }
                if clock_resp.hovered() {
                    new_tooltip = Some(("Calendar & Activities".to_owned(), clock_rect.center_top()));
                }
                ui.painter().text(
                    Pos2::new(clock_rect.center().x, clock_rect.center().y - 5.5),
                    Align2::CENTER_CENTER,
                    time_str,
                    FontId::proportional(11.0),
                    if cal_active { pal.accent } else { pal.text },
                );
                ui.painter().text(
                    Pos2::new(clock_rect.center().x, clock_rect.center().y + 6.5),
                    Align2::CENTER_CENTER,
                    date_str,
                    FontId::proportional(8.0),
                    pal.muted,
                );
                if clock_resp.clicked() {
                    state.context_menu = None;
                    state.dock_menu_open = false;
                    if cal_active {
                        state.tray_popup = None;
                    } else {
                        state.tray_popup = Some(DockTrayPopupKind::Calendar);
                        state.tray_popup_anchor_x = clock_rect.center().x;
                        state.tray_popup_anim = 0.05;
                    }
                }
                axis += 78.0;
            }
        }

        // 5) Show Desktop button (always accessible at the far end of the horizontal dock)
        if !is_vertical {
            let sd_x = (bar_rect.right() - pad_x - 8.0).clamp(bar_rect.left() + 12.0, bar_rect.right() - 8.0);
            let sd_rect = Rect::from_center_size(
                Pos2::new(sd_x, cross_c),
                Vec2::new(15.0, (icon_sz * 0.72).clamp(20.0, 30.0)),
            );
            let sd_resp = ui
                .interact(sd_rect, ui.scope_id().with("dock_show_desktop_btn"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let press_s = if sd_resp.is_pointer_button_down_on() { 0.90 } else { 1.0 };
            let sd_draw = Rect::from_center_size(sd_rect.center(), sd_rect.size() * press_s);
            let sd_fill = if sd_resp.hovered() {
                pal.glass_sheen
            } else {
                Color32::from_rgba_unmultiplied(pal.text.r(), pal.text.g(), pal.text.b(), 16)
            };
            let sd_cr = if layout_style == DockLayoutStyle::MinimalDark { 10 } else { 5 };
            let (_, sd_bc) = crate::ui::desktop_clock::theme_border_spec(config, pal.inner_border);
            ui.painter().rect_filled(sd_draw, CornerRadius::same(sd_cr), sd_fill);
            if sd_bc.a() > 0 {
                ui.painter().rect_stroke(
                    sd_draw,
                    CornerRadius::same(sd_cr),
                    Stroke::new(1.0, sd_bc),
                    egui::StrokeKind::Inside,
                );
            }
            let sdc = sd_draw.center();
            ui.painter().rect_stroke(
                Rect::from_center_size(sdc, Vec2::new(7.0, 5.5)),
                CornerRadius::same(1),
                Stroke::new(1.0, if sd_resp.hovered() { pal.accent } else { pal.muted }),
                egui::StrokeKind::Inside,
            );
            if sd_resp.hovered() {
                new_tooltip = Some(("Show Desktop".to_owned(), sd_rect.center_top()));
            }
            if sd_resp.clicked() {
                action.show_desktop = true;
            }
        }
        let _ = axis;
    });

    if !opened_item_ctx_this_frame && bar_bg_resp.secondary_clicked() {
        state.context_menu = None;
        state.dock_menu_open = !state.dock_menu_open;
        state.dock_menu_anchor_x = ui
            .input(|i| i.pointer.interact_pos())
            .map_or(bar_rect.center().x, |pos| pos.x);
    }

    if animating {
        ui.ctx().request_repaint();
    }

    // Hover tracking with 350ms bridge delay; keeps overview alive while pointer is pressed so click never misses.
    let pointer_down = ui.input(|i| i.pointer.primary_down());
    if let Some((idx, cx)) = hovered_slot_now {
        if state.last_preview_slot != Some(idx) {
            state.last_preview_slot = Some(idx);
            state.preview_spring = 0.62;
            state.preview_vel = 4.2;
            ui.ctx().request_repaint();
        }
        state.hovered_slot = Some(idx);
        state.hovered_anchor_x = cx;
        state.hovered_anchor_y = bar_rect.center().y;
        state.hover_leave_since = None;
    } else {
        let over_preview = state
            .last_preview_rect
            .is_some_and(|r| ui.rect_contains_pointer(r.expand(12.0)));
        if over_preview || (pointer_down && state.hovered_slot.is_some()) {
            state.hover_leave_since = None;
        } else if state.hovered_slot.is_some() {
            let leave_at = *state.hover_leave_since.get_or_insert(now);
            if now.duration_since(leave_at) < Duration::from_millis(350) {
                ui.ctx().request_repaint_after(Duration::from_millis(40));
            } else {
                state.hovered_slot = None;
                state.last_preview_slot = None;
                state.hover_leave_since = None;
                state.last_preview_rect = None;
            }
        }
    }

    // 1a) Right-click Dock Context Menu (Task Manager, Dock Settings, All Apps, Media, Auto-Hide)
    let mut close_dock_menu = false;
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close_dock_menu = true;
    }
    let dt_menu = ui.input(|i| i.unstable_dt).clamp(0.004, 0.05);
    let target_dock_menu = if state.dock_menu_open { 1.0 } else { 0.0 };
    if (state.dock_menu_anim - target_dock_menu).abs() > 0.01 {
        let step = (dt_menu * 8.0).min(1.0);
        state.dock_menu_anim += (target_dock_menu - state.dock_menu_anim) * step;
        ui.ctx().request_repaint();
    } else {
        state.dock_menu_anim = target_dock_menu;
    }
    if state.dock_menu_open || state.dock_menu_anim > 0.02 {
        let t = state.dock_menu_anim.clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let menu_w = 188.0;
        let menu_h = 148.0;
        let mx = (state.dock_menu_anchor_x - menu_w * 0.5).clamp(
            canvas.left() + 4.0,
            (canvas.right() - menu_w - 4.0).max(canvas.left() + 4.0),
        );
        let my_base = (bar_rect.top() - menu_h - 6.0).max(canvas.top() + 2.0);
        let my = my_base + (1.0 - ease) * 8.0;
        let menu_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(menu_w, menu_h));
        if state.dock_menu_open {
            state.last_menu_rect = Some(menu_rect);
        }
        let fade = |c: Color32| -> Color32 {
            Color32::from_rgba_unmultiplied(
                c.r(),
                c.g(),
                c.b(),
                ((c.a() as f32) * ease).round().clamp(0.0, 255.0) as u8,
            )
        };
        ui.painter()
            .rect_filled(menu_rect, CornerRadius::same(12), fade(pal.popup_fill));
        ui.painter().rect_stroke(
            menu_rect,
            CornerRadius::same(12),
            Stroke::new(1.0, fade(pal.inner_border)),
            egui::StrokeKind::Inside,
        );
        let inner = menu_rect.shrink(6.0);
        if state.dock_menu_open {
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.set_clip_rect(inner);
                ui.spacing_mut().item_spacing.y = 2.0;
                if dock_menu_item_with_icon(ui, IconKind::Cpu, "Task Manager", fade(pal.text), fade(pal.glass_sheen)) {
                    action.open_task_manager = true;
                    close_dock_menu = true;
                }
                if dock_menu_item_with_icon(ui, IconKind::Settings, "Dock Settings", fade(pal.text), fade(pal.glass_sheen)) {
                    action.open_settings = true;
                    close_dock_menu = true;
                }
                if dock_menu_item_with_icon(ui, IconKind::Home, "All Applications", fade(pal.text), fade(pal.glass_sheen)) {
                    action.toggle_all_apps = true;
                    close_dock_menu = true;
                }
                let media_lbl = if config.dock_show_media {
                    "Hide Media Widget"
                } else {
                    "Show Media Widget"
                };
                if dock_menu_item_with_icon(ui, IconKind::MusicNote, media_lbl, fade(pal.accent), fade(pal.glass_sheen)) {
                    config.dock_show_media = !config.dock_show_media;
                    action.config_changed = true;
                    close_dock_menu = true;
                }
                let hide_lbl = if config.dock_auto_hide {
                    "Disable Auto-Hide"
                } else {
                    "Enable Auto-Hide"
                };
                if dock_menu_item_with_icon(ui, IconKind::Moon, hide_lbl, fade(pal.muted), fade(pal.glass_sheen)) {
                    config.dock_auto_hide = !config.dock_auto_hide;
                    action.config_changed = true;
                    close_dock_menu = true;
                }
            });
            if ui.input(|i| i.pointer.any_click())
                && !ui.rect_contains_pointer(menu_rect)
                && !bar_hovered
            {
                close_dock_menu = true;
            }
        }
    }
    if close_dock_menu {
        state.dock_menu_open = false;
    }

    // 1b) Right-click App Context Menu (with icons!)
    let mut close_menu = false;
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close_menu = true;
    }
    if !state.dock_menu_open {
        state.last_menu_rect = None;
    }
    let target_ctx_menu = if state.context_menu.is_some() { 1.0 } else { 0.0 };
    if (state.ctx_menu_anim - target_ctx_menu).abs() > 0.01 {
        let step = (dt_menu * 8.5).min(1.0);
        state.ctx_menu_anim += (target_ctx_menu - state.ctx_menu_anim) * step;
        ui.ctx().request_repaint();
    } else {
        state.ctx_menu_anim = target_ctx_menu;
        if state.context_menu.is_none() {
            state.closing_context_menu = None;
        }
    }
    let active_ctx_menu = state
        .context_menu
        .clone()
        .or_else(|| (state.ctx_menu_anim > 0.02).then(|| state.closing_context_menu.clone()).flatten());
    if let Some(menu) = active_ctx_menu {
        let t = state.ctx_menu_anim.clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - t).powi(3);
        let fade = |c: Color32| -> Color32 {
            Color32::from_rgba_unmultiplied(
                c.r(),
                c.g(),
                c.b(),
                ((c.a() as f32) * ease).round().clamp(0.0, 255.0) as u8,
            )
        };
        let menu_w = 198.0_f32.min((canvas.width() - 8.0).max(140.0));
        let mut item_count = 1usize; // Pin/Unpin
        if !menu.exec.is_empty() {
            item_count += 3; // Open, Run as Admin, Open File Location
        }
        if menu.running_id.is_some() {
            item_count += 3; // Focus, Close, Force Close
        }
        let natural_h = 14.0 + (item_count as f32) * 26.0;
        let menu_h = natural_h.min((canvas.height() - 8.0).max(60.0));
        let mx = (menu.anchor_x - menu_w * 0.5).clamp(
            canvas.left() + 4.0,
            (canvas.right() - menu_w - 4.0).max(canvas.left() + 4.0),
        );
        let my_base = if is_vertical {
            (bar_rect.center().y - menu_h * 0.5).clamp(
                canvas.top() + 2.0,
                (canvas.bottom() - menu_h - 2.0).max(canvas.top() + 2.0),
            )
        } else {
            (bar_rect.top() - menu_h - 6.0).clamp(
                canvas.top() + 2.0,
                (canvas.bottom() - menu_h - 2.0).max(canvas.top() + 2.0),
            )
        };
        let mx = if config.dock_position == DockPosition::Left {
            (bar_rect.right() + 6.0).clamp(
                canvas.left() + 4.0,
                (canvas.right() - menu_w - 4.0).max(canvas.left() + 4.0),
            )
        } else if config.dock_position == DockPosition::Right {
            (bar_rect.left() - menu_w - 6.0).clamp(
                canvas.left() + 4.0,
                (canvas.right() - menu_w - 4.0).max(canvas.left() + 4.0),
            )
        } else {
            mx
        };
        let my = my_base + (1.0 - ease) * 8.0;
        let menu_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(menu_w, menu_h));
        if state.context_menu.is_some() {
            state.last_menu_rect = Some(menu_rect);
        }
        crate::ui::desktop_clock::paint_styled_surface(
            ui.painter(),
            menu_rect,
            CornerRadius::same(12),
            fade(pal.popup_fill),
            fade(pal.inner_border),
            fade(pal.glass_sheen),
            fade(pal.accent),
            config,
            true,
            0.85 * ease,
        );

        let inner = menu_rect.shrink(6.0);
        if state.context_menu.is_some() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close_menu = true;
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.set_clip_rect(inner);
                egui::ScrollArea::vertical()
                    .id_salt("dock_ctx_menu_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if !menu.exec.is_empty()
                    && dock_menu_item_with_icon(ui, IconKind::Play, "Open / Run", fade(pal.text), fade(pal.glass_sheen))
                {
                    action.launch_exec = Some(menu.exec.clone());
                    close_menu = true;
                }
                if !menu.exec.is_empty()
                    && dock_menu_item_with_icon(ui, IconKind::Star, "Run as Administrator", fade(pal.accent), fade(pal.glass_sheen))
                {
                    action.launch_as_admin = Some(menu.exec.clone());
                    close_menu = true;
                }
                if let Some(rid) = &menu.running_id
                    && dock_menu_item_with_icon(ui, IconKind::Monitor, "Focus Window", fade(pal.text), fade(pal.glass_sheen))
                {
                    action.focus_window = Some(rid.clone());
                    close_menu = true;
                }
                let pin_label = if menu.pinned_idx.is_some() {
                    "Unpin from Dock"
                } else {
                    "Pin to Dock"
                };
                if dock_menu_item_with_icon(ui, IconKind::Star, pin_label, fade(pal.text), fade(pal.glass_sheen)) {
                    if let Some(p_idx) = menu.pinned_idx {
                        if p_idx < config.dock_pinned_apps.len() {
                            config.dock_pinned_apps.remove(p_idx);
                            action.config_changed = true;
                        }
                    } else {
                        config.dock_pinned_apps.push(DockPinnedApp {
                            name: menu.name.clone(),
                            exec: menu.exec.clone(),
                            icon_name: menu.icon_name.clone(),
                            wm_class: menu.wm_class.clone(),
                        });
                        action.config_changed = true;
                    }
                    close_menu = true;
                }
                if !menu.exec.is_empty()
                    && dock_menu_item_with_icon(ui, IconKind::Disk, "Open File Location", fade(pal.muted), fade(pal.glass_sheen))
                {
                    open_app_location(&menu.exec);
                    close_menu = true;
                }
                if let Some(rid) = &menu.running_id {
                    if dock_menu_item_with_icon(ui, IconKind::Close, "Close Window", fade(pal.text), fade(pal.glass_sheen)) {
                        close_running_app(rid);
                        state.last_running_refresh = None;
                        close_menu = true;
                    }
                    if dock_menu_item_with_icon(
                        ui,
                        IconKind::Stop,
                        "Force Close (Kill)",
                        fade(Color32::from_rgb(240, 102, 108)),
                        fade(pal.glass_sheen),
                    ) {
                        force_close_running_app(menu.running_pid, rid);
                        state.last_running_refresh = None;
                        close_menu = true;
                    }
                }
                });
            });

            if !opened_item_ctx_this_frame
                && ui.input(|i| i.pointer.primary_clicked())
                && !ui.rect_contains_pointer(menu_rect)
            {
                close_menu = true;
            }
        }
    }
    if close_menu {
        state.closing_context_menu = state.context_menu.take();
    }

    // 1c) Tray / Wifi / Sounds Popups (matching Dock-Tray/Wifi/Sound-Overview.png)
    if state.tray_popup.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.tray_popup = None;
    }
    let target_tray_anim = if state.tray_popup.is_some() { 1.0 } else { 0.0 };
    if config.dock_animation_enabled && !config.reduced_motion {
        let disp = target_tray_anim - state.tray_popup_anim;
        if disp.abs() > 0.005 || state.tray_popup_vel.abs() > 0.01 {
            let accel = disp * 340.0 - state.tray_popup_vel * 24.0;
            state.tray_popup_vel += accel * dt_menu;
            state.tray_popup_anim = (state.tray_popup_anim + state.tray_popup_vel * dt_menu).clamp(0.0, 1.06);
            ui.ctx().request_repaint();
        } else {
            state.tray_popup_anim = target_tray_anim;
            state.tray_popup_vel = 0.0;
        }
    } else if (state.tray_popup_anim - target_tray_anim).abs() > 0.01 {
        state.tray_popup_anim += (target_tray_anim - state.tray_popup_anim) * (dt_menu * 12.0).min(1.0);
        ui.ctx().request_repaint();
    } else {
        state.tray_popup_anim = target_tray_anim;
    }

    if let Some(kind) = state.tray_popup {
        let t = state.tray_popup_anim.clamp(0.0, 1.0);
        let (pop_w, pop_h) = match kind {
            DockTrayPopupKind::Tray => (240.0, 134.0),
            DockTrayPopupKind::Wifi => (256.0, 214.0),
            DockTrayPopupKind::Sounds => (256.0, 214.0),
            DockTrayPopupKind::Calendar => (268.0, 238.0),
        };
        let px = (state.tray_popup_anchor_x - pop_w * 0.5).clamp(
            canvas.left() + 4.0,
            (canvas.right() - pop_w - 4.0).max(canvas.left() + 4.0),
        );
        let py_base = (bar_rect.top() - pop_h - 8.0).max(canvas.top() + 2.0);
        let py = py_base + (1.0 - t) * 10.0;
        let pop_rect = Rect::from_min_size(Pos2::new(px, py), Vec2::new(pop_w, pop_h));
        state.last_menu_rect = Some(pop_rect);
        let fade = |c: Color32| -> Color32 {
            Color32::from_rgba_unmultiplied(
                c.r(),
                c.g(),
                c.b(),
                ((c.a() as f32) * t).round().clamp(0.0, 255.0) as u8,
            )
        };
        ui.painter()
            .rect_filled(pop_rect, CornerRadius::same(14), fade(pal.popup_fill));
        ui.painter().rect_stroke(
            pop_rect,
            CornerRadius::same(14),
            Stroke::new(1.0, fade(pal.inner_border)),
            egui::StrokeKind::Inside,
        );
        let inner = pop_rect.shrink(12.0);
        let mut close_tray = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(inner);
            let snap = read_shared_snapshot();
            match kind {
                DockTrayPopupKind::Tray => {
                    ui.label(RichText::new("System Tray").size(12.0).strong().color(fade(pal.text)));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let items = list_dock_tray_items();
                        for (ti, item) in items.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                            let resp = resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(&item.label);
                            let press_s = if resp.is_pointer_button_down_on() { 0.90 } else { 1.0 };
                            let dr = Rect::from_center_size(r.center(), r.size() * press_s);
                            let bg = if resp.hovered() {
                                pal.glass_sheen
                            } else {
                                Color32::from_rgb(20, 20, 20)
                            };
                            ui.painter().rect_filled(dr, CornerRadius::same(7), fade(bg));
                            let ic = match item.id.as_str() {
                                "wifi" => IconKind::Wifi,
                                "bt" => IconKind::Bluetooth,
                                _ => IconKind::Volume,
                            };
                            paint_icon(
                                ui.painter(),
                                dr.shrink(6.5),
                                ic,
                                fade(if item.status == "on" { pal.accent } else { pal.muted }),
                            );
                            if resp.clicked() {
                                let cmd = match item.id.as_str() {
                                    "wifi" => ControlsCommand::ToggleWifi,
                                    "bt" => ControlsCommand::ToggleBluetooth,
                                    _ => ControlsCommand::ToggleMute,
                                };
                                dispatch_widget_control(cmd);
                            }
                            let _ = ti;
                        }
                        for (ic, tip, is_tm) in [
                            (IconKind::Moon, "Night Light", false),
                            (IconKind::Cpu, "Task Manager", true),
                        ] {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                            let resp = resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(tip);
                            let press_s = if resp.is_pointer_button_down_on() { 0.90 } else { 1.0 };
                            let dr = Rect::from_center_size(r.center(), r.size() * press_s);
                            let bg = if resp.hovered() {
                                pal.glass_sheen
                            } else {
                                Color32::from_rgb(20, 20, 20)
                            };
                            ui.painter().rect_filled(dr, CornerRadius::same(7), fade(bg));
                            paint_icon(
                                ui.painter(),
                                dr.shrink(6.5),
                                ic,
                                fade(if !is_tm && snap.night_light_enabled { pal.accent } else { pal.text }),
                            );
                            if resp.clicked() {
                                if is_tm {
                                    action.open_task_manager = true;
                                    close_tray = true;
                                } else {
                                    dispatch_widget_control(ControlsCommand::ToggleNightLight);
                                }
                            }
                        }
                    });
                    ui.add_space(5.0);
                    ui.label(RichText::new("Background Apps").size(9.5).color(fade(pal.muted)));
                    ui.add_space(3.0);
                    let refresh_tray = state
                        .tray_bg_apps
                        .as_ref()
                        .is_none_or(|(ts, _)| now.duration_since(*ts) >= Duration::from_secs(2));
                    if refresh_tray {
                        state.tray_bg_apps = Some((now, crate::dock::list_background_tray_apps()));
                    }
                    let bg_apps = state
                        .tray_bg_apps
                        .as_ref()
                        .map(|(_, list)| list.clone())
                        .unwrap_or_default();
                    let ctx_ref = ui.ctx().clone();
                    let mut load_state = (4usize, false);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                        if bg_apps.is_empty() {
                            ui.label(RichText::new("No background tray apps").size(10.0).color(fade(pal.muted)));
                        }
                        for app in bg_apps.iter().take(12) {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                            let resp = resp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(&app.name);
                            if resp.hovered() {
                                ui.painter().rect_filled(r, CornerRadius::same(6), fade(pal.glass_sheen));
                            }
                            let tid = load_icon_from_cache(
                                &mut state.icon_cache,
                                &ctx_ref,
                                &app.icon_name,
                                &app.exec,
                                &app.wm_class,
                                &app.name,
                                &mut load_state,
                            );
                            paint_dock_app_tile(
                                ui.painter(),
                                r.shrink(2.0),
                                &app.name,
                                tid,
                                None,
                                resp.hovered(),
                            );
                            if resp.clicked() {
                                crate::dock::activate_tray_app(&app.wm_class, &app.exec, false);
                                close_tray = true;
                            }
                            if resp.secondary_clicked() {
                                state.tray_ctx_app = Some(app.clone());
                            }
                        }
                    });
                    if let Some(tapp) = state.tray_ctx_app.clone() {
                        ui.add_space(4.0);
                        ui.painter().line_segment(
                            [Pos2::new(inner.left(), ui.cursor().top()), Pos2::new(inner.right(), ui.cursor().top())],
                            Stroke::new(1.0, fade(pal.inner_border)),
                        );
                        ui.add_space(3.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&tapp.name).size(9.8).strong().color(fade(pal.text)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Close").clicked() {
                                    crate::dock::close_tray_app(&tapp.wm_class, &tapp.name);
                                    state.tray_bg_apps = None;
                                    state.tray_ctx_app = None;
                                }
                                if ui.small_button("Menu").clicked() {
                                    crate::dock::activate_tray_app(&tapp.wm_class, &tapp.exec, true);
                                    state.tray_ctx_app = None;
                                }
                                if ui.small_button("Open").clicked() {
                                    crate::dock::activate_tray_app(&tapp.wm_class, &tapp.exec, false);
                                    state.tray_ctx_app = None;
                                    close_tray = true;
                                }
                            });
                        });
                    }
                }
                DockTrayPopupKind::Calendar => {
                    use chrono::Datelike as _;
                    let now_local = chrono::Local::now();
                    let cal_events = read_shared_dock_calendar();
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(now_local.format("%B %Y").to_string())
                                .size(13.0)
                                .strong()
                                .color(fade(pal.text)),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(now_local.format("%A, %-d %b").to_string())
                                    .size(9.5)
                                    .color(fade(pal.accent)),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    let col_w = (inner.width() / 7.0).floor();
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for d in ["M", "T", "W", "T", "F", "S", "S"] {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(col_w, 14.0), Sense::hover());
                            ui.painter().text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                d,
                                FontId::proportional(9.0),
                                fade(pal.muted),
                            );
                        }
                    });
                    let first_day = now_local.date_naive().with_day(1).unwrap_or_else(|| now_local.date_naive());
                    let start_wd = first_day.weekday().num_days_from_monday() as i32;
                    let next_month = if first_day.month() == 12 {
                        chrono::NaiveDate::from_ymd_opt(first_day.year() + 1, 1, 1)
                    } else {
                        chrono::NaiveDate::from_ymd_opt(first_day.year(), first_day.month() + 1, 1)
                    };
                    let days_in_month = next_month
                        .map(|nm| (nm - first_day).num_days() as i32)
                        .unwrap_or(30);
                    let today_num = now_local.day() as i32;
                    let mut day = 1 - start_wd;
                    for _week in 0..6 {
                        if day > days_in_month {
                            break;
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for _wd in 0..7 {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(col_w, 17.0), Sense::hover());
                                if day >= 1 && day <= days_in_month {
                                    let is_today = day == today_num;
                                    if is_today {
                                        ui.painter().circle_filled(r.center(), 7.5, fade(pal.accent));
                                    }
                                    ui.painter().text(
                                        r.center(),
                                        Align2::CENTER_CENTER,
                                        day.to_string(),
                                        FontId::proportional(9.2),
                                        fade(if is_today {
                                            Color32::from_rgb(16, 18, 24)
                                        } else {
                                            pal.text
                                        }),
                                    );
                                }
                                day += 1;
                            }
                        });
                    }
                    ui.add_space(4.0);
                    ui.painter().line_segment(
                        [Pos2::new(inner.left(), ui.cursor().top()), Pos2::new(inner.right(), ui.cursor().top())],
                        Stroke::new(1.0, fade(pal.inner_border)),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new("Activities").size(10.0).strong().color(fade(pal.muted)));
                    let now_utc = chrono::Utc::now().timestamp();
                    let upcoming = crate::calendar_types::upcoming_events(&cal_events, now_utc, 3);
                    if upcoming.is_empty() {
                        ui.label(RichText::new("No upcoming activities").size(9.5).color(fade(pal.muted)));
                    } else {
                        for ev in upcoming {
                            crate::ui::fonts::ensure_fallback_fonts_for_text(ui.ctx(), &ev.summary);
                            let countdown = crate::calendar_types::format_countdown(ev.start_utc, ev.end_utc, now_utc);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&ev.summary).size(9.8).color(fade(pal.text)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(countdown).size(9.0).color(fade(pal.accent)));
                                });
                            });
                        }
                    }
                }
                DockTrayPopupKind::Wifi => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Wifi").size(13.0).strong().color(fade(pal.text)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (sr, sresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            let sresp = sresp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Open OS Wi-Fi Settings");
                            if sresp.hovered() {
                                ui.painter().rect_filled(sr, CornerRadius::same(6), fade(pal.glass_sheen));
                            }
                            paint_icon(ui.painter(), sr.shrink(4.0), IconKind::Settings, fade(pal.muted));
                            if sresp.clicked() {
                                crate::dock::open_os_wifi_settings();
                                close_tray = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.painter().line_segment(
                        [Pos2::new(inner.left(), ui.cursor().top()), Pos2::new(inner.right(), ui.cursor().top())],
                        Stroke::new(1.0, fade(pal.inner_border)),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("dock_wifi_popup_scroll")
                        .max_height(pop_h - 60.0)
                        .show(ui, |ui| {
                            if snap.wifi_networks.is_empty() {
                                ui.label(RichText::new("Scanning Wi-Fi networks...").size(11.0).color(fade(pal.muted)));
                            }
                            for net in snap.wifi_networks.iter().take(6) {
                                ui.horizontal(|ui| {
                                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                                    paint_icon(
                                        ui.painter(),
                                        ir.shrink(3.0),
                                        IconKind::Wifi,
                                        fade(if net.connected { pal.accent } else { pal.text }),
                                    );
                                    ui.label(RichText::new(&net.ssid).size(11.0).color(fade(pal.text)));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let lbl = if net.connected { "Disconnect" } else { "Connect" };
                                        let btn_bg = if net.connected {
                                            Color32::from_rgb(36, 36, 36)
                                        } else {
                                            Color32::from_rgb(20, 20, 20)
                                        };
                                        if ui
                                            .add(
                                                egui::Button::new(RichText::new(lbl).size(9.5).color(fade(pal.text)))
                                                    .fill(fade(btn_bg))
                                                    .corner_radius(CornerRadius::same(8))
                                                    .min_size(Vec2::new(66.0, 20.0)),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            if net.connected {
                                                dispatch_widget_control(ControlsCommand::DisconnectWifi(net.ssid.clone()));
                                            } else {
                                                dispatch_widget_control(ControlsCommand::ConnectWifi(net.clone()));
                                            }
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                            }
                        });
                }
                DockTrayPopupKind::Sounds => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Sounds").size(13.0).strong().color(fade(pal.text)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (sr, sresp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            let sresp = sresp
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text("Open OS Sound Settings");
                            if sresp.hovered() {
                                ui.painter().rect_filled(sr, CornerRadius::same(6), fade(pal.glass_sheen));
                            }
                            paint_icon(ui.painter(), sr.shrink(4.0), IconKind::Settings, fade(pal.muted));
                            if sresp.clicked() {
                                crate::dock::open_os_sound_settings();
                                close_tray = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.painter().line_segment(
                        [Pos2::new(inner.left(), ui.cursor().top()), Pos2::new(inner.right(), ui.cursor().top())],
                        Stroke::new(1.0, fade(pal.inner_border)),
                    );
                    ui.add_space(6.0);
                    let dev_name = snap
                        .audio_outputs
                        .iter()
                        .find(|d| d.is_default)
                        .map_or("Master Audio", |d| d.name.as_str());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(dev_name).size(10.5).color(fade(pal.text)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(format!("{}%", snap.volume_pct)).size(10.0).color(fade(pal.muted)));
                        });
                    });
                    ui.add_space(3.0);
                    let mut vol_f = snap.volume_pct as f32;
                    let slider = egui::Slider::new(&mut vol_f, 0.0..=100.0)
                        .show_value(false)
                        .trailing_fill(true);
                    if ui.add_sized([inner.width(), 16.0], slider).changed() {
                        dispatch_widget_control(ControlsCommand::SetVolume(vol_f.round() as u8));
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("Audio Outputs").size(10.0).color(fade(pal.muted)));
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("dock_sound_outputs_scroll")
                        .max_height(pop_h - 134.0)
                        .show(ui, |ui| {
                            for dev in snap.audio_outputs.iter().take(4) {
                                let active_bg = if dev.is_default {
                                    Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 36)
                                } else {
                                    Color32::from_rgb(20, 20, 20)
                                };
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&dev.name)
                                                .size(10.0)
                                                .color(fade(if dev.is_default { pal.accent } else { pal.text })),
                                        )
                                        .fill(fade(active_bg))
                                        .corner_radius(CornerRadius::same(7))
                                        .min_size(Vec2::new(inner.width(), 22.0)),
                                    )
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    dispatch_widget_control(ControlsCommand::SelectAudioOutput(dev.id.clone()));
                                }
                            }
                        });
                }
            }
        });
        if ui.input(|i| i.pointer.any_click())
            && !ui.rect_contains_pointer(pop_rect)
            && !bar_hovered
        {
            close_tray = true;
        }
        if close_tray {
            state.tray_popup = None;
            state.tray_ctx_app = None;
        }
    }

    // 2) Hover Window Overview Preview (bouncy Dynamic Island spring + reliable click-to-focus)
    let mut showed_preview = false;
    if state.context_menu.is_none()
        && !state.dock_menu_open
        && state.tray_popup.is_none()
        && config.dock_show_previews
        && let Some(h_idx) = state.hovered_slot
        && let Some(slot) = slots.get(h_idx)
        && !slot.windows.is_empty()
    {
        showed_preview = true;
        if config.dock_animation_enabled {
            let dt = ui.input(|i| i.unstable_dt).clamp(0.004, 0.05);
            let disp = 1.0 - state.preview_spring;
            if disp.abs() > 0.004 || state.preview_vel.abs() > 0.01 {
                let accel = disp * 300.0 - state.preview_vel * 14.5;
                state.preview_vel += accel * dt;
                state.preview_spring = (state.preview_spring + state.preview_vel * dt).clamp(0.55, 1.12);
                ui.ctx().request_repaint();
            } else {
                state.preview_spring = 1.0;
                state.preview_vel = 0.0;
            }
        } else {
            state.preview_spring = 1.0;
            state.preview_vel = 0.0;
        }
        let sp = state.preview_spring;
        let wins = &slot.windows;
        let shown_wins = wins.len().min(3);
        let base_w = if shown_wins == 1 {
            196.0
        } else {
            (shown_wins as f32 * 164.0).min(canvas.width() - 12.0)
        };
        let base_h = 134.0;
        let card_w = (base_w * (0.86 + 0.14 * sp)).min(canvas.width() - 8.0);
        let card_h = base_h * (0.82 + 0.18 * sp);
        let bounce_y = (1.0 - sp) * 10.0;
        let anchor_x = hovered_slot_now
            .map(|(_, cx)| cx)
            .unwrap_or(state.hovered_anchor_x);
        let (px, py) = match config.dock_position {
            DockPosition::Bottom => (
                (anchor_x - card_w * 0.5).clamp(
                    canvas.left() + 4.0,
                    (canvas.right() - card_w - 4.0).max(canvas.left() + 4.0),
                ),
                (bar_rect.top() - card_h - 6.0 + bounce_y).max(canvas.top() + 2.0),
            ),
            DockPosition::Left => (
                (bar_rect.right() + 8.0 - bounce_y).min((canvas.right() - card_w - 4.0).max(bar_rect.right() + 4.0)),
                (state.hovered_anchor_y - card_h * 0.5).clamp(
                    canvas.top() + 4.0,
                    (canvas.bottom() - card_h - 4.0).max(canvas.top() + 4.0),
                ),
            ),
            DockPosition::Right => (
                (bar_rect.left() - card_w - 8.0 + bounce_y).max(canvas.left() + 4.0),
                (state.hovered_anchor_y - card_h * 0.5).clamp(
                    canvas.top() + 4.0,
                    (canvas.bottom() - card_h - 4.0).max(canvas.top() + 4.0),
                ),
            ),
        };
        let prev_rect = Rect::from_min_size(Pos2::new(px, py), Vec2::new(card_w, card_h));
        state.last_preview_rect = Some(prev_rect);
        let _ = is_vertical;
        ui.painter()
            .rect_filled(prev_rect, CornerRadius::same(14), pal.popup_fill);
        ui.painter().rect_stroke(
            prev_rect,
            CornerRadius::same(14),
            Stroke::new(1.0, pal.inner_border),
            egui::StrokeKind::Inside,
        );

        let inner = prev_rect.shrink(8.0);
        let col_w = ((inner.width() - ((shown_wins.saturating_sub(1)) as f32) * 6.0)
            / shown_wins as f32)
            .max(96.0);
        for (wi, win) in wins.iter().take(shown_wins).enumerate() {
            let wx = inner.left() + (wi as f32) * (col_w + 6.0);
            let wrect =
                Rect::from_min_size(Pos2::new(wx, inner.top()), Vec2::new(col_w, inner.height()));
            let thumb_rect = Rect::from_min_max(
                Pos2::new(wrect.left(), wrect.top() + 22.0),
                Pos2::new(wrect.right(), wrect.bottom()),
            );
            let wresp = ui
                .interact(
                    wrect,
                    ui.scope_id().with(("dock_prev", h_idx, wi)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let close_btn_rect = Rect::from_center_size(
                Pos2::new(wrect.right() - 10.0, wrect.top() + 10.0),
                Vec2::splat(18.0),
            );
            let close_resp = ui
                .interact(
                    close_btn_rect,
                    ui.scope_id().with(("dock_prev_close", h_idx, wi)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text("Close window");
            if wresp.hovered() {
                ui.painter()
                    .rect_filled(wrect, CornerRadius::same(8), pal.glass_sheen);
            }
            crate::ui::fonts::ensure_fallback_fonts_for_text(ui.ctx(), &win.title);
            let title_w = (wrect.width() - 26.0).max(32.0);
            let title_galley = ui.painter().layout(
                win.title.clone(),
                FontId::proportional(10.5),
                if win.focused { pal.accent } else { pal.text },
                title_w,
            );
            let title_clip = Rect::from_min_size(
                Pos2::new(wrect.left() + 4.0, wrect.top() + 2.0),
                Vec2::new(title_w, 16.0),
            );
            ui.painter()
                .with_clip_rect(title_clip)
                .galley(Pos2::new(wrect.left() + 4.0, wrect.top() + 4.0), title_galley, Color32::TRANSPARENT);
            if close_resp.hovered() {
                ui.painter().circle_filled(
                    close_btn_rect.center(),
                    7.0,
                    Color32::from_rgb(232, 88, 92),
                );
            }
            paint_icon(
                ui.painter(),
                close_btn_rect.shrink(3.8),
                IconKind::Close,
                if close_resp.hovered() {
                    Color32::WHITE
                } else {
                    pal.muted
                },
            );
            let close_hit = close_resp.clicked()
                || (ui.input(|i| i.pointer.primary_clicked())
                    && ui.rect_contains_pointer(close_btn_rect.expand(4.0)));
            if close_hit {
                close_running_app(&win.id);
                state.window_thumbs.remove(&win.id);
                state.last_running_refresh = None;
                state.hovered_slot = None;
                state.last_preview_slot = None;
            } else if wresp.clicked() {
                action.focus_window = Some(win.id.clone());
            }

            if let Some(thumb_id) = state.get_or_capture_preview(ui.ctx(), &win.id) {
                ui.painter().image(
                    thumb_id,
                    thumb_rect.shrink(2.0),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                let card_bg = if pal.is_light {
                    Color32::from_rgba_unmultiplied(20, 24, 34, 14)
                } else {
                    Color32::from_rgb(16, 16, 20)
                };
                let mock_rect = thumb_rect.shrink(2.0);
                ui.painter()
                    .rect_filled(mock_rect, CornerRadius::same(8), card_bg);
                ui.painter().rect_stroke(
                    mock_rect,
                    CornerRadius::same(8),
                    Stroke::new(1.0, pal.inner_border),
                    egui::StrokeKind::Inside,
                );
                let bar_h = 14.0;
                ui.painter().rect_filled(
                    Rect::from_min_size(mock_rect.min, Vec2::new(mock_rect.width(), bar_h)),
                    CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 },
                    Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                );
                for (di, dc) in [
                    Color32::from_rgb(236, 102, 108),
                    Color32::from_rgb(236, 184, 86),
                    Color32::from_rgb(96, 204, 132),
                ]
                .into_iter()
                .enumerate()
                {
                    ui.painter().circle_filled(
                        Pos2::new(mock_rect.left() + 9.0 + (di as f32) * 8.0, mock_rect.top() + 7.0),
                        2.3,
                        dc,
                    );
                }
                let icon_prev_rect = Rect::from_center_size(
                    Pos2::new(mock_rect.center().x, mock_rect.center().y - 3.0),
                    Vec2::splat(26.0),
                );
                let tex_id = state.get_or_load_icon(
                    ui.ctx(),
                    &slot.icon_name,
                    &win.exec,
                    &win.wm_class,
                    &win.app_name,
                );
                paint_dock_app_tile(
                    ui.painter(),
                    icon_prev_rect,
                    &win.app_name,
                    tex_id,
                    win.focused.then_some(pal.accent),
                    false,
                );
                let status_txt = if win.focused { "Active · Click to Focus" } else { "Click to Restore" };
                ui.painter().text(
                    Pos2::new(mock_rect.center().x, mock_rect.bottom() - 10.0),
                    Align2::CENTER_CENTER,
                    status_txt,
                    FontId::proportional(8.8),
                    if win.focused { pal.accent } else { pal.muted },
                );
            }
        }
    } else {
        state.last_preview_rect = None;
    }

    // Dismiss active dock overlays if user clicks outside the dock/menu/preview
    if ui.input(|i| i.pointer.any_click())
        && !ui.rect_contains_pointer(bar_rect.expand(4.0))
        && !state.last_menu_rect.is_some_and(|r| ui.rect_contains_pointer(r.expand(4.0)))
        && !state.last_preview_rect.is_some_and(|r| ui.rect_contains_pointer(r.expand(4.0)))
    {
        state.context_menu = None;
        state.dock_menu_open = false;
        state.tray_popup = None;
        state.hovered_slot = None;
        if state.all_apps_open {
            action.toggle_all_apps = true;
        }
    }

    // 3) Simple tooltip for unlaunched pinned apps / tray / launcher
    state.hovered_tooltip = if !showed_preview
        && state.context_menu.is_none()
        && !state.dock_menu_open
        && state.tray_popup.is_none()
    {
        new_tooltip.as_ref().map(|(s, _)| s.clone())
    } else {
        None
    };
    if !showed_preview
        && state.context_menu.is_none()
        && !state.dock_menu_open
        && state.tray_popup.is_none()
        && let Some((tip, anchor)) = new_tooltip
    {
        let p = ui.painter();
        let galley = p.layout_no_wrap(tip, FontId::proportional(10.5), pal.text);
        let tip_w = (galley.size().x + 14.0).min(canvas.width() - 8.0);
        let tip_h = 20.0;
        let tip_x = (anchor.x - tip_w * 0.5).clamp(
            canvas.left() + 4.0,
            (canvas.right() - tip_w - 4.0).max(canvas.left() + 4.0),
        );
        let tip_y = (bar_rect.top() - tip_h - 4.0).max(canvas.top());
        if tip_y + tip_h <= bar_rect.top() + 2.0 {
            let tip_rect = Rect::from_min_size(Pos2::new(tip_x, tip_y), Vec2::new(tip_w, tip_h));
            p.rect_filled(tip_rect, CornerRadius::same(7), pal.popup_fill);
            p.rect_stroke(
                tip_rect,
                CornerRadius::same(7),
                Stroke::new(1.0, pal.inner_border),
                egui::StrokeKind::Inside,
            );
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

    action
}

fn match_notification_count(slot: &DockSlot, counts: &HashMap<String, usize>) -> usize {
    if counts.is_empty() {
        return 0;
    }
    let name_l = slot.name.to_ascii_lowercase();
    let wc_l = slot.wm_class.to_ascii_lowercase();
    let mut total = 0usize;
    for (app, &cnt) in counts {
        let app_l = app.to_ascii_lowercase();
        if (!name_l.is_empty() && (app_l.contains(&name_l) || name_l.contains(&app_l)))
            || (!wc_l.is_empty() && (app_l.contains(&wc_l) || wc_l.contains(&app_l)))
        {
            total += cnt;
        }
    }
    total
}

fn render_dock_media_wing(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut DockRuntimeState,
    pal: &DockPalette,
    reduced_motion: bool,
) {
    let media = read_shared_widget_media();
    if !media.title.is_empty() {
        crate::ui::fonts::ensure_fallback_fonts_for_text(ui.ctx(), &media.title);
    }
    if !media.artist.is_empty() {
        crate::ui::fonts::ensure_fallback_fonts_for_text(ui.ctx(), &media.artist);
    }
    if media.playing {
        ui.ctx().request_repaint_after(Duration::from_millis(if reduced_motion { 250 } else { 33 }));
    }
    let eff_pos_ms = media.effective_position_ms();

    let bg = if pal.is_light {
        Color32::from_rgba_unmultiplied(20, 24, 34, 6)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 5)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
    let inner = rect.shrink2(Vec2::new(6.0, 3.0));

    // Album cover on left with play/pause spring scale (0.88x paused -> 1.0x playing)
    let target_cover_scale = if media.playing || !media.active { 1.0 } else { 0.88 };
    if state.media_cover_scale <= 0.1 {
        state.media_cover_scale = target_cover_scale;
    } else if !reduced_motion {
        let dt = ui.input(|i| i.unstable_dt).clamp(0.004, 0.05);
        let disp = target_cover_scale - state.media_cover_scale;
        if disp.abs() > 0.003 || state.media_cover_vel.abs() > 0.01 {
            let accel = disp * 300.0 - state.media_cover_vel * 22.0;
            state.media_cover_vel += accel * dt;
            state.media_cover_scale = (state.media_cover_scale + state.media_cover_vel * dt).clamp(0.80, 1.06);
            ui.ctx().request_repaint();
        } else {
            state.media_cover_scale = target_cover_scale;
            state.media_cover_vel = 0.0;
        }
    } else {
        state.media_cover_scale = target_cover_scale;
        state.media_cover_vel = 0.0;
    }

    let base_cover_sz = (inner.height() - 4.0).clamp(20.0, 28.0);
    let cover_sz = base_cover_sz * state.media_cover_scale;
    let cover_rect = Rect::from_center_size(
        Pos2::new(inner.left() + base_cover_sz * 0.5, inner.center().y - 1.5),
        Vec2::splat(cover_sz),
    );
    let cover_tint = if media.playing || !media.active {
        Color32::WHITE
    } else {
        Color32::from_rgba_unmultiplied(210, 210, 210, 220)
    };
    let mut cover_tid: Option<egui::TextureId> = None;
    if let Some((w, h, rgba)) = &media.cover_rgba
        && *w > 0
        && *h > 0
        && rgba.len() == (*w as usize * *h as usize * 4)
    {
        if let Some((k, tex)) = &state.media_cover_cache
            && k == &media.cover_key
        {
            cover_tid = Some(tex.id());
        } else {
            let img = egui::ColorImage::from_rgba_unmultiplied([*w as usize, *h as usize], rgba);
            let tex = ui.ctx().load_texture("dock_media_cover", img, egui::TextureOptions::LINEAR);
            let id = tex.id();
            state.media_cover_cache = Some((media.cover_key.clone(), tex));
            cover_tid = Some(id);
        }
    }
    if let Some(tid) = cover_tid {
        ui.painter().image(
            tid,
            cover_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            cover_tint,
        );
    } else {
        ui.painter()
            .rect_filled(cover_rect, CornerRadius::same(6), pal.glass_sheen);
        paint_icon(
            ui.painter(),
            cover_rect.shrink(4.0),
            IconKind::MusicNote,
            pal.accent,
        );
    }

    // Track title (with smooth marquee if wider than budget) + Artist subtitle + Controls
    let ctrl_w = 54.0;
    let text_left = inner.left() + base_cover_sz + 7.0;
    let text_right = (inner.right() - ctrl_w).max(text_left + 20.0);
    let title_w = (text_right - text_left - 4.0).max(20.0);
    let title_str = if media.active && !media.title.is_empty() {
        media.title.as_str()
    } else {
        "No Media"
    };
    let title_galley = ui.painter().layout_no_wrap(
        title_str.to_owned(),
        FontId::proportional(9.8),
        if media.active { pal.text } else { pal.muted },
    );
    let title_clip = Rect::from_min_size(
        Pos2::new(text_left, inner.top()),
        Vec2::new(title_w, 13.0),
    );
    let overflow = (title_galley.size().x - title_w).max(0.0);
    let marquee_offset = if overflow > 2.0 && media.playing && !reduced_motion {
        let t_sec = ui.input(|i| i.time) as f32;
        let cycle = (overflow / 22.0) + 2.4;
        let phase = (t_sec % (cycle * 2.0)) / cycle;
        let p = if phase <= 1.0 { phase } else { 2.0 - phase };
        let smooth = p * p * (3.0 - 2.0 * p);
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        -overflow * smooth
    } else {
        0.0
    };
    ui.painter().with_clip_rect(title_clip).galley(
        Pos2::new(text_left + marquee_offset, inner.top() + 0.5),
        title_galley,
        Color32::TRANSPARENT,
    );

    if media.active && !media.artist.is_empty() {
        let artist_galley = ui.painter().layout_no_wrap(
            media.artist.clone(),
            FontId::proportional(8.0),
            pal.muted,
        );
        let artist_clip = Rect::from_min_size(
            Pos2::new(text_left, inner.top() + 12.0),
            Vec2::new(title_w, 11.0),
        );
        ui.painter().with_clip_rect(artist_clip).galley(
            Pos2::new(text_left, inner.top() + 12.0),
            artist_galley,
            Color32::TRANSPARENT,
        );
    }

    // Controls: Prev, Play/Pause, Next (with tactile press scale 0.92x)
    let cy = inner.center().y - 2.5;
    for (i, (icon, cmd, tip)) in [
        (IconKind::Previous, MediaCommand::Previous, "Previous track"),
        (
            if media.playing {
                IconKind::Pause
            } else {
                IconKind::Play
            },
            MediaCommand::TogglePlayPause,
            if media.playing { "Pause" } else { "Play" },
        ),
        (IconKind::Next, MediaCommand::Next, "Next track"),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = text_right + 9.0 + (i as f32) * 18.0;
        let brect = Rect::from_center_size(Pos2::new(bx, cy), Vec2::splat(16.0));
        let bresp = ui
            .interact(brect, ui.scope_id().with(("dock_media_btn", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tip);
        let press_scale = if bresp.is_pointer_button_down_on() { 0.90 } else { 1.0 };
        let draw_rect = Rect::from_center_size(brect.center(), brect.size() * press_scale);
        if bresp.hovered() {
            ui.painter()
                .circle_filled(draw_rect.center(), 8.0 * press_scale, pal.glass_sheen);
        }
        paint_icon(
            ui.painter(),
            draw_rect.shrink(3.5),
            icon,
            if i == 1 && media.playing {
                pal.accent
            } else {
                pal.text
            },
        );
        if bresp.clicked() {
            dispatch_shared_media_command(cmd);
        }
    }

    // Interactive bottom progress bar (click or drag to seek!)
    let prog_y = inner.bottom() - 1.5;
    let track = Rect::from_min_max(
        Pos2::new(text_left, prog_y - 1.5),
        Pos2::new(inner.right(), prog_y + 1.5),
    );
    let seek_hit = track.expand2(Vec2::new(0.0, 4.0));
    let seek_resp = ui
        .interact(
            seek_hit,
            ui.scope_id().with("dock_media_seek"),
            Sense::click_and_drag(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    ui.painter()
        .rect_filled(track, CornerRadius::same(2), pal.glass_sheen);
    if media.duration_ms > 0 {
        let frac = (eff_pos_ms as f32 / media.duration_ms as f32).clamp(0.0, 1.0);
        if frac > 0.0 {
            ui.painter().rect_filled(
                Rect::from_min_size(track.min, Vec2::new(track.width() * frac, track.height())),
                CornerRadius::same(2),
                pal.accent,
            );
        }
        if (seek_resp.clicked() || seek_resp.dragged())
            && let Some(pos) = seek_resp.interact_pointer_pos()
        {
            let target_frac = ((pos.x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
            let target_ms = (target_frac * media.duration_ms as f32).round() as u64;
            dispatch_shared_media_command(MediaCommand::SeekMs(target_ms));
        }
    }
}

fn dock_menu_item_with_icon(
    ui: &mut egui::Ui,
    icon: IconKind,
    label: &str,
    fg: Color32,
    hover_bg: Color32,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        let strong_hover = Color32::from_rgba_unmultiplied(
            hover_bg.r().max(64),
            hover_bg.g().max(64),
            hover_bg.b().max(72),
            hover_bg.a().max(115),
        );
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), strong_hover);
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(Pos2::new(rect.left() + 13.0, rect.center().y), Vec2::splat(12.0)),
        icon,
        fg,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        fg,
    );
    resp.clicked()
}

pub const ALL_APPS_POPUP_SIZE: Vec2 = Vec2::new(452.0, 492.0);

pub fn render_all_apps_popup(
    ui: &mut egui::Ui,
    config: &mut Config,
    state: &mut DockRuntimeState,
) -> DockUiAction {
    state.ensure_installed_loaded();
    let mut action = DockUiAction::default();
    let pal = DockPalette::resolve(config);
    let tint = |alpha: u8| {
        if pal.is_light {
            Color32::from_rgba_unmultiplied(20, 24, 34, alpha)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
        }
    };
    let fg_on_accent = crate::ui::desktop_clock::contrast_fg(pal.accent);

    let card_rect = ui.max_rect().shrink(2.0);
    if ui.input(|i| i.key_pressed(egui::Key::Escape))
        || (ui.input(|i| i.pointer.any_click()) && !ui.rect_contains_pointer(card_rect))
    {
        action.toggle_all_apps = true;
    }
    // Theme-matched Application Launcher sheet (app_launcher_minimalism_dark/code.html)
    crate::ui::desktop_clock::paint_styled_surface(
        ui.painter(),
        card_rect,
        CornerRadius::same(16),
        pal.popup_fill,
        pal.inner_border,
        pal.glass_sheen,
        pal.accent,
        config,
        true,
        1.0,
    );

    let inner = card_rect.shrink(16.0);
    let mut trigger_refresh = false;
    let mut trigger_show_desktop = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(inner);

        // Header bar: Title + Layout switcher + Grouping + Refresh + Close (all icons carry tooltips)
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(
                RichText::new("Applications")
                    .size(15.5)
                    .strong()
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(13.5).color(pal.muted))
                            .fill(tint(14))
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(11))
                            .min_size(Vec2::splat(22.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Close Applications drawer (Esc)")
                    .clicked()
                {
                    action.toggle_all_apps = true;
                }
                let (ref_r, ref_resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                let ref_resp = ref_resp
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Refresh installed applications list");
                if ref_resp.hovered() {
                    ui.painter().circle_filled(ref_r.center(), 10.5, tint(20));
                }
                paint_icon(ui.painter(), ref_r.shrink(5.0), IconKind::Refresh, pal.muted);
                if ref_resp.clicked() {
                    trigger_refresh = true;
                }

                let grp_lbl = config.dock_all_apps_grouping.label();
                if ui
                    .add(
                        egui::Button::new(RichText::new(grp_lbl).size(10.0).color(pal.text))
                            .fill(tint(14))
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(66.0, 22.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Switch grouping mode (Category / A–Z)")
                    .clicked()
                {
                    config.dock_all_apps_grouping = match config.dock_all_apps_grouping {
                        DockAllAppsGrouping::ByCategory => DockAllAppsGrouping::Alphabetical,
                        DockAllAppsGrouping::Alphabetical => DockAllAppsGrouping::ByCategory,
                    };
                    action.config_changed = true;
                }

                // Segmented 4-layout pill bar: Grid · Compact · Bento · List
                for lay in DockAllAppsLayout::ALL.into_iter().rev() {
                    let active = config.dock_all_apps_layout == lay;
                    let tip = match lay {
                        DockAllAppsLayout::GroupedGrid => "Launchpad Grid layout",
                        DockAllAppsLayout::GroupedList => "Finder List layout with Pin buttons",
                        DockAllAppsLayout::CompactGrid => "Compact 5-column Launchpad grid",
                        DockAllAppsLayout::MinimalBento => "Minimalist 2-column Bento app cards",
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(lay.label())
                                    .size(9.5)
                                    .color(if active { fg_on_accent } else { pal.muted }),
                            )
                            .fill(if active { pal.accent } else { tint(12) })
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(42.0, 22.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        config.dock_all_apps_layout = lay;
                        action.config_changed = true;
                    }
                }
            });
        });
        ui.add_space(8.0);

        // Minimalist bordered search well (app_launcher_minimalism_dark/code.html)
        let search_outer_w = ui.available_width();
        let (search_capsule_r, _) =
            ui.allocate_exact_size(Vec2::new(search_outer_w, 32.0), Sense::hover());
        let search_fill = if pal.is_light {
            tint(12)
        } else {
            Color32::from_rgb(24, 24, 27)
        };
        let (_, search_border) = crate::ui::desktop_clock::theme_border_spec(config, pal.inner_border);
        ui.painter()
            .rect_filled(search_capsule_r, CornerRadius::same(12), search_fill);
        if search_border.a() > 0 {
            ui.painter().rect_stroke(
                search_capsule_r,
                CornerRadius::same(12),
                Stroke::new(1.0, search_border),
                egui::StrokeKind::Inside,
            );
        }
        let mut focus_edit_id = None;
        let search_inner = search_capsule_r.shrink2(Vec2::new(10.0, 4.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(search_inner), |ui| {
            ui.horizontal(|ui| {
                let (sr_ico, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                paint_icon(ui.painter(), sr_ico.shrink(2.0), IconKind::Spark, pal.accent);
                let has_q = !state.app_search.is_empty();
                let edit_w = (ui.available_width() - if has_q { 24.0 } else { 4.0 }).max(100.0);
                let search_response = ui.add(
                    egui::TextEdit::singleline(&mut state.app_search)
                        .id_salt("dock_app_search")
                        .frame(egui::Frame::NONE)
                        .hint_text("Search applications, commands, or categories…")
                        .desired_width(edit_w),
                );
                focus_edit_id = Some(search_response.id);
                if has_q {
                    let (clr_r, clr_resp) =
                        ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    let clr_resp = clr_resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text("Clear search query");
                    if clr_resp.hovered() {
                        ui.painter().circle_filled(clr_r.center(), 8.0, tint(22));
                    }
                    paint_icon(ui.painter(), clr_r.shrink(4.5), IconKind::Close, pal.muted);
                    if clr_resp.clicked() {
                        state.app_search.clear();
                    }
                }
            });
        });
        if state.app_search_focus_pending
            && let Some(id) = focus_edit_id
        {
            ui.memory_mut(|memory| memory.request_focus(id));
            state.app_search_focus_pending = false;
        }
        let enter_launch = ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !state.app_search.trim().is_empty();
        ui.add_space(7.0);

        // Quick Category Filter Pills + macOS Quick System Buttons (every icon has tooltip)
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (cat_val, cat_lbl, tip) in [
                (None, "All", "Show all applications"),
                (Some("Internet"), "Web", "Filter web browsers & network apps"),
                (Some("Development"), "Dev", "Filter developer tools & editors"),
                (Some("Media"), "Media", "Filter audio, video & graphics apps"),
                (Some("Games"), "Games", "Filter games"),
                (Some("System"), "Sys", "Filter system utilities"),
            ] {
                let active = state.all_apps_category.as_deref() == cat_val;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(cat_lbl)
                                .size(9.4)
                                .color(if active { fg_on_accent } else { pal.muted }),
                        )
                        .fill(if active { pal.accent } else { tint(12) })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(34.0, 21.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(tip)
                    .clicked()
                {
                    state.all_apps_category = cat_val.map(str::to_owned);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                let (sd_r, sd_resp) = ui.allocate_exact_size(Vec2::splat(21.0), Sense::click());
                let sd_resp = sd_resp
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text("Minimize all / Show Desktop");
                if sd_resp.hovered() {
                    ui.painter().circle_filled(sd_r.center(), 10.0, tint(22));
                }
                paint_icon(ui.painter(), sd_r.shrink(4.5), IconKind::Minimize, pal.muted);
                if sd_resp.clicked() {
                    trigger_show_desktop = true;
                }

                for (act, ic, tip) in [
                    (PowerAction::OsSettings, IconKind::Settings, "Open OS Settings"),
                    (PowerAction::TaskManager, IconKind::Cpu, "Open Task Manager / Monitor"),
                    (PowerAction::CommandPrompt, IconKind::Monitor, "Launch Terminal"),
                    (PowerAction::FileExplorer, IconKind::Disk, "Open File Manager"),
                ] {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(21.0), Sense::click());
                    let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
                    if resp.hovered() {
                        ui.painter().circle_filled(r.center(), 10.0, tint(22));
                    }
                    paint_icon(ui.painter(), r.shrink(4.5), ic, pal.muted);
                    if resp.clicked() {
                        action.power_action = Some(act);
                        action.toggle_all_apps = true;
                    }
                }
            });
        });
        ui.add_space(6.0);

        let query = state.app_search.trim().to_ascii_lowercase();
        let cat_filter = state.all_apps_category.clone();
        let footer_reserved_h = if state.confirm_power.is_some() {
            80.0
        } else {
            48.0
        };
        let list_top = ui.cursor().top();
        let list_rect = Rect::from_min_max(
            Pos2::new(inner.left(), list_top),
            Pos2::new(inner.right(), (inner.bottom() - footer_reserved_h).max(list_top + 80.0)),
        );
        let list_h = list_rect.height();

        let mut pin_toggle: Option<DockPinnedApp> = None;
        let mut new_ctx_menu: Option<AllAppsContextMenu> = None;
        let ctx_ref = ui.ctx().clone();

        let DockRuntimeState {
            installed_apps,
            icon_cache,
            cached_groups_key,
            cached_groups,
            all_apps_ctx_menu,
            ..
        } = state;
        let apps_slice: &[DockAppEntry] = installed_apps.as_deref().unwrap_or(&[]);
        let key_now = (
            format!("{query}|{}", cat_filter.as_deref().unwrap_or("")),
            config.dock_all_apps_grouping,
            apps_slice.len(),
        );
        if cached_groups_key.as_ref() != Some(&key_now) {
            cached_groups.clear();
            let cat_ok = |a: &DockAppEntry| cat_filter.as_deref().is_none_or(|c| a.category == c);
            match config.dock_all_apps_grouping {
                DockAllAppsGrouping::ByCategory => {
                    const CAT_ORDER: [&str; 7] = [
                        "Internet",
                        "Development",
                        "Productivity",
                        "Media",
                        "Games",
                        "System",
                        "Apps",
                    ];
                    for cat in CAT_ORDER {
                        let items: Vec<usize> = apps_slice
                            .iter()
                            .enumerate()
                            .filter_map(|(i, a)| {
                                (a.category == cat
                                    && cat_ok(a)
                                    && crate::dock::app_search_matches(a, &query))
                                .then_some(i)
                            })
                            .collect();
                        if !items.is_empty() {
                            cached_groups.push((cat.to_owned(), items));
                        }
                    }
                }
                DockAllAppsGrouping::Alphabetical => {
                    let mut by_letter: Vec<(char, Vec<usize>)> = Vec::new();
                    for (i, app) in apps_slice.iter().enumerate() {
                        if !cat_ok(app) || !crate::dock::app_search_matches(app, &query) {
                            continue;
                        }
                        let ch = app
                            .name
                            .chars()
                            .next()
                            .map(|c| {
                                let up = c.to_ascii_uppercase();
                                if up.is_ascii_alphabetic() { up } else { '#' }
                            })
                            .unwrap_or('#');
                        if let Some(last) = by_letter.last_mut().filter(|(k, _)| *k == ch) {
                            last.1.push(i);
                        } else {
                            by_letter.push((ch, vec![i]));
                        }
                    }
                    for (ch, items) in by_letter {
                        cached_groups.push((ch.to_string(), items));
                    }
                }
            }
            *cached_groups_key = Some(key_now);
        }

        let mut load_state = (4usize, false);

        ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
            ui.set_clip_rect(list_rect);
            egui::ScrollArea::vertical()
                .id_salt("dock_all_apps_scroll")
                .max_height(list_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut total_shown = 0usize;
                    let show_headers = config.dock_all_apps_layout != DockAllAppsLayout::CompactGrid;
                    for (group_title, group) in cached_groups.iter() {
                        total_shown += group.len();
                        if show_headers {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!("{group_title} · {}", group.len()))
                                    .size(9.8)
                                    .strong()
                                    .color(pal.muted),
                            );
                            ui.add_space(3.0);
                        }

                        match config.dock_all_apps_layout {
                            DockAllAppsLayout::GroupedGrid | DockAllAppsLayout::CompactGrid => {
                                let cols = if config.dock_all_apps_layout == DockAllAppsLayout::CompactGrid {
                                    5usize
                                } else {
                                    4usize
                                };
                                let avail = ui.available_width();
                                let cell_w = ((avail - (cols as f32 - 1.0) * 6.0) / cols as f32).max(66.0);
                                let cell_h = if cols == 5 { 56.0 } else { 66.0 };
                                let icon_base = if cols == 5 { 24.0 } else { 29.0 };
                                egui::Grid::new(("dock_apps_grid", group_title, cols))
                                    .num_columns(cols)
                                    .spacing(Vec2::new(6.0, 6.0))
                                    .show(ui, |ui| {
                                        for (idx, &app_idx) in group.iter().enumerate() {
                                            let app = &apps_slice[app_idx];
                                            let (cell_rect, cell_resp) = ui.allocate_exact_size(
                                                Vec2::new(cell_w, cell_h),
                                                Sense::click(),
                                            );
                                            if ui.is_rect_visible(cell_rect) {
                                                let cell_resp = cell_resp
                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                    .on_hover_text(format!(
                                                        "{} ({})\nLeft-click to launch · Right-click for actions",
                                                        app.name, app.category
                                                    ));
                                                if cell_resp.hovered() {
                                                    ui.painter().rect_filled(
                                                        cell_rect,
                                                        CornerRadius::same(12),
                                                        tint(18),
                                                    );
                                                }
                                                let icon_rect = Rect::from_center_size(
                                                    Pos2::new(
                                                        cell_rect.center().x,
                                                        cell_rect.top() + if cols == 5 { 19.0 } else { 22.0 },
                                                    ),
                                                    Vec2::splat(if cell_resp.hovered() {
                                                        icon_base + 3.0
                                                    } else {
                                                        icon_base
                                                    }),
                                                );
                                                let tex_id = load_icon_from_cache(
                                                    icon_cache,
                                                    &ctx_ref,
                                                    &app.icon_name,
                                                    &app.exec,
                                                    &app.wm_class,
                                                    &app.name,
                                                    &mut load_state,
                                                );
                                                paint_dock_app_tile(
                                                    ui.painter(),
                                                    icon_rect,
                                                    &app.name,
                                                    tex_id,
                                                    None,
                                                    cell_resp.hovered(),
                                                );
                                                let max_chars = if cols == 5 { 9 } else { 12 };
                                                let short: String = app.name.chars().take(max_chars).collect();
                                                ui.painter().text(
                                                    Pos2::new(
                                                        cell_rect.center().x,
                                                        cell_rect.bottom() - 9.0,
                                                    ),
                                                    Align2::CENTER_CENTER,
                                                    short,
                                                    FontId::proportional(if cols == 5 { 9.2 } else { 9.8 }),
                                                    pal.text,
                                                );
                                                if cell_resp.clicked() {
                                                    action.launch_exec = Some(app.exec.clone());
                                                    action.toggle_all_apps = true;
                                                }
                                                if cell_resp.secondary_clicked() {
                                                    let pos = ui
                                                        .input(|i| i.pointer.interact_pos())
                                                        .unwrap_or(cell_rect.center());
                                                    new_ctx_menu = Some(AllAppsContextMenu {
                                                        app: app.clone(),
                                                        pos,
                                                    });
                                                }
                                            }
                                            if (idx + 1) % cols == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            }
                            DockAllAppsLayout::MinimalBento => {
                                let avail = ui.available_width();
                                let cols = 2usize;
                                let cell_w = ((avail - 8.0) / 2.0).max(160.0);
                                egui::Grid::new(("dock_apps_bento", group_title))
                                    .num_columns(cols)
                                    .spacing(Vec2::new(8.0, 6.0))
                                    .show(ui, |ui| {
                                        for (idx, &app_idx) in group.iter().enumerate() {
                                            let app = &apps_slice[app_idx];
                                            let is_pinned = config.dock_pinned_apps.iter().any(|p| {
                                                p.name.eq_ignore_ascii_case(&app.name)
                                                    || (!p.wm_class.is_empty()
                                                        && p.wm_class.eq_ignore_ascii_case(&app.wm_class))
                                            });
                                            let (card_rect, card_resp) = ui.allocate_exact_size(
                                                Vec2::new(cell_w, 46.0),
                                                Sense::click(),
                                            );
                                            if ui.is_rect_visible(card_rect) {
                                                let card_resp = card_resp
                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                    .on_hover_text(format!(
                                                        "{} — {}",
                                                        app.name, app.category
                                                    ));
                                                let bg = if card_resp.hovered() {
                                                    tint(22)
                                                } else {
                                                    tint(11)
                                                };
                                                let (_, cb) = crate::ui::desktop_clock::theme_border_spec(config, pal.inner_border);
                                                ui.painter().rect_filled(
                                                    card_rect,
                                                    CornerRadius::same(12),
                                                    bg,
                                                );
                                                if cb.a() > 0 {
                                                    ui.painter().rect_stroke(
                                                        card_rect,
                                                        CornerRadius::same(12),
                                                        Stroke::new(1.0, cb),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                }
                                                let icon_rect = Rect::from_center_size(
                                                    Pos2::new(card_rect.left() + 22.0, card_rect.center().y),
                                                    Vec2::splat(26.0),
                                                );
                                                let tex_id = load_icon_from_cache(
                                                    icon_cache,
                                                    &ctx_ref,
                                                    &app.icon_name,
                                                    &app.exec,
                                                    &app.wm_class,
                                                    &app.name,
                                                    &mut load_state,
                                                );
                                                paint_dock_app_tile(
                                                    ui.painter(),
                                                    icon_rect,
                                                    &app.name,
                                                    tex_id,
                                                    is_pinned.then_some(pal.accent),
                                                    card_resp.hovered(),
                                                );
                                                let text_x = icon_rect.right() + 9.0;
                                                let short_title: String = app.name.chars().take(16).collect();
                                                ui.painter().text(
                                                    Pos2::new(text_x, card_rect.center().y - 6.0),
                                                    Align2::LEFT_CENTER,
                                                    short_title,
                                                    FontId::proportional(11.0),
                                                    pal.text,
                                                );
                                                ui.painter().text(
                                                    Pos2::new(text_x, card_rect.center().y + 7.0),
                                                    Align2::LEFT_CENTER,
                                                    &app.category,
                                                    FontId::proportional(8.8),
                                                    pal.muted,
                                                );
                                                let pin_r = Rect::from_center_size(
                                                    Pos2::new(card_rect.right() - 14.0, card_rect.center().y),
                                                    Vec2::splat(20.0),
                                                );
                                                let pin_resp = ui
                                                    .interact(
                                                        pin_r,
                                                        ui.scope_id().with(("bento_pin", app_idx)),
                                                        Sense::click(),
                                                    )
                                                    .on_hover_cursor(CursorIcon::PointingHand)
                                                    .on_hover_text(if is_pinned {
                                                        "Unpin from Dock"
                                                    } else {
                                                        "Pin to Dock"
                                                    });
                                                if pin_resp.hovered() {
                                                    ui.painter().circle_filled(pin_r.center(), 9.0, tint(24));
                                                }
                                                paint_icon(
                                                    ui.painter(),
                                                    pin_r.shrink(5.0),
                                                    IconKind::Star,
                                                    if is_pinned { pal.accent } else { pal.muted },
                                                );
                                                if pin_resp.clicked() {
                                                    pin_toggle = Some(DockPinnedApp {
                                                        name: app.name.clone(),
                                                        exec: app.exec.clone(),
                                                        icon_name: app.icon_name.clone(),
                                                        wm_class: app.wm_class.clone(),
                                                    });
                                                } else if card_resp.clicked() {
                                                    action.launch_exec = Some(app.exec.clone());
                                                    action.toggle_all_apps = true;
                                                } else if card_resp.secondary_clicked() {
                                                    let pos = ui
                                                        .input(|i| i.pointer.interact_pos())
                                                        .unwrap_or(card_rect.center());
                                                    new_ctx_menu = Some(AllAppsContextMenu {
                                                        app: app.clone(),
                                                        pos,
                                                    });
                                                }
                                            }
                                            if (idx + 1) % cols == 0 {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            }
                            DockAllAppsLayout::GroupedList => {
                                for &app_idx in group {
                                    let app = &apps_slice[app_idx];
                                    let is_pinned = config.dock_pinned_apps.iter().any(|p| {
                                        p.name.eq_ignore_ascii_case(&app.name)
                                            || (!p.wm_class.is_empty()
                                                && p.wm_class.eq_ignore_ascii_case(&app.wm_class))
                                    });
                                    ui.horizontal(|ui| {
                                        let row_w = (ui.available_width() - 96.0).max(140.0);
                                        let (row_rect, row_resp) = ui.allocate_exact_size(
                                            Vec2::new(row_w, 31.0),
                                            Sense::click(),
                                        );
                                        if ui.is_rect_visible(row_rect) {
                                            let row_resp = row_resp
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .on_hover_text(format!("Launch {}", app.name));
                                            if row_resp.hovered() {
                                                ui.painter().rect_filled(
                                                    row_rect,
                                                    CornerRadius::same(9),
                                                    tint(18),
                                                );
                                            }
                                            let icon_rect = Rect::from_center_size(
                                                Pos2::new(row_rect.left() + 14.0, row_rect.center().y),
                                                Vec2::splat(22.0),
                                            );
                                            let tex_id = load_icon_from_cache(
                                                icon_cache,
                                                &ctx_ref,
                                                &app.icon_name,
                                                &app.exec,
                                                &app.wm_class,
                                                &app.name,
                                                &mut load_state,
                                            );
                                            paint_dock_app_tile(
                                                ui.painter(),
                                                icon_rect,
                                                &app.name,
                                                tex_id,
                                                None,
                                                row_resp.hovered(),
                                            );
                                            ui.painter().text(
                                                Pos2::new(icon_rect.right() + 9.0, row_rect.center().y),
                                                Align2::LEFT_CENTER,
                                                &app.name,
                                                FontId::proportional(11.6),
                                                pal.text,
                                            );
                                            if row_resp.clicked() {
                                                action.launch_exec = Some(app.exec.clone());
                                                action.toggle_all_apps = true;
                                            }
                                            if row_resp.secondary_clicked() {
                                                let pos = ui
                                                    .input(|i| i.pointer.interact_pos())
                                                    .unwrap_or(row_rect.center());
                                                new_ctx_menu = Some(AllAppsContextMenu {
                                                    app: app.clone(),
                                                    pos,
                                                });
                                            }
                                        }

                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Open").size(9.8).color(pal.text),
                                                )
                                                .fill(tint(14))
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(7))
                                                .min_size(Vec2::new(44.0, 24.0)),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .on_hover_text(format!("Launch {}", app.name))
                                            .clicked()
                                        {
                                            action.launch_exec = Some(app.exec.clone());
                                            action.toggle_all_apps = true;
                                        }

                                        let pin_lbl = if is_pinned { "Pinned" } else { "Pin" };
                                        let pin_fill = if is_pinned {
                                            Color32::from_rgba_unmultiplied(
                                                pal.accent.r(),
                                                pal.accent.g(),
                                                pal.accent.b(),
                                                42,
                                            )
                                        } else {
                                            tint(12)
                                        };
                                        let pin_col = if is_pinned { pal.accent } else { pal.muted };
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(pin_lbl).size(9.8).color(pin_col),
                                                )
                                                .fill(pin_fill)
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::same(7))
                                                .min_size(Vec2::new(42.0, 24.0)),
                                            )
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .on_hover_text(if is_pinned {
                                                "Unpin from Dock"
                                            } else {
                                                "Pin to Dock"
                                            })
                                            .clicked()
                                        {
                                            pin_toggle = Some(DockPinnedApp {
                                                name: app.name.clone(),
                                                exec: app.exec.clone(),
                                                icon_name: app.icon_name.clone(),
                                                wm_class: app.wm_class.clone(),
                                            });
                                        }
                                    });
                                }
                            }
                        }
                    }
                    if total_shown == 0 {
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("No matching applications")
                                    .size(11.5)
                                    .color(pal.muted),
                            );
                        });
                    }
                });
        });
        if enter_launch
            && let Some((_, items)) = cached_groups.first()
            && let Some(&first_idx) = items.first()
            && let Some(first_app) = apps_slice.get(first_idx)
        {
            action.launch_exec = Some(first_app.exec.clone());
            action.toggle_all_apps = true;
        }
        if let Some(menu) = new_ctx_menu {
            *all_apps_ctx_menu = Some(menu);
        }
        if let Some(ctx_menu) = all_apps_ctx_menu.clone() {
            let menu_w = 196.0_f32.min((inner.width() - 8.0).max(140.0));
            let menu_h = 118.0_f32.min((inner.height() - 8.0).max(60.0));
            let mx = ctx_menu.pos.x.clamp(inner.left() + 4.0, (inner.right() - menu_w - 4.0).max(inner.left() + 4.0));
            let my = ctx_menu.pos.y.clamp(inner.top() + 4.0, (inner.bottom() - menu_h - 4.0).max(inner.top() + 4.0));
            let menu_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(menu_w, menu_h));
            let mut close_ctx = ui.input(|i| i.key_pressed(egui::Key::Escape));
            egui::Area::new(ui.scope_id().with("dock_all_apps_ctx_area"))
                .order(egui::Order::Foreground)
                .fixed_pos(menu_rect.min)
                .show(ui.ctx(), |ui| {
                    let frame_rect = Rect::from_min_size(menu_rect.min, Vec2::new(menu_w, menu_h));
                    crate::ui::desktop_clock::paint_styled_surface(
                        ui.painter(),
                        frame_rect,
                        CornerRadius::same(13),
                        pal.popup_fill,
                        pal.inner_border,
                        pal.glass_sheen,
                        pal.accent,
                        config,
                        true,
                        0.85,
                    );
                    let minner = frame_rect.shrink(6.0);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(minner), |ui| {
                        ui.set_clip_rect(minner);
                        egui::ScrollArea::vertical()
                            .id_salt("dock_all_apps_ctx_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if dock_menu_item_with_icon(ui, IconKind::Play, "Open / Run", pal.text, pal.glass_sheen) {
                            action.launch_exec = Some(ctx_menu.app.exec.clone());
                            action.toggle_all_apps = true;
                            close_ctx = true;
                        }
                        if dock_menu_item_with_icon(ui, IconKind::Star, "Run as Administrator", pal.accent, pal.glass_sheen) {
                            action.launch_as_admin = Some(ctx_menu.app.exec.clone());
                            action.toggle_all_apps = true;
                            close_ctx = true;
                        }
                        let is_pinned = config.dock_pinned_apps.iter().any(|p| {
                            p.name.eq_ignore_ascii_case(&ctx_menu.app.name)
                                || (!p.wm_class.is_empty() && p.wm_class.eq_ignore_ascii_case(&ctx_menu.app.wm_class))
                        });
                        if dock_menu_item_with_icon(
                            ui,
                            IconKind::Star,
                            if is_pinned { "Unpin from Dock" } else { "Pin to Dock" },
                            pal.text,
                            pal.glass_sheen,
                        ) {
                            pin_toggle = Some(DockPinnedApp {
                                name: ctx_menu.app.name.clone(),
                                exec: ctx_menu.app.exec.clone(),
                                icon_name: ctx_menu.app.icon_name.clone(),
                                wm_class: ctx_menu.app.wm_class.clone(),
                            });
                            close_ctx = true;
                        }
                        if dock_menu_item_with_icon(ui, IconKind::Disk, "Open File Location", pal.muted, pal.glass_sheen) {
                            open_app_location(&ctx_menu.app.exec);
                            close_ctx = true;
                        }
                        });
                    });
                });
            if close_ctx
                || (ui.input(|i| i.pointer.any_click()) && !ui.rect_contains_pointer(menu_rect))
            {
                *all_apps_ctx_menu = None;
            }
        }
        if load_state.1 {
            ui.ctx().request_repaint();
        }

        if let Some(target) = pin_toggle {
            if let Some(pos) = config.dock_pinned_apps.iter().position(|p| {
                p.name.eq_ignore_ascii_case(&target.name)
                    || (!p.wm_class.is_empty() && p.wm_class.eq_ignore_ascii_case(&target.wm_class))
            }) {
                config.dock_pinned_apps.remove(pos);
            } else {
                config.dock_pinned_apps.push(target);
            }
            action.config_changed = true;
        }

        // Fixed-position borderless bottom Account + Unified Power Footer (with tooltips)
        let footer_top = inner.bottom() - footer_reserved_h + 6.0;
        let footer_area = Rect::from_min_max(
            Pos2::new(inner.left(), footer_top),
            inner.right_bottom(),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(footer_area), |ui| {
            ui.set_clip_rect(footer_area);
            if let Some(pending) = state.confirm_power {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} now?", pending.label()))
                            .size(11.5)
                            .strong()
                            .color(pal.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Cancel").size(10.5).color(pal.muted))
                                    .fill(tint(16))
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(7)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text("Cancel power action")
                            .clicked()
                        {
                            state.confirm_power = None;
                        }
                        let confirm_col = match pending {
                            PowerAction::Shutdown => Color32::from_rgb(228, 88, 92),
                            PowerAction::Restart => Color32::from_rgb(232, 168, 72),
                            _ => pal.accent,
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Confirm")
                                        .size(10.5)
                                        .strong()
                                        .color(fg_on_accent),
                                )
                                .fill(confirm_col)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(format!("Execute {}", pending.label()))
                            .clicked()
                        {
                            action.power_action = Some(pending);
                            state.confirm_power = None;
                            action.toggle_all_apps = true;
                        }
                    });
                });
                ui.add_space(4.0);
            }

            ui.horizontal(|ui| {
                let username = current_os_username();
                let initial = username
                    .chars()
                    .next()
                    .map(|c| c.to_ascii_uppercase().to_string())
                    .unwrap_or_else(|| "U".to_owned());
                let (acc_rect, acc_resp) = ui.allocate_exact_size(Vec2::new(220.0, 32.0), Sense::hover());
                let _ = acc_resp.on_hover_text(format!("{username} · {} installed applications", apps_slice.len()));
                let av_center = Pos2::new(acc_rect.left() + 14.0, acc_rect.center().y);
                ui.painter().circle_filled(av_center, 12.0, pal.accent);
                ui.painter().text(
                    av_center,
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::proportional(11.0),
                    fg_on_accent,
                );
                ui.painter().text(
                    Pos2::new(acc_rect.left() + 34.0, acc_rect.center().y - 5.5),
                    Align2::LEFT_CENTER,
                    username,
                    FontId::proportional(11.5),
                    pal.text,
                );
                ui.painter().text(
                    Pos2::new(acc_rect.left() + 34.0, acc_rect.center().y + 6.5),
                    Align2::LEFT_CENTER,
                    format!("Local Account · {} apps", apps_slice.len()),
                    FontId::proportional(9.0),
                    pal.muted,
                );

                let mut power_btn_rect = Rect::NOTHING;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                    power_btn_rect = rect;
                    let resp = resp
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text("Power, System & Quick Admin Menu");
                    let press_s = if resp.is_pointer_button_down_on() { 0.90 } else { 1.0 };
                    let drect = Rect::from_center_size(rect.center(), rect.size() * press_s);
                    let bg = if state.power_menu_open {
                        Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 48)
                    } else if resp.hovered() {
                        tint(24)
                    } else {
                        tint(12)
                    };
                    ui.painter().rect_filled(drect, CornerRadius::same(9), bg);
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(drect.center(), Vec2::splat(14.0)),
                        IconKind::Power,
                        if state.power_menu_open { pal.accent } else { pal.text },
                    );
                    if resp.clicked() {
                        state.power_menu_open = !state.power_menu_open;
                    }
                });

                if state.power_menu_open {
                    let menu_w = 208.0;
                    let menu_h = 286.0;
                    let mx = (power_btn_rect.right() - menu_w)
                        .clamp(inner.left(), (inner.right() - menu_w).max(inner.left()));
                    let my = (power_btn_rect.top() - menu_h - 6.0).max(inner.top() + 4.0);
                    let pmenu_rect = Rect::from_min_size(Pos2::new(mx, my), Vec2::new(menu_w, menu_h));
                    let mut close_pmenu = false;
                    egui::Area::new(ui.scope_id().with("dock_all_apps_power_area"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(pmenu_rect.min)
                        .show(ui.ctx(), |ui| {
                            let fr = Rect::from_min_size(pmenu_rect.min, Vec2::new(menu_w, menu_h));
                            ui.painter().rect_filled(
                                fr.translate(Vec2::new(0.0, 2.0)),
                                CornerRadius::same(13),
                                Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                            );
                            ui.painter().rect_filled(fr, CornerRadius::same(13), pal.popup_fill);
                            let pinner = fr.shrink(6.0);
                            ui.scope_builder(egui::UiBuilder::new().max_rect(pinner), |ui| {
                                ui.set_clip_rect(pinner);
                                ui.spacing_mut().item_spacing.y = 1.0;
                                for (act, icon, col) in [
                                    (PowerAction::Shutdown, IconKind::Power, Color32::from_rgb(236, 102, 108)),
                                    (PowerAction::Restart, IconKind::Refresh, Color32::from_rgb(236, 184, 86)),
                                    (PowerAction::Sleep, IconKind::Moon, Color32::from_rgb(122, 188, 255)),
                                    (PowerAction::Logout, IconKind::ArrowUp, pal.text),
                                    (PowerAction::Lock, IconKind::Info, pal.text),
                                    (PowerAction::OsSettings, IconKind::Settings, pal.text),
                                    (PowerAction::DeviceManager, IconKind::Sliders, pal.text),
                                    (PowerAction::TaskManager, IconKind::Cpu, pal.text),
                                    (PowerAction::FileExplorer, IconKind::Disk, pal.text),
                                    (PowerAction::CommandPrompt, IconKind::Monitor, pal.text),
                                    (PowerAction::PowerShell, IconKind::Monitor, pal.accent),
                                ] {
                                    if dock_menu_item_with_icon(ui, icon, act.label(), col, pal.glass_sheen) {
                                        if act.requires_confirm() {
                                            state.confirm_power = Some(act);
                                        } else {
                                            action.power_action = Some(act);
                                            action.toggle_all_apps = true;
                                        }
                                        close_pmenu = true;
                                    }
                                }
                            });
                        });
                    if close_pmenu
                        || (ui.input(|i| i.pointer.any_click())
                            && !ui.rect_contains_pointer(pmenu_rect)
                            && !ui.rect_contains_pointer(power_btn_rect))
                    {
                        state.power_menu_open = false;
                    }
                }
            });
        });
    });

    if trigger_refresh {
        state.installed_apps = None;
        state.cached_groups_key = None;
        state.ensure_installed_loaded();
    }
    if trigger_show_desktop {
        show_desktop();
        action.toggle_all_apps = true;
    }

    action
}

fn paint_dock_divider(painter: &egui::Painter, x: f32, cy: f32, h: f32, col: Color32) {
    painter.line_segment(
        [Pos2::new(x, cy - h * 0.5), Pos2::new(x, cy + h * 0.5)],
        Stroke::new(1.0, col),
    );
}

fn paint_launcher_icon(
    painter: &egui::Painter,
    rect: Rect,
    kind: DockLauncherIcon,
    color: Color32,
) {
    match kind {
        DockLauncherIcon::DefaultGrid => {
            let step_x = rect.width() / 3.0;
            let step_y = rect.height() / 3.0;
            let dot_r = (rect.width().min(rect.height()) * 0.11).clamp(1.4, 3.0);
            for row in 0..3 {
                for col in 0..3 {
                    let cx = rect.left() + step_x * (col as f32 + 0.5);
                    let cy = rect.top() + step_y * (row as f32 + 0.5);
                    painter.circle_filled(Pos2::new(cx, cy), dot_r, color);
                }
            }
        }
        DockLauncherIcon::OsLogo => {
            if cfg!(windows) {
                // 4-pane Windows grid
                let gap = 2.0;
                let half_w = (rect.width() - gap) * 0.5;
                let half_h = (rect.height() - gap) * 0.5;
                for (rx, ry) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let pane = Rect::from_min_size(
                        Pos2::new(
                            rect.left() + rx * (half_w + gap),
                            rect.top() + ry * (half_h + gap),
                        ),
                        Vec2::new(half_w, half_h),
                    );
                    painter.rect_filled(pane, CornerRadius::same(1), color);
                }
            } else {
                // Linux distribution / terminal emblem
                painter.rect_stroke(
                    rect,
                    CornerRadius::same(4),
                    Stroke::new(1.5, color),
                    egui::StrokeKind::Inside,
                );
                let c = rect.center();
                painter.line_segment(
                    [
                        Pos2::new(c.x - rect.width() * 0.22, c.y - rect.height() * 0.16),
                        Pos2::new(c.x, c.y),
                    ],
                    Stroke::new(1.5, color),
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x - rect.width() * 0.22, c.y + rect.height() * 0.16),
                        Pos2::new(c.x, c.y),
                    ],
                    Stroke::new(1.5, color),
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + 1.0, c.y + rect.height() * 0.16),
                        Pos2::new(c.x + rect.width() * 0.24, c.y + rect.height() * 0.16),
                    ],
                    Stroke::new(1.5, color),
                );
            }
        }
        DockLauncherIcon::Compass => {
            let r = rect.width().min(rect.height()) * 0.45;
            painter.circle_stroke(rect.center(), r, Stroke::new(1.5, color));
            painter.circle_filled(rect.center(), r * 0.24, color);
        }
        DockLauncherIcon::Layers => {
            let top_r = Rect::from_min_size(rect.min, Vec2::splat(rect.width() * 0.72));
            let bot_r = Rect::from_min_size(
                rect.min + Vec2::splat(rect.width() * 0.28),
                Vec2::splat(rect.width() * 0.72),
            );
            painter.rect_stroke(
                bot_r,
                CornerRadius::same(3),
                Stroke::new(1.4, color),
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(top_r, CornerRadius::same(3), color);
        }
        DockLauncherIcon::Command => {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "⌘",
                FontId::proportional((rect.height() * 0.85).clamp(11.0, 20.0)),
                color,
            );
        }
    }
}

fn paint_dock_app_tile(
    painter: &egui::Painter,
    rect: Rect,
    name: &str,
    tex_id: Option<egui::TextureId>,
    focus_accent: Option<Color32>,
    hovered: bool,
) {
    let cr = CornerRadius::same((rect.width() * 0.28).round().clamp(6.0, 13.0) as u8);
    if let Some(id) = tex_id {
        let tile_bg = if hovered {
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
        };
        painter.rect_filled(rect, cr, tile_bg);
        let icon_inner = rect.shrink((rect.width() * 0.14).clamp(2.5, 5.0));
        painter.image(
            id,
            icon_inner,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        if let Some(acc) = focus_accent {
            painter.rect_stroke(rect, cr, Stroke::new(1.4, acc), egui::StrokeKind::Inside);
        } else if hovered {
            painter.rect_stroke(
                rect,
                cr,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 90)),
                egui::StrokeKind::Inside,
            );
        }
        return;
    }

    let mut hash: u32 = 2166136261;
    for b in name.to_ascii_lowercase().bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(16777619);
    }
    const PALETTE: [[u8; 3]; 8] = [
        [78, 134, 228],
        [142, 102, 224],
        [58, 178, 152],
        [220, 128, 68],
        [212, 86, 118],
        [76, 166, 212],
        [108, 178, 86],
        [196, 154, 72],
    ];
    let [r, g, b] = PALETTE[(hash as usize) % PALETTE.len()];
    painter.rect_filled(rect, cr, Color32::from_rgb(r, g, b));
    if let Some(acc) = focus_accent {
        painter.rect_stroke(rect, cr, Stroke::new(1.6, acc), egui::StrokeKind::Inside);
    } else if hovered {
        painter.rect_stroke(
            rect,
            cr,
            Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, 160)),
            egui::StrokeKind::Inside,
        );
    }
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();
    let badge = if initials.is_empty() {
        "A".to_owned()
    } else {
        initials
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        badge,
        FontId::proportional((rect.height() * 0.42).clamp(9.0, 16.0)),
        Color32::WHITE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_bar_size_grows_with_pinned_and_running_apps() {
        let mut cfg = Config::default();
        let mut st = DockRuntimeState::default();
        let empty_sz = estimate_dock_bar_size(&cfg, &st);

        cfg.dock_pinned_apps.push(DockPinnedApp {
            name: "Firefox".to_owned(),
            exec: "firefox".to_owned(),
            icon_name: "firefox".to_owned(),
            wm_class: "firefox".to_owned(),
        });
        st.running.push(DockRunningApp {
            id: "0x1".to_owned(),
            title: "Terminal".to_owned(),
            app_name: "Kitty".to_owned(),
            wm_class: "kitty".to_owned(),
            exec: "/usr/bin/kitty".to_owned(),
            pid: 42,
            focused: true,
        });
        let full_sz = estimate_dock_bar_size(&cfg, &st);
        assert!(full_sz.x > empty_sz.x);
    }

    #[test]
    fn dock_context_menu_requests_headroom_and_animation_tick() {
        let cfg = Config::default();
        let mut st = DockRuntimeState::default();
        let base_sz = estimate_dock_bar_size(&cfg, &st);
        assert!(!st.needs_animation_tick());
        st.context_menu = Some(DockContextMenu {
            name: "Discord".to_owned(),
            exec: "discord".to_owned(),
            wm_class: "discord".to_owned(),
            icon_name: "discord".to_owned(),
            pinned_idx: Some(0),
            running_id: Some("0x2".to_owned()),
            running_pid: 123,
            anchor_x: 120.0,
        });
        st.ctx_menu_anim = 0.2;
        assert!(st.needs_animation_tick());
        let menu_sz = estimate_dock_bar_size(&cfg, &st);
        assert!(menu_sz.y > base_sz.y);
    }
}
