#[cfg(unix)]
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Stroke,
    Vec2, ViewportBuilder, ViewportId,
};

use crate::battery::{format_remaining, read_battery};
use crate::calendar::{GOOGLE_SUGGESTED_REDIRECT_URI, run_google_oauth_flow};
use crate::calendar_types::{
    CalendarCommand, CalendarEvent, format_countdown, format_local_time, upcoming_events,
};
use crate::clock_light::{format_clock, is_valid_timezone};
use crate::config::{
    BackgroundMaterial, COMMON_TIMEZONES, Config, DesktopClockLayout, DockAllAppsGrouping,
    DockAllAppsLayout, DockColorMode, DockLauncherIcon, DockLayoutStyle, DockPopupPosition,
    DockPosition, DockTheme,
    IdleDisplayMode, IdlePillIcon, IdlePillModule, KaraokeAnimation, KaraokeLyricMode, LyricLayout,
    LyricLineTransition, SliderShape, TRANSLATE_LANGUAGES, TaskbarFormat, TaskbarPosition,
    TextAlign, ThemeMode,
    WidgetCalendarLayout, WidgetControlsLayout, WidgetDateStyle, WidgetLyricLayout, WidgetTheme,
    WidgetVisualizerLayout,
};
use crate::dock::discover_windows_taskbar_pinned_apps;
use crate::discord::{DISCORD_DEFAULT_REDIRECT_URI, run_discord_oauth_browser};
use crate::platform::light::{self as platform_light, InstalledFont};
use crate::todo::TodoStore;
pub use crate::ui::icons::SETTINGS_WINDOW_TITLE;
use crate::ui::icons::{
    IconKind, NeutralRamp, SP_1, SP_2, SP_3, SP_4, SP_6, SettingsTab, icon_button, paint_icon,
    paint_mascot,
};
use crate::ui::paint_slider_shape;
use crate::updater::{
    UpdateCheckOutcome, UpdateInstallAction, UpdateInstallPhase, UpdateInstallProgress,
    UpdateReleaseInfo, UpdateWorkerMsg, open_release_url, spawn_update_check, spawn_update_install,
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
        let ramp = NeutralRamp::of(is_light);
        Self {
            is_light,
            panel_solid: ramp.base,
            window_fill: ramp.window,
            card_bg: ramp.surface,
            subcard_bg: ramp.surface_2,
            rail_bg_rgb: ramp.rail_rgb,
            widget_inactive: ramp.surface_2,
            widget_hovered: ramp.surface_hover,
            text: ramp.text,
            text_strong: ramp.text_strong,
            muted: ramp.text_muted,
            subtle: ramp.text_subtle,
            tint_rgb: ramp.tint_rgb,
        }
    }

    fn of(ui: &egui::Ui) -> Self {
        Self::from_mode(!ui.visuals().dark_mode)
    }

    fn tint(&self, alpha: u8) -> Color32 {
        let [r, g, b] = self.tint_rgb;
        let a = if self.is_light {
            alpha.saturating_add(4)
        } else {
            alpha
        };
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }

    fn contrast_on(&self, bg: Color32) -> Color32 {
        let lum = 0.299 * f32::from(bg.r()) + 0.587 * f32::from(bg.g()) + 0.114 * f32::from(bg.b());
        if lum >= 145.0 {
            Color32::from_rgb(17, 19, 24)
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
                ((f32::from(accent[0]) * (1.0 - mix)) + 17.0 * mix).round() as u8,
                ((f32::from(accent[1]) * (1.0 - mix)) + 19.0 * mix).round() as u8,
                ((f32::from(accent[2]) * (1.0 - mix)) + 24.0 * mix).round() as u8,
            )
        } else if !self.is_light && lum < 72.0 {
            let mix = ((72.0 - lum) / 72.0).clamp(0.2, 0.5);
            Color32::from_rgb(
                (f32::from(accent[0]) + (244.0 - f32::from(accent[0])) * mix).round() as u8,
                (f32::from(accent[1]) + (245.0 - f32::from(accent[1])) * mix).round() as u8,
                (f32::from(accent[2]) + (247.0 - f32::from(accent[2])) * mix).round() as u8,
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
    ui.add(egui::Label::new(RichText::new(text).size(11.0).color(pal.subtle)).wrap());
}

fn paint_new_badge(ui: &mut egui::Ui, accent: [u8; 3]) {
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let fill = Color32::from_rgba_unmultiplied(
        accent_col.r(),
        accent_col.g(),
        accent_col.b(),
        if pal.is_light { 34 } else { 44 },
    );
    let font = FontId::monospace(8.8);
    let txt_sz = ui
        .painter()
        .layout_no_wrap("NEW".to_owned(), font.clone(), accent_col)
        .size();
    let sz = Vec2::new((txt_sz.x + 10.0).ceil(), 15.0);
    let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "NEW",
        font,
        accent_col,
    );
}

fn setting_field_header_with_badge(
    ui: &mut egui::Ui,
    title: &str,
    desc: &str,
    new_accent: Option<[u8; 3]>,
) {
    let pal = SettingsPalette::of(ui);
    ui.add_space(SP_1);
    if let Some(accent) = new_accent {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(title).size(12.0).color(pal.text_strong));
            paint_new_badge(ui, accent);
        });
    } else {
        ui.label(RichText::new(title).size(12.0).color(pal.text_strong));
    }
    if !desc.is_empty() {
        setting_overview(ui, desc);
    }
}

fn setting_field_header(ui: &mut egui::Ui, title: &str, desc: &str) {
    setting_field_header_with_badge(ui, title, desc, None);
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
    progress: Option<UpdateInstallProgress>,
    exit_requested: bool,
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
            progress: None,
            exit_requested: false,
        }
    }
}

impl UpdateUiState {
    fn poll(&mut self) -> bool {
        let mut should_exit = false;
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
                UpdateWorkerMsg::InstallProgress(progress) => {
                    self.progress = Some(progress);
                    self.status = progress.status_text();
                }
                UpdateWorkerMsg::InstallFinished(res) => {
                    self.installing = false;
                    self.progress = None;
                    match res {
                        Ok(UpdateInstallAction::RelaunchedAndShouldExit(msg)) => {
                            self.status = msg;
                            self.exit_requested = true;
                            should_exit = true;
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
        should_exit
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
        self.progress = Some(UpdateInstallProgress::downloading(
            0,
            info.asset.as_ref().map_or(0, |asset| asset.size),
        ));
        self.status = format!("Downloading v{}...", info.version);
        let wake_ctx = ctx.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ctx.request_repaint());
        spawn_update_install(info, self.tx.clone(), wake);
    }
}

type OAuthRx = mpsc::Receiver<Result<(String, Option<String>), String>>;

#[derive(Default)]
pub(in crate::ui) struct OAuthBrowserState {
    in_flight: bool,
    status: String,
    rx: Option<OAuthRx>,
}

impl OAuthBrowserState {
    fn start(
        &mut self,
        ctx: &egui::Context,
        thread_name: &str,
        pending_msg: &str,
        job: impl FnOnce() -> Result<(String, Option<String>), String> + Send + 'static,
    ) {
        if self.in_flight {
            return;
        }
        self.in_flight = true;
        self.status = pending_msg.to_owned();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let wake = ctx.clone();
        let _ = std::thread::Builder::new()
            .name(thread_name.to_owned())
            .stack_size(256 * 1024)
            .spawn(move || {
                let res = job();
                let _ = tx.send(res);
                wake.request_repaint();
            });
    }

    fn poll(&mut self, on_ok: impl FnOnce(String, Option<String>) -> String) {
        let Some(rx) = &self.rx else {
            return;
        };
        if let Ok(res) = rx.try_recv() {
            self.in_flight = false;
            self.rx = None;
            match res {
                Ok((tok, label)) => self.status = on_ok(tok, label),
                Err(err) => self.status = err,
            }
        }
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
    pub exit_for_update: &'a mut bool,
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
    excluded_app_input: String,
    running_apps: Option<Vec<String>>,
    discord_oauth: OAuthBrowserState,
    google_oauth: OAuthBrowserState,
    dirty_from_ui: bool,
    config_dirty_out: bool,
    test_notif_out: bool,
    exit_for_update_out: bool,
}

fn shared_settings_state() -> &'static Arc<Mutex<Option<DeferredSettingsState>>> {
    static STATE: OnceLock<Arc<Mutex<Option<DeferredSettingsState>>>> = OnceLock::new();
    STATE.get_or_init(|| Arc::new(Mutex::new(None)))
}

pub(crate) fn settings_panel_fill(config: &Config) -> Color32 {
    let wayland_alpha = cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some();
    let pal = SettingsPalette::from_mode(is_light_settings(config));
    let base = pal.panel_solid;
    if !wayland_alpha {
        return base;
    }
    let alpha = match config.background_material {
        BackgroundMaterial::Solid => 255,
        BackgroundMaterial::Acrylic => 236,
        BackgroundMaterial::FrostedGlass => 228,
        BackgroundMaterial::LiquidGlass => 220,
        BackgroundMaterial::Glassmorphism => 224,
    };
    Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), alpha)
}

fn paint_settings_material_backdrop(ui: &egui::Ui, config: &Config) {
    // Keep surface backdrop calm and matte; translucent materials only add a hairline top sheen.
    let light = is_light_settings(config);
    if matches!(
        config.background_material,
        BackgroundMaterial::FrostedGlass | BackgroundMaterial::LiquidGlass
    ) {
        let rect = ui.max_rect();
        let top_sheen = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.right(), (rect.top() + 56.0).min(rect.bottom())),
        );
        ui.painter().rect_filled(
            top_sheen,
            CornerRadius::ZERO,
            Color32::from_rgba_unmultiplied(255, 255, 255, if light { 18 } else { 6 }),
        );
    }
}

/// Matte borderless section block on the 4px spatial grid (`12px` radius, `16x12` inner margin).
fn settings_section(
    ui: &mut egui::Ui,
    title: &str,
    right_note: Option<(&str, Color32)>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let pal = SettingsPalette::of(ui);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .size(12.5)
                .strong()
                .color(pal.text_strong),
        );
        if let Some((note, col)) = right_note {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(note).size(11.0).monospace().color(col));
            });
        }
    });
    ui.add_space(SP_1);
    let frame = egui::Frame::new()
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.tint(28)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(SP_4 as i8, SP_3 as i8));
    frame.show(ui, |ui| {
        ui.set_min_width((ui.available_width() - 2.0).max(160.0));
        ui.spacing_mut().item_spacing = Vec2::new(SP_2, SP_3);
        add_contents(ui);
    });
}

fn settings_switch(ui: &mut egui::Ui, value: &mut bool, accent: [u8; 3]) -> bool {
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let sz = Vec2::new(34.0, 18.0);
    let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        *value = !*value;
    }
    if ui.is_rect_visible(rect) {
        let track_col = if *value {
            accent_col
        } else if resp.hovered() {
            pal.widget_hovered
        } else {
            pal.widget_inactive
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(9), track_col);
        let knob_r = 6.5;
        let kx = if *value {
            rect.right() - 9.0
        } else {
            rect.left() + 9.0
        };
        let knob_col = if *value {
            pal.contrast_on(accent_col)
        } else if pal.is_light {
            Color32::WHITE
        } else {
            Color32::from_rgb(200, 205, 214)
        };
        ui.painter()
            .circle_filled(Pos2::new(kx, rect.center().y), knob_r, knob_col);
    }
    resp.clicked()
}

fn setting_row_inner(
    ui: &mut egui::Ui,
    title: &str,
    hint: Option<&str>,
    new_accent: Option<[u8; 3]>,
    add_right: impl FnOnce(&mut egui::Ui),
) {
    let pal = SettingsPalette::of(ui);
    let avail = ui.available_width();
    let render_label = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        if let Some(accent) = new_accent {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add(
                    egui::Label::new(RichText::new(title).size(12.5).color(pal.text)).wrap(),
                );
                paint_new_badge(ui, accent);
            });
        } else {
            ui.add(egui::Label::new(RichText::new(title).size(12.5).color(pal.text)).wrap());
        }
        if let Some(h) = hint {
            ui.add(egui::Label::new(RichText::new(h).size(10.5).color(pal.subtle)).wrap());
        }
    };
    if avail < 360.0 {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = SP_1;
            render_label(ui);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = SP_2;
                add_right(ui);
            });
        });
        return;
    }
    let label_max = (avail * 0.54).clamp(120.0, (avail - 130.0).max(120.0));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SP_3;
        ui.allocate_ui_with_layout(
            Vec2::new(label_max, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            render_label,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = SP_2;
            add_right(ui);
        });
    });
}

fn setting_row(
    ui: &mut egui::Ui,
    title: &str,
    hint: Option<&str>,
    add_right: impl FnOnce(&mut egui::Ui),
) {
    setting_row_inner(ui, title, hint, None, add_right);
}

fn setting_row_new(
    ui: &mut egui::Ui,
    title: &str,
    hint: Option<&str>,
    accent: [u8; 3],
    add_right: impl FnOnce(&mut egui::Ui),
) {
    setting_row_inner(ui, title, hint, Some(accent), add_right);
}

fn setting_toggle_row(
    ui: &mut egui::Ui,
    value: &mut bool,
    title: &str,
    hint: Option<&str>,
    accent: [u8; 3],
) -> bool {
    let mut changed = false;
    setting_row(ui, title, hint, |ui| {
        changed = settings_switch(ui, value, accent);
    });
    changed
}

#[allow(dead_code)]
fn setting_toggle_row_new(
    ui: &mut egui::Ui,
    value: &mut bool,
    title: &str,
    hint: Option<&str>,
    accent: [u8; 3],
) -> bool {
    let mut changed = false;
    setting_row_inner(ui, title, hint, Some(accent), |ui| {
        changed = settings_switch(ui, value, accent);
    });
    changed
}

fn widget_custom_bg_controls(
    ui: &mut egui::Ui,
    enabled: &mut bool,
    color: &mut [u8; 4],
    label: &str,
    accent: [u8; 3],
) -> bool {
    let mut changed = false;
    setting_row(ui, label, None, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if *enabled {
                let mut col =
                    Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
                if ui.color_edit_button_srgba(&mut col).changed() {
                    *color = [col.r(), col.g(), col.b(), col.a()];
                    changed = true;
                }
            }
            changed |= settings_switch(ui, enabled, accent);
        });
    });
    changed
}

fn setting_slider_row<Num: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut Num,
    range: std::ops::RangeInclusive<Num>,
    step: Option<f64>,
    format_val: impl FnOnce(Num) -> String,
    title: &str,
    hint: Option<&str>,
) -> bool {
    setting_slider_row_inner(ui, value, range, step, format_val, title, hint, None)
}

#[allow(dead_code, clippy::too_many_arguments)]
fn setting_slider_row_new<Num: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut Num,
    range: std::ops::RangeInclusive<Num>,
    step: Option<f64>,
    format_val: impl FnOnce(Num) -> String,
    title: &str,
    hint: Option<&str>,
    accent: [u8; 3],
) -> bool {
    setting_slider_row_inner(
        ui,
        value,
        range,
        step,
        format_val,
        title,
        hint,
        Some(accent),
    )
}

#[allow(clippy::too_many_arguments)]
fn setting_slider_row_inner<Num: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    value: &mut Num,
    range: std::ops::RangeInclusive<Num>,
    step: Option<f64>,
    format_val: impl FnOnce(Num) -> String,
    title: &str,
    hint: Option<&str>,
    badge_accent: Option<[u8; 3]>,
) -> bool {
    let pal = SettingsPalette::of(ui);
    let accent_col = ui.style().visuals.widgets.active.bg_fill;
    let readout = format_val(*value);
    let min_f = range.start().to_f64();
    let max_f = range.end().to_f64();
    let span = (max_f - min_f).max(f64::EPSILON);
    let mut cur_f = value.to_f64().clamp(min_f, max_f);
    let mut changed = false;

    setting_row_inner(ui, title, hint, badge_accent, |ui| {
        let (val_rect, _) = ui.allocate_exact_size(Vec2::new(52.0, 20.0), Sense::hover());
        ui.painter().text(
            Pos2::new(val_rect.right(), val_rect.center().y),
            Align2::RIGHT_CENTER,
            &readout,
            FontId::monospace(11.0),
            pal.muted,
        );

        let track_w = (ui.available_width() - 8.0).clamp(112.0, 156.0);
        let (s_rect, resp) =
            ui.allocate_exact_size(Vec2::new(track_w, 20.0), Sense::click_and_drag());
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        let thumb_r = 6.0;
        let pad_x = thumb_r;
        let usable = (s_rect.width() - pad_x * 2.0).max(1.0);
        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let frac = f64::from(((pos.x - (s_rect.left() + pad_x)) / usable).clamp(0.0, 1.0));
            let mut next = min_f + frac * span;
            if let Some(st) = step
                && st > 0.0
            {
                next = (next / st).round() * st;
            } else if !Num::INTEGRAL {
                next = (next * 100.0).round() / 100.0;
            } else {
                next = next.round();
            }
            next = next.clamp(min_f, max_f);
            let converted = Num::from_f64(next);
            if converted.to_f64() != cur_f {
                *value = converted;
                cur_f = converted.to_f64();
                changed = true;
            }
        }

        if ui.is_rect_visible(s_rect) {
            let frac = ((cur_f - min_f) / span).clamp(0.0, 1.0) as f32;
            let track_h = 4.0;
            let track_rect =
                Rect::from_center_size(s_rect.center(), Vec2::new(s_rect.width(), track_h));
            ui.painter()
                .rect_filled(track_rect, CornerRadius::same(2), pal.widget_inactive);
            let kx = s_rect.left() + pad_x + usable * frac;
            let fill_w = (kx - track_rect.left()).max(track_h);
            let fill_rect = Rect::from_min_size(track_rect.min, Vec2::new(fill_w, track_h));
            ui.painter()
                .rect_filled(fill_rect, CornerRadius::same(2), accent_col);
            let knob_col = if pal.is_light {
                pal.text_strong
            } else {
                Color32::WHITE
            };
            let knob_r = if resp.hovered() || resp.dragged() {
                thumb_r + 1.0
            } else {
                thumb_r
            };
            ui.painter()
                .circle_filled(Pos2::new(kx, s_rect.center().y), knob_r, knob_col);
        }
    });
    changed
}

fn segmented_bar<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    options: &[(T, &str)],
    current: &mut T,
    accent: [u8; 3],
) -> bool {
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let mut changed = false;
    let font = FontId::proportional(11.0);
    let min_w = if options.len() >= 4 { 42.0 } else { 52.0 };
    let pad_x = 14.0;
    let seg_widths: Vec<f32> = options
        .iter()
        .map(|(_, lbl)| {
            let w = ui
                .painter()
                .layout_no_wrap((*lbl).to_owned(), font.clone(), pal.text)
                .size()
                .x;
            (w + pad_x).max(min_w)
        })
        .collect();
    let seg_gap = 2.0;
    let inner_pad = 2.0;
    let total_w: f32 = seg_widths.iter().sum::<f32>()
        + seg_gap * (options.len().saturating_sub(1) as f32)
        + inner_pad * 2.0;
    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 26.0), Sense::hover());
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::same(8), pal.subcard_bg);

    let mut cur_x = bar_rect.left() + inner_pad;
    let seg_h = bar_rect.height() - inner_pad * 2.0;
    let seg_y = bar_rect.top() + inner_pad;
    for (idx, ((val, label), &w)) in options.iter().zip(seg_widths.iter()).enumerate() {
        let seg_rect = Rect::from_min_size(Pos2::new(cur_x, seg_y), Vec2::new(w, seg_h));
        let resp = ui
            .interact(
                seg_rect,
                ui.scope_id().with(("seg_btn", idx, *label)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let selected = *current == *val;
        let fill = if selected {
            accent_col
        } else if resp.hovered() {
            pal.widget_hovered
        } else {
            Color32::TRANSPARENT
        };
        if fill.a() > 0 {
            ui.painter()
                .rect_filled(seg_rect, CornerRadius::same(6), fill);
        }
        let fg = if selected {
            pal.contrast_on(accent_col)
        } else if resp.hovered() {
            pal.text_strong
        } else {
            pal.muted
        };
        ui.painter().text(
            seg_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            font.clone(),
            fg,
        );
        if resp.clicked() && !selected {
            *current = *val;
            changed = true;
        }
        cur_x += w + seg_gap;
    }
    changed
}

fn settings_button(
    ui: &mut egui::Ui,
    label: &str,
    primary: bool,
    accent: [u8; 3],
) -> egui::Response {
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let (fill, fg) = if primary {
        (accent_col, pal.contrast_on(accent_col))
    } else {
        (pal.widget_inactive, pal.text)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(11.5).color(fg))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(64.0, 26.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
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
    pub excluded_app_input: &'a mut String,
    pub running_apps: &'a mut Option<Vec<String>>,
    pub discord_oauth: &'a mut OAuthBrowserState,
    pub google_oauth: &'a mut OAuthBrowserState,
}

fn render_settings_page_header(ui: &mut egui::Ui, st: &mut SettingsBodyState<'_>) {
    let pal = SettingsPalette::of(ui);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(st.tab.label())
                    .strong()
                    .size(17.0)
                    .color(pal.text_strong),
            );
            ui.label(RichText::new(st.tab.subtitle()).size(11.5).color(pal.muted));
        });
        if matches!(
            *st.tab,
            SettingsTab::Appearance | SettingsTab::Notifications | SettingsTab::Features | SettingsTab::Pill
        ) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if settings_button(ui, "Preview alert", false, st.config.accent_color)
                    .on_hover_text("Send a preview notification toast to the Dynamic Island")
                    .clicked()
                {
                    *st.test_notification_requested = true;
                }
            });
        }
    });
}

fn render_active_settings_tab_scroll(ui: &mut egui::Ui, st: &mut SettingsBodyState<'_>) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| match *st.tab {
            SettingsTab::General => render_general_tab(ui, st.config, st.config_dirty),
            SettingsTab::Appearance => render_display_tab(
                ui,
                st.config,
                st.config_dirty,
                st.installed_fonts,
                st.font_search,
            ),
            SettingsTab::Pill => render_pill_tab(ui, st.config, st.config_dirty),
            SettingsTab::Expanded => render_expanded_tab(ui, st.config, st.config_dirty),
            SettingsTab::Notifications | SettingsTab::Features => render_notifications_tab(
                ui,
                st.config,
                st.config_dirty,
                st.test_notification_requested,
                st.excluded_app_input,
                st.running_apps,
            ),
            SettingsTab::Dock => render_dock_tab(ui, st.config, st.config_dirty),
            SettingsTab::Widgets => render_widgets_tab(ui, st.config, st.config_dirty),
            SettingsTab::Lyrics => render_lyrics_tab(ui, st.config, st.config_dirty),
            SettingsTab::Discord => render_discord_tab(ui, st.config, st.config_dirty, st.discord_oauth),
            SettingsTab::Updates => render_updates_tab(
                ui,
                st.config,
                st.config_dirty,
                st.check_update_requested,
                st.install_update_requested,
                st.update_ui,
            ),
            SettingsTab::System => render_system_tab(ui, st.config, st.config_dirty),
            SettingsTab::Battery => render_battery_tab(ui, st.config, st.config_dirty),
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
    let accent_col = pal.readable_accent(st.config.accent_color);
    let avail_w = ui.available_width();
    let total_h = ui.available_height().max(240.0);
    let rail_alpha = match st.config.background_material {
        BackgroundMaterial::Solid => 255,
        BackgroundMaterial::Acrylic => 236,
        BackgroundMaterial::FrostedGlass => 228,
        BackgroundMaterial::LiquidGlass => 220,
        BackgroundMaterial::Glassmorphism => 224,
    };
    let [rr, rg, rb] = pal.rail_bg_rgb;
    let rail_fill = Color32::from_rgba_unmultiplied(rr, rg, rb, rail_alpha);
    if avail_w < 560.0 {
        let nav_frame = egui::Frame::new()
            .fill(rail_fill)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(SP_2 as i8));
        nav_frame.show(ui, |ui| {
            ui.set_min_width((avail_w - 18.0).max(160.0));
            egui::ScrollArea::horizontal()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SP_1;
                        for tab in SettingsTab::all() {
                            let selected = *st.tab == tab;
                            let fill = if selected {
                                accent_col
                            } else {
                                Color32::TRANSPARENT
                            };
                            let fg = if selected {
                                pal.contrast_on(accent_col)
                            } else {
                                pal.muted
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tab.label()).size(11.5).color(fg),
                                    )
                                    .fill(fill)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(60.0, 28.0)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                *st.tab = tab;
                            }
                        }
                    });
                });
        });
        ui.add_space(SP_3);
        render_settings_page_header(ui, st);
        ui.add_space(SP_3);
        render_active_settings_tab_scroll(ui, st);
        return;
    }

    let sidebar_w = if avail_w < 700.0 { 144.0 } else { 164.0 };
    let gap = SP_3;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        let rail_frame = egui::Frame::new()
            .fill(rail_fill)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(SP_3 as i8));
        ui.allocate_ui_with_layout(
            Vec2::new(sidebar_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                rail_frame.show(ui, |ui| {
                    ui.set_min_width(sidebar_w - SP_6);
                    ui.set_min_height((total_h - SP_6).max(240.0));

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SP_2;
                        let (m_rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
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
                        paint_mascot(ui.painter(), m_rect, eye_dir, pal.text_strong);
                        ui.label(
                            RichText::new("Liebert")
                                .strong()
                                .size(13.5)
                                .color(pal.text_strong),
                        );
                    });

                    ui.add_space(SP_2);
                    let row_w = sidebar_w - SP_6;
                    egui::ScrollArea::vertical()
                        .id_salt("settings_sidebar_scroll")
                        .max_height((total_h - 102.0).max(80.0))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            for (group_title, tabs) in SettingsTab::groups() {
                                let group_frame = egui::Frame::new()
                                    .fill(pal.tint(8))
                                    .stroke(Stroke::new(1.0, pal.tint(24)))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::symmetric(6, 6));
                                group_frame.show(ui, |ui| {
                                    ui.set_min_width((row_w - 14.0).max(110.0));
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.label(
                                        RichText::new(group_title)
                                            .size(9.0)
                                            .strong()
                                            .color(pal.subtle),
                                    );
                                    for &tab in tabs {
                                        let selected = *st.tab == tab;
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new((row_w - 14.0).max(110.0), 28.0),
                                            Sense::click(),
                                        );
                                        let resp = resp
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .on_hover_text(tab.subtitle());
                                        let fill = if selected {
                                            pal.widget_inactive
                                        } else if resp.hovered() {
                                            pal.tint(14)
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
                                        if selected {
                                            let pill = Rect::from_min_size(
                                                Pos2::new(rect.left() + 4.0, rect.center().y - 6.0),
                                                Vec2::new(2.5, 12.0),
                                            );
                                            ui.painter().rect_filled(
                                                pill,
                                                CornerRadius::same(2),
                                                accent_col,
                                            );
                                        }
                                        let icon_col = if selected { accent_col } else { pal.muted };
                                        let icon_rect = Rect::from_center_size(
                                            Pos2::new(rect.left() + 16.0, rect.center().y),
                                            Vec2::splat(13.0),
                                        );
                                        paint_icon(ui.painter(), icon_rect, tab.icon(), icon_col);
                                        let text_col = if selected { pal.text_strong } else { pal.muted };
                                        ui.painter().text(
                                            Pos2::new(rect.left() + 30.0, rect.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            tab.label(),
                                            FontId::proportional(11.4),
                                            text_col,
                                        );
                                        if resp.clicked() {
                                            *st.tab = tab;
                                        }
                                    }
                                });
                            }
                        });

                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        let mode_str = if st.config.notch_dock_mode {
                            "Top Notch"
                        } else {
                            "Floating"
                        };
                        ui.label(
                            RichText::new(format!("v{} · {mode_str}", env!("CARGO_PKG_VERSION")))
                                .size(10.5)
                                .monospace()
                                .color(pal.subtle),
                        );
                    });
                });
            },
        );

        let main_w = ui.available_width().max(220.0);
        ui.allocate_ui_with_layout(
            Vec2::new(main_w, total_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_clip_rect(ui.max_rect());
                render_settings_page_header(ui, st);
                ui.add_space(SP_3);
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
                if ds.exit_for_update_out {
                    *st.exit_for_update = true;
                }
                ds.dirty_from_ui = false;
                ds.config_dirty_out = false;
                ds.test_notif_out = false;
                ds.exit_for_update_out = false;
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
                excluded_app_input: String::new(),
                running_apps: None,
                discord_oauth: OAuthBrowserState::default(),
                google_oauth: OAuthBrowserState::default(),
                dirty_from_ui: false,
                config_dirty_out: false,
                test_notif_out: false,
                exit_for_update_out: false,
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
                .inner_margin(egui::Margin::same(SP_3 as i8));

            let mut local_config_dirty = false;
            let mut local_todos_dirty = false;
            let mut local_test_notif = false;
            let mut cal_refresh_req = false;
            let mut check_update_requested = false;
            let mut install_update_requested = false;
            let prev_tab = ds.tab;
            let prev_new_todo = ds.new_todo_input.clone();
            let prev_cal_url = ds.calendar_url_input.clone();
            let prev_font_search = ds.font_search.clone();
            let prev_todo_len = ds.todos.items.len();

            let update_exit = ds.update_ui.poll();
            if update_exit {
                ds.open = false;
                ds.exit_for_update_out = true;
                ds.dirty_from_ui = true;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                root_ctx.request_repaint();
            }
            let ds_cfg = &mut ds.config;
            ds.discord_oauth.poll(|tok, user| {
                ds_cfg.discord_access_token = tok;
                ds_cfg.discord_username = user.unwrap_or_default();
                local_config_dirty = true;
                if ds_cfg.discord_username.is_empty() {
                    "Logged in cleanly".to_owned()
                } else {
                    format!("Logged in as @{}", ds_cfg.discord_username)
                }
            });
            ds.google_oauth.poll(|refresh_tok, email| {
                ds_cfg.google_oauth_refresh_token = refresh_tok;
                ds_cfg.google_oauth_email = email.unwrap_or_default();
                local_config_dirty = true;
                cal_refresh_req = true;
                if ds_cfg.google_oauth_email.is_empty() {
                    "Google Calendar connected".to_owned()
                } else {
                    format!("Connected as {}", ds_cfg.google_oauth_email)
                }
            });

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
                            calendar_refresh_requested: &mut cal_refresh_req,
                            check_update_requested: &mut check_update_requested,
                            install_update_requested: &mut install_update_requested,
                            update_ui: &ds.update_ui,
                            about_changelogs: &mut ds.about_changelogs,
                            installed_fonts: &mut ds.installed_fonts,
                            font_search: &mut ds.font_search,
                            excluded_app_input: &mut ds.excluded_app_input,
                            running_apps: &mut ds.running_apps,
                            discord_oauth: &mut ds.discord_oauth,
                            google_oauth: &mut ds.google_oauth,
                        },
                    );
                });

            if cal_refresh_req {
                let _ = ds.config.save_preserving_widget_positions();
                let _ = ds.calendar_cmd_tx.send(CalendarCommand::Refresh);
            }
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
    excluded_app_input: String,
    running_apps: Option<Vec<String>>,
    discord_oauth: OAuthBrowserState,
    google_oauth: OAuthBrowserState,
    pending_quit_for_update: bool,
    config_mtime: Option<std::time::SystemTime>,
    last_mtime_poll: std::time::Instant,
}

fn config_file_mtime() -> Option<std::time::SystemTime> {
    Config::path()
        .and_then(|p| std::fs::metadata(p).ok())
        .and_then(|m| m.modified().ok())
}

impl StandaloneSettingsApp {
    pub fn new(ipc_target: Option<SettingsIpcTarget>) -> Self {
        let config = Config::load();
        let calendar_url_input = config.google_calendar_ics_url.clone();
        let applied_font_name = config.font_name.clone();
        let todos = TodoStore::load();
        Self {
            tab: SettingsTab::General,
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
            excluded_app_input: String::new(),
            running_apps: None,
            discord_oauth: OAuthBrowserState::default(),
            google_oauth: OAuthBrowserState::default(),
            pending_quit_for_update: false,
            config_mtime: config_file_mtime(),
            last_mtime_poll: std::time::Instant::now(),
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
        if self.last_mtime_poll.elapsed() >= std::time::Duration::from_millis(450) {
            self.last_mtime_poll = std::time::Instant::now();
            let disk_mtime = config_file_mtime();
            if disk_mtime.is_some() && disk_mtime != self.config_mtime {
                self.config_mtime = disk_mtime;
                self.config = Config::load();
                self.calendar_url_input = self.config.google_calendar_ics_url.clone();
            }
        }
        apply_settings_theme(
            ui,
            self.config.accent_color,
            is_light_settings(&self.config),
        );
        let panel_frame = egui::Frame::new()
            .fill(settings_panel_fill(&self.config))
            .inner_margin(egui::Margin::same(SP_3 as i8));

        let mut config_dirty = false;
        let mut todos_dirty = false;
        let mut test_notif = false;
        let mut cal_set_url = None;
        let mut cal_refresh = false;
        let mut check_update_requested = false;
        let mut install_update_requested = false;
        let update_exit = self.update_ui.poll();
        if update_exit && self.pending_quit_for_update {
            self.notify("quit_for_update");
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        } else if update_exit {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        {
            let cfg = &mut self.config;
            self.discord_oauth.poll(|tok, user| {
                cfg.discord_access_token = tok;
                cfg.discord_username = user.unwrap_or_default();
                config_dirty = true;
                if cfg.discord_username.is_empty() {
                    "Logged in cleanly".to_owned()
                } else {
                    format!("Logged in as @{}", cfg.discord_username)
                }
            });
            self.google_oauth.poll(|refresh_tok, email| {
                cfg.google_oauth_refresh_token = refresh_tok;
                cfg.google_oauth_email = email.unwrap_or_default();
                config_dirty = true;
                cal_refresh = true;
                if cfg.google_oauth_email.is_empty() {
                    "Google Calendar connected".to_owned()
                } else {
                    format!("Connected as {}", cfg.google_oauth_email)
                }
            });
        }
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
                        excluded_app_input: &mut self.excluded_app_input,
                        running_apps: &mut self.running_apps,
                        discord_oauth: &mut self.discord_oauth,
                        google_oauth: &mut self.google_oauth,
                    },
                );
            });

        if config_dirty {
            if self.config.font_name != self.applied_font_name {
                self.applied_font_name = self.config.font_name.clone();
                crate::ui::apply_configured_fonts_light(ui.ctx(), &self.applied_font_name);
            }
            if let Err(err) = self.config.save_preserving_widget_positions() {
                eprintln!("Failed to save config: {err}");
            } else {
                self.config_mtime = config_file_mtime();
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
            self.pending_quit_for_update = self.ipc_target.is_some();
            self.update_ui.start_install(ui.ctx());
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

fn paint_swatch_row(ui: &mut egui::Ui, colors: [Color32; 3]) {
    for c in colors {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 4.5, c);
    }
}

fn render_general_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let mut changed = false;
    let accent = config.accent_color;

    settings_section(ui, "Startup & idle behavior", None, |ui| {
        changed |= setting_toggle_row(
            ui,
            &mut config.start_with_os,
            "Launch automatically at login",
            Some("User-level startup entry without administrator privileges"),
            accent,
        );
        changed |= setting_toggle_row(
            ui,
            &mut config.auto_hide_when_idle,
            "Auto-hide when idle",
            Some("Move cursor to top edge to wake pill"),
            accent,
        );
        ui.add_enabled_ui(config.auto_hide_when_idle, |ui| {
            changed |= setting_slider_row(
                ui,
                &mut config.auto_hide_delay_secs,
                0..=60,
                None,
                |v| format!("{v} s"),
                "Hide delay",
                None,
            );
        });
        changed |= setting_toggle_row(
            ui,
            &mut config.reduced_motion,
            "Reduced motion mode",
            Some("Use fast 120 ms cross-fade instead of spring scaling and bounce animations"),
            accent,
        );
    });

    ui.add_space(SP_3);

    settings_section(ui, "Timing", None, |ui| {
        changed |= setting_slider_row(
            ui,
            &mut config.collapse_timeout_secs,
            2..=15,
            None,
            |v| format!("{v} s"),
            "Auto-collapse delay",
            None,
        );
        changed |= setting_slider_row(
            ui,
            &mut config.hover_delay_ms,
            0..=3000,
            Some(20.0),
            |v| format!("{v} ms"),
            "Hover open delay",
            None,
        );
        changed |= setting_slider_row(
            ui,
            &mut config.tab_switch_delay_ms,
            0..=600,
            Some(10.0),
            |v| format!("{v} ms"),
            "Tab hover switch delay",
            None,
        );
    });

    ui.add_space(SP_3);

    settings_section(ui, "Configuration reset", None, |ui| {
        setting_row(
            ui,
            "Restore default preferences",
            Some("Preserves your Calendar URL and custom saved themes"),
            |ui| {
                if settings_button(ui, "Reset defaults", false, accent).clicked() {
                    let keep_url = config.google_calendar_ics_url.clone();
                    let keep_custom = config.custom_themes.clone();
                    *config = Config {
                        google_calendar_ics_url: keep_url,
                        custom_themes: keep_custom,
                        ..Config::default()
                    };
                    changed = true;
                }
            },
        );
    });

    if changed {
        *config_dirty = true;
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
    let pal = SettingsPalette::of(ui);
    let accent = config.accent_color;
    let accent_col = pal.readable_accent(accent);

    settings_section(ui, "Theme & surface", None, |ui| {
        setting_row(ui, "Appearance", None, |ui| {
            let mut mode = config.theme_mode;
            if segmented_bar(
                ui,
                &[(ThemeMode::Dark, "Dark"), (ThemeMode::Light, "Light")],
                &mut mode,
                accent,
            ) {
                config.apply_theme_mode(mode);
                changed = true;
            }
        });
        setting_row(ui, "Material", None, |ui| {
            changed |= segmented_bar(
                ui,
                &[
                    (BackgroundMaterial::Solid, "Solid"),
                    (BackgroundMaterial::Acrylic, "Acrylic"),
                    (BackgroundMaterial::FrostedGlass, "Frosted"),
                    (BackgroundMaterial::LiquidGlass, "Liquid"),
                    (BackgroundMaterial::Glassmorphism, "Glass"),
                ],
                &mut config.background_material,
                accent,
            );
        });

        let current_preset = config.matching_preset();
        let selected_label = current_preset.map_or_else(
            || "Custom".to_owned(),
            |p| {
                if p.collection == crate::config::ThemeCollection::Liebert {
                    format!("Liebert · {}", p.name)
                } else {
                    p.name.to_owned()
                }
            },
        );
        let selected_accent = current_preset.map_or(config.accent_color, |p| p.accent_color);
        let sel_sw = pal.readable_accent(selected_accent);
        setting_row(
            ui,
            "Preset",
            Some("16 Asset Themes (default: Minimalism Dark) + Liebert legacy collection; auto-syncs widgets & dock"),
            |ui| {
                let mut clicked_preset: Option<&'static str> = None;
                egui::ComboBox::from_id_salt("theme_preset_select")
                    .width(210.0)
                    .selected_text(RichText::new(selected_label).color(sel_sw))
                    .show_ui(ui, |ui| {
                        for col in [
                            crate::config::ThemeCollection::Assets,
                            crate::config::ThemeCollection::Liebert,
                        ] {
                            ui.add_space(SP_1);
                            ui.label(
                                RichText::new(col.label().to_uppercase())
                                    .size(9.5)
                                    .strong()
                                    .color(pal.muted),
                            );
                            for preset in crate::config::THEME_PRESETS
                                .iter()
                                .filter(|p| p.collection == col)
                            {
                                let is_sel = current_preset.is_some_and(|p| p.id == preset.id);
                                let sw = Color32::from_rgb(
                                    preset.accent_color[0],
                                    preset.accent_color[1],
                                    preset.accent_color[2],
                                );
                                let mode_tag = if preset.mode == ThemeMode::Light {
                                    "Light"
                                } else {
                                    "Dark"
                                };
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = SP_2;
                                    let (r, _) =
                                        ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                    ui.painter().circle_filled(r.center(), 4.5, sw);
                                    let display = format!("{} · {mode_tag}", preset.name);
                                    let label = if is_sel {
                                        RichText::new(display).strong().color(pal.text_strong)
                                    } else {
                                        RichText::new(display).color(pal.text)
                                    };
                                    if ui.selectable_label(is_sel, label).clicked() {
                                        clicked_preset = Some(preset.id);
                                    }
                                });
                            }
                            if col == crate::config::ThemeCollection::Assets {
                                ui.separator();
                            }
                        }
                    });
                if let Some(id) = clicked_preset {
                    config.apply_preset(id);
                    changed = true;
                }
            },
        );

        setting_row(ui, "Palette overrides", None, |ui| {
            // Inside right_to_left: emit rightmost group first so screen reads BG [x] Accent [x] Text [x].
            changed |= ui.color_edit_button_srgb(&mut config.text_color).changed();
            ui.label(RichText::new("Text").size(11.0).color(pal.muted));
            ui.add_space(SP_1);
            changed |= ui
                .color_edit_button_srgb(&mut config.accent_color)
                .changed();
            ui.label(RichText::new("Accent").size(11.0).color(pal.muted));
            ui.add_space(SP_1);
            let mut bg_rgb = [config.bg_color[0], config.bg_color[1], config.bg_color[2]];
            if ui.color_edit_button_srgb(&mut bg_rgb).changed() {
                config.bg_color[0] = bg_rgb[0];
                config.bg_color[1] = bg_rgb[1];
                config.bg_color[2] = bg_rgb[2];
                changed = true;
            }
            ui.label(RichText::new("BG").size(11.0).color(pal.muted));
        });

        changed |= setting_slider_row(
            ui,
            &mut config.bg_color[3],
            60..=255,
            None,
            |v| format!("{:.0}%", (f32::from(v) / 255.0) * 100.0),
            "Pill opacity",
            None,
        );

        setting_field_header(
            ui,
            "Custom backdrop card color",
            "Override expanded card, dock, and widget backdrop color & opacity",
            );
        changed |= setting_toggle_row(
            ui,
            &mut config.custom_card_bg_enabled,
            "Use custom backdrop card color",
            None,
            accent,
        );
        if config.custom_card_bg_enabled {
            setting_row(ui, "Card backdrop color", None, |ui| {
                let mut rgb = [
                    config.custom_card_bg_color[0],
                    config.custom_card_bg_color[1],
                    config.custom_card_bg_color[2],
                ];
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    config.custom_card_bg_color[0] = rgb[0];
                    config.custom_card_bg_color[1] = rgb[1];
                    config.custom_card_bg_color[2] = rgb[2];
                    changed = true;
                }
            });
            changed |= setting_slider_row(
                ui,
                &mut config.custom_card_bg_color[3],
                60..=255,
                None,
                |v| format!("{:.0}%", (f32::from(v) / 255.0) * 100.0),
                "Card backdrop opacity",
                None,
            );
        }

        let name_id = ui.make_persistent_id("custom_theme_name_input");
        let mut theme_name = ui.data(|d| d.get_temp::<String>(name_id).unwrap_or_default());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SP_2;
            ui.add(
                egui::TextEdit::singleline(&mut theme_name)
                    .hint_text("Save current palette as custom preset")
                    .desired_width((ui.available_width() - 96.0).max(120.0)),
            );
            if settings_button(ui, "Save preset", false, accent).clicked() {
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
                .fill(pal.subcard_bg)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(SP_3 as i8, SP_2 as i8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SP_2;
                        paint_swatch_row(
                            ui,
                            [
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
                            ],
                        );
                        ui.label(RichText::new(&theme.name).size(12.0).color(pal.text_strong));
                        ui.label(
                            RichText::new(theme.mode.label())
                                .size(10.5)
                                .color(pal.subtle),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                IconKind::Close,
                                Vec2::splat(22.0),
                                11.0,
                                pal.muted,
                                Color32::TRANSPARENT,
                                CornerRadius::same(6),
                            )
                            .on_hover_text("Delete preset")
                            .clicked()
                            {
                                delete_custom = Some(idx);
                            }
                            if settings_button(ui, "Apply", false, accent).clicked() {
                                apply_custom = Some(idx);
                            }
                        });
                    });
                });
        }
        if let Some(idx) = apply_custom {
            config.apply_custom_theme(idx);
            changed = true;
        }
        if let Some(idx) = delete_custom {
            config.custom_themes.remove(idx);
            changed = true;
        }
    });

    ui.add_space(SP_3);

    settings_section(ui, "Typography & slider style", None, |ui| {
        setting_row(
            ui,
            "Text alignment",
            Some("Applies to multi-line text and synced lyrics"),
            |ui| {
                changed |= segmented_bar(
                    ui,
                    &[
                        (TextAlign::Left, TextAlign::Left.label()),
                        (TextAlign::Center, TextAlign::Center.label()),
                        (TextAlign::Right, TextAlign::Right.label()),
                    ],
                    &mut config.text_align,
                    accent,
                );
            },
        );
        setting_row(ui, "Search fonts", None, |ui| {
            ui.add(
                egui::TextEdit::singleline(font_search)
                    .hint_text("Type font family")
                    .desired_width(196.0),
            );
            if !font_search.trim().is_empty() && installed_fonts.is_none() {
                *installed_fonts = Some(platform_light::list_installed_fonts());
            }
        });
        setting_row(ui, "Interface font", None, |ui| {
            let selected_font = if config.font_name.is_empty() {
                "System Default"
            } else {
                config.font_name.as_str()
            };
            let query = font_search.trim().to_ascii_lowercase();
            egui::ComboBox::from_id_salt("device_font_selector")
                .selected_text(selected_font)
                .width(196.0)
                .show_ui(ui, |ui| {
                    let fonts =
                        installed_fonts.get_or_insert_with(platform_light::list_installed_fonts);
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
        });

        setting_field_header(ui, "Media progress bar shape", "");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(SP_2, SP_2);
            for shape in SliderShape::ALL {
                let selected = config.slider_shape == shape;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(82.0, 26.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let fill = if selected {
                    accent_col
                } else if resp.hovered() {
                    pal.widget_hovered
                } else {
                    pal.subcard_bg
                };
                let fg = if selected {
                    pal.contrast_on(accent_col)
                } else {
                    pal.muted
                };
                ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                let preview = Rect::from_center_size(
                    Pos2::new(rect.left() + 14.0, rect.center().y),
                    Vec2::splat(13.0),
                );
                paint_slider_shape(ui.painter(), preview, shape, fg);
                ui.painter().text(
                    Pos2::new(rect.left() + 26.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    shape.label(),
                    FontId::proportional(10.5),
                    fg,
                );
                if resp.clicked() && !selected {
                    config.slider_shape = shape;
                    changed = true;
                }
            }
        });
    });

    if changed {
        *config_dirty = true;
    }
}

fn render_pill_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let mut changed = false;
    let pal = SettingsPalette::of(ui);
    let accent = config.accent_color;
    let control_w = (ui.available_width() * 0.40).clamp(124.0, 196.0);

    settings_section(ui, "Placement & idle geometry", None, |ui| {
        setting_row(
            ui,
            "Island placement",
            Some("Flush with top edge or floating below"),
            |ui| {
                changed |= segmented_bar(
                    ui,
                    &[(true, "Top Notch"), (false, "Floating")],
                    &mut config.notch_dock_mode,
                    accent,
                );
            },
        );
        ui.add_enabled_ui(!config.notch_dock_mode, |ui| {
            changed |= setting_slider_row(
                ui,
                &mut config.top_offset_px,
                0.0..=60.0,
                None,
                |v| format!("{v:.0} px"),
                "Top margin",
                None,
            );
        });
        changed |= setting_slider_row(
            ui,
            &mut config.scale,
            0.75..=1.5,
            None,
            |v| format!("{v:.2}x"),
            "UI scale",
            None,
        );
        changed |= setting_toggle_row(
            ui,
            &mut config.auto_width,
            "Automatic pill width",
            Some("Adapts idle width to lyric line length"),
            accent,
        );
        changed |= setting_slider_row(
            ui,
            &mut config.idle_width,
            110.0..=240.0,
            None,
            |v| format!("{v:.0} px"),
            "Idle width",
            None,
        );
        changed |= setting_slider_row(
            ui,
            &mut config.corner_radius,
            8..=28,
            None,
            |v| format!("{v} px"),
            "Corner radius",
            None,
        );
    });

    ui.add_space(SP_3);

    settings_section(ui, "Idle pill & clock", None, |ui| {
        setting_row(ui, "Idle pill mode", None, |ui| {
            egui::ComboBox::from_id_salt("idle_display_mode")
                .width(control_w)
                .selected_text(config.idle_display.label())
                .show_ui(ui, |ui| {
                    for mode in IdleDisplayMode::ALL {
                        if ui
                            .selectable_value(&mut config.idle_display, mode, mode.label())
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });
        });
        if config.idle_display == IdleDisplayMode::System {
            changed |= setting_toggle_row(
                ui,
                &mut config.system_pill_show_fps_in_games,
                "Show live FPS & frametime in games",
                Some("Switches System idle pill to FPS, AVG, Min/Max and ms when gaming"),
                accent,
            );
        }
        setting_field_header(
            ui,
            "Pill Mic & Camera Indicators",
            "Show floating circular Mic & Camera badges next to the pill when active",
        );
        changed |= setting_toggle_row(
            ui,
            &mut config.pill_show_privacy_indicators,
            "Show floating Mic & Camera indicators",
            Some("Floating circular indicators when microphone or camera is in use"),
            accent,
        );
        if config.idle_display == IdleDisplayMode::Custom {
            setting_field_header(
                ui,
                "Custom pill modules",
                "Pick & reorder simplified widgets shown in idle pill mode",
            );
            let mut move_left: Option<usize> = None;
            let mut move_right: Option<usize> = None;
            let mut remove_idx: Option<usize> = None;
            if config.idle_custom_modules.is_empty() {
                setting_overview(ui, "No modules selected — showing Custom Text fallback.");
            } else {
                let chip_area_w = ui.available_width().max(180.0);
                let len = config.idle_custom_modules.len();
                egui::Frame::NONE
                    .fill(pal.subcard_bg)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width((chip_area_w - 16.0).max(140.0));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                            for (idx, &module) in config.idle_custom_modules.iter().enumerate() {
                                egui::Frame::NONE
                                    .fill(pal.tint(22))
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(egui::Margin::symmetric(8, 4))
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        ui.label(
                                            RichText::new(module.label())
                                                .size(11.0)
                                                .strong()
                                                .color(pal.text_strong),
                                        );
                                        if idx > 0
                                            && ui.small_button("◀").on_hover_text("Move left").clicked()
                                        {
                                            move_left = Some(idx);
                                        }
                                        if idx + 1 < len
                                            && ui
                                                .small_button("▶")
                                                .on_hover_text("Move right")
                                                .clicked()
                                        {
                                            move_right = Some(idx);
                                        }
                                        if ui
                                            .small_button("×")
                                            .on_hover_text("Remove module")
                                            .clicked()
                                        {
                                            remove_idx = Some(idx);
                                        }
                                    });
                            }
                        });
                    });
            }
            if let Some(i) = move_left
                && i > 0
            {
                config.idle_custom_modules.swap(i, i - 1);
                changed = true;
            }
            if let Some(i) = move_right
                && i + 1 < config.idle_custom_modules.len()
            {
                config.idle_custom_modules.swap(i, i + 1);
                changed = true;
            }
            if let Some(i) = remove_idx {
                config.idle_custom_modules.remove(i);
                changed = true;
            }
            ui.add_space(SP_1);
            let avail_w = ui.available_width().max(180.0);
            let cols = ((avail_w + SP_1) / 118.0).floor().clamp(2.0, 4.0) as usize;
            let cell_w = ((avail_w - SP_1 * (cols.saturating_sub(1) as f32)) / cols as f32).max(88.0);
            egui::Grid::new("idle_custom_module_picker")
                .num_columns(cols)
                .spacing(Vec2::new(SP_1, SP_1))
                .show(ui, |ui| {
                    for (i, &module) in IdlePillModule::ALL.iter().enumerate() {
                        let active = config.idle_custom_modules.contains(&module);
                        let lbl = if active {
                            format!("✓ {}", module.label())
                        } else {
                            format!("+ {}", module.label())
                        };
                        let accent_col = pal.readable_accent(accent);
                        let fill = if active {
                            accent_col
                        } else {
                            pal.widget_inactive
                        };
                        let fg = if active {
                            pal.contrast_on(accent_col)
                        } else {
                            pal.text
                        };
                        if ui
                            .add_sized(
                                [cell_w, 26.0],
                                egui::Button::new(RichText::new(lbl).size(11.0).color(fg))
                                    .fill(fill)
                                    .corner_radius(CornerRadius::same(7)),
                            )
                            .clicked()
                        {
                            if let Some(pos) =
                                config.idle_custom_modules.iter().position(|m| *m == module)
                            {
                                config.idle_custom_modules.remove(pos);
                            } else {
                                config.idle_custom_modules.push(module);
                            }
                            changed = true;
                        }
                        if (i + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
            if config
                .idle_custom_modules
                .contains(&IdlePillModule::CustomText)
                || config.idle_custom_modules.is_empty()
            {
                ui.add_space(SP_1);
                setting_row(
                    ui,
                    "Custom pill icon",
                    Some("Icon shown for Custom Text module"),
                    |ui| {
                        egui::ComboBox::from_id_salt("idle_custom_icon")
                            .width(control_w)
                            .selected_text(config.idle_custom_icon.label())
                            .show_ui(ui, |ui| {
                                for icon in IdlePillIcon::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut config.idle_custom_icon,
                                            icon,
                                            icon.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    },
                );
                setting_row(
                    ui,
                    "Custom pill label",
                    Some("Text shown for Custom Text module"),
                    |ui| {
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut config.idle_custom_text)
                                    .hint_text("Liebert")
                                    .desired_width(control_w),
                            )
                            .changed();
                    },
                );
            }
        }
        changed |= setting_toggle_row(
            ui,
            &mut config.show_idle_mascot,
            "Show mascot companion",
            Some("Eyes track cursor and tilt during media playback"),
            accent,
        );
        changed |= setting_slider_row(
            ui,
            &mut config.idle_mascot_gap,
            0.0..=24.0,
            Some(1.0),
            |v| format!("{v:.0}px"),
            "Mascot spacing",
            Some("Gap between mascot and clock/label"),
        );
        changed |= setting_toggle_row(
            ui,
            &mut config.swap_pill_mascot_cover,
            "Swap mascot and album art position",
            None,
            accent,
        );

        let selected_tz_label = COMMON_TIMEZONES
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(config.clock_timezone.trim()))
            .map(|(_, label)| (*label).to_owned())
            .unwrap_or_else(|| config.clock_timezone.clone());
        setting_row(ui, "Timezone preset", None, |ui| {
            egui::ComboBox::from_id_salt("clock_tz_preset")
                .width(196.0)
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
        });

        let valid_tz = is_valid_timezone(&config.clock_timezone);
        let (preview, tz_label) = format_clock(
            chrono::Utc::now(),
            &config.clock_timezone,
            config.clock_24h,
            config.clock_show_seconds,
        );
        let tz_status = if valid_tz {
            format!("{preview} ({tz_label})")
        } else {
            "Invalid timezone (using Local)".to_owned()
        };
        setting_row(ui, "IANA zone override", Some(&tz_status), |ui| {
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut config.clock_timezone)
                        .hint_text("Local or Asia/Jakarta")
                        .desired_width(148.0),
                )
                .changed();
        });
        changed |= setting_toggle_row(ui, &mut config.clock_24h, "24-hour clock", None, accent);
        changed |= setting_toggle_row(
            ui,
            &mut config.clock_show_seconds,
            "Show seconds",
            None,
            accent,
        );
    });

    if changed {
        *config_dirty = true;
    }
}

fn render_expanded_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let mut changed = false;
    let accent = config.accent_color;

    settings_section(ui, "Expanded panel & home tabs", None, |ui| {
        changed |= setting_slider_row(
            ui,
            &mut config.expanded_width,
            320.0..=520.0,
            None,
            |v| format!("{v:.0} px"),
            "Expanded width",
            Some("Width of the expanded Dynamic Island panel"),
        );
        changed |= setting_toggle_row(ui, &mut config.show_todo, "Tasks tab", None, accent);
        changed |= setting_toggle_row(ui, &mut config.show_calendar, "Calendar tab", None, accent);
        changed |= setting_toggle_row(ui, &mut config.show_pomodoro, "Timer tab", None, accent);
        changed |= setting_toggle_row(
            ui,
            &mut config.show_game_guide,
            "Game Guide tab",
            Some("Genshin Impact interactive map & Valorant lineup search"),
            accent,
        );
    });

    ui.add_space(SP_3);

    settings_section(ui, "Pomodoro intervals", None, |ui| {
        ui.add_enabled_ui(config.show_pomodoro, |ui| {
            changed |= setting_slider_row(
                ui,
                &mut config.pomodoro_focus_mins,
                1..=120,
                None,
                |v| format!("{v} min"),
                "Focus duration",
                None,
            );
            changed |= setting_slider_row(
                ui,
                &mut config.pomodoro_short_break_mins,
                1..=60,
                None,
                |v| format!("{v} min"),
                "Short break",
                None,
            );
            changed |= setting_slider_row(
                ui,
                &mut config.pomodoro_long_break_mins,
                1..=90,
                None,
                |v| format!("{v} min"),
                "Long break",
                None,
            );
        });
    });

    if changed {
        *config_dirty = true;
    }
}

fn paint_lyric_layout_preview(
    painter: &egui::Painter,
    rect: Rect,
    layout: LyricLayout,
    accent: Color32,
    fg: Color32,
    muted: Color32,
) {
    let r = rect.shrink2(Vec2::new(6.0, 5.0));
    let art_cr = CornerRadius::same(3);
    let line_cr = CornerRadius::same(1);
    let lines = |area: Rect, centered: bool| {
        let count = 3;
        let step = area.height() / count as f32;
        for i in 0..count {
            let frac = match i {
                0 => 0.72,
                1 => 0.96,
                _ => 0.62,
            };
            let w = (area.width() * frac).max(8.0);
            let x = if centered {
                area.center().x - w * 0.5
            } else {
                area.left()
            };
            let y = area.top() + i as f32 * step + step * 0.28;
            let h = if i == 1 { 3.2 } else { 2.2 };
            let col = if i == 1 { fg } else { muted };
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h)),
                line_cr,
                col,
            );
        }
    };
    match layout {
        LyricLayout::Default => {
            let art = Rect::from_min_size(
                r.min,
                Vec2::splat((r.height() * 0.62).min(r.width() * 0.34)),
            );
            painter.rect_filled(art, art_cr, accent);
            let bar = Rect::from_min_size(
                Pos2::new(r.left(), art.bottom() + 4.0),
                Vec2::new(r.width() * 0.40, 2.5),
            );
            painter.rect_filled(bar, line_cr, fg);
            lines(
                Rect::from_min_max(Pos2::new(r.left() + r.width() * 0.48, r.top()), r.max),
                false,
            );
        }
        LyricLayout::Mirrored => {
            lines(
                Rect::from_min_max(r.min, Pos2::new(r.left() + r.width() * 0.52, r.bottom())),
                false,
            );
            let art_sz = (r.height() * 0.62).min(r.width() * 0.34);
            let art =
                Rect::from_min_size(Pos2::new(r.right() - art_sz, r.top()), Vec2::splat(art_sz));
            painter.rect_filled(art, art_cr, accent);
            let bar = Rect::from_min_size(
                Pos2::new(r.left() + r.width() * 0.60, art.bottom() + 4.0),
                Vec2::new(r.width() * 0.40, 2.5),
            );
            painter.rect_filled(bar, line_cr, fg);
        }
        LyricLayout::StackedHero => {
            let art = Rect::from_min_size(r.min, Vec2::splat(10.0));
            painter.rect_filled(art, art_cr, accent);
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(art.right() + 4.0, r.top() + 3.0),
                    Vec2::new(r.width() - 16.0, 3.0),
                ),
                line_cr,
                fg,
            );
            lines(
                Rect::from_min_max(Pos2::new(r.left(), art.bottom() + 4.0), r.max),
                false,
            );
        }
        LyricLayout::CenteredStage => {
            let art =
                Rect::from_center_size(Pos2::new(r.center().x, r.top() + 5.0), Vec2::splat(9.0));
            painter.rect_filled(art, art_cr, accent);
            lines(
                Rect::from_min_max(
                    Pos2::new(r.left() + 4.0, art.bottom() + 2.0),
                    Pos2::new(r.right() - 4.0, r.bottom() - 4.0),
                ),
                true,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(r.left() + 8.0, r.bottom() - 2.0),
                    Vec2::new(r.width() - 16.0, 2.0),
                ),
                line_cr,
                accent,
            );
        }
        LyricLayout::CinemaWide => {
            let art_w = r.width() * 0.30;
            let art = Rect::from_min_size(r.min, Vec2::new(art_w, r.height() - 5.0));
            painter.rect_filled(art, art_cr, accent);
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 2.5), Vec2::new(art_w, 2.2)),
                line_cr,
                fg,
            );
            lines(
                Rect::from_min_max(Pos2::new(r.left() + r.width() * 0.36, r.top()), r.max),
                false,
            );
        }
        LyricLayout::MinimalFocus => {
            painter.rect_filled(
                Rect::from_min_size(r.min, Vec2::new(r.width() * 0.55, 2.4)),
                line_cr,
                accent,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(r.left(), r.top() + 4.5),
                    Vec2::new(r.width(), 2.0),
                ),
                line_cr,
                muted,
            );
            lines(
                Rect::from_min_max(Pos2::new(r.left(), r.top() + 9.0), r.max),
                false,
            );
        }
        LyricLayout::VinylDeck => {
            let rad = ((r.height() * 0.48).min(r.width() * 0.22)).max(4.0);
            let c = Pos2::new(r.left() + rad + 2.0, r.top() + rad);
            painter.circle_filled(c, rad, accent);
            painter.circle_filled(c, rad * 0.32, muted);
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(r.left(), c.y + rad + 3.0),
                    Vec2::new(rad * 2.2, 2.5),
                ),
                line_cr,
                fg,
            );
            lines(
                Rect::from_min_max(Pos2::new(r.left() + r.width() * 0.48, r.top()), r.max),
                false,
            );
        }
        LyricLayout::CompactCard => {
            let pill = Rect::from_min_size(r.min, Vec2::new(r.width() * 0.42, 10.0));
            painter.rect_filled(pill, art_cr, muted);
            painter.rect_filled(
                Rect::from_min_size(pill.min + Vec2::splat(2.0), Vec2::splat(6.0)),
                art_cr,
                accent,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(r.left(), pill.bottom() + 4.0),
                    Vec2::new(r.width() * 0.42, r.height() - 14.0),
                ),
                art_cr,
                muted,
            );
            lines(
                Rect::from_min_max(Pos2::new(r.left() + r.width() * 0.48, r.top()), r.max),
                false,
            );
        }
    }
}

fn render_dock_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let mut changed = false;
    let accent = config.accent_color;
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let control_w = (ui.available_width() * 0.40).clamp(124.0, 196.0);

    settings_section(
        ui,
        "Desktop Dock",
        Some((
            if config.dock_enabled { "Enabled" } else { "Off" },
            pal.muted,
        )),
        |ui| {
            changed |= setting_toggle_row(
                ui,
                &mut config.dock_enabled,
                "Enable macOS-style app dock",
                Some(
                    "Bottom dock with real app icons, hover window previews, right-click actions, and All Apps launcher",
                ),
                accent,
            );
            ui.add_enabled_ui(config.dock_enabled, |ui| {
                setting_row(
                    ui,
                    "Dock theme",
                    Some("Visual material & color palette for the dock"),
                    |ui| {
                        egui::ComboBox::from_id_salt("dock_theme_combo")
                            .width(control_w)
                            .selected_text(config.dock_theme.label())
                            .show_ui(ui, |ui| {
                                for theme in DockTheme::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut config.dock_theme,
                                            theme,
                                            theme.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    },
                );
                setting_field_header(
                    ui,
                    "Dock layout style (21 options)",
                    "Structural dock layout, framing, and active indicator style",
                    );
                setting_row_new(
                    ui,
                    "Layout structure",
                    Some("Default: Minimalism Dark (matches assets/theme/Dock_Window_Preview)"),
                    accent,
                    |ui| {
                        egui::ComboBox::from_id_salt("dock_layout_style_combo")
                            .width(control_w)
                            .selected_text(config.dock_layout_style.label())
                            .show_ui(ui, |ui| {
                                for style in DockLayoutStyle::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut config.dock_layout_style,
                                            style,
                                            style.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    },
                );
                setting_row(
                    ui,
                    "Dock appearance mode",
                    Some("Override Dark or Light mode independently from the Island"),
                    |ui| {
                        changed |= segmented_bar(
                            ui,
                            &[
                                (DockColorMode::Auto, DockColorMode::Auto.label()),
                                (DockColorMode::Dark, DockColorMode::Dark.label()),
                                (DockColorMode::Light, DockColorMode::Light.label()),
                            ],
                            &mut config.dock_color_mode,
                            accent,
                        );
                    },
                );
                setting_field_header(
                    ui,
                    "Dock position & edge margin",
                    "Anchor the dock to Bottom, Left, or Right with custom edge offset",
                    );
                setting_row(
                    ui,
                    "Dock position",
                    None,
                    |ui| {
                        changed |= segmented_bar(
                            ui,
                            &[
                                (DockPosition::Bottom, DockPosition::Bottom.label()),
                                (DockPosition::Left, DockPosition::Left.label()),
                                (DockPosition::Right, DockPosition::Right.label()),
                            ],
                            &mut config.dock_position,
                            accent,
                        );
                    },
                );
                let margin_lbl = if config.dock_position == DockPosition::Bottom {
                    "Bottom margin (Y)"
                } else {
                    "Side margin (X)"
                };
                changed |= setting_slider_row(
                    ui,
                    &mut config.dock_edge_margin,
                    0.0..=64.0,
                    Some(1.0),
                    |v| format!("{v:.0} px"),
                    margin_lbl,
                    Some("Distance from screen edge (Y for Bottom, X for Left/Right)"),
                );
                setting_row(
                    ui,
                    "Dock color source",
                    Some("Tint the dock & popups from Settings, Desktop Wallpaper, or Media Player"),
                    |ui| {
                        egui::ComboBox::from_id_salt("dock_color_source")
                            .width(control_w)
                            .selected_text(config.dock_color_source.label())
                            .show_ui(ui, |ui| {
                                for src in crate::config::WidgetColorSource::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut config.dock_color_source,
                                            src,
                                            src.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    },
                );
                changed |= setting_toggle_row(
                    ui,
                    &mut config.dock_blur_enabled,
                    "Dock frosted blur",
                    Some("Translucent glass backdrop on dock & popups"),
                    accent,
                );
                if config.dock_blur_enabled {
                    changed |= setting_slider_row(
                        ui,
                        &mut config.dock_blur_strength,
                        0.0..=1.0,
                        Some(0.05),
                        |v| format!("{:.0}%", v * 100.0),
                        "Blur intensity",
                        None,
                    );
                }
                changed |= setting_toggle_row(
                    ui,
                    &mut config.dock_animation_enabled,
                    "Hover magnification animation",
                    Some("Smooth macOS-style parabolic zoom when hovering icons"),
                    accent,
                );
                if config.dock_animation_enabled {
                    changed |= setting_slider_row(
                        ui,
                        &mut config.dock_magnification,
                        1.0..=1.5,
                        Some(0.02),
                        |v| format!("{v:.2}x"),
                        "Magnification scale",
                        None,
                    );
                }
                changed |= setting_toggle_row(
                    ui,
                    &mut config.dock_show_previews,
                    "Hover window previews",
                    Some("Show open window previews & quick close when hovering an app"),
                    accent,
                );
                changed |= setting_toggle_row(
                    ui,
                    &mut config.dock_auto_hide,
                    "Auto-hide dock",
                    Some("Hide dock until cursor moves to the bottom edge"),
                    accent,
                );
                if config.dock_auto_hide {
                    changed |= setting_slider_row(
                        ui,
                        &mut config.dock_auto_hide_delay_ms,
                        0..=3000,
                        Some(50.0),
                        |v| format!("{v} ms"),
                        "Auto-hide delay",
                        Some("Delay before dock slides down after pointer leaves"),
                    );
                }
                changed |= setting_toggle_row(
                    ui,
                    &mut config.dock_show_tray,
                    "Show open tray on dock",
                    Some("Display live Wi-Fi, Bluetooth & audio tray icons on the dock"),
                    accent,
                );
                setting_field_header(
                    ui,
                    "Dock Media Widget",
                    "Show album cover, playback controls & progress bar inside the dock",
                    );
                changed |= setting_toggle_row(
                    ui,
                    &mut config.dock_show_media,
                    "Show media bar on dock",
                    Some("Compact media player wing with cover art and playback controls"),
                    accent,
                );
            });
        },
    );

    ui.add_space(SP_3);

    ui.add_enabled_ui(config.dock_enabled, |ui| {
        settings_section(ui, "Sizing, spacing & launcher", None, |ui| {
            changed |= setting_slider_row(
                ui,
                &mut config.dock_icon_size,
                26.0..=52.0,
                Some(2.0),
                |v| format!("{v:.0} px"),
                "Icon size",
                None,
            );
            changed |= setting_slider_row(
                ui,
                &mut config.dock_corner_radius,
                6.0..=28.0,
                Some(1.0),
                |v| format!("{v:.0} px"),
                "Dock rounded radius",
                Some("Corner roundness of the dock capsule"),
            );
            changed |= setting_slider_row(
                ui,
                &mut config.dock_padding,
                6.0..=24.0,
                Some(1.0),
                |v| format!("{v:.0} px"),
                "Dock padding",
                Some("Inner horizontal padding around dock edges"),
            );
            changed |= setting_slider_row(
                ui,
                &mut config.dock_item_margin,
                2.0..=18.0,
                Some(1.0),
                |v| format!("{v:.0} px"),
                "App margin / gap",
                Some("Spacing between dock application icons"),
            );
            setting_row(
                ui,
                "All Apps button icon",
                Some("Choose default grid, OS emblem, or custom launcher icon"),
                |ui| {
                    egui::ComboBox::from_id_salt("dock_launcher_icon")
                        .width(control_w)
                        .selected_text(config.dock_launcher_icon.label())
                        .show_ui(ui, |ui| {
                            for icon in DockLauncherIcon::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.dock_launcher_icon,
                                        icon,
                                        icon.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            setting_row(
                ui,
                "All Apps modal position",
                Some("Above dock, center screen, or 10 custom screen positions"),
                |ui| {
                    egui::ComboBox::from_id_salt("dock_popup_position")
                        .width(control_w)
                        .selected_text(config.dock_popup_position.label())
                        .show_ui(ui, |ui| {
                            for pos in DockPopupPosition::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.dock_popup_position,
                                        pos,
                                        pos.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            setting_row(
                ui,
                "All Apps grouping",
                Some("Group apps by function or alphabetically A - Z"),
                |ui| {
                    changed |= segmented_bar(
                        ui,
                        &[
                            (DockAllAppsGrouping::ByCategory, "By Function"),
                            (DockAllAppsGrouping::Alphabetical, "A - Z"),
                        ],
                        &mut config.dock_all_apps_grouping,
                        accent,
                    );
                },
            );
            setting_row_new(
                ui,
                "All Apps modal layout",
                Some("Default: Bento (Minimalism Dark 2-col cards matching assets/theme/application_launcher)"),
                accent,
                |ui| {
                    changed |= segmented_bar(
                        ui,
                        &[
                            (DockAllAppsLayout::GroupedGrid, "Grid"),
                            (DockAllAppsLayout::GroupedList, "List"),
                            (DockAllAppsLayout::CompactGrid, "Compact"),
                            (DockAllAppsLayout::MinimalBento, "Bento"),
                        ],
                        &mut config.dock_all_apps_layout,
                        accent,
                    );
                },
            );
        });

        ui.add_space(SP_3);

        settings_section(ui, "Pinned applications", None, |ui| {
            #[cfg(windows)]
            {
                changed |= setting_toggle_row(
                    ui,
                    &mut config.dock_sync_windows_taskbar,
                    "Sync Windows Taskbar pinned apps",
                    Some("Automatically import apps pinned to the Windows Taskbar"),
                    accent,
                );
                setting_row(
                    ui,
                    "Import from Windows Taskbar",
                    Some("Merge current Windows Taskbar pinned shortcuts now"),
                    |ui| {
                        if settings_button(ui, "Import now", false, accent).clicked() {
                            for pin in discover_windows_taskbar_pinned_apps() {
                                let exists = config.dock_pinned_apps.iter().any(|p| {
                                    p.name.eq_ignore_ascii_case(&pin.name)
                                        || (!p.wm_class.is_empty()
                                            && p.wm_class.eq_ignore_ascii_case(&pin.wm_class))
                                });
                                if !exists {
                                    config.dock_pinned_apps.push(pin);
                                    changed = true;
                                }
                            }
                        }
                    },
                );
            }
            #[cfg(not(windows))]
            {
                let _ = discover_windows_taskbar_pinned_apps;
            }

            if config.dock_pinned_apps.is_empty() {
                setting_overview(
                    ui,
                    "No pinned apps yet. Right-click any dock icon or open All Apps to pin.",
                );
            } else {
                setting_field_header(
                    ui,
                    "Pinned dock apps",
                    "Click × to unpin, or right-click icons directly on the dock",
                    );
                let mut remove_pin: Option<usize> = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for (idx, app) in config.dock_pinned_apps.iter().enumerate() {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("{}  ×", app.name))
                                        .size(10.5)
                                        .color(pal.contrast_on(accent_col)),
                                )
                                .fill(accent_col)
                                .corner_radius(CornerRadius::same(10)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            remove_pin = Some(idx);
                        }
                    }
                });
                if let Some(idx) = remove_pin {
                    config.dock_pinned_apps.remove(idx);
                    changed = true;
                }
            }
        });
    });

    if changed {
        *config_dirty = true;
    }
}

fn render_widgets_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let mut changed = false;
    let accent = config.accent_color;
    let pal = SettingsPalette::of(ui);
    let control_w = (ui.available_width() * 0.40).clamp(124.0, 196.0);

    settings_section(
        ui,
        "Widget Theme, Blur & Surface",
        Some((
            if config.any_desktop_widget_enabled() {
                "Active"
            } else {
                "Off"
            },
            pal.muted,
        )),
        |ui| {
            setting_row(
                ui,
                "Widget theme",
                Some("Applies across Clock, Date, Visualizer, Calendar, and Controls widgets"),
                |ui| {
                    egui::ComboBox::from_id_salt("widget_theme_combo")
                        .width(control_w)
                        .selected_text(config.widget_theme.label())
                        .show_ui(ui, |ui| {
                            for theme in WidgetTheme::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.widget_theme,
                                        theme,
                                        theme.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );
            setting_row(
                ui,
                "Widget color source",
                Some("Derive widget accent & background from Settings, Desktop Wallpaper, or Media Player"),
                |ui| {
                    egui::ComboBox::from_id_salt("widget_color_source_combo")
                        .width(control_w)
                        .selected_text(config.widget_color_source.label())
                        .show_ui(ui, |ui| {
                            for src in crate::config::WidgetColorSource::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.widget_color_source,
                                        src,
                                        src.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            changed |= setting_toggle_row(
                ui,
                &mut config.widget_blur_enabled,
                "Widget frosted blur",
                Some("Translucent frosted glass surface for all desktop widgets"),
                accent,
            );
            if config.widget_blur_enabled {
                changed |= setting_slider_row(
                    ui,
                    &mut config.widget_blur_strength,
                    0.0..=1.0,
                    Some(0.05),
                    |v| format!("{:.0}%", v * 100.0),
                    "Blur intensity",
                    None,
                );
            }
            changed |= setting_toggle_row(
                ui,
                &mut config.widget_remove_border,
                "Remove widget border",
                Some("Clean borderless cards without outline strokes"),
                accent,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.desktop_clock_show_background,
                "Show widget backdrop card",
                Some("Disable for floating typography directly over wallpaper"),
                accent,
            );
            changed |= widget_custom_bg_controls(
                ui,
                &mut config.widget_clock_custom_bg_enabled,
                &mut config.widget_clock_custom_bg_color,
                "Custom Clock background color",
                accent,
            );
            changed |= setting_slider_row(
                ui,
                &mut config.desktop_clock_scale,
                0.7..=1.8,
                Some(0.05),
                |v| format!("{v:.2}x"),
                "Widget scale",
                None,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.widget_stack_horizontal,
                "Arrange widgets horizontally",
                Some("Place enabled widgets side-by-side instead of stacked"),
                accent,
            );
            changed |= setting_slider_row(
                ui,
                &mut config.widget_gap,
                4.0..=24.0,
                Some(1.0),
                |v| format!("{v:.0} px"),
                "Widget spacing",
                None,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.desktop_clock_locked,
                "Lock widget position",
                Some("Prevents accidental drag & drop on desktop"),
                accent,
            );
            setting_row(
                ui,
                "Widget coordinates",
                Some(&format!(
                    "X: {:.0} px · Y: {:.0} px (drag widgets directly on desktop)",
                    config.desktop_clock_x, config.desktop_clock_y
                )),
                |ui| {
                    if settings_button(ui, "Reset position", false, accent).clicked() {
                        config.desktop_clock_x = 48.0;
                        config.desktop_clock_y = 64.0;
                        config.widget_visualizer_x = 48.0;
                        config.widget_visualizer_y = 176.0;
                        config.widget_calendar_x = 48.0;
                        config.widget_calendar_y = 286.0;
                        config.widget_controls_x = 320.0;
                        config.widget_controls_y = 64.0;
                        config.widget_lyric_x = 320.0;
                        config.widget_lyric_y = 234.0;
                        let _ = config.save();
                        changed = true;
                    }
                },
            );
        },
    );

    ui.add_space(SP_3);

    settings_section(ui, "Clock & Date Widget", None, |ui| {
        changed |= setting_toggle_row(
            ui,
            &mut config.desktop_clock_enabled,
            "Show Clock & Date widget",
            Some("Floating clock & stylized date widget (Windows & Linux)"),
            accent,
        );
        ui.add_enabled_ui(config.desktop_clock_enabled, |ui| {
            setting_row(
                ui,
                "Clock & Date layout",
                Some("8 layouts including Date Focus, Glass Banner, and Vertical Badge"),
                |ui| {
                    egui::ComboBox::from_id_salt("desktop_clock_layout")
                        .width(control_w)
                        .selected_text(config.desktop_clock_layout.label())
                        .show_ui(ui, |ui| {
                            for layout in DesktopClockLayout::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.desktop_clock_layout,
                                        layout,
                                        layout.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            setting_row(
                ui,
                "Date style",
                Some("Format and presentation of the date readout"),
                |ui| {
                    egui::ComboBox::from_id_salt("widget_date_style")
                        .width(control_w)
                        .selected_text(config.desktop_clock_date_style.label())
                        .show_ui(ui, |ui| {
                            for style in WidgetDateStyle::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.desktop_clock_date_style,
                                        style,
                                        style.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            changed |= setting_toggle_row(
                ui,
                &mut config.desktop_clock_show_date,
                "Show date & timezone",
                None,
                accent,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.desktop_clock_show_seconds,
                "Show seconds",
                None,
                accent,
            );
            setting_field_header(
                ui,
                "Custom subtitle below date",
                "Add custom text, font, and color underneath the clock date",
                );
            setting_row(ui, "Custom text", None, |ui| {
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut config.desktop_clock_custom_text)
                            .hint_text("e.g. Stay focused")
                            .desired_width(control_w),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
            setting_row(
                ui,
                "Subtitle font",
                Some("System font name, Proportional, or Monospace"),
                |ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut config.desktop_clock_custom_font)
                                .hint_text("Proportional / Monospace / Inter")
                                .desired_width(control_w),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                },
            );
            setting_row(ui, "Subtitle color", None, |ui| {
                let mut rgb = config.desktop_clock_custom_color;
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    config.desktop_clock_custom_color = rgb;
                    changed = true;
                }
            });
        });
    });

    ui.add_space(SP_3);

    settings_section(ui, "Visualizer Widget", None, |ui| {
        changed |= setting_toggle_row(
            ui,
            &mut config.widget_visualizer_enabled,
            "Show Audio Visualizer widget",
            Some("Animated spectrum & waveform widget on desktop"),
            accent,
        );
        ui.add_enabled_ui(config.widget_visualizer_enabled, |ui| {
            setting_row(
                ui,
                "Visualizer layout",
                Some("Classic Bars, Mirror Wave, Orbital Pulse, Minimal Pill, Aurora Wave, or Ring Cover"),
                |ui| {
                    egui::ComboBox::from_id_salt("widget_visualizer_layout")
                        .width(control_w)
                        .selected_text(config.widget_visualizer_layout.label())
                        .show_ui(ui, |ui| {
                            for layout in WidgetVisualizerLayout::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.widget_visualizer_layout,
                                        layout,
                                        layout.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            setting_field_header(
                ui,
                "Visualizer size",
                "Independent scale for the Visualizer widget",
            );
            changed |= setting_slider_row(
                ui,
                &mut config.widget_visualizer_scale,
                0.65..=1.8,
                Some(0.05),
                |v| format!("{:.0}%", v * 100.0),
                "Scale",
                None,
            );
            setting_field_header(
                ui,
                "Visualizer background",
                "Toggle card backdrop for the Visualizer widget",
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.widget_visualizer_show_background,
                "Show Visualizer background",
                None,
                accent,
            );
            changed |= widget_custom_bg_controls(
                ui,
                &mut config.widget_visualizer_custom_bg_enabled,
                &mut config.widget_visualizer_custom_bg_color,
                "Custom Visualizer background color",
                accent,
            );
        });
    });

    ui.add_space(SP_3);

    settings_section(ui, "Calendar Widget", None, |ui| {
        changed |= setting_toggle_row(
            ui,
            &mut config.widget_calendar_enabled,
            "Show Calendar widget",
            Some("Month grid, today split, week strip, or compact agenda"),
            accent,
        );
        ui.add_enabled_ui(config.widget_calendar_enabled, |ui| {
            setting_row(
                ui,
                "Calendar layout",
                None,
                |ui| {
                    egui::ComboBox::from_id_salt("widget_calendar_layout")
                        .width(control_w)
                        .selected_text(config.widget_calendar_layout.label())
                        .show_ui(ui, |ui| {
                            for layout in WidgetCalendarLayout::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.widget_calendar_layout,
                                        layout,
                                        layout.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            changed |= setting_toggle_row(
                ui,
                &mut config.widget_calendar_show_all_dates,
                "Show all dates in full calendar",
                Some("Include adjacent month dates in the 6x7 calendar grid"),
                accent,
            );
            setting_field_header(
                ui,
                "Calendar size",
                "Independent scale for the Calendar widget",
            );
            changed |= setting_slider_row(
                ui,
                &mut config.widget_calendar_scale,
                0.65..=1.8,
                Some(0.05),
                |v| format!("{:.0}%", v * 100.0),
                "Scale",
                None,
            );
            setting_field_header(
                ui,
                "Calendar background",
                "Toggle card backdrop for the Calendar widget",
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.widget_calendar_show_background,
                "Show Calendar background",
                None,
                accent,
            );
            changed |= widget_custom_bg_controls(
                ui,
                &mut config.widget_calendar_custom_bg_enabled,
                &mut config.widget_calendar_custom_bg_color,
                "Custom Calendar background color",
                accent,
            );
        });
    });

    ui.add_space(SP_3);

    settings_section(ui, "Lyric Widget", None, |ui| {
        changed |= setting_toggle_row(
            ui,
            &mut config.widget_lyric_enabled,
            "Show Lyric widget",
            Some("Floating synced lyrics & now-playing progress widget on desktop"),
            accent,
        );
        ui.add_enabled_ui(config.widget_lyric_enabled, |ui| {
            setting_row(
                ui,
                "Lyric layout",
                Some("Karaoke Stage, Dual Line, Compact Line, Minimal Bar, or Word by Word (Pop)"),
                |ui| {
                    egui::ComboBox::from_id_salt("widget_lyric_layout")
                        .width(control_w)
                        .selected_text(config.widget_lyric_layout.label())
                        .show_ui(ui, |ui| {
                            for layout in WidgetLyricLayout::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.widget_lyric_layout,
                                        layout,
                                        layout.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );
            setting_row(
                ui,
                "Lyric text align",
                Some("Choose Left, Center, or Right text alignment for desktop lyric widgets"),
                |ui| {
                    egui::ComboBox::from_id_salt("widget_lyric_text_align")
                        .width(control_w)
                        .selected_text(config.widget_lyric_text_align.label())
                        .show_ui(ui, |ui| {
                            for al in crate::config::WidgetTextAlign::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.widget_lyric_text_align,
                                        al,
                                        al.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            setting_field_header(
                ui,
                "Lyric widget size",
                "Independent scale for the Lyric widget",
            );
            changed |= setting_slider_row(
                ui,
                &mut config.widget_lyric_scale,
                0.65..=1.8,
                Some(0.05),
                |v| format!("{:.0}%", v * 100.0),
                "Scale",
                None,
            );
            setting_field_header(
                ui,
                "Lyric background",
                "Toggle card backdrop for the Lyric widget",
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.widget_lyric_show_background,
                "Show Lyric background",
                None,
                accent,
            );
            changed |= widget_custom_bg_controls(
                ui,
                &mut config.widget_lyric_custom_bg_enabled,
                &mut config.widget_lyric_custom_bg_color,
                "Custom Lyric background color",
                accent,
            );
        });
    });

    ui.add_space(SP_3);

    settings_section(ui, "Controls Widget", None, |ui| {
        changed |= setting_toggle_row(
            ui,
            &mut config.widget_controls_enabled,
            "Show Controls widget",
            Some("Interactive macOS/iOS Control Center on desktop"),
            accent,
        );
        ui.add_enabled_ui(config.widget_controls_enabled, |ui| {
            setting_row(
                ui,
                "Controls layout",
                Some("Control Deck, Compact Toggles, Sliders & Media, or Minimal Bar"),
                |ui| {
                    egui::ComboBox::from_id_salt("widget_controls_layout")
                        .width(control_w)
                        .selected_text(config.widget_controls_layout.label())
                        .show_ui(ui, |ui| {
                            for layout in WidgetControlsLayout::ALL {
                                if ui
                                    .selectable_value(
                                        &mut config.widget_controls_layout,
                                        layout,
                                        layout.label(),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );

            setting_field_header(
                ui,
                "Controls widget size",
                "Independent scale for the Controls widget",
            );
            changed |= setting_slider_row(
                ui,
                &mut config.widget_controls_scale,
                0.65..=1.8,
                Some(0.05),
                |v| format!("{:.0}%", v * 100.0),
                "Scale",
                None,
            );
            setting_field_header(
                ui,
                "Controls background",
                "Toggle card backdrop for the Controls widget",
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.widget_controls_show_background,
                "Show Controls background",
                None,
                accent,
            );
            changed |= widget_custom_bg_controls(
                ui,
                &mut config.widget_controls_custom_bg_enabled,
                &mut config.widget_controls_custom_bg_color,
                "Custom Controls background color",
                accent,
            );
        });
    });

    if changed {
        *config_dirty = true;
    }
}

fn render_lyrics_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let mut changed = false;
    let accent = config.accent_color;
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let status = if config.show_lyrics { "Enabled" } else { "Off" };

    settings_section(
        ui,
        "Media & synced lyrics",
        Some((
            status,
            if config.show_lyrics {
                accent_col
            } else {
                pal.muted
            },
        )),
        |ui| {
            changed |= setting_toggle_row(
                ui,
                &mut config.show_lyrics,
                "Show music & synced lyrics",
                Some("Playback controls, artwork and LRCLIB synced lyrics"),
                accent,
            );
        },
    );

    if config.show_lyrics {
        ui.add_space(SP_3);
        settings_section(ui, "Lyrics layout & backdrop", None, |ui| {
            setting_field_header(
                ui,
                "Lyrics stage layout (8 options)",
                config.lyric_layout.label(),
            );
            let avail_w = ui.available_width().max(240.0);
            let cols = if avail_w >= 460.0 { 4 } else { 2 };
            let gap = SP_2;
            let card_w = ((avail_w - gap * (cols - 1) as f32) / cols as f32).max(100.0);
            let card_h = 56.0;
            for row in LyricLayout::ALL.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &layout in row {
                        let selected = config.lyric_layout == layout;
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
                        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                        let fill = if selected {
                            Color32::from_rgba_unmultiplied(
                                accent_col.r(),
                                accent_col.g(),
                                accent_col.b(),
                                if pal.is_light { 42 } else { 52 },
                            )
                        } else if resp.hovered() {
                            pal.widget_hovered
                        } else {
                            pal.subcard_bg
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                        let preview_rect = Rect::from_min_max(
                            rect.min,
                            Pos2::new(rect.right(), rect.bottom() - 17.0),
                        );
                        let fg = if selected {
                            accent_col
                        } else {
                            pal.text_strong
                        };
                        let muted_col = if selected { pal.text } else { pal.tint(90) };
                        paint_lyric_layout_preview(
                            ui.painter(),
                            preview_rect,
                            layout,
                            accent_col,
                            fg,
                            muted_col,
                        );
                        ui.painter().text(
                            Pos2::new(rect.center().x, rect.bottom() - 9.0),
                            Align2::CENTER_CENTER,
                            layout.label(),
                            FontId::proportional(9.8),
                            if selected { accent_col } else { pal.muted },
                        );
                        if resp.clicked() && !selected {
                            config.lyric_layout = layout;
                            changed = true;
                        }
                    }
                });
                ui.add_space(gap * 0.5);
            }
        });

        ui.add_space(SP_3);
        settings_section(ui, "Visuals & karaoke", None, |ui| {
            changed |= setting_toggle_row(
                ui,
                &mut config.pill_album_cover_color,
                "Tint idle pill from artwork",
                None,
                accent,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.expanded_lyrics_album_background,
                "Full-card album cover background",
                Some("Fill the Music & Lyrics card backdrop with current album art"),
                accent,
            );
            if config.expanded_lyrics_album_background {
                changed |= setting_slider_row(
                    ui,
                    &mut config.lyrics_album_blur,
                    0..=40,
                    None,
                    |v| {
                        if v == 0 {
                            "Sharp".to_owned()
                        } else {
                            format!("{v} px")
                        }
                    },
                    "Album cover blur",
                    Some("Blur radius applied behind player and synced lyrics"),
                );
                changed |= setting_slider_row(
                    ui,
                    &mut config.lyrics_album_dim,
                    0..=85,
                    None,
                    |v| format!("{v}%"),
                    "Backdrop scrim dim",
                    Some("Darkens or brightens the blurred cover for lyric contrast"),
                );
            }
            changed |= setting_toggle_row(
                ui,
                &mut config.dynamic_album_color,
                "Adaptive accent from album art",
                None,
                accent,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.karaoke_lyrics,
                "Karaoke active-line highlight",
                None,
                accent,
            );
            ui.add_enabled_ui(config.karaoke_lyrics, |ui| {
                setting_row(ui, "Highlight target line", None, |ui| {
                    changed |= segmented_bar(
                        ui,
                        &[
                            (
                                KaraokeLyricMode::Original,
                                KaraokeLyricMode::Original.label(),
                            ),
                            (KaraokeLyricMode::Romaji, KaraokeLyricMode::Romaji.label()),
                            (
                                KaraokeLyricMode::Translate,
                                KaraokeLyricMode::Translate.label(),
                            ),
                        ],
                        &mut config.karaoke_lyric_mode,
                        accent,
                    );
                });
                setting_row(ui, "Karaoke animation", None, |ui| {
                    egui::ComboBox::from_id_salt("karaoke_animation")
                        .width(180.0)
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
                setting_row(
                    ui,
                    "Lyric line transition",
                    Some("15 transition styles when switching between lyric lines"),
                    |ui| {
                        egui::ComboBox::from_id_salt("lyric_line_transition")
                            .width(180.0)
                            .selected_text(config.lyric_line_transition.label())
                            .show_ui(ui, |ui| {
                                for anim in LyricLineTransition::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut config.lyric_line_transition,
                                            anim,
                                            anim.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                    },
                );
            });
        });

        ui.add_space(SP_3);
        settings_section(ui, "Translation & timing", None, |ui| {
            setting_row(
                ui,
                "Lyric source",
                Some("Preferred provider; automatically falls back to other sources if fetching fails"),
                |ui| {
                    egui::ComboBox::from_id_salt("lyric_source")
                        .width(190.0)
                        .selected_text(config.lyric_source.label())
                        .show_ui(ui, |ui| {
                            for src in crate::config::LyricSource::ALL {
                                if ui
                                    .selectable_value(&mut config.lyric_source, src, src.label())
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                },
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.romaji_lyrics,
                "Show phonetic romaji",
                Some("Romanizes Japanese, Korean and Chinese lines"),
                accent,
            );
            changed |= setting_slider_row(
                ui,
                &mut config.lyric_offset_ms,
                -5000..=5000,
                None,
                |v| format!("{v} ms"),
                "Timing offset",
                Some("Negative plays earlier, positive delays lyrics"),
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.translate_lyrics,
                "Translate lyrics",
                Some("Translates expanded & compact pill lyrics to the target language"),
                accent,
            );
            let can_translate = config.translate_lyrics
                || (config.karaoke_lyrics
                    && config.karaoke_lyric_mode == KaraokeLyricMode::Translate);
            ui.add_enabled_ui(can_translate, |ui| {
                setting_row(ui, "Target language", None, |ui| {
                    let selected_lang = TRANSLATE_LANGUAGES
                        .iter()
                        .find(|(code, _)| *code == config.lyric_translate_lang)
                        .map(|(_, name)| *name)
                        .unwrap_or(config.lyric_translate_lang.as_str());
                    egui::ComboBox::from_id_salt("lyric_translate_lang")
                        .width(180.0)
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
                ui.add_enabled_ui(config.translate_lyrics, |ui| {
                    changed |= setting_toggle_row(
                        ui,
                        &mut config.show_pill_translation,
                        "Show translation inside compact pill",
                        None,
                        accent,
                    );
                });
            });
        });
    }

    if changed {
        *config_dirty = true;
    }
}

fn render_notifications_tab(
    ui: &mut egui::Ui,
    config: &mut Config,
    config_dirty: &mut bool,
    test_notification_requested: &mut bool,
    excluded_app_input: &mut String,
    running_apps: &mut Option<Vec<String>>,
) {
    let mut changed = false;
    let accent = config.accent_color;
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);

    settings_section(ui, "Notification popups", None, |ui| {
        setting_row(ui, "OS notification popups", None, |ui| {
            changed |= settings_switch(ui, &mut config.show_notifications, accent);
            if settings_button(ui, "Test", false, accent).clicked() {
                *test_notification_requested = true;
            }
        });
        changed |= setting_toggle_row(
            ui,
            &mut config.notification_sound,
            "Notification sound",
            None,
            accent,
        );
    });

    ui.add_space(SP_3);

    settings_section(ui, "Fullscreen & app exclusions", None, |ui| {
        changed |= setting_toggle_row(
            ui,
            &mut config.hide_in_fullscreen,
            "Hide during fullscreen apps",
            None,
            accent,
        );
        if config.hide_in_fullscreen {
            changed |= setting_toggle_row(
                ui,
                &mut config.fullscreen_peek,
                "Collapse to a thin strip instead of hiding",
                Some("Keeps a slim strip at the top edge; hover it to reveal the island"),
                accent,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.hide_in_windowed_fullscreen,
                "Also hide over maximized windows",
                None,
                accent,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.fullscreen_keep_visible_in_games,
                "Keep island visible in fullscreen games",
                Some("Shows your Dynamic Island / System FPS pill over fullscreen games"),
                accent,
            );

            setting_field_header(
                ui,
                "Excluded fullscreen apps",
                &format!("{} excluded", config.fullscreen_excluded_apps.len()),
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SP_2;
                let resp = ui.add(
                    egui::TextEdit::singleline(excluded_app_input)
                        .hint_text("Process or class name (e.g. cs2.exe, firefox, mpv)")
                        .desired_width((ui.available_width() - 160.0).max(120.0)),
                );
                let submit = (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    || settings_button(ui, "Add", true, accent).clicked();
                if submit {
                    let candidate = excluded_app_input.trim().to_owned();
                    if !candidate.is_empty()
                        && !config
                            .fullscreen_excluded_apps
                            .iter()
                            .any(|x| x.eq_ignore_ascii_case(&candidate))
                    {
                        config.fullscreen_excluded_apps.push(candidate);
                        excluded_app_input.clear();
                        changed = true;
                    }
                }
                if settings_button(ui, "Scan apps", false, accent).clicked() {
                    *running_apps = Some(platform_light::list_running_apps());
                }
            });

            if !config.fullscreen_excluded_apps.is_empty() {
                ui.add_space(4.0);
                let mut remove_idx: Option<usize> = None;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for (idx, app) in config.fullscreen_excluded_apps.iter().enumerate() {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("{app}  ×"))
                                        .size(10.5)
                                        .color(pal.contrast_on(accent_col)),
                                )
                                .fill(accent_col)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(7)),
                            )
                            .on_hover_text("Remove from fullscreen exclusions")
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                    }
                });
                if let Some(idx) = remove_idx {
                    config.fullscreen_excluded_apps.remove(idx);
                    changed = true;
                }
            }

            if let Some(detected) = running_apps {
                ui.add_space(4.0);
                if detected.is_empty() {
                    setting_overview(ui, "No visible desktop applications detected");
                } else {
                    setting_overview(ui, "Running apps — click to toggle fullscreen exclusion:");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for app in detected.iter().take(24) {
                            let is_excluded = config
                                .fullscreen_excluded_apps
                                .iter()
                                .any(|x| x.eq_ignore_ascii_case(app));
                            let lbl = if is_excluded {
                                format!("✓ {app}")
                            } else {
                                format!("+ {app}")
                            };
                            let fill = if is_excluded {
                                Color32::from_rgba_unmultiplied(
                                    accent_col.r(),
                                    accent_col.g(),
                                    accent_col.b(),
                                    40,
                                )
                            } else {
                                pal.subcard_bg
                            };
                            let fg = if is_excluded { accent_col } else { pal.text };
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(lbl).size(10.5).color(fg))
                                        .fill(fill)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(7)),
                                )
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .clicked()
                            {
                                if is_excluded {
                                    config
                                        .fullscreen_excluded_apps
                                        .retain(|x| !x.eq_ignore_ascii_case(app));
                                } else {
                                    config.fullscreen_excluded_apps.push(app.clone());
                                }
                                changed = true;
                            }
                        }
                    });
                }
            }
        }
    });

    if changed {
        *config_dirty = true;
    }
}

fn render_discord_tab(
    ui: &mut egui::Ui,
    config: &mut Config,
    config_dirty: &mut bool,
    discord_oauth: &mut OAuthBrowserState,
) {
    let mut changed = false;
    let accent = config.accent_color;
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);

    let discord_badge = if !config.discord_access_token.trim().is_empty() {
        if config.discord_username.is_empty() {
            "Logged in".to_owned()
        } else {
            format!("Linked @{}", config.discord_username)
        }
    } else {
        "Not signed in".to_owned()
    };
    let discord_badge_col = if config.discord_access_token.trim().is_empty() {
        pal.muted
    } else {
        accent_col
    };
    settings_section(
        ui,
        "Discord Voice & OAuth",
        Some((&discord_badge, discord_badge_col)),
        |ui| {
            changed |= setting_toggle_row(
                ui,
                &mut config.show_discord_tab,
                "Show Discord voice tab",
                Some("Manage Discord voice channels, mic/deafen, and live speakers"),
                accent,
            );
            changed |= setting_toggle_row(
                ui,
                &mut config.discord_auto_link,
                "Auto-link Discord desktop client",
                Some("Automatically connect via discord-ipc when Discord is running"),
                accent,
            );
            setting_row(ui, "Application Client ID", None, |ui| {
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut config.discord_client_id)
                            .hint_text("Client ID from Discord Developer Portal")
                            .desired_width(210.0),
                    )
                    .changed();
            });
            setting_row(
                ui,
                "Client Secret (optional)",
                Some("Only needed for non-PKCE confidential apps"),
                |ui| {
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut config.discord_client_secret)
                                .password(true)
                                .hint_text("Optional client secret")
                                .desired_width(210.0),
                        )
                        .changed();
                },
            );
            setting_row(
                ui,
                "Redirect URI",
                Some("Add this exact URL under Discord Developer Portal -> OAuth2 -> Redirects"),
                |ui| {
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut config.discord_redirect_uri)
                                .hint_text(DISCORD_DEFAULT_REDIRECT_URI)
                                .desired_width(210.0),
                        )
                        .changed();
                },
            );
            if !discord_oauth.status.is_empty() {
                setting_overview(ui, &discord_oauth.status);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = SP_2;
                let login_lbl = if discord_oauth.in_flight {
                    "Signing in..."
                } else if config.discord_access_token.is_empty() {
                    "Sign in with Discord"
                } else {
                    "Re-authorize Discord"
                };
                if ui
                    .add_enabled_ui(!discord_oauth.in_flight, |ui| {
                        settings_button(ui, login_lbl, true, accent)
                    })
                    .inner
                    .clicked()
                {
                    let (trimmed_id, sec) = crate::discord::resolve_discord_oauth_credentials(
                        &config.discord_client_id,
                        &config.discord_client_secret,
                    );
                    if trimmed_id.is_empty() {
                        discord_oauth.status = "Enter Discord Client ID first".to_owned();
                    } else {
                        let redir = config.discord_redirect_uri.trim().to_owned();
                        discord_oauth.start(
                            ui.ctx(),
                            "discord-oauth-settings",
                            "Complete sign-in in your browser...",
                            move || run_discord_oauth_browser(&trimmed_id, &sec, &redir),
                        );
                    }
                }
                if config.discord_client_id.trim().is_empty()
                    && settings_button(ui, "Discord Portal", false, accent).clicked()
                {
                    crate::updater::open_release_url("https://discord.com/developers/applications");
                }
                if !config.discord_access_token.is_empty()
                    && settings_button(ui, "Sign out", false, accent).clicked()
                {
                    config.discord_access_token.clear();
                    config.discord_username.clear();
                    discord_oauth.status.clear();
                    changed = true;
                }
                let effective_redir = if config.discord_redirect_uri.trim().is_empty() {
                    DISCORD_DEFAULT_REDIRECT_URI
                } else {
                    config.discord_redirect_uri.trim()
                };
                if settings_button(ui, "Copy Redirect URI", false, accent).clicked() {
                    ui.ctx().copy_text(effective_redir.to_owned());
                    discord_oauth.status = format!("Copied {effective_redir}");
                }
                if config.discord_redirect_uri.trim() != DISCORD_DEFAULT_REDIRECT_URI
                    && settings_button(ui, "Reset URI", false, accent).clicked()
                {
                    config.discord_redirect_uri = DISCORD_DEFAULT_REDIRECT_URI.to_owned();
                    discord_oauth.status =
                        format!("Reset Redirect URI to {DISCORD_DEFAULT_REDIRECT_URI}");
                    changed = true;
                }
            });
        },
    );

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
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let badge_text = if update_ui.installing {
        "Installing"
    } else if update_ui.available.is_some() {
        "Update ready"
    } else if update_ui.checking {
        "Checking"
    } else {
        concat!("v", env!("CARGO_PKG_VERSION"))
    };
    let badge_col = if update_ui.available.is_some() {
        accent_col
    } else {
        pal.muted
    };

    settings_section(ui, "Release updates", Some((badge_text, badge_col)), |ui| {
        changed |= setting_toggle_row(
            ui,
            &mut config.auto_update,
            "Auto-check GitHub Releases on launch",
            None,
            accent,
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = SP_2;
            if ui
                .add_enabled_ui(!update_ui.checking && !update_ui.installing, |ui| {
                    settings_button(ui, "Check now", false, accent)
                })
                .inner
                .clicked()
            {
                *check_update_requested = true;
            }
            if let Some(info) = &update_ui.available
                && ui
                    .add_enabled_ui(!update_ui.installing, |ui| {
                        settings_button(ui, &format!("Install v{}", info.version), true, accent)
                    })
                    .inner
                    .clicked()
            {
                *install_update_requested = true;
            }
            if settings_button(ui, "Releases page", false, accent).clicked() {
                let url = update_ui
                    .available
                    .as_ref()
                    .map(|r| r.html_url.as_str())
                    .unwrap_or(crate::updater::GITHUB_RELEASES_PAGE);
                open_release_url(url);
            }
        });
        if update_ui.installing
            && let Some(progress) = update_ui.progress
            && let Some(frac) = progress
                .fraction()
                .or_else(|| (progress.phase == UpdateInstallPhase::Installing).then_some(1.0))
        {
            paint_settings_pill_bar(ui, ui.available_width(), 4.0, frac, accent_col);
        }
        setting_overview(ui, &update_ui.status);
    });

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
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let count_note = format!("{done}/{total} done");

    settings_section(ui, "New task", None, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SP_2;
            let resp = ui.add(
                egui::TextEdit::singleline(new_todo_input)
                    .hint_text("Add a task")
                    .desired_width((ui.available_width() - 80.0).max(120.0)),
            );
            let submit = (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                || settings_button(ui, "Add", true, accent).clicked();
            if submit && todos.add(new_todo_input).is_some() {
                new_todo_input.clear();
                dirty = true;
                resp.request_focus();
            }
        });
    });

    ui.add_space(SP_3);

    settings_section(ui, "Tasks", Some((&count_note, pal.muted)), |ui| {
        if total > 0 {
            paint_settings_pill_bar(
                ui,
                ui.available_width(),
                4.0,
                done as f32 / total as f32,
                accent_col,
            );
        }
        if done > 0 {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if settings_button(ui, "Clear done", false, accent).clicked() {
                        todos.clear_done();
                        dirty = true;
                    }
                });
            });
        }

        let mut toggle_id = None;
        let mut remove_id = None;
        if todos.items.is_empty() {
            setting_overview(ui, "No tasks queued");
        }
        for (idx, item) in todos.items.iter().enumerate() {
            egui::Frame::new()
                .fill(pal.subcard_bg)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(SP_3 as i8, SP_2 as i8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut item_done = item.done;
                        let txt = if item.done {
                            RichText::new(&item.text).color(pal.muted).strikethrough()
                        } else {
                            RichText::new(&item.text).color(pal.text_strong)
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
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                IconKind::Close,
                                Vec2::splat(22.0),
                                11.0,
                                pal.muted,
                                Color32::TRANSPARENT,
                                CornerRadius::same(6),
                            )
                            .on_hover_text("Remove task")
                            .clicked()
                            {
                                remove_id = Some(item.id);
                            }
                        });
                    });
                });
        }
        if let Some(id) = toggle_id {
            todos.toggle(id);
            dirty = true;
        }
        if let Some(id) = remove_id {
            todos.remove(id);
            dirty = true;
        }
    });

    if dirty && let Err(err) = todos.save() {
        eprintln!("Failed to save todos: {err}");
    }
    dirty
}

pub(crate) fn apply_settings_theme(ui: &mut egui::Ui, accent: [u8; 3], is_light: bool) {
    let pal = SettingsPalette::from_mode(is_light);
    let accent_col = pal.readable_accent(accent);
    let style = ui.style_mut();
    style.visuals = if is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    style.visuals.override_text_color = Some(pal.text);
    style.visuals.panel_fill = pal.panel_solid;
    style.visuals.window_fill = pal.window_fill;
    style.visuals.slider_trailing_fill = true;
    style.visuals.widgets.inactive.bg_fill = pal.widget_inactive;
    style.visuals.widgets.inactive.weak_bg_fill = pal.widget_inactive;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.5, pal.text);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    style.visuals.widgets.hovered.bg_fill = pal.widget_hovered;
    style.visuals.widgets.hovered.weak_bg_fill = pal.widget_hovered;
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, pal.text_strong);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    style.visuals.widgets.active.bg_fill = accent_col;
    style.visuals.widgets.active.weak_bg_fill = accent_col;
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.5, pal.contrast_on(accent_col));
    style.visuals.widgets.active.corner_radius = CornerRadius::same(8);
    style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(
        accent_col.r(),
        accent_col.g(),
        accent_col.b(),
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
    style.spacing.item_spacing = egui::vec2(SP_2, SP_2);
}

fn render_calendar_tab(ui: &mut egui::Ui, st: &mut SettingsBodyState<'_>) {
    let pal = SettingsPalette::of(ui);
    let accent = st.config.accent_color;
    let accent_col = pal.readable_accent(accent);
    let oauth_status = if st.config.google_oauth_refresh_token.is_empty() {
        "Not signed in".to_owned()
    } else if st.config.google_oauth_email.is_empty() {
        "Connected".to_owned()
    } else {
        format!("Connected · {}", st.config.google_oauth_email)
    };

    settings_section(
        ui,
        "Google OAuth 2.0",
        Some((
            &oauth_status,
            if st.config.google_oauth_refresh_token.is_empty() {
                pal.muted
            } else {
                accent_col
            },
        )),
        |ui| {
            setting_row(
                ui,
                "Client ID",
                Some("Desktop or Web application OAuth Client ID from Google Cloud Console"),
                |ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut st.config.google_oauth_client_id)
                                .hint_text("xxxx.apps.googleusercontent.com")
                                .desired_width(220.0),
                        )
                        .changed()
                    {
                        *st.config_dirty = true;
                    }
                },
            );
            setting_row(
                ui,
                "Client secret",
                Some("Required for standard Desktop & Web Google OAuth clients"),
                |ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut st.config.google_oauth_client_secret)
                                .password(true)
                                .hint_text("GOCSPX-...")
                                .desired_width(220.0),
                        )
                        .changed()
                    {
                        *st.config_dirty = true;
                    }
                },
            );
            setting_row(
                ui,
                "Redirect URI (optional)",
                Some("Leave empty for Desktop auto port, or set Web Client Redirect URI"),
                |ui| {
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut st.config.google_oauth_redirect_uri)
                                .hint_text("Auto (http://127.0.0.1:<port>)")
                                .desired_width(220.0),
                        )
                        .changed()
                    {
                        *st.config_dirty = true;
                    }
                },
            );
            if !st.google_oauth.status.is_empty() {
                setting_overview(ui, &st.google_oauth.status);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = SP_2;
                let login_lbl = if st.google_oauth.in_flight {
                    "Signing in..."
                } else if st.config.google_oauth_refresh_token.is_empty() {
                    "Sign in with Google"
                } else {
                    "Re-authorize Google"
                };
                if ui
                    .add_enabled_ui(!st.google_oauth.in_flight, |ui| {
                        settings_button(ui, login_lbl, true, accent)
                    })
                    .inner
                    .clicked()
                {
                    let (trimmed_id, sec) = crate::calendar::resolve_google_oauth_credentials(
                        &st.config.google_oauth_client_id,
                        &st.config.google_oauth_client_secret,
                    );
                    if trimmed_id.is_empty() {
                        st.google_oauth.status = "Enter Google OAuth Client ID first".to_owned();
                    } else {
                        let redir = st.config.google_oauth_redirect_uri.trim().to_owned();
                        st.google_oauth.start(
                            ui.ctx(),
                            "google-oauth-settings",
                            "Complete Google sign-in in your browser...",
                            move || run_google_oauth_flow(&trimmed_id, &sec, &redir),
                        );
                    }
                }
                if st.config.google_oauth_client_id.trim().is_empty()
                    && settings_button(ui, "Google Console", false, accent).clicked()
                {
                    crate::updater::open_release_url(
                        "https://console.cloud.google.com/apis/credentials",
                    );
                }
                if !st.config.google_oauth_refresh_token.is_empty()
                    && settings_button(ui, "Disconnect", false, accent).clicked()
                {
                    st.config.google_oauth_refresh_token.clear();
                    st.config.google_oauth_email.clear();
                    st.google_oauth.status.clear();
                    *st.config_dirty = true;
                    *st.calendar_refresh_requested = true;
                    if let Some(tx) = st.calendar_cmd_tx {
                        let _ = tx.send(CalendarCommand::DisconnectGoogleOAuth);
                    }
                }
                if settings_button(ui, "Copy Web Redirect URI", false, accent).clicked() {
                    let redir = if st.config.google_oauth_redirect_uri.trim().is_empty() {
                        GOOGLE_SUGGESTED_REDIRECT_URI
                    } else {
                        st.config.google_oauth_redirect_uri.trim()
                    };
                    ui.ctx().copy_text(redir.to_owned());
                    st.google_oauth.status = format!("Copied {redir}");
                }
            });
        },
    );

    ui.add_space(SP_3);

    settings_section(
        ui,
        "Secret iCal feed (.ics)",
        Some((st.calendar_status, pal.muted)),
        |ui| {
            setting_overview(
                ui,
                "Google Calendar secret address in iCal format; triggers island reminders 15 min before events",
            );
            ui.add(
                egui::TextEdit::singleline(st.calendar_url_input)
                    .hint_text("https://calendar.google.com/calendar/ical/.../basic.ics")
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = SP_2;
                if settings_button(ui, "Save & sync", true, accent).clicked() {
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
                if settings_button(ui, "Refresh", false, accent).clicked() {
                    if let Some(tx) = st.calendar_cmd_tx {
                        let _ = tx.send(CalendarCommand::Refresh);
                    } else {
                        *st.calendar_refresh_requested = true;
                    }
                }
                if ui
                    .add_enabled_ui(!st.calendar_url_input.trim().is_empty(), |ui| {
                        settings_button(ui, "Copy", false, accent)
                    })
                    .inner
                    .clicked()
                {
                    ui.ctx().copy_text(st.calendar_url_input.trim().to_owned());
                }
            });
        },
    );

    ui.add_space(SP_3);

    settings_section(ui, "Upcoming events", None, |ui| {
        let now_utc = chrono::Utc::now().timestamp();
        let upcoming = upcoming_events(st.calendar_events, now_utc, 8);
        if upcoming.is_empty() {
            setting_overview(ui, "No upcoming events loaded");
        } else {
            for ev in upcoming {
                egui::Frame::new()
                    .fill(pal.subcard_bg)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(SP_3 as i8, SP_2 as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = SP_2;
                            ui.label(
                                RichText::new(format_local_time(ev.start_utc))
                                    .size(11.5)
                                    .monospace()
                                    .color(accent_col),
                            );
                            ui.label(RichText::new(&ev.summary).size(12.0).color(pal.text));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format_countdown(
                                            ev.start_utc,
                                            ev.end_utc,
                                            now_utc,
                                        ))
                                        .size(10.5)
                                        .monospace()
                                        .color(pal.muted),
                                    );
                                },
                            );
                        });
                    });
            }
        }
    });
}

fn render_system_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let battery = read_battery();
    let accent = config.accent_color;
    let pal = SettingsPalette::of(ui);

    settings_section(
        ui,
        "Taskbar hardware monitor",
        Some((
            if config.taskbar_monitor_enabled {
                "Enabled"
            } else {
                "Off"
            },
            pal.muted,
        )),
        |ui| {
            if setting_toggle_row(
                ui,
                &mut config.taskbar_monitor_enabled,
                "Show taskbar telemetry widget",
                None,
                accent,
            ) {
                *config_dirty = true;
            }
            ui.add_enabled_ui(config.taskbar_monitor_enabled, |ui| {
                setting_row(ui, "Sampling interval", None, |ui| {
                    *config_dirty |= segmented_bar(
                        ui,
                        &[(500_u64, "500 ms"), (1000, "1 s"), (2000, "2 s")],
                        &mut config.taskbar_interval_ms,
                        accent,
                    );
                });
                setting_row(ui, "Display style", None, |ui| {
                    *config_dirty |= segmented_bar(
                        ui,
                        &[
                            (
                                TaskbarFormat::CompactText,
                                TaskbarFormat::CompactText.label(),
                            ),
                            (TaskbarFormat::IconValue, TaskbarFormat::IconValue.label()),
                            (TaskbarFormat::MiniBar, TaskbarFormat::MiniBar.label()),
                        ],
                        &mut config.taskbar_format,
                        accent,
                    );
                });
                setting_row(ui, "Placement", None, |ui| {
                    *config_dirty |= segmented_bar(
                        ui,
                        &[
                            (
                                TaskbarPosition::LeftOfTray,
                                TaskbarPosition::LeftOfTray.label(),
                            ),
                            (
                                TaskbarPosition::RightOfTray,
                                TaskbarPosition::RightOfTray.label(),
                            ),
                            (
                                TaskbarPosition::TopOfTaskbar,
                                TaskbarPosition::TopOfTaskbar.label(),
                            ),
                        ],
                        &mut config.taskbar_position,
                        accent,
                    );
                });
                setting_field_header(ui, "Visible counters", "");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = SP_3;
                    *config_dirty |= ui.checkbox(&mut config.taskbar_show_cpu, "CPU").changed();
                    *config_dirty |= ui.checkbox(&mut config.taskbar_show_ram, "RAM").changed();
                    *config_dirty |= ui.checkbox(&mut config.taskbar_show_disk, "Disk").changed();
                    *config_dirty |= ui
                        .checkbox(&mut config.taskbar_show_network, "Network")
                        .changed();
                    if battery.is_some() {
                        *config_dirty |= ui
                            .checkbox(&mut config.taskbar_show_battery, "Battery")
                            .changed();
                    }
                });
            });
        },
    );
}

fn render_battery_tab(ui: &mut egui::Ui, config: &mut Config, config_dirty: &mut bool) {
    let battery = read_battery();
    let accent = config.accent_color;
    let pal = SettingsPalette::of(ui);
    let accent_col = pal.readable_accent(accent);
    let bat_note = battery.map(|b| b.status.label()).unwrap_or("AC / none");

    settings_section(ui, "Power status", Some((bat_note, pal.muted)), |ui| {
        if let Some(bat) = battery {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}%", bat.percent))
                        .size(22.0)
                        .strong()
                        .monospace()
                        .color(pal.text_strong),
                );
                if let Some(rem) = bat.remaining_secs {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} left", format_remaining(rem)))
                                .size(11.5)
                                .monospace()
                                .color(pal.muted),
                        );
                    });
                }
            });
            paint_settings_pill_bar(
                ui,
                ui.available_width(),
                6.0,
                bat.percent as f32 / 100.0,
                accent_col,
            );
        } else {
            setting_overview(ui, "No battery device detected");
        }
        if setting_toggle_row(
            ui,
            &mut config.show_battery,
            "Show Battery tab in expanded island",
            None,
            accent,
        ) {
            *config_dirty = true;
        }
    });

    ui.add_space(SP_3);

    settings_section(ui, "Low-battery alerts", None, |ui| {
        if setting_toggle_row(
            ui,
            &mut config.battery_low_alerts,
            "Alert when battery runs low",
            None,
            accent,
        ) {
            *config_dirty = true;
        }
        ui.add_enabled_ui(config.battery_low_alerts, |ui| {
            if setting_slider_row(
                ui,
                &mut config.battery_warn_pct,
                5..=50,
                None,
                |v| format!("{v}%"),
                "Warning threshold",
                None,
            ) {
                if config.battery_critical_pct > config.battery_warn_pct {
                    config.battery_critical_pct = config.battery_warn_pct;
                }
                *config_dirty = true;
            }
            if setting_slider_row(
                ui,
                &mut config.battery_critical_pct,
                3..=30,
                None,
                |v| format!("{v}%"),
                "Critical threshold",
                None,
            ) {
                if config.battery_critical_pct > config.battery_warn_pct {
                    config.battery_warn_pct = config.battery_critical_pct;
                }
                *config_dirty = true;
            }
        });
    });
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

    settings_section(
        ui,
        "Liebert Dynamic Island",
        Some((version, accent_col)),
        |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SP_3;
                let (m_rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                ui.painter()
                    .rect_filled(m_rect, CornerRadius::same(10), pal.subcard_bg);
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
                    Rect::from_center_size(m_rect.center(), Vec2::splat(28.0)),
                    eye_dir,
                    pal.text_strong,
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new("Native desktop overlay in Rust")
                            .strong()
                            .size(13.0)
                            .color(pal.text_strong),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{version} · Created by Zahwan316 · GPL-3.0-or-later"
                        ))
                        .size(11.0)
                        .color(pal.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(repo_url).size(11.0).color(pal.subtle));
                        if settings_button(ui, "Copy URL", false, accent).clicked() {
                            ui.ctx().copy_text(repo_url.to_owned());
                        }
                    });
                });
            });

            setting_row(ui, "Contributors", None, |ui| {
                for name in ["Gjenius20 / Zjen", "Zahwan316"] {
                    egui::Frame::new()
                        .fill(pal.subcard_bg)
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(SP_2 as i8, SP_1 as i8))
                        .show(ui, |ui| {
                            ui.label(RichText::new(name).size(11.0).color(pal.text));
                        });
                }
            });
        },
    );

    ui.add_space(SP_3);

    let mut filter = about_changelogs.filter;
    let releases = about_changelogs.ensure_loaded();
    let latest_ver = releases
        .first()
        .map(|r| r.version.as_str())
        .unwrap_or("0.0.0");
    let changelog_note = format!("{} releases", releases.len());

    settings_section(ui, "Changelog", Some((&changelog_note, pal.muted)), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = SP_2;
            egui::Frame::new()
                .fill(pal.subcard_bg)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (tgt, lbl) in [
                            (ChangelogFilter::Latest, format!("Latest (v{latest_ver})")),
                            (ChangelogFilter::All, format!("All ({})", releases.len())),
                        ] {
                            let sel = filter == tgt;
                            let fill = if sel {
                                accent_col
                            } else {
                                Color32::TRANSPARENT
                            };
                            let fg = if sel {
                                pal.contrast_on(accent_col)
                            } else {
                                pal.muted
                            };
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(lbl).size(11.0).color(fg))
                                        .fill(fill)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(64.0, 22.0)),
                                )
                                .clicked()
                            {
                                filter = tgt;
                            }
                        }
                    });
                });

            let selected_label = match filter {
                ChangelogFilter::Latest => format!("v{latest_ver}"),
                ChangelogFilter::All => "All versions".to_owned(),
                ChangelogFilter::Release(idx) => releases
                    .get(idx)
                    .map(|r| format!("v{}", r.version))
                    .unwrap_or_else(|| "Version".to_owned()),
            };
            egui::ComboBox::from_id_salt("about_changelog_version_select")
                .width(160.0)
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
                        .fill(pal.subcard_bg)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::symmetric(SP_3 as i8, SP_2 as i8))
                        .show(ui, |ui| {
                            ui.set_min_width((ui.available_width() - SP_4).max(120.0));
                            ui.horizontal(|ui| {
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
                                if !rel.date.is_empty() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(&rel.date)
                                                    .size(10.5)
                                                    .monospace()
                                                    .color(pal.subtle),
                                            );
                                        },
                                    );
                                }
                            });

                            ui.add_space(SP_1);
                            let mut last_sec = "";
                            for item in &rel.items {
                                if item.section.as_str() != last_sec {
                                    if !last_sec.is_empty() {
                                        ui.add_space(SP_1);
                                    }
                                    last_sec = item.section.as_str();
                                    ui.label(
                                        RichText::new(&item.section)
                                            .size(11.0)
                                            .strong()
                                            .color(accent_col),
                                    );
                                }
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = SP_2;
                                    let (dr, _) = ui
                                        .allocate_exact_size(Vec2::new(6.0, 14.0), Sense::hover());
                                    ui.painter().circle_filled(dr.center(), 1.8, pal.subtle);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&item.text).size(11.0).color(pal.text),
                                        )
                                        .wrap(),
                                    );
                                });
                            }
                        });
                    ui.add_space(SP_2);
                }
            });
    });
    about_changelogs.filter = filter;

    ui.add_space(SP_3);

    settings_section(ui, "Runtime profile", None, |ui| {
        let os_lbl = if cfg!(windows) {
            "Windows (Win32 DIB + WinRT)"
        } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            "Linux (Wayland wl_shm + layer-shell)"
        } else {
            "Linux (X11)"
        };
        setting_row(ui, "Renderer", None, |ui| {
            ui.label(
                RichText::new("Rust 2024 · SoftCanvas CPU · egui 0.37")
                    .size(11.5)
                    .color(pal.muted),
            );
        });
        setting_row(ui, "Platform backend", None, |ui| {
            ui.label(RichText::new(os_lbl).size(11.5).color(pal.muted));
        });
        setting_row(ui, "Active surface", None, |ui| {
            let surf = if config.notch_dock_mode {
                "Top Notch"
            } else {
                "Floating"
            };
            ui.label(
                RichText::new(format!("{surf} · {}", config.background_material.label()))
                    .size(11.5)
                    .color(pal.muted),
            );
        });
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
