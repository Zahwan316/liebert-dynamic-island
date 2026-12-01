#[cfg(unix)]
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Stroke,
    Vec2, ViewportBuilder, ViewportId,
};

use crate::battery::{format_remaining, read_battery};
use crate::calendar_types::{
    CalendarCommand, CalendarEvent, format_countdown, format_local_time, upcoming_events,
};
use crate::clock_light::{format_clock, is_valid_timezone};
use crate::config::{
    BackgroundMaterial, COMMON_TIMEZONES, Config, IdleDisplayMode, KaraokeAnimation,
    KaraokeLyricMode, SliderShape, TRANSLATE_LANGUAGES, TaskbarFormat, TaskbarPosition, TextAlign,
    ThemeMode,
};
use crate::platform::light::{self as platform_light, InstalledFont};
use crate::todo::TodoStore;
pub use crate::ui::icons::SETTINGS_WINDOW_TITLE;
use crate::ui::icons::{IconKind, SettingsTab, icon_button, paint_icon, paint_mascot};
use crate::ui::paint_slider_shape;
use crate::updater::{
    UpdateCheckOutcome, UpdateInstallAction, UpdateReleaseInfo, UpdateWorkerMsg, open_release_url,
    spawn_update_check, spawn_update_install,
};

const EMBEDDED_CHANGELOG_MD: &str = include_str!("../../CHANGELOG.md");

#[derive(Clone, Copy)]
struct SettingsPalette {
    is_light: bool,
    panel_solid: Color32,
    window_fill: Color32,
    card_bg: Color32,
    subcard_bg: Color32,
    rail_bg_rgb: [u8; 3],
    widget_inactive: Color32,
    widget_hovered: Color32,
    text: Color32,
    text_strong: Color32,
    muted: Color32,
    subtle: Color32,
    tint_rgb: [u8; 3],
}

impl SettingsPalette {
    fn from_mode(is_light: bool) -> Self {
        if is_light {
            Self {
                is_light: true,
                panel_solid: Color32::from_rgb(242, 244, 249),
                window_fill: Color32::from_rgb(250, 251, 254),
                card_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 240),
                subcard_bg: Color32::from_rgb(233, 237, 245),
                rail_bg_rgb: [255, 255, 255],
                widget_inactive: Color32::from_rgb(228, 232, 241),
                widget_hovered: Color32::from_rgb(214, 220, 233),
                text: Color32::from_rgb(26, 30, 42),
                text_strong: Color32::from_rgb(16, 18, 26),
                muted: Color32::from_rgb(92, 100, 118),
                subtle: Color32::from_rgb(120, 128, 145),
                tint_rgb: [20, 26, 40],
            }
        } else {
            Self {
                is_light: false,
                panel_solid: Color32::from_rgb(14, 15, 19),
                window_fill: Color32::from_rgb(22, 24, 30),
                card_bg: Color32::from_rgba_unmultiplied(19, 21, 28, 236),
                subcard_bg: Color32::from_rgb(26, 28, 36),
                rail_bg_rgb: [19, 20, 26],
                widget_inactive: Color32::from_rgb(31, 33, 41),
                widget_hovered: Color32::from_rgb(44, 47, 58),
                text: Color32::from_rgb(232, 236, 244),
                text_strong: Color32::WHITE,
                muted: Color32::from_rgb(154, 160, 174),
                subtle: Color32::from_rgb(138, 144, 158),
                tint_rgb: [255, 255, 255],
            }
        }
    }

    fn of(ui: &egui::Ui) -> Self {
        Self::from_mode(!ui.visuals().dark_mode)
    }

    fn tint(&self, alpha: u8) -> Color32 {
        let [r, g, b] = self.tint_rgb;
        let a = if self.is_light {
            alpha.saturating_add(6)
        } else {
            alpha
        };
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    fn contrast_on(&self, bg: Color32) -> Color32 {
        let lum = 0.299 * f32::from(bg.r()) + 0.587 * f32::from(bg.g()) + 0.114 * f32::from(bg.b());
        if lum >= 145.0 {
            Color32::from_rgb(18, 22, 30)
        } else {
            Color32::WHITE
        }
    }

    fn readable_accent(&self, accent: [u8; 3]) -> Color32 {
        let lum = 0.299 * f32::from(accent[0])
            + 0.587 * f32::from(accent[1])
            + 0.114 * f32::from(accent[2]);
        if self.is_light && lum > 150.0 {
            let mix = ((lum - 135.0) / 120.0).clamp(0.25, 0.58);
            Color32::from_rgb(
                ((f32::from(accent[0]) * (1.0 - mix)) + 20.0 * mix).round() as u8,
                ((f32::from(accent[1]) * (1.0 - mix)) + 26.0 * mix).round() as u8,
                ((f32::from(accent[2]) * (1.0 - mix)) + 40.0 * mix).round() as u8,
            )
        } else {
            Color32::from_rgb(accent[0], accent[1], accent[2])
        }
    }
}

fn is_light_settings(config: &Config) -> bool {
    config.theme_mode == ThemeMode::Light
}

fn setting_overview(ui: &mut egui::Ui, text: &str) {
    let pal = SettingsPalette::of(ui);
    ui.add(egui::Label::new(RichText::new(text).size(10.0).color(pal.muted)).wrap());
}

fn setting_field_header(ui: &mut egui::Ui, title: &str, desc: &str) {
    let pal = SettingsPalette::of(ui);
    ui.add_space(4.0);
    ui.label(RichText::new(title).size(11.5).strong().color(pal.text));
    if !desc.is_empty() {
        setting_overview(ui, desc);
    }
}

fn setting_new_badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let pal = SettingsPalette::of(ui);
    let bg = Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        if pal.is_light { 215 } else { 52 },
    );
    let fg = if pal.is_light {
        pal.contrast_on(color)
    } else {
        Color32::WHITE
    };
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(8.5).strong().color(fg));
        });
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ChangelogItem {
    section: String,
    text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ChangelogRelease {
    version: String,
    date: String,
    items: Vec<ChangelogItem>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChangelogFilter {
    Latest,
    All,
    Release(usize),
}

pub(crate) struct AboutChangelogState {
    releases: Option<Vec<ChangelogRelease>>,
    filter: ChangelogFilter,
}

impl Default for AboutChangelogState {
    fn default() -> Self {
        Self {
            releases: None,
            filter: ChangelogFilter::Latest,
        }
    }
}

impl AboutChangelogState {
    fn ensure_loaded(&mut self) -> &[ChangelogRelease] {
        self.releases
            .get_or_insert_with(|| parse_changelog_markdown(EMBEDDED_CHANGELOG_MD))
    }
}

fn clean_changelog_inline(raw: &str) -> String {
    let mut no_links = String::with_capacity(raw.len());
    let mut rest = raw.trim();
    while let Some(open) = rest.find('[') {
        no_links.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close_bracket) = after_open.find("](") {
            let label = &after_open[..close_bracket];
            let after_paren = &after_open[close_bracket + 2..];
            if let Some(close_paren) = after_paren.find(')') {
                no_links.push_str(label);
                rest = &after_paren[close_paren + 1..];
                continue;
            }
        }
        no_links.push('[');
        rest = after_open;
    }
    no_links.push_str(rest);

    let mut out = String::with_capacity(no_links.len());
    let chars: Vec<char> = no_links.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            i += 2;
            continue;
        }
        if chars[i] == '`' {
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out.trim().to_owned()
}

fn parse_changelog_markdown(md: &str) -> Vec<ChangelogRelease> {
    let mut releases: Vec<ChangelogRelease> = Vec::new();
    let mut current: Option<ChangelogRelease> = None;
    let mut current_section = String::from("Changes");

    for raw_line in md.lines() {
        let trimmed = raw_line.trim();
        if let Some(heading) = trimmed.strip_prefix("## ") {
            if let Some(prev) = current.take() {
                releases.push(prev);
            }
            let (raw_ver, date) = match heading.rsplit_once(" - ") {
                Some((v, d)) => (v.trim(), d.trim()),
                None => (heading.trim(), ""),
            };
            let version = raw_ver
                .replace(['[', ']'], "")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            current_section = String::from("Changes");
            current = Some(ChangelogRelease {
                version,
                date: date.to_owned(),
                items: Vec::new(),
            });
            continue;
        }

        let Some(rel) = current.as_mut() else {
            continue;
        };

        if let Some(sec) = trimmed.strip_prefix("### ") {
            let clean_sec = clean_changelog_inline(sec);
            if !clean_sec.is_empty() {
                current_section = clean_sec;
            }
        } else if let Some(sub) = raw_line
            .strip_prefix("  - ")
            .or_else(|| raw_line.strip_prefix("    - "))
            .or_else(|| raw_line.strip_prefix("\t- "))
        {
            let text = clean_changelog_inline(sub);
            if !text.is_empty() {
                if let Some(last) = rel.items.last_mut() {
                    last.text.push_str("\n• ");
                    last.text.push_str(&text);
                } else {
                    rel.items.push(ChangelogItem {
                        section: current_section.clone(),
                        text,
                    });
                }
            }
        } else if let Some(bullet) = trimmed.strip_prefix("- ") {
            let text = clean_changelog_inline(bullet);
            if !text.is_empty() {
                rel.items.push(ChangelogItem {
                    section: current_section.clone(),
                    text,
                });
            }
        }
    }

    if let Some(last) = current.take() {
        releases.push(last);
    }
    releases
}

pub(crate) struct UpdateUiState {
    tx: mpsc::Sender<UpdateWorkerMsg>,
    rx: mpsc::Receiver<UpdateWorkerMsg>,
    checking: bool,
    installing: bool,
    status: String,
    available: Option<UpdateReleaseInfo>,
}

impl Default for UpdateUiState {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            checking: false,
            installing: false,
            status: concat!("Installed v", env!("CARGO_PKG_VERSION")).to_owned(),
            available: None,
        }
    }
}

impl UpdateUiState {
    fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                UpdateWorkerMsg::Checked(outcome) => {
                    self.checking = false;
                    match outcome {
                        UpdateCheckOutcome::UpToDate { latest_version } => {
                            self.available = None;
                            self.status = format!("Up to date (v{latest_version})");
                        }
                        UpdateCheckOutcome::UpdateAvailable(info) => {
                            self.status = format!("Update available: v{}", info.version);
                            self.available = Some(info);
                        }
                        UpdateCheckOutcome::Error(err) => {
                            self.status = format!("Check failed: {err}");
                        }
                    }
                }
                UpdateWorkerMsg::InstallFinished(res) => {
                    self.installing = false;
                    match res {
                        Ok(UpdateInstallAction::RelaunchedAndShouldExit(msg)) => {
                            self.status = msg;
                            std::process::exit(0);
                        }
                        Ok(UpdateInstallAction::DownloadedOrOpened(msg)) => {
                            self.status = msg;
                        }
                        Err(err) => {
                            self.status = format!("Update error: {err}");
                        }
                    }
                }
            }
        }
    }

    fn start_check(&mut self, ctx: &egui::Context) {
        if self.checking || self.installing {
            return;
        }
        self.checking = true;
        self.status = "Checking GitHub Releases...".to_owned();
        let wake_ctx = ctx.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
        spawn_update_check(
            env!("CARGO_PKG_VERSION"),
            std::time::Duration::ZERO,
            self.tx.clone(),
            wake,
        );
    }

    fn start_install(&mut self, ctx: &egui::Context) {
        if self.installing {
            return;
        }
        let Some(info) = self.available.clone() else {
            return;
        };
        self.installing = true;
        self.status = format!("Downloading v{}...", info.version);
        let wake_ctx = ctx.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
        spawn_update_install(info, self.tx.clone(), wake);
    }
}

pub struct SettingsWindowState<'a> {
    pub open: &'a mut bool,
    pub focus_requested: &'a mut bool,
    pub tab: &'a mut SettingsTab,
    pub config: &'a mut Config,
    pub todos: &'a mut TodoStore,
    pub new_todo_input: &'a mut String,
    pub calendar_url_input: &'a mut String,
    pub calendar_events: &'a [CalendarEvent],
    pub calendar_status: &'a str,
    pub calendar_cmd_tx: &'a mpsc::Sender<CalendarCommand>,
    pub config_dirty: &'a mut bool,
    pub test_notification_requested: &'a mut bool,
    pub installed_fonts: &'a mut Option<Vec<InstalledFont>>,
    pub font_search: &'a mut String,
}

struct DeferredSettingsState {
    open: bool,
    focus_requested: bool,
    tab: SettingsTab,
    config: Config,
    todos: TodoStore,
    new_todo_input: String,
    calendar_url_input: String,
    calendar_events: Vec<CalendarEvent>,
    calendar_status: String,
    calendar_cmd_tx: mpsc::Sender<CalendarCommand>,
    installed_fonts: Option<Vec<InstalledFont>>,
    font_search: String,
    update_ui: UpdateUiState,
    about_changelogs: AboutChangelogState,
    dirty_from_ui: bool,
    config_dirty_out: bool,
    test_notif_out: bool,
}

fn shared_settings_state() -> &'static Arc<Mutex<Option<DeferredSettingsState>>> {
    static STATE: OnceLock<Arc<Mutex<Option<DeferredSettingsState>>>> = OnceLock::new();
    STATE.get_or_init(|| Arc::new(Mutex::new(None)))
}

pub(crate) fn settings_panel_fill(config: &Config) -> Color32 {
    let wayland_alpha = cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some();
    if is_light_settings(config) {
        return match config.background_material {
            BackgroundMaterial::Solid => Color32::from_rgb(242, 244, 249),
            BackgroundMaterial::Acrylic => {
                if wayland_alpha {
                    Color32::from_rgba_unmultiplied(240, 243, 249, 232)
                } else {
                    Color32::from_rgb(240, 243, 249)
                }
            }
            BackgroundMaterial::FrostedGlass => {
                if wayland_alpha {
                    Color32::from_rgba_unmultiplied(238, 242, 250, 224)
                } else {
                    Color32::from_rgb(238, 242, 250)
                }
            }
            BackgroundMaterial::LiquidGlass => {
                if wayland_alpha {
                    Color32::from_rgba_unmultiplied(236, 241, 250, 218)
                } else {
                    Color32::from_rgb(236, 241, 250)
                }
            }
            BackgroundMaterial::Glassmorphism => {
                if wayland_alpha {
                    Color32::from_rgba_unmultiplied(238, 242, 250, 222)
                } else {
                    Color32::from_rgb(238, 242, 250)
                }
            }
        };
    }
    match config.background_material {
        BackgroundMaterial::Solid => Color32::from_rgb(14, 15, 19),
        BackgroundMaterial::Acrylic => {
            if wayland_alpha {
                Color32::from_rgba_unmultiplied(15, 17, 23, 224)
            } else {
                Color32::from_rgb(16, 18, 24)
            }
        }
        BackgroundMaterial::FrostedGlass => {
            if wayland_alpha {
                Color32::from_rgba_unmultiplied(20, 24, 33, 214)
            } else {
                Color32::from_rgb(20, 24, 33)
            }
        }
        BackgroundMaterial::LiquidGlass => {
            if wayland_alpha {
                Color32::from_rgba_unmultiplied(13, 16, 24, 206)
            } else {
                Color32::from_rgb(14, 17, 26)
            }
        }
        BackgroundMaterial::Glassmorphism => {
            if wayland_alpha {
                Color32::from_rgba_unmultiplied(16, 18, 28, 212)
            } else {
                Color32::from_rgb(16, 18, 28)
            }
        }
    }
}

fn paint_settings_material_backdrop(ui: &egui::Ui, config: &Config) {
    let rect = ui.max_rect().expand(10.0);
    let painter = ui.painter();
    let [ar, ag, ab] = config.accent_color;
    let light = is_light_settings(config);
    match config.background_material {
        BackgroundMaterial::Solid => {}
        BackgroundMaterial::Acrylic => {
            painter.circle_filled(
                Pos2::new(
                    rect.left() + rect.width() * 0.20,
                    rect.top() + rect.height() * 0.18,
                ),
                rect.width() * 0.34,
                Color32::from_rgba_unmultiplied(ar, ag, ab, if light { 22 } else { 16 }),
            );
            // Coarse acrylic micro-grain (step=48) keeps CPU/vertex load tiny when maximized.
            let step = 48.0;
            let mut y = rect.top() + 12.0;
            let mut row = 0u32;
            let dot_col = if light {
                Color32::from_rgba_unmultiplied(24, 32, 48, 8)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 7)
            };
            while y < rect.bottom() {
                let mut x = rect.left() + if row.is_multiple_of(2) { 10.0 } else { 34.0 };
                while x < rect.right() {
                    painter.rect_filled(
                        Rect::from_min_size(Pos2::new(x, y), Vec2::splat(1.2)),
                        CornerRadius::ZERO,
                        dot_col,
                    );
                    x += step;
                }
                row += 1;
                y += step;
            }
        }
        BackgroundMaterial::FrostedGlass => {
            let top_band = Rect::from_min_max(
                rect.min,
                Pos2::new(rect.right(), rect.top() + rect.height() * 0.45),
            );
            painter.rect_filled(
                top_band,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(210, 224, 248, if light { 26 } else { 12 }),
            );
            painter.circle_filled(
                Pos2::new(
                    rect.right() - rect.width() * 0.18,
                    rect.top() + rect.height() * 0.24,
                ),
                rect.width() * 0.30,
                Color32::from_rgba_unmultiplied(ar, ag, ab, 18),
            );
        }
        BackgroundMaterial::LiquidGlass => {
            let top_sheen = Rect::from_min_max(
                rect.min,
                Pos2::new(rect.right(), rect.top() + rect.height() * 0.34),
            );
            painter.rect_filled(
                top_sheen,
                CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(255, 255, 255, if light { 40 } else { 16 }),
            );
            painter.circle_filled(
                Pos2::new(rect.left() + rect.width() * 0.25, rect.top() + 18.0),
                rect.width() * 0.28,
                Color32::from_rgba_unmultiplied(ar, ag, ab, 24),
            );
            painter.circle_filled(
                Pos2::new(rect.right() - rect.width() * 0.22, rect.bottom() - 24.0),
                rect.width() * 0.24,
                Color32::from_rgba_unmultiplied(150, 200, 255, if light { 28 } else { 16 }),
            );
        }
        BackgroundMaterial::Glassmorphism => {
            painter.circle_filled(
                Pos2::new(
                    rect.left() + rect.width() * 0.22,
                    rect.top() + rect.height() * 0.20,
                ),
                rect.width() * 0.34,
                Color32::from_rgba_unmultiplied(ar, ag, ab, 28),
            );
            painter.circle_filled(
                Pos2::new(
                    rect.right() - rect.width() * 0.20,
                    rect.bottom() - rect.height() * 0.22,
                ),
                rect.width() * 0.32,
                Color32::from_rgba_unmultiplied(110, 175, 255, 22),
            );
            painter.rect_filled(
                rect,
                CornerRadius::ZERO,
                if light {
                    Color32::from_rgba_unmultiplied(248, 250, 255, 42)
                } else {
                    Color32::from_rgba_unmultiplied(10, 12, 18, 56)
                },
            );
        }
    }
}

fn bento_card(
    ui: &mut egui::Ui,
    width: f32,
    min_height: f32,
    _accent: [u8; 3],
    title: &str,
    badge: Option<(&str, Color32)>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let pal = SettingsPalette::of(ui);
    let w = width.max(160.0);
    let frame = egui::Frame::new()
        .fill(pal.card_bg)
        .corner_radius(CornerRadius::same(13))
        .inner_margin(egui::Margin::same(11));
    ui.allocate_ui_with_layout(
        Vec2::new(w, min_height),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            frame.show(ui, |ui| {
                let inner_w = (w - 24.0).max(120.0);
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                if min_height > 24.0 {
                    ui.set_min_height((min_height - 24.0).max(20.0));
                }
                ui.label(
                    RichText::new(title)
                        .strong()
                        .size(12.5)
                        .color(pal.text_strong),
                );
                if let Some((subtitle, badge_col)) = badge {
                    let b_col = if pal.is_light {
                        pal.readable_accent([badge_col.r(), badge_col.g(), badge_col.b()])
                    } else {
                        badge_col
                    };
                    ui.label(RichText::new(subtitle).size(10.0).color(b_col).weak());
                }
                ui.add_space(5.0);
                add_contents(ui);
            });
        },
    );
}

fn bento_2col(ui: &mut egui::Ui, gap: f32, mut col_fn: impl FnMut(&mut egui::Ui, f32, usize)) {
    let avail = ui.available_width();
    if avail >= 480.0 {
        let col_w = ((avail - gap) * 0.5).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            col_fn(ui, col_w, 0);
            col_fn(ui, col_w, 1);
        });
    } else {
        col_fn(ui, avail, 0);
        ui.add_space(gap);
        col_fn(ui, avail, 1);
    }
}

fn paint_settings_pill_bar(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    frac: f32,
    fill_col: Color32,
) {
    let pal = SettingsPalette::of(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width.max(24.0), height), Sense::hover());
    let r = (height * 0.5).ceil().clamp(1.0, 16.0) as u8;
    let cr = CornerRadius::same(r);
    ui.painter().rect_filled(rect, cr, pal.tint(22));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.01 {
        let fw = (rect.width() * f).max(height.min(rect.width()));
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(fw, height)),
            cr,
            fill_col,
        );
    }
}

fn pill_toggle_chip(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    accent: [u8; 3],
    min_size: Vec2,
) -> egui::Response {
    let pal = SettingsPalette::of(ui);
    let [ar, ag, ab] = accent;
    let fill = if selected {
        Color32::from_rgba_unmultiplied(ar, ag, ab, if pal.is_light { 220 } else { 64 })
    } else {
        pal.widget_inactive
    };
    let text_col = if selected {
        if pal.is_light {
            pal.contrast_on(Color32::from_rgb(ar, ag, ab))
        } else {
            Color32::WHITE
        }
    } else {
        pal.muted
    };
    ui.add(
        egui::Button::new(RichText::new(label).color(text_col).size(11.5))
            .min_size(min_size)
            .fill(fill)
            .corner_radius(CornerRadius::same(9)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

pub(crate) struct SettingsBodyState<'a> {
    pub tab: &'a mut SettingsTab,
    pub config: &'a mut Config,
    pub todos: &'a mut TodoStore,
    pub new_todo_input: &'a mut String,
    pub calendar_url_input: &'a mut String,
    pub calendar_events: &'a [CalendarEvent],
    pub calendar_status: &'a str,
    pub calendar_cmd_tx: Option<&'a mpsc::Sender<CalendarCommand>>,
    pub config_dirty: &'a mut bool,
    pub todos_dirty: &'a mut bool,
    pub test_notification_requested: &'a mut bool,
    pub calendar_set_url_requested: &'a mut Option<String>,
    pub calendar_refresh_requested: &'a mut bool,
    pub check_update_requested: &'a mut bool,
    pub install_update_requested: &'a mut bool,
    pub update_ui: &'a UpdateUiState,
    pub about_changelogs: &'a mut AboutChangelogState,
    pub installed_fonts: &'a mut Option<Vec<InstalledFont>>,
    pub font_search: &'a mut String,
}

fn render_settings_header_card(
    ui: &mut egui::Ui,
    main_w: f32,
    st: &mut SettingsBodyState<'_>,
    _accent_col: Color32,
    ar: u8,
    ag: u8,
    ab: u8,
) {
    let pal = SettingsPalette::of(ui);
    let accent_c = Color32::from_rgb(ar, ag, ab);
    let header_frame = egui::Frame::new()
        .fill(pal.card_bg)
        .corner_radius(CornerRadius::same(13))
        .inner_margin(egui::Margin::symmetric(12, 8));
    header_frame.show(ui, |ui| {
        let inner_w = (main_w - 26.0).max(160.0);
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    RichText::new(st.tab.label())
                        .strong()
                        .size(15.0)
                        .color(pal.text_strong),
                );
                ui.add(
                    egui::Label::new(RichText::new(st.tab.subtitle()).size(10.5).color(pal.muted))
                        .wrap(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let test_fill = if pal.is_light {
                    Color32::from_rgba_unmultiplied(ar, ag, ab, 215)
                } else {
                    Color32::from_rgba_unmultiplied(ar, ag, ab, 60)
                };
                let test_fg = if pal.is_light {
                    pal.contrast_on(accent_c)
                } else {
                    Color32::WHITE
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new("Test Popup").size(11.0).color(test_fg))
                            .fill(test_fill)
                            .corner_radius(CornerRadius::same(9)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    *st.test_notification_requested = true;
                }
                let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                ui.painter().rect_filled(
                    badge_rect,
                    CornerRadius::same(10),
                    if pal.is_light {
                        pal.subcard_bg
                    } else {
                        Color32::from_rgb(10, 10, 14)
                    },
                );
                let eye_dir = ui
                    .input(|i| i.pointer.hover_pos())
                    .map(|p| {
                        let d = p - badge_rect.center();
                        Vec2::new(
                            (d.x / 180.0).clamp(-1.0, 1.0),
                            (d.y / 180.0).clamp(-1.0, 1.0),
                        )
                    })
                    .unwrap_or(Vec2::ZERO);
                paint_mascot(
                    ui.painter(),
                    Rect::from_center_size(badge_rect.center(), Vec2::splat(22.0)),
                    eye_dir,
                    pal.text_strong,
                );
            });
        });
    });
}

fn render_active_settings_tab_scroll(ui: &mut egui::Ui, st: &mut SettingsBodyState<'_>) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| match *st.tab {
            SettingsTab::Appearance => render_display_tab(
                ui,
                st.config,
                st.config_dirty,
                st.installed_fonts,
                st.font_search,
            ),
            SettingsTab::Lyrics => {
                render_lyrics_tab(ui, st.config, st.config_dirty);
            }
            SettingsTab::Features => render_features_tab(
                ui,
                st.config,
                st.config_dirty,
                st.test_notification_requested,
            ),
            SettingsTab::Updates => render_updates_tab(
                ui,
                st.config,
                st.config_dirty,
                st.check_update_requested,
                st.install_update_requested,
                st.update_ui,
            ),
            SettingsTab::System => {
                render_system_tab(ui, st.config, st.config_dirty);
            }
            SettingsTab::Battery => {
                render_battery_tab(ui, st.config, st.config_dirty);
            }
            SettingsTab::Todo => {
                *st.todos_dirty |=
                    render_todo_tab(ui, st.config.accent_color, st.todos, st.new_todo_input);
            }
            SettingsTab::Calendar => render_calendar_tab(ui, st),
            SettingsTab::About => render_about_tab(ui, st.config, st.about_changelogs),
        });
}

pub(crate) fn render_settings_tabs_body(ui: &mut egui::Ui, st: &mut SettingsBodyState<'_>) {
    paint_settings_material_backdrop(ui, st.config);
    let left = ui.input(|i| i.key_pressed(egui::Key::ArrowLeft));
    let right = ui.input(|i| i.key_pressed(egui::Key::ArrowRight));
    if !ui.ctx().memory(|m| m.focused().is_some()) && (left || right) {
        let tabs = SettingsTab::all();
        let pos = tabs.iter().position(|t| *t == *st.tab).unwrap_or(0);
        let next = (pos as i32 + if left { -1 } else { 1 }).rem_euclid(tabs.len() as i32) as usize;
        *st.tab = tabs[next];
    }

    let pal = SettingsPalette::of(ui);
    let [ar, ag, ab] = st.config.accent_color;
    let accent_col = pal.readable_accent(st.config.accent_color);
    let avail_w = ui.available_width();
    let total_h = ui.available_height().max(240.0);
    let rail_alpha = match st.config.background_material {
        BackgroundMaterial::Solid => 245,
        BackgroundMaterial::Acrylic => 224,
        BackgroundMaterial::FrostedGlass => 216,
        BackgroundMaterial::LiquidGlass => 206,
        BackgroundMaterial::Glassmorphism => 214,
    };
    let [rr, rg, rb] = pal.rail_bg_rgb;
    let rail_fill = Color32::from_rgba_unmultiplied(rr, rg, rb, rail_alpha);
    if avail_w < 580.0 {
        // Compact responsive navigation strip for narrow Settings viewports.
        let nav_frame = egui::Frame::new()
            .fill(rail_fill)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(8, 6));
        nav_frame.show(ui, |ui| {
            ui.set_min_width((avail_w - 18.0).max(160.0));
            egui::ScrollArea::horizontal()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        for tab in SettingsTab::all() {
                            let selected = *st.tab == tab;
                            if pill_toggle_chip(
                                ui,
                                tab.label(),
                                selected,
                                st.config.accent_color,
                                Vec2::new(66.0, 26.0),
                            )
                            .clicked()
                            {
                                *st.tab = tab;
                            }
                        }
                    });
                });
        });
        ui.add_space(8.0);
        render_settings_header_card(ui, avail_w, st, accent_col, ar, ag, ab);
        ui.add_space(8.0);
        render_active_settings_tab_scroll(ui, st);
        return;
    }

    let sidebar_w = if avail_w < 700.0 { 118.0 } else { 138.0 };
    let gap = 10.0;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        // Left Dashboard Sidebar Rail.
        let rail_frame = egui::Frame::new()
            .fill(rail_fill)
            .corner_radius(CornerRadius::same(14))
            .inner_margin(egui::Margin::same(8));
        ui.allocate_ui_with_layout(
            Vec2::new(sidebar_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                rail_frame.show(ui, |ui| {
                    ui.set_min_width(sidebar_w - 18.0);
                    ui.set_min_height((total_h - 18.0).max(240.0));

                    // Brand pill with live mini Mascot.
                    let brand_frame = egui::Frame::new()
                        .fill(pal.subcard_bg)
                        .corner_radius(CornerRadius::same(11))
                        .inner_margin(egui::Margin::symmetric(8, 7));
                    brand_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 7.0;
                            let (m_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                            ui.painter().rect_filled(
                                m_rect,
                                CornerRadius::same(6),
                                if pal.is_light {
                                    pal.widget_inactive
                                } else {
                                    Color32::from_rgb(10, 10, 13)
                                },
                            );
                            let eye_dir = ui
                                .input(|i| i.pointer.hover_pos())
                                .map(|p| {
                                    let d = p - m_rect.center();
                                    Vec2::new(
                                        (d.x / 180.0).clamp(-1.0, 1.0),
                                        (d.y / 180.0).clamp(-1.0, 1.0),
                                    )
                                })
                                .unwrap_or(Vec2::ZERO);
                            paint_mascot(
                                ui.painter(),
                                Rect::from_center_size(m_rect.center(), Vec2::splat(16.0)),
                                eye_dir,
                                pal.text_strong,
                            );
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(
                                    RichText::new("Liebert")
                                        .strong()
                                        .size(12.0)
                                        .color(pal.text_strong),
                                );
                                ui.label(RichText::new("Dashboard").size(9.5).color(pal.muted));
                            });
                        });
                    });

                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .id_salt("settings_sidebar_scroll")
                        .max_height((total_h - 150.0).max(80.0))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            for tab in SettingsTab::all() {
                                let selected = *st.tab == tab;
                                let row_w = sidebar_w - 18.0;
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(row_w, 29.0), Sense::click());
                                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                let fill = if selected {
                                    Color32::from_rgba_unmultiplied(
                                        ar,
                                        ag,
                                        ab,
                                        if pal.is_light { 38 } else { 48 },
                                    )
                                } else if resp.hovered() {
                                    pal.tint(14)
                                } else {
                                    Color32::TRANSPARENT
                                };
                                ui.painter().rect_filled(rect, CornerRadius::same(9), fill);
                                if selected {
                                    let pill = Rect::from_min_size(
                                        Pos2::new(rect.left() + 3.0, rect.center().y - 7.0),
                                        Vec2::new(3.0, 14.0),
                                    );
                                    ui.painter().rect_filled(
                                        pill,
                                        CornerRadius::same(2),
                                        accent_col,
                                    );
                                }
                                let icon_col = if selected { accent_col } else { pal.muted };
                                let icon_rect = Rect::from_center_size(
                                    Pos2::new(rect.left() + 18.0, rect.center().y),
                                    Vec2::splat(12.0),
                                );
                                paint_icon(ui.painter(), icon_rect, tab.icon(), icon_col);
                                let text_col = if selected { pal.text_strong } else { pal.muted };
                                ui.painter().text(
                                    Pos2::new(rect.left() + 32.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    tab.label(),
                                    FontId::proportional(11.5),
                                    text_col,
                                );
                                if resp.clicked() {
                                    *st.tab = tab;
                                }
                            }
                        });

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        let mode_str = if st.config.notch_dock_mode {
                            "Mode: Top Notch"
                        } else {
                            "Mode: Floating"
                        };
                        egui::Frame::new()
                            .fill(pal.subcard_bg)
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(8, 6))
                            .show(ui, |ui| {
                                ui.set_min_width(sidebar_w - 34.0);
                                ui.label(RichText::new(mode_str).size(10.0).color(pal.muted));
                                let (preview, tz_lbl) = format_clock(
                                    chrono::Utc::now(),
                                    &st.config.clock_timezone,
                                    st.config.clock_24h,
                                    false,
                                );
                                ui.label(
                                    RichText::new(format!("{preview} · {tz_lbl}"))
                                        .size(9.5)
                                        .monospace()
                                        .color(accent_col),
                                );
                            });
                    });
                });
            },
        );

        // Right Dashboard Content Area.
        let main_w = ui.available_width().max(220.0);
        ui.allocate_ui_with_layout(
            Vec2::new(main_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_clip_rect(ui.max_rect());
                render_settings_header_card(ui, main_w, st, accent_col, ar, ag, ab);
                ui.add_space(8.0);
                render_active_settings_tab_scroll(ui, st);
            },
        );
    });
}

pub fn render_settings_viewport(ctx: &egui::Context, st: SettingsWindowState<'_>) {
    let shared = Arc::clone(shared_settings_state());
    {
        let Ok(mut guard) = shared.lock() else {
            return;
        };
        if let Some(ds) = guard.as_mut() {
            if ds.dirty_from_ui {
                *st.open = ds.open;
                *st.focus_requested = ds.focus_requested;
                *st.tab = ds.tab;
                *st.config = ds.config.clone();
                *st.todos = ds.todos.clone();
                *st.new_todo_input = ds.new_todo_input.clone();
                *st.calendar_url_input = ds.calendar_url_input.clone();
                *st.installed_fonts = ds.installed_fonts.clone();
                *st.font_search = ds.font_search.clone();
                if ds.config_dirty_out {
                    *st.config_dirty = true;
                }
                if ds.test_notif_out {
                    *st.test_notification_requested = true;
                }
                ds.dirty_from_ui = false;
                ds.config_dirty_out = false;
                ds.test_notif_out = false;
            }
            if !*st.open {
                *guard = None;
                return;
            }
            ds.open = *st.open;
            ds.focus_requested = *st.focus_requested;
            ds.tab = *st.tab;
            ds.config = st.config.clone();
            ds.todos = st.todos.clone();
            ds.new_todo_input = st.new_todo_input.clone();
            ds.calendar_url_input = st.calendar_url_input.clone();
            if ds.calendar_status != st.calendar_status
                || ds.calendar_events.len() != st.calendar_events.len()
            {
                ds.calendar_events = st.calendar_events.to_vec();
                ds.calendar_status = st.calendar_status.to_owned();
            }
            ds.calendar_cmd_tx = st.calendar_cmd_tx.clone();
            if ds.installed_fonts.is_none() && st.installed_fonts.is_some() {
                ds.installed_fonts = st.installed_fonts.clone();
            }
            ds.font_search = st.font_search.clone();
        } else {
            if !*st.open {
                return;
            }
            *guard = Some(DeferredSettingsState {
                open: *st.open,
                focus_requested: *st.focus_requested,
                tab: *st.tab,
                config: st.config.clone(),
                todos: st.todos.clone(),
                new_todo_input: st.new_todo_input.clone(),
                calendar_url_input: st.calendar_url_input.clone(),
                calendar_events: st.calendar_events.to_vec(),
                calendar_status: st.calendar_status.to_owned(),
                calendar_cmd_tx: st.calendar_cmd_tx.clone(),
                installed_fonts: st.installed_fonts.clone(),
                font_search: st.font_search.clone(),
                update_ui: UpdateUiState::default(),
                about_changelogs: AboutChangelogState::default(),
                dirty_from_ui: false,
                config_dirty_out: false,
                test_notif_out: false,
            });
        }
    }

    let root_ctx = ctx.clone();
    ctx.show_viewport_deferred(
        ViewportId::from_hash_of("liebert_settings"),
        ViewportBuilder::default()
            .with_title(SETTINGS_WINDOW_TITLE)
            .with_app_id("liebert-dynamic-island-settings")
            .with_icon(super::app_icon_data())
            .with_inner_size([600.0, 400.0])
            .with_min_inner_size([380.0, 340.0])
            .with_active(true)
            .with_resizable(true),
        move |ui, _class| {
            let Ok(mut guard) = shared.lock() else {
                return;
            };
            let Some(ds) = guard.as_mut() else {
                return;
            };
            if !ds.open {
                return;
            }
            if ui.input(|i| i.viewport().close_requested()) {
                ds.open = false;
                ds.focus_requested = false;
                ds.dirty_from_ui = true;
                root_ctx.request_repaint();
                return;
            }
            if ds.focus_requested {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
                ds.focus_requested = false;
                ds.dirty_from_ui = true;
            }

            apply_settings_theme(ui, ds.config.accent_color, is_light_settings(&ds.config));
            let panel_frame = egui::Frame::new()
                .fill(settings_panel_fill(&ds.config))
                .inner_margin(egui::Margin::same(10));

            let mut local_config_dirty = false;
            let mut local_todos_dirty = false;
            let mut local_test_notif = false;
            let mut check_update_requested = false;
            let mut install_update_requested = false;
            let prev_tab = ds.tab;
            let prev_new_todo = ds.new_todo_input.clone();
            let prev_cal_url = ds.calendar_url_input.clone();
            let prev_font_search = ds.font_search.clone();
            let prev_todo_len = ds.todos.items.len();

            ds.update_ui.poll();

            egui::CentralPanel::default()
                .frame(panel_frame)
                .show(ui, |ui| {
                    let ds = &mut *ds;
                    render_settings_tabs_body(
                        ui,
                        &mut SettingsBodyState {
                            tab: &mut ds.tab,
                            config: &mut ds.config,
                            todos: &mut ds.todos,
                            new_todo_input: &mut ds.new_todo_input,
                            calendar_url_input: &mut ds.calendar_url_input,
                            calendar_events: &ds.calendar_events,
                            calendar_status: &ds.calendar_status,
                            calendar_cmd_tx: Some(&ds.calendar_cmd_tx),
                            config_dirty: &mut local_config_dirty,
                            todos_dirty: &mut local_todos_dirty,
                            test_notification_requested: &mut local_test_notif,
                            calendar_set_url_requested: &mut None,
                            calendar_refresh_requested: &mut false,
                            check_update_requested: &mut check_update_requested,
                            install_update_requested: &mut install_update_requested,
                            update_ui: &ds.update_ui,
                            about_changelogs: &mut ds.about_changelogs,
                            installed_fonts: &mut ds.installed_fonts,
                            font_search: &mut ds.font_search,
                        },
                    );
                });

            if check_update_requested {
                ds.update_ui.start_check(ui.ctx());
            }
            if install_update_requested {
                ds.update_ui.start_install(ui.ctx());
            }

            if local_config_dirty
                || local_todos_dirty
                || local_test_notif
                || ds.tab != prev_tab
                || ds.new_todo_input != prev_new_todo
                || ds.calendar_url_input != prev_cal_url
                || ds.font_search != prev_font_search
                || ds.todos.items.len() != prev_todo_len
            {
                ds.config_dirty_out |= local_config_dirty;
                ds.test_notif_out |= local_test_notif;
                ds.dirty_from_ui = true;
                root_ctx.request_repaint();
            }
        },
    );
}

pub enum SettingsIpcTarget {
    #[cfg(unix)]
    Unix(PathBuf),
    Tcp(String),
}

pub struct StandaloneSettingsApp {
    tab: SettingsTab,
    pub config: Config,
    todos: TodoStore,
    new_todo_input: String,
    calendar_url_input: String,
    installed_fonts: Option<Vec<InstalledFont>>,
    font_search: String,
    applied_font_name: String,
    ipc_target: Option<SettingsIpcTarget>,
    update_ui: UpdateUiState,
    about_changelogs: AboutChangelogState,
}

impl StandaloneSettingsApp {
    pub fn new(ipc_target: Option<SettingsIpcTarget>) -> Self {
        let config = Config::load();
        let calendar_url_input = config.google_calendar_ics_url.clone();
        let applied_font_name = config.font_name.clone();
        let todos = TodoStore::load();
        Self {
            tab: SettingsTab::Appearance,
            config,
            todos,
            new_todo_input: String::new(),
            calendar_url_input,
            installed_fonts: None,
            font_search: String::new(),
            applied_font_name,
            ipc_target,
            update_ui: UpdateUiState::default(),
            about_changelogs: AboutChangelogState::default(),
        }
    }

    fn notify(&self, line: &str) {
        use std::io::Write;
        use std::net::TcpStream;
        use std::time::Duration;

        let Some(target) = &self.ipc_target else {
            return;
        };
        match target {
            #[cfg(unix)]
            SettingsIpcTarget::Unix(path) => {
                if let Ok(mut stream) = std::os::unix::net::UnixStream::connect(path) {
                    let _ = stream.write_all(line.as_bytes());
                    let _ = stream.write_all(b"\n");
                }
            }
            SettingsIpcTarget::Tcp(addr) => {
                if let Ok(sock) = addr.parse()
                    && let Ok(mut stream) =
                        TcpStream::connect_timeout(&sock, Duration::from_millis(200))
                {
                    let _ = stream.write_all(line.as_bytes());
                    let _ = stream.write_all(b"\n");
                }
            }
        }
    }

    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        apply_settings_theme(
            ui,
            self.config.accent_color,
            is_light_settings(&self.config),
        );
        let panel_frame = egui::Frame::new()
            .fill(settings_panel_fill(&self.config))
            .inner_margin(egui::Margin::same(10));

        let mut config_dirty = false;
        let mut todos_dirty = false;
        let mut test_notif = false;
        let mut cal_set_url = None;
        let mut cal_refresh = false;
        let mut check_update_requested = false;
        let mut install_update_requested = false;
        self.update_ui.poll();
        let cal_status = if self.config.google_calendar_ics_url.is_empty() {
            "Not configured"
        } else {
            "Configured (synced in overlay)"
        };

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ui, |ui| {
                render_settings_tabs_body(
                    ui,
                    &mut SettingsBodyState {
                        tab: &mut self.tab,
                        config: &mut self.config,
                        todos: &mut self.todos,
                        new_todo_input: &mut self.new_todo_input,
                        calendar_url_input: &mut self.calendar_url_input,
                        calendar_events: &[],
                        calendar_status: cal_status,
                        calendar_cmd_tx: None,
                        config_dirty: &mut config_dirty,
                        todos_dirty: &mut todos_dirty,
                        test_notification_requested: &mut test_notif,
                        calendar_set_url_requested: &mut cal_set_url,
                        calendar_refresh_requested: &mut cal_refresh,
                        check_update_requested: &mut check_update_requested,
                        install_update_requested: &mut install_update_requested,
                        update_ui: &self.update_ui,
                        about_changelogs: &mut self.about_changelogs,
                        installed_fonts: &mut self.installed_fonts,
                        font_search: &mut self.font_search,
                    },
                );
            });

        if config_dirty {
            if self.config.font_name != self.applied_font_name {
                self.applied_font_name = self.config.font_name.clone();
                crate::ui::apply_configured_fonts_light(ui.ctx(), &self.applied_font_name);
            }
            if let Err(err) = self.config.save() {
                eprintln!("Failed to save config: {err}");
            } else {
                if let Err(err) = platform_light::set_autostart(self.config.start_with_os) {
                    eprintln!("Failed to apply autostart setting: {err}");
                }
                self.notify("config");
            }
        }
        if todos_dirty {
            self.notify("todos");
        }
        if test_notif {
            self.notify("test_notif");
        }
        if let Some(url) = cal_set_url {
            self.notify(&format!("cal_url:{url}"));
        }
        if cal_refresh {
            self.notify("cal_refresh");
        }
        if check_update_requested {
            self.update_ui.start_check(ui.ctx());
            self.notify("check_update");
        }
        if install_update_requested {
            if self.ipc_target.is_some() {
                self.update_ui.status = "Installer triggered in overlay popup.".to_owned();
                self.notify("install_update");
            } else {
                self.update_ui.start_install(ui.ctx());
            }
        }
    }
}

#[allow(dead_code)] // Used by liebert-settings; liebert-x11 calls settings_eframe::run_x11_settings.
pub fn run_standalone_settings(ipc_target: Option<SettingsIpcTarget>) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return crate::platform::wayland_settings::run_wayland_settings(
            StandaloneSettingsApp::new(ipc_target),
        );
    }

    #[cfg(windows)]
    {
        crate::platform::windows_settings::run_windows_settings(StandaloneSettingsApp::new(
            ipc_target,
        ))
    }

    #[cfg(not(windows))]
    {
        crate::ui::settings_eframe::run_x11_settings(ipc_target)
    }
}

fn render_display_tab(
    ui: &mut egui::Ui,
    config: &mut Config,
    config_dirty: &mut bool,
    installed_fonts: &mut Option<Vec<InstalledFont>>,
    font_search: &mut String,
) {
    let mut changed = false;
    let accent = config.accent_color;
    let accent_col = Color32::from_rgb(accent[0], accent[1], accent[2]);
    let gap = 8.0;

    bento_2col(ui, gap, |ui, col_w, col| match col {
        0 => {
            bento_card(
                ui,
                col_w,
                248.0,
                accent,
                "Surface, Geometry & Delays",
                None,
                |ui| {
                    ui.spacing_mut().slider_width =
                        (ui.available_width() * 0.44).clamp(85.0, 175.0);
                    let btn_w = ((ui.available_width() - 6.0) * 0.5).clamp(72.0, 160.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        setting_new_badge(ui, "NEW", accent_col);
                        if pill_toggle_chip(
                            ui,
                            "Top Notch",
                            config.notch_dock_mode,
                            accent,
                            Vec2::new(btn_w, 28.0),
                        )
                        .clicked()
                            && !config.notch_dock_mode
                        {
                            config.notch_dock_mode = true;
                            changed = true;
                        }
                        if pill_toggle_chip(
                            ui,
                            "Floating",
                            !config.notch_dock_mode,
                            accent,
                            Vec2::new(btn_w, 28.0),
                        )
                        .clicked()
                            && config.notch_dock_mode
                        {
                            config.notch_dock_mode = false;
                            changed = true;
                        }
                    });
                    setting_overview(
                        ui,
                        "Pin the pill flush against the top display edge (Top Notch) or float it slightly below (Floating).",
                    );
                    setting_field_header(
                        ui,
                        "Top Offset (px)",
                        "Vertical margin in pixels below the top screen edge when Floating.",
                    );
                    changed |= ui
                        .add_enabled(
                            !config.notch_dock_mode,
                            egui::Slider::new(&mut config.top_offset_px, 0.0..=60.0),
                        )
                        .changed();
                    setting_field_header(
                        ui,
                        "UI Scale",
                        "Global scale multiplier for overlay icons, cards, and text.",
                    );
                    changed |= ui
                        .add(egui::Slider::new(&mut config.scale, 0.75..=1.5))
                        .changed();
                    changed |= ui
                        .checkbox(&mut config.auto_width, "Automatic width")
                        .changed();
                    setting_overview(
                        ui,
                        "Animate the idle lyrics pill width to follow changing lyric lines. Expanded cards keep a fixed width.",
                    );
                    setting_field_header(
                        ui,
                        "Idle Width (px)",
                        "Base width of the pill in logical pixels while idle.",
                    );
                    changed |= ui
                        .add(egui::Slider::new(&mut config.idle_width, 110.0..=240.0))
                        .changed();
                    setting_field_header(
                        ui,
                        "Expanded Width (px)",
                        "Card width in logical pixels when expanded into dashboard tabs.",
                    );
                    changed |= ui
                        .add(egui::Slider::new(&mut config.expanded_width, 320.0..=520.0))
                        .changed();
                    setting_field_header(
                        ui,
                        "Corner Radius (px)",
                        "Corner roundness in pixels for idle pill and expanded views.",
                    );
                    changed |= ui
                        .add(egui::Slider::new(&mut config.corner_radius, 8..=28))
                        .changed();
                    setting_field_header(
                        ui,
                        "Auto-collapse (s)",
                        "Seconds after cursor leaves before an expanded card collapses.",
                    );
                    changed |= ui
                        .add(egui::Slider::new(&mut config.collapse_timeout_secs, 2..=15))
                        .changed();
                    setting_field_header(
                        ui,
                        "Hover Delay (ms)",
                        "Dwell wait time (ms) while hovering the Dynamic Island before auto-expanding (0 = instant).",
                    );
                    changed |= ui
                        .add(egui::Slider::new(&mut config.hover_delay_ms, 0..=3000).step_by(20.0))
                        .changed();
                    setting_field_header(
                        ui,
                        "Tab Delay (ms)",
                        "Dwell wait time (ms) before switching tabs on hover.",
                    );
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut config.tab_switch_delay_ms, 0..=600)
                                .step_by(10.0),
                        )
                        .changed();
                    setting_overview(
                        ui,
                        "Short transition delay (ms) applied before switching active dashboard tabs.",
                    );
                },
            );
        }
        _ => {
            bento_card(
                ui,
                col_w,
                252.0,
                accent,
                "Idle, Mascot & Clock",
                None,
                |ui| {
                    let combo_w = (ui.available_width() - 8.0).clamp(120.0, 220.0);
                    egui::ComboBox::from_id_salt("idle_display_mode")
                        .width(combo_w)
                        .selected_text(config.idle_display.label())
                        .show_ui(ui, |ui| {
                            for mode in [
                                IdleDisplayMode::Auto,
                                IdleDisplayMode::Mascot,
                                IdleDisplayMode::Clock,
                                IdleDisplayMode::Lyrics,
                                IdleDisplayMode::NextEvent,
                                IdleDisplayMode::Pomodoro,
                                IdleDisplayMode::Battery,
                                IdleDisplayMode::Minimal,
                            ] {
                                if ui
                                    .selectable_value(&mut config.idle_display, mode, mode.label())
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                    setting_overview(
                        ui,
                        "Choose what the idle pill highlights when nothing urgent is popping up.",
                    );
                    ui.horizontal(|ui| {
                        changed |= ui
                            .checkbox(
                                &mut config.show_idle_mascot,
                                "Show idle mascot (eye tracks cursor)",
                            )
                            .changed();
                        setting_new_badge(ui, "NEW", accent_col);
                    });
                    setting_overview(
                        ui,
                        "Animated mascot companion whose eyes follow cursor movement and tilt gently on music beats.",
                    );
                    changed |= ui
                        .checkbox(
                            &mut config.swap_pill_mascot_cover,
                            "Swap mascot and cover in pill",
                        )
                        .changed();
                    setting_overview(
                        ui,
                        "Put the mascot where the album badge sits and move the cover art to the opposite end of the lyrics pill.",
                    );

                    ui.add_space(4.0);
                    let selected_tz_label = COMMON_TIMEZONES
                        .iter()
                        .find(|(id, _)| id.eq_ignore_ascii_case(config.clock_timezone.trim()))
                        .map(|(_, label)| *label)
                        .unwrap_or(config.clock_timezone.as_str());

                    egui::ComboBox::from_id_salt("clock_tz_preset")
                        .width(combo_w)
                        .selected_text(selected_tz_label)
                        .show_ui(ui, |ui| {
                            for (id, label) in COMMON_TIMEZONES {
                                if ui
                                    .selectable_label(
                                        config.clock_timezone.eq_ignore_ascii_case(id),
                                        *label,
                                    )
                                    .clicked()
                                {
                                    config.clock_timezone = (*id).to_owned();
                                    changed = true;
                                }
                            }
                        });
                    setting_overview(
                        ui,
                        "Select a preset city timezone or enter any IANA zone identifier below.",
                    );

                    ui.horizontal_wrapped(|ui| {
                        ui.label("TZ:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut config.clock_timezone)
                                    .hint_text("Local or Asia/Jakarta")
                                    .desired_width(120.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    let valid = is_valid_timezone(&config.clock_timezone);
                    let (preview, tz_label) = format_clock(
                        chrono::Utc::now(),
                        &config.clock_timezone,
                        config.clock_24h,
                        config.clock_show_seconds,
                    );
                    if valid {
                        ui.label(
                            RichText::new(format!("{preview} ({tz_label})"))
                                .small()
                                .color(Color32::from_rgb(100, 210, 150)),
                        );
                    } else {
                        ui.label(
                            RichText::new("Invalid TZ (using Local)")
                                .small()
                                .color(Color32::from_rgb(255, 130, 120)),
                        );
                    }
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui.checkbox(&mut config.clock_24h, "24-hour").changed();
                        changed |= ui
                            .checkbox(&mut config.clock_show_seconds, "Seconds")
                            .changed();
                    });
                    setting_overview(
                        ui,
                        "Switch between 24-hour/12-hour formatting and toggle live ticking seconds.",
                    );
                },
            );
        }
    });

    ui.add_space(gap);

    bento_2col(ui, gap, |ui, col_w, col| match col {
        0 => {
            bento_card(
                ui,
                col_w,
                210.0,
                accent,
                "Theme, Colors & Glass",
                Some((config.background_material.label(), accent_col)),
                |ui| {
                    ui.spacing_mut().slider_width =
                        (ui.available_width() * 0.44).clamp(85.0, 175.0);
                    ui.horizontal_wrapped(|ui| {
                        for mat in [
                            BackgroundMaterial::Solid,
                            BackgroundMaterial::Acrylic,
                            BackgroundMaterial::FrostedGlass,
                            BackgroundMaterial::LiquidGlass,
                            BackgroundMaterial::Glassmorphism,
                        ] {
                            let selected = config.background_material == mat;
                            if pill_toggle_chip(
                                ui,
                                mat.label(),
                                selected,
                                accent,
                                Vec2::new(72.0, 23.0),
                            )
                            .clicked()
                                && !selected
                            {
                                config.background_material = mat;
                                changed = true;
                            }
                        }
                    });
                    setting_overview(
                        ui,
                        "Surface compositing material controlling translucency and glass sheen.",
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label("Mode:");
                        for mode in [ThemeMode::Dark, ThemeMode::Light] {
                            let selected = config.theme_mode == mode;
                            if pill_toggle_chip(
                                ui,
                                mode.label(),
                                selected,
                                accent,
                                Vec2::new(62.0, 23.0),
                            )
                            .clicked()
                                && !selected
                            {
                                config.apply_theme_mode(mode);
                                changed = true;
                            }
                        }
                    });
                    setting_overview(
                        ui,
                        "Switch the island between dark and light palettes; presets below follow the active mode.",
                    );
                    let pal = SettingsPalette::of(ui);
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Theme:");
                        let active_mode = config.theme_mode;
                        let current_preset = config.matching_preset();
                        let selected_label = current_preset.map_or("Custom", |p| p.name);
                        let selected_accent =
                            current_preset.map_or(config.accent_color, |p| p.accent_color);
                        let sel_sw = pal.readable_accent(selected_accent);
                        let mut clicked_preset: Option<&'static str> = None;
                        egui::ComboBox::from_id_salt("theme_preset_select")
                            .width((ui.available_width() - 6.0).clamp(120.0, 220.0))
                            .selected_text(
                                RichText::new(format!("●  {selected_label}")).color(sel_sw),
                            )
                            .show_ui(ui, |ui| {
                                for preset in crate::config::THEME_PRESETS
                                    .iter()
                                    .filter(|p| p.mode == active_mode)
                                {
                                    let is_sel = current_preset.is_some_and(|p| p.id == preset.id);
                                    let sw = Color32::from_rgb(
                                        preset.accent_color[0],
                                        preset.accent_color[1],
                                        preset.accent_color[2],
                                    );
                                    let txt_col = if pal.is_light {
                                        pal.readable_accent(preset.accent_color)
                                    } else {
                                        sw
                                    };
                                    let txt = if is_sel {
                                        RichText::new(format!("●  {}", preset.name))
                                            .strong()
                                            .color(txt_col)
                                    } else {
                                        RichText::new(format!("●  {}", preset.name)).color(txt_col)
                                    };
                                    if ui.selectable_label(is_sel, txt).clicked() {
                                        clicked_preset = Some(preset.id);
                                    }
                                }
                            });
                        if let Some(id) = clicked_preset {
                            config.apply_preset(id);
                            changed = true;
                        }
                    });
                    setting_overview(
                        ui,
                        "Coordinated game, ColorHunt, and classic palettes with matching background, accent, and text colors.",
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("BG:");
                        let mut bg_rgb =
                            [config.bg_color[0], config.bg_color[1], config.bg_color[2]];
                        if ui.color_edit_button_srgb(&mut bg_rgb).changed() {
                            config.bg_color[0] = bg_rgb[0];
                            config.bg_color[1] = bg_rgb[1];
                            config.bg_color[2] = bg_rgb[2];
                            changed = true;
                        }
                        ui.label("Accent:");
                        if ui
                            .color_edit_button_srgb(&mut config.accent_color)
                            .changed()
                        {
                            changed = true;
                        }
                        ui.label("Text:");
                        if ui.color_edit_button_srgb(&mut config.text_color).changed() {
                            changed = true;
                        }
                    });
                    setting_overview(
                        ui,
                        "Customize base background tint, active highlight accent, and foreground text color.",
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new("Custom Presets").size(11.0).color(pal.muted));
                    let name_id = ui.make_persistent_id("custom_theme_name_input");
                    let mut theme_name =
                        ui.data(|d| d.get_temp::<String>(name_id).unwrap_or_default());
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut theme_name)
                                .hint_text("My theme name")
                                .desired_width((ui.available_width() - 96.0).clamp(90.0, 180.0)),
                        );
                        if ui.button("Save Preset").clicked() {
                            let final_name = if theme_name.trim().is_empty() {
                                format!("Custom {}", config.custom_themes.len() + 1)
                            } else {
                                theme_name.trim().to_owned()
                            };
                            config.save_custom_theme(&final_name);
                            theme_name.clear();
                            changed = true;
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(name_id, theme_name));
                    let mut apply_custom: Option<usize> = None;
                    let mut delete_custom: Option<usize> = None;
                    for (idx, theme) in config.custom_themes.iter().enumerate() {
                        egui::Frame::new()
                            .fill(pal.tint(10))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(7, 4))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    for c in [
                                        Color32::from_rgb(
                                            theme.bg_color[0],
                                            theme.bg_color[1],
                                            theme.bg_color[2],
                                        ),
                                        Color32::from_rgb(
                                            theme.accent_color[0],
                                            theme.accent_color[1],
                                            theme.accent_color[2],
                                        ),
                                        Color32::from_rgb(
                                            theme.text_color[0],
                                            theme.text_color[1],
                                            theme.text_color[2],
                                        ),
                                    ] {
                                        let (sw_r, _) = ui
                                            .allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                                        ui.painter().rect_filled(sw_r, CornerRadius::same(3), c);
                                    }
                                    ui.label(
                                        RichText::new(&theme.name)
                                            .size(11.0)
                                            .strong()
                                            .color(pal.text),
                                    );
                                    ui.label(
                                        RichText::new(theme.mode.label())
                                            .size(9.5)
                                            .color(pal.muted),
                                    );
                                    if ui.small_button("Apply").clicked() {
                                        apply_custom = Some(idx);
                                    }
                                    if ui.small_button("Delete").clicked() {
                                        delete_custom = Some(idx);
                                    }
                                });
                            });
                        ui.add_space(3.0);
                    }
                    if let Some(idx) = apply_custom {
                        config.apply_custom_theme(idx);
                        changed = true;
                    }
                    if let Some(idx) = delete_custom {
                        config.custom_themes.remove(idx);
                        changed = true;
                    }
                    setting_overview(
                        ui,
                        "Save the current background, accent, and text colors as your own preset, then reapply or delete it anytime.",
                    );
                    setting_field_header(
                        ui,
                        "Background Opacity",
                        "Transparency of the island background surface.",
                    );
                    changed |= ui
                        .add(egui::Slider::new(&mut config.bg_color[3], 60..=255))
                        .changed();
                    setting_overview(
                        ui,
                        "Opacity alpha (60-255) of the island pill surface fill.",
                    );
                },
            );
        }
        _ => {
            bento_card(
                ui,
                col_w,
                210.0,
                accent,
                "Alignment & Font",
                Some((config.text_align.label(), accent_col)),
                |ui| {
                    let btn_w = ((ui.available_width() - 12.0) / 3.0).clamp(48.0, 120.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for mode in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
                            let selected = config.text_align == mode;
                            if pill_toggle_chip(
                                ui,
                                mode.label(),
                                selected,
                                accent,
                                Vec2::new(btn_w, 26.0),
                            )
                            .clicked()
                                && !selected
                            {
                                config.text_align = mode;
                                changed = true;
                            }
                        }
                    });
                    setting_overview(
                        ui,
                        "Horizontal justification for synced lyrics and multi-line cards (headers stay balanced).",
                    );
                    let pal = SettingsPalette::of(ui);
                    ui.add_space(6.0);
                    ui.label(RichText::new("Device Font").size(11.0).color(pal.muted));
                    ui.add(
                        egui::TextEdit::singleline(font_search)
                            .hint_text("Filter fonts...")
                            .desired_width(f32::INFINITY),
                    );
                    if !font_search.trim().is_empty() && installed_fonts.is_none() {
                        *installed_fonts = Some(platform_light::list_installed_fonts());
                    }
                    let selected_font = if config.font_name.is_empty() {
                        "System Default"
                    } else {
                        config.font_name.as_str()
                    };
                    let query = font_search.trim().to_ascii_lowercase();
                    let combo_w = (ui.available_width() - 8.0).clamp(120.0, 220.0);
                    egui::ComboBox::from_id_salt("device_font_selector")
                        .selected_text(selected_font)
                        .width(combo_w)
                        .show_ui(ui, |ui| {
                            // Lazy-scan OS fonts only when the selector is actually opened.
                            let fonts = installed_fonts
                                .get_or_insert_with(platform_light::list_installed_fonts);
                            if ui
                                .selectable_label(config.font_name.is_empty(), "System Default")
                                .clicked()
                                && !config.font_name.is_empty()
                            {
                                config.font_name.clear();
                                changed = true;
                            }
                            for f in fonts.iter().filter(|f| {
                                query.is_empty() || f.name.to_ascii_lowercase().contains(&query)
                            }) {
                                let is_sel = config.font_name.eq_ignore_ascii_case(&f.name);
                                if ui.selectable_label(is_sel, &f.name).clicked() && !is_sel {
                                    config.font_name = f.name.clone();
                                    changed = true;
                                }
                            }
                        });
                    setting_overview(
                        ui,
                        "Search and apply any font installed on your OS for both overlay and Settings.",
                    );
                },
            );
        }
    });

    let slider_badge = format!("NEW · {}", config.slider_shape.label());
    bento_card(
        ui,
        ui.available_width(),
        174.0,
        accent,
        "Progress Slider Shape",
        None,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                setting_new_badge(ui, &slider_badge, accent_col);
                let pal = SettingsPalette::of(ui);
                let shape_accent = pal.readable_accent(accent);
                for shape in SliderShape::ALL {
                    let selected = config.slider_shape == shape;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(72.0, 24.0), Sense::click());
                    let fill = if selected {
                        Color32::from_rgba_unmultiplied(
                            accent[0],
                            accent[1],
                            accent[2],
                            if pal.is_light { 215 } else { 64 },
                        )
                    } else if resp.hovered() {
                        pal.tint(18)
                    } else {
                        pal.tint(8)
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                    let preview = Rect::from_center_size(
                        Pos2::new(rect.left() + 11.0, rect.center().y),
                        Vec2::splat(14.0),
                    );
                    let sel_fg = if pal.is_light {
                        pal.contrast_on(accent_col)
                    } else {
                        Color32::WHITE
                    };
                    paint_slider_shape(
                        ui.painter(),
                        preview,
                        shape,
                        if selected {
                            if pal.is_light { sel_fg } else { shape_accent }
                        } else {
                            pal.muted
                        },
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 21.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        shape.label(),
                        FontId::proportional(9.5),
                        if selected { sel_fg } else { pal.muted },
                    );
                    if resp.clicked() && !selected {
                        config.slider_shape = shape;
                        changed = true;
                    }
                }
            });
            setting_overview(
                ui,
                "Applies this shape across the whole song progress bar; bottom tab dots stay simple circles.",
            );
        },
    );

    if changed {
        *config_dirty = true;
    }
}

fn render_lyrics_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let mut changed = false;
    let accent = config.accent_color;
    let accent_col = Color32::from_rgb(accent[0], accent[1], accent[2]);
    let status_badge = if config.show_lyrics {
        ("Active", Color32::from_rgb(96, 186, 150))
    } else {
        ("Disabled", Color32::from_gray(140))
    };

    bento_card(
        ui,
        ui.available_width(),
        60.0,
        accent,
        "Media & Synced Lyrics",
        Some(status_badge),
        |ui| {
            changed |= ui
                .checkbox(&mut config.show_lyrics, "Show Music & Synced Lyrics")
                .changed();
            setting_overview(
                ui,
                "Show playing media info, album artwork, playback controls, and synced LRCLIB lyrics.",
            );
        },
    );

    if config.show_lyrics {
        ui.add_space(8.0);
        bento_2col(ui, 8.0, |ui, col_w, col| match col {
            0 => {
                bento_card(ui, col_w, 268.0, accent, "Visuals & Karaoke", None, |ui| {
                    ui.horizontal(|ui| {
                        changed |= ui
                            .checkbox(&mut config.pill_album_cover_color, "Album cover color")
                            .changed();
                        setting_new_badge(ui, "NEW", accent_col);
                    });
                    setting_overview(
                        ui,
                        "Tint the idle lyrics pill with the album cover's dominant color.",
                    );
                    ui.horizontal(|ui| {
                        changed |= ui
                            .checkbox(
                                &mut config.expanded_lyrics_album_background,
                                "Album cover image",
                            )
                            .changed();
                        setting_new_badge(ui, "NEW", accent_col);
                    });
                    setting_overview(ui, "Paint the cover image behind expanded lyrics.");
                    changed |= ui
                        .checkbox(
                            &mut config.dynamic_album_color,
                            "Dynamic accent from album art",
                        )
                        .changed();
                    setting_overview(
                        ui,
                        "Extract dominant album artwork color to tint highlights and music widgets.",
                    );
                    changed |= ui
                        .checkbox(&mut config.karaoke_lyrics, "Karaoke highlight")
                        .changed();
                    setting_overview(
                        ui,
                        "Emphasize the active line synced with playback and soften upcoming lines.",
                    );
                    let pal = SettingsPalette::of(ui);
                    ui.add_space(4.0);
                    ui.label(RichText::new("Karaoke Mode").size(11.0).color(pal.muted));
                    ui.add_enabled_ui(config.karaoke_lyrics, |ui| {
                        let combo_w = (ui.available_width() - 8.0).clamp(120.0, 220.0);
                        egui::ComboBox::from_id_salt("karaoke_lyric_mode")
                            .width(combo_w)
                            .selected_text(config.karaoke_lyric_mode.label())
                            .show_ui(ui, |ui| {
                                for mode in [
                                    KaraokeLyricMode::Original,
                                    KaraokeLyricMode::Romaji,
                                    KaraokeLyricMode::Translate,
                                ] {
                                    if ui
                                        .selectable_value(
                                            &mut config.karaoke_lyric_mode,
                                            mode,
                                            mode.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    });
                    setting_overview(
                        ui,
                        "Pick which line receives active karaoke glow: Original script, Romaji, or Translation.",
                    );
                    let pal = SettingsPalette::of(ui);
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Karaoke Animation")
                            .size(11.0)
                            .color(pal.muted),
                    );
                    ui.add_enabled_ui(config.karaoke_lyrics, |ui| {
                        let combo_w = (ui.available_width() - 8.0).clamp(120.0, 220.0);
                        egui::ComboBox::from_id_salt("karaoke_animation")
                            .width(combo_w)
                            .selected_text(config.karaoke_animation.label())
                            .show_ui(ui, |ui| {
                                for anim in KaraokeAnimation::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut config.karaoke_animation,
                                            anim,
                                            anim.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    });
                    setting_overview(
                        ui,
                        "Ten highlight styles: wipe, neon pulse, rainbow, bounce, wave, shake, fire, ice, gold, and ghost.",
                    );
                });
            }
            _ => {
                bento_card(ui, col_w, 178.0, accent, "Translation & Sync", None, |ui| {
                    ui.spacing_mut().slider_width =
                        (ui.available_width() * 0.44).clamp(85.0, 175.0);
                    changed |= ui
                        .checkbox(&mut config.romaji_lyrics, "Romaji for non-Latin lyrics")
                        .changed();
                    setting_overview(
                        ui,
                        "Display phonetic Romanization below Japanese, Korean, or Chinese lines.",
                    );
                    setting_field_header(
                        ui,
                        "Lyric Timing Offset (ms)",
                        "Shift synced lyrics earlier (-) or later (+) in milliseconds.",
                    );
                    changed |= ui
                        .add(egui::Slider::new(&mut config.lyric_offset_ms, -5000..=5000))
                        .changed();
                    setting_overview(
                        ui,
                        "Shift synced lyrics earlier (-) or later (+) in milliseconds to align with audio.",
                    );
                    changed |= ui
                        .checkbox(&mut config.translate_lyrics, "Translate lyrics to:")
                        .changed();
                    setting_overview(
                        ui,
                        "Translate non-native lyrics automatically into the selected target language.",
                    );
                    ui.add_enabled_ui(config.translate_lyrics, |ui| {
                        let selected_lang = TRANSLATE_LANGUAGES
                            .iter()
                            .find(|(code, _)| *code == config.lyric_translate_lang)
                            .map(|(_, name)| *name)
                            .unwrap_or(config.lyric_translate_lang.as_str());
                        let combo_w = (ui.available_width() - 8.0).clamp(120.0, 220.0);
                        egui::ComboBox::from_id_salt("lyric_translate_lang")
                            .width(combo_w)
                            .selected_text(selected_lang)
                            .show_ui(ui, |ui| {
                                for (code, name) in TRANSLATE_LANGUAGES {
                                    if ui
                                        .selectable_label(
                                            config.lyric_translate_lang == *code,
                                            format!("{name} ({code})"),
                                        )
                                        .clicked()
                                    {
                                        config.lyric_translate_lang = (*code).to_owned();
                                        changed = true;
                                    }
                                }
                            });
                    });
                    changed |= ui
                        .add_enabled(
                            config.translate_lyrics,
                            egui::Checkbox::new(
                                &mut config.show_pill_translation,
                                "Show translation in pill",
                            ),
                        )
                        .changed();
                    setting_overview(
                        ui,
                        "Display the translated lyric line inside compact/idle lyric mode too.",
                    );
                });
            }
        });
    }

    if changed {
        *config_dirty = true;
    }
}

fn render_features_tab(
    ui: &mut egui::Ui,
    config: &mut Config,
    config_dirty: &mut bool,
    test_notification_requested: &mut bool,
) {
    let mut changed = false;
    let accent = config.accent_color;
    let gap = 8.0;

    bento_2col(ui, gap, |ui, col_w, col| match col {
        0 => {
            bento_card(
                ui,
                col_w,
                196.0,
                accent,
                "Visibility & Fullscreen",
                None,
                |ui| {
                    ui.spacing_mut().slider_width =
                        (ui.available_width() * 0.44).clamp(85.0, 175.0);
                    changed |= ui
                        .checkbox(
                            &mut config.auto_hide_when_idle,
                            "Auto-hide island when idle",
                        )
                        .changed();
                    setting_overview(
                        ui,
                        "Conceal the pill after inactivity; move cursor to top-center edge to wake it.",
                    );
                    changed |= ui
                        .add_enabled(
                            config.auto_hide_when_idle,
                            egui::Slider::new(&mut config.auto_hide_delay_secs, 0..=60)
                                .text("Hide delay (s)"),
                        )
                        .changed();
                    setting_overview(
                        ui,
                        "Delay in seconds before fading/hiding the idle pill when auto-hide is enabled.",
                    );
                    changed |= ui
                        .checkbox(&mut config.hide_in_fullscreen, "Hide in fullscreen apps")
                        .changed();
                    setting_overview(
                        ui,
                        "Automatically pause overlay rendering when games or videos run in fullscreen.",
                    );
                    if config.hide_in_fullscreen {
                        changed |= ui
                            .checkbox(
                                &mut config.hide_in_windowed_fullscreen,
                                "Also hide on maximized apps",
                            )
                            .changed();
                        setting_overview(
                            ui,
                            "Also conceal the pill over maximized borderless windows.",
                        );
                    }
                },
            );
        }
        _ => {
            bento_card(
                ui,
                col_w,
                196.0,
                accent,
                "Notifications & Modules",
                None,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .checkbox(&mut config.show_notifications, "Notification popups")
                            .changed();
                        if ui.button("Test").clicked() {
                            *test_notification_requested = true;
                        }
                    });
                    setting_overview(
                        ui,
                        "Show OS alerts inside the Dynamic Island with a gooey drop reveal animation.",
                    );
                    changed |= ui
                        .checkbox(&mut config.notification_sound, "Notification chime sound")
                        .changed();
                    setting_overview(
                        ui,
                        "Play the built-in assets/new-notification.mp3 alert tone when a notification arrives.",
                    );
                    changed |= ui
                        .checkbox(&mut config.show_todo, "Todo List tab")
                        .changed();
                    setting_overview(
                        ui,
                        "Enable the checklist Todo tab inside the expanded island.",
                    );
                    changed |= ui
                        .checkbox(&mut config.show_calendar, "Google Calendar tab")
                        .changed();
                    setting_overview(
                        ui,
                        "Enable upcoming schedule cards and pre-meeting calendar alerts.",
                    );
                    changed |= ui
                        .checkbox(&mut config.show_pomodoro, "Pomodoro Timer tab")
                        .changed();
                    setting_overview(
                        ui,
                        "Enable the Focus / Break Pomodoro timer inside the expanded island.",
                    );
                },
            );
        }
    });

    ui.add_space(gap);

    bento_card(
        ui,
        ui.available_width(),
        152.0,
        accent,
        "Discord Integration",
        None,
        |ui| {
            changed |= ui
                .checkbox(&mut config.show_discord_tab, "Show Discord voice tab")
                .changed();
            setting_overview(
                ui,
                "Voice channel controls inside the expanded island. Controls stay hidden until a Client ID is set.",
            );
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Client ID").size(11.0).strong());
                let w = ui.available_width();
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut config.discord_client_id)
                            .hint_text("Discord application Client ID")
                            .desired_width(w),
                    )
                    .changed();
            });
            setting_overview(
                ui,
                "Create an app at discord.com/developers/applications, enable Rich Presence, then paste its Application ID here.",
            );
        },
    );

    ui.add_space(gap);

    bento_2col(ui, gap, |ui, col_w, col| match col {
        0 => {
            bento_card(ui, col_w, 134.0, accent, "Pomodoro Durations", None, |ui| {
                ui.spacing_mut().slider_width = (ui.available_width() * 0.44).clamp(85.0, 175.0);
                ui.add_enabled_ui(config.show_pomodoro, |ui| {
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut config.pomodoro_focus_mins, 1..=120)
                                .text("Focus (m)"),
                        )
                        .changed();
                    setting_overview(ui, "Duration in minutes for each deep-focus work interval.");
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut config.pomodoro_short_break_mins, 1..=60)
                                .text("Short Break (m)"),
                        )
                        .changed();
                    setting_overview(
                        ui,
                        "Short rest duration between consecutive focus sessions.",
                    );
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut config.pomodoro_long_break_mins, 1..=90)
                                .text("Long Break (m)"),
                        )
                        .changed();
                    setting_overview(
                        ui,
                        "Extended break duration after completing 4 focus rounds.",
                    );
                });
            });
        }
        _ => {
            bento_card(
                ui,
                col_w,
                134.0,
                accent,
                "Reset Configuration",
                None,
                |ui| {
                    setting_overview(
                        ui,
                        "Restore default colors, delays, sounds, and module toggles (keeps your Calendar URL).",
                    );
                    ui.add_space(6.0);
                    if ui.button("Reset to Defaults").clicked() {
                        let keep_url = config.google_calendar_ics_url.clone();
                        *config = Config {
                            google_calendar_ics_url: keep_url,
                            ..Config::default()
                        };
                        changed = true;
                    }
                },
            );
        }
    });

    if changed {
        *config_dirty = true;
    }
}

fn render_updates_tab(
    ui: &mut egui::Ui,
    config: &mut Config,
    config_dirty: &mut bool,
    check_update_requested: &mut bool,
    install_update_requested: &mut bool,
    update_ui: &UpdateUiState,
) {
    let mut changed = false;
    let accent = config.accent_color;
    let accent_col = Color32::from_rgb(accent[0], accent[1], accent[2]);

    let update_badge = if update_ui.available.is_some() {
        ("Update Ready", Color32::from_rgb(96, 200, 150))
    } else if update_ui.checking || update_ui.installing {
        ("Working...", accent_col)
    } else {
        (
            concat!("v", env!("CARGO_PKG_VERSION")),
            Color32::from_gray(170),
        )
    };
    bento_card(
        ui,
        ui.available_width(),
        150.0,
        accent,
        "Auto Update",
        Some(update_badge),
        |ui| {
            changed |= ui
                .checkbox(
                    &mut config.auto_update,
                    "Auto-check GitHub Releases on startup",
                )
                .changed();
            setting_overview(
                ui,
                "Check github.com/Zahwan316/liebert-dynamic-island/releases on startup and notify when a newer release exists.",
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !update_ui.checking && !update_ui.installing,
                        egui::Button::new("Check Updates"),
                    )
                    .clicked()
                {
                    *check_update_requested = true;
                }
                let pal = SettingsPalette::of(ui);
                if let Some(info) = &update_ui.available
                    && ui
                        .add_enabled(
                            !update_ui.installing,
                            egui::Button::new(
                                RichText::new(format!("Update to v{}", info.version))
                                    .color(pal.contrast_on(accent_col))
                                    .strong(),
                            )
                            .fill(accent_col),
                        )
                        .clicked()
                {
                    *install_update_requested = true;
                }
                if ui.button("Releases Page").clicked() {
                    let url = update_ui
                        .available
                        .as_ref()
                        .map(|r| r.html_url.as_str())
                        .unwrap_or(crate::updater::GITHUB_RELEASES_PAGE);
                    open_release_url(url);
                }
            });
            ui.add_space(3.0);
            let st_pal = SettingsPalette::of(ui);
            ui.add(
                egui::Label::new(
                    RichText::new(&update_ui.status)
                        .size(10.5)
                        .color(st_pal.muted),
                )
                .wrap(),
            );
        },
    );

    ui.add_space(8.0);
    bento_card(
        ui,
        ui.available_width(),
        78.0,
        accent,
        "Manual Install",
        None,
        |ui| {
            setting_overview(
                ui,
                "Prefer the release page? Download the AppImage/tar.gz (Linux), the -setup.exe installer (Windows), or the AUR tarball, then relaunch LIDI.",
            );
            ui.add_space(4.0);
            if ui.button("Open Releases Page").clicked() {
                open_release_url(crate::updater::GITHUB_RELEASES_PAGE);
            }
        },
    );

    if changed {
        *config_dirty = true;
    }
}

fn render_todo_tab(
    ui: &mut egui::Ui,
    accent: [u8; 3],
    todos: &mut TodoStore,
    new_todo_input: &mut String,
) -> bool {
    let mut dirty = false;
    let total = todos.items.len();
    let pending = todos.pending_count();
    let done = total.saturating_sub(pending);
    let badge = format!("{pending} pending · {done} done");

    bento_card(
        ui,
        ui.available_width(),
        78.0,
        accent,
        "Quick Add Task",
        Some((&badge, Color32::from_rgb(accent[0], accent[1], accent[2]))),
        |ui| {
            setting_overview(
                ui,
                "Add or toggle personal tasks synchronized live with the Dynamic Island Todo tab.",
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(new_todo_input)
                        .hint_text("Type a task and press Enter...")
                        .desired_width((ui.available_width() - 62.0).max(110.0)),
                );
                let submit = (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    || ui.button("Add").clicked();
                if submit && todos.add(new_todo_input).is_some() {
                    new_todo_input.clear();
                    dirty = true;
                    resp.request_focus();
                }
            });
        },
    );

    ui.add_space(8.0);

    bento_card(
        ui,
        ui.available_width(),
        160.0,
        accent,
        "Task List",
        None,
        |ui| {
            if total > 0 {
                paint_settings_pill_bar(
                    ui,
                    ui.available_width(),
                    5.0,
                    done as f32 / total as f32,
                    Color32::from_rgb(accent[0], accent[1], accent[2]),
                );
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                if ui.button("Clear Completed").clicked() {
                    todos.clear_done();
                    dirty = true;
                }
            });
            ui.add_space(4.0);

            let pal = SettingsPalette::of(ui);
            let mut toggle_id = None;
            let mut remove_id = None;
            if todos.items.is_empty() {
                ui.label(RichText::new("No tasks yet.").color(pal.muted));
            }
            for (idx, item) in todos.items.iter().enumerate() {
                let done_green = Color32::from_rgb(96, 186, 150);
                let stripe = if item.done {
                    Color32::from_rgba_unmultiplied(
                        done_green.r(),
                        done_green.g(),
                        done_green.b(),
                        150,
                    )
                } else {
                    Color32::from_rgb(accent[0], accent[1], accent[2])
                };
                egui::Frame::new()
                    .fill(pal.tint(if item.done { 8 } else { 15 }))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (bar_r, _) =
                                ui.allocate_exact_size(Vec2::new(3.0, 16.0), Sense::hover());
                            ui.painter()
                                .rect_filled(bar_r, CornerRadius::same(2), stripe);
                            let mut item_done = item.done;
                            let txt = if item.done {
                                RichText::new(&item.text).color(pal.muted).strikethrough()
                            } else {
                                RichText::new(&item.text).strong().color(pal.text_strong)
                            };
                            if ui
                                .push_id(("settings_todo", item.id, idx), |ui| {
                                    ui.checkbox(&mut item_done, txt)
                                })
                                .inner
                                .changed()
                            {
                                toggle_id = Some(item.id);
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(
                                        ui,
                                        IconKind::Close,
                                        Vec2::splat(22.0),
                                        11.0,
                                        pal.muted,
                                        pal.tint(14),
                                        CornerRadius::same(6),
                                    )
                                    .on_hover_text("Remove task")
                                    .clicked()
                                    {
                                        remove_id = Some(item.id);
                                    }
                                    let badge_txt = if item.done { "DONE" } else { "ACTIVE" };
                                    let badge_col = if item.done {
                                        done_green
                                    } else {
                                        Color32::from_rgb(accent[0], accent[1], accent[2])
                                    };
                                    egui::Frame::new()
                                        .fill(Color32::from_rgba_unmultiplied(
                                            badge_col.r(),
                                            badge_col.g(),
                                            badge_col.b(),
                                            26,
                                        ))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(egui::Margin::symmetric(6, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(badge_txt)
                                                    .size(9.0)
                                                    .strong()
                                                    .color(badge_col),
                                            );
                                        });
                                },
                            );
                        });
                    });
                ui.add_space(3.0);
            }
            if let Some(id) = toggle_id {
                todos.toggle(id);
                dirty = true;
            }
            if let Some(id) = remove_id {
                todos.remove(id);
                dirty = true;
            }
        },
    );

    if dirty && let Err(err) = todos.save() {
        eprintln!("Failed to save todos: {err}");
    }
    dirty
}

pub(crate) fn apply_settings_theme(ui: &mut egui::Ui, accent: [u8; 3], is_light: bool) {
    let pal = SettingsPalette::from_mode(is_light);
    let style = ui.style_mut();
    style.visuals = if is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    style.visuals.override_text_color = Some(pal.text);
    style.visuals.panel_fill = pal.panel_solid;
    style.visuals.window_fill = pal.window_fill;
    style.visuals.widgets.inactive.bg_fill = pal.widget_inactive;
    style.visuals.widgets.inactive.weak_bg_fill = pal.widget_inactive;
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    style.visuals.widgets.hovered.bg_fill = pal.widget_hovered;
    style.visuals.widgets.hovered.weak_bg_fill = pal.widget_hovered;
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    style.visuals.widgets.active.bg_fill = pal.widget_hovered;
    style.visuals.widgets.active.weak_bg_fill = pal.widget_hovered;
    style.visuals.widgets.active.corner_radius = CornerRadius::same(8);
    style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(
        accent[0],
        accent[1],
        accent[2],
        if is_light { 125 } else { 175 },
    );
    style.visuals.selection.stroke = Stroke::NONE;
    style.visuals.window_stroke = Stroke::NONE;
    for widget in [
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.bg_stroke = Stroke::NONE;
    }
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
}

fn render_calendar_tab(ui: &mut egui::Ui, st: &mut SettingsBodyState<'_>) {
    let accent = st.config.accent_color;
    let accent_col = Color32::from_rgb(accent[0], accent[1], accent[2]);

    bento_card(
        ui,
        ui.available_width(),
        120.0,
        accent,
        "Google Calendar Auth (OAuth 2.0)",
        Some((
            if st.config.google_oauth_refresh_token.is_empty() {
                "Not signed in"
            } else {
                "Connected via Google Auth"
            },
            accent_col,
        )),
        |ui| {
            setting_field_header(
                ui,
                "Google OAuth Client ID",
                "Desktop App Client ID from Google Cloud Console.",
            );
            if ui
                .add(
                    egui::TextEdit::singleline(&mut st.config.google_oauth_client_id)
                        .hint_text("xxxx.apps.googleusercontent.com")
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                *st.config_dirty = true;
            }
            setting_field_header(
                ui,
                "Google OAuth Client Secret",
                "Optional for Desktop PKCE, required if your OAuth client uses a secret.",
            );
            if ui
                .add(
                    egui::TextEdit::singleline(&mut st.config.google_oauth_client_secret)
                        .password(true)
                        .hint_text("GOCSPX-...")
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                *st.config_dirty = true;
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Sign in with Google").clicked() {
                    if let Some(tx) = st.calendar_cmd_tx {
                        let _ = tx.send(CalendarCommand::StartGoogleOAuth {
                            client_id: st.config.google_oauth_client_id.clone(),
                            client_secret: st.config.google_oauth_client_secret.clone(),
                        });
                    }
                    *st.config_dirty = true;
                }
                if !st.config.google_oauth_refresh_token.is_empty()
                    && ui.button("Disconnect").clicked()
                {
                    st.config.google_oauth_refresh_token.clear();
                    st.config.google_oauth_email.clear();
                    *st.config_dirty = true;
                    if let Some(tx) = st.calendar_cmd_tx {
                        let _ = tx.send(CalendarCommand::DisconnectGoogleOAuth);
                    }
                }
            });
        },
    );
    ui.add_space(8.0);
    bento_card(
        ui,
        ui.available_width(),
        120.0,
        accent,
        "Google Calendar Secret iCal URL (.ics)",
        Some((st.calendar_status, accent_col)),
        |ui| {
            setting_overview(
                ui,
                "Paste your private iCal feed URL from Google Calendar > Settings > Secret address in iCal format.",
            );
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::singleline(st.calendar_url_input)
                    .hint_text("https://calendar.google.com/calendar/ical/.../basic.ics")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Save & Sync").clicked() {
                    st.config.google_calendar_ics_url = st.calendar_url_input.trim().to_owned();
                    *st.config_dirty = true;
                    if let Some(tx) = st.calendar_cmd_tx {
                        let _ = tx.send(CalendarCommand::SetUrl(
                            st.config.google_calendar_ics_url.clone(),
                        ));
                    } else {
                        *st.calendar_set_url_requested =
                            Some(st.config.google_calendar_ics_url.clone());
                    }
                }
                if ui.button("Refresh Now").clicked() {
                    if let Some(tx) = st.calendar_cmd_tx {
                        let _ = tx.send(CalendarCommand::Refresh);
                    } else {
                        *st.calendar_refresh_requested = true;
                    }
                }
                if ui
                    .add_enabled(
                        !st.calendar_url_input.trim().is_empty(),
                        egui::Button::new("Copy"),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(st.calendar_url_input.trim().to_owned());
                }
            });
            ui.add_space(3.0);
            setting_overview(
                ui,
                "Upcoming events also trigger reminder popups in the Dynamic Island ~15 minutes before start.",
            );
        },
    );

    ui.add_space(8.0);
    bento_card(
        ui,
        ui.available_width(),
        140.0,
        accent,
        "Upcoming Events",
        None,
        |ui| {
            let pal = SettingsPalette::of(ui);
            let cal_acc = pal.readable_accent(accent);
            let now_utc = chrono::Utc::now().timestamp();
            let upcoming = upcoming_events(st.calendar_events, now_utc, 8);
            if upcoming.is_empty() {
                ui.label(RichText::new("No upcoming events loaded.").color(pal.muted));
            } else {
                for ev in upcoming {
                    egui::Frame::new()
                        .fill(pal.tint(10))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format_local_time(ev.start_utc))
                                        .monospace()
                                        .strong()
                                        .color(cal_acc),
                                );
                                ui.label(&ev.summary);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format_countdown(
                                                ev.start_utc,
                                                ev.end_utc,
                                                now_utc,
                                            ))
                                            .small()
                                            .color(pal.muted),
                                        );
                                    },
                                );
                            });
                        });
                    ui.add_space(3.0);
                }
            }
        },
    );
}

fn render_system_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let battery = read_battery();
    let accent = config.accent_color;
    let gap = 8.0;

    bento_2col(ui, gap, |ui, col_w, col| match col {
        0 => {
            let startup_badge = if config.start_with_os {
                ("Enabled", Color32::from_rgb(96, 186, 150))
            } else {
                ("Off", Color32::from_gray(140))
            };
            bento_card(
                ui,
                col_w,
                104.0,
                accent,
                "Startup",
                Some(startup_badge),
                |ui| {
                    if ui
                        .checkbox(&mut config.start_with_os, "Start with OS (autostart)")
                        .changed()
                    {
                        *config_dirty = true;
                    }
                    setting_overview(
                        ui,
                        "Register a user-level startup entry on login without administrator or root privileges.",
                    );
                },
            );
        }
        _ => {
            let mon_badge = if config.taskbar_monitor_enabled {
                ("Running", Color32::from_rgb(96, 186, 150))
            } else {
                ("Off", Color32::from_gray(140))
            };
            bento_card(
                ui,
                col_w,
                104.0,
                accent,
                "Taskbar Monitor",
                Some(mon_badge),
                |ui| {
                    if ui
                        .checkbox(
                            &mut config.taskbar_monitor_enabled,
                            "Enable taskbar system monitor",
                        )
                        .changed()
                    {
                        *config_dirty = true;
                    }
                    setting_overview(
                        ui,
                        "Show a tiny live hardware monitor widget beside your OS taskbar tray.",
                    );
                    ui.add_enabled_ui(config.taskbar_monitor_enabled, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Interval:");
                            for (ms, label) in [(500_u64, "500 ms"), (1000, "1 s"), (2000, "2 s")] {
                                if ui
                                    .selectable_value(&mut config.taskbar_interval_ms, ms, label)
                                    .changed()
                                {
                                    *config_dirty = true;
                                }
                            }
                        });
                        setting_overview(
                            ui,
                            "Refresh interval for CPU, RAM, disk, and network counters in the taskbar.",
                        );
                    });
                },
            );
        }
    });

    ui.add_space(gap);

    bento_card(
        ui,
        ui.available_width(),
        166.0,
        accent,
        "Taskbar Metrics & Placement",
        None,
        |ui| {
            ui.add_enabled_ui(config.taskbar_monitor_enabled, |ui| {
                ui.label(RichText::new("Metrics").strong().size(11.5));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .checkbox(&mut config.taskbar_show_cpu, "CPU (%)")
                        .changed()
                    {
                        *config_dirty = true;
                    }
                    if ui.checkbox(&mut config.taskbar_show_ram, "RAM").changed() {
                        *config_dirty = true;
                    }
                    if ui.checkbox(&mut config.taskbar_show_disk, "Disk").changed() {
                        *config_dirty = true;
                    }
                    if ui
                        .checkbox(&mut config.taskbar_show_network, "Network (Up/Down)")
                        .changed()
                    {
                        *config_dirty = true;
                    }
                    if battery.is_some()
                        && ui
                            .checkbox(&mut config.taskbar_show_battery, "Battery")
                            .changed()
                    {
                        *config_dirty = true;
                    }
                });
                setting_overview(
                    ui,
                    "Choose which live system telemetry counters remain visible on the taskbar.",
                );

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Format:");
                    for fmt in [
                        TaskbarFormat::CompactText,
                        TaskbarFormat::IconValue,
                        TaskbarFormat::MiniBar,
                    ] {
                        if ui
                            .selectable_value(&mut config.taskbar_format, fmt, fmt.label())
                            .changed()
                        {
                            *config_dirty = true;
                        }
                    }
                });
                setting_overview(
                    ui,
                    "Switch between compact numeric text, icon badges, or miniature usage bars.",
                );

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Position:");
                    for pos in [
                        TaskbarPosition::LeftOfTray,
                        TaskbarPosition::RightOfTray,
                        TaskbarPosition::TopOfTaskbar,
                    ] {
                        if ui
                            .selectable_value(&mut config.taskbar_position, pos, pos.label())
                            .changed()
                        {
                            *config_dirty = true;
                        }
                    }
                });
                setting_overview(
                    ui,
                    "Dock position of the telemetry widget relative to the OS notification tray.",
                );
            });
        },
    );
}

fn render_battery_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let battery = read_battery();
    let accent = config.accent_color;
    let accent_col = Color32::from_rgb(accent[0], accent[1], accent[2]);
    let gap = 8.0;

    bento_2col(ui, gap, |ui, col_w, col| match col {
        0 => {
            let status_badge = battery.map(|b| (b.status.label(), Color32::from_rgb(96, 186, 150)));
            bento_card(
                ui,
                col_w,
                116.0,
                accent,
                "Device Battery",
                status_badge,
                |ui| {
                    let pal = SettingsPalette::of(ui);
                    if let Some(bat) = battery {
                        ui.label(
                            RichText::new(format!("{}%", bat.percent))
                                .size(22.0)
                                .strong()
                                .monospace()
                                .color(pal.text_strong),
                        );
                        paint_settings_pill_bar(
                            ui,
                            ui.available_width(),
                            7.0,
                            bat.percent as f32 / 100.0,
                            accent_col,
                        );
                        ui.add_space(4.0);
                        if let Some(rem) = bat.remaining_secs {
                            ui.label(
                                RichText::new(format!("{} remaining", format_remaining(rem)))
                                    .small()
                                    .color(pal.muted),
                            );
                        }
                    } else {
                        ui.label(
                            RichText::new("No battery detected")
                                .size(13.0)
                                .color(pal.muted),
                        );
                        ui.label(
                            RichText::new("Desktop PC or unsupported power_supply device.")
                                .small()
                                .color(pal.subtle),
                        );
                    }
                },
            );
        }
        _ => {
            bento_card(ui, col_w, 116.0, accent, "Battery Tab", None, |ui| {
                if ui
                    .checkbox(&mut config.show_battery, "Show Battery tab")
                    .changed()
                {
                    *config_dirty = true;
                }
                setting_overview(
                    ui,
                    "Show the dedicated Battery tab in Expanded mode (charging highlight runs only on AC power).",
                );
            });
        }
    });

    ui.add_space(gap);

    bento_card(
        ui,
        ui.available_width(),
        128.0,
        accent,
        "Low Battery Alerts",
        None,
        |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() * 0.44).clamp(85.0, 175.0);
            if ui
                .checkbox(&mut config.battery_low_alerts, "Low-battery notifications")
                .changed()
            {
                *config_dirty = true;
            }
            setting_overview(
                ui,
                "Trigger warning and critical Dynamic Island alerts when unplugged power drops low.",
            );
            ui.add_enabled_ui(config.battery_low_alerts, |ui| {
                setting_field_header(ui, "Warning Threshold (%)", "");
                if ui
                    .add(egui::Slider::new(&mut config.battery_warn_pct, 5..=50))
                    .changed()
                {
                    if config.battery_critical_pct > config.battery_warn_pct {
                        config.battery_critical_pct = config.battery_warn_pct;
                    }
                    *config_dirty = true;
                }
                setting_overview(
                    ui,
                    "Battery percentage at which the caution alert is shown while discharging.",
                );
                setting_field_header(ui, "Critical Threshold (%)", "");
                if ui
                    .add(egui::Slider::new(&mut config.battery_critical_pct, 3..=30))
                    .changed()
                {
                    if config.battery_critical_pct > config.battery_warn_pct {
                        config.battery_warn_pct = config.battery_critical_pct;
                    }
                    *config_dirty = true;
                }
                setting_overview(
                    ui,
                    "Urgent battery threshold warning you to plug in power immediately.",
                );
            });
        },
    );
}

fn render_about_tab(
    ui: &mut egui::Ui,
    config: &Config,
    about_changelogs: &mut AboutChangelogState,
) {
    let pal = SettingsPalette::of(ui);
    let accent = config.accent_color;
    let accent_col = pal.readable_accent(accent);
    let version = concat!("v", env!("CARGO_PKG_VERSION"));
    let repo_url = "https://github.com/Zahwan316/liebert-dynamic-island";
    let gap = 8.0;

    bento_card(
        ui,
        ui.available_width(),
        96.0,
        accent,
        "Liebert Dynamic Island",
        Some((version, Color32::from_rgb(96, 186, 150))),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (m_rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                ui.painter().rect_filled(
                    m_rect,
                    CornerRadius::same(12),
                    if pal.is_light {
                        pal.subcard_bg
                    } else {
                        Color32::from_rgb(10, 10, 14)
                    },
                );
                let eye_dir = ui
                    .input(|i| i.pointer.hover_pos())
                    .map(|p| {
                        let d = p - m_rect.center();
                        Vec2::new(
                            (d.x / 180.0).clamp(-1.0, 1.0),
                            (d.y / 180.0).clamp(-1.0, 1.0),
                        )
                    })
                    .unwrap_or(Vec2::ZERO);
                paint_mascot(
                    ui.painter(),
                    Rect::from_center_size(m_rect.center(), Vec2::splat(32.0)),
                    eye_dir,
                    pal.text_strong,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(
                        RichText::new("Lightweight Native Rust Overlay (Windows & Linux)")
                            .strong()
                            .size(13.0)
                            .color(pal.text_strong),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "Version {version}  •  Created by Zahwan316  •  License GPL-3.0-or-later"
                            ))
                            .size(11.5)
                            .color(pal.text),
                        )
                        .wrap(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Repository:").size(11.0).color(pal.muted));
                        ui.label(RichText::new(repo_url).size(11.0).color(accent_col));
                        if ui.small_button("Copy URL").clicked() {
                            ui.ctx().copy_text(repo_url.to_owned());
                        }
                    });
                });
            });
        },
    );

    ui.add_space(gap);

    bento_card(
        ui,
        ui.available_width(),
        78.0,
        accent,
        "Contributors",
        None,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for name in ["Zahwan316", "Gjenius20 / Zjen"] {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(
                            accent[0],
                            accent[1],
                            accent[2],
                            if pal.is_light { 42 } else { 34 },
                        ))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.label(RichText::new(name).size(11.0).color(pal.text_strong));
                        });
                }
            });
        },
    );

    ui.add_space(gap);

    let mut filter = about_changelogs.filter;
    let releases = about_changelogs.ensure_loaded();
    let latest_ver = releases
        .first()
        .map(|r| r.version.as_str())
        .unwrap_or("0.0.0");
    let changelog_badge = format!("{} releases · v{latest_ver}", releases.len());

    bento_card(
        ui,
        ui.available_width(),
        480.0,
        accent,
        "Changelogs",
        Some((&changelog_badge, Color32::from_rgb(96, 186, 150))),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if pill_toggle_chip(
                    ui,
                    &format!("Latest (v{latest_ver})"),
                    filter == ChangelogFilter::Latest,
                    accent,
                    Vec2::new(92.0, 24.0),
                )
                .clicked()
                {
                    filter = ChangelogFilter::Latest;
                }
                if pill_toggle_chip(
                    ui,
                    &format!("All ({})", releases.len()),
                    filter == ChangelogFilter::All,
                    accent,
                    Vec2::new(66.0, 24.0),
                )
                .clicked()
                {
                    filter = ChangelogFilter::All;
                }
                let selected_label = match filter {
                    ChangelogFilter::Latest => format!("v{latest_ver}"),
                    ChangelogFilter::All => "All Versions".to_owned(),
                    ChangelogFilter::Release(idx) => releases
                        .get(idx)
                        .map(|r| format!("v{}", r.version))
                        .unwrap_or_else(|| "Version".to_owned()),
                };
                egui::ComboBox::from_id_salt("about_changelog_version_select")
                    .width((ui.available_width() * 0.44).clamp(110.0, 175.0))
                    .selected_text(selected_label)
                    .show_ui(ui, |ui| {
                        for (idx, rel) in releases.iter().enumerate() {
                            let label = if rel.date.is_empty() {
                                format!("v{}", rel.version)
                            } else {
                                format!("v{} ({})", rel.version, rel.date)
                            };
                            if ui
                                .selectable_label(filter == ChangelogFilter::Release(idx), label)
                                .clicked()
                            {
                                filter = ChangelogFilter::Release(idx);
                            }
                        }
                    });
            });

            ui.add_space(6.0);
            let shown_range: std::ops::Range<usize> = match filter {
                ChangelogFilter::Latest => 0..releases.len().min(1),
                ChangelogFilter::All => 0..releases.len(),
                ChangelogFilter::Release(idx) if idx < releases.len() => idx..idx + 1,
                ChangelogFilter::Release(_) => 0..releases.len().min(1),
            };

            egui::ScrollArea::vertical()
                .id_salt("about_changelogs_scroll")
                .min_scrolled_height(460.0)
                .max_height(480.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for idx in shown_range {
                        let rel = &releases[idx];
                        let is_latest = idx == 0;
                        egui::Frame::new()
                            .fill(pal.tint(10))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_min_width((ui.available_width() - 22.0).max(120.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("v{}", rel.version))
                                            .strong()
                                            .size(12.5)
                                            .color(if is_latest {
                                                accent_col
                                            } else {
                                                pal.text_strong
                                            }),
                                    );
                                    if is_latest {
                                        egui::Frame::new()
                                            .fill(Color32::from_rgba_unmultiplied(
                                                96,
                                                186,
                                                150,
                                                if pal.is_light { 58 } else { 38 },
                                            ))
                                            .corner_radius(CornerRadius::same(6))
                                            .inner_margin(egui::Margin::symmetric(6, 1))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new("Latest")
                                                        .size(9.5)
                                                        .strong()
                                                        .color(if pal.is_light {
                                                            Color32::from_rgb(22, 118, 78)
                                                        } else {
                                                            Color32::from_rgb(120, 224, 176)
                                                        }),
                                                );
                                            });
                                    }
                                    if !rel.date.is_empty() {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(&rel.date)
                                                        .size(10.0)
                                                        .color(pal.muted),
                                                );
                                            },
                                        );
                                    }
                                });

                                ui.add_space(4.0);
                                let mut last_sec = "";
                                for item in &rel.items {
                                    if item.section.as_str() != last_sec {
                                        if !last_sec.is_empty() {
                                            ui.add_space(3.0);
                                        }
                                        last_sec = item.section.as_str();
                                        let sec_col = if pal.is_light {
                                            match item.section.as_str() {
                                                "Added" => Color32::from_rgb(24, 128, 82),
                                                "Fixed" => Color32::from_rgb(176, 102, 22),
                                                "Changed" => Color32::from_rgb(32, 104, 188),
                                                "Measured" => Color32::from_rgb(108, 72, 184),
                                                _ => accent_col,
                                            }
                                        } else {
                                            match item.section.as_str() {
                                                "Added" => Color32::from_rgb(112, 212, 162),
                                                "Fixed" => Color32::from_rgb(245, 188, 114),
                                                "Changed" => Color32::from_rgb(138, 204, 255),
                                                "Measured" => Color32::from_rgb(186, 164, 245),
                                                _ => accent_col,
                                            }
                                        };
                                        ui.label(
                                            RichText::new(&item.section)
                                                .size(10.5)
                                                .strong()
                                                .color(sec_col),
                                        );
                                    }
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("• {}", item.text))
                                                .size(10.8)
                                                .color(pal.text),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                        ui.add_space(6.0);
                    }
                });
        },
    );
    about_changelogs.filter = filter;

    ui.add_space(gap);

    bento_2col(ui, gap, |ui, col_w, col| match col {
        0 => {
            bento_card(ui, col_w, 104.0, accent, "Engine & Backends", None, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new("Engine: Rust 2024 · SoftCanvas CPU · egui 0.37")
                            .size(10.8)
                            .color(pal.text),
                    )
                    .wrap(),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new("Backends: Wayland wl_shm/layer-shell · Win32 DIB/WinRT")
                            .size(10.8)
                            .color(pal.muted),
                    )
                    .wrap(),
                );
            });
        }
        _ => {
            bento_card(
                ui,
                col_w,
                104.0,
                accent,
                "Active Session Profile",
                None,
                |ui| {
                    let os_lbl = if cfg!(windows) {
                        "Windows (Win32 + WinRT)"
                    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                        "Linux (Wayland CPU)"
                    } else {
                        "Linux (X11 / Fallback)"
                    };
                    ui.label(
                        RichText::new(format!("Platform: {os_lbl}"))
                            .size(11.2)
                            .color(pal.text_strong),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Background: {}",
                            config.background_material.label()
                        ))
                        .size(11.2)
                        .color(accent_col),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!(
                                "Surface: {}  •  Mascot: {}",
                                if config.notch_dock_mode {
                                    "Top Notch"
                                } else {
                                    "Floating Island"
                                },
                                if config.show_idle_mascot {
                                    "On (Blink + Glow)"
                                } else {
                                    "Off"
                                }
                            ))
                            .size(10.8)
                            .color(pal.muted),
                        )
                        .wrap(),
                    );
                },
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changelog_parser_extracts_versions_and_strips_markdown() {
        let releases = parse_changelog_markdown(EMBEDDED_CHANGELOG_MD);
        assert!(releases.len() >= 5);
        assert_eq!(releases[0].version, env!("CARGO_PKG_VERSION"));
        assert!(!releases[0].items.is_empty());
        assert!(
            releases
                .iter()
                .all(|r| r.items.iter().all(|i| !i.text.contains("**")))
        );
        assert_eq!(
            clean_changelog_inline(
                "**Feature** (`src/ui/mod.rs`) see [guide](https://example.com)"
            ),
            "Feature (src/ui/mod.rs) see guide"
        );
    }
}
