//! Native Win32 pure-CPU Settings window rendered via top-down GDI DIB (`BitBlt`) + [`SoftCanvas`].
//!
//! Replaces `eframe`/`wgpu`/`glow` for `--settings` on Windows so OpenGL/ANGLE/GPU shader
//! compiler DLLs are not loaded into the Settings process, minimizing RAM usage.

use crate::config::ThemeMode;
use crate::ui::soft_render::SoftCanvas;
use crate::ui::{IconKind, NeutralRamp, SETTINGS_WINDOW_TITLE, StandaloneSettingsApp, icon_button};
use egui::{
    self, CursorIcon, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2,
    RawInput, Rect, TouchPhase, Vec2, ViewportId, ViewportInfo,
};
use std::ffi::c_void;
use std::ptr::{copy_nonoverlapping, null_mut};
use std::time::Instant;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GetDC, GetDeviceCaps, GetMonitorInfoW,
    HBITMAP, HDC, HGDIOBJ, InvalidateRect, LOGPIXELSX, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint, MonitorFromWindow, PAINTSTRUCT,
    ReleaseDC, SRCCOPY, ScreenToClient, SelectObject,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_BACK,
    VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_INSERT, VK_LEFT, VK_MENU,
    VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetClientRect, GetWindowLongPtrW, GetWindowRect, HICON, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT,
    HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IDC_ARROW, IDC_HAND,
    IDC_IBEAM, IMAGE_ICON, IsZoomed, KillTimer, LR_LOADFROMFILE, LoadCursorW, LoadImageW,
    MINMAXINFO, MSG, MsgWaitForMultipleObjects, NCCALCSIZE_PARAMS, PM_REMOVE, PeekMessageW,
    PostMessageW, PostQuitMessage, QS_ALLINPUT, RegisterClassExW, SIZE_MAXIMIZED, SIZE_RESTORED,
    SPI_GETWORKAREA, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SetCursor, SetProcessDPIAware, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, TranslateMessage, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED,
    WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCACTIVATE,
    WM_NCCALCSIZE, WM_NCCREATE, WM_NCHITTEST, WM_PAINT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR,
    WM_SIZE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WNDCLASSEXW, WS_EX_APPWINDOW, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
};
use windows::core::PCWSTR;

const INITIAL_WIDTH_PT: i32 = 860;
const INITIAL_HEIGHT_PT: i32 = 580;
const MIN_WIDTH_PT: i32 = 420;
const MIN_HEIGHT_PT: i32 = 340;
const CSD_BAR_HEIGHT_PT: f32 = 32.0;
const CSD_CONTROLS_WIDTH_PT: f32 = 110.0;
const RESIZE_BORDER_PT: f32 = 6.0;
const MAX_DIB_TEXTURE_SIDE: usize = 1024;
const REPAINT_TIMER_ID: usize = 1;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;
const CF_UNICODETEXT_FMT: u32 = 13;

/// Runs the standalone Settings window on Windows using CPU rasterization into a GDI DIB.
pub fn run_windows_settings(app: StandaloneSettingsApp) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDPIAware();
    }
    let class_name = to_wide("LiebertDynamicIslandSettingsClass");
    let title_wide = to_wide(SETTINGS_WINDOW_TITLE);

    let dpi_scale = unsafe {
        let dc = GetDC(None);
        let dpi = if dc.0.is_null() {
            96
        } else {
            let v = GetDeviceCaps(Some(dc), LOGPIXELSX);
            let _ = ReleaseDC(None, dc);
            v
        };
        (dpi as f32 / 96.0).max(1.0)
    };

    let app_icon = load_app_icon();
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(settings_wnd_proc),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        hIcon: app_icon,
        hIconSm: app_icon,
        ..Default::default()
    };

    if unsafe { RegisterClassExW(&wc) } == 0 {
        return Err("RegisterClassExW failed for Settings window".to_owned());
    }

    let egui_ctx = egui::Context::default();
    crate::ui::apply_configured_fonts_light(&egui_ctx, &app.config.font_name);

    let min_w_px = (MIN_WIDTH_PT as f32 * dpi_scale).round() as i32;
    let min_h_px = (MIN_HEIGHT_PT as f32 * dpi_scale).round() as i32;
    let mut work = RECT {
        left: 0,
        top: 0,
        right: (INITIAL_WIDTH_PT as f32 * dpi_scale).round() as i32 + 64,
        bottom: (INITIAL_HEIGHT_PT as f32 * dpi_scale).round() as i32 + 64,
    };
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut work as *mut RECT).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    let work_w = (work.right - work.left).max(min_w_px);
    let work_h = (work.bottom - work.top).max(min_h_px);
    let init_w =
        ((INITIAL_WIDTH_PT as f32 * dpi_scale).round() as i32).min((work_w - 24).max(min_w_px));
    let init_h =
        ((INITIAL_HEIGHT_PT as f32 * dpi_scale).round() as i32).min((work_h - 24).max(min_h_px));
    let init_x = work.left + ((work_w - init_w) / 2).max(0);
    let init_y = work.top + ((work_h - init_h) / 2).max(0);

    let boxed_state = Box::new(WinSettingsState {
        hwnd: HWND::default(),
        soft: SoftCanvas::new(),
        egui_ctx,
        app,
        dib: None,
        dpi_scale,
        width_px: init_w.max(1) as u32,
        height_px: init_h.max(1) as u32,
        tracking_leave: false,
        needs_paint: true,
        closing: false,
        last_zoomed: false,
        cursor_icon: CursorIcon::Default,
        egui_events: Vec::with_capacity(16),
        start_time: Instant::now(),
        next_repaint: None,
    });
    let state_ptr = Box::into_raw(boxed_state);

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_APPWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_wide.as_ptr()),
            WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_VISIBLE,
            init_x,
            init_y,
            init_w,
            init_h,
            None,
            None,
            None,
            Some(state_ptr as *const c_void),
        )
    }
    .map_err(|e| {
        unsafe { drop(Box::from_raw(state_ptr)) };
        format!("CreateWindowExW failed: {e}")
    })?;

    unsafe {
        let state = &mut *state_ptr;
        state.hwnd = hwnd;
        apply_borderless_dwm_style(hwnd, false);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let mut rc = RECT::default();
        if GetClientRect(hwnd, &mut rc).is_ok() {
            state.width_px = (rc.right - rc.left).max(1) as u32;
            state.height_px = (rc.bottom - rc.top).max(1) as u32;
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = render_and_present(state);
        crate::platform::light::trim_heap();
    }

    let mut msg = MSG::default();
    loop {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    drop(Box::from_raw(state_ptr));
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let state = &mut *state_ptr;
            if state.closing {
                continue;
            }
            if state.needs_paint {
                let action = render_and_present(state);
                apply_header_action(state.hwnd, action);
            }

            let wait_ms = if let Some(deadline) = state.next_repaint {
                let rem = deadline.saturating_duration_since(Instant::now());
                (rem.as_millis() as u32).clamp(1, 250)
            } else {
                250
            };
            let _ = MsgWaitForMultipleObjects(None, false, wait_ms, QS_ALLINPUT);

            if let Some(deadline) = state.next_repaint
                && Instant::now() >= deadline
            {
                state.needs_paint = true;
            }
        }
    }
}

unsafe fn apply_header_action(hwnd: HWND, action: HeaderAction) {
    match action {
        HeaderAction::None => {}
        HeaderAction::Minimize => {
            let _ = unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
        }
        HeaderAction::ToggleMaximize => {
            let zoomed = unsafe { IsZoomed(hwnd).as_bool() };
            let cmd = if zoomed { SW_RESTORE } else { SW_MAXIMIZE };
            let _ = unsafe { ShowWindow(hwnd, cmd) };
            let next_zoomed = unsafe { IsZoomed(hwnd).as_bool() };
            apply_borderless_dwm_style(hwnd, next_zoomed);
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        }
        HeaderAction::Close => {
            let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }
}

struct DibSurface {
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    bits: *mut u8,
    width: u32,
    height: u32,
}

impl DibSurface {
    unsafe fn ensure(&mut self, screen_dc: HDC, width: u32, height: u32) -> bool {
        let width = width.max(1);
        let height = height.max(1);
        if self.width == width
            && self.height == height
            && !self.bits.is_null()
            && !self.mem_dc.0.is_null()
            && !self.bitmap.0.is_null()
        {
            return true;
        }
        if self.mem_dc.0.is_null() {
            self.mem_dc = unsafe { CreateCompatibleDC(Some(screen_dc)) };
            if self.mem_dc.0.is_null() {
                return false;
            }
        }
        if !self.old_bitmap.0.is_null() {
            unsafe {
                let _ = SelectObject(self.mem_dc, self.old_bitmap);
            }
            self.old_bitmap = HGDIOBJ::default();
        }
        if !self.bitmap.0.is_null() {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            }
            self.bitmap = HBITMAP::default();
        }
        self.bits = null_mut();
        self.width = 0;
        self.height = 0;

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // Top-down BGRA matches SoftCanvas bgr_order=true
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut c_void = null_mut();
        let bitmap = match unsafe {
            CreateDIBSection(Some(screen_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
        } {
            Ok(bmp) if !bmp.0.is_null() && !bits.is_null() => bmp,
            _ => return false,
        };

        self.old_bitmap = unsafe { SelectObject(self.mem_dc, HGDIOBJ(bitmap.0)) };
        self.bitmap = bitmap;
        self.bits = bits.cast::<u8>();
        self.width = width;
        self.height = height;
        true
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.mem_dc.0.is_null() && !self.old_bitmap.0.is_null() {
                let _ = SelectObject(self.mem_dc, self.old_bitmap);
            }
            if !self.bitmap.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            }
            if !self.mem_dc.0.is_null() {
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }
}

unsafe fn create_dib(screen_dc: HDC, width: u32, height: u32) -> Option<DibSurface> {
    let mut surface = DibSurface {
        mem_dc: HDC::default(),
        bitmap: HBITMAP::default(),
        old_bitmap: HGDIOBJ::default(),
        bits: null_mut(),
        width: 0,
        height: 0,
    };
    if unsafe { surface.ensure(screen_dc, width, height) } {
        Some(surface)
    } else {
        None
    }
}

struct WinSettingsState {
    hwnd: HWND,
    soft: SoftCanvas,
    egui_ctx: egui::Context,
    app: StandaloneSettingsApp,
    dib: Option<DibSurface>,
    dpi_scale: f32,
    width_px: u32,
    height_px: u32,
    tracking_leave: bool,
    needs_paint: bool,
    closing: bool,
    last_zoomed: bool,
    cursor_icon: CursorIcon,
    egui_events: Vec<Event>,
    start_time: Instant,
    next_repaint: Option<Instant>,
}

#[derive(Clone, Copy)]
enum HeaderAction {
    None,
    Minimize,
    ToggleMaximize,
    Close,
}

unsafe fn render_to_dib(state: &mut WinSettingsState, ref_dc: HDC) -> HeaderAction {
    let width_px = state.width_px.max(1);
    let height_px = state.height_px.max(1);
    let scale = state.dpi_scale.max(1.0);
    let width_pt = width_px as f32 / scale;
    let height_pt = height_px as f32 / scale;

    let mut viewports = egui::ViewportIdMap::default();
    viewports.insert(
        ViewportId::ROOT,
        ViewportInfo {
            native_pixels_per_point: Some(scale),
            ..Default::default()
        },
    );

    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(width_pt, height_pt),
        )),
        time: Some(state.start_time.elapsed().as_secs_f64()),
        events: std::mem::take(&mut state.egui_events),
        viewports,
        max_texture_side: Some(MAX_DIB_TEXTURE_SIDE),
        ..Default::default()
    };

    let is_zoomed = unsafe { IsZoomed(state.hwnd).as_bool() };
    let is_light = state.app.config.theme_mode == ThemeMode::Light;
    let ramp = NeutralRamp::of(is_light);
    let bar_bg = ramp.base;
    let title_col = ramp.text_muted;
    let btn_bg = egui::Color32::TRANSPARENT;
    let btn_fg = ramp.text_muted;
    let close_bg = if is_light {
        egui::Color32::from_rgba_unmultiplied(190, 44, 58, 22)
    } else {
        egui::Color32::from_rgba_unmultiplied(216, 72, 82, 34)
    };
    let close_fg = if is_light {
        egui::Color32::from_rgb(164, 34, 48)
    } else {
        egui::Color32::from_rgb(242, 206, 210)
    };

    let mut header_action = HeaderAction::None;
    let app = &mut state.app;
    let full_output = state.egui_ctx.run_ui(raw_input, |ui| {
        egui::Panel::top("win_borderless_bar")
            .exact_size(CSD_BAR_HEIGHT_PT)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(bar_bg)
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(
                        egui::RichText::new(SETTINGS_WINDOW_TITLE)
                            .size(12.0)
                            .color(title_col),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let cr = egui::CornerRadius::same(6);
                        if icon_button(
                            ui,
                            IconKind::Close,
                            Vec2::new(28.0, 22.0),
                            11.5,
                            close_fg,
                            close_bg,
                            cr,
                        )
                        .clicked()
                        {
                            header_action = HeaderAction::Close;
                        }

                        let max_icon = if is_zoomed {
                            IconKind::Restore
                        } else {
                            IconKind::Maximize
                        };
                        if icon_button(
                            ui,
                            max_icon,
                            Vec2::new(28.0, 22.0),
                            11.5,
                            btn_fg,
                            btn_bg,
                            cr,
                        )
                        .clicked()
                        {
                            header_action = HeaderAction::ToggleMaximize;
                        }

                        if icon_button(
                            ui,
                            IconKind::Minimize,
                            Vec2::new(28.0, 22.0),
                            11.5,
                            btn_fg,
                            btn_bg,
                            cr,
                        )
                        .clicked()
                        {
                            header_action = HeaderAction::Minimize;
                        }
                    });
                });
            });
        app.render_ui(ui);
    });

    state.cursor_icon = full_output.platform_output.cursor_icon;
    for cmd in &full_output.platform_output.commands {
        if let egui::OutputCommand::CopyText(text) = cmd {
            unsafe { set_win32_clipboard(state.hwnd, text) };
        }
    }

    let mut textures_delta = full_output.textures_delta;
    state.soft.update_textures_before_paint(&mut textures_delta);
    let primitives = state.egui_ctx.tessellate(full_output.shapes, scale);

    if !ref_dc.0.is_null() {
        let ready = match state.dib.as_mut() {
            Some(dib) => unsafe { dib.ensure(ref_dc, width_px, height_px) },
            None => {
                if let Some(created) = unsafe { create_dib(ref_dc, width_px, height_px) } {
                    state.dib = Some(created);
                    true
                } else {
                    false
                }
            }
        };
        if ready
            && let Some(dib) = &state.dib
            && !dib.bits.is_null()
        {
            let len = (width_px as usize) * (height_px as usize) * 4;
            let out = unsafe { std::slice::from_raw_parts_mut(dib.bits, len) };
            state
                .soft
                .rasterize(width_px, height_px, scale, &primitives, out, true);
        }
    }

    state.soft.free_textures_after_paint(textures_delta);
    state.needs_paint = false;

    if let Some(vp) = full_output.viewport_output.get(&ViewportId::ROOT) {
        if vp
            .commands
            .iter()
            .any(|cmd| matches!(cmd, egui::ViewportCommand::Close))
        {
            header_action = HeaderAction::Close;
        }
        let delay = vp.repaint_delay;
        if delay.is_zero() {
            state.next_repaint = Some(Instant::now() + std::time::Duration::from_millis(8));
            unsafe {
                SetTimer(Some(state.hwnd), REPAINT_TIMER_ID, 8, None);
            }
        } else if delay < std::time::Duration::from_secs(30) {
            state.next_repaint = Some(Instant::now() + delay);
            let ms = (delay.as_millis() as u32).clamp(10, 5000);
            unsafe {
                SetTimer(Some(state.hwnd), REPAINT_TIMER_ID, ms, None);
            }
        } else {
            state.next_repaint = None;
            unsafe {
                let _ = KillTimer(Some(state.hwnd), REPAINT_TIMER_ID);
            }
        }
    }
    header_action
}

unsafe fn render_and_present(state: &mut WinSettingsState) -> HeaderAction {
    let screen_dc = unsafe { windows::Win32::Graphics::Gdi::GetDC(Some(state.hwnd)) };
    if screen_dc.0.is_null() {
        return HeaderAction::None;
    }
    let action = unsafe { render_to_dib(state, screen_dc) };
    if let Some(dib) = &state.dib
        && !dib.mem_dc.0.is_null()
    {
        let _ = unsafe {
            BitBlt(
                screen_dc,
                0,
                0,
                state.width_px.max(1) as i32,
                state.height_px.max(1) as i32,
                Some(dib.mem_dc),
                0,
                0,
                SRCCOPY,
            )
        };
    }
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::ReleaseDC(Some(state.hwnd), screen_dc);
    }
    action
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
        if !cs.lpCreateParams.is_null() {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            }
        }
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WinSettingsState;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &mut *ptr };

    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 != 0 && unsafe { IsZoomed(hwnd).as_bool() } {
                let ncp = unsafe { &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS) };
                let mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if unsafe { GetMonitorInfoW(mon, &mut mi).as_bool() } {
                    ncp.rgrc[0] = mi.rcWork;
                }
            }
            LRESULT(0)
        }
        WM_NCACTIVATE => LRESULT(1),
        WM_NCHITTEST => {
            let mut rc = RECT::default();
            if unsafe { GetWindowRect(hwnd, &mut rc) }.is_err() {
                return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            }
            let sx = ((lparam.0 & 0xFFFF) as u16) as i16 as i32;
            let sy = (((lparam.0 >> 16) & 0xFFFF) as u16) as i16 as i32;
            let scale = state.dpi_scale.max(1.0);
            let is_zoomed = unsafe { IsZoomed(hwnd).as_bool() };
            if !is_zoomed {
                let edge = (RESIZE_BORDER_PT * scale).round() as i32;
                let left = sx < rc.left + edge;
                let right = sx >= rc.right - edge;
                let top = sy < rc.top + edge;
                let bottom = sy >= rc.bottom - edge;
                if top && left {
                    return LRESULT(HTTOPLEFT as isize);
                }
                if top && right {
                    return LRESULT(HTTOPRIGHT as isize);
                }
                if bottom && left {
                    return LRESULT(HTBOTTOMLEFT as isize);
                }
                if bottom && right {
                    return LRESULT(HTBOTTOMRIGHT as isize);
                }
                if left {
                    return LRESULT(HTLEFT as isize);
                }
                if right {
                    return LRESULT(HTRIGHT as isize);
                }
                if top {
                    return LRESULT(HTTOP as isize);
                }
                if bottom {
                    return LRESULT(HTBOTTOM as isize);
                }
            }
            let mut client_pt = POINT { x: sx, y: sy };
            let mut client_rc = RECT::default();
            if unsafe { ScreenToClient(hwnd, &mut client_pt).as_bool() }
                && unsafe { GetClientRect(hwnd, &mut client_rc) }.is_ok()
            {
                let title_h = (CSD_BAR_HEIGHT_PT * scale).round() as i32;
                let controls_w = (CSD_CONTROLS_WIDTH_PT * scale).round() as i32;
                let win_w = client_rc.right - client_rc.left;
                if (0..title_h).contains(&client_pt.y)
                    && (0..(win_w - controls_w)).contains(&client_pt.x)
                {
                    return LRESULT(HTCAPTION as isize);
                }
            }
            LRESULT(HTCLIENT as isize)
        }
        WM_GETMINMAXINFO => {
            let mmi = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            let scale = state.dpi_scale.max(1.0);
            mmi.ptMinTrackSize.x = (MIN_WIDTH_PT as f32 * scale).round() as i32;
            mmi.ptMinTrackSize.y = (MIN_HEIGHT_PT as f32 * scale).round() as i32;
            let pri_mon =
                unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
            let mut pri_mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if unsafe { GetMonitorInfoW(pri_mon, &mut pri_mi).as_bool() } {
                mmi.ptMaxPosition.x = pri_mi.rcWork.left - pri_mi.rcMonitor.left;
                mmi.ptMaxPosition.y = pri_mi.rcWork.top - pri_mi.rcMonitor.top;
                mmi.ptMaxSize.x = pri_mi.rcWork.right - pri_mi.rcWork.left;
                mmi.ptMaxSize.y = pri_mi.rcWork.bottom - pri_mi.rcWork.top;

                let cur_mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
                let mut cur_mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if unsafe { GetMonitorInfoW(cur_mon, &mut cur_mi).as_bool() } {
                    mmi.ptMaxTrackSize.x = (cur_mi.rcMonitor.right - cur_mi.rcMonitor.left)
                        .max(pri_mi.rcMonitor.right - pri_mi.rcMonitor.left);
                    mmi.ptMaxTrackSize.y = (cur_mi.rcMonitor.bottom - cur_mi.rcMonitor.top)
                        .max(pri_mi.rcMonitor.bottom - pri_mi.rcMonitor.top);
                }
            }
            LRESULT(0)
        }
        WM_SIZE => {
            let mut rc = RECT::default();
            let (w, h) = if unsafe { GetClientRect(hwnd, &mut rc) }.is_ok() {
                (
                    (rc.right - rc.left).max(0) as u32,
                    (rc.bottom - rc.top).max(0) as u32,
                )
            } else {
                (
                    (lparam.0 & 0xFFFF) as u32,
                    ((lparam.0 >> 16) & 0xFFFF) as u32,
                )
            };
            let is_zoomed = unsafe { IsZoomed(hwnd).as_bool() };
            if is_zoomed != state.last_zoomed {
                state.last_zoomed = is_zoomed;
                apply_borderless_dwm_style(hwnd, is_zoomed);
            }
            if (wparam.0 == SIZE_MAXIMIZED as usize || wparam.0 == SIZE_RESTORED as usize)
                && w > 0
                && h > 0
            {
                state.width_px = w;
                state.height_px = h;
                state.needs_paint = true;
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as f32;
            if new_dpi > 0.0 {
                state.dpi_scale = (new_dpi / 96.0).max(1.0);
                let suggested = unsafe { &*(lparam.0 as *const RECT) };
                let _ = unsafe {
                    SetWindowPos(
                        hwnd,
                        None,
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                };
                let mut rc = RECT::default();
                if unsafe { GetClientRect(hwnd, &mut rc) }.is_ok() {
                    let w = (rc.right - rc.left).max(1) as u32;
                    let h = (rc.bottom - rc.top).max(1) as u32;
                    state.width_px = w;
                    state.height_px = h;
                }
                state.needs_paint = true;
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
            let mut deferred_action = HeaderAction::None;
            if state.needs_paint || state.dib.is_none() {
                deferred_action = unsafe { render_to_dib(state, hdc) };
            }
            if let Some(dib) = &state.dib
                && !dib.mem_dc.0.is_null()
            {
                let _ = unsafe {
                    BitBlt(
                        hdc,
                        0,
                        0,
                        state.width_px.max(1) as i32,
                        state.height_px.max(1) as i32,
                        Some(dib.mem_dc),
                        0,
                        0,
                        SRCCOPY,
                    )
                };
            }
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            if !matches!(deferred_action, HeaderAction::None) {
                unsafe { apply_header_action(hwnd, deferred_action) };
            }
            LRESULT(0)
        }
        WM_TIMER => {
            state.needs_paint = true;
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let hit = (lparam.0 & 0xFFFF) as u32;
            if hit == 1 {
                let idc = match state.cursor_icon {
                    CursorIcon::PointingHand | CursorIcon::Grab | CursorIcon::Grabbing => IDC_HAND,
                    CursorIcon::Text | CursorIcon::VerticalText => IDC_IBEAM,
                    _ => IDC_ARROW,
                };
                if let Ok(cur) = unsafe { LoadCursorW(None, idc) } {
                    unsafe { SetCursor(Some(cur)) };
                    return LRESULT(1);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOUSEMOVE => {
            if !state.tracking_leave {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                if unsafe { TrackMouseEvent(&mut tme) }.is_ok() {
                    state.tracking_leave = true;
                }
            }
            let pos = lparam_pos(lparam, state.dpi_scale);
            if let Some(Event::PointerMoved(prev)) = state.egui_events.last_mut() {
                *prev = pos;
            } else {
                state.egui_events.push(Event::PointerMoved(pos));
            }
            state.needs_paint = true;
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            state.tracking_leave = false;
            state.egui_events.push(Event::PointerGone);
            state.needs_paint = true;
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN
        | WM_MBUTTONUP => {
            let (btn, pressed) = match msg {
                WM_LBUTTONDOWN => (PointerButton::Primary, true),
                WM_LBUTTONUP => (PointerButton::Primary, false),
                WM_RBUTTONDOWN => (PointerButton::Secondary, true),
                WM_RBUTTONUP => (PointerButton::Secondary, false),
                WM_MBUTTONDOWN => (PointerButton::Middle, true),
                _ => (PointerButton::Middle, false),
            };
            unsafe {
                if pressed {
                    SetCapture(hwnd);
                } else {
                    let _ = ReleaseCapture();
                }
            }
            let pos = lparam_pos(lparam, state.dpi_scale);
            state.egui_events.push(Event::PointerButton {
                pos,
                button: btn,
                pressed,
                modifiers: current_modifiers(),
            });
            state.needs_paint = true;
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as u16) as i16 as f32 / 120.0 * 32.0;
            state.egui_events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: Vec2::new(0.0, delta),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Wheel,
                modifiers: current_modifiers(),
            });
            state.needs_paint = true;
            LRESULT(0)
        }
        WM_MOUSEHWHEEL => {
            let delta = -(((wparam.0 >> 16) as u16) as i16 as f32 / 120.0 * 32.0);
            state.egui_events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: Vec2::new(delta, 0.0),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Wheel,
                modifiers: current_modifiers(),
            });
            state.needs_paint = true;
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            let pressed = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let repeat = pressed && ((lparam.0 >> 30) & 1) == 1;
            let vk = wparam.0 as u16;
            if push_win32_key_event(hwnd, &mut state.egui_events, vk, pressed, repeat) {
                state.needs_paint = true;
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if push_win32_char_event(&mut state.egui_events, wparam.0 as u32) {
                state.needs_paint = true;
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            state.closing = true;
            unsafe {
                let _ = KillTimer(Some(hwnd), REPAINT_TIMER_ID);
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn apply_borderless_dwm_style(hwnd: HWND, is_zoomed: bool) {
    let corner = if is_zoomed {
        DWMWCP_DONOTROUND
    } else {
        DWMWCP_ROUND
    };
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            std::ptr::from_ref(&corner).cast::<c_void>(),
            std::mem::size_of_val(&corner) as u32,
        )
    };
    let border = DWMWA_COLOR_NONE;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            std::ptr::from_ref(&border).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        )
    };
}

fn lparam_pos(lparam: LPARAM, dpi_scale: f32) -> Pos2 {
    let x = ((lparam.0 & 0xFFFF) as u16) as i16 as f32 / dpi_scale.max(1.0);
    let y = (((lparam.0 >> 16) & 0xFFFF) as u16) as i16 as f32 / dpi_scale.max(1.0);
    Pos2::new(x, y)
}

pub(crate) fn push_win32_key_event(
    hwnd: HWND,
    egui_events: &mut Vec<Event>,
    vk: u16,
    pressed: bool,
    repeat: bool,
) -> bool {
    let mods = current_modifiers();
    if pressed && mods.ctrl {
        if vk == b'C' as u16 {
            egui_events.push(Event::Copy);
            return true;
        }
        if vk == b'X' as u16 {
            egui_events.push(Event::Cut);
            return true;
        }
        if vk == b'V' as u16 {
            if let Some(clip) = unsafe { get_win32_clipboard(hwnd) } {
                egui_events.push(Event::Paste(clip));
                return true;
            }
            return false;
        }
    }
    if let Some(key) = map_vk(vk) {
        egui_events.push(Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat,
            modifiers: mods,
        });
        return true;
    }
    false
}

pub(crate) fn push_win32_char_event(egui_events: &mut Vec<Event>, ch_u32: u32) -> bool {
    let mods = current_modifiers();
    if !mods.ctrl
        && !mods.alt
        && let Some(ch) = char::from_u32(ch_u32)
        && !ch.is_control()
    {
        egui_events.push(Event::Text(ch.to_string()));
        return true;
    }
    false
}

fn current_modifiers() -> Modifiers {
    let down = |vk: i32| -> bool { (unsafe { GetKeyState(vk) } as u16 & 0x8000) != 0 };
    let ctrl = down(VK_CONTROL.0 as i32);
    Modifiers {
        alt: down(VK_MENU.0 as i32),
        ctrl,
        shift: down(VK_SHIFT.0 as i32),
        mac_cmd: false,
        command: ctrl,
    }
}

fn map_vk(vk: u16) -> Option<Key> {
    match vk {
        x if x == VK_BACK.0 => Some(Key::Backspace),
        x if x == VK_TAB.0 => Some(Key::Tab),
        x if x == VK_RETURN.0 => Some(Key::Enter),
        x if x == VK_ESCAPE.0 => Some(Key::Escape),
        x if x == VK_DELETE.0 => Some(Key::Delete),
        x if x == VK_INSERT.0 => Some(Key::Insert),
        x if x == VK_HOME.0 => Some(Key::Home),
        x if x == VK_END.0 => Some(Key::End),
        x if x == VK_PRIOR.0 => Some(Key::PageUp),
        x if x == VK_NEXT.0 => Some(Key::PageDown),
        x if x == VK_LEFT.0 => Some(Key::ArrowLeft),
        x if x == VK_RIGHT.0 => Some(Key::ArrowRight),
        x if x == VK_UP.0 => Some(Key::ArrowUp),
        x if x == VK_DOWN.0 => Some(Key::ArrowDown),
        x if x == b'A' as u16 => Some(Key::A),
        x if x == b'C' as u16 => Some(Key::C),
        x if x == b'V' as u16 => Some(Key::V),
        x if x == b'X' as u16 => Some(Key::X),
        x if x == b'Y' as u16 => Some(Key::Y),
        x if x == b'Z' as u16 => Some(Key::Z),
        _ => None,
    }
}

pub(crate) unsafe fn set_win32_clipboard(hwnd: HWND, text: &str) {
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    let bytes = utf16.len() * std::mem::size_of::<u16>();
    let Ok(hmem) = (unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }) else {
        return;
    };
    let locked = unsafe { GlobalLock(hmem) };
    if locked.is_null() {
        return;
    }
    unsafe {
        copy_nonoverlapping(utf16.as_ptr(), locked.cast::<u16>(), utf16.len());
        let _ = GlobalUnlock(hmem);
    }
    if unsafe { OpenClipboard(Some(hwnd)) }.is_err() {
        return;
    }
    let _ = unsafe { EmptyClipboard() };
    let _ = unsafe { SetClipboardData(CF_UNICODETEXT_FMT, Some(HANDLE(hmem.0))) };
    let _ = unsafe { CloseClipboard() };
}

unsafe fn get_win32_clipboard(hwnd: HWND) -> Option<String> {
    if unsafe { OpenClipboard(Some(hwnd)) }.is_err() {
        return None;
    }
    let result = (|| {
        let handle = unsafe { GetClipboardData(CF_UNICODETEXT_FMT) }.ok()?;
        let hmem = HGLOBAL(handle.0);
        let ptr = unsafe { GlobalLock(hmem) }.cast::<u16>();
        if ptr.is_null() {
            return None;
        }
        let mut len = 0usize;
        while unsafe { *ptr.add(len) } != 0 {
            len += 1;
        }
        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
        let text = String::from_utf16_lossy(slice);
        let _ = unsafe { GlobalUnlock(hmem) };
        Some(text)
    })();
    let _ = unsafe { CloseClipboard() };
    result
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn load_app_icon() -> HICON {
    let Some(path) = std::env::current_exe().ok().and_then(|exe| {
        exe.parent()
            .map(|dir| dir.join("liebert-dynamic-island.ico"))
    }) else {
        return HICON::default();
    };
    let path = to_wide(&path.to_string_lossy());
    unsafe {
        LoadImageW(
            None,
            PCWSTR(path.as_ptr()),
            IMAGE_ICON,
            0,
            0,
            LR_LOADFROMFILE,
        )
        .map(|handle| HICON(handle.0))
        .unwrap_or_default()
    }
}
