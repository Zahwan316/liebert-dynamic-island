use std::time::Duration;

use chrono::{Datelike, NaiveDate, Timelike};
use egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2,
};

use crate::clock::format_clock_with_date;
use crate::config::{
    Config, DesktopClockLayout, ThemeMode, WidgetCalendarLayout, WidgetControlsLayout,
    WidgetDateStyle, WidgetTheme, WidgetVisualizerLayout,
};
use crate::controls::{ControlsCommand, dispatch_widget_control, read_shared_snapshot};
use crate::ui::icons::{IconKind, paint_icon};

#[cfg_attr(windows, allow(dead_code))]
#[derive(Debug, Clone, Copy, Default)]
pub struct DesktopClockOutput {
    pub drag_delta: Option<Vec2>,
    pub drag_stopped: bool,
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
    fn resolve(config: &Config) -> Self {
        let [ar, ag, ab] = config.accent_color;
        let island_accent = Color32::from_rgb(ar, ag, ab);
        let island_light = config.theme_mode == ThemeMode::Light;
        let blur_alpha = if config.widget_blur_enabled {
            let s = config.widget_blur_strength.clamp(0.0, 1.0);
            (236.0 - s * 86.0).round() as u8
        } else {
            244
        };

        let (is_light, bg_rgb, accent, text_rgb) = match config.widget_theme {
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

        let bg = Color32::from_rgba_unmultiplied(bg_rgb[0], bg_rgb[1], bg_rgb[2], blur_alpha);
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

fn clock_card_size(config: &Config) -> Vec2 {
    let s = config.desktop_clock_scale.clamp(0.7, 1.8);
    let secs_extra = if config.desktop_clock_show_seconds {
        36.0
    } else {
        0.0
    };
    let ampm_extra = if config.clock_24h { 0.0 } else { 32.0 };
    let (w, h) = match config.desktop_clock_layout {
        DesktopClockLayout::Minimal => (
            204.0 + secs_extra + ampm_extra,
            if config.desktop_clock_show_date {
                86.0
            } else {
                64.0
            },
        ),
        DesktopClockLayout::Stacked => (
            156.0 + if config.clock_24h { 0.0 } else { 18.0 },
            if config.desktop_clock_show_date {
                156.0
            } else {
                128.0
            },
        ),
        DesktopClockLayout::SplitCard => (284.0 + secs_extra + ampm_extra, 86.0),
        DesktopClockLayout::Editorial => (
            246.0 + secs_extra + ampm_extra,
            if config.desktop_clock_show_date {
                102.0
            } else {
                82.0
            },
        ),
        DesktopClockLayout::CompactPill => (
            if config.desktop_clock_show_date {
                252.0
            } else {
                164.0
            } + secs_extra
                + ampm_extra,
            46.0,
        ),
        DesktopClockLayout::DateFocus => (256.0 + secs_extra, 112.0),
        DesktopClockLayout::GlassBanner => (310.0 + secs_extra + ampm_extra, 74.0),
        DesktopClockLayout::VerticalBadge => (148.0, 168.0),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

fn visualizer_card_size(config: &Config) -> Vec2 {
    let s = config.desktop_clock_scale.clamp(0.7, 1.8);
    let (w, h) = match config.widget_visualizer_layout {
        WidgetVisualizerLayout::BarsClassic => (240.0, 86.0),
        WidgetVisualizerLayout::MirrorWave => (252.0, 92.0),
        WidgetVisualizerLayout::OrbitalPulse => (156.0, 136.0),
        WidgetVisualizerLayout::MinimalPill => (216.0, 48.0),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

fn calendar_card_size(config: &Config) -> Vec2 {
    let s = config.desktop_clock_scale.clamp(0.7, 1.8);
    let (w, h) = match config.widget_calendar_layout {
        WidgetCalendarLayout::TodaySplit => (252.0, 96.0),
        WidgetCalendarLayout::MonthGrid => (248.0, 198.0),
        WidgetCalendarLayout::AgendaCompact => (252.0, 126.0),
        WidgetCalendarLayout::WeekStrip => (272.0, 84.0),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

fn controls_card_size(config: &Config) -> Vec2 {
    let s = config.desktop_clock_scale.clamp(0.7, 1.8);
    let (w, h) = match config.widget_controls_layout {
        WidgetControlsLayout::ControlDeck => (258.0, 150.0),
        WidgetControlsLayout::CompactToggles => (272.0, 74.0),
        WidgetControlsLayout::SliderFocus => (256.0, 122.0),
        WidgetControlsLayout::MinimalBar => (248.0, 52.0),
    };
    Vec2::new((w * s).round(), (h * s).round())
}

/// Estimates the logical widget size for all enabled desktop widgets.
pub fn estimate_desktop_clock_size(config: &Config) -> Vec2 {
    let gap = config.widget_gap.clamp(4.0, 24.0);
    let mut cards = Vec::new();
    if config.desktop_clock_enabled {
        cards.push(clock_card_size(config));
    }
    if config.widget_visualizer_enabled {
        cards.push(visualizer_card_size(config));
    }
    if config.widget_calendar_enabled {
        cards.push(calendar_card_size(config));
    }
    if config.widget_controls_enabled {
        cards.push(controls_card_size(config));
    }
    if cards.is_empty() {
        return clock_card_size(config);
    }
    if config.widget_stack_horizontal {
        let total_w: f32 =
            cards.iter().map(|c| c.x).sum::<f32>() + gap * (cards.len().saturating_sub(1) as f32);
        let max_h = cards.iter().map(|c| c.y).fold(0.0f32, f32::max);
        Vec2::new(total_w.round(), max_h.round())
    } else {
        let max_w = cards.iter().map(|c| c.x).fold(0.0f32, f32::max);
        let total_h: f32 =
            cards.iter().map(|c| c.y).sum::<f32>() + gap * (cards.len().saturating_sub(1) as f32);
        Vec2::new(max_w.round(), total_h.round())
    }
}

fn paint_widget_surface(
    p: &egui::Painter,
    rect: Rect,
    radius: CornerRadius,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
) {
    if config.desktop_clock_show_background {
        p.rect_filled(rect, radius, pal.bg);
        if config.widget_blur_enabled {
            let sheen_rect = Rect::from_min_max(
                rect.min + Vec2::new(10.0, 1.0),
                Pos2::new(rect.max.x - 10.0, rect.min.y + 2.2),
            );
            p.rect_filled(sheen_rect, CornerRadius::same(1), pal.sheen);
        }
        if !config.widget_remove_border {
            let stroke_col = if hovered && !config.desktop_clock_locked {
                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 120)
            } else {
                pal.border
            };
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, stroke_col),
                egui::StrokeKind::Inside,
            );
        }
    } else if hovered && !config.desktop_clock_locked {
        let hover_fill = if pal.is_light {
            Color32::from_rgba_unmultiplied(255, 255, 255, 36)
        } else {
            Color32::from_rgba_unmultiplied(16, 18, 24, 72)
        };
        p.rect_filled(rect, radius, hover_fill);
        if !config.widget_remove_border {
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(
                    1.0,
                    Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 120),
                ),
                egui::StrokeKind::Inside,
            );
        }
    }
}

/// Renders all enabled draggable desktop widgets and reports drag/hover events.
pub fn render_desktop_clock_ui(ui: &mut egui::Ui, config: &Config) -> DesktopClockOutput {
    let s = config.desktop_clock_scale.clamp(0.7, 1.8);
    let pal = WidgetPalette::resolve(config);
    let gap = config.widget_gap.clamp(4.0, 24.0);
    let canvas = ui.max_rect();

    let sense = if config.desktop_clock_locked {
        Sense::hover()
    } else {
        Sense::click_and_drag()
    };
    let mut bg_resp = ui.interact(canvas, ui.scope_id().with("desktop_widgets_drag"), sense);
    if !config.desktop_clock_locked {
        let cursor = if bg_resp.dragged() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        };
        bg_resp = bg_resp.on_hover_cursor(cursor);
    }
    let hovered = bg_resp.hovered() || bg_resp.dragged();

    if config.widget_visualizer_enabled {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }

    let mut cur_x = canvas.left();
    let mut cur_y = canvas.top();
    let mut next_rect = |sz: Vec2| -> Rect {
        if config.widget_stack_horizontal {
            let rect = Rect::from_min_size(Pos2::new(cur_x, canvas.top()), sz).shrink(2.0);
            cur_x += sz.x + gap;
            rect
        } else {
            let rect = Rect::from_min_size(Pos2::new(canvas.left(), cur_y), sz).shrink(2.0);
            cur_y += sz.y + gap;
            rect
        }
    };

    if config.desktop_clock_enabled {
        let rect = next_rect(clock_card_size(config));
        render_clock_widget(ui, rect, s, config, &pal, hovered);
    }
    if config.widget_visualizer_enabled {
        let rect = next_rect(visualizer_card_size(config));
        render_visualizer_widget(ui, rect, s, config, &pal, hovered);
    }
    if config.widget_calendar_enabled {
        let rect = next_rect(calendar_card_size(config));
        render_calendar_widget(ui, rect, s, config, &pal, hovered);
    }
    if config.widget_controls_enabled {
        let rect = next_rect(controls_card_size(config));
        render_controls_widget(ui, rect, s, config, &pal, hovered);
    }

    if hovered && !config.desktop_clock_locked {
        let dot_col = Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 180);
        ui.painter().circle_filled(
            Pos2::new(canvas.right() - 10.0 * s, canvas.top() + 10.0 * s),
            2.5 * s,
            dot_col,
        );
    }

    DesktopClockOutput {
        drag_delta: bg_resp.dragged().then(|| bg_resp.drag_delta()),
        drag_stopped: bg_resp.drag_stopped(),
    }
}

fn render_clock_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    s: f32,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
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

    let radius = CornerRadius::same(match config.desktop_clock_layout {
        DesktopClockLayout::CompactPill => (rect.height() * 0.5).round().clamp(10.0, 28.0) as u8,
        _ => (18.0 * s).round().clamp(10.0, 26.0) as u8,
    });
    let p = ui.painter();
    paint_widget_surface(p, rect, radius, config, pal, hovered);

    match config.desktop_clock_layout {
        DesktopClockLayout::Minimal => {
            let time_y = if config.desktop_clock_show_date {
                rect.center().y - 9.0 * s
            } else {
                rect.center().y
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
                    Pos2::new(rect.center().x, rect.center().y + 20.0 * s),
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
                if pal.is_light { Color32::WHITE } else { Color32::from_rgb(14, 16, 22) },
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
                    Pos2::new(rect.center().x, rect.bottom() - 14.0 * s),
                    Align2::CENTER_CENTER,
                    &date_line,
                    FontId::proportional(9.5 * s),
                    pal.muted,
                );
            }
        }
    }
}

fn render_visualizer_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    s: f32,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
) {
    let radius = CornerRadius::same(match config.widget_visualizer_layout {
        WidgetVisualizerLayout::MinimalPill => (rect.height() * 0.5).round().clamp(10.0, 26.0) as u8,
        _ => (18.0 * s).round().clamp(10.0, 26.0) as u8,
    });
    let p = ui.painter();
    paint_widget_surface(p, rect, radius, config, pal, hovered);
    let t = ui.input(|i| i.time) as f32;
    let inner = rect.shrink2(Vec2::new(14.0 * s, 10.0 * s));

    match config.widget_visualizer_layout {
        WidgetVisualizerLayout::BarsClassic => {
            p.text(
                Pos2::new(inner.left(), inner.top() + 7.0 * s),
                Align2::LEFT_CENTER,
                "AUDIO SPECTRUM",
                FontId::proportional(9.5 * s),
                pal.muted,
            );
            let bars = 18usize;
            let area = Rect::from_min_max(
                Pos2::new(inner.left(), inner.top() + 18.0 * s),
                inner.max,
            );
            let step = area.width() / bars as f32;
            let bw = (step * 0.58).max(3.0 * s);
            for i in 0..bars {
                let phase = t * 4.4 + (i as f32) * 0.55;
                let amp = (0.28 + 0.65 * (phase.sin() * 0.5 + 0.5) * ((t * 2.1 + i as f32).cos() * 0.35 + 0.65))
                    .clamp(0.14, 1.0);
                let bh = area.height() * amp;
                let bx = area.left() + (i as f32 + 0.5) * step;
                let bar_rect = Rect::from_min_max(
                    Pos2::new(bx - bw * 0.5, area.bottom() - bh),
                    Pos2::new(bx + bw * 0.5, area.bottom()),
                );
                let col = if i % 3 == 0 { pal.accent } else { pal.text };
                p.rect_filled(bar_rect, CornerRadius::same(2), col);
            }
        }
        WidgetVisualizerLayout::MirrorWave => {
            let bars = 22usize;
            let step = inner.width() / bars as f32;
            let bw = (step * 0.55).max(2.5 * s);
            for i in 0..bars {
                let phase = t * 5.0 + (i as f32) * 0.45;
                let amp = (0.20 + 0.78 * (phase.sin() * 0.5 + 0.5)).clamp(0.15, 0.96);
                let bh = inner.height() * amp;
                let bx = inner.left() + (i as f32 + 0.5) * step;
                let bar_rect = Rect::from_center_size(
                    Pos2::new(bx, inner.center().y),
                    Vec2::new(bw, bh),
                );
                p.rect_filled(bar_rect, CornerRadius::same(2), pal.accent);
            }
        }
        WidgetVisualizerLayout::OrbitalPulse => {
            let c = rect.center();
            let max_r = (rect.width().min(rect.height()) * 0.36).max(18.0);
            for ring in 0..3 {
                let pulse = ((t * 2.2 + ring as f32 * 0.6) % 1.0).clamp(0.0, 1.0);
                let r = max_r * (0.35 + pulse * 0.65);
                let alpha = ((1.0 - pulse) * 180.0).round() as u8;
                p.circle_stroke(
                    c,
                    r,
                    Stroke::new(
                        2.0 * s,
                        Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), alpha),
                    ),
                );
            }
            let beat = 8.0 * s + ((t * 5.2).sin() * 0.5 + 0.5) * 4.0 * s;
            p.circle_filled(c, beat, pal.accent);
        }
        WidgetVisualizerLayout::MinimalPill => {
            let bars = 12usize;
            let wave_w = inner.width() * 0.62;
            let step = wave_w / bars as f32;
            let bw = (step * 0.55).max(2.5 * s);
            for i in 0..bars {
                let phase = t * 5.4 + (i as f32) * 0.65;
                let amp = (0.25 + 0.75 * (phase.sin() * 0.5 + 0.5)).clamp(0.2, 1.0);
                let bh = inner.height() * amp;
                let bx = inner.left() + (i as f32 + 0.5) * step;
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(bx, inner.center().y), Vec2::new(bw, bh)),
                    CornerRadius::same(2),
                    pal.accent,
                );
            }
            p.text(
                Pos2::new(inner.right(), inner.center().y),
                Align2::RIGHT_CENTER,
                "LIVE",
                FontId::monospace(10.5 * s),
                pal.text,
            );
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
) {
    let radius = CornerRadius::same((18.0 * s).round().clamp(10.0, 26.0) as u8);
    let p = ui.painter();
    paint_widget_surface(p, rect, radius, config, pal, hovered);
    let inner = rect.shrink2(Vec2::new(14.0 * s, 10.0 * s));
    let today = chrono::Local::now().date_naive();

    match config.widget_calendar_layout {
        WidgetCalendarLayout::TodaySplit => {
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
            p.text(
                Pos2::new(inner.center().x, inner.top() + 8.0 * s),
                Align2::CENTER_CENTER,
                today.format("%B %Y").to_string(),
                FontId::proportional(12.0 * s),
                pal.text,
            );
            const HEADERS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];
            let col_w = inner.width() / 7.0;
            let top_y = inner.top() + 26.0 * s;
            for (c, h) in HEADERS.iter().enumerate() {
                p.text(
                    Pos2::new(inner.left() + (c as f32 + 0.5) * col_w, top_y),
                    Align2::CENTER_CENTER,
                    *h,
                    FontId::proportional(9.5 * s),
                    pal.muted,
                );
            }
            let first = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
            let start_col = first.weekday().num_days_from_monday() as usize;
            let days_in_month = days_in_month_of(today.year(), today.month());
            let row_h = ((inner.bottom() - top_y - 14.0 * s) / 6.0).max(16.0 * s);
            for d in 1..=days_in_month {
                let idx = start_col + (d as usize - 1);
                let col = idx % 7;
                let row = idx / 7;
                let cx = inner.left() + (col as f32 + 0.5) * col_w;
                let cy = top_y + 16.0 * s + (row as f32 + 0.5) * row_h;
                let is_today = d == today.day();
                if is_today {
                    p.circle_filled(Pos2::new(cx, cy), (row_h * 0.44).min(10.0 * s), pal.accent);
                }
                p.text(
                    Pos2::new(cx, cy),
                    Align2::CENTER_CENTER,
                    d.to_string(),
                    FontId::monospace(9.5 * s),
                    if is_today {
                        if pal.is_light { Color32::WHITE } else { Color32::from_rgb(14, 16, 22) }
                    } else {
                        pal.text
                    },
                );
            }
        }
        WidgetCalendarLayout::AgendaCompact => {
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
            p.text(
                Pos2::new(inner.left(), inner.top() + 8.0 * s),
                Align2::LEFT_CENTER,
                today.format("%B %Y").to_string(),
                FontId::proportional(10.5 * s),
                pal.muted,
            );
            let monday = today - chrono::Duration::days(today.weekday().num_days_from_monday() as i64);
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
                    if pal.is_light { Color32::WHITE } else { Color32::from_rgb(14, 16, 22) }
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

fn render_controls_widget(
    ui: &mut egui::Ui,
    rect: Rect,
    s: f32,
    config: &Config,
    pal: &WidgetPalette,
    hovered: bool,
) {
    let radius = CornerRadius::same((18.0 * s).round().clamp(10.0, 26.0) as u8);
    paint_widget_surface(ui.painter(), rect, radius, config, pal, hovered);
    let snap = read_shared_snapshot();
    let inner = rect.shrink2(Vec2::new(12.0 * s, 10.0 * s));

    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(inner);
        match config.widget_controls_layout {
            WidgetControlsLayout::ControlDeck => {
                let btn_w = (inner.width() - 6.0 * s) * 0.5;
                let btn_h = 30.0 * s;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    if widget_toggle_tile(
                        ui,
                        Vec2::new(btn_w, btn_h),
                        "Wi-Fi",
                        IconKind::Wifi,
                        snap.wifi_enabled,
                        pal,
                        s,
                    ) {
                        dispatch_widget_control(ControlsCommand::ToggleWifi);
                    }
                    if widget_toggle_tile(
                        ui,
                        Vec2::new(btn_w, btn_h),
                        "Bluetooth",
                        IconKind::Bluetooth,
                        snap.bt_enabled,
                        pal,
                        s,
                    ) {
                        dispatch_widget_control(ControlsCommand::ToggleBluetooth);
                    }
                });
                ui.add_space(5.0 * s);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    if widget_toggle_tile(
                        ui,
                        Vec2::new(btn_w, btn_h),
                        if snap.muted { "Muted" } else { "Audio" },
                        IconKind::Volume,
                        !snap.muted,
                        pal,
                        s,
                    ) {
                        dispatch_widget_control(ControlsCommand::ToggleMute);
                    }
                    if widget_toggle_tile(
                        ui,
                        Vec2::new(btn_w, btn_h),
                        "Night Light",
                        IconKind::Moon,
                        snap.night_light_enabled,
                        pal,
                        s,
                    ) {
                        dispatch_widget_control(ControlsCommand::ToggleNightLight);
                    }
                });
                ui.add_space(6.0 * s);
                if let Some(v) = widget_slider_bar(ui, "VOL", snap.volume_pct, pal, s) {
                    dispatch_widget_control(ControlsCommand::SetVolume(v));
                }
                ui.add_space(4.0 * s);
                if let Some(b) = widget_slider_bar(ui, "BRI", snap.brightness_pct.unwrap_or(100), pal, s) {
                    dispatch_widget_control(ControlsCommand::SetBrightness(b));
                }
            }
            WidgetControlsLayout::CompactToggles => {
                let btn_w = (inner.width() - 18.0 * s) / 4.0;
                let btn_h = inner.height();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    for (lbl, icon, active, cmd) in [
                        ("Wi-Fi", IconKind::Wifi, snap.wifi_enabled, ControlsCommand::ToggleWifi),
                        (
                            "BT",
                            IconKind::Bluetooth,
                            snap.bt_enabled,
                            ControlsCommand::ToggleBluetooth,
                        ),
                        (
                            "Audio",
                            IconKind::Volume,
                            !snap.muted,
                            ControlsCommand::ToggleMute,
                        ),
                        (
                            "Night",
                            IconKind::Moon,
                            snap.night_light_enabled,
                            ControlsCommand::ToggleNightLight,
                        ),
                    ] {
                        if widget_toggle_tile(ui, Vec2::new(btn_w, btn_h), lbl, icon, active, pal, s)
                        {
                            dispatch_widget_control(cmd);
                        }
                    }
                });
            }
            WidgetControlsLayout::SliderFocus => {
                if let Some(v) = widget_slider_bar(ui, "Volume", snap.volume_pct, pal, s) {
                    dispatch_widget_control(ControlsCommand::SetVolume(v));
                }
                ui.add_space(6.0 * s);
                if let Some(b) = widget_slider_bar(ui, "Bright", snap.brightness_pct.unwrap_or(100), pal, s) {
                    dispatch_widget_control(ControlsCommand::SetBrightness(b));
                }
                ui.add_space(6.0 * s);
                let btn_w = (inner.width() - 6.0 * s) * 0.5;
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
                        "Wi-Fi",
                        IconKind::Wifi,
                        snap.wifi_enabled,
                        pal,
                        s,
                    ) {
                        dispatch_widget_control(ControlsCommand::ToggleWifi);
                    }
                });
            }
            WidgetControlsLayout::MinimalBar => {
                let btn_w = (inner.width() - 18.0 * s) / 4.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0 * s;
                    for (icon, active, cmd) in [
                        (IconKind::Wifi, snap.wifi_enabled, ControlsCommand::ToggleWifi),
                        (
                            IconKind::Bluetooth,
                            snap.bt_enabled,
                            ControlsCommand::ToggleBluetooth,
                        ),
                        (IconKind::Volume, !snap.muted, ControlsCommand::ToggleMute),
                        (
                            IconKind::Moon,
                            snap.night_light_enabled,
                            ControlsCommand::ToggleNightLight,
                        ),
                    ] {
                        if widget_icon_only_tile(
                            ui,
                            Vec2::new(btn_w, inner.height()),
                            icon,
                            active,
                            pal,
                            s,
                        ) {
                            dispatch_widget_control(cmd);
                        }
                    }
                });
            }
        }
    });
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
        if pal.is_light { Color32::WHITE } else { Color32::from_rgb(14, 16, 22) }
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
        if pal.is_light { Color32::WHITE } else { Color32::from_rgb(14, 16, 22) }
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

fn widget_slider_bar(
    ui: &mut egui::Ui,
    label: &str,
    pct: u8,
    pal: &WidgetPalette,
    s: f32,
) -> Option<u8> {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 20.0 * s), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    ui.painter()
        .rect_filled(rect, CornerRadius::same(7), pal.well);
    let frac = (pct as f32 / 100.0).clamp(0.0, 1.0);
    let fill_w = (rect.width() * frac).max(6.0);
    ui.painter().rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height())),
        CornerRadius::same(7),
        Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 150),
    );
    ui.painter().text(
        Pos2::new(rect.left() + 8.0 * s, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(9.5 * s),
        pal.text,
    );
    ui.painter().text(
        Pos2::new(rect.right() - 8.0 * s, rect.center().y),
        Align2::RIGHT_CENTER,
        format!("{pct}%"),
        FontId::monospace(9.5 * s),
        pal.text,
    );
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let new_frac = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        return Some((new_frac * 100.0).round() as u8);
    }
    None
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
    fn desktop_widgets_size_grows_with_extra_widgets() {
        let mut cfg = Config {
            desktop_clock_enabled: true,
            ..Config::default()
        };
        let base = estimate_desktop_clock_size(&cfg);
        cfg.widget_visualizer_enabled = true;
        cfg.widget_calendar_enabled = true;
        cfg.widget_controls_enabled = true;
        let all = estimate_desktop_clock_size(&cfg);
        assert!(all.y > base.y);
    }
}
