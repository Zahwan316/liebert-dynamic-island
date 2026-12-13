use std::f32::consts::{FRAC_PI_2, PI};

use egui::{
    self, Color32, CornerRadius, CursorIcon, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke,
    Vec2,
    epaint::{Vertex, WHITE_UV},
};

pub const SETTINGS_WINDOW_TITLE: &str = "Liebert Dynamic Island — Settings";

/// Strict 4px spatial rhythm tokens shared across overlay tabs, popups, and Settings.
#[allow(dead_code)]
pub const SP_1: f32 = 4.0;
#[allow(dead_code)]
pub const SP_2: f32 = 8.0;
#[allow(dead_code)]
pub const SP_3: f32 = 12.0;
#[allow(dead_code)]
pub const SP_4: f32 = 16.0;
#[allow(dead_code)]
pub const SP_5: f32 = 20.0;
#[allow(dead_code)]
pub const SP_6: f32 = 24.0;

#[derive(Debug, Clone, Copy)]
pub struct NeutralRamp {
    pub base: Color32,
    pub rail_rgb: [u8; 3],
    pub surface: Color32,
    pub surface_2: Color32,
    pub surface_hover: Color32,
    pub window: Color32,
    pub text_strong: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_subtle: Color32,
    pub tint_rgb: [u8; 3],
}

impl NeutralRamp {
    pub const fn of(is_light: bool) -> Self {
        if is_light {
            Self {
                base: Color32::from_rgb(245, 246, 248),
                rail_rgb: [237, 239, 243],
                surface: Color32::WHITE,
                surface_2: Color32::from_rgb(236, 239, 244),
                surface_hover: Color32::from_rgb(224, 228, 236),
                window: Color32::from_rgb(252, 253, 255),
                text_strong: Color32::from_rgb(17, 19, 24),
                text: Color32::from_rgb(34, 38, 46),
                text_muted: Color32::from_rgb(100, 107, 120),
                text_subtle: Color32::from_rgb(138, 145, 158),
                tint_rgb: [17, 19, 24],
            }
        } else {
            Self {
                base: Color32::from_rgb(13, 14, 16),
                rail_rgb: [19, 20, 24],
                surface: Color32::from_rgb(20, 21, 26),
                surface_2: Color32::from_rgb(28, 30, 36),
                surface_hover: Color32::from_rgb(38, 41, 49),
                window: Color32::from_rgb(24, 26, 32),
                text_strong: Color32::from_rgb(244, 245, 247),
                text: Color32::from_rgb(218, 222, 230),
                text_muted: Color32::from_rgb(142, 148, 160),
                text_subtle: Color32::from_rgb(104, 110, 122),
                tint_rgb: [255, 255, 255],
            }
        }
    }
}

#[allow(dead_code)] // Subset used by overlay; full enum used by Settings UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Appearance,
    Pill,
    Expanded,
    Notifications,
    Lyrics,
    Widgets,
    Dock,
    Discord,
    Todo,
    Calendar,
    System,
    Battery,
    Features,
    Updates,
    About,
}

#[allow(dead_code)] // Navigation metadata used by Settings sidebar & shortcuts.
impl SettingsTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Theme & Fonts",
            Self::Pill => "Pill Mode",
            Self::Expanded => "Expanded & Home",
            Self::Notifications => "Notifications",
            Self::Lyrics => "Lyrics",
            Self::Widgets => "Widgets",
            Self::Dock => "Dock",
            Self::Discord => "Discord",
            Self::Todo => "Tasks",
            Self::Calendar => "Calendar",
            Self::System => "System Monitor",
            Self::Battery => "Battery",
            Self::Features => "Features",
            Self::Updates => "Updates",
            Self::About => "About",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::General => "Startup, hover & collapse timing, reduced motion & reset",
            Self::Appearance => "Theme presets, dark/light surfaces, borders, Poppins fonts & sliders",
            Self::Pill => "Notch vs floating placement, idle modes, mascot & privacy badges",
            Self::Expanded => "Expanded panel size, Home & feature tabs, Pomodoro intervals",
            Self::Notifications => "OS popups, sound, fullscreen auto-hide & excluded apps",
            Self::Lyrics => "Media sync, karaoke styling, translation & timing offset",
            Self::Widgets => "Desktop Clock, Visualizer, Calendar, Controls & Lyric widgets",
            Self::Dock => "macOS-style app dock, wallpaper tint, layouts, blur & All Apps",
            Self::Discord => "Discord voice channels, IPC auto-link & OAuth sign-in",
            Self::Todo => "Local checklist stored in todos.toml",
            Self::Calendar => "Secret .ics feed sync and upcoming schedule",
            Self::System => "Taskbar & HUD CPU/GPU/RAM/Net polling",
            Self::Battery => "Power status and low-battery alerts",
            Self::Features => "Notifications, fullscreen hiding, Discord & timer",
            Self::Updates => "GitHub release checks and automatic installs",
            Self::About => "Version info, release notes, runtime profile",
        }
    }

    pub fn icon(self) -> IconKind {
        match self {
            Self::General => IconKind::Sliders,
            Self::Appearance => IconKind::Spark,
            Self::Pill => IconKind::Home,
            Self::Expanded => IconKind::Monitor,
            Self::Notifications => IconKind::Bell,
            Self::Lyrics => IconKind::MusicNote,
            Self::Widgets => IconKind::Calendar,
            Self::Dock => IconKind::Controls,
            Self::Discord => IconKind::Headphones,
            Self::Features => IconKind::Sliders,
            Self::Updates => IconKind::ArrowDown,
            Self::System => IconKind::Cpu,
            Self::Battery => IconKind::Battery,
            Self::Todo => IconKind::TodoCheck,
            Self::Calendar => IconKind::Calendar,
            Self::About => IconKind::Info,
        }
    }

    pub fn all() -> [Self; 15] {
        [
            Self::General,
            Self::Appearance,
            Self::Pill,
            Self::Expanded,
            Self::Notifications,
            Self::Lyrics,
            Self::Widgets,
            Self::Dock,
            Self::Discord,
            Self::Todo,
            Self::Calendar,
            Self::System,
            Self::Battery,
            Self::Updates,
            Self::About,
        ]
    }

    pub fn groups() -> [(&'static str, &'static [Self]); 4] {
        [
            ("ISLAND", &[Self::General, Self::Appearance, Self::Pill, Self::Expanded]),
            ("MODULES", &[Self::Notifications, Self::Lyrics, Self::Widgets, Self::Dock]),
            ("WORKSPACE", &[Self::Discord, Self::Todo, Self::Calendar]),
            ("SYSTEM", &[Self::System, Self::Battery, Self::Updates, Self::About]),
        ]
    }
}

#[allow(dead_code)] // Shared vector icon variants across views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Home,
    Settings,
    MusicNote,
    TodoCheck,
    Calendar,
    Timer,
    Clock,
    Sliders,
    Battery,
    Bell,
    Controls,
    Screenshot,
    Cpu,
    Gpu,
    Thermometer,
    Memory,
    Disk,
    ArrowUp,
    ArrowDown,
    Info,
    Shuffle,
    Previous,
    Play,
    Pause,
    Next,
    Repeat,
    RepeatOne,
    Close,
    Minimize,
    Maximize,
    Restore,
    Dot,
    ChevronLeft,
    ChevronRight,
    Volume,
    Muted,
    Sun,
    Wifi,
    Bluetooth,
    Moon,
    Microphone,
    Crop,
    Monitor,
    Record,
    Stop,
    Power,
    Discord,
    Headphones,
    Refresh,
    Gamepad,
    Camera,
    Spark,
    Heart,
    Star,
    Bolt,
    Flame,
    Leaf,
    Crown,
}

pub fn icon_button(
    ui: &mut egui::Ui,
    kind: IconKind,
    hit_size: Vec2,
    icon_size: f32,
    color: Color32,
    fill: Color32,
    corner_radius: CornerRadius,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(hit_size, Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("btn_hover"), resp.hovered(), 0.13);
        let press_t = ui.ctx().animate_bool_with_time(
            resp.id.with("btn_press"),
            resp.is_pointer_button_down_on(),
            0.09,
        );
        let morph_active = match kind {
            IconKind::Pause | IconKind::Muted => Some(true),
            IconKind::Play | IconKind::Volume => Some(false),
            _ => None,
        };
        let morph_pulse = if let Some(state_val) = morph_active {
            let m = ui.ctx().animate_bool_with_time(
                resp.id.with("icon_morph"),
                state_val,
                0.18,
            );
            (m * (1.0 - m) * 4.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let press_scale = (1.0 - 0.075 * press_t) * (1.0 - 0.10 * morph_pulse);
        let draw_rect = Rect::from_center_size(rect.center(), rect.size() * press_scale);

        let dark_fg = color.r() < 120 && color.g() < 120 && color.b() < 120;
        let target_hover = if dark_fg {
            Color32::from_rgba_unmultiplied(17, 19, 24, fill.a().saturating_add(24))
        } else {
            // Item 23: smoothly lerp surface from #040404/#141414 toward #242424 hover tint
            let mix = 0.45f32;
            Color32::from_rgba_unmultiplied(
                ((fill.r() as f32) * (1.0 - mix) + 36.0 * mix).round() as u8,
                ((fill.g() as f32) * (1.0 - mix) + 36.0 * mix).round() as u8,
                ((fill.b() as f32) * (1.0 - mix) + 36.0 * mix).round() as u8,
                fill.a().max(26).saturating_add(16),
            )
        };
        let lerp_u8 = |a: u8, b: u8, t: f32| -> u8 {
            ((a as f32) + ((b as f32) - (a as f32)) * t).round().clamp(0.0, 255.0) as u8
        };
        let bg = Color32::from_rgba_unmultiplied(
            lerp_u8(fill.r(), target_hover.r(), hover_t),
            lerp_u8(fill.g(), target_hover.g(), hover_t),
            lerp_u8(fill.b(), target_hover.b(), hover_t),
            lerp_u8(fill.a(), target_hover.a(), hover_t)
                .saturating_add((18.0 * press_t).round() as u8),
        );
        if bg.a() > 0 {
            ui.painter().rect_filled(draw_rect, corner_radius, bg);
        }
        let icon_rect = Rect::from_center_size(
            draw_rect.center(),
            Vec2::splat(icon_size * (1.0 - 0.06 * press_t)),
        );
        paint_icon(ui.painter(), icon_rect, kind, color);
    }
    resp
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MascotMusicMotion {
    pub bars: [f32; 3],
    pub dot: f32,
    /// Normalized neck-cock tilt angle in `-1.0..=1.0` (`±19°` around the neck pivot).
    pub nod_x: f32,
    /// Forward head nod pitch in `0.0..=1.0` simulating 3D `rotateX` beat foreshortening.
    pub pitch_x: f32,
    pub yepii: f32,
}

fn transform_mascot_pt(
    pt: Pos2,
    pivot: Pos2,
    sin_a: f32,
    cos_a: f32,
    scale_y: f32,
    nod_drop: f32,
) -> Pos2 {
    let dx = pt.x - pivot.x;
    let dy = (pt.y - pivot.y) * scale_y + nod_drop;
    Pos2::new(
        pivot.x + dx * cos_a - dy * sin_a,
        pivot.y + dx * sin_a + dy * cos_a,
    )
}

fn rounded_rect_points(rect: Rect, cr: CornerRadius) -> Vec<Pos2> {
    let hw = rect.width() * 0.5;
    let hh = rect.height() * 0.5;
    let max_r = hw.min(hh).max(0.0);
    let r_nw = (cr.nw as f32).min(max_r);
    let r_ne = (cr.ne as f32).min(max_r);
    let r_se = (cr.se as f32).min(max_r);
    let r_sw = (cr.sw as f32).min(max_r);

    let mut pts = Vec::with_capacity(16);
    let corners = [
        (
            Pos2::new(rect.left() + r_nw, rect.top() + r_nw),
            r_nw,
            PI,
            PI + FRAC_PI_2,
        ),
        (
            Pos2::new(rect.right() - r_ne, rect.top() + r_ne),
            r_ne,
            PI + FRAC_PI_2,
            2.0 * PI,
        ),
        (
            Pos2::new(rect.right() - r_se, rect.bottom() - r_se),
            r_se,
            0.0,
            FRAC_PI_2,
        ),
        (
            Pos2::new(rect.left() + r_sw, rect.bottom() - r_sw),
            r_sw,
            FRAC_PI_2,
            PI,
        ),
    ];
    for (center, r, a0, a1) in corners {
        if r <= 0.25 {
            pts.push(center);
        } else {
            for step in 0..=3 {
                let t = step as f32 / 3.0;
                let a = a0 + (a1 - a0) * t;
                pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
            }
        }
    }
    pts
}

#[allow(clippy::too_many_arguments)]
fn paint_mascot_rect(
    painter: &egui::Painter,
    rect: Rect,
    cr: CornerRadius,
    color: Color32,
    pivot: Pos2,
    tilt_rad: f32,
    sin_a: f32,
    cos_a: f32,
    scale_y: f32,
    nod_drop: f32,
) {
    if rect.width() <= 0.1 || rect.height() <= 0.1 {
        return;
    }
    if tilt_rad.abs() < 0.002 && (scale_y - 1.0).abs() < 0.002 && nod_drop.abs() < 0.05 {
        painter.rect_filled(rect, cr, color);
        return;
    }
    let pts: Vec<Pos2> = rounded_rect_points(rect, cr)
        .into_iter()
        .map(|p| transform_mascot_pt(p, pivot, sin_a, cos_a, scale_y, nod_drop))
        .collect();
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn paint_mascot(painter: &egui::Painter, rect: Rect, eye_offset_norm: Vec2, color: Color32) {
    paint_mascot_fx(painter, rect, eye_offset_norm, 1.0, Some(color), color);
}

/// Renders the mascot with eye blink aperture (`eye_open` in `0.14..=1.0`) and optional aura glow.
pub fn paint_mascot_fx(
    painter: &egui::Painter,
    rect: Rect,
    eye_offset_norm: Vec2,
    eye_open: f32,
    glow_color: Option<Color32>,
    color: Color32,
) {
    paint_mascot_inner(
        painter,
        rect,
        eye_offset_norm,
        eye_open,
        glow_color,
        color,
        None,
    );
}

/// Renders the dancing music mascot: mouth morphs into 3 animated equalizer bars + beat capsule,
/// head cocks sharply left/right (~±19°) with beat pitch around a neck pivot like a neck-snap nod
/// plus periodic "yepii" hops, while preserving cursor eye-tracking and natural blinking.
pub fn paint_mascot_music(
    painter: &egui::Painter,
    rect: Rect,
    eye_offset_norm: Vec2,
    eye_open: f32,
    glow_color: Option<Color32>,
    color: Color32,
    motion: MascotMusicMotion,
) {
    paint_mascot_inner(
        painter,
        rect,
        eye_offset_norm,
        eye_open,
        glow_color,
        color,
        Some(motion),
    );
}

fn paint_mascot_inner(
    painter: &egui::Painter,
    rect: Rect,
    eye_offset_norm: Vec2,
    eye_open: f32,
    glow_color: Option<Color32>,
    color: Color32,
    music: Option<MascotMusicMotion>,
) {
    let yepii = music.map_or(0.0, |m| m.yepii.clamp(0.0, 1.0));
    let nod_x = music.map_or(0.0, |m| m.nod_x.clamp(-1.0, 1.0));
    let pitch_x = music.map_or(0.0, |m| m.pitch_x.clamp(0.0, 1.0));
    let scale_boost = 1.0 + 0.12 * yepii;
    let h = rect.height().min(rect.width()).max(8.0) * scale_boost;
    let u = h / 24.0;
    // Keep mouth/bars anchored at center while eyes tilt cleanly around their own pivot.
    let base_c = rect.center();
    let eye_c = base_c + Vec2::new(nod_x * rect.width() * 0.02, -yepii * rect.height() * 0.06);

    let offset_len = eye_offset_norm.length();
    let norm = if offset_len > 1.0 {
        eye_offset_norm / offset_len
    } else {
        eye_offset_norm
    };
    let eye_dx = norm.x * 2.8 * u;
    let eye_dy = norm.y * 2.0 * u - yepii * 0.45 * u;
    let mouth_dx = norm.x * 2.8 * u * 0.14;
    let mouth_dy = norm.y * 2.0 * u * 0.14;

    let open = eye_open.clamp(0.14, 1.0);
    let base_eye_h = 10.2 * u;
    let eye_t = (3.0 * u).max(1.8);
    let eye_h = (base_eye_h * open).max(eye_t * 0.85);
    let eye_cap = (eye_t * 0.5).round().clamp(1.0, 16.0) as u8;
    let l_width = 6.6 * u;
    let eye_gap = 4.4 * u;
    let total_eyes_w = l_width + eye_gap + eye_t;

    let eyes_left = eye_c.x - total_eyes_w * 0.5 + eye_dx;
    let base_eyes_cy = eye_c.y - 9.8 * u + base_eye_h * 0.5 + eye_dy;
    let eye_top = base_eyes_cy - eye_h * 0.5;

    // Rotate ONLY the eyes around the lower eye bridge so bars below remain upright and undisturbed.
    let eye_pivot = Pos2::new(eye_c.x + eye_dx * 0.4, base_eyes_cy + 2.8 * u);
    let tilt_rad = nod_x * 16.0_f32.to_radians();
    let (sin_a, cos_a) = tilt_rad.sin_cos();
    let scale_y = 1.0 - 0.14 * pitch_x;
    let nod_drop = pitch_x * 1.15 * u;

    let paint_eye_glow_rect = |r: Rect, cr: CornerRadius| {
        let Some(gc) = glow_color else {
            return;
        };
        let outer = (2.2 * u).max(1.5);
        let inner = (1.0 * u).max(0.8);
        paint_mascot_rect(
            painter,
            r.expand(outer),
            cr,
            Color32::from_rgba_unmultiplied(gc.r(), gc.g(), gc.b(), (gc.a() as f32 * 0.12) as u8),
            eye_pivot,
            tilt_rad,
            sin_a,
            cos_a,
            scale_y,
            nod_drop,
        );
        paint_mascot_rect(
            painter,
            r.expand(inner),
            cr,
            Color32::from_rgba_unmultiplied(gc.r(), gc.g(), gc.b(), (gc.a() as f32 * 0.26) as u8),
            eye_pivot,
            tilt_rad,
            sin_a,
            cos_a,
            scale_y,
            nod_drop,
        );
    };

    let paint_static_glow_rect = |r: Rect, cr: CornerRadius| {
        let Some(gc) = glow_color else {
            return;
        };
        let outer = (2.0 * u).max(1.4);
        let inner = (0.9 * u).max(0.7);
        painter.rect_filled(
            r.expand(outer),
            cr,
            Color32::from_rgba_unmultiplied(gc.r(), gc.g(), gc.b(), (gc.a() as f32 * 0.12) as u8),
        );
        painter.rect_filled(
            r.expand(inner),
            cr,
            Color32::from_rgba_unmultiplied(gc.r(), gc.g(), gc.b(), (gc.a() as f32 * 0.26) as u8),
        );
    };

    let stem_h = (eye_h - eye_t).max(0.0);
    let stem_rect = Rect::from_min_max(
        Pos2::new(eyes_left, eye_top),
        Pos2::new(eyes_left + eye_t, eye_top + stem_h),
    );
    let foot_y0 = eye_top + stem_h;
    let foot_rect = Rect::from_min_max(
        Pos2::new(eyes_left, foot_y0),
        Pos2::new(
            eyes_left + l_width,
            (eye_top + eye_h).max(foot_y0 + eye_t * 0.85),
        ),
    );
    let right_eye_x = eyes_left + l_width + eye_gap;
    let right_eye_rect = Rect::from_min_max(
        Pos2::new(right_eye_x, eye_top),
        Pos2::new(right_eye_x + eye_t, eye_top + eye_h),
    );

    let mouth_h = (4.8 * u).max(3.2);
    let mouth_pill_w = 10.5 * u;
    let mouth_gap = 1.6 * u;
    let mouth_dot_w = (2.2 * u).max(1.5);
    let total_mouth_w = mouth_pill_w + mouth_gap + mouth_dot_w;
    let mouth_left = base_c.x - total_mouth_w * 0.5 + mouth_dx;
    let mouth_top = base_c.y + 4.4 * u + mouth_dy;
    let mouth_pill_rect = Rect::from_min_size(
        Pos2::new(mouth_left, mouth_top),
        Vec2::new(mouth_pill_w, mouth_h),
    );
    let mouth_stroke = (1.45 * u).clamp(1.0, 2.8);
    let mouth_cap = (mouth_h * 0.5).round().clamp(1.0, 16.0) as u8;
    let mouth_dot_rect = Rect::from_min_size(
        Pos2::new(mouth_left + mouth_pill_w + mouth_gap, mouth_top),
        Vec2::new(mouth_dot_w, mouth_h),
    );
    let dot_cap = (mouth_dot_w * 0.5).round().clamp(1.0, 12.0) as u8;

    // Soft luminous aura beneath mascot eyes.
    if stem_h > 0.5 {
        paint_eye_glow_rect(stem_rect, CornerRadius::same(eye_cap));
    }
    paint_eye_glow_rect(foot_rect, CornerRadius::same(eye_cap));
    paint_eye_glow_rect(right_eye_rect, CornerRadius::same(eye_cap));

    if let Some(m) = music {
        // Music mode: 3 animated vertical equalizer pills remain strictly upright (not rotated).
        let max_bar_h = (7.2 * u).max(4.4);
        let min_bar_h = (2.6 * u).max(2.0);
        let eq_bar_w = ((mouth_pill_w - 2.4 * u) / 3.0).clamp(1.6, 3.2 * u);
        let eq_gap = ((mouth_pill_w - eq_bar_w * 3.0) * 0.5).max(1.1 * u);
        let eq_cy = mouth_pill_rect.center().y;
        let eq_cap = (eq_bar_w * 0.5).round().clamp(1.0, 12.0) as u8;
        let eq_bars: [Rect; 3] = std::array::from_fn(|i| {
            let frac = m.bars[i].clamp(0.18, 1.0);
            let bh = min_bar_h + (max_bar_h - min_bar_h) * frac;
            let bx = mouth_left + i as f32 * (eq_bar_w + eq_gap);
            Rect::from_center_size(
                Pos2::new(bx + eq_bar_w * 0.5, eq_cy),
                Vec2::new(eq_bar_w, bh),
            )
        });
        let right_dot_h = min_bar_h + (max_bar_h * 0.86 - min_bar_h) * m.dot.clamp(0.25, 1.0);
        let right_bar = Rect::from_center_size(
            Pos2::new(
                mouth_left + mouth_pill_w + mouth_gap + mouth_dot_w * 0.5,
                eq_cy,
            ),
            Vec2::new(mouth_dot_w.max(eq_bar_w * 0.88), right_dot_h),
        );
        let right_cap = (right_bar.width() * 0.5).round().clamp(1.0, 12.0) as u8;
        for r in eq_bars {
            paint_static_glow_rect(r, CornerRadius::same(eq_cap));
        }
        paint_static_glow_rect(right_bar, CornerRadius::same(right_cap));
        for r in eq_bars {
            painter.rect_filled(r, CornerRadius::same(eq_cap), color);
        }
        painter.rect_filled(right_bar, CornerRadius::same(right_cap), color);
    } else {
        if let Some(gc) = glow_color {
            painter.rect_stroke(
                mouth_pill_rect.expand(1.2 * u),
                CornerRadius::same(mouth_cap.saturating_add(1)),
                Stroke::new(
                    mouth_stroke + 1.8 * u,
                    Color32::from_rgba_unmultiplied(
                        gc.r(),
                        gc.g(),
                        gc.b(),
                        (gc.a() as f32 * 0.16) as u8,
                    ),
                ),
                egui::StrokeKind::Middle,
            );
        }
        paint_static_glow_rect(mouth_dot_rect, CornerRadius::same(dot_cap));
    }

    // Left eye ("L"): crisp rounded stem + foot (rotates independently of bars).
    if stem_h > 0.5 {
        paint_mascot_rect(
            painter,
            stem_rect,
            CornerRadius {
                nw: eye_cap,
                ne: eye_cap,
                sw: 0,
                se: 0,
            },
            color,
            eye_pivot,
            tilt_rad,
            sin_a,
            cos_a,
            scale_y,
            nod_drop,
        );
        paint_mascot_rect(
            painter,
            foot_rect,
            CornerRadius {
                nw: 0,
                ne: eye_cap,
                sw: eye_cap,
                se: eye_cap,
            },
            color,
            eye_pivot,
            tilt_rad,
            sin_a,
            cos_a,
            scale_y,
            nod_drop,
        );
    } else {
        paint_mascot_rect(
            painter,
            foot_rect,
            CornerRadius::same(eye_cap),
            color,
            eye_pivot,
            tilt_rad,
            sin_a,
            cos_a,
            scale_y,
            nod_drop,
        );
    }

    // Right eye ("I"): vertical rounded capsule (rotates with left eye).
    paint_mascot_rect(
        painter,
        right_eye_rect,
        CornerRadius::same(eye_cap),
        color,
        eye_pivot,
        tilt_rad,
        sin_a,
        cos_a,
        scale_y,
        nod_drop,
    );

    if music.is_none() {
        // Idle mouth: hollow horizontal pill + solid vertical pill on the right.
        painter.rect_stroke(
            mouth_pill_rect,
            CornerRadius::same(mouth_cap),
            Stroke::new(mouth_stroke, color),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(mouth_dot_rect, CornerRadius::same(dot_cap), color);
    }
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    // Unified single-weight optical stroke across overlay controls, Settings nav, and window chrome.
    let stroke_w = (s * 0.095).clamp(1.35, 1.75);
    let stroke = Stroke::new(stroke_w, color);

    match kind {
        IconKind::Home => {
            let peak = Pos2::new(c.x, c.y - s * 0.34);
            let eaves_l = Pos2::new(c.x - s * 0.36, c.y - s * 0.02);
            let eaves_r = Pos2::new(c.x + s * 0.36, c.y - s * 0.02);
            painter.line_segment([eaves_l, peak], stroke);
            painter.line_segment([peak, eaves_r], stroke);
            let body = Rect::from_min_max(
                Pos2::new(c.x - s * 0.25, c.y - s * 0.04),
                Pos2::new(c.x + s * 0.25, c.y + s * 0.34),
            );
            painter.rect_stroke(
                body,
                CornerRadius::same((s * 0.08).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        IconKind::Battery => {
            let body = Rect::from_center_size(
                Pos2::new(c.x - s * 0.04, c.y),
                Vec2::new(s * 0.68, s * 0.44),
            );
            painter.rect_stroke(
                body,
                CornerRadius::same((s * 0.10).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            let fill_w = (body.width() - stroke_w * 3.0).max(2.0) * 0.65;
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(body.left() + stroke_w * 1.4, body.top() + stroke_w * 1.4),
                    Vec2::new(fill_w, (body.height() - stroke_w * 2.8).max(1.5)),
                ),
                CornerRadius::same(1),
                color,
            );
            let tip = Rect::from_center_size(
                Pos2::new(body.right() + s * 0.07, c.y),
                Vec2::new(s * 0.09, s * 0.20),
            );
            painter.rect_filled(tip, CornerRadius::same(1), color);
        }
        IconKind::Controls => {
            for (dy, knob_x) in [(-0.22_f32, -0.12_f32), (0.0, 0.16), (0.22, -0.05)] {
                let y = c.y + dy * s;
                painter.line_segment(
                    [Pos2::new(c.x - s * 0.34, y), Pos2::new(c.x + s * 0.34, y)],
                    stroke,
                );
                painter.circle_filled(Pos2::new(c.x + knob_x * s, y), s * 0.10, color);
            }
        }
        IconKind::Screenshot => {
            let frame = Rect::from_center_size(c, Vec2::new(s * 0.68, s * 0.52));
            painter.rect_stroke(
                frame,
                CornerRadius::same((s * 0.12) as u8),
                stroke,
                egui::StrokeKind::Outside,
            );
            painter.circle_stroke(
                Pos2::new(frame.center().x, frame.center().y),
                s * 0.13,
                stroke,
            );
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(frame.left() + s * 0.16, frame.top() + s * 0.03),
                    Vec2::new(s * 0.14, s * 0.06),
                ),
                CornerRadius::same(1),
                color,
            );
        }
        IconKind::Volume | IconKind::Muted => {
            let back = Rect::from_min_max(
                Pos2::new(c.x - s * 0.34, c.y - s * 0.13),
                Pos2::new(c.x - s * 0.16, c.y + s * 0.13),
            );
            painter.rect_filled(back, CornerRadius::same(1), color);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - s * 0.18, c.y - s * 0.13),
                    Pos2::new(c.x + s * 0.04, c.y - s * 0.32),
                    Pos2::new(c.x + s * 0.04, c.y + s * 0.32),
                    Pos2::new(c.x - s * 0.18, c.y + s * 0.13),
                ],
                color,
                Stroke::NONE,
            ));
            if kind == IconKind::Muted {
                let x0 = c.x + s * 0.15;
                let x1 = c.x + s * 0.39;
                let r = s * 0.13;
                painter.line_segment([Pos2::new(x0, c.y - r), Pos2::new(x1, c.y + r)], stroke);
                painter.line_segment([Pos2::new(x1, c.y - r), Pos2::new(x0, c.y + r)], stroke);
            } else {
                let origin = Pos2::new(c.x + s * 0.02, c.y);
                for (i, rad) in [s * 0.21, s * 0.34].iter().enumerate() {
                    let spread = if i == 0 { 0.56f32 } else { 0.64f32 };
                    let pts: Vec<Pos2> = (0..=6)
                        .map(|step| {
                            let a = -spread + (step as f32 / 6.0) * (spread * 2.0);
                            origin + Vec2::new(a.cos() * *rad, a.sin() * *rad)
                        })
                        .collect();
                    painter.add(egui::Shape::line(pts, stroke));
                }
            }
        }
        IconKind::Sun => {
            painter.circle_stroke(c, s * 0.20, stroke);
            for i in 0..8 {
                let a = i as f32 * PI * 0.25;
                let (sin_a, cos_a) = a.sin_cos();
                painter.line_segment(
                    [
                        Pos2::new(c.x + cos_a * s * 0.30, c.y + sin_a * s * 0.30),
                        Pos2::new(c.x + cos_a * s * 0.42, c.y + sin_a * s * 0.42),
                    ],
                    stroke,
                );
            }
        }
        IconKind::Wifi => {
            let dot = Pos2::new(c.x, c.y + s * 0.28);
            painter.circle_filled(dot, (s * 0.08).max(1.2), color);
            for rad in [s * 0.28, s * 0.50] {
                let pts: Vec<Pos2> = (-4..=4)
                    .map(|i| {
                        let a =
                            -FRAC_PI_2 + (i as f32 / 4.0) * (std::f32::consts::FRAC_PI_4 * 1.15);
                        dot + Vec2::new(a.cos() * rad, a.sin() * rad)
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, stroke));
            }
        }
        IconKind::Bluetooth => {
            let top = Pos2::new(c.x, c.y - s * 0.38);
            let bot = Pos2::new(c.x, c.y + s * 0.38);
            let r = s * 0.24;
            let upper_pt = Pos2::new(c.x + r, c.y - s * 0.16);
            let lower_pt = Pos2::new(c.x + r, c.y + s * 0.16);
            let left_top = Pos2::new(c.x - r, c.y - s * 0.16);
            let left_bot = Pos2::new(c.x - r, c.y + s * 0.16);
            painter.line_segment([top, bot], stroke);
            painter.line_segment([top, upper_pt], stroke);
            painter.line_segment([upper_pt, left_bot], stroke);
            painter.line_segment([left_top, lower_pt], stroke);
            painter.line_segment([lower_pt, bot], stroke);
        }
        IconKind::Moon => {
            let r_out = s * 0.37;
            let bite = Vec2::new(s * 0.14, -s * 0.10);
            let r_in = s * 0.30;
            let d = bite.length();
            let alpha = bite.y.atan2(bite.x);
            let cos_phi =
                ((r_out * r_out + d * d - r_in * r_in) / (2.0 * r_out * d)).clamp(-0.98, 0.98);
            let phi = cos_phi.acos();
            let a_start = alpha + phi;
            let a_end = alpha + std::f32::consts::TAU - phi;
            let steps = 18usize;
            let mut mesh = Mesh::default();
            let d2_r2 = d * d - r_in * r_in;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = a_start + (a_end - a_start) * t;
                let dir = Vec2::new(a.cos(), a.sin());
                let p_out = c + dir * r_out;
                let dot = dir.dot(bite);
                let disc = (dot * dot - d2_r2).max(0.0);
                let t_in = (dot + disc.sqrt()).clamp(0.0, r_out);
                let p_in = c + dir * t_in;
                mesh.vertices.push(Vertex {
                    pos: p_out,
                    uv: WHITE_UV,
                    color,
                });
                mesh.vertices.push(Vertex {
                    pos: p_in,
                    uv: WHITE_UV,
                    color,
                });
            }
            for i in 0..steps {
                let b = (i * 2) as u32;
                mesh.add_triangle(b, b + 1, b + 2);
                mesh.add_triangle(b + 1, b + 3, b + 2);
            }
            painter.add(Shape::mesh(mesh));
        }
        IconKind::Microphone => {
            let capsule = Rect::from_center_size(
                Pos2::new(c.x, c.y - s * 0.12),
                Vec2::new(s * 0.23, s * 0.40),
            );
            painter.rect_filled(
                capsule,
                CornerRadius::same((s * 0.12).ceil().max(2.0) as u8),
                color,
            );
            let cradle_c = Pos2::new(c.x, c.y - s * 0.04);
            let cradle_r = s * 0.23;
            let arc: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let a = 0.08 + (i as f32 / 10.0) * (PI - 0.16);
                    cradle_c + Vec2::new(a.cos() * cradle_r, a.sin() * cradle_r)
                })
                .collect();
            painter.add(Shape::line(arc, stroke));
            painter.line_segment(
                [
                    Pos2::new(c.x, cradle_c.y + cradle_r),
                    Pos2::new(c.x, c.y + s * 0.34),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.14, c.y + s * 0.34),
                    Pos2::new(c.x + s * 0.14, c.y + s * 0.34),
                ],
                stroke,
            );
        }
        IconKind::Crop => {
            let tl = Pos2::new(c.x - s * 0.26, c.y - s * 0.26);
            let tr = Pos2::new(c.x + s * 0.08, c.y - s * 0.26);
            let bl = Pos2::new(c.x - s * 0.26, c.y + s * 0.08);
            let br = Pos2::new(c.x + s * 0.26, c.y + s * 0.26);
            let ir = Pos2::new(c.x + s * 0.26, c.y - s * 0.08);
            let ib = Pos2::new(c.x - s * 0.08, c.y + s * 0.26);
            painter.line_segment([bl, tl], stroke);
            painter.line_segment([tl, tr], stroke);
            painter.line_segment([ir, br], stroke);
            painter.line_segment([br, ib], stroke);
        }
        IconKind::Monitor => {
            painter.rect_stroke(
                Rect::from_center_size(
                    Pos2::new(c.x, c.y - s * 0.06),
                    Vec2::new(s * 0.74, s * 0.50),
                ),
                CornerRadius::same((s * 0.08).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y + s * 0.19),
                    Pos2::new(c.x, c.y + s * 0.34),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.20, c.y + s * 0.34),
                    Pos2::new(c.x + s * 0.20, c.y + s * 0.34),
                ],
                stroke,
            );
        }
        IconKind::Record => {
            painter.circle_filled(c, s * 0.28, color);
        }
        IconKind::Stop => {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::splat(s * 0.48)),
                CornerRadius::same(2),
                color,
            );
        }
        IconKind::Power => {
            // IEC 60417-5009 Power symbol: open ring + top vertical stem
            let r = s * 0.34;
            let pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.0;
                    let ang = -std::f32::consts::FRAC_PI_2 + 0.52 + t * (std::f32::consts::TAU - 1.04);
                    Pos2::new(c.x + ang.cos() * r, c.y + ang.sin() * r)
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
            painter.line_segment(
                [Pos2::new(c.x, c.y - r * 1.05), Pos2::new(c.x, c.y - r * 0.1)],
                stroke,
            );
        }
        IconKind::Dot => {
            painter.circle_filled(c, s * 0.36, color);
        }
        IconKind::ChevronLeft => {
            let tip = Pos2::new(c.x - s * 0.17, c.y);
            let top = Pos2::new(c.x + s * 0.15, c.y - s * 0.26);
            let bot = Pos2::new(c.x + s * 0.15, c.y + s * 0.26);
            painter.line_segment([top, tip], stroke);
            painter.line_segment([tip, bot], stroke);
        }
        IconKind::ChevronRight => {
            let tip = Pos2::new(c.x + s * 0.17, c.y);
            let top = Pos2::new(c.x - s * 0.15, c.y - s * 0.26);
            let bot = Pos2::new(c.x - s * 0.15, c.y + s * 0.26);
            painter.line_segment([top, tip], stroke);
            painter.line_segment([tip, bot], stroke);
        }
        IconKind::Close => {
            let r = s * 0.28;
            painter.line_segment(
                [Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + r, c.y - r), Pos2::new(c.x - r, c.y + r)],
                stroke,
            );
        }
        IconKind::Minimize => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.28, c.y + s * 0.08),
                    Pos2::new(c.x + s * 0.28, c.y + s * 0.08),
                ],
                stroke,
            );
        }
        IconKind::Maximize => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(s * 0.54));
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        IconKind::Restore => {
            let front = Rect::from_center_size(
                Pos2::new(c.x - s * 0.07, c.y + s * 0.07),
                Vec2::splat(s * 0.44),
            );
            let back_r = front.translate(Vec2::new(s * 0.14, -s * 0.14));
            painter.line_segment([back_r.left_top(), back_r.right_top()], stroke);
            painter.line_segment([back_r.right_top(), back_r.right_bottom()], stroke);
            painter.rect_stroke(
                front,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        IconKind::Settings => {
            let outer_r = s * 0.38;
            let inner_r = s * 0.17;
            let tooth_r = s * 0.46;
            painter.circle_stroke(c, outer_r * 0.78, stroke);
            painter.circle_filled(c, inner_r * 0.55, color);
            for i in 0..8 {
                let ang = (i as f32) * (PI * 0.25);
                let (sin_a, cos_a) = ang.sin_cos();
                let p0 = Pos2::new(c.x + outer_r * 0.78 * cos_a, c.y + outer_r * 0.78 * sin_a);
                let p1 = Pos2::new(c.x + tooth_r * cos_a, c.y + tooth_r * sin_a);
                painter.line_segment([p0, p1], Stroke::new(stroke_w * 1.15, color));
            }
        }
        IconKind::MusicNote => {
            let head = Pos2::new(c.x - s * 0.12, c.y + s * 0.22);
            let stem_top = Pos2::new(head.x + s * 0.14, c.y - s * 0.30);
            let stem_bot = Pos2::new(stem_top.x, head.y);
            painter.circle_filled(head, s * 0.16, color);
            painter.line_segment([stem_bot, stem_top], stroke);
            let flag_end = Pos2::new(stem_top.x + s * 0.22, stem_top.y + s * 0.14);
            painter.line_segment([stem_top, flag_end], Stroke::new(stroke_w * 1.15, color));
        }
        IconKind::TodoCheck => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(s * 0.76));
            painter.rect_stroke(
                box_rect,
                CornerRadius::same((s * 0.18).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            let p1 = Pos2::new(c.x - s * 0.20, c.y + s * 0.02);
            let p2 = Pos2::new(c.x - s * 0.04, c.y + s * 0.18);
            let p3 = Pos2::new(c.x + s * 0.22, c.y - s * 0.16);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        IconKind::Calendar => {
            let box_rect = Rect::from_center_size(
                Pos2::new(c.x, c.y + s * 0.05),
                Vec2::new(s * 0.76, s * 0.68),
            );
            painter.rect_stroke(
                box_rect,
                CornerRadius::same((s * 0.14).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            let bar_y = box_rect.top() + s * 0.20;
            painter.line_segment(
                [
                    Pos2::new(box_rect.left(), bar_y),
                    Pos2::new(box_rect.right(), bar_y),
                ],
                stroke,
            );
            let pin_top = box_rect.top() - s * 0.10;
            let pin_bot = box_rect.top() + s * 0.05;
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.18, pin_top),
                    Pos2::new(c.x - s * 0.18, pin_bot),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.18, pin_top),
                    Pos2::new(c.x + s * 0.18, pin_bot),
                ],
                stroke,
            );
        }
        IconKind::Timer => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.12, c.y - s * 0.42),
                    Pos2::new(c.x + s * 0.12, c.y - s * 0.42),
                ],
                stroke,
            );
            painter.circle_stroke(Pos2::new(c.x, c.y + s * 0.04), s * 0.33, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y + s * 0.04),
                    Pos2::new(c.x + s * 0.16, c.y - s * 0.10),
                ],
                stroke,
            );
        }
        IconKind::Clock => {
            painter.circle_stroke(c, s * 0.36, stroke);
            painter.line_segment([c, Pos2::new(c.x, c.y - s * 0.20)], stroke);
            painter.line_segment([c, Pos2::new(c.x + s * 0.16, c.y + s * 0.04)], stroke);
        }
        IconKind::Sliders => {
            let lx = c.x - s * 0.34;
            let rx = c.x + s * 0.34;
            for (dy, knob_t) in [(-0.24_f32, 0.32_f32), (0.0, 0.70), (0.24, 0.44)] {
                let y = c.y + s * dy;
                painter.line_segment([Pos2::new(lx, y), Pos2::new(rx, y)], stroke);
                let kx = lx + (rx - lx) * knob_t;
                painter.circle_filled(Pos2::new(kx, y), (s * 0.10).max(1.8), color);
            }
        }
        IconKind::Bell => {
            let dome = Rect::from_center_size(
                Pos2::new(c.x, c.y - s * 0.04),
                Vec2::new(s * 0.56, s * 0.58),
            );
            painter.rect_stroke(
                dome,
                CornerRadius {
                    nw: (s * 0.26).round() as u8,
                    ne: (s * 0.26).round() as u8,
                    sw: 2,
                    se: 2,
                },
                stroke,
                egui::StrokeKind::Inside,
            );
            let brim_y = dome.bottom() + s * 0.03;
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.36, brim_y),
                    Pos2::new(c.x + s * 0.36, brim_y),
                ],
                stroke,
            );
            painter.circle_filled(
                Pos2::new(c.x, brim_y + s * 0.13),
                (s * 0.09).max(1.3),
                color,
            );
        }
        IconKind::Cpu => {
            let body = Rect::from_center_size(c, Vec2::splat(s * 0.52));
            painter.rect_stroke(
                body,
                CornerRadius::same((s * 0.10).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::splat(s * 0.20)),
                CornerRadius::same(1),
                color,
            );
            let p_len = s * 0.13;
            for delta in [-s * 0.12, s * 0.12] {
                painter.line_segment(
                    [
                        Pos2::new(c.x + delta, body.top()),
                        Pos2::new(c.x + delta, body.top() - p_len),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + delta, body.bottom()),
                        Pos2::new(c.x + delta, body.bottom() + p_len),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(body.left(), c.y + delta),
                        Pos2::new(body.left() - p_len, c.y + delta),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(body.right(), c.y + delta),
                        Pos2::new(body.right() + p_len, c.y + delta),
                    ],
                    stroke,
                );
            }
        }
        IconKind::Gpu => {
            let board = Rect::from_center_size(c, Vec2::new(s * 0.78, s * 0.52));
            painter.rect_stroke(
                board,
                CornerRadius::same((s * 0.10).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_stroke(
                Pos2::new(c.x - s * 0.16, c.y),
                s * 0.14,
                Stroke::new((stroke_w * 0.9).max(1.0), color),
            );
            painter.circle_stroke(
                Pos2::new(c.x + s * 0.16, c.y),
                s * 0.14,
                Stroke::new((stroke_w * 0.9).max(1.0), color),
            );
            painter.line_segment(
                [
                    Pos2::new(board.left() - s * 0.08, board.top()),
                    Pos2::new(board.left() - s * 0.08, board.bottom() + s * 0.12),
                ],
                stroke,
            );
        }
        IconKind::Thermometer => {
            let bulb = Pos2::new(c.x, c.y + s * 0.24);
            painter.circle_filled(bulb, s * 0.15, color);
            let stem = Rect::from_min_max(
                Pos2::new(c.x - s * 0.09, c.y - s * 0.36),
                Pos2::new(c.x + s * 0.09, bulb.y),
            );
            painter.rect_stroke(
                stem,
                CornerRadius::same((s * 0.09).round().max(1.0) as u8),
                Stroke::new((stroke_w * 0.9).max(1.0), color),
                egui::StrokeKind::Outside,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.14), bulb],
                Stroke::new((stroke_w * 0.9).max(1.0), color),
            );
        }
        IconKind::Memory => {
            let stick = Rect::from_center_size(c, Vec2::new(s * 0.78, s * 0.44));
            painter.rect_stroke(
                stick,
                CornerRadius::same((s * 0.08).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            for dx in [-s * 0.20, 0.0, s * 0.20] {
                painter.rect_filled(
                    Rect::from_center_size(
                        Pos2::new(c.x + dx, c.y - s * 0.02),
                        Vec2::new(s * 0.11, s * 0.20),
                    ),
                    CornerRadius::same(1),
                    color,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + dx, stick.bottom()),
                        Pos2::new(c.x + dx, stick.bottom() + s * 0.12),
                    ],
                    stroke,
                );
            }
        }
        IconKind::Disk => {
            let drive = Rect::from_center_size(c, Vec2::new(s * 0.68, s * 0.72));
            painter.rect_stroke(
                drive,
                CornerRadius::same((s * 0.14).round() as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.circle_stroke(
                Pos2::new(c.x, c.y - s * 0.08),
                s * 0.16,
                Stroke::new((stroke_w * 0.85).max(1.0), color),
            );
            painter.circle_filled(
                Pos2::new(c.x + s * 0.16, drive.bottom() - s * 0.13),
                (s * 0.06).max(1.1),
                color,
            );
        }
        IconKind::ArrowUp => {
            let top = Pos2::new(c.x, c.y - s * 0.30);
            let bot = Pos2::new(c.x, c.y + s * 0.30);
            painter.line_segment([bot, top], stroke);
            painter.line_segment([top, Pos2::new(c.x - s * 0.20, c.y - s * 0.08)], stroke);
            painter.line_segment([top, Pos2::new(c.x + s * 0.20, c.y - s * 0.08)], stroke);
        }
        IconKind::ArrowDown => {
            let top = Pos2::new(c.x, c.y - s * 0.30);
            let bot = Pos2::new(c.x, c.y + s * 0.30);
            painter.line_segment([top, bot], stroke);
            painter.line_segment([bot, Pos2::new(c.x - s * 0.20, c.y + s * 0.08)], stroke);
            painter.line_segment([bot, Pos2::new(c.x + s * 0.20, c.y + s * 0.08)], stroke);
        }
        IconKind::Info => {
            painter.circle_stroke(c, s * 0.38, stroke);
            painter.circle_filled(Pos2::new(c.x, c.y - s * 0.16), (s * 0.06).max(1.1), color);
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - s * 0.02),
                    Pos2::new(c.x, c.y + s * 0.20),
                ],
                stroke,
            );
        }
        IconKind::Play => {
            let half_h = s * 0.34;
            let left = c.x - s * 0.22;
            let right = c.x + s * 0.30;
            let pts = vec![
                Pos2::new(left, c.y - half_h),
                Pos2::new(right, c.y),
                Pos2::new(left, c.y + half_h),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Pause => {
            let bar_w = (s * 0.18).max(2.0);
            let bar_h = s * 0.66;
            let gap = s * 0.13;
            let r = CornerRadius::same(1);
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - gap, c.y), Vec2::new(bar_w, bar_h)),
                r,
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + gap, c.y), Vec2::new(bar_w, bar_h)),
                r,
                color,
            );
        }
        IconKind::Previous => {
            let bar_w = (s * 0.13).max(1.8);
            let bar_h = s * 0.56;
            let bar_x = c.x - s * 0.26;
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(bar_x, c.y), Vec2::new(bar_w, bar_h)),
                CornerRadius::same(1),
                color,
            );
            let half_h = s * 0.28;
            let tip_x = bar_x + bar_w * 0.4;
            let base_x = c.x + s * 0.28;
            let pts = vec![
                Pos2::new(base_x, c.y - half_h),
                Pos2::new(tip_x, c.y),
                Pos2::new(base_x, c.y + half_h),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Next => {
            let bar_w = (s * 0.13).max(1.8);
            let bar_h = s * 0.56;
            let bar_x = c.x + s * 0.26;
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(bar_x, c.y), Vec2::new(bar_w, bar_h)),
                CornerRadius::same(1),
                color,
            );
            let half_h = s * 0.28;
            let base_x = c.x - s * 0.28;
            let tip_x = bar_x - bar_w * 0.4;
            let pts = vec![
                Pos2::new(base_x, c.y - half_h),
                Pos2::new(tip_x, c.y),
                Pos2::new(base_x, c.y + half_h),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Shuffle => {
            let lx = c.x - s * 0.32;
            let rx = c.x + s * 0.32;
            let ty = c.y - s * 0.20;
            let by = c.y + s * 0.20;
            painter.line_segment([Pos2::new(lx, by), Pos2::new(rx, ty)], stroke);
            painter.line_segment([Pos2::new(lx, ty), Pos2::new(rx, by)], stroke);
            let ah = s * 0.13;
            painter.line_segment(
                [Pos2::new(rx - ah, ty - ah * 0.2), Pos2::new(rx, ty)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(rx - ah * 0.2, ty + ah), Pos2::new(rx, ty)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(rx - ah * 0.2, by - ah), Pos2::new(rx, by)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(rx - ah, by + ah * 0.2), Pos2::new(rx, by)],
                stroke,
            );
        }
        IconKind::Repeat | IconKind::RepeatOne => {
            let lx = c.x - s * 0.32;
            let rx = c.x + s * 0.32;
            let ty = c.y - s * 0.20;
            let by = c.y + s * 0.20;
            painter.line_segment([Pos2::new(lx, ty), Pos2::new(rx, ty)], stroke);
            painter.line_segment([Pos2::new(lx, ty), Pos2::new(lx, c.y - s * 0.02)], stroke);
            painter.line_segment([Pos2::new(rx, by), Pos2::new(lx, by)], stroke);
            painter.line_segment([Pos2::new(rx, by), Pos2::new(rx, c.y + s * 0.02)], stroke);
            let ah = s * 0.13;
            painter.line_segment([Pos2::new(rx - ah, ty - ah), Pos2::new(rx, ty)], stroke);
            painter.line_segment([Pos2::new(rx - ah, ty + ah), Pos2::new(rx, ty)], stroke);
            painter.line_segment([Pos2::new(lx + ah, by - ah), Pos2::new(lx, by)], stroke);
            painter.line_segment([Pos2::new(lx + ah, by + ah), Pos2::new(lx, by)], stroke);
            if kind == IconKind::RepeatOne {
                painter.text(
                    c,
                    egui::Align2::CENTER_CENTER,
                    "1",
                    egui::FontId::proportional((s * 0.42).max(8.0)),
                    color,
                );
            }
        }
        IconKind::Discord => {
            // Gamepad / Clyde hood silhouette: top ear bumps + arched visor + lower grip flares.
            let crown_r = CornerRadius::same((s * 0.14).round().max(2.0) as u8);
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(c.x - s * 0.16, c.y - s * 0.14),
                    Vec2::new(s * 0.26, s * 0.24),
                ),
                crown_r,
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(c.x + s * 0.16, c.y - s * 0.14),
                    Vec2::new(s * 0.26, s * 0.24),
                ),
                crown_r,
                color,
            );
            let visor = Rect::from_center_size(
                Pos2::new(c.x, c.y + s * 0.01),
                Vec2::new(s * 0.78, s * 0.44),
            );
            painter.rect_filled(visor, CornerRadius::same((s * 0.20).round() as u8), color);
            for side in [-1.0f32, 1.0f32] {
                painter.add(Shape::convex_polygon(
                    vec![
                        Pos2::new(c.x + side * s * 0.10, c.y + s * 0.14),
                        Pos2::new(c.x + side * s * 0.37, c.y + s * 0.08),
                        Pos2::new(c.x + side * s * 0.33, c.y + s * 0.29),
                        Pos2::new(c.x + side * s * 0.17, c.y + s * 0.30),
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
            let luma = 0.299 * f32::from(color.r())
                + 0.587 * f32::from(color.g())
                + 0.114 * f32::from(color.b());
            let eye_bg = if luma > 130.0 {
                Color32::from_rgb(20, 22, 32)
            } else {
                Color32::from_rgb(244, 246, 250)
            };
            let eye_r = CornerRadius::same((s * 0.07).ceil().max(2.0) as u8);
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(c.x - s * 0.16, c.y + s * 0.02),
                    Vec2::new(s * 0.13, s * 0.17),
                ),
                eye_r,
                eye_bg,
            );
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(c.x + s * 0.16, c.y + s * 0.02),
                    Vec2::new(s * 0.13, s * 0.17),
                ),
                eye_r,
                eye_bg,
            );
        }
        IconKind::Headphones => {
            let band_c = Pos2::new(c.x, c.y + s * 0.04);
            let band_r = s * 0.32;
            let band: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = PI + (i as f32 / 12.0) * PI;
                    band_c + Vec2::new(a.cos() * band_r, a.sin() * band_r)
                })
                .collect();
            painter.add(Shape::line(band, Stroke::new(stroke_w, color)));
            let cup_r = CornerRadius::same((s * 0.07).ceil().max(2.0) as u8);
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(c.x - s * 0.30, c.y + s * 0.15),
                    Vec2::new(s * 0.15, s * 0.28),
                ),
                cup_r,
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(c.x + s * 0.30, c.y + s * 0.15),
                    Vec2::new(s * 0.15, s * 0.28),
                ),
                cup_r,
                color,
            );
        }
        IconKind::Refresh => {
            let rad = s * 0.34;
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -0.35 + (i as f32 / 14.0) * (std::f32::consts::TAU * 0.78);
                    c + Vec2::new(a.cos() * rad, a.sin() * rad)
                })
                .collect();
            let tip = *pts.last().unwrap_or(&c);
            painter.add(egui::Shape::line(pts, stroke));
            let arrow = vec![
                tip + Vec2::new(-s * 0.04, -s * 0.20),
                tip + Vec2::new(s * 0.18, s * 0.04),
                tip + Vec2::new(-s * 0.12, s * 0.14),
            ];
            painter.add(egui::Shape::convex_polygon(arrow, color, Stroke::NONE));
        }
        IconKind::Camera => {
            painter.rect_stroke(
                Rect::from_center_size(
                    Pos2::new(c.x, c.y + s * 0.04),
                    Vec2::new(s * 0.78, s * 0.54),
                ),
                CornerRadius::same((s * 0.12).round().max(2.0) as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(c.x - s * 0.18, c.y - s * 0.25),
                    Vec2::new(s * 0.28, s * 0.13),
                ),
                CornerRadius::same(1),
                color,
            );
            painter.circle_stroke(Pos2::new(c.x, c.y + s * 0.04), s * 0.15, stroke);
            painter.circle_filled(Pos2::new(c.x, c.y + s * 0.04), (s * 0.06).max(1.0), color);
        }
        IconKind::Spark => {
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.38),
                Pos2::new(c.x + s * 0.08, c.y - s * 0.08),
                Pos2::new(c.x + s * 0.38, c.y),
                Pos2::new(c.x + s * 0.08, c.y + s * 0.08),
                Pos2::new(c.x, c.y + s * 0.38),
                Pos2::new(c.x - s * 0.08, c.y + s * 0.08),
                Pos2::new(c.x - s * 0.38, c.y),
                Pos2::new(c.x - s * 0.08, c.y - s * 0.08),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Heart => {
            painter.circle_filled(Pos2::new(c.x - s * 0.14, c.y - s * 0.10), s * 0.18, color);
            painter.circle_filled(Pos2::new(c.x + s * 0.14, c.y - s * 0.10), s * 0.18, color);
            let pts = vec![
                Pos2::new(c.x - s * 0.30, c.y - s * 0.04),
                Pos2::new(c.x + s * 0.30, c.y - s * 0.04),
                Pos2::new(c.x, c.y + s * 0.36),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Star => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let r = if i % 2 == 0 { s * 0.38 } else { s * 0.17 };
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                pts.push(c + Vec2::new(a.cos() * r, a.sin() * r));
            }
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Bolt => {
            let pts = vec![
                Pos2::new(c.x + s * 0.06, c.y - s * 0.38),
                Pos2::new(c.x - s * 0.22, c.y + s * 0.04),
                Pos2::new(c.x - s * 0.02, c.y + s * 0.04),
                Pos2::new(c.x - s * 0.10, c.y + s * 0.38),
                Pos2::new(c.x + s * 0.24, c.y - s * 0.08),
                Pos2::new(c.x + s * 0.02, c.y - s * 0.08),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Flame => {
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.38),
                Pos2::new(c.x + s * 0.24, c.y - s * 0.02),
                Pos2::new(c.x + s * 0.16, c.y + s * 0.24),
                Pos2::new(c.x, c.y + s * 0.36),
                Pos2::new(c.x - s * 0.18, c.y + s * 0.20),
                Pos2::new(c.x - s * 0.22, c.y - s * 0.06),
                Pos2::new(c.x - s * 0.06, c.y - s * 0.18),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Leaf => {
            let pts = vec![
                Pos2::new(c.x - s * 0.30, c.y + s * 0.24),
                Pos2::new(c.x - s * 0.14, c.y - s * 0.20),
                Pos2::new(c.x + s * 0.20, c.y - s * 0.30),
                Pos2::new(c.x + s * 0.30, c.y + s * 0.08),
                Pos2::new(c.x, c.y + s * 0.30),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.22, c.y + s * 0.18),
                    Pos2::new(c.x + s * 0.18, c.y - s * 0.22),
                ],
                Stroke::new(stroke_w * 0.8, Color32::WHITE),
            );
        }
        IconKind::Crown => {
            let pts = vec![
                Pos2::new(c.x - s * 0.34, c.y + s * 0.22),
                Pos2::new(c.x - s * 0.28, c.y - s * 0.20),
                Pos2::new(c.x - s * 0.10, c.y + s * 0.02),
                Pos2::new(c.x, c.y - s * 0.30),
                Pos2::new(c.x + s * 0.10, c.y + s * 0.02),
                Pos2::new(c.x + s * 0.28, c.y - s * 0.20),
                Pos2::new(c.x + s * 0.34, c.y + s * 0.22),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Gamepad => {
            let body = Rect::from_center_size(c, Vec2::new(s * 0.82, s * 0.50));
            painter.rect_stroke(
                body,
                CornerRadius::same((s * 0.22).round().max(3.0) as u8),
                stroke,
                egui::StrokeKind::Inside,
            );
            // Left D-pad cross.
            let dcx = c.x - s * 0.19;
            let dcy = c.y;
            let arm = s * 0.11;
            painter.line_segment(
                [Pos2::new(dcx - arm, dcy), Pos2::new(dcx + arm, dcy)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(dcx, dcy - arm), Pos2::new(dcx, dcy + arm)],
                stroke,
            );
            // Right face buttons.
            let dot_r = (s * 0.055).max(1.2);
            painter.circle_filled(Pos2::new(c.x + s * 0.15, c.y - s * 0.06), dot_r, color);
            painter.circle_filled(Pos2::new(c.x + s * 0.25, c.y + s * 0.05), dot_r, color);
        }
    }
}
