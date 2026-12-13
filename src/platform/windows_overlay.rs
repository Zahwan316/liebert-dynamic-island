use std::ffi::c_void;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use egui::{
    self, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, RawInput,
    Rect, TouchPhase, Vec2,
};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DwmFlush, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetDeviceCaps, HBITMAP, HDC, HGDIOBJ, LOGPIXELSX, ReleaseDC, SelectObject,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_LEFT, VK_RIGHT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWL_EXSTYLE, GWLP_USERDATA, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
    HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW, KillTimer, LoadCursorW, MSG, PM_REMOVE, PeekMessageW,
    PostMessageW, PostQuitMessage, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetProcessDPIAware, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow,
    WHEEL_DELTA, WM_APP, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_HOTKEY, WM_KEYDOWN,
    WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR};

use crate::calendar::{self, CalendarCommand};
use crate::config::Config;
use crate::ipc::DaemonSnapshot;
use crate::lyrics;
use crate::platform::{self};
use crate::sysmon::{self, SystemMetrics};
use crate::tray::TrayController;
use crate::ui::desktop_clock::{
    DesktopWidgetKind, estimate_single_widget_size, render_single_widget_ui,
};
use crate::ui::dock::{
    ALL_APPS_POPUP_SIZE, DockRuntimeState, compute_all_apps_popup_pos, estimate_dock_bar_size,
    render_all_apps_popup, render_dock_bar,
};
use crate::ui::soft_render::SoftCanvas;
use crate::ui::{
    self, AppChannels, IslandApp, OverlayBackendMode, SETTINGS_WINDOW_TITLE, WINDOW_TITLE,
};

const WM_APP_WAKE: u32 = WM_APP + 1;
const TIMER_TICK_ID: usize = 1;
const OVERLAY_CLASS_NAME: &str = "LiebertDynamicIslandLayered";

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

struct OverlayWndState {
    ppp: f32,
    pending_events: Vec<Event>,
    urgent_redraw: bool,
    pointer_dirty: bool,
    allow_focus_activation: bool,
    quit_on_destroy: bool,
    drag_screen_enabled: bool,
    dragging_screen: bool,
    drag_press_started: Option<Instant>,
    drag_press_pos_px: POINT,
    drag_aborted: bool,
    drag_last_cursor_px: POINT,
    drag_delta_px: (i32, i32),
    drag_finished: bool,
    quit: bool,
}

pub fn post_wake_to_hwnd(wake_hwnd: &AtomicIsize) {
    let raw = wake_hwnd.load(Ordering::Acquire);
    if raw != 0 {
        let hwnd = HWND(raw as *mut c_void);
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_APP_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

fn lparam_to_logical_pos(lparam: LPARAM, ppp: f32) -> Pos2 {
    let raw_x = (lparam.0 & 0xFFFF) as u16 as i16 as f32;
    let raw_y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as f32;
    Pos2::new(raw_x / ppp.max(1.0), raw_y / ppp.max(1.0))
}

unsafe extern "system" fn layered_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut OverlayWndState;
    if !ptr.is_null() {
        let state = unsafe { &mut *ptr };
        match msg {
            WM_MOUSEMOVE => {
                if state.dragging_screen {
                    let mut pt = POINT::default();
                    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                        state.drag_delta_px.0 += pt.x - state.drag_last_cursor_px.x;
                        state.drag_delta_px.1 += pt.y - state.drag_last_cursor_px.y;
                        state.drag_last_cursor_px = pt;
                        state.urgent_redraw = true;
                    }
                    return LRESULT(0);
                }
                if state.drag_screen_enabled
                    && !state.drag_aborted
                    && let Some(t0) = state.drag_press_started
                {
                    let mut pt = POINT::default();
                    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                        let dx = (pt.x - state.drag_press_pos_px.x).abs();
                        let dy = (pt.y - state.drag_press_pos_px.y).abs();
                        if t0.elapsed() >= Duration::from_millis(260) {
                            state.dragging_screen = true;
                            state.drag_last_cursor_px = pt;
                            state.urgent_redraw = true;
                            unsafe {
                                SetCapture(hwnd);
                            }
                            return LRESULT(0);
                        } else if dx > 8 || dy > 8 {
                            state.drag_aborted = true;
                        }
                    }
                }
                let pos = lparam_to_logical_pos(lparam, state.ppp);
                if let Some(Event::PointerMoved(last)) = state.pending_events.last_mut() {
                    *last = pos;
                } else {
                    state.pending_events.push(Event::PointerMoved(pos));
                }
                state.pointer_dirty = true;
                return LRESULT(0);
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                if msg == WM_LBUTTONDOWN && state.allow_focus_activation {
                    unsafe {
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
                if msg == WM_LBUTTONDOWN && state.drag_screen_enabled {
                    let mut pt = POINT::default();
                    if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                        state.drag_press_started = Some(Instant::now());
                        state.drag_press_pos_px = pt;
                        state.drag_last_cursor_px = pt;
                        state.drag_aborted = false;
                        state.dragging_screen = false;
                    }
                }
                let btn = match msg {
                    WM_LBUTTONDOWN => PointerButton::Primary,
                    WM_RBUTTONDOWN => PointerButton::Secondary,
                    _ => PointerButton::Middle,
                };
                state.pending_events.push(Event::PointerButton {
                    pos: lparam_to_logical_pos(lparam, state.ppp),
                    button: btn,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                });
                state.urgent_redraw = true;
                return LRESULT(0);
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
                if msg == WM_LBUTTONUP {
                    state.drag_press_started = None;
                    state.drag_aborted = false;
                    if state.dragging_screen {
                        state.dragging_screen = false;
                        state.drag_finished = true;
                        unsafe {
                            let _ = ReleaseCapture();
                        }
                    }
                }
                let btn = match msg {
                    WM_LBUTTONUP => PointerButton::Primary,
                    WM_RBUTTONUP => PointerButton::Secondary,
                    _ => PointerButton::Middle,
                };
                state.pending_events.push(Event::PointerButton {
                    pos: lparam_to_logical_pos(lparam, state.ppp),
                    button: btn,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                });
                state.urgent_redraw = true;
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as f32;
                let dy = (delta / WHEEL_DELTA as f32) * 24.0;
                if dy.abs() > 0.0 {
                    state.pending_events.push(Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: Vec2::new(0.0, dy),
                        phase: TouchPhase::Move,
                        source: MouseWheelSource::Unknown,
                        modifiers: Modifiers::NONE,
                    });
                    state.urgent_redraw = true;
                }
                return LRESULT(0);
            }
            WM_MOUSEHWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as f32;
                // WM_MOUSEHWHEEL's positive direction is opposite egui/winit's x axis.
                let dx = -(delta / WHEEL_DELTA as f32) * 24.0;
                if dx.abs() > 0.0 {
                    state.pending_events.push(Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: Vec2::new(dx, 0.0),
                        phase: TouchPhase::Move,
                        source: MouseWheelSource::Unknown,
                        modifiers: Modifiers::NONE,
                    });
                    state.urgent_redraw = true;
                }
                return LRESULT(0);
            }
            WM_HOTKEY => {
                let key = match wparam.0 {
                    1 => Key::ArrowLeft,
                    2 => Key::ArrowRight,
                    _ => return LRESULT(0),
                };
                state.pending_events.push(Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
                state.pending_events.push(Event::Key {
                    key,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
                state.urgent_redraw = true;
                return LRESULT(0);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
                let pressed = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                let repeat = pressed && ((lparam.0 >> 30) & 1) == 1;
                if super::windows_settings::push_win32_key_event(
                    hwnd,
                    &mut state.pending_events,
                    wparam.0 as u16,
                    pressed,
                    repeat,
                ) {
                    state.urgent_redraw = true;
                }
                return LRESULT(0);
            }
            WM_CHAR => {
                if super::windows_settings::push_win32_char_event(
                    &mut state.pending_events,
                    wparam.0 as u32,
                ) {
                    state.urgent_redraw = true;
                }
                return LRESULT(0);
            }
            WM_KILLFOCUS => {
                state.allow_focus_activation = false;
                set_window_noactivate(hwnd, true);
                state.pending_events.push(Event::WindowFocused(false));
                state.urgent_redraw = true;
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let dpi_x = (wparam.0 & 0xFFFF) as u16 as f32;
                if dpi_x > 0.0 {
                    state.ppp = (dpi_x / 96.0).max(1.0);
                    state.urgent_redraw = true;
                }
                return LRESULT(0);
            }
            WM_APP_WAKE => {
                state.urgent_redraw = true;
                return LRESULT(0);
            }
            WM_TIMER => {
                return LRESULT(0);
            }
            WM_CLOSE => {
                // Ignore Alt+F4 / external close requests; exit goes through tray Exit / shutdown.
                return LRESULT(0);
            }
            WM_DESTROY => {
                state.quit = true;
                if state.quit_on_destroy {
                    unsafe { PostQuitMessage(0) };
                }
                return LRESULT(0);
            }
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

struct LayeredDib {
    mem_dc: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    bits: *mut u8,
    width: u32,
    height: u32,
}

impl LayeredDib {
    fn new(screen_dc: HDC) -> Result<Self, String> {
        let mem_dc = unsafe { CreateCompatibleDC(Some(screen_dc)) };
        if mem_dc.is_invalid() {
            return Err("CreateCompatibleDC failed".to_owned());
        }
        Ok(Self {
            mem_dc,
            bmp: HBITMAP::default(),
            old_bmp: HGDIOBJ::default(),
            bits: std::ptr::null_mut(),
            width: 0,
            height: 0,
        })
    }

    fn ensure_capacity(
        &mut self,
        screen_dc: HDC,
        w: u32,
        h: u32,
        allow_shrink: bool,
    ) -> Result<(&mut [u8], usize), String> {
        let w = w.max(1);
        let h = h.max(1);
        let has_valid = !self.bmp.is_invalid() && !self.bits.is_null();
        let too_small = self.width < w || self.height < h;
        let should_shrink = allow_shrink
            && has_valid
            && !too_small
            && (u64::from(self.width) * u64::from(self.height))
                > (u64::from(w) * u64::from(h) * 3 / 2);

        if !has_valid || too_small || should_shrink {
            let (alloc_w, alloc_h) = if should_shrink {
                (w, h)
            } else {
                (
                    w.max(self.width).next_multiple_of(128),
                    h.max(self.height).next_multiple_of(64),
                )
            };
            if !self.old_bmp.is_invalid() {
                unsafe {
                    SelectObject(self.mem_dc, self.old_bmp);
                }
                self.old_bmp = HGDIOBJ::default();
            }
            if !self.bmp.is_invalid() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(self.bmp.0));
                }
                self.bmp = HBITMAP::default();
            }
            self.bits = std::ptr::null_mut();

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: alloc_w as i32,
                    // Negative height selects top-down DIB rows matching SoftCanvas scanlines.
                    biHeight: -(alloc_h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut raw_bits: *mut c_void = std::ptr::null_mut();
            let bmp = unsafe {
                CreateDIBSection(
                    Some(screen_dc),
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut raw_bits,
                    None,
                    0,
                )
            }
            .map_err(|e| format!("CreateDIBSection failed: {e}"))?;
            if bmp.is_invalid() || raw_bits.is_null() {
                return Err("CreateDIBSection returned null buffer".to_owned());
            }
            self.old_bmp = unsafe { SelectObject(self.mem_dc, HGDIOBJ(bmp.0)) };
            self.bmp = bmp;
            self.bits = raw_bits as *mut u8;
            self.width = alloc_w;
            self.height = alloc_h;
        }
        let byte_len = (self.width as usize) * (self.height as usize) * 4;
        Ok((
            unsafe { std::slice::from_raw_parts_mut(self.bits, byte_len) },
            self.width as usize,
        ))
    }
}

impl Drop for LayeredDib {
    fn drop(&mut self) {
        if !self.mem_dc.is_invalid() && !self.old_bmp.is_invalid() {
            unsafe {
                SelectObject(self.mem_dc, self.old_bmp);
            }
        }
        if !self.bmp.is_invalid() {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            }
        }
        if !self.mem_dc.is_invalid() {
            unsafe {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

struct WindowCleanup {
    hwnd: HWND,
    wake_hwnd: Arc<AtomicIsize>,
    settings_child: Option<Child>,
    state_ptr: *mut OverlayWndState,
}

impl Drop for WindowCleanup {
    fn drop(&mut self) {
        self.wake_hwnd.store(0, Ordering::Release);
        if let Some(mut child) = self.settings_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_TICK_ID);
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
            if !self.state_ptr.is_null() {
                drop(Box::from_raw(self.state_ptr));
            }
        }
    }
}

fn measure_system_ppp() -> f32 {
    let hdc = unsafe { GetDC(None) };
    if hdc.is_invalid() {
        return 1.0;
    }
    let dpi = unsafe { GetDeviceCaps(Some(hdc), LOGPIXELSX) };
    unsafe { ReleaseDC(None, hdc) };
    if dpi > 0 {
        (dpi as f32 / 96.0).max(1.0)
    } else {
        1.0
    }
}

fn set_window_ex_style_flag(hwnd: HWND, flag: isize, enabled: bool) {
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    let desired = if enabled { ex | flag } else { ex & !flag };
    if desired != ex {
        unsafe {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired);
        }
    }
}

fn set_window_passthrough(hwnd: HWND, passthrough: bool) {
    set_window_ex_style_flag(hwnd, WS_EX_TRANSPARENT.0 as isize, passthrough);
}

fn set_window_noactivate(hwnd: HWND, no_activate: bool) {
    set_window_ex_style_flag(hwnd, WS_EX_NOACTIVATE.0 as isize, no_activate);
}

fn spawn_settings_tcp_listener(
    tx: mpsc::Sender<SettingsIpcCmd>,
    wake_hwnd: Arc<AtomicIsize>,
) -> Option<String> {
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    let addr = listener.local_addr().ok()?.to_string();
    std::thread::Builder::new()
        .name("win-settings-ipc".to_owned())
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
                        post_wake_to_hwnd(&wake_hwnd);
                    }
                }
            }
        })
        .ok()?;
    Some(addr)
}

fn launch_or_focus_settings(child: &mut Option<Child>, ipc_addr: Option<&str>) {
    if let Some(proc) = child.as_mut() {
        match proc.try_wait() {
            Ok(None) => {
                crate::platform::bring_window_to_front(SETTINGS_WINDOW_TITLE);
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
    if let Some(addr) = ipc_addr {
        cmd.arg("--ipc-addr").arg(addr);
    }
    if let Ok(spawned) = cmd.spawn() {
        *child = Some(spawned);
    }
}

pub fn try_run_layered_direct(
    config: Config,
    tray: Option<TrayController>,
    demo_mode: bool,
) -> Result<(), String> {
    let wake_hwnd = Arc::new(AtomicIsize::new(0));
    let wake_ref = wake_hwnd.clone();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || post_wake_to_hwnd(&wake_ref));

    let (event_tx, event_rx) = mpsc::channel();
    let (lyrics_req_tx, lyrics_req_rx) = mpsc::channel();
    let (media_cmd_tx, media_cmd_rx) = mpsc::channel();
    let (calendar_cmd_tx, calendar_cmd_rx) = mpsc::channel();
    let (sysmon_cmd_tx, sysmon_cmd_rx) = mpsc::channel();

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
    sysmon::spawn_sysmon_worker(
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

    let app = IslandApp::new(
        config.clone(),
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

    run_layered_loop(app, &config, wake_hwnd, None)
}

pub fn run_layered_ipc_client(
    config: Config,
    snapshot: DaemonSnapshot,
    channels: AppChannels,
    wake_hwnd: Arc<AtomicIsize>,
    demo_mode: bool,
) -> Result<(), String> {
    let app = IslandApp::new(config.clone(), channels, None, demo_mode);
    run_layered_loop(app, &config, wake_hwnd, Some(snapshot))
}

fn run_layered_loop(
    mut app: IslandApp,
    initial_config: &Config,
    wake_hwnd: Arc<AtomicIsize>,
    initial_snapshot: Option<DaemonSnapshot>,
) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDPIAware();
    }
    let initial_ppp = measure_system_ppp();

    let class_name = HSTRING::from(OVERLAY_CLASS_NAME);
    let title_name = HSTRING::from(WINDOW_TITLE);
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(layered_wnd_proc),
        hInstance: HINSTANCE::default(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            &class_name,
            &title_name,
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )
    }
    .map_err(|e| format!("CreateWindowExW layered overlay failed: {e}"))?;
    if hwnd.is_invalid() {
        return Err("CreateWindowExW returned invalid HWND".to_owned());
    }

    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &DWMWCP_DONOTROUND as *const _ as *const c_void,
            std::mem::size_of_val(&DWMWCP_DONOTROUND) as u32,
        );
    }

    let state_box = Box::new(OverlayWndState {
        ppp: initial_ppp,
        pending_events: Vec::new(),
        urgent_redraw: true,
        pointer_dirty: false,
        allow_focus_activation: false,
        quit_on_destroy: true,
        drag_screen_enabled: false,
        dragging_screen: false,
        drag_press_started: None,
        drag_press_pos_px: POINT::default(),
        drag_aborted: false,
        drag_last_cursor_px: POINT::default(),
        drag_delta_px: (0, 0),
        drag_finished: false,
        quit: false,
    });
    let state_ptr = Box::into_raw(state_box);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
    }
    wake_hwnd.store(hwnd.0 as isize, Ordering::Release);

    let (settings_tx, settings_rx) = mpsc::channel();
    let settings_ipc_addr = spawn_settings_tcp_listener(settings_tx, wake_hwnd.clone());
    let mut cleanup = WindowCleanup {
        hwnd,
        wake_hwnd,
        settings_child: None,
        state_ptr,
    };

    let screen_dc = unsafe { GetDC(None) };
    if screen_dc.is_invalid() {
        return Err("GetDC(None) failed".to_owned());
    }
    let mut dib = match LayeredDib::new(screen_dc) {
        Ok(d) => d,
        Err(err) => {
            unsafe { ReleaseDC(None, screen_dc) };
            return Err(err);
        }
    };
    let mut taskbar_win = TaskbarLayeredWindow::default();
    let mut widget_wins: [DesktopClockLayeredWindow; 5] = Default::default();
    let mut dock_win = DockLayeredWindow::default();
    let mut all_apps_win = AllAppsLayeredWindow::default();
    let mut dock_state = DockRuntimeState::default();
    unsafe { ReleaseDC(None, screen_dc) };

    let egui_ctx = egui::Context::default();
    ui::apply_configured_fonts_light(&egui_ctx, &initial_config.font_name);
    if let Some(snap) = initial_snapshot {
        app.apply_snapshot(snap, &egui_ctx);
    }

    let mut soft_canvas = SoftCanvas::new();
    let start_time = Instant::now();
    let mut last_draw = Instant::now();
    let mut committed_visible = false;
    let mut committed_w = 0u32;
    let mut committed_h = 0u32;
    let mut committed_x = i32::MIN;
    let mut committed_y = i32::MIN;
    let mut hidden_frame_committed = false;
    let mut shown_window = false;
    let mut active_timer_ms = 0u32;
    let mut arrow_hotkeys_registered = false;
    let mut text_focus_active = false;
    let mut last_hovered = false;

    loop {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if msg.message == WM_QUIT {
                unsafe { (&mut *state_ptr).quit = true };
                break;
            }
            let _ = unsafe { TranslateMessage(&msg) };
            unsafe { DispatchMessageW(&msg) };
        }
        let wnd_state = unsafe { &mut *state_ptr };
        if wnd_state.quit {
            break;
        }

        let mut quit_for_update = false;
        while let Ok(cmd) = settings_rx.try_recv() {
            match cmd {
                SettingsIpcCmd::ConfigUpdated => {
                    let cfg = Config::load();
                    app.apply_external_config(cfg.clone(), &egui_ctx);
                    app.send_config_to_daemon(cfg);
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
            wnd_state.urgent_redraw = true;
        }
        if quit_for_update {
            break;
        }

        let step = app.step_logic(&egui_ctx, OverlayBackendMode::WindowsLayered, false);
        if !step.visible && text_focus_active {
            text_focus_active = false;
            wnd_state.allow_focus_activation = false;
            set_window_noactivate(hwnd, true);
        }
        // Plain Left/Right hotkeys are registered only while the island is visible and no text
        // input owns focus, so arrow navigation works without blocking text cursor movement.
        let want_arrow_hotkeys = step.visible && !text_focus_active;
        if want_arrow_hotkeys != arrow_hotkeys_registered {
            unsafe {
                if want_arrow_hotkeys {
                    let _ = RegisterHotKey(Some(hwnd), 1, MOD_NOREPEAT, VK_LEFT.0 as u32);
                    let _ = RegisterHotKey(Some(hwnd), 2, MOD_NOREPEAT, VK_RIGHT.0 as u32);
                } else {
                    let _ = UnregisterHotKey(Some(hwnd), 1);
                    let _ = UnregisterHotKey(Some(hwnd), 2);
                }
            }
            arrow_hotkeys_registered = want_arrow_hotkeys;
        }
        if step.want_exit {
            break;
        }
        if step.open_settings_requested {
            launch_or_focus_settings(&mut cleanup.settings_child, settings_ipc_addr.as_deref());
        }

        let ppp = wnd_state.ppp.max(1.0);
        let screen_w_px = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let want_w_log = if step.visible {
            step.size.x.round().max(1.0)
        } else {
            1.0
        };
        let want_h_log = if step.visible {
            step.size.y.round().max(1.0)
        } else {
            1.0
        };
        let phys_w = (want_w_log * ppp).round().max(1.0) as u32;
        let phys_h = (want_h_log * ppp).round().max(1.0) as u32;
        let win_x_px = ((screen_w_px - phys_w as i32) / 2).max(0);
        let win_y_px = (step.top_y * ppp).round() as i32;

        if !step.visible {
            if !hidden_frame_committed || committed_visible {
                set_window_passthrough(hwnd, true);
                let screen_dc = unsafe { GetDC(None) };
                if !screen_dc.is_invalid() {
                    if let Ok((pixels, _stride)) = dib.ensure_capacity(screen_dc, 1, 1, true) {
                        pixels[..4].fill(0);
                        let pt_dst = POINT {
                            x: win_x_px,
                            y: win_y_px,
                        };
                        let sz = SIZE { cx: 1, cy: 1 };
                        let pt_src = POINT { x: 0, y: 0 };
                        let blend = BLENDFUNCTION {
                            BlendOp: AC_SRC_OVER as u8,
                            BlendFlags: 0,
                            SourceConstantAlpha: 255,
                            AlphaFormat: AC_SRC_ALPHA as u8,
                        };
                        let _ = unsafe {
                            UpdateLayeredWindow(
                                hwnd,
                                Some(screen_dc),
                                Some(&pt_dst),
                                Some(&sz),
                                Some(dib.mem_dc),
                                Some(&pt_src),
                                COLORREF(0),
                                Some(&blend),
                                ULW_ALPHA,
                            )
                        };
                    }
                    unsafe { ReleaseDC(None, screen_dc) };
                }
                let was_visible = committed_visible;
                committed_visible = false;
                committed_w = 1;
                committed_h = 1;
                committed_x = win_x_px;
                committed_y = win_y_px;
                hidden_frame_committed = true;
                wnd_state.urgent_redraw = false;
                wnd_state.pointer_dirty = false;
                wnd_state.pending_events.clear();
                if was_visible {
                    crate::platform::light::trim_heap();
                }
            }
            last_hovered = false;
        } else {
            hidden_frame_committed = false;
            if !committed_visible {
                set_window_passthrough(hwnd, false);
            }

            let over_pill = platform::is_cursor_in_screen_rect(
                win_x_px - 6,
                (win_y_px - 6).max(0),
                win_x_px + phys_w as i32 + 6,
                win_y_px + phys_h as i32 + 6,
            )
            .unwrap_or(false);
            if last_hovered && !over_pill {
                wnd_state.pending_events.push(Event::PointerGone);
                wnd_state.urgent_redraw = true;
            }
            last_hovered = over_pill;

            let geometry_changed = !committed_visible
                || phys_w != committed_w
                || phys_h != committed_h
                || win_x_px != committed_x
                || win_y_px != committed_y;

            const POINTER_REDRAW_INTERVAL: Duration = Duration::from_millis(16);
            let elapsed = last_draw.elapsed();
            let draw_now = geometry_changed
                || wnd_state.urgent_redraw
                || step.repaint_after.is_zero()
                || (wnd_state.pointer_dirty && elapsed >= POINTER_REDRAW_INTERVAL)
                || elapsed >= step.repaint_after;

            if draw_now {
                last_draw = Instant::now();
                let raw_input = RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        Pos2::ZERO,
                        Vec2::new(want_w_log, want_h_log),
                    )),
                    max_texture_side: Some(1024),
                    time: Some(start_time.elapsed().as_secs_f64()),
                    events: std::mem::take(&mut wnd_state.pending_events),
                    ..Default::default()
                };

                egui_ctx.set_pixels_per_point(ppp);
                let mut full_output = egui_ctx.run_ui(raw_input, |ui| {
                    app.render_island_ui(ui, false);
                });
                for cmd in &full_output.platform_output.commands {
                    if let egui::OutputCommand::CopyText(text) = cmd {
                        unsafe { super::windows_settings::set_win32_clipboard(hwnd, text) };
                    }
                }
                let focused_text = egui_ctx.memory(|m| m.focused().is_some());
                if focused_text != text_focus_active {
                    text_focus_active = focused_text;
                    wnd_state.allow_focus_activation = focused_text;
                    set_window_noactivate(hwnd, !focused_text);
                    if focused_text {
                        unsafe {
                            let _ = SetForegroundWindow(hwnd);
                        }
                    }
                }
                let clipped_primitives = egui_ctx.tessellate(full_output.shapes, ppp);
                soft_canvas.update_textures_before_paint(&mut full_output.textures_delta);

                let allow_shrink = !step.repaint_after.is_zero();
                let screen_dc = unsafe { GetDC(None) };
                if !screen_dc.is_invalid() {
                    if let Ok((pixels, stride_px)) =
                        dib.ensure_capacity(screen_dc, phys_w, phys_h, allow_shrink)
                    {
                        soft_canvas.rasterize_with_stride(
                            phys_w,
                            phys_h,
                            stride_px,
                            ppp,
                            &clipped_primitives,
                            pixels,
                            true,
                        );
                        let pt_dst = POINT {
                            x: win_x_px,
                            y: win_y_px,
                        };
                        let sz = SIZE {
                            cx: phys_w as i32,
                            cy: phys_h as i32,
                        };
                        let pt_src = POINT { x: 0, y: 0 };
                        let blend = BLENDFUNCTION {
                            BlendOp: AC_SRC_OVER as u8,
                            BlendFlags: 0,
                            SourceConstantAlpha: 255,
                            AlphaFormat: AC_SRC_ALPHA as u8,
                        };
                        let _ = unsafe {
                            UpdateLayeredWindow(
                                hwnd,
                                Some(screen_dc),
                                Some(&pt_dst),
                                Some(&sz),
                                Some(dib.mem_dc),
                                Some(&pt_src),
                                COLORREF(0),
                                Some(&blend),
                                ULW_ALPHA,
                            )
                        };
                        if !shown_window {
                            shown_window = true;
                            unsafe {
                                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                            }
                        }
                        if !committed_visible {
                            unsafe {
                                let _ = SetWindowPos(
                                    hwnd,
                                    Some(HWND_TOPMOST),
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                                );
                            }
                        }
                        committed_visible = true;
                        committed_w = phys_w;
                        committed_h = phys_h;
                        committed_x = win_x_px;
                        committed_y = win_y_px;
                    }
                    unsafe { ReleaseDC(None, screen_dc) };
                }
                soft_canvas.free_textures_after_paint(full_output.textures_delta);
                wnd_state.urgent_redraw = false;
                wnd_state.pointer_dirty = false;
            }
        }

        taskbar_win.sync(
            app.config(),
            app.system_metrics(),
            app.is_fullscreen_hidden(),
            &start_time,
        );
        for (idx, kind) in DesktopWidgetKind::ALL.iter().enumerate() {
            widget_wins[idx].sync(*kind, app.config_mut(), wnd_state.ppp, &start_time);
        }
        let fs_active = app.is_any_fullscreen_active();
        dock_win.sync(
            app.config_mut(),
            &mut dock_state,
            fs_active,
            wnd_state.ppp,
            &start_time,
        );
        all_apps_win.sync(
            app.config_mut(),
            &mut dock_state,
            fs_active,
            wnd_state.ppp,
            &start_time,
        );

        if step.repaint_after.is_zero() {
            if active_timer_ms != 0 {
                active_timer_ms = 0;
                unsafe {
                    let _ = KillTimer(Some(hwnd), TIMER_TICK_ID);
                }
            }
            if unsafe { DwmFlush() }.is_err() {
                std::thread::sleep(Duration::from_millis(8));
            }
        } else {
            let mut desired_timer_ms = (step.repaint_after.as_millis() as u32).clamp(16, 120);
            if wnd_state.pointer_dirty {
                desired_timer_ms = desired_timer_ms.min(16);
            }
            if desired_timer_ms != active_timer_ms {
                active_timer_ms = desired_timer_ms;
                unsafe {
                    let _ = SetTimer(Some(hwnd), TIMER_TICK_ID, active_timer_ms, None);
                }
            }

            if unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                if msg.message == WM_QUIT {
                    break;
                }
                let _ = unsafe { TranslateMessage(&msg) };
                unsafe { DispatchMessageW(&msg) };
            } else {
                break;
            }
        }
    }

    if arrow_hotkeys_registered {
        unsafe {
            let _ = UnregisterHotKey(Some(hwnd), 1);
            let _ = UnregisterHotKey(Some(hwnd), 2);
        }
    }

    Ok(())
}

#[derive(Default)]
struct TaskbarLayeredWindow {
    hwnd: Option<HWND>,
    dib: Option<LayeredDib>,
    canvas: Option<SoftCanvas>,
    egui_ctx: Option<egui::Context>,
    last_metrics: Option<SystemMetrics>,
    last_cfg_key: Option<(
        bool,
        bool,
        bool,
        bool,
        bool,
        crate::config::TaskbarFormat,
        crate::config::TaskbarPosition,
    )>,
    visible: bool,
}

impl Drop for TaskbarLayeredWindow {
    fn drop(&mut self) {
        if let Some(hwnd) = self.hwnd.take()
            && !hwnd.is_invalid()
        {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}

impl TaskbarLayeredWindow {
    fn sync(
        &mut self,
        config: &Config,
        metrics: &SystemMetrics,
        fullscreen_hidden: bool,
        start_time: &Instant,
    ) {
        let should_show = config.taskbar_monitor_enabled && !fullscreen_hidden;
        if !should_show {
            if self.visible
                && let Some(hwnd) = self.hwnd
                && !hwnd.is_invalid()
            {
                unsafe {
                    let _ = ShowWindow(hwnd, windows::Win32::UI::WindowsAndMessaging::SW_HIDE);
                }
                self.visible = false;
            }
            return;
        }

        let cfg_key = (
            config.taskbar_show_cpu,
            config.taskbar_show_ram,
            config.taskbar_show_disk,
            config.taskbar_show_network,
            config.taskbar_show_battery,
            config.taskbar_format,
            config.taskbar_position,
        );
        if self.visible
            && self.last_metrics.as_ref() == Some(metrics)
            && self.last_cfg_key.as_ref() == Some(&cfg_key)
        {
            return;
        }

        let Some(geom) = platform::query_taskbar_geometry() else {
            return;
        };

        if self.hwnd.is_none() {
            let class_name = HSTRING::from(OVERLAY_CLASS_NAME);
            let title = HSTRING::from("Liebert Taskbar Monitor");
            let hinst = HINSTANCE(std::ptr::null_mut());
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOOLWINDOW
                        | WS_EX_TOPMOST,
                    PCWSTR(class_name.as_ptr()),
                    PCWSTR(title.as_ptr()),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    Some(hinst),
                    None,
                )
            };
            let Ok(hwnd) = hwnd else {
                return;
            };
            if hwnd.is_invalid() {
                return;
            }
            let screen_dc = unsafe { GetDC(None) };
            if screen_dc.is_invalid() {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return;
            }
            let dib = LayeredDib::new(screen_dc);
            unsafe { ReleaseDC(None, screen_dc) };
            let Ok(dib) = dib else {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return;
            };
            let ctx = egui::Context::default();
            ui::apply_taskbar_fonts_light(&ctx, &config.font_name);
            self.hwnd = Some(hwnd);
            self.dib = Some(dib);
            self.canvas = Some(SoftCanvas::new());
            self.egui_ctx = Some(ctx);
        }

        let Some(hwnd) = self.hwnd else { return };
        let Some(dib) = self.dib.as_mut() else { return };
        let Some(canvas) = self.canvas.as_mut() else {
            return;
        };
        let Some(ctx) = self.egui_ctx.as_ref() else {
            return;
        };

        let logical_size = ui::taskbar::estimate_taskbar_size(config, metrics);
        let (x_px, y_px, w_px, h_px) =
            ui::taskbar::compute_taskbar_widget_rect(&geom, config.taskbar_position, logical_size);
        let ppp = geom.dpi_scale.max(1.0);
        let phys_w = (w_px as u32).max(1);
        let phys_h = (h_px as u32).max(1);

        let raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, logical_size)),
            max_texture_side: Some(1024),
            time: Some(start_time.elapsed().as_secs_f64()),
            ..Default::default()
        };
        ctx.set_pixels_per_point(ppp);
        let mut full_output = ctx.run_ui(raw_input, |ui| {
            ui::taskbar::render_taskbar_ui(ui, config, metrics);
        });
        let clipped = ctx.tessellate(full_output.shapes, ppp);
        canvas.update_textures_before_paint(&mut full_output.textures_delta);

        let screen_dc = unsafe { GetDC(None) };
        if !screen_dc.is_invalid() {
            if let Ok((pixels, stride_px)) = dib.ensure_capacity(screen_dc, phys_w, phys_h, true) {
                canvas
                    .rasterize_with_stride(phys_w, phys_h, stride_px, ppp, &clipped, pixels, true);
                let pt_dst = POINT { x: x_px, y: y_px };
                let sz = SIZE {
                    cx: phys_w as i32,
                    cy: phys_h as i32,
                };
                let pt_src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let _ = unsafe {
                    UpdateLayeredWindow(
                        hwnd,
                        Some(screen_dc),
                        Some(&pt_dst),
                        Some(&sz),
                        Some(dib.mem_dc),
                        Some(&pt_src),
                        COLORREF(0),
                        Some(&blend),
                        ULW_ALPHA,
                    )
                };
            }
            unsafe { ReleaseDC(None, screen_dc) };
        }
        canvas.free_textures_after_paint(full_output.textures_delta);

        if !self.visible {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            self.visible = true;
        }
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        self.last_metrics = Some(metrics.clone());
        self.last_cfg_key = Some(cfg_key);
    }
}

fn create_aux_layered_window(
    title: &str,
    ex_style: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
    ppp: f32,
    allow_focus: bool,
    drag_screen: bool,
    font_name: &str,
) -> Option<(
    HWND,
    *mut OverlayWndState,
    LayeredDib,
    SoftCanvas,
    egui::Context,
)> {
    let class_name = HSTRING::from(OVERLAY_CLASS_NAME);
    let title_w = HSTRING::from(title);
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )
    }
    .ok()?;
    if hwnd.is_invalid() {
        return None;
    }
    let screen_dc = unsafe { GetDC(None) };
    if screen_dc.is_invalid() {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return None;
    }
    let dib = LayeredDib::new(screen_dc);
    unsafe { ReleaseDC(None, screen_dc) };
    let Ok(dib) = dib else {
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return None;
    };
    let state_ptr = Box::into_raw(Box::new(OverlayWndState {
        ppp,
        pending_events: Vec::new(),
        urgent_redraw: true,
        pointer_dirty: false,
        allow_focus_activation: allow_focus,
        quit_on_destroy: false,
        drag_screen_enabled: drag_screen,
        dragging_screen: false,
        drag_press_started: None,
        drag_press_pos_px: POINT::default(),
        drag_aborted: false,
        drag_last_cursor_px: POINT::default(),
        drag_delta_px: (0, 0),
        drag_finished: false,
        quit: false,
    }));
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
    }
    let ctx = egui::Context::default();
    ui::apply_taskbar_fonts_light(&ctx, font_name);
    Some((hwnd, state_ptr, dib, SoftCanvas::new(), ctx))
}

unsafe fn destroy_aux_layered_window(
    hwnd_opt: &mut Option<HWND>,
    state_ptr_opt: &mut Option<*mut OverlayWndState>,
) {
    if let Some(hwnd) = hwnd_opt.take()
        && !hwnd.is_invalid()
    {
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(hwnd);
        }
    }
    if let Some(ptr) = state_ptr_opt.take()
        && !ptr.is_null()
    {
        unsafe {
            drop(Box::from_raw(ptr));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn present_aux_layered(
    hwnd: HWND,
    dib: &mut LayeredDib,
    canvas: &mut SoftCanvas,
    ctx: &egui::Context,
    ppp: f32,
    x_px: i32,
    y_px: i32,
    logical_size: Vec2,
    events: Vec<Event>,
    start_time: &Instant,
    z_insert: HWND,
    visible: &mut bool,
    render_fn: impl FnMut(&mut egui::Ui),
) {
    let phys_w = (logical_size.x * ppp).round().max(1.0) as u32;
    let phys_h = (logical_size.y * ppp).round().max(1.0) as u32;
    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, logical_size)),
        max_texture_side: Some(1024),
        time: Some(start_time.elapsed().as_secs_f64()),
        events,
        ..Default::default()
    };
    ctx.set_pixels_per_point(ppp);
    let mut full_output = ctx.run_ui(raw_input, render_fn);
    let clipped = ctx.tessellate(full_output.shapes, ppp);
    canvas.update_textures_before_paint(&mut full_output.textures_delta);

    let screen_dc = unsafe { GetDC(None) };
    if !screen_dc.is_invalid() {
        if let Ok((pixels, stride_px)) = dib.ensure_capacity(screen_dc, phys_w, phys_h, true) {
            canvas.rasterize_with_stride(phys_w, phys_h, stride_px, ppp, &clipped, pixels, true);
            let pt_dst = POINT { x: x_px, y: y_px };
            let sz = SIZE {
                cx: phys_w as i32,
                cy: phys_h as i32,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = unsafe {
                UpdateLayeredWindow(
                    hwnd,
                    Some(screen_dc),
                    Some(&pt_dst),
                    Some(&sz),
                    Some(dib.mem_dc),
                    Some(&pt_src),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                )
            };
        }
        unsafe { ReleaseDC(None, screen_dc) };
    }
    canvas.free_textures_after_paint(full_output.textures_delta);

    if !*visible {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        *visible = true;
    }
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(z_insert),
            x_px,
            y_px,
            phys_w as i32,
            phys_h as i32,
            SWP_NOACTIVATE,
        );
    }
}

#[derive(PartialEq, Eq)]
struct DesktopClockCfgSig {
    enabled: bool,
    layout: crate::config::DesktopClockLayout,
    date_style: crate::config::WidgetDateStyle,
    widget_theme: crate::config::WidgetTheme,
    color_source: crate::config::WidgetColorSource,
    remove_border: bool,
    blur_enabled: bool,
    blur_strength_pct: u32,
    visualizer_layout: crate::config::WidgetVisualizerLayout,
    calendar_layout: crate::config::WidgetCalendarLayout,
    calendar_show_all_dates: bool,
    controls_layout: crate::config::WidgetControlsLayout,
    lyric_layout: crate::config::WidgetLyricLayout,
    lyric_align: crate::config::WidgetTextAlign,
    scale_pct: u32,
    show_date: bool,
    show_seconds: bool,
    clock_24h: bool,
    romaji: bool,
    translate: bool,
    show_background: bool,
    locked: bool,
    bg_color: [u8; 4],
    accent_color: [u8; 3],
    text_color: [u8; 3],
}

#[derive(Default)]
struct DesktopClockLayeredWindow {
    hwnd: Option<HWND>,
    state_ptr: Option<*mut OverlayWndState>,
    dib: Option<LayeredDib>,
    canvas: Option<SoftCanvas>,
    egui_ctx: Option<egui::Context>,
    visible: bool,
    last_draw: Option<Instant>,
    last_cfg_sig: Option<DesktopClockCfgSig>,
}

impl Drop for DesktopClockLayeredWindow {
    fn drop(&mut self) {
        unsafe { destroy_aux_layered_window(&mut self.hwnd, &mut self.state_ptr) };
    }
}

impl DesktopClockLayeredWindow {
    fn sync(
        &mut self,
        kind: DesktopWidgetKind,
        config: &mut Config,
        ppp: f32,
        start_time: &Instant,
    ) {
        if !kind.is_enabled(config) {
            if self.hwnd.is_some() {
                unsafe { destroy_aux_layered_window(&mut self.hwnd, &mut self.state_ptr) };
                self.dib = None;
                self.canvas = None;
                self.egui_ctx = None;
                self.visible = false;
                self.last_draw = None;
                self.last_cfg_sig = None;
                crate::platform::light::trim_heap();
            }
            return;
        }
        if self.hwnd.is_none() {
            let Some((hwnd, ptr, dib, canvas, ctx)) = create_aux_layered_window(
                "Liebert Desktop Widget",
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                ppp,
                false,
                !config.desktop_clock_locked,
                &config.font_name,
            ) else {
                return;
            };
            self.hwnd = Some(hwnd);
            self.state_ptr = Some(ptr);
            self.dib = Some(dib);
            self.canvas = Some(canvas);
            self.egui_ctx = Some(ctx);
        }

        let Some(hwnd) = self.hwnd else { return };
        let Some(ptr) = self.state_ptr else { return };
        let wnd = unsafe { &mut *ptr };
        wnd.ppp = ppp;
        wnd.drag_screen_enabled = !config.desktop_clock_locked;

        let logical_size = estimate_single_widget_size(config, kind);
        let screen_w = (unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1) as f32) / ppp.max(1.0);
        let screen_h = (unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1) as f32) / ppp.max(1.0);

        if wnd.drag_delta_px != (0, 0) {
            let dx = wnd.drag_delta_px.0 as f32 / ppp.max(1.0);
            let dy = wnd.drag_delta_px.1 as f32 / ppp.max(1.0);
            wnd.drag_delta_px = (0, 0);
            let (cur_x, cur_y) = kind.position(config);
            let nx = (cur_x + dx).clamp(0.0, (screen_w - logical_size.x).max(0.0));
            let ny = (cur_y + dy).clamp(0.0, (screen_h - logical_size.y).max(0.0));
            kind.set_position(config, nx, ny);
        }
        if wnd.drag_finished {
            wnd.drag_finished = false;
            let _ = config.save();
        }

        let sig = DesktopClockCfgSig {
            enabled: kind.is_enabled(config),
            layout: config.desktop_clock_layout,
            date_style: config.desktop_clock_date_style,
            widget_theme: config.widget_theme,
            color_source: config.widget_color_source,
            remove_border: config.widget_remove_border,
            blur_enabled: config.widget_blur_enabled,
            blur_strength_pct: (config.widget_blur_strength * 100.0).round() as u32,
            visualizer_layout: config.widget_visualizer_layout,
            calendar_layout: config.widget_calendar_layout,
            calendar_show_all_dates: config.widget_calendar_show_all_dates,
            controls_layout: config.widget_controls_layout,
            lyric_layout: config.widget_lyric_layout,
            lyric_align: config.widget_lyric_text_align,
            scale_pct: (kind.scale(config) * 100.0).round() as u32,
            show_date: config.desktop_clock_show_date,
            show_seconds: config.desktop_clock_show_seconds,
            clock_24h: config.clock_24h,
            romaji: config.romaji_lyrics,
            translate: config.translate_lyrics,
            show_background: kind.show_background(config),
            locked: config.desktop_clock_locked,
            bg_color: config.bg_color,
            accent_color: config.accent_color,
            text_color: config.text_color,
        };
        if wnd.drag_screen_enabled
            && !wnd.dragging_screen
            && !wnd.drag_aborted
            && let Some(t0) = wnd.drag_press_started
            && t0.elapsed() >= Duration::from_millis(260)
        {
            let mut pt = POINT::default();
            if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                wnd.dragging_screen = true;
                wnd.drag_last_cursor_px = pt;
                wnd.urgent_redraw = true;
                unsafe {
                    SetCapture(hwnd);
                }
            }
        }
        let ctx_menu_open = crate::ui::desktop_clock::is_widget_context_menu_open(kind);
        let cadence = if wnd.drag_press_started.is_some() || ctx_menu_open {
            Duration::from_millis(33)
        } else if matches!(
            kind,
            DesktopWidgetKind::Visualizer | DesktopWidgetKind::Lyric
        ) {
            Duration::from_millis(33)
        } else if config.desktop_clock_show_seconds {
            Duration::from_millis(450)
        } else {
            Duration::from_millis(2500)
        };
        let due = self.last_draw.is_none_or(|t| t.elapsed() >= cadence)
            || wnd.urgent_redraw
            || wnd.pointer_dirty
            || !wnd.pending_events.is_empty()
            || self.last_cfg_sig.as_ref() != Some(&sig);
        if !due {
            return;
        }

        let events = std::mem::take(&mut wnd.pending_events);
        wnd.urgent_redraw = false;
        wnd.pointer_dirty = false;

        let (wx, wy) = kind.position(config);
        let x_px = (wx * ppp).round() as i32;
        let y_px = (wy * ppp).round() as i32;
        let Some(dib) = self.dib.as_mut() else { return };
        let Some(canvas) = self.canvas.as_mut() else {
            return;
        };
        let Some(ctx) = self.egui_ctx.as_ref() else {
            return;
        };
        let mut out = crate::ui::desktop_clock::DesktopClockOutput::default();
        let was_ctx_open = crate::ui::desktop_clock::is_widget_context_menu_open(kind);
        present_aux_layered(
            hwnd,
            dib,
            canvas,
            ctx,
            ppp,
            x_px,
            y_px,
            logical_size,
            events,
            start_time,
            HWND_BOTTOM,
            &mut self.visible,
            |ui| {
                out = render_single_widget_ui(ui, config, kind);
            },
        );
        let now_ctx_open = crate::ui::desktop_clock::is_widget_context_menu_open(kind);
        if was_ctx_open != now_ctx_open {
            wnd.urgent_redraw = true;
        }
        if let Some(ctx_act) = out.context_action
            && crate::ui::desktop_clock::apply_widget_context_action(ctx_act, config)
        {
            let _ = config.save();
            wnd.urgent_redraw = true;
            self.last_cfg_sig = None;
        } else {
            self.last_cfg_sig = Some(sig);
        }
        self.last_draw = Some(Instant::now());
    }
}

#[derive(PartialEq, Eq)]
struct DockCfgSig {
    auto_hide: bool,
    auto_hide_delay_ms: u64,
    icon_size_px: u32,
    corner_radius_px: u32,
    theme: crate::config::DockTheme,
    layout_style: crate::config::DockLayoutStyle,
    dock_position: crate::config::DockPosition,
    edge_margin_px: i32,
    color_mode: crate::config::DockColorMode,
    blur_enabled: bool,
    blur_strength_pct: u32,
    anim_enabled: bool,
    mag_pct: u32,
    padding_px: u32,
    margin_px: u32,
    show_previews: bool,
    show_tray: bool,
    show_media: bool,
    launcher_icon: crate::config::DockLauncherIcon,
    grouping: crate::config::DockAllAppsGrouping,
    popup_pos: crate::config::DockPopupPosition,
    all_apps_layout: crate::config::DockAllAppsLayout,
    color_source: crate::config::WidgetColorSource,
    pinned_count: usize,
    bg_color: [u8; 4],
    accent_color: [u8; 3],
    text_color: [u8; 3],
    theme_mode: crate::config::ThemeMode,
}

impl DockCfgSig {
    fn from_config(config: &Config) -> Self {
        Self {
            auto_hide: config.dock_auto_hide,
            auto_hide_delay_ms: config.dock_auto_hide_delay_ms,
            icon_size_px: config.dock_icon_size.round() as u32,
            corner_radius_px: config.dock_corner_radius.round() as u32,
            theme: config.dock_theme,
            layout_style: config.dock_layout_style,
            dock_position: config.dock_position,
            edge_margin_px: config.dock_edge_margin.round() as i32,
            color_mode: config.dock_color_mode,
            blur_enabled: config.dock_blur_enabled,
            blur_strength_pct: (config.dock_blur_strength * 100.0).round() as u32,
            anim_enabled: config.dock_animation_enabled,
            mag_pct: (config.dock_magnification * 100.0).round() as u32,
            padding_px: config.dock_padding.round() as u32,
            margin_px: config.dock_item_margin.round() as u32,
            show_previews: config.dock_show_previews,
            show_tray: config.dock_show_tray,
            show_media: config.dock_show_media,
            launcher_icon: config.dock_launcher_icon,
            grouping: config.dock_all_apps_grouping,
            popup_pos: config.dock_popup_position,
            all_apps_layout: config.dock_all_apps_layout,
            color_source: config.dock_color_source,
            pinned_count: config.dock_pinned_apps.len(),
            bg_color: config.bg_color,
            accent_color: config.accent_color,
            text_color: config.text_color,
            theme_mode: config.theme_mode,
        }
    }
}

#[derive(Default)]
struct DockLayeredWindow {
    hwnd: Option<HWND>,
    state_ptr: Option<*mut OverlayWndState>,
    dib: Option<LayeredDib>,
    canvas: Option<SoftCanvas>,
    egui_ctx: Option<egui::Context>,
    visible: bool,
    last_draw: Option<Instant>,
    last_cfg_sig: Option<DockCfgSig>,
}

impl Drop for DockLayeredWindow {
    fn drop(&mut self) {
        unsafe { destroy_aux_layered_window(&mut self.hwnd, &mut self.state_ptr) };
    }
}

impl DockLayeredWindow {
    fn sync(
        &mut self,
        config: &mut Config,
        dock_state: &mut DockRuntimeState,
        fullscreen_active: bool,
        ppp: f32,
        start_time: &Instant,
    ) {
        if !config.dock_enabled || fullscreen_active {
            if self.hwnd.is_some() {
                unsafe { destroy_aux_layered_window(&mut self.hwnd, &mut self.state_ptr) };
                self.dib = None;
                self.canvas = None;
                self.egui_ctx = None;
                self.visible = false;
                self.last_draw = None;
                self.last_cfg_sig = None;
                dock_state.all_apps_open = false;
                dock_state.context_menu = None;
                dock_state.dock_menu_open = false;
                dock_state.clear_icon_cache();
                dock_state.free_popup_cache();
                crate::platform::light::trim_heap();
            }
            return;
        }
        if self.hwnd.is_none() {
            dock_state.clear_icon_cache();
            let Some((hwnd, ptr, dib, canvas, ctx)) = create_aux_layered_window(
                "Liebert Dock",
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                ppp,
                false,
                false,
                &config.font_name,
            ) else {
                return;
            };
            self.hwnd = Some(hwnd);
            self.state_ptr = Some(ptr);
            self.dib = Some(dib);
            self.canvas = Some(canvas);
            self.egui_ctx = Some(ctx);
        }

        let now = Instant::now();
        let super_tapped = crate::dock::poll_super_key_tap();
        if super_tapped {
            crate::ui::dock::trigger_super_all_apps(dock_state);
        }
        let running_changed = dock_state.refresh_running_if_due(now);
        let Some(hwnd) = self.hwnd else { return };
        let Some(ptr) = self.state_ptr else { return };
        let wnd = unsafe { &mut *ptr };
        wnd.ppp = ppp;

        let sig = DockCfgSig::from_config(config);
        let animating = dock_state.needs_animation_tick() || dock_state.hovered_slot.is_some();
        let due = super_tapped
            || running_changed
            || animating
            || wnd.urgent_redraw
            || wnd.pointer_dirty
            || !wnd.pending_events.is_empty()
            || self.last_draw.is_none()
            || self.last_cfg_sig.as_ref() != Some(&sig);
        if !due {
            return;
        }

        let events = std::mem::take(&mut wnd.pending_events);
        wnd.urgent_redraw = false;
        wnd.pointer_dirty = false;

        let logical_size = estimate_dock_bar_size(config, dock_state);
        let screen_w_px = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let screen_h_px = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
        let dock_bottom_px = platform::query_taskbar_geometry()
            .map_or(screen_h_px - 48, |t| t.top)
            .min(screen_h_px);
        let phys_w = (logical_size.x * ppp).round() as i32;
        let phys_h = (logical_size.y * ppp).round() as i32;
        let edge_px = (config.dock_edge_margin.clamp(0.0, 64.0) * ppp).round() as i32;
        let (x_px, y_px) = match config.dock_position {
            crate::config::DockPosition::Bottom => (
                ((screen_w_px - phys_w) / 2).max(0),
                (dock_bottom_px - phys_h - edge_px).max(0),
            ),
            crate::config::DockPosition::Left => (
                edge_px.max(0),
                ((screen_h_px - phys_h) / 2).max(0),
            ),
            crate::config::DockPosition::Right => (
                (screen_w_px - phys_w - edge_px).max(0),
                ((screen_h_px - phys_h) / 2).max(0),
            ),
        };

        let Some(dib) = self.dib.as_mut() else { return };
        let Some(canvas) = self.canvas.as_mut() else {
            return;
        };
        let Some(ctx) = self.egui_ctx.as_ref() else {
            return;
        };
        let mut dock_action = Default::default();
        present_aux_layered(
            hwnd,
            dib,
            canvas,
            ctx,
            ppp,
            x_px,
            y_px,
            logical_size,
            events,
            start_time,
            HWND_TOPMOST,
            &mut self.visible,
            |ui| {
                dock_action = render_dock_bar(ui, config, dock_state);
            },
        );
        if crate::ui::dock::apply_dock_ui_action(dock_action, dock_state) {
            let _ = config.save();
        }
        self.last_draw = Some(now);
        self.last_cfg_sig = Some(sig);
    }
}

#[derive(Default)]
struct AllAppsLayeredWindow {
    hwnd: Option<HWND>,
    state_ptr: Option<*mut OverlayWndState>,
    dib: Option<LayeredDib>,
    canvas: Option<SoftCanvas>,
    egui_ctx: Option<egui::Context>,
    visible: bool,
    last_cfg_sig: Option<DockCfgSig>,
}

impl Drop for AllAppsLayeredWindow {
    fn drop(&mut self) {
        unsafe { destroy_aux_layered_window(&mut self.hwnd, &mut self.state_ptr) };
    }
}

impl AllAppsLayeredWindow {
    fn sync(
        &mut self,
        config: &mut Config,
        dock_state: &mut DockRuntimeState,
        fullscreen_active: bool,
        ppp: f32,
        start_time: &Instant,
    ) {
        if !config.dock_enabled || !dock_state.all_apps_open || fullscreen_active {
            if self.hwnd.is_some() {
                unsafe { destroy_aux_layered_window(&mut self.hwnd, &mut self.state_ptr) };
                self.dib = None;
                self.canvas = None;
                self.egui_ctx = None;
                self.visible = false;
                dock_state.free_popup_cache();
                crate::platform::light::trim_heap();
            }
            return;
        }
        if self.hwnd.is_none() {
            let Some((hwnd, ptr, dib, canvas, ctx)) = create_aux_layered_window(
                "Liebert All Apps",
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                ppp,
                true,
                false,
                &config.font_name,
            ) else {
                return;
            };
            self.hwnd = Some(hwnd);
            self.state_ptr = Some(ptr);
            self.dib = Some(dib);
            self.canvas = Some(canvas);
            self.egui_ctx = Some(ctx);
        }

        let Some(hwnd) = self.hwnd else { return };
        let Some(ptr) = self.state_ptr else { return };
        let wnd = unsafe { &mut *ptr };
        wnd.ppp = ppp;
        wnd.allow_focus_activation = true;

        let sig = DockCfgSig::from_config(config);
        if self.visible
            && !wnd.urgent_redraw
            && !wnd.pointer_dirty
            && wnd.pending_events.is_empty()
            && self.last_cfg_sig.as_ref() == Some(&sig)
        {
            return;
        }
        self.last_cfg_sig = Some(sig);
        let events = std::mem::take(&mut wnd.pending_events);
        wnd.urgent_redraw = false;
        wnd.pointer_dirty = false;

        let screen_w_px = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1);
        let screen_h_px = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1);
        let dock_bottom_px = platform::query_taskbar_geometry()
            .map_or(screen_h_px - 48, |t| t.top)
            .min(screen_h_px);
        let pop_pos = compute_all_apps_popup_pos(
            config,
            screen_w_px as f32 / ppp.max(1.0),
            dock_bottom_px as f32 / ppp.max(1.0),
            config.dock_icon_size + 18.0,
        );
        let x_px = (pop_pos.x * ppp).round() as i32;
        let y_px = (pop_pos.y * ppp).round() as i32;

        let Some(dib) = self.dib.as_mut() else { return };
        let Some(canvas) = self.canvas.as_mut() else {
            return;
        };
        let Some(ctx) = self.egui_ctx.as_ref() else {
            return;
        };
        let mut pop_action = Default::default();
        present_aux_layered(
            hwnd,
            dib,
            canvas,
            ctx,
            ppp,
            x_px,
            y_px,
            ALL_APPS_POPUP_SIZE,
            events,
            start_time,
            HWND_TOPMOST,
            &mut self.visible,
            |ui| {
                pop_action = render_all_apps_popup(ui, config, dock_state);
            },
        );
        if crate::ui::dock::apply_dock_ui_action(pop_action, dock_state) {
            let _ = config.save();
        }
    }
}
