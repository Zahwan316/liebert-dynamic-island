use std::time::{Duration, Instant};

use egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Stroke,
    Vec2,
};

use crate::config::{Config, DockPinnedApp, ThemeMode};
use crate::dock::{
    DockAppEntry, DockRunningApp, PowerAction, discover_installed_apps, list_running_apps,
    matches_pinned,
};
use crate::ui::icons::{IconKind, paint_icon};

#[derive(Default)]
pub struct DockRuntimeState {
    pub running: Vec<DockRunningApp>,
    pub last_running_refresh: Option<Instant>,
    pub all_apps_open: bool,
    pub installed_apps: Option<Vec<DockAppEntry>>,
    pub app_search: String,
    pub confirm_power: Option<PowerAction>,
    pub hovered_tooltip: Option<String>,
}

impl DockRuntimeState {
    pub fn refresh_running_if_due(&mut self, now: Instant) -> bool {
        let due = self
            .last_running_refresh
            .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(900));
        if !due {
            return false;
        }
        self.last_running_refresh = Some(now);
        let fresh = list_running_apps();
        if fresh != self.running {
            self.running = fresh;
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
        self.confirm_power = None;
    }
}

#[derive(Default)]
pub struct DockUiAction {
    pub toggle_all_apps: bool,
    pub config_changed: bool,
    pub focus_window: Option<String>,
    pub launch_exec: Option<String>,
    pub power_action: Option<PowerAction>,
}

struct DockSlot<'a> {
    name: &'a str,
    tooltip: String,
    running: Option<&'a DockRunningApp>,
    pinned_idx: Option<usize>,
    exec: &'a str,
    wm_class: &'a str,
}

fn collect_dock_slots<'a>(
    config: &'a Config,
    running: &'a [DockRunningApp],
) -> (Vec<DockSlot<'a>>, usize) {
    let mut slots: Vec<DockSlot<'a>> = Vec::new();
    let mut matched_running: Vec<bool> = vec![false; running.len()];

    for (p_idx, pinned) in config.dock_pinned_apps.iter().enumerate() {
        let mut found_run: Option<&DockRunningApp> = None;
        for (r_idx, r) in running.iter().enumerate() {
            if !matched_running[r_idx] && matches_pinned(pinned, r) {
                matched_running[r_idx] = true;
                if found_run.is_none() || r.focused {
                    found_run = Some(r);
                }
            }
        }
        slots.push(DockSlot {
            name: &pinned.name,
            tooltip: if let Some(r) = found_run {
                format!("{} (Running · Right-click to unpin)", r.app_name)
            } else {
                format!("{} (Pinned · Right-click to unpin)", pinned.name)
            },
            running: found_run,
            pinned_idx: Some(p_idx),
            exec: &pinned.exec,
            wm_class: &pinned.wm_class,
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
        let label = if r.title.is_empty() || r.title.eq_ignore_ascii_case(&r.app_name) {
            format!("{} (Right-click to pin)", r.app_name)
        } else {
            format!("{} — {} (Right-click to pin)", r.app_name, r.title)
        };
        slots.push(DockSlot {
            name: &r.app_name,
            tooltip: label,
            running: Some(r),
            pinned_idx: None,
            exec: &r.exec,
            wm_class: &r.wm_class,
        });
    }

    (slots, pinned_count)
}

pub fn estimate_dock_bar_size(config: &Config, state: &DockRuntimeState) -> Vec2 {
    let icon_sz = config.dock_icon_size.clamp(26.0, 48.0);
    let (slots, pinned_count) = collect_dock_slots(config, &state.running);
    let has_running_extra = slots.len() > pinned_count && pinned_count > 0;
    let total_items = 1 + slots.len();
    let gap = 6.0;
    let div_extra =
        if pinned_count > 0 { 10.0 } else { 0.0 } + if has_running_extra { 10.0 } else { 0.0 };
    let bar_w = (total_items as f32) * icon_sz
        + ((total_items.saturating_sub(1)) as f32) * gap
        + div_extra
        + 24.0;
    let tip_pad = if state.hovered_tooltip.is_some() {
        24.0
    } else {
        0.0
    };
    let bar_h = icon_sz + 18.0 + tip_pad;
    Vec2::new(bar_w.clamp(92.0, 960.0).round(), bar_h.round())
}

pub fn render_dock_bar(
    ui: &mut egui::Ui,
    config: &mut Config,
    state: &mut DockRuntimeState,
) -> DockUiAction {
    let mut action = DockUiAction::default();
    let icon_sz = config.dock_icon_size.clamp(26.0, 48.0);
    let is_light = config.theme_mode == ThemeMode::Light;
    let [br, bg, bb, ba] = config.bg_color;
    let [ar, ag, ab] = config.accent_color;
    let [tr, tg, tb] = config.text_color;
    let accent = Color32::from_rgb(ar, ag, ab);
    let text_col = Color32::from_rgb(tr, tg, tb);
    let fill = Color32::from_rgba_unmultiplied(br, bg, bb, ba.max(220));
    let border_col = if is_light {
        Color32::from_rgba_unmultiplied(24, 28, 36, 42)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 36)
    };

    let canvas = ui.max_rect();
    let bar_h = icon_sz + 18.0;
    let bar_rect = Rect::from_min_max(
        Pos2::new(canvas.left(), (canvas.bottom() - bar_h).max(canvas.top())),
        canvas.max,
    );
    let bar_r = CornerRadius::same(18);
    let p = ui.painter();
    p.rect_filled(bar_rect, bar_r, fill);
    p.rect_stroke(
        bar_rect,
        bar_r,
        Stroke::new(1.0, border_col),
        egui::StrokeKind::Inside,
    );

    let (slots, pinned_count) = collect_dock_slots(config, &state.running);
    let mut x = bar_rect.left() + 12.0;
    let cy = bar_rect.center().y - 1.5;
    let mut new_tooltip: Option<(String, Pos2)> = None;

    // Leftmost All Apps button
    let apps_rect = Rect::from_center_size(Pos2::new(x + icon_sz * 0.5, cy), Vec2::splat(icon_sz));
    let apps_resp = ui
        .interact(
            apps_rect,
            ui.scope_id().with("dock_all_apps_btn"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);
    let apps_bg = if state.all_apps_open {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 64)
    } else if apps_resp.hovered() {
        if is_light {
            Color32::from_rgba_unmultiplied(20, 24, 34, 26)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 28)
        }
    } else if is_light {
        Color32::from_rgba_unmultiplied(20, 24, 34, 14)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 14)
    };
    ui.painter()
        .rect_filled(apps_rect, CornerRadius::same(10), apps_bg);
    paint_app_grid_icon(
        ui.painter(),
        apps_rect.shrink(icon_sz * 0.24),
        if state.all_apps_open {
            accent
        } else {
            text_col
        },
    );
    if apps_resp.hovered() {
        new_tooltip = Some(("All Apps & Power".to_owned(), apps_rect.center_top()));
    }
    if apps_resp.clicked() {
        action.toggle_all_apps = true;
    }
    x += icon_sz + 6.0;

    if !slots.is_empty() {
        paint_dock_divider(ui.painter(), x + 2.0, cy, icon_sz * 0.65, is_light);
        x += 10.0;
    }

    let mut unpin_idx: Option<usize> = None;
    let mut pin_new: Option<DockPinnedApp> = None;

    for (idx, slot) in slots.iter().enumerate() {
        if idx == pinned_count && pinned_count > 0 {
            paint_dock_divider(ui.painter(), x + 2.0, cy, icon_sz * 0.65, is_light);
            x += 10.0;
        }
        let item_rect =
            Rect::from_center_size(Pos2::new(x + icon_sz * 0.5, cy), Vec2::splat(icon_sz));
        let resp = ui
            .interact(
                item_rect,
                ui.scope_id().with(("dock_item", idx)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);

        let is_focused = slot.running.is_some_and(|r| r.focused);
        let tile_rect = if resp.hovered() {
            item_rect.expand(1.5)
        } else {
            item_rect
        };
        paint_app_monogram_tile(
            ui.painter(),
            tile_rect,
            slot.name,
            is_focused.then_some(accent),
            resp.hovered(),
        );

        if slot.running.is_some() {
            let dot_col = if is_focused {
                accent
            } else {
                Color32::from_rgba_unmultiplied(text_col.r(), text_col.g(), text_col.b(), 170)
            };
            let dot_w = if is_focused { 10.0 } else { 4.5 };
            ui.painter().rect_filled(
                Rect::from_center_size(
                    Pos2::new(item_rect.center().x, bar_rect.bottom() - 4.5),
                    Vec2::new(dot_w, 3.0),
                ),
                CornerRadius::same(2),
                dot_col,
            );
        }

        if resp.hovered() {
            new_tooltip = Some((slot.tooltip.clone(), item_rect.center_top()));
        }
        if resp.clicked() {
            if let Some(r) = slot.running {
                action.focus_window = Some(r.id.clone());
            } else if !slot.exec.is_empty() {
                action.launch_exec = Some(slot.exec.to_owned());
            }
        }
        if resp.secondary_clicked() {
            if let Some(p_idx) = slot.pinned_idx {
                unpin_idx = Some(p_idx);
            } else if !slot.exec.is_empty() || !slot.wm_class.is_empty() {
                pin_new = Some(DockPinnedApp {
                    name: slot.name.to_owned(),
                    exec: slot.exec.to_owned(),
                    icon_name: String::new(),
                    wm_class: slot.wm_class.to_owned(),
                });
            }
        }

        x += icon_sz + 6.0;
    }

    if let Some(idx) = unpin_idx
        && idx < config.dock_pinned_apps.len()
    {
        config.dock_pinned_apps.remove(idx);
        action.config_changed = true;
    }
    if let Some(new_pin) = pin_new {
        config.dock_pinned_apps.push(new_pin);
        action.config_changed = true;
    }

    state.hovered_tooltip = new_tooltip.as_ref().map(|(s, _)| s.clone());
    if let Some((tip, anchor)) = new_tooltip {
        let p = ui.painter();
        let galley = p.layout_no_wrap(tip, FontId::proportional(10.5), text_col);
        let tip_w = (galley.size().x + 14.0).min(canvas.width() - 8.0);
        let tip_h = 20.0;
        let tip_x = (anchor.x - tip_w * 0.5).clamp(
            canvas.left() + 4.0,
            (canvas.right() - tip_w - 4.0).max(canvas.left() + 4.0),
        );
        let tip_y = (bar_rect.top() - tip_h - 3.0).max(canvas.top());
        if tip_y + tip_h <= bar_rect.top() + 2.0 {
            let tip_rect = Rect::from_min_size(Pos2::new(tip_x, tip_y), Vec2::new(tip_w, tip_h));
            p.rect_filled(tip_rect, CornerRadius::same(7), fill);
            p.rect_stroke(
                tip_rect,
                CornerRadius::same(7),
                Stroke::new(1.0, border_col),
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

pub const ALL_APPS_POPUP_SIZE: Vec2 = Vec2::new(348.0, 410.0);

pub fn render_all_apps_popup(
    ui: &mut egui::Ui,
    config: &mut Config,
    state: &mut DockRuntimeState,
) -> DockUiAction {
    state.ensure_installed_loaded();
    let mut action = DockUiAction::default();
    let is_light = config.theme_mode == ThemeMode::Light;
    let [br, bg, bb, ba] = config.bg_color;
    let [ar, ag, ab] = config.accent_color;
    let [tr, tg, tb] = config.text_color;
    let accent = Color32::from_rgb(ar, ag, ab);
    let text_col = Color32::from_rgb(tr, tg, tb);
    let muted = Color32::from_rgba_unmultiplied(tr, tg, tb, 168);
    let fill = Color32::from_rgba_unmultiplied(br, bg, bb, ba.max(236));
    let border_col = if is_light {
        Color32::from_rgba_unmultiplied(24, 28, 36, 46)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 38)
    };
    let tint = |alpha: u8| {
        if is_light {
            Color32::from_rgba_unmultiplied(20, 24, 34, alpha)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha)
        }
    };

    let card_rect = ui.max_rect().shrink(2.0);
    ui.painter()
        .rect_filled(card_rect, CornerRadius::same(16), fill);
    ui.painter().rect_stroke(
        card_rect,
        CornerRadius::same(16),
        Stroke::new(1.0, border_col),
        egui::StrokeKind::Inside,
    );

    let inner = card_rect.shrink(12.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_clip_rect(inner);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("All Applications")
                    .size(13.5)
                    .strong()
                    .color(text_col),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("×").size(14.0).color(muted))
                            .fill(tint(18))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::splat(22.0)),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    action.toggle_all_apps = true;
                }
            });
        });
        ui.add_space(6.0);

        ui.add(
            egui::TextEdit::singleline(&mut state.app_search)
                .hint_text("Search applications...")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);

        let query = state.app_search.trim().to_ascii_lowercase();
        let footer_h = if state.confirm_power.is_some() {
            66.0
        } else {
            38.0
        };
        let list_h = (ui.available_height() - footer_h).max(100.0);

        let mut pin_toggle: Option<DockPinnedApp> = None;
        egui::ScrollArea::vertical()
            .id_salt("dock_all_apps_scroll")
            .max_height(list_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let apps = state.installed_apps.as_deref().unwrap_or(&[]);
                let mut shown = 0usize;
                for app in apps {
                    if !query.is_empty() && !app.name.to_ascii_lowercase().contains(&query) {
                        continue;
                    }
                    shown += 1;
                    let is_pinned = config.dock_pinned_apps.iter().any(|p| {
                        p.name.eq_ignore_ascii_case(&app.name)
                            || (!p.wm_class.is_empty()
                                && p.wm_class.eq_ignore_ascii_case(&app.wm_class))
                    });

                    ui.horizontal(|ui| {
                        let row_w = (ui.available_width() - 56.0).max(120.0);
                        let (row_rect, row_resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 30.0), Sense::click());
                        let row_resp = row_resp.on_hover_cursor(CursorIcon::PointingHand);
                        if row_resp.hovered() {
                            ui.painter()
                                .rect_filled(row_rect, CornerRadius::same(8), tint(20));
                        }
                        let icon_rect = Rect::from_center_size(
                            Pos2::new(row_rect.left() + 14.0, row_rect.center().y),
                            Vec2::splat(22.0),
                        );
                        paint_app_monogram_tile(
                            ui.painter(),
                            icon_rect,
                            &app.name,
                            None,
                            row_resp.hovered(),
                        );
                        ui.painter().text(
                            Pos2::new(icon_rect.right() + 8.0, row_rect.center().y),
                            Align2::LEFT_CENTER,
                            &app.name,
                            FontId::proportional(11.8),
                            text_col,
                        );
                        if row_resp.clicked() {
                            action.launch_exec = Some(app.exec.clone());
                            action.toggle_all_apps = true;
                        }

                        let pin_lbl = if is_pinned { "Pinned" } else { "Pin" };
                        let pin_fill = if is_pinned {
                            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 44)
                        } else {
                            tint(16)
                        };
                        let pin_col = if is_pinned { accent } else { muted };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(pin_lbl).size(10.0).color(pin_col))
                                    .fill(pin_fill)
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(48.0, 24.0)),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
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
                if shown == 0 {
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("No matching apps").size(11.5).color(muted));
                    });
                }
            });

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

        ui.add_space(6.0);
        ui.painter().line_segment(
            [
                Pos2::new(inner.left(), ui.cursor().top()),
                Pos2::new(inner.right(), ui.cursor().top()),
            ],
            Stroke::new(1.0, tint(22)),
        );
        ui.add_space(6.0);

        if let Some(pending) = state.confirm_power {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} now?", pending.label()))
                        .size(11.5)
                        .strong()
                        .color(text_col),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Cancel").size(10.5).color(muted))
                                .fill(tint(18))
                                .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        state.confirm_power = None;
                    }
                    let confirm_col = match pending {
                        PowerAction::Shutdown => Color32::from_rgb(228, 88, 92),
                        PowerAction::Restart => Color32::from_rgb(232, 168, 72),
                        PowerAction::Sleep => accent,
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Confirm")
                                    .size(10.5)
                                    .strong()
                                    .color(Color32::from_rgb(16, 18, 24)),
                            )
                            .fill(confirm_col)
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        action.power_action = Some(pending);
                        state.confirm_power = None;
                        action.toggle_all_apps = true;
                    }
                });
            });
        }

        ui.horizontal(|ui| {
            let btn_w = ((ui.available_width() - 12.0) / 3.0).max(80.0);
            for (act, icon, col) in [
                (
                    PowerAction::Sleep,
                    IconKind::Moon,
                    Color32::from_rgb(122, 188, 255),
                ),
                (
                    PowerAction::Restart,
                    IconKind::Refresh,
                    Color32::from_rgb(236, 184, 86),
                ),
                (
                    PowerAction::Shutdown,
                    IconKind::Close,
                    Color32::from_rgb(236, 102, 108),
                ),
            ] {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, 28.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                let bg = if state.confirm_power == Some(act) {
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 44)
                } else if resp.hovered() {
                    tint(26)
                } else {
                    tint(14)
                };
                ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
                paint_icon(
                    ui.painter(),
                    Rect::from_center_size(
                        Pos2::new(rect.left() + 14.0, rect.center().y),
                        Vec2::splat(11.5),
                    ),
                    icon,
                    col,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 25.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    act.label(),
                    FontId::proportional(11.0),
                    text_col,
                );
                if resp.clicked() {
                    state.confirm_power = Some(act);
                }
            }
        });
    });

    action
}

fn paint_dock_divider(painter: &egui::Painter, x: f32, cy: f32, h: f32, is_light: bool) {
    let col = if is_light {
        Color32::from_rgba_unmultiplied(24, 28, 36, 36)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 34)
    };
    painter.line_segment(
        [Pos2::new(x, cy - h * 0.5), Pos2::new(x, cy + h * 0.5)],
        Stroke::new(1.0, col),
    );
}

fn paint_app_grid_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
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

fn paint_app_monogram_tile(
    painter: &egui::Painter,
    rect: Rect,
    name: &str,
    focus_accent: Option<Color32>,
    hovered: bool,
) {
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
    let bg = Color32::from_rgb(r, g, b);
    let cr = CornerRadius::same((rect.width() * 0.28).round().clamp(5.0, 12.0) as u8);
    painter.rect_filled(rect, cr, bg);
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
}
