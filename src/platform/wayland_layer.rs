use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use calloop::ping::make_ping;
use calloop::{EventLoop, LoopHandle};
use calloop_wayland_source::WaylandSource;
use egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{
    KeyEvent, KeyboardHandler, Keysym, Modifiers as KeyboardModifiers,
};
use smithay_client_toolkit::seat::pointer::{
    BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, PointerEvent, PointerEventKind, PointerHandler,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::{Buffer, SlotPool};
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_pointer,
    delegate_registry, delegate_seat, delegate_shm, registry_handlers,
};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use wayland_client::{Connection, QueueHandle};

use crate::calendar::{self, CalendarCommand};
use crate::config::Config;
use crate::lyrics;
use crate::platform::{self, linux};
use crate::tray::TrayController;
use crate::ui::desktop_clock::{
    DesktopWidgetKind, estimate_single_widget_size, render_single_widget_ui,
};
use crate::ui::dock::{
    ALL_APPS_POPUP_SIZE, DockRuntimeState, compute_all_apps_popup_pos, dock_active_input_rects,
    estimate_dock_bar_size, render_all_apps_popup, render_dock_bar,
};
use crate::ui::soft_render::SoftCanvas;
use crate::ui::{self, AppChannels, IslandApp, OverlayBackendMode, SETTINGS_WINDOW_TITLE};

const LAYER_NAMESPACE: &str = "liebert-dynamic-island";
const CLOCK_NAMESPACE: &str = "liebert-desktop-clock";
const DOCK_NAMESPACE: &str = "liebert-dock";
const ALL_APPS_NAMESPACE: &str = "liebert-dock-apps";

struct AuxSurface {
    layer: LayerSurface,
    configured: bool,
    scale_factor: i32,
    pending_events: Vec<Event>,
    pointer_inside: bool,
    needs_redraw: bool,
    logical_w: u32,
    logical_h: u32,
}

impl AuxSurface {
    fn new(layer: LayerSurface, w: u32, h: u32) -> Self {
        Self {
            layer,
            configured: false,
            scale_factor: 1,
            pending_events: Vec::new(),
            pointer_inside: false,
            needs_redraw: true,
            logical_w: w.max(1),
            logical_h: h.max(1),
        }
    }
}

struct AuxRenderHost {
    pool: Option<SlotPool>,
    active_buffer: Option<Buffer>,
    soft: SoftCanvas,
    egui_ctx: Option<egui::Context>,
    committed_w: u32,
    committed_h: u32,
    committed_x: i32,
    committed_y: i32,
    committed_scale: i32,
    last_draw: Instant,
    next_repaint: Instant,
    font_name: String,
}

impl AuxRenderHost {
    fn new() -> Self {
        Self {
            pool: None,
            active_buffer: None,
            soft: SoftCanvas::new(),
            egui_ctx: None,
            committed_w: 0,
            committed_h: 0,
            committed_x: i32::MIN,
            committed_y: i32::MIN,
            committed_scale: 1,
            last_draw: Instant::now() - Duration::from_secs(10),
            next_repaint: Instant::now(),
            font_name: String::new(),
        }
    }

    fn clear(&mut self) {
        self.active_buffer = None;
        self.pool = None;
        self.egui_ctx = None;
        self.committed_w = 0;
        self.committed_h = 0;
        self.committed_x = i32::MIN;
        self.committed_y = i32::MIN;
        self.font_name.clear();
    }

    fn ensure_ctx(&mut self, font_name: &str) -> &egui::Context {
        if self.egui_ctx.is_none() || self.font_name != font_name {
            let ctx = egui::Context::default();
            ui::apply_taskbar_fonts_light(&ctx, font_name);
            self.font_name = font_name.to_owned();
            self.egui_ctx = Some(ctx);
        }
        self.egui_ctx.as_ref().expect("aux egui ctx initialized")
    }
}

enum SettingsIpcCmd {
    ConfigUpdated,
    TodosUpdated,
    TestNotification,
    CalendarSetUrl(String),
    CalendarRefresh,
    CheckUpdate,
    InstallUpdate,
    QuitForUpdate,
}

struct WaylandState {
    registry_state: RegistryState,
    compositor: CompositorState,
    layer_shell: LayerShell,
    shm_state: Shm,
    seat_state: SeatState,
    output_state: OutputState,
    layer: Option<LayerSurface>,
    empty_region: Option<Region>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    configured: bool,
    ever_configured: bool,
    surface_closed: bool,
    needs_recreate: bool,
    needs_redraw: bool,
    scale_factor: i32,
    logical_width: u32,
    logical_height: u32,
    pointer_inside: bool,
    last_pointer_pos: Pos2,
    modifiers: Modifiers,
    loop_handle: LoopHandle<'static, Self>,
    pending_events: Vec<Event>,
    desktop_widgets: [Option<AuxSurface>; 5],
    dock_bar: Option<AuxSurface>,
    dock_all_apps: Option<AuxSurface>,
    kbd_target_all_apps: bool,
    clock_locked: bool,
    clock_dragging: Option<usize>,
    clock_press_started: Option<(usize, Instant, Pos2)>,
    clock_press_aborted: bool,
    clock_drag_offset: Pos2,
    widget_pos: [(f32, f32); 5],
    clock_drag_save_pending: Option<usize>,
}

struct AuxSurfaceSpec<'a> {
    layer_level: Layer,
    anchor: Anchor,
    kbd: KeyboardInteractivity,
    namespace: &'a str,
    width: u32,
    height: u32,
    margin_top: i32,
    margin_bottom: i32,
    margin_left: i32,
}

impl WaylandState {
    fn push_key_event(&mut self, event: KeyEvent, pressed: bool, repeat: bool) {
        let target = if self.kbd_target_all_apps
            && let Some(aux) = self.dock_all_apps.as_mut()
        {
            aux.needs_redraw = true;
            &mut aux.pending_events
        } else {
            self.needs_redraw = true;
            &mut self.pending_events
        };
        let _ = super::wayland_settings::push_wayland_key_event(
            target,
            self.modifiers,
            event,
            pressed,
            repeat,
        );
    }

    fn create_aux_surface(&self, qh: &QueueHandle<Self>, spec: AuxSurfaceSpec<'_>) -> AuxSurface {
        let wl_surface = self.compositor.create_surface(qh);
        let layer = self.layer_shell.create_layer_surface(
            qh,
            wl_surface,
            spec.layer_level,
            Some(spec.namespace),
            None,
        );
        layer.set_anchor(spec.anchor);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(spec.kbd);
        layer.set_margin(spec.margin_top, 0, spec.margin_bottom, spec.margin_left);
        layer.set_size(spec.width.max(1), spec.height.max(1));
        layer.commit();
        AuxSurface::new(layer, spec.width, spec.height)
    }

    fn aux_surfaces_mut(&mut self) -> impl Iterator<Item = &mut AuxSurface> {
        self.desktop_widgets
            .iter_mut()
            .flatten()
            .chain(self.dock_bar.iter_mut())
            .chain(self.dock_all_apps.iter_mut())
    }
    fn create_layer_surface(
        &mut self,
        qh: &QueueHandle<Self>,
        width: u32,
        height: u32,
        margin_top: i32,
        visible: bool,
    ) {
        self.layer = None;
        let wl_surface = self.compositor.create_surface(qh);
        let layer = self.layer_shell.create_layer_surface(
            qh,
            wl_surface,
            Layer::Overlay,
            Some(LAYER_NAMESPACE),
            None,
        );
        layer.set_anchor(Anchor::TOP);
        layer.set_exclusive_zone(-1);
        // shortcut: winit/eframe have no wlr-layer-shell keyboard grab, so OnDemand is used to
        // receive Left/Right only after the user clicks the island; upgrade when a proper
        // compositor-agnostic global-shortcut protocol is available.
        layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        layer.set_margin(margin_top, 0, 0, 0);
        layer.set_size(width.max(1), height.max(1));
        if !visible && let Some(region) = &self.empty_region {
            layer
                .wl_surface()
                .set_input_region(Some(region.wl_region()));
        }
        layer.commit();

        self.configured = false;
        self.surface_closed = false;
        self.needs_recreate = false;
        self.needs_redraw = true;
        self.logical_width = width.max(1);
        self.logical_height = height.max(1);
        self.layer = Some(layer);
    }
}

impl CompositorHandler for WaylandState {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        if self
            .layer
            .as_ref()
            .is_some_and(|layer| layer.wl_surface() == surface)
        {
            let next = new_factor.max(1);
            if next != self.scale_factor {
                // Defer set_buffer_scale until a matching sized wl_shm buffer is attached atomically.
                self.scale_factor = next;
                self.needs_redraw = true;
            }
            return;
        }
        for aux in self.aux_surfaces_mut() {
            if aux.layer.wl_surface() == surface {
                let next = new_factor.max(1);
                if next != aux.scale_factor {
                    aux.scale_factor = next;
                    aux.needs_redraw = true;
                }
                return;
            }
        }
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        for aux in self.aux_surfaces_mut() {
            if aux.layer.wl_surface() == surface {
                aux.needs_redraw = true;
                return;
            }
        }
        self.needs_redraw = true;
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        output: &wl_output::WlOutput,
    ) {
        let Some(info) = self.output_state.info(output) else {
            return;
        };
        let next = info.scale_factor.max(1);
        if self
            .layer
            .as_ref()
            .is_some_and(|layer| layer.wl_surface() == surface)
        {
            if next != self.scale_factor {
                self.scale_factor = next;
                self.needs_redraw = true;
            }
            return;
        }
        for aux in self.aux_surfaces_mut() {
            if aux.layer.wl_surface() == surface && next != aux.scale_factor {
                aux.scale_factor = next;
                aux.needs_redraw = true;
            }
        }
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for WaylandState {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        if self.layer.is_none() {
            self.needs_recreate = true;
        }
        self.needs_redraw = true;
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.needs_redraw = true;
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.needs_redraw = true;
    }
}

impl ShmHandler for WaylandState {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm_state
    }
}

impl LayerShellHandler for WaylandState {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.layer.as_ref().is_some_and(|active| active == layer) {
            self.layer = None;
            self.configured = false;
            self.surface_closed = true;
            self.needs_recreate = true;
            if self.pointer_inside {
                self.pointer_inside = false;
                self.pending_events.push(Event::PointerGone);
            }
            self.needs_redraw = true;
            return;
        }
        for slot in &mut self.desktop_widgets {
            if slot.as_ref().is_some_and(|a| &a.layer == layer) {
                *slot = None;
                return;
            }
        }
        if self.dock_bar.as_ref().is_some_and(|a| &a.layer == layer) {
            self.dock_bar = None;
            return;
        }
        if self
            .dock_all_apps
            .as_ref()
            .is_some_and(|a| &a.layer == layer)
        {
            self.dock_all_apps = None;
        }
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        if self.layer.as_ref().is_some_and(|active| active == layer) {
            if configure.new_size.0 > 0 {
                self.logical_width = configure.new_size.0;
            }
            if configure.new_size.1 > 0 {
                self.logical_height = configure.new_size.1;
            }
            self.configured = true;
            self.ever_configured = true;
            self.needs_redraw = true;
            return;
        }
        for aux in self.aux_surfaces_mut() {
            if &aux.layer == layer {
                if configure.new_size.0 > 0 {
                    aux.logical_w = configure.new_size.0;
                }
                if configure.new_size.1 > 0 {
                    aux.logical_h = configure.new_size.1;
                }
                aux.configured = true;
                aux.needs_redraw = true;
                return;
            }
        }
    }
}

impl SeatHandler for WaylandState {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer
            && self.pointer.is_none()
            && let Ok(pointer) = self.seat_state.get_pointer(qh, &seat)
        {
            self.pointer = Some(pointer);
        }
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let lh = self.loop_handle.clone();
            if let Ok(keyboard) = self.seat_state.get_keyboard_with_repeat(
                qh,
                &seat,
                None,
                lh,
                Box::new(|state, _kbd, event| {
                    state.push_key_event(event, true, true);
                }),
            ) {
                self.keyboard = Some(keyboard);
            }
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer
            && let Some(pointer) = self.pointer.take()
        {
            pointer.release();
        }
        if capability == Capability::Keyboard
            && let Some(keyboard) = self.keyboard.take()
        {
            keyboard.release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for WaylandState {
    fn enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _serial: u32,
        _raw: &[u32],
        _keysyms: &[Keysym],
    ) {
        self.kbd_target_all_apps = self
            .dock_all_apps
            .as_ref()
            .is_some_and(|a| a.layer.wl_surface() == surface);
        if self.kbd_target_all_apps
            && let Some(aux) = self.dock_all_apps.as_mut()
        {
            aux.pending_events.push(Event::WindowFocused(true));
            aux.needs_redraw = true;
        } else {
            self.pending_events.push(Event::WindowFocused(true));
            self.needs_redraw = true;
        }
    }

    fn leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _serial: u32,
    ) {
        self.modifiers = Modifiers::NONE;
        if self
            .dock_all_apps
            .as_ref()
            .is_some_and(|a| a.layer.wl_surface() == surface)
            && let Some(aux) = self.dock_all_apps.as_mut()
        {
            self.kbd_target_all_apps = false;
            aux.pending_events.push(Event::WindowFocused(false));
            aux.needs_redraw = true;
        } else {
            self.pending_events.push(Event::WindowFocused(false));
            self.needs_redraw = true;
        }
    }

    fn press_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        self.push_key_event(event, true, false);
    }

    fn release_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        self.push_key_event(event, false, false);
    }

    fn update_modifiers(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        modifiers: KeyboardModifiers,
        _layout: u32,
    ) {
        self.modifiers = Modifiers {
            alt: modifiers.alt,
            ctrl: modifiers.ctrl,
            shift: modifiers.shift,
            mac_cmd: false,
            command: modifiers.ctrl,
        };
    }
}

delegate_keyboard!(WaylandState);

impl PointerHandler for WaylandState {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let pos = Pos2::new(event.position.0 as f32, event.position.1 as f32);
            if self
                .layer
                .as_ref()
                .is_some_and(|layer| layer.wl_surface() == &event.surface)
            {
                match event.kind {
                    PointerEventKind::Enter { .. } => {
                        self.pointer_inside = true;
                        self.last_pointer_pos = pos;
                        self.pending_events.push(Event::PointerMoved(pos));
                        self.needs_redraw = true;
                    }
                    PointerEventKind::Leave { .. } => {
                        self.pointer_inside = false;
                        self.pending_events.push(Event::PointerGone);
                        self.needs_redraw = true;
                    }
                    PointerEventKind::Motion { .. } => {
                        self.pointer_inside = true;
                        self.last_pointer_pos = pos;
                        self.pending_events.push(Event::PointerMoved(pos));
                        self.needs_redraw = true;
                    }
                    PointerEventKind::Press { button, .. } => {
                        if let Some(btn) = map_wayland_button(button) {
                            self.last_pointer_pos = pos;
                            self.pending_events.push(Event::PointerButton {
                                pos,
                                button: btn,
                                pressed: true,
                                modifiers: Modifiers::NONE,
                            });
                            self.needs_redraw = true;
                        }
                    }
                    PointerEventKind::Release { button, .. } => {
                        if let Some(btn) = map_wayland_button(button) {
                            self.last_pointer_pos = pos;
                            self.pending_events.push(Event::PointerButton {
                                pos,
                                button: btn,
                                pressed: false,
                                modifiers: Modifiers::NONE,
                            });
                            self.needs_redraw = true;
                        }
                    }
                    PointerEventKind::Axis {
                        horizontal,
                        vertical,
                        ..
                    } => {
                        let dx = if horizontal.absolute.abs() > 0.0 {
                            -(horizontal.absolute as f32)
                        } else {
                            -(horizontal.discrete as f32) * 20.0
                        };
                        let dy = if vertical.absolute.abs() > 0.0 {
                            -(vertical.absolute as f32)
                        } else {
                            -(vertical.discrete as f32) * 20.0
                        };
                        if dx != 0.0 || dy != 0.0 {
                            self.pending_events.push(Event::MouseWheel {
                                unit: egui::MouseWheelUnit::Point,
                                delta: Vec2::new(dx, dy),
                                phase: egui::TouchPhase::Move,
                                source: egui::MouseWheelSource::Unknown,
                                modifiers: Modifiers::NONE,
                            });
                            self.needs_redraw = true;
                        }
                    }
                }
                continue;
            }

            if let Some(w_idx) = self
                .desktop_widgets
                .iter()
                .position(|s| s.as_ref().is_some_and(|a| a.layer.wl_surface() == &event.surface))
            {
                let mut moved_to: Option<(f32, f32)> = None;
                let dragging_this = self.clock_dragging == Some(w_idx);
                match event.kind {
                    PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                        if !dragging_this
                            && !self.clock_locked
                            && !self.clock_press_aborted
                            && let Some((pw_idx, t0, p0)) = self.clock_press_started
                            && pw_idx == w_idx
                        {
                            if t0.elapsed() >= Duration::from_millis(260) {
                                self.clock_dragging = Some(w_idx);
                                self.clock_drag_offset = p0;
                            } else if pos.distance(p0) > 10.0 {
                                self.clock_press_aborted = true;
                            }
                        }
                        let dragging_now = self.clock_dragging == Some(w_idx);
                        if dragging_now && !self.clock_locked {
                            if let Some((cx, cy)) = linux::hypr_cursor_pos() {
                                moved_to = Some((
                                    (cx - self.clock_drag_offset.x).max(0.0),
                                    (cy - self.clock_drag_offset.y).max(0.0),
                                ));
                            } else {
                                let dx = pos.x - self.clock_drag_offset.x;
                                let dy = pos.y - self.clock_drag_offset.y;
                                if dx.abs() >= 1.0 || dy.abs() >= 1.0 {
                                    moved_to = Some((
                                        (self.widget_pos[w_idx].0 + dx).max(0.0),
                                        (self.widget_pos[w_idx].1 + dy).max(0.0),
                                    ));
                                }
                            }
                        }
                        if let Some(aux) = self.desktop_widgets[w_idx].as_mut() {
                            aux.pointer_inside = true;
                            let ev_pos = if dragging_now {
                                self.clock_drag_offset
                            } else {
                                pos
                            };
                            aux.pending_events.push(Event::PointerMoved(ev_pos));
                            aux.needs_redraw = true;
                        }
                    }
                    PointerEventKind::Leave { .. } => {
                        if !dragging_this
                            && let Some(aux) = self.desktop_widgets[w_idx].as_mut()
                        {
                            self.clock_press_started = None;
                            self.clock_press_aborted = false;
                            aux.pointer_inside = false;
                            aux.pending_events.push(Event::PointerGone);
                            aux.needs_redraw = true;
                        }
                    }
                    PointerEventKind::Press { button, .. } => {
                        if button == BTN_LEFT && !self.clock_locked {
                            self.clock_press_started = Some((w_idx, Instant::now(), pos));
                            self.clock_press_aborted = false;
                        }
                        if let (Some(btn), Some(aux)) = (
                            map_wayland_button(button),
                            self.desktop_widgets[w_idx].as_mut(),
                        ) {
                            aux.pending_events.push(Event::PointerButton {
                                pos,
                                button: btn,
                                pressed: true,
                                modifiers: Modifiers::NONE,
                            });
                            aux.needs_redraw = true;
                        }
                    }
                    PointerEventKind::Release { button, .. } => {
                        if button == BTN_LEFT {
                            self.clock_press_started = None;
                            self.clock_press_aborted = false;
                            if dragging_this {
                                self.clock_dragging = None;
                                self.clock_drag_save_pending = Some(w_idx);
                            }
                        }
                        if let (Some(btn), Some(aux)) = (
                            map_wayland_button(button),
                            self.desktop_widgets[w_idx].as_mut(),
                        ) {
                            aux.pending_events.push(Event::PointerButton {
                                pos,
                                button: btn,
                                pressed: false,
                                modifiers: Modifiers::NONE,
                            });
                            aux.needs_redraw = true;
                        }
                    }
                    PointerEventKind::Axis { .. } => {}
                }
                if let (Some((nx, ny)), Some(aux)) =
                    (moved_to, self.desktop_widgets[w_idx].as_ref())
                {
                    self.widget_pos[w_idx] = (nx, ny);
                    aux.layer
                        .set_margin(ny.round() as i32, 0, 0, nx.round() as i32);
                    aux.layer.commit();
                }
                continue;
            }

            for slot in [self.dock_bar.as_mut(), self.dock_all_apps.as_mut()]
                .into_iter()
                .flatten()
            {
                if slot.layer.wl_surface() == &event.surface {
                    push_pointer_to_aux(slot, event, pos);
                    break;
                }
            }
        }
    }
}

fn push_pointer_to_aux(aux: &mut AuxSurface, event: &PointerEvent, pos: Pos2) {
    match event.kind {
        PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
            aux.pointer_inside = true;
            aux.pending_events.push(Event::PointerMoved(pos));
            aux.needs_redraw = true;
        }
        PointerEventKind::Leave { .. } => {
            aux.pointer_inside = false;
            aux.pending_events.push(Event::PointerGone);
            aux.needs_redraw = true;
        }
        PointerEventKind::Press { button, .. } => {
            if let Some(btn) = map_wayland_button(button) {
                aux.pending_events.push(Event::PointerButton {
                    pos,
                    button: btn,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                });
                aux.needs_redraw = true;
            }
        }
        PointerEventKind::Release { button, .. } => {
            if let Some(btn) = map_wayland_button(button) {
                aux.pending_events.push(Event::PointerButton {
                    pos,
                    button: btn,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                });
                aux.needs_redraw = true;
            }
        }
        PointerEventKind::Axis {
            horizontal,
            vertical,
            ..
        } => {
            let dx = if horizontal.absolute.abs() > 0.0 {
                -(horizontal.absolute as f32)
            } else {
                -(horizontal.discrete as f32) * 20.0
            };
            let dy = if vertical.absolute.abs() > 0.0 {
                -(vertical.absolute as f32)
            } else {
                -(vertical.discrete as f32) * 20.0
            };
            if dx != 0.0 || dy != 0.0 {
                aux.pending_events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(dx, dy),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: Modifiers::NONE,
                });
                aux.needs_redraw = true;
            }
        }
    }
}

impl ProvidesRegistryState for WaylandState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(WaylandState);
delegate_output!(WaylandState);
delegate_shm!(WaylandState);
delegate_layer!(WaylandState);
delegate_seat!(WaylandState);
delegate_pointer!(WaylandState);
delegate_registry!(WaylandState);

fn map_wayland_button(button: u32) -> Option<PointerButton> {
    match button {
        BTN_LEFT => Some(PointerButton::Primary),
        BTN_RIGHT => Some(PointerButton::Secondary),
        BTN_MIDDLE => Some(PointerButton::Middle),
        _ => None,
    }
}

/// Skip egui tessellation/raster work when nothing changed and no animation deadline passed.
fn should_draw(needs_redraw: bool, repaint_after: Duration, since_last_draw: Duration) -> bool {
    needs_redraw || repaint_after.is_zero() || since_last_draw >= repaint_after
}

fn spawn_settings_ipc_listener(
    tx: mpsc::Sender<SettingsIpcCmd>,
    ping: calloop::ping::Ping,
) -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let sock_path = runtime.join(format!("liebert-settings-{}.sock", std::process::id()));
    let _ = std::fs::remove_file(&sock_path);
    let listener = UnixListener::bind(&sock_path).ok()?;
    std::thread::Builder::new()
        .name("settings-ipc-listener".to_owned())
        .stack_size(128 * 1024)
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let reader = BufReader::new(stream);
                for line in reader.lines().map_while(Result::ok) {
                    let cmd = match line.as_str() {
                        "config" => Some(SettingsIpcCmd::ConfigUpdated),
                        "todos" => Some(SettingsIpcCmd::TodosUpdated),
                        "test_notif" => Some(SettingsIpcCmd::TestNotification),
                        "cal_refresh" => Some(SettingsIpcCmd::CalendarRefresh),
                        "check_update" => Some(SettingsIpcCmd::CheckUpdate),
                        "install_update" => Some(SettingsIpcCmd::InstallUpdate),
                        "quit_for_update" => Some(SettingsIpcCmd::QuitForUpdate),
                        other => other
                            .strip_prefix("cal_url:")
                            .map(|url| SettingsIpcCmd::CalendarSetUrl(url.to_owned())),
                    };
                    if let Some(cmd) = cmd {
                        let _ = tx.send(cmd);
                        ping.ping();
                    }
                }
            }
        })
        .ok()?;
    Some(sock_path)
}

fn launch_or_focus_settings(child: &mut Option<Child>, ipc_sock: Option<&Path>) {
    if let Some(proc) = child.as_mut() {
        match proc.try_wait() {
            Ok(None) => {
                let _ = crate::platform::bring_window_to_front(SETTINGS_WINDOW_TITLE);
                return;
            }
            Ok(Some(_)) | Err(_) => {
                *child = None;
            }
        }
    }
    let Some(exe) =
        platform::sibling_binary_path("liebert-settings").or_else(|| std::env::current_exe().ok())
    else {
        return;
    };
    let mut cmd = Command::new(exe);
    cmd.arg("--settings");
    if let Some(sock) = ipc_sock {
        cmd.arg("--ipc-sock").arg(sock);
    }
    if let Ok(spawned) = cmd.spawn() {
        *child = Some(spawned);
    }
}

struct SocketCleanup(Option<PathBuf>, Option<Child>);

impl Drop for SocketCleanup {
    fn drop(&mut self) {
        if let Some(mut child) = self.1.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn try_run_layer_shell(
    config: Config,
    tray: Option<TrayController>,
    demo_mode: bool,
    initial_w: f32,
    initial_h: f32,
    initial_y: f32,
) -> Result<(), String> {
    let conn =
        Connection::connect_to_env().map_err(|e| format!("Wayland connection unavailable: {e}"))?;
    let (globals, mut event_queue) =
        registry_queue_init(&conn).map_err(|e| format!("Wayland registry init failed: {e}"))?;
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh)
        .map_err(|e| format!("wl_compositor unavailable: {e}"))?;
    let layer_shell =
        LayerShell::bind(&globals, &qh).map_err(|e| format!("wlr-layer-shell unavailable: {e}"))?;
    let shm_state = Shm::bind(&globals, &qh).map_err(|e| format!("wl_shm unavailable: {e}"))?;

    linux::prepare_layer_shell_rules(LAYER_NAMESPACE);

    let init_w = initial_w.round().max(1.0) as u32;
    let init_h = initial_h.round().max(1.0) as u32;
    let init_margin_top = initial_y.round() as i32;
    let empty_region = Region::new(&compositor).ok();

    let mut event_loop: EventLoop<WaylandState> =
        EventLoop::try_new().map_err(|e| format!("calloop init failed: {e}"))?;
    let loop_handle = event_loop.handle();

    let mut wl_state = WaylandState {
        registry_state: RegistryState::new(&globals),
        compositor,
        layer_shell,
        shm_state,
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        layer: None,
        empty_region,
        pointer: None,
        keyboard: None,
        configured: false,
        ever_configured: false,
        surface_closed: false,
        needs_recreate: false,
        needs_redraw: true,
        scale_factor: 1,
        logical_width: init_w,
        logical_height: init_h,
        pointer_inside: false,
        last_pointer_pos: Pos2::ZERO,
        modifiers: Modifiers::NONE,
        loop_handle: loop_handle.clone(),
        pending_events: Vec::new(),
        desktop_widgets: Default::default(),
        dock_bar: None,
        dock_all_apps: None,
        kbd_target_all_apps: false,
        clock_locked: config.desktop_clock_locked,
        clock_dragging: None,
        clock_press_started: None,
        clock_press_aborted: false,
        clock_drag_offset: Pos2::ZERO,
        widget_pos: [
            DesktopWidgetKind::Clock.position(&config),
            DesktopWidgetKind::Visualizer.position(&config),
            DesktopWidgetKind::Calendar.position(&config),
            DesktopWidgetKind::Controls.position(&config),
            DesktopWidgetKind::Lyric.position(&config),
        ],
        clock_drag_save_pending: None,
    };
    wl_state.create_layer_surface(
        &qh,
        init_w,
        init_h,
        init_margin_top,
        !config.auto_hide_when_idle,
    );

    let startup_deadline = Instant::now() + Duration::from_secs(2);
    while !wl_state.configured && Instant::now() < startup_deadline {
        event_queue
            .blocking_dispatch(&mut wl_state)
            .map_err(|e| format!("Wayland initial configure failed: {e}"))?;
        if wl_state.surface_closed {
            // If compositor had no outputs ready yet, wait cleanly in the main loop;
            // only abort before entering if outputs were present and still rejected immediately.
            break;
        }
    }
    if wl_state.surface_closed && wl_state.output_state.outputs().next().is_some() {
        return Err("wlr-layer-shell surface closed before first configure".to_owned());
    }

    // 192 KB initial SHM pool covers the idle/compact pill without GPU driver overhead.
    const BASE_SHM_POOL_BYTES: usize = 192 * 1024;
    let mut pool = SlotPool::new(BASE_SHM_POOL_BYTES, &wl_state.shm_state)
        .map_err(|e| format!("wl_shm SlotPool init failed: {e}"))?;
    let mut pool_peak_frame_bytes = 0usize;
    let mut soft_canvas = SoftCanvas::new();
    let mut active_buffer: Option<Buffer> = None;

    let egui_ctx = egui::Context::default();
    ui::apply_configured_fonts_light(&egui_ctx, &config.font_name);

    WaylandSource::new(conn.clone(), event_queue)
        .insert(loop_handle.clone())
        .map_err(|e| format!("WaylandSource insert failed: {e}"))?;

    let (ping, ping_source) = make_ping().map_err(|e| format!("calloop ping failed: {e}"))?;
    loop_handle
        .insert_source(ping_source, |_, _, state| {
            state.needs_redraw = true;
        })
        .map_err(|e| format!("Ping source insert failed: {e}"))?;

    let (event_tx, event_rx) = mpsc::channel();
    let (lyrics_req_tx, lyrics_req_rx) = mpsc::channel();
    let (media_cmd_tx, media_cmd_rx) = mpsc::channel();
    let (calendar_cmd_tx, calendar_cmd_rx) = mpsc::channel();
    let (sysmon_cmd_tx, sysmon_cmd_rx) = mpsc::channel();

    let wake_ping = ping.clone();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || wake_ping.ping());

    platform::spawn_listener(event_tx.clone(), wake.clone());
    platform::spawn_media_listener(event_tx.clone(), media_cmd_rx, wake.clone());
    platform::spawn_fullscreen_watcher(event_tx.clone(), wake.clone());
    lyrics::spawn_lyrics_worker(lyrics_req_rx, event_tx.clone(), wake.clone());
    calendar::spawn_calendar_worker(
        config.google_calendar_ics_url.clone(),
        calendar_cmd_rx,
        event_tx.clone(),
        wake.clone(),
    );
    crate::sysmon::spawn_sysmon_worker(
        sysmon_cmd_rx,
        config.taskbar_monitor_enabled
            || config.idle_display == crate::config::IdleDisplayMode::System,
        config.taskbar_interval_ms,
        config.taskbar_show_disk,
        config.taskbar_show_network,
        event_tx,
        wake.clone(),
    );
    let controls = crate::controls::ControlsHandle::spawn(wake);

    let (settings_tx, settings_rx) = mpsc::channel();
    let ipc_sock_path = spawn_settings_ipc_listener(settings_tx, ping);
    let mut cleanup = SocketCleanup(ipc_sock_path, None);

    let mut app = IslandApp::new(
        config,
        AppChannels {
            event_rx,
            lyrics_req_tx,
            media_cmd_tx,
            calendar_cmd_tx,
            ui_ctrl_rx: None,
            daemon_tx: None,
            sysmon_cmd_tx: Some(sysmon_cmd_tx),
            controls_cmd_tx: Some(controls.cmd_tx),
            controls_snap_rx: Some(controls.snap_rx),
        },
        tray,
        demo_mode,
    );

    let start_time = Instant::now();
    let mut committed_w = init_w;
    let mut committed_h = init_h;
    let mut committed_margin_top = init_margin_top;
    let mut committed_visible = wl_state.layer.is_some();
    let mut committed_scale = wl_state.scale_factor.max(1);
    let mut hidden_frame_committed = false;
    let mut fallback_reason: Option<String> = None;
    let mut last_draw = Instant::now();
    let mut last_recreate_attempt = Instant::now() - Duration::from_secs(5);
    let mut recreate_backoff = Duration::from_millis(120);
    let mut widget_hosts: [AuxRenderHost; 5] = std::array::from_fn(|_| AuxRenderHost::new());
    let mut dock_host = AuxRenderHost::new();
    let mut all_apps_host = AuxRenderHost::new();
    let mut dock_state = DockRuntimeState::default();

    loop {
        let mut quit_for_update = false;
        while let Ok(cmd) = settings_rx.try_recv() {
            match cmd {
                SettingsIpcCmd::ConfigUpdated => {
                    let loaded = Config::load();
                    wl_state.clock_locked = loaded.desktop_clock_locked;
                    if wl_state.clock_dragging.is_none() {
                        for (idx, kind) in DesktopWidgetKind::ALL.iter().enumerate() {
                            wl_state.widget_pos[idx] = kind.position(&loaded);
                        }
                    }
                    for aux in wl_state.desktop_widgets.iter_mut().flatten() {
                        aux.needs_redraw = true;
                    }
                    if let Some(aux) = wl_state.dock_bar.as_mut() {
                        aux.needs_redraw = true;
                    }
                    if let Some(aux) = wl_state.dock_all_apps.as_mut() {
                        aux.needs_redraw = true;
                    }
                    app.apply_external_config(loaded, &egui_ctx);
                }
                SettingsIpcCmd::TodosUpdated => {
                    app.reload_todos(&egui_ctx);
                }
                SettingsIpcCmd::TestNotification => {
                    app.trigger_test_notification(&egui_ctx);
                }
                SettingsIpcCmd::CalendarSetUrl(url) => {
                    app.send_calendar_command(CalendarCommand::SetUrl(url));
                }
                SettingsIpcCmd::CalendarRefresh => {
                    app.send_calendar_command(CalendarCommand::Refresh);
                }
                SettingsIpcCmd::CheckUpdate => {
                    app.trigger_update_check(&egui_ctx, true);
                }
                SettingsIpcCmd::InstallUpdate => {
                    app.trigger_update_install(&egui_ctx);
                }
                SettingsIpcCmd::QuitForUpdate => {
                    quit_for_update = true;
                }
            }
            wl_state.needs_redraw = true;
        }
        if quit_for_update {
            break;
        }

        let step = app.step_logic(
            &egui_ctx,
            OverlayBackendMode::WaylandLayerShell,
            wl_state.pointer_inside,
        );

        if step.want_exit {
            break;
        }
        if step.open_settings_requested {
            launch_or_focus_settings(&mut cleanup.1, cleanup.0.as_deref());
        }

        sync_wayland_aux_widgets(
            &qh,
            &conn,
            &mut wl_state,
            &mut app,
            &mut widget_hosts,
            &mut dock_host,
            &mut all_apps_host,
            &mut dock_state,
            &start_time,
        );

        let want_w = if step.visible {
            step.size.x.round().max(1.0) as u32
        } else {
            1
        };
        let want_h = if step.visible {
            step.size.y.round().max(1.0) as u32
        } else {
            1
        };
        let want_margin_top = step.top_y.round() as i32;
        let cur_scale = wl_state.scale_factor.max(1);

        // Recreate layer surface cleanly after Hyprland DPMS sleep, monitor hotplug, or config reload.
        if wl_state.layer.is_none() || wl_state.surface_closed || wl_state.needs_recreate {
            active_buffer = None;
            hidden_frame_committed = false;
            if wl_state.output_state.outputs().next().is_some()
                && last_recreate_attempt.elapsed() >= recreate_backoff
            {
                last_recreate_attempt = Instant::now();
                recreate_backoff = (recreate_backoff * 2).min(Duration::from_secs(2));
                linux::prepare_layer_shell_rules(LAYER_NAMESPACE);
                wl_state.create_layer_surface(&qh, want_w, want_h, want_margin_top, step.visible);
                committed_w = want_w;
                committed_h = want_h;
                committed_margin_top = want_margin_top;
                committed_visible = step.visible;
                committed_scale = 1;
                let _ = conn.flush();
            }
            if event_loop
                .dispatch(Some(Duration::from_millis(60)), &mut wl_state)
                .is_err()
            {
                if !wl_state.ever_configured {
                    fallback_reason = Some("Wayland event loop dispatch failed".to_owned());
                }
                break;
            }
            continue;
        }

        if !wl_state.configured {
            if event_loop
                .dispatch(Some(Duration::from_millis(20)), &mut wl_state)
                .is_err()
            {
                if !wl_state.ever_configured {
                    fallback_reason = Some("Wayland initial configure dispatch failed".to_owned());
                }
                break;
            }
            continue;
        }

        // Surface has been healthy and configured; reset recreation backoff.
        if last_recreate_attempt.elapsed() > Duration::from_secs(2) {
            recreate_backoff = Duration::from_millis(120);
        }

        let Some(layer) = wl_state.layer.as_ref() else {
            continue;
        };
        let wl_surface = layer.wl_surface();

        if !step.visible {
            let need_hidden_commit = !hidden_frame_committed
                || committed_visible
                || want_margin_top != committed_margin_top;
            if need_hidden_commit {
                if committed_visible && let Some(region) = &wl_state.empty_region {
                    wl_surface.set_input_region(Some(region.wl_region()));
                    wl_state.pointer_inside = false;
                }
                if committed_w != 1 || committed_h != 1 {
                    layer.set_size(1, 1);
                }
                if want_margin_top != committed_margin_top {
                    layer.set_margin(want_margin_top, 0, 0, 0);
                }
                if committed_scale != 1 {
                    wl_surface.set_buffer_scale(1);
                }
                if let Ok((buffer, bytes)) = pool.create_buffer(1, 1, 4, wl_shm::Format::Argb8888) {
                    bytes[..4].fill(0);
                    let _ = buffer.attach_to(wl_surface);
                    wl_surface.damage_buffer(0, 0, 1, 1);
                    wl_surface.commit();
                    active_buffer = Some(buffer);
                } else {
                    wl_surface.commit();
                }
                let _ = conn.flush();
                if pool_peak_frame_bytes > BASE_SHM_POOL_BYTES {
                    active_buffer = None;
                    if let Ok(fresh) = SlotPool::new(BASE_SHM_POOL_BYTES, &wl_state.shm_state) {
                        pool = fresh;
                        pool_peak_frame_bytes = 4;
                    }
                    platform::trim_heap();
                } else if committed_visible {
                    platform::trim_heap();
                }
                committed_w = 1;
                committed_h = 1;
                committed_margin_top = want_margin_top;
                committed_visible = false;
                committed_scale = 1;
                hidden_frame_committed = true;
                wl_state.needs_redraw = false;
                wl_state.pending_events.clear();
            }

            if event_loop
                .dispatch(Some(Duration::from_millis(80)), &mut wl_state)
                .is_err()
            {
                if !wl_state.ever_configured {
                    fallback_reason = Some("Wayland event loop dispatch failed".to_owned());
                }
                break;
            }
            continue;
        }

        hidden_frame_committed = false;
        let state_changed = !committed_visible
            || want_w != committed_w
            || want_h != committed_h
            || want_margin_top != committed_margin_top
            || cur_scale != committed_scale;

        if !state_changed
            && !should_draw(
                wl_state.needs_redraw,
                step.repaint_after,
                last_draw.elapsed(),
            )
        {
            if event_loop
                .dispatch(Some(Duration::from_millis(20)), &mut wl_state)
                .is_err()
            {
                if !wl_state.ever_configured {
                    fallback_reason = Some("Wayland event loop dispatch failed".to_owned());
                }
                break;
            }
            continue;
        }
        last_draw = Instant::now();

        let phys_w_px = (want_w * cur_scale as u32).max(1);
        let phys_h_px = (want_h * cur_scale as u32).max(1);
        let ppp = cur_scale as f32;

        let raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(want_w as f32, want_h as f32),
            )),
            max_texture_side: Some(1024),
            time: Some(start_time.elapsed().as_secs_f64()),
            events: std::mem::take(&mut wl_state.pending_events),
            ..Default::default()
        };

        egui_ctx.set_pixels_per_point(ppp);
        let mut full_output = egui_ctx.run_ui(raw_input, |ui| {
            app.render_island_ui(ui, false);
        });
        for cmd in &full_output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = cmd {
                super::wayland_settings::copy_to_wayland_clipboard(text);
            }
        }

        let clipped_primitives = egui_ctx.tessellate(full_output.shapes, ppp);
        soft_canvas.update_textures_before_paint(&mut full_output.textures_delta);

        let stride = (phys_w_px * 4) as i32;
        let frame_bytes = (phys_w_px as usize).saturating_mul(phys_h_px as usize) * 4;
        pool_peak_frame_bytes = pool_peak_frame_bytes.max(frame_bytes);
        if frame_bytes <= BASE_SHM_POOL_BYTES / 3 && pool_peak_frame_bytes > BASE_SHM_POOL_BYTES {
            // Reclaim expanded-card SHM pages once collapsed back to the idle pill.
            active_buffer = None;
            if let Ok(fresh) = SlotPool::new(BASE_SHM_POOL_BYTES, &wl_state.shm_state) {
                pool = fresh;
                pool_peak_frame_bytes = frame_bytes;
                platform::trim_heap();
            }
        }
        if let Ok((buffer, bytes)) = pool.create_buffer(
            phys_w_px as i32,
            phys_h_px as i32,
            stride,
            wl_shm::Format::Argb8888,
        ) {
            soft_canvas.rasterize(phys_w_px, phys_h_px, ppp, &clipped_primitives, bytes, true);

            if !committed_visible {
                wl_surface.set_input_region(None);
            }
            if want_w != committed_w || want_h != committed_h {
                layer.set_size(want_w, want_h);
            }
            if want_margin_top != committed_margin_top {
                layer.set_margin(want_margin_top, 0, 0, 0);
            }
            if cur_scale != committed_scale {
                wl_surface.set_buffer_scale(cur_scale);
            }
            let _ = buffer.attach_to(wl_surface);
            wl_surface.damage_buffer(0, 0, phys_w_px as i32, phys_h_px as i32);
            wl_surface.commit();
            active_buffer = Some(buffer);

            committed_w = want_w;
            committed_h = want_h;
            committed_margin_top = want_margin_top;
            committed_visible = true;
            committed_scale = cur_scale;
        }
        soft_canvas.free_textures_after_paint(full_output.textures_delta);

        let _ = conn.flush();
        wl_state.needs_redraw = false;

        let wait = if step.repaint_after.is_zero() {
            Duration::from_millis(8)
        } else {
            step.repaint_after.min(Duration::from_millis(80))
        };
        if event_loop.dispatch(Some(wait), &mut wl_state).is_err() {
            if !wl_state.ever_configured {
                fallback_reason = Some("Wayland event loop dispatch failed".to_owned());
            }
            break;
        }
    }

    drop(active_buffer);
    for host in &mut widget_hosts {
        host.clear();
    }
    dock_host.clear();
    all_apps_host.clear();
    match fallback_reason {
        Some(reason) => Err(reason),
        None => Ok(()),
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_wayland_aux_widgets(
    qh: &QueueHandle<WaylandState>,
    conn: &Connection,
    wl_state: &mut WaylandState,
    app: &mut IslandApp,
    widget_hosts: &mut [AuxRenderHost; 5],
    dock_host: &mut AuxRenderHost,
    all_apps_host: &mut AuxRenderHost,
    dock_state: &mut DockRuntimeState,
    start_time: &Instant,
) {
    let now = Instant::now();
    let mut flushed = false;
    let screen_w = platform::primary_monitor_logical_width(1.0).max(640.0);

    // 1. Desktop Widgets (Layer::Bottom, independent per-widget drag & surfaces)
    let mut widget_ctx_mutated = false;
    for (w_idx, kind) in DesktopWidgetKind::ALL.iter().enumerate() {
        let clock_host = &mut widget_hosts[w_idx];
        if kind.is_enabled(app.config()) {
            let want_sz = estimate_single_widget_size(app.config(), *kind);
            let want_w = want_sz.x.round().max(40.0) as u32;
            let want_h = want_sz.y.round().max(24.0) as u32;
            if wl_state.desktop_widgets[w_idx].is_none() {
                let aux = wl_state.create_aux_surface(
                    qh,
                    AuxSurfaceSpec {
                        layer_level: Layer::Bottom,
                        anchor: Anchor::TOP | Anchor::LEFT,
                        kbd: KeyboardInteractivity::None,
                        namespace: CLOCK_NAMESPACE,
                        width: want_w,
                        height: want_h,
                        margin_top: wl_state.widget_pos[w_idx].1.round().max(0.0) as i32,
                        margin_bottom: 0,
                        margin_left: wl_state.widget_pos[w_idx].0.round().max(0.0) as i32,
                    },
                );
                wl_state.desktop_widgets[w_idx] = Some(aux);
                flushed = true;
            }
            if wl_state.clock_dragging.is_none()
                && !wl_state.clock_locked
                && !wl_state.clock_press_aborted
                && let Some((pw_idx, t0, p0)) = wl_state.clock_press_started
                && pw_idx == w_idx
                && t0.elapsed() >= Duration::from_millis(260)
            {
                wl_state.clock_dragging = Some(w_idx);
                wl_state.clock_drag_offset = p0;
                if let Some(aux) = wl_state.desktop_widgets[w_idx].as_mut() {
                    aux.needs_redraw = true;
                }
            }
            if wl_state.clock_drag_save_pending == Some(w_idx) {
                wl_state.clock_drag_save_pending = None;
                let nx = wl_state.widget_pos[w_idx]
                    .0
                    .clamp(0.0, (screen_w - want_w as f32).max(0.0));
                let ny = wl_state.widget_pos[w_idx].1.max(0.0);
                wl_state.widget_pos[w_idx] = (nx, ny);
                let cfg = app.config_mut();
                kind.set_position(cfg, nx, ny);
                let _ = cfg.save();
            }
            if let Some(aux) = wl_state.desktop_widgets[w_idx].as_mut()
                && aux.configured
            {
                let x_i = wl_state.widget_pos[w_idx].0.round().max(0.0) as i32;
                let y_i = wl_state.widget_pos[w_idx].1.round().max(0.0) as i32;
                let pos_or_size_changed = want_w != clock_host.committed_w
                    || want_h != clock_host.committed_h
                    || x_i != clock_host.committed_x
                    || y_i != clock_host.committed_y
                    || aux.scale_factor != clock_host.committed_scale;
                let animated_widget = matches!(
                    kind,
                    DesktopWidgetKind::Visualizer | DesktopWidgetKind::Lyric
                );
                let time_due = now >= clock_host.next_repaint
                    || animated_widget
                    || (app.config().desktop_clock_show_seconds
                        && clock_host.last_draw.elapsed() >= Duration::from_millis(500));
                if pos_or_size_changed || aux.needs_redraw || time_due {
                    let font_name = app.config().font_name.clone();
                    let cfg_snap = app.config().clone();
                    let scale = aux.scale_factor.max(1);
                    let ppp = scale as f32;
                    let events = std::mem::take(&mut aux.pending_events);
                    let raw_input = RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(want_w as f32, want_h as f32),
                        )),
                        max_texture_side: Some(1024),
                        time: Some(start_time.elapsed().as_secs_f64()),
                        events,
                        ..Default::default()
                    };
                    let ctx = clock_host.ensure_ctx(&font_name).clone();
                    ctx.set_pixels_per_point(ppp);
                    let mut out_action = Default::default();
                    let mut full_output = ctx.run_ui(raw_input, |ui| {
                        out_action = render_single_widget_ui(ui, &cfg_snap, *kind);
                    });
                    let mut widget_saved_now = false;
                    if let Some(ctx_act) = out_action.context_action
                        && crate::ui::desktop_clock::apply_widget_context_action(
                            ctx_act,
                            app.config_mut(),
                        )
                    {
                        let _ = app.config().save();
                        app.send_config_to_daemon(app.config().clone());
                        widget_saved_now = true;
                        widget_ctx_mutated = true;
                    }
                    let clipped = ctx.tessellate(full_output.shapes, ppp);
                    clock_host
                        .soft
                        .update_textures_before_paint(&mut full_output.textures_delta);
                    let phys_w = (want_w * scale as u32).max(1);
                    let phys_h = (want_h * scale as u32).max(1);
                    let byte_len = (phys_w as usize) * (phys_h as usize) * 4;
                    if clock_host.pool.is_none()
                        || clock_host
                            .pool
                            .as_ref()
                            .is_some_and(|p| p.len() < byte_len.max(4096))
                    {
                        clock_host.active_buffer = None;
                        clock_host.pool =
                            SlotPool::new((byte_len * 2).max(64 * 1024), &wl_state.shm_state).ok();
                    }
                    if let Some(pool) = clock_host.pool.as_mut()
                        && let Ok((buf, bytes)) = pool.create_buffer(
                            phys_w as i32,
                            phys_h as i32,
                            (phys_w * 4) as i32,
                            wl_shm::Format::Argb8888,
                        )
                    {
                        clock_host
                            .soft
                            .rasterize(phys_w, phys_h, ppp, &clipped, bytes, true);
                        let wl_surf = aux.layer.wl_surface();
                        if want_w != clock_host.committed_w || want_h != clock_host.committed_h {
                            aux.layer.set_size(want_w, want_h);
                        }
                        if x_i != clock_host.committed_x || y_i != clock_host.committed_y {
                            aux.layer.set_margin(y_i, 0, 0, x_i);
                        }
                        if scale != clock_host.committed_scale {
                            wl_surf.set_buffer_scale(scale);
                        }
                        let _ = buf.attach_to(wl_surf);
                        wl_surf.damage_buffer(0, 0, phys_w as i32, phys_h as i32);
                        wl_surf.commit();
                        clock_host.active_buffer = Some(buf);
                        clock_host.committed_w = want_w;
                        clock_host.committed_h = want_h;
                        clock_host.committed_x = x_i;
                        clock_host.committed_y = y_i;
                        clock_host.committed_scale = scale;
                        flushed = true;
                    }
                    clock_host
                        .soft
                        .free_textures_after_paint(full_output.textures_delta);
                    aux.needs_redraw = widget_saved_now;
                    clock_host.last_draw = now;
                    let step_ms = if animated_widget {
                        33
                    } else if cfg_snap.desktop_clock_show_seconds {
                        500
                    } else {
                        5000
                    };
                    clock_host.next_repaint = if widget_saved_now {
                        now
                    } else {
                        now + Duration::from_millis(step_ms)
                    };
                }
            }
        } else if wl_state.desktop_widgets[w_idx].is_some() {
            wl_state.desktop_widgets[w_idx] = None;
            if wl_state.clock_dragging == Some(w_idx) {
                wl_state.clock_dragging = None;
            }
            clock_host.clear();
            platform::trim_heap();
            flushed = true;
        }
    }
    if widget_ctx_mutated {
        for aux in wl_state.desktop_widgets.iter_mut().flatten() {
            aux.needs_redraw = true;
        }
        if let Some(aux) = wl_state.dock_bar.as_mut() {
            aux.needs_redraw = true;
        }
    }

    // 2. Desktop Dock (Layer::Top) + All Apps Floating Popup (Layer::Overlay)
    if app.config().dock_enabled && !app.is_any_fullscreen_active() {
        let super_tapped = crate::dock::poll_super_key_tap();
        if super_tapped {
            crate::ui::dock::trigger_super_all_apps(dock_state);
        }
        let running_changed = dock_state.refresh_running_if_due(now);
        let dock_sz = estimate_dock_bar_size(app.config(), dock_state);
        let want_w = dock_sz.x.round().max(64.0) as u32;
        let want_h = dock_sz.y.round().max(32.0) as u32;
        let dock_pos = app.config().dock_position;
        let edge_m = app.config().dock_edge_margin.clamp(0.0, 64.0).round() as i32;
        if wl_state.dock_bar.is_none() {
            let (anchor, m_bot, m_left) = match dock_pos {
                crate::config::DockPosition::Bottom => (Anchor::BOTTOM, edge_m, 0),
                crate::config::DockPosition::Left => (Anchor::LEFT, 0, edge_m),
                crate::config::DockPosition::Right => (Anchor::RIGHT, 0, 0),
            };
            let aux = wl_state.create_aux_surface(
                qh,
                AuxSurfaceSpec {
                    layer_level: Layer::Top,
                    anchor,
                    kbd: KeyboardInteractivity::None,
                    namespace: DOCK_NAMESPACE,
                    width: want_w,
                    height: want_h,
                    margin_top: 0,
                    margin_bottom: m_bot,
                    margin_left: m_left,
                },
            );
            if dock_pos == crate::config::DockPosition::Right {
                aux.layer.set_margin(0, edge_m, 0, 0);
                aux.layer.commit();
            }
            wl_state.dock_bar = Some(aux);
            flushed = true;
        }
        if let Some(aux) = wl_state.dock_bar.as_mut()
            && aux.configured
        {
            let (anchor, m_top, m_right, m_bot, m_left) = match dock_pos {
                crate::config::DockPosition::Bottom => (Anchor::BOTTOM, 0, 0, edge_m, 0),
                crate::config::DockPosition::Left => (Anchor::LEFT, 0, 0, 0, edge_m),
                crate::config::DockPosition::Right => (Anchor::RIGHT, 0, edge_m, 0, 0),
            };
            aux.layer.set_anchor(anchor);
            aux.layer.set_margin(m_top, m_right, m_bot, m_left);
            let size_changed = want_w != dock_host.committed_w
                || want_h != dock_host.committed_h
                || aux.scale_factor != dock_host.committed_scale;
            if size_changed
                || aux.needs_redraw
                || running_changed
                || dock_state.needs_animation_tick()
            {
                let font_name = app.config().font_name.clone();
                let scale = aux.scale_factor.max(1);
                let ppp = scale as f32;
                let events = std::mem::take(&mut aux.pending_events);
                let raw_input = RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(want_w as f32, want_h as f32),
                    )),
                    max_texture_side: Some(1024),
                    time: Some(start_time.elapsed().as_secs_f64()),
                    events,
                    ..Default::default()
                };
                let ctx = dock_host.ensure_ctx(&font_name).clone();
                ctx.set_pixels_per_point(ppp);
                let mut dock_action = Default::default();
                let mut full_output = ctx.run_ui(raw_input, |ui| {
                    dock_action = render_dock_bar(ui, app.config_mut(), dock_state);
                });
                if crate::ui::dock::apply_dock_ui_action(dock_action, dock_state) {
                    let _ = app.config().save();
                    app.send_config_to_daemon(app.config().clone());
                }

                let clipped = ctx.tessellate(full_output.shapes, ppp);
                dock_host
                    .soft
                    .update_textures_before_paint(&mut full_output.textures_delta);
                let phys_w = (want_w * scale as u32).max(1);
                let phys_h = (want_h * scale as u32).max(1);
                let byte_len = (phys_w as usize) * (phys_h as usize) * 4;
                if dock_host.pool.is_none()
                    || dock_host
                        .pool
                        .as_ref()
                        .is_some_and(|p| p.len() < byte_len.max(4096))
                {
                    dock_host.active_buffer = None;
                    dock_host.pool =
                        SlotPool::new((byte_len * 2).max(96 * 1024), &wl_state.shm_state).ok();
                }
                if let Some(pool) = dock_host.pool.as_mut()
                    && let Ok((buf, bytes)) = pool.create_buffer(
                        phys_w as i32,
                        phys_h as i32,
                        (phys_w * 4) as i32,
                        wl_shm::Format::Argb8888,
                    )
                {
                    dock_host
                        .soft
                        .rasterize(phys_w, phys_h, ppp, &clipped, bytes, true);
                    let wl_surf = aux.layer.wl_surface();
                    if want_w != dock_host.committed_w || want_h != dock_host.committed_h {
                        aux.layer.set_size(want_w, want_h);
                    }
                    if scale != dock_host.committed_scale {
                        wl_surf.set_buffer_scale(scale);
                    }
                    if let Ok(region) = Region::new(&wl_state.compositor) {
                        for r in dock_active_input_rects(
                            app.config(),
                            dock_state,
                            want_w as f32,
                            want_h as f32,
                        ) {
                            region.add(
                                r.left().floor() as i32,
                                r.top().floor() as i32,
                                r.width().ceil().max(1.0) as i32,
                                r.height().ceil().max(1.0) as i32,
                            );
                        }
                        wl_surf.set_input_region(Some(region.wl_region()));
                    }
                    let _ = buf.attach_to(wl_surf);
                    wl_surf.damage_buffer(0, 0, phys_w as i32, phys_h as i32);
                    wl_surf.commit();
                    dock_host.active_buffer = Some(buf);
                    dock_host.committed_w = want_w;
                    dock_host.committed_h = want_h;
                    dock_host.committed_scale = scale;
                    flushed = true;
                }
                dock_host
                    .soft
                    .free_textures_after_paint(full_output.textures_delta);
                aux.needs_redraw = false;
                dock_host.last_draw = now;
            }
        }

        if dock_state.all_apps_open {
            let pop_w = ALL_APPS_POPUP_SIZE.x.round() as u32;
            let pop_h = ALL_APPS_POPUP_SIZE.y.round() as u32;
            let screen_h = 900.0_f32;
            let pop_pos = compute_all_apps_popup_pos(
                app.config(),
                screen_w,
                screen_h,
                app.config().dock_icon_size + 26.0,
            );
            let left_m = pop_pos.x.round() as i32;
            let top_m = pop_pos.y.round() as i32;
            if wl_state.dock_all_apps.is_none() {
                let aux = wl_state.create_aux_surface(
                    qh,
                    AuxSurfaceSpec {
                        layer_level: Layer::Overlay,
                        anchor: Anchor::TOP | Anchor::LEFT,
                        kbd: KeyboardInteractivity::OnDemand,
                        namespace: ALL_APPS_NAMESPACE,
                        width: pop_w,
                        height: pop_h,
                        margin_top: top_m,
                        margin_bottom: 0,
                        margin_left: left_m,
                    },
                );
                wl_state.dock_all_apps = Some(aux);
                flushed = true;
            }
            if let Some(aux) = wl_state.dock_all_apps.as_mut()
                && aux.configured
            {
                let moved = left_m != all_apps_host.committed_x
                    || top_m != all_apps_host.committed_y
                    || aux.scale_factor != all_apps_host.committed_scale;
                if moved || aux.needs_redraw || all_apps_host.committed_w == 0 {
                    let font_name = app.config().font_name.clone();
                    let scale = aux.scale_factor.max(1);
                    let ppp = scale as f32;
                    let events = std::mem::take(&mut aux.pending_events);
                    let esc_pressed = events.iter().any(|e| {
                        matches!(
                            e,
                            Event::Key {
                                key: egui::Key::Escape,
                                pressed: true,
                                ..
                            }
                        )
                    });
                    let raw_input = RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(pop_w as f32, pop_h as f32),
                        )),
                        max_texture_side: Some(1024),
                        time: Some(start_time.elapsed().as_secs_f64()),
                        events,
                        ..Default::default()
                    };
                    let ctx = all_apps_host.ensure_ctx(&font_name).clone();
                    ctx.set_pixels_per_point(ppp);
                    let mut pop_action = Default::default();
                    let mut full_output = ctx.run_ui(raw_input, |ui| {
                        pop_action = render_all_apps_popup(ui, app.config_mut(), dock_state);
                    });
                    if esc_pressed {
                        dock_state.all_apps_open = false;
                        dock_state.free_popup_cache();
                        dock_state.all_apps_ctx_menu = None;
                    }
                    let cfg_changed = crate::ui::dock::apply_dock_ui_action(pop_action, dock_state);
                    if cfg_changed {
                        let _ = app.config().save();
                        if let Some(d_aux) = wl_state.dock_bar.as_mut() {
                            d_aux.needs_redraw = true;
                        }
                    }

                    if dock_state.all_apps_open {
                        let clipped = ctx.tessellate(full_output.shapes, ppp);
                        all_apps_host
                            .soft
                            .update_textures_before_paint(&mut full_output.textures_delta);
                        let phys_w = (pop_w * scale as u32).max(1);
                        let phys_h = (pop_h * scale as u32).max(1);
                        let byte_len = (phys_w as usize) * (phys_h as usize) * 4;
                        if all_apps_host.pool.is_none()
                            || all_apps_host
                                .pool
                                .as_ref()
                                .is_some_and(|p| p.len() < byte_len.max(4096))
                        {
                            all_apps_host.active_buffer = None;
                            all_apps_host.pool =
                                SlotPool::new((byte_len * 2).max(256 * 1024), &wl_state.shm_state)
                                    .ok();
                        }
                        if let Some(pool) = all_apps_host.pool.as_mut()
                            && let Ok((buf, bytes)) = pool.create_buffer(
                                phys_w as i32,
                                phys_h as i32,
                                (phys_w * 4) as i32,
                                wl_shm::Format::Argb8888,
                            )
                        {
                            all_apps_host
                                .soft
                                .rasterize(phys_w, phys_h, ppp, &clipped, bytes, true);
                            let wl_surf = aux.layer.wl_surface();
                            if left_m != all_apps_host.committed_x
                                || top_m != all_apps_host.committed_y
                            {
                                aux.layer.set_margin(top_m, 0, 0, left_m);
                            }
                            if scale != all_apps_host.committed_scale {
                                wl_surf.set_buffer_scale(scale);
                            }
                            let _ = buf.attach_to(wl_surf);
                            wl_surf.damage_buffer(0, 0, phys_w as i32, phys_h as i32);
                            wl_surf.commit();
                            all_apps_host.active_buffer = Some(buf);
                            all_apps_host.committed_w = pop_w;
                            all_apps_host.committed_h = pop_h;
                            all_apps_host.committed_x = left_m;
                            all_apps_host.committed_y = top_m;
                            all_apps_host.committed_scale = scale;
                            flushed = true;
                        }
                        all_apps_host
                            .soft
                            .free_textures_after_paint(full_output.textures_delta);
                        aux.needs_redraw = false;
                        all_apps_host.last_draw = now;
                    } else {
                        all_apps_host
                            .soft
                            .free_textures_after_paint(full_output.textures_delta);
                    }
                }
            }
        } else if wl_state.dock_all_apps.is_some() {
            wl_state.dock_all_apps = None;
            wl_state.kbd_target_all_apps = false;
            dock_state.free_popup_cache();
            all_apps_host.clear();
            platform::trim_heap();
            flushed = true;
        }
    } else if wl_state.dock_bar.is_some() || wl_state.dock_all_apps.is_some() {
        wl_state.dock_bar = None;
        wl_state.dock_all_apps = None;
        wl_state.kbd_target_all_apps = false;
        dock_state.all_apps_open = false;
        dock_state.context_menu = None;
        dock_state.dock_menu_open = false;
        dock_state.clear_icon_cache();
        dock_state.free_popup_cache();
        dock_host.clear();
        all_apps_host.clear();
        platform::trim_heap();
        flushed = true;
    }

    if flushed {
        let _ = conn.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_redraw_is_skipped_until_something_changes() {
        let interval = Duration::from_millis(80);
        assert!(should_draw(true, interval, Duration::ZERO));
        assert!(should_draw(false, Duration::ZERO, Duration::ZERO));
        assert!(!should_draw(false, interval, Duration::from_millis(20)));
        assert!(should_draw(false, interval, interval));
    }
}
