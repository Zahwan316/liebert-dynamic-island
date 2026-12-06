use chrono::Timelike;
use egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2,
};

use crate::clock::format_clock_with_date;
use crate::config::{Config, DesktopClockLayout, ThemeMode};
use crate::ui::icons::{IconKind, paint_icon};

#[cfg_attr(windows, allow(dead_code))]
#[derive(Debug, Clone, Copy, Default)]
pub struct DesktopClockOutput {
    pub drag_delta: Option<Vec2>,
    pub drag_stopped: bool,
}

/// Estimates the logical widget size for the configured desktop clock layout.
pub fn estimate_desktop_clock_size(config: &Config) -> Vec2 {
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
    };
    Vec2::new((w * s).round(), (h * s).round())
}

/// Renders the draggable desktop clock widget and reports drag/hover events.
pub fn render_desktop_clock_ui(ui: &mut egui::Ui, config: &Config) -> DesktopClockOutput {
    let s = config.desktop_clock_scale.clamp(0.7, 1.8);
    let now_utc = chrono::Utc::now();
    let (time_str, date_str, tz_label) = format_clock_with_date(
        now_utc,
        &config.clock_timezone,
        config.clock_24h,
        config.desktop_clock_show_seconds,
    );
    let show_tz = !config.clock_timezone.eq_ignore_ascii_case("local") && !tz_label.is_empty();

    let is_light = config.theme_mode == ThemeMode::Light;
    let [br, bg, bb, ba] = config.bg_color;
    let [ar, ag, ab] = config.accent_color;
    let [tr, tg, tb] = config.text_color;
    let accent = Color32::from_rgb(ar, ag, ab);
    let text_col = Color32::from_rgb(tr, tg, tb);
    let muted = Color32::from_rgba_unmultiplied(tr, tg, tb, 175);

    let rect = ui.max_rect().shrink(2.0);
    let sense = if config.desktop_clock_locked {
        Sense::hover()
    } else {
        Sense::click_and_drag()
    };
    let mut resp = ui.interact(rect, ui.scope_id().with("desktop_clock_widget"), sense);
    if !config.desktop_clock_locked {
        let cursor = if resp.dragged() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        };
        resp = resp.on_hover_cursor(cursor);
    }

    let hovered = resp.hovered() || resp.dragged();
    let p = ui.painter();
    let radius = CornerRadius::same(match config.desktop_clock_layout {
        DesktopClockLayout::CompactPill => (rect.height() * 0.5).round().clamp(10.0, 28.0) as u8,
        _ => (18.0 * s).round().clamp(10.0, 26.0) as u8,
    });

    if config.desktop_clock_show_background {
        let fill = Color32::from_rgba_unmultiplied(br, bg, bb, ba.clamp(165, 245));
        let border_alpha = if hovered && !config.desktop_clock_locked {
            92
        } else {
            config.border_alpha.max(28)
        };
        let border_col = if is_light {
            Color32::from_rgba_unmultiplied(24, 28, 36, border_alpha)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, border_alpha)
        };
        p.rect_filled(rect, radius, fill);
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, border_col),
            egui::StrokeKind::Inside,
        );
    } else if hovered && !config.desktop_clock_locked {
        let hover_fill = if is_light {
            Color32::from_rgba_unmultiplied(255, 255, 255, 36)
        } else {
            Color32::from_rgba_unmultiplied(16, 18, 24, 72)
        };
        p.rect_filled(rect, radius, hover_fill);
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(
                1.0,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 120),
            ),
            egui::StrokeKind::Inside,
        );
    }

    let date_line = if show_tz {
        format!("{date_str} · {tz_label}")
    } else {
        date_str.clone()
    };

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
                text_col,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(rect.center().x, rect.center().y + 20.0 * s),
                    Align2::CENTER_CENTER,
                    &date_line,
                    FontId::proportional(11.5 * s),
                    muted,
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
                text_col,
            );
            p.text(
                Pos2::new(rect.center().x, rect.center().y + 18.0 * s + top_offset),
                Align2::CENTER_CENTER,
                &mm,
                FontId::monospace(42.0 * s),
                accent,
            );
            if let Some(suf) = ampm {
                p.text(
                    Pos2::new(rect.right() - 16.0 * s, rect.top() + 20.0 * s),
                    Align2::RIGHT_CENTER,
                    suf,
                    FontId::proportional(10.5 * s),
                    muted,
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
                    muted,
                );
            }
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(rect.center().x, rect.bottom() - 18.0 * s),
                    Align2::CENTER_CENTER,
                    &date_line,
                    FontId::proportional(11.0 * s),
                    muted,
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
                text_col,
            );
            p.rect_filled(
                Rect::from_center_size(
                    Pos2::new(split_x, inner.center().y),
                    Vec2::new(2.0 * s, inner.height() * 0.62),
                ),
                CornerRadius::same(1),
                accent,
            );
            let right_cx = split_x + 12.0 * s;
            let weekday = chrono::Local::now().format("%A").to_string();
            p.text(
                Pos2::new(right_cx, inner.center().y - 10.0 * s),
                Align2::LEFT_CENTER,
                &weekday,
                FontId::proportional(12.5 * s),
                accent,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(right_cx, inner.center().y + 10.0 * s),
                    Align2::LEFT_CENTER,
                    &date_line,
                    FontId::proportional(10.5 * s),
                    muted,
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
                accent,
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
                text_col,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(rect.center().x, rect.bottom() - 16.0 * s),
                    Align2::CENTER_CENTER,
                    &date_line,
                    FontId::proportional(11.0 * s),
                    muted,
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
                accent,
            );
            let tx = inner.left() + icon_sz + 8.0 * s;
            p.text(
                Pos2::new(tx, inner.center().y),
                Align2::LEFT_CENTER,
                &time_str,
                FontId::monospace(18.0 * s),
                text_col,
            );
            if config.desktop_clock_show_date {
                p.text(
                    Pos2::new(inner.right(), inner.center().y),
                    Align2::RIGHT_CENTER,
                    &date_line,
                    FontId::proportional(11.0 * s),
                    muted,
                );
            }
        }
    }

    if hovered && !config.desktop_clock_locked {
        let dot_col = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 180);
        p.circle_filled(
            Pos2::new(rect.right() - 10.0 * s, rect.top() + 10.0 * s),
            2.5 * s,
            dot_col,
        );
    }

    DesktopClockOutput {
        drag_delta: resp.dragged().then(|| resp.drag_delta()),
        drag_stopped: resp.drag_stopped(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_clock_sizes_scale_with_layout_and_seconds() {
        let mut cfg = Config::default();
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
}
