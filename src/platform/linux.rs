use std::collections::HashMap;
use std::future::pending;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::StreamExt;
use zbus::{
    Connection, Dict, MatchRule, ObjectPath, OwnedVariant, Proxy, Variant, connection, fdo,
    interface,
};

use crate::platform::{
    AlbumArt, HoverPollInput, MediaCommand, MediaTrack, PlatformEvent, RepeatMode, decode_album_art,
};
use crate::state::{ListenerStatus, sanitized_notification_item};

// shortcut: Non-Hyprland Wayland compositors lack wlr-layer-shell positioning in winit/eframe; upgrade to smithay-client-toolkit or iced_layershell for compositor-agnostic layer surfaces.

#[derive(Clone, Copy)]
struct MonitorInfo {
    x: f32,
    y: f32,
    logical_width: f32,
    logical_height: f32,
    scale: f32,
}

struct LinuxOverlayCache {
    monitor: Option<(Instant, MonitorInfo)>,
    last_geometry: Option<(i32, i32, i32, i32)>,
    last_topmost_sync: Option<Instant>,
    last_hover_probe: Option<(Instant, bool)>,
    last_trigger_probe: Option<(Instant, bool)>,
    last_cursor_probe: Option<(Instant, super::CursorScreenInfo)>,
}

fn overlay_cache() -> &'static Mutex<LinuxOverlayCache> {
    static CACHE: OnceLock<Mutex<LinuxOverlayCache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(LinuxOverlayCache {
            monitor: None,
            last_geometry: None,
            last_topmost_sync: None,
            last_hover_probe: None,
            last_trigger_probe: None,
            last_cursor_probe: None,
        })
    })
}

fn hypr_socket_path() -> Option<PathBuf> {
    let sig = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    let mut path = PathBuf::from(runtime);
    path.push("hypr");
    path.push(sig);
    path.push(".socket.sock");
    path.exists().then_some(path)
}

fn hypr_ipc(cmd: &str) -> Option<String> {
    let sock_path = hypr_socket_path()?;
    let mut stream = UnixStream::connect(sock_path).ok()?;
    let timeout = Some(Duration::from_millis(100));
    let _ = stream.set_read_timeout(timeout);
    let _ = stream.set_write_timeout(timeout);
    stream.write_all(cmd.as_bytes()).ok()?;
    let mut out = String::new();
    stream.read_to_string(&mut out).ok()?;
    Some(out)
}

fn hypr_eval_or_fallback(lua: &str, legacy_cmd: &str) {
    if let Some(resp) = hypr_ipc(&format!("/eval {lua}"))
        && resp.trim() == "ok"
    {
        return;
    }
    let _ = hypr_ipc(legacy_cmd);
}

fn escape_lua_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn hypr_focused_monitor_cached() -> Option<MonitorInfo> {
    if let Ok(guard) = overlay_cache().lock()
        && let Some((at, mon)) = guard.monitor
        && at.elapsed() < Duration::from_millis(500)
    {
        return Some(mon);
    }

    let raw = hypr_ipc("j/monitors")?;
    let list: Vec<serde_json::Value> = serde_json::from_str(&raw).ok()?;
    let mon = list
        .iter()
        .find(|m| m.get("focused").and_then(|v| v.as_bool()) == Some(true))
        .or_else(|| list.first())?;
    let x = mon.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let y = mon.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let width = mon.get("width").and_then(|v| v.as_f64()).unwrap_or(1920.0) as f32;
    let height = mon.get("height").and_then(|v| v.as_f64()).unwrap_or(1080.0) as f32;
    let scale = (mon.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32).max(0.5);
    let info = MonitorInfo {
        x,
        y,
        logical_width: width / scale,
        logical_height: height / scale,
        scale,
    };
    if let Ok(mut guard) = overlay_cache().lock() {
        guard.monitor = Some((Instant::now(), info));
    }
    Some(info)
}

pub(crate) fn hypr_cursor_pos() -> Option<(f32, f32)> {
    let raw = hypr_ipc("cursorpos")?;
    let (xs, ys) = raw.trim().split_once(',')?;
    let x = xs.trim().parse::<f32>().ok()?;
    let y = ys.trim().parse::<f32>().ok()?;
    Some((x, y))
}

fn x11_cursor_screen_info(pixels_per_point: f32) -> Option<super::CursorScreenInfo> {
    std::env::var_os("DISPLAY")?;
    type X11State = Option<(x11rb::rust_connection::RustConnection, u32, f32, f32)>;
    static X11_CONN: OnceLock<Mutex<X11State>> = OnceLock::new();
    let cell = X11_CONN.get_or_init(|| {
        use x11rb::connection::Connection as _;
        let Ok((conn, screen_num)) = x11rb::connect(None) else {
            return Mutex::new(None);
        };
        let (root, w_px, h_px) = {
            let setup = conn.setup();
            let Some(screen) = setup.roots.get(screen_num) else {
                return Mutex::new(None);
            };
            (
                screen.root,
                f32::from(screen.width_in_pixels).max(1.0),
                f32::from(screen.height_in_pixels).max(1.0),
            )
        };
        Mutex::new(Some((conn, root, w_px, h_px)))
    });
    let Ok(mut guard) = cell.lock() else {
        return None;
    };
    let (conn, root, w_px, h_px) = guard.as_mut()?;
    use x11rb::protocol::xproto::ConnectionExt as _;
    let Ok(cookie) = conn.query_pointer(*root) else {
        *guard = None;
        return None;
    };
    let Ok(reply) = cookie.reply() else {
        *guard = None;
        return None;
    };
    let ppp = pixels_per_point.max(1.0);
    Some(super::CursorScreenInfo {
        cursor_x: f32::from(reply.root_x) / ppp,
        cursor_y: f32::from(reply.root_y) / ppp,
        screen_x: 0.0,
        screen_y: 0.0,
        screen_w: *w_px / ppp,
        screen_h: *h_px / ppp,
    })
}

pub fn cursor_screen_info(pixels_per_point: f32) -> Option<super::CursorScreenInfo> {
    if let Ok(guard) = overlay_cache().lock()
        && let Some((at, info)) = guard.last_cursor_probe
        && at.elapsed() < Duration::from_millis(24)
    {
        return Some(info);
    }

    let info =
        if let (Some((cx, cy)), Some(mon)) = (hypr_cursor_pos(), hypr_focused_monitor_cached()) {
            Some(super::CursorScreenInfo {
                cursor_x: cx,
                cursor_y: cy,
                screen_x: mon.x,
                screen_y: mon.y,
                screen_w: mon.logical_width.max(1.0),
                screen_h: mon.logical_height.max(1.0),
            })
        } else if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            x11_cursor_screen_info(pixels_per_point)
        } else {
            None
        };

    if let Some(info) = info
        && let Ok(mut guard) = overlay_cache().lock()
    {
        guard.last_cursor_probe = Some((Instant::now(), info));
    }
    info
}

pub fn should_send_outer_position() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_none()
}

pub fn primary_monitor_logical_width(_pixels_per_point: f32) -> f32 {
    if let Some(mon) = hypr_focused_monitor_cached() {
        return mon.logical_width;
    }
    1920.0
}

pub fn prepare_layer_shell_rules(namespace: &str) {
    if hypr_socket_path().is_none() {
        return;
    }
    let escaped = escape_lua_str(namespace);
    let lua = format!(
        "hl.layer_rule({{name=\"liebert-dynamic-island-layer\", match={{namespace=\"^{escaped}$\"}}, no_anim=true, blur=false, above_lock=false, order=-1}})"
    );
    let legacy = format!(
        "[[BATCH]]/keyword layerrule noanim,^({namespace})$ ; /keyword layerrule order -1,^({namespace})$"
    );
    hypr_eval_or_fallback(&lua, &legacy);
}

pub fn prepare_overlay_rules(window_title: &str, top_offset_px: f32) {
    if hypr_socket_path().is_none() {
        return;
    }
    let y = top_offset_px.round() as i32;
    let escaped = escape_lua_str(window_title);
    let lua = format!(
        "hl.window_rule({{name=\"liebert-dynamic-island\", match={{class=\"^liebert-dynamic-island$\"}}, float=true, pin=true, no_initial_focus=true, no_blur=true, no_shadow=true, no_dim=true, no_glow=true, no_wobble=true, no_anim=true, decorate=false, border_size=0, rounding=0, move=\"(monitor_w*0.5-window_w*0.5) {y}\"}}); hl.window_rule({{name=\"liebert-dynamic-island-title\", match={{title=\"^{escaped}$\"}}, float=true, pin=true, no_initial_focus=true, no_blur=true, no_shadow=true, no_dim=true, no_glow=true, no_wobble=true, no_anim=true, decorate=false, border_size=0, rounding=0, move=\"(monitor_w*0.5-window_w*0.5) {y}\"}})"
    );
    let legacy = format!(
        "[[BATCH]]/keyword windowrulev2 float,title:^({window_title})$ ; /keyword windowrulev2 pin,title:^({window_title})$ ; /keyword windowrulev2 noinitialfocus,title:^({window_title})$ ; /keyword windowrulev2 noborder,title:^({window_title})$ ; /keyword windowrulev2 noshadow,title:^({window_title})$ ; /keyword windowrulev2 noblur,title:^({window_title})$ ; /keyword windowrulev2 nodim,title:^({window_title})$ ; /keyword windowrulev2 noanim,title:^({window_title})$ ; /keyword windowrulev2 rounding 0,title:^({window_title})$ ; /keyword windowrulev2 move (monitor_w*0.5-window_w*0.5) {y},title:^({window_title})$"
    );
    hypr_eval_or_fallback(&lua, &legacy);
}

fn hypr_client_flags(window_title: &str) -> Option<(bool, bool)> {
    let raw = hypr_ipc("j/clients")?;
    let clients: Vec<serde_json::Value> = serde_json::from_str(&raw).ok()?;
    let client = clients.iter().find(|c| {
        (c.get("title").and_then(|v| v.as_str()) == Some(window_title)
            || c.get("class").and_then(|v| v.as_str()) == Some("liebert-dynamic-island"))
            && c.get("mapped").and_then(|v| v.as_bool()) == Some(true)
    })?;
    let floating = client
        .get("floating")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let pinned = client
        .get("pinned")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    Some((floating, pinned))
}

fn dispatch_hypr_topmost(window_title: &str, check_legacy_flags: bool) {
    let escaped = escape_lua_str(window_title);
    let lua = format!(
        "hl.dispatch(hl.dsp.window.float({{action=\"set\", window=\"title:^{escaped}$\"}})); hl.dispatch(hl.dsp.window.pin({{action=\"set\", window=\"title:^{escaped}$\"}})); hl.dispatch(hl.dsp.window.alter_zorder({{mode=\"top\", window=\"title:^{escaped}$\"}}))"
    );
    if let Some(resp) = hypr_ipc(&format!("/eval {lua}"))
        && resp.trim() == "ok"
    {
        return;
    }

    let mut legacy_cmds = Vec::new();
    if check_legacy_flags && let Some((floating, pinned)) = hypr_client_flags(window_title) {
        if !floating {
            legacy_cmds.push(format!("/dispatch setfloating title:^({window_title})$"));
        }
        if !pinned {
            legacy_cmds.push(format!("/dispatch pin title:^({window_title})$"));
        }
    }
    legacy_cmds.push(format!(
        "/dispatch alterzorder top,title:^({window_title})$"
    ));
    let _ = hypr_ipc(&format!("[[BATCH]]{}", legacy_cmds.join(" ; ")));
}

pub fn apply_no_activate_hook(window_title: &str) -> bool {
    if hypr_socket_path().is_none() {
        return true;
    }
    if hypr_client_flags(window_title).is_none() {
        return false;
    }
    dispatch_hypr_topmost(window_title, true);
    if let Ok(mut guard) = overlay_cache().lock() {
        guard.last_topmost_sync = Some(Instant::now());
    }
    true
}

pub fn ensure_overlay_topmost(window_title: &str, force: bool) {
    if hypr_socket_path().is_none() {
        return;
    }
    if !force
        && let Ok(guard) = overlay_cache().lock()
        && let Some(at) = guard.last_topmost_sync
        && at.elapsed() < Duration::from_millis(1000)
    {
        return;
    }
    if let Ok(mut guard) = overlay_cache().lock() {
        guard.last_topmost_sync = Some(Instant::now());
    }
    dispatch_hypr_topmost(window_title, force);
}

pub fn sync_overlay_window(
    window_title: &str,
    x_logical: f32,
    y_logical: f32,
    w_logical: f32,
    h_logical: f32,
    _notch_dock_mode: bool,
) {
    if hypr_socket_path().is_none() {
        return;
    }
    let (mon_x, mon_y) = hypr_focused_monitor_cached()
        .map(|m| (m.x, m.y))
        .unwrap_or((0.0, 0.0));
    let tx = (mon_x + x_logical).round() as i32;
    let ty = (mon_y + y_logical).round() as i32;
    let tw = w_logical.round().max(1.0) as i32;
    let th = h_logical.round().max(1.0) as i32;
    let geom = (tx, ty, tw, th);

    if let Ok(mut guard) = overlay_cache().lock() {
        if guard.last_geometry == Some(geom) {
            return;
        }
        guard.last_geometry = Some(geom);
        guard.last_topmost_sync = Some(Instant::now());
    }

    let escaped = escape_lua_str(window_title);
    let lua = format!(
        "hl.dispatch(hl.dsp.window.float({{action=\"set\", window=\"title:^{escaped}$\"}})); hl.dispatch(hl.dsp.window.pin({{action=\"set\", window=\"title:^{escaped}$\"}})); hl.dispatch(hl.dsp.window.resize({{x={tw}, y={th}, exact=true, window=\"title:^{escaped}$\"}})); hl.dispatch(hl.dsp.window.move({{x={tx}, y={ty}, exact=true, window=\"title:^{escaped}$\"}})); hl.dispatch(hl.dsp.window.alter_zorder({{mode=\"top\", window=\"title:^{escaped}$\"}}))"
    );
    let legacy = format!(
        "[[BATCH]]/dispatch resizewindowpixel exact {tw} {th},title:^({window_title})$ ; /dispatch movewindowpixel exact {tx} {ty},title:^({window_title})$ ; /dispatch alterzorder top,title:^({window_title})$"
    );
    hypr_eval_or_fallback(&lua, &legacy);
}

/// Hyprland can float/pin/resize any client by `pid:` selector, which is how the docked
/// Chromium tab is aligned under the expanded card. The pid is not in Hyprland's client list
/// immediately after spawn, so retry briefly before giving up.
pub fn dock_guide_browser(pid: u32, x: f32, y: f32, width: f32, height: f32) {
    if hypr_socket_path().is_none() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(220));
        let target_pid = i64::from(pid);
        for attempt in 0..24 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(200));
            }
            let known = hypr_ipc("j/clients")
                .and_then(|raw| serde_json::from_str::<Vec<serde_json::Value>>(&raw).ok())
                .is_some_and(|clients| {
                    clients
                        .iter()
                        .any(|c| c.get("pid").and_then(|v| v.as_i64()) == Some(target_pid))
                });
            if !known {
                continue;
            }
            let (mon_x, mon_y) = hypr_focused_monitor_cached()
                .map(|m| (m.x, m.y))
                .unwrap_or((0.0, 0.0));
            let tx = (mon_x + x).round() as i32;
            let ty = (mon_y + y).round() as i32;
            let tw = width.round().max(1.0) as i32;
            let th = height.round().max(1.0) as i32;
            let selector = format!("pid:{pid}");
            let lua = format!(
                "hl.dispatch(hl.dsp.window.float({{action=\"set\", window=\"{selector}\"}})); hl.dispatch(hl.dsp.window.pin({{action=\"set\", window=\"{selector}\"}})); hl.dispatch(hl.dsp.window.resize({{x={tw}, y={th}, exact=true, window=\"{selector}\"}})); hl.dispatch(hl.dsp.window.move({{x={tx}, y={ty}, exact=true, window=\"{selector}\"}})); hl.dispatch(hl.dsp.window.alter_zorder({{mode=\"top\", window=\"{selector}\"}}))"
            );
            let legacy = format!(
                "[[BATCH]]/dispatch setfloating {selector} ; /dispatch pin {selector} ; /dispatch resizewindowpixel exact {tw} {th},{selector} ; /dispatch movewindowpixel exact {tx} {ty},{selector} ; /dispatch alterzorder top,{selector}"
            );
            hypr_eval_or_fallback(&lua, &legacy);
            return;
        }
    });
}

fn is_cursor_over_window(window_title: &str, padding_px: i32) -> Option<bool> {
    hypr_socket_path()?;
    let (cx, cy) = hypr_cursor_pos()?;
    let mon_y = hypr_focused_monitor_cached().map(|m| m.y).unwrap_or(0.0);
    if cy > mon_y + 480.0 {
        return Some(false);
    }
    let raw = hypr_ipc("j/clients")?;
    let clients: Vec<serde_json::Value> = serde_json::from_str(&raw).ok()?;
    let client = clients.iter().find(|c| {
        c.get("title").and_then(|v| v.as_str()) == Some(window_title)
            && c.get("mapped").and_then(|v| v.as_bool()) == Some(true)
            && c.get("hidden").and_then(|v| v.as_bool()) != Some(true)
    })?;
    let at = client.get("at")?.as_array()?;
    let size = client.get("size")?.as_array()?;
    let x = at.first()?.as_f64()? as f32;
    let y = at.get(1)?.as_f64()? as f32;
    let w = size.first()?.as_f64()? as f32;
    let h = size.get(1)?.as_f64()? as f32;
    let pad = padding_px as f32;
    Some(cx >= x - pad && cx <= x + w + pad && cy >= y - pad && cy <= y + h + pad)
}

pub fn is_cursor_in_top_trigger(
    top_offset_px: f32,
    trigger_width_px: f32,
    _pixels_per_point: f32,
) -> Option<bool> {
    hypr_socket_path()?;
    let (cx, cy) = hypr_cursor_pos()?;
    let mon = hypr_focused_monitor_cached()?;
    let _ = mon.scale;
    let center_x = mon.x + mon.logical_width * 0.5;
    let half_w = trigger_width_px.max(120.0) * 0.5;
    let trigger_bottom = mon.y + top_offset_px.max(0.0) + 12.0;
    Some(cx >= center_x - half_w && cx <= center_x + half_w && cy >= mon.y && cy <= trigger_bottom)
}

pub fn detect_overlay_hover(input: HoverPollInput<'_>) -> bool {
    if !input.visible {
        if let Ok(guard) = overlay_cache().lock()
            && let Some((at, cached)) = guard.last_trigger_probe
            && at.elapsed() < Duration::from_millis(75)
        {
            return cached;
        }
        let result = is_cursor_in_top_trigger(input.top_offset_px, input.trigger_width_px, 1.0)
            .unwrap_or(false);
        if let Ok(mut guard) = overlay_cache().lock() {
            guard.last_trigger_probe = Some((Instant::now(), result));
        }
        return result;
    }

    // Fast path: trust active pointer interactions and native Wayland/X11 pointer-inside events with 0 IPC calls.
    if input.pointer_busy || input.ctx_hovered {
        return true;
    }

    if hypr_socket_path().is_none() {
        return false;
    }

    if let Ok(guard) = overlay_cache().lock()
        && let Some((at, cached)) = guard.last_hover_probe
        && at.elapsed() < Duration::from_millis(33)
    {
        return cached;
    }

    let pad = if input.animating {
        24
    } else if input.currently_hovered {
        8
    } else {
        2
    };
    let over = is_cursor_over_window(input.window_title, pad).unwrap_or(false)
        || (input.currently_hovered
            && input.animating
            && is_cursor_in_top_trigger(input.top_offset_px, input.trigger_width_px, 1.0)
                .unwrap_or(false));
    if let Ok(mut guard) = overlay_cache().lock() {
        guard.last_hover_probe = Some((Instant::now(), over));
    }
    over
}

pub fn spawn_fullscreen_watcher(
    tx: mpsc::Sender<PlatformEvent>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    if hypr_socket_path().is_none() && std::env::var_os("DISPLAY").is_none() {
        return;
    }
    std::thread::Builder::new()
        .name("linux-fullscreen-watcher".to_owned())
        .stack_size(128 * 1024)
        .spawn(move || {
            let mut last_fs = detect_fullscreen_state();
            super::update_foreground_cache(last_fs.clone());
            let _ = tx.send(PlatformEvent::Fullscreen(last_fs.clone()));
            on_wake();
            loop {
                std::thread::sleep(Duration::from_millis(250));
                let fs = detect_fullscreen_state();
                super::update_foreground_cache(fs.clone());
                if fs != last_fs {
                    last_fs = fs.clone();
                    if tx.send(PlatformEvent::Fullscreen(fs)).is_err() {
                        break;
                    }
                    on_wake();
                }
            }
        })
        .expect("spawn linux fullscreen watcher thread");
}

fn proc_cmdline_for_pid(pid: u32) -> String {
    std::fs::read(format!("/proc/{pid}/cmdline"))
        .map(|bytes| {
            bytes
                .into_iter()
                .map(|b| if b == 0 { b' ' } else { b })
                .collect::<Vec<_>>()
        })
        .map(|v| String::from_utf8_lossy(&v).into_owned())
        .unwrap_or_default()
}

fn find_x11_window_for_pid(target_pid: Option<u32>, active_only: bool) -> Option<u32> {
    std::env::var_os("DISPLAY")?;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen_num)?.root;
    let active_atom = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")
        .ok()?
        .reply()
        .ok()?
        .atom;
    if let Ok(rep_c) = conn.get_property(false, root, active_atom, AtomEnum::WINDOW, 0, 1)
        && let Ok(rep) = rep_c.reply()
        && let Some(mut vals) = rep.value32()
        && let Some(w) = vals.next()
        && w != 0
    {
        if active_only || target_pid.is_none() {
            return Some(w);
        }
        if let Ok(pid_atom_c) = conn.intern_atom(false, b"_NET_WM_PID")
            && let Ok(pid_atom_rep) = pid_atom_c.reply()
            && let Ok(pid_prop_c) =
                conn.get_property(false, w, pid_atom_rep.atom, AtomEnum::CARDINAL, 0, 1)
            && let Ok(pid_prop) = pid_prop_c.reply()
            && let Some(p) = pid_prop.value32().and_then(|mut it| it.next())
            && Some(p) == target_pid
        {
            return Some(w);
        }
        return Some(w);
    }
    None
}

fn detect_x11_fullscreen_state() -> super::FullscreenState {
    let Some(_) = std::env::var_os("DISPLAY") else {
        return super::FullscreenState::default();
    };
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return super::FullscreenState::default();
    };
    let Some(screen) = conn.setup().roots.get(screen_num) else {
        return super::FullscreenState::default();
    };
    let Some(active_atom) = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")
        .ok()
        .and_then(|c| c.reply().ok())
    else {
        return super::FullscreenState::default();
    };
    let Some(active_rep) = conn
        .get_property(false, screen.root, active_atom.atom, AtomEnum::WINDOW, 0, 1)
        .ok()
        .and_then(|c| c.reply().ok())
    else {
        return super::FullscreenState::default();
    };
    let Some(win) = active_rep
        .value32()
        .and_then(|mut v| v.next())
        .filter(|&w| w != 0)
    else {
        return super::FullscreenState::default();
    };
    let title = conn
        .intern_atom(false, b"_NET_WM_NAME")
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|a| {
            conn.get_property(false, win, a.atom, AtomEnum::ANY, 0, 256)
                .ok()
                .and_then(|c| c.reply().ok())
        })
        .map(|p| String::from_utf8_lossy(&p.value).into_owned())
        .unwrap_or_default();
    if title == crate::ui::WINDOW_TITLE {
        return super::FullscreenState::default();
    }
    let app_name = conn
        .intern_atom(false, b"WM_CLASS")
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|a| {
            conn.get_property(false, win, a.atom, AtomEnum::STRING, 0, 128)
                .ok()
                .and_then(|c| c.reply().ok())
        })
        .map(|p| {
            p.value
                .split(|&b| b == 0)
                .filter_map(|s| {
                    let t = String::from_utf8_lossy(s).trim().to_owned();
                    (!t.is_empty()).then_some(t)
                })
                .next_back()
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let pid = conn
        .intern_atom(false, b"_NET_WM_PID")
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|a| {
            conn.get_property(false, win, a.atom, AtomEnum::CARDINAL, 0, 1)
                .ok()
                .and_then(|c| c.reply().ok())
        })
        .and_then(|p| p.value32().and_then(|mut v| v.next()));

    let mut exclusive = false;
    let mut windowed = false;
    if let (Some(state_atom), Some(fs_atom), Some(mh_atom), Some(mv_atom)) = (
        conn.intern_atom(false, b"_NET_WM_STATE")
            .ok()
            .and_then(|c| c.reply().ok()),
        conn.intern_atom(false, b"_NET_WM_STATE_FULLSCREEN")
            .ok()
            .and_then(|c| c.reply().ok()),
        conn.intern_atom(false, b"_NET_WM_STATE_MAXIMIZED_HORZ")
            .ok()
            .and_then(|c| c.reply().ok()),
        conn.intern_atom(false, b"_NET_WM_STATE_MAXIMIZED_VERT")
            .ok()
            .and_then(|c| c.reply().ok()),
    ) && let Some(rep) = conn
        .get_property(false, win, state_atom.atom, AtomEnum::ATOM, 0, 32)
        .ok()
        .and_then(|c| c.reply().ok())
        && let Some(atoms) = rep.value32()
    {
        let vals: Vec<u32> = atoms.collect();
        exclusive = vals.contains(&fs_atom.atom);
        windowed = exclusive || (vals.contains(&mh_atom.atom) && vals.contains(&mv_atom.atom));
    }
    if !exclusive
        && let Some(geom) = conn.get_geometry(win).ok().and_then(|c| c.reply().ok())
        && let Some(tr) = conn
            .translate_coordinates(win, screen.root, 0, 0)
            .ok()
            .and_then(|c| c.reply().ok())
    {
        let sw = screen.width_in_pixels as i32;
        let sh = screen.height_in_pixels as i32;
        if tr.dst_x as i32 <= 4
            && tr.dst_y as i32 <= 4
            && (geom.width as i32) >= sw - 4
            && (geom.height as i32) >= sh - 4
        {
            exclusive = true;
            windowed = true;
        }
    }

    let cmdline = pid.map(proc_cmdline_for_pid).unwrap_or_default();
    let is_game = super::is_game_process(&app_name, &cmdline, &title, exclusive, false);
    super::FullscreenState {
        exclusive,
        windowed,
        app_name,
        pid,
        is_game,
        xwayland: true,
        x11_window_id: Some(win),
    }
}

pub fn detect_fullscreen_state() -> super::FullscreenState {
    if let Some(raw) = hypr_ipc("j/activewindow") {
        let Ok(win) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return super::FullscreenState::default();
        };
        let title = win
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if matches!(
            title,
            crate::ui::WINDOW_TITLE | "Liebert Dock" | "Liebert All Apps" | crate::ui::SETTINGS_WINDOW_TITLE
        ) {
            return super::FullscreenState::default();
        }
        let fs_mode = win.get("fullscreen").and_then(|v| v.as_i64()).unwrap_or(0);
        // Hyprland fullscreen mode: 0 = none, 1 = maximize (windowed), 2/3 = true fullscreen.
        let exclusive = fs_mode >= 2;
        let windowed = fs_mode != 0;
        let app_name = win
            .get("class")
            .or_else(|| win.get("initialClass"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .trim()
            .to_owned();
        let pid = win
            .get("pid")
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok());
        let xwayland = win
            .get("xwayland")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let x11_window_id = if xwayland {
            find_x11_window_for_pid(pid, false)
        } else {
            None
        };
        let cmdline = pid.map(proc_cmdline_for_pid).unwrap_or_default();
        let is_game = super::is_game_process(&app_name, &cmdline, title, exclusive, false);
        return super::FullscreenState {
            exclusive,
            windowed,
            app_name,
            pid,
            is_game,
            xwayland,
            x11_window_id,
        };
    }
    if std::env::var_os("SWAYSOCK").is_some()
        && let Ok(out) = std::process::Command::new("swaymsg")
            .args(["-t", "get_tree"])
            .output()
        && out.status.success()
        && let Ok(tree) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
        && let Some(fs_state) = find_sway_focused_fullscreen(&tree)
    {
        return fs_state;
    }
    detect_x11_fullscreen_state()
}

fn find_sway_focused_fullscreen(node: &serde_json::Value) -> Option<super::FullscreenState> {
    if node.get("focused").and_then(|v| v.as_bool()) == Some(true) {
        let fs_mode = node
            .get("fullscreen_mode")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let exclusive = fs_mode != 0;
        let app_name = node
            .get("app_id")
            .and_then(|v| v.as_str())
            .or_else(|| {
                node.get("window_properties")
                    .and_then(|w| w.get("class"))
                    .and_then(|v| v.as_str())
            })
            .unwrap_or("")
            .trim()
            .to_owned();
        let title = node.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let pid = node
            .get("pid")
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok());
        let cmdline = pid.map(proc_cmdline_for_pid).unwrap_or_default();
        let is_game = super::is_game_process(&app_name, &cmdline, title, exclusive, false);
        return Some(super::FullscreenState {
            exclusive,
            windowed: exclusive,
            app_name,
            pid,
            is_game,
            xwayland: node.get("window").is_some(),
            x11_window_id: node.get("window").and_then(|v| v.as_u64()).map(|n| n as u32),
        });
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(arr) = node.get(key).and_then(|v| v.as_array()) {
            for child in arr {
                if let Some(found) = find_sway_focused_fullscreen(child) {
                    return Some(found);
                }
            }
        }
    }
    None
}

pub fn is_foreground_fullscreen() -> bool {
    detect_fullscreen_state().windowed
}

struct NotificationServer {
    next_id: AtomicU32,
    tx: mpsc::Sender<PlatformEvent>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
}

/// IDs allocated by the passive D-Bus monitor (no `Notify` reply to hand out a cookie).
static MONITOR_NEXT_ID: AtomicU32 = AtomicU32::new(1);

/// `org.freedesktop.Notifications.Notify` arguments in D-Bus wire order.
type NotifyArgs = (
    String,
    u32,
    String,
    String,
    String,
    Vec<String>,
    HashMap<String, OwnedVariant>,
    i32,
);

/// Extracts a compact 28x28 RGBA notification icon from D-Bus hints (`image-data`,
/// `icon_data`, `image-path`) or desktop/theme icon lookups (cached by app/icon key).
fn extract_linux_notification_icon<'a>(
    app_name: &str,
    app_icon: &str,
    hints: impl IntoIterator<Item = (&'a str, &'a OwnedVariant)>,
) -> Option<Vec<u8>> {
    let mut image_data: Option<&OwnedVariant> = None;
    let mut legacy_icon_data: Option<&OwnedVariant> = None;
    let mut image_path: Option<String> = None;
    let mut desktop_entry: Option<String> = None;

    for (k, v) in hints {
        match k {
            "image-data" => image_data = Some(v),
            "icon_data" => legacy_icon_data = Some(v),
            "image-path" => image_path = variant_to_str(v),
            "desktop-entry" => desktop_entry = variant_to_str(v),
            _ => {}
        }
    }

    if let Some(rgba) = image_data
        .or(legacy_icon_data)
        .and_then(decode_dbus_image_hint)
    {
        return Some(rgba);
    }

    if let Some(ref path) = image_path
        && let Some(rgba) = load_linux_icon_source(path)
    {
        return Some(rgba);
    }

    let trimmed_icon = app_icon.trim();
    if !trimmed_icon.is_empty()
        && (trimmed_icon.contains('/') || trimmed_icon.starts_with("file:"))
        && let Some(rgba) = load_linux_icon_source(trimmed_icon)
    {
        return Some(rgba);
    }

    let cache_key = format!(
        "{}|{}|{}",
        trimmed_icon.to_ascii_lowercase(),
        desktop_entry.as_deref().unwrap_or("").to_ascii_lowercase(),
        app_name.trim().to_ascii_lowercase()
    );
    type IconCacheEntry = (String, Option<Vec<u8>>);
    static ICON_CACHE: OnceLock<Mutex<Vec<IconCacheEntry>>> = OnceLock::new();
    let cache = ICON_CACHE.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(guard) = cache.lock()
        && let Some((_, cached)) = guard.iter().find(|(k, _)| k == &cache_key)
    {
        return cached.clone();
    }

    let mut candidates = Vec::new();
    if !trimmed_icon.is_empty() {
        candidates.push(trimmed_icon.to_owned());
    }
    if let Some(de) = desktop_entry.as_deref().filter(|s| !s.is_empty()) {
        candidates.push(de.to_owned());
        if let Some(icon_from_desktop) = lookup_desktop_icon_name(de) {
            candidates.push(icon_from_desktop);
        }
    }
    let app_lower = app_name.trim().to_ascii_lowercase().replace(' ', "-");
    if !app_lower.is_empty() {
        candidates.push(app_lower);
    }

    let mut found_rgba = None;
    for cand in candidates {
        if let Some(rgba) = find_theme_icon_rgba(&cand) {
            found_rgba = Some(rgba);
            break;
        }
    }

    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 32 {
            guard.remove(0);
        }
        guard.push((cache_key, found_rgba.clone()));
    }
    found_rgba
}

fn unwrap_variant_ref<'a>(mut v: &'a Variant<'a>) -> &'a Variant<'a> {
    while let Variant::Variant(inner) = v {
        v = inner;
    }
    v
}

fn variant_as_i32(v: &Variant<'_>) -> Option<i32> {
    match unwrap_variant_ref(v) {
        Variant::I32(n) => Some(*n),
        Variant::U32(n) => i32::try_from(*n).ok(),
        Variant::U8(n) => Some(i32::from(*n)),
        Variant::I16(n) => Some(i32::from(*n)),
        Variant::U16(n) => Some(i32::from(*n)),
        _ => None,
    }
}

fn decode_dbus_image_hint(v: &OwnedVariant) -> Option<Vec<u8>> {
    let Variant::Structure(s) = unwrap_variant_ref(v) else {
        return None;
    };
    let fields = s.fields();
    if fields.len() < 7 {
        return None;
    }
    let width = variant_as_i32(&fields[0])?;
    let height = variant_as_i32(&fields[1])?;
    let rowstride = variant_as_i32(&fields[2])?;
    let has_alpha = match unwrap_variant_ref(&fields[3]) {
        Variant::Bool(b) => *b,
        _ => return None,
    };
    let bps = variant_as_i32(&fields[4])?;
    let channels = variant_as_i32(&fields[5])?;
    let Variant::Array(arr) = unwrap_variant_ref(&fields[6]) else {
        return None;
    };
    if arr.len() > 8 * 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::with_capacity(arr.len());
    for elem in arr.iter() {
        let Variant::U8(b) = elem else {
            return None;
        };
        bytes.push(*b);
    }
    super::decode_raw_notification_image(width, height, rowstride, has_alpha, bps, channels, &bytes)
}

fn load_linux_icon_source(src: &str) -> Option<Vec<u8>> {
    let path = decode_file_uri(src)?;
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 2 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    super::decode_notification_icon_bytes(&bytes)
}

fn lookup_desktop_icon_name(desktop_id: &str) -> Option<String> {
    let file_name = if desktop_id.ends_with(".desktop") {
        desktop_id.to_owned()
    } else {
        format!("{desktop_id}.desktop")
    };
    let mut roots = vec![PathBuf::from("/usr/share/applications")];
    if let Ok(home) = std::env::var("HOME") {
        roots.push(PathBuf::from(home).join(".local/share/applications"));
    }
    for dir in roots {
        let path = dir.join(&file_name);
        if let Ok(raw) = std::fs::read_to_string(&path) {
            for line in raw.lines() {
                if let Some(val) = line.strip_prefix("Icon=") {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_owned());
                    }
                }
            }
        }
    }
    None
}

fn find_theme_icon_rgba(name: &str) -> Option<Vec<u8>> {
    let clean = name.trim();
    if clean.is_empty() {
        return None;
    }
    if clean.contains('/') || clean.starts_with("file:") {
        return load_linux_icon_source(clean);
    }
    let mut bases = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        bases.push(PathBuf::from(home).join(".local/share/icons/hicolor"));
    }
    bases.push(PathBuf::from("/usr/share/icons/hicolor"));

    let exts = ["png", "webp", "jpg", "jpeg"];
    let sizes = ["48x48", "64x64", "32x32", "128x128", "256x256"];
    for base in &bases {
        for sz in &sizes {
            for ext in &exts {
                let p = base.join(sz).join("apps").join(format!("{clean}.{ext}"));
                if p.is_file()
                    && let Ok(bytes) = std::fs::read(&p)
                    && let Some(rgba) = super::decode_notification_icon_bytes(&bytes)
                {
                    return Some(rgba);
                }
            }
        }
    }
    for ext in &exts {
        let p = PathBuf::from("/usr/share/pixmaps").join(format!("{clean}.{ext}"));
        if p.is_file()
            && let Ok(bytes) = std::fs::read(&p)
            && let Some(rgba) = super::decode_notification_icon_bytes(&bytes)
        {
            return Some(rgba);
        }
    }
    None
}

/// Decode a monitored D-Bus message into the same `PlatformEvent`s emitted by our server.
/// Used when another notification daemon owns `org.freedesktop.Notifications`.
fn decode_monitored_message(msg: &zbus::Message) -> Option<Vec<PlatformEvent>> {
    let header = msg.header();
    if header.interface().map(|v| v.as_str()) != Some("org.freedesktop.Notifications") {
        return None;
    }
    match header.member().map(|v| v.as_str()) {
        Some("Notify") => {
            let (app_name, replaces_id, icon, summary, body, _actions, hints, _expire): NotifyArgs =
                msg.body().deserialize().ok()?;
            let id = if replaces_id != 0 {
                replaces_id
            } else {
                MONITOR_NEXT_ID.fetch_add(1, Ordering::Relaxed)
            };
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let icon_rgba = extract_linux_notification_icon(
                &app_name,
                &icon,
                hints.iter().map(|(k, v)| (k.as_str(), v)),
            );
            Some(vec![PlatformEvent::Notification(
                sanitized_notification_item(
                    id.to_string(),
                    &app_name,
                    "Linux",
                    &summary,
                    &body,
                    icon_rgba,
                    timestamp,
                ),
            )])
        }
        Some("CloseNotification") => {
            let (id,): (u32,) = msg.body().deserialize().ok()?;
            Some(vec![PlatformEvent::Removed(id.to_string())])
        }
        _ => None,
    }
}

/// Passive fallback: become a D-Bus monitor and observe Notify calls sent to the incumbent
/// notification daemon. This is required on desktops where GNOME/KDE/quickshell/dunst already
/// owns `org.freedesktop.Notifications` and cannot be replaced.
fn monitor_notifications(
    tx: mpsc::Sender<PlatformEvent>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) -> Result<(), String> {
    zbus::block_on(async {
        let conn = Connection::session()
            .await
            .map_err(|e| format!("D-Bus session connection failed: {e}"))?;
        let rules = [
            MatchRule::try_from(
                "type='method_call',interface='org.freedesktop.Notifications',member='Notify'",
            )
            .map_err(|e| format!("Invalid Notify match rule: {e}"))?,
            MatchRule::try_from(
                "type='method_call',interface='org.freedesktop.Notifications',member='CloseNotification'",
            )
            .map_err(|e| format!("Invalid CloseNotification match rule: {e}"))?,
        ];
        let proxy = fdo::MonitoringProxy::new(&conn)
            .await
            .map_err(|e| format!("MonitoringProxy failed: {e}"))?;
        proxy
            .become_monitor(&rules, 0)
            .await
            .map_err(|e| format!("BecomeMonitor denied: {e}"))?;

        let mut stream = zbus::MessageStream::from(&conn);
        while let Some(Ok(msg)) = stream.next().await {
            if let Some(events) = decode_monitored_message(&msg) {
                for event in events {
                    let _ = tx.send(event);
                }
                on_wake();
            }
        }
        Ok(())
    })
}

#[interface(name = "org.freedesktop.Notifications")]
impl NotificationServer {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        _actions: Vec<&str>,
        hints: HashMap<&str, zbus::OwnedVariant>,
        _expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id != 0 {
            replaces_id
        } else {
            self.next_id.fetch_add(1, Ordering::Relaxed)
        };
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let icon_rgba =
            extract_linux_notification_icon(app_name, app_icon, hints.iter().map(|(&k, v)| (k, v)));

        let item = sanitized_notification_item(
            id.to_string(),
            app_name,
            "Linux",
            summary,
            body,
            icon_rgba,
            timestamp,
        );
        let _ = self.tx.send(PlatformEvent::Notification(item));
        (self.on_wake)();
        id
    }

    fn close_notification(&self, id: u32) {
        let _ = self.tx.send(PlatformEvent::Removed(id.to_string()));
        (self.on_wake)();
    }

    fn get_capabilities(&self) -> Vec<&'static str> {
        vec!["body", "persistence"]
    }

    fn get_server_information(&self) -> (&'static str, &'static str, &'static str, &'static str) {
        ("liebert-dynamic-island", "Liebert", "0.6.3", "1.2")
    }
}

pub fn run_notification_spike() -> Result<String, String> {
    zbus::block_on(async {
        let conn = Connection::session()
            .await
            .map_err(|e| format!("D-Bus session connection failed: {e}"))?;

        let proxy = zbus::fdo::DBusProxy::new(&conn)
            .await
            .map_err(|e| format!("DBusProxy failed: {e}"))?;
        let name: zbus::names::BusName<'_> = "org.freedesktop.Notifications"
            .try_into()
            .map_err(|e| format!("Invalid bus name: {e}"))?;
        let has_owner = proxy
            .name_has_owner(name.clone())
            .await
            .map_err(|e| format!("name_has_owner failed: {e}"))?;

        if has_owner {
            let owner = proxy
                .get_name_owner(name)
                .await
                .map(|owner| owner.as_str().to_owned())
                .unwrap_or_else(|_| "unknown".to_owned());
            Ok(format!(
                "D-Bus session OK; org.freedesktop.Notifications owned by {owner} — the listener will use passive monitor mode"
            ))
        } else {
            Ok("D-Bus session OK; org.freedesktop.Notifications is free to claim".to_owned())
        }
    })
}

pub fn spawn_listener(tx: mpsc::Sender<PlatformEvent>, on_wake: Arc<dyn Fn() + Send + Sync>) {
    std::thread::Builder::new()
        .name("linux-dbus-notifications".to_owned())
        .stack_size(128 * 1024)
        .spawn(move || {
            let server = NotificationServer {
                next_id: AtomicU32::new(1),
                tx: tx.clone(),
                on_wake: on_wake.clone(),
            };

            let direct_tx = tx.clone();
            let direct_on_wake = on_wake.clone();
            let res = zbus::block_on(async move {
                let _conn = connection::Builder::session()
                    .name("org.freedesktop.Notifications")
                    .serve_at("/org/freedesktop/Notifications", server)
                    .build()
                    .await?;

                let _ = direct_tx.send(PlatformEvent::Status(ListenerStatus::Listening));
                direct_on_wake();
                pending::<()>().await;
                Ok::<(), zbus::Error>(())
            });

            if let Err(err) = res {
                // Another daemon owns the well-known name. Fall back to passive monitoring so
                // notifications still reach the island without killing the user's daemon.
                match monitor_notifications(tx.clone(), on_wake.clone()) {
                    Ok(()) => {
                        let _ = tx.send(PlatformEvent::Status(ListenerStatus::Listening));
                        on_wake();
                    }
                    Err(monitor_err) => {
                        let _ = tx.send(PlatformEvent::Status(ListenerStatus::Error(format!(
                            "Notification listener unavailable (daemon: {err}; monitor: {monitor_err})"
                        ))));
                        on_wake();
                    }
                }
            }
        })
        .expect("spawn linux notification thread");
}

pub fn spawn_media_listener(
    tx: mpsc::Sender<PlatformEvent>,
    cmd_rx: mpsc::Receiver<MediaCommand>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::Builder::new()
        .name("linux-mpris-media".to_owned())
        .stack_size(192 * 1024)
        .spawn(move || {
            let mut sync_state: Option<MprisSyncState> = None;
            let mut cached_art: Option<ArtCacheState> = None;
            let mut active_bus: Option<String> = None;
            let mut active_track_id: Option<String> = None;
            let art_agent = crate::net::http_agent();
            let _ = zbus::block_on(async move {
                let conn = Connection::session().await?;
                let dbus = zbus::fdo::DBusProxy::new(&conn).await?;
                let mut props_proxies: HashMap<String, Proxy<'static>> = HashMap::new();
                let mut player_proxies: HashMap<String, Proxy<'static>> = HashMap::new();

                loop {
                    let mpris_names: Vec<String> = dbus
                        .list_names()
                        .await
                        .ok()
                        .map(|names| {
                            names
                                .into_iter()
                                .map(|n| n.to_string())
                                .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
                                .collect()
                        })
                        .unwrap_or_default();

                    props_proxies.retain(|bus, _| mpris_names.contains(bus));
                    player_proxies.retain(|bus, _| mpris_names.contains(bus));

                    for bus in &mpris_names {
                        if !props_proxies.contains_key(bus)
                            && let Ok(proxy) = zbus::proxy::Builder::<Proxy<'static>>::new(&conn)
                                .destination(bus.clone())
                                .path("/org/mpris/MediaPlayer2")
                                .interface("org.freedesktop.DBus.Properties")
                                .cache_properties(zbus::proxy::CacheProperties::No)
                                .build()
                                .await
                        {
                            props_proxies.insert(bus.clone(), proxy);
                        }
                    }

                    let chosen_bus =
                        pick_active_mpris_bus(&mpris_names, &props_proxies, active_bus.as_deref())
                            .await;
                    active_bus = chosen_bus.clone();

                    let sample = if let Some(ref bus) = chosen_bus
                        && let Some(props) = props_proxies.get(bus)
                    {
                        read_mpris_sample(props, art_agent, &mut cached_art).await
                    } else {
                        cached_art = None;
                        active_track_id = None;
                        None
                    };

                    let now = Instant::now();
                    let cur_pos_ms = sample.as_ref().map(|s| s.track.position_ms).unwrap_or(0);
                    let cur_rate = sample.as_ref().map(|s| s.rate).unwrap_or(1.0);
                    if let Some(ref s) = sample {
                        active_track_id = s.track_id.clone();
                    }

                    let poll_interval = match &sample {
                        Some(s) if s.track.is_playing => Duration::from_millis(350),
                        Some(_) => Duration::from_millis(800),
                        None => Duration::from_millis(1200),
                    };

                    let current_track = sample.as_ref().map(|s| s.track.clone());
                    if evaluate_mpris_sync(&mut sync_state, current_track.as_ref(), cur_rate, now) {
                        let _ = tx.send(PlatformEvent::Media(current_track));
                        on_wake();
                    }

                    match cmd_rx.recv_timeout(poll_interval) {
                        Ok(cmd) => {
                            if let Some(ref bus) = chosen_bus {
                                match cmd {
                                    MediaCommand::TogglePlayPause
                                    | MediaCommand::Next
                                    | MediaCommand::Previous => {
                                        if let Some(player) = get_or_build_player_proxy(
                                            &conn,
                                            &mut player_proxies,
                                            bus,
                                        )
                                        .await
                                        {
                                            let method = match cmd {
                                                MediaCommand::TogglePlayPause => "PlayPause",
                                                MediaCommand::Next => "Next",
                                                MediaCommand::Previous => "Previous",
                                                _ => unreachable!(),
                                            };
                                            let _: Result<(), _> = player.call(method, &()).await;
                                        }
                                    }
                                    MediaCommand::SetShuffle(shuffle) => {
                                        if let Some(props) = props_proxies.get(bus) {
                                            let _: Result<(), _> = props
                                                .call(
                                                    "Set",
                                                    &(
                                                        "org.mpris.MediaPlayer2.Player",
                                                        "Shuffle",
                                                        Variant::Bool(shuffle),
                                                    ),
                                                )
                                                .await;
                                        }
                                    }
                                    MediaCommand::SetRepeat(mode) => {
                                        if let Some(props) = props_proxies.get(bus) {
                                            let loop_str = match mode {
                                                RepeatMode::Off => "None",
                                                RepeatMode::All => "Playlist",
                                                RepeatMode::One => "Track",
                                            };
                                            let _: Result<(), _> = props
                                                .call(
                                                    "Set",
                                                    &(
                                                        "org.mpris.MediaPlayer2.Player",
                                                        "LoopStatus",
                                                        Variant::from(loop_str),
                                                    ),
                                                )
                                                .await;
                                        }
                                    }
                                    MediaCommand::SeekMs(target_ms) => {
                                        if let Some(player) = get_or_build_player_proxy(
                                            &conn,
                                            &mut player_proxies,
                                            bus,
                                        )
                                        .await
                                        {
                                            let target_us = (target_ms as i64).saturating_mul(1000);
                                            let set_pos_ok = if let Some(ref raw_id) =
                                                active_track_id
                                                && let Ok(obj_path) =
                                                    ObjectPath::try_from(raw_id.as_str())
                                            {
                                                player
                                                    .call::<_, _, ()>(
                                                        "SetPosition",
                                                        &(obj_path, target_us),
                                                    )
                                                    .await
                                                    .is_ok()
                                            } else {
                                                false
                                            };
                                            if !set_pos_ok {
                                                let live_pos_ms =
                                                    if let Some(props) = props_proxies.get(bus) {
                                                        read_live_position_us(props)
                                                            .await
                                                            .map(|us| (us / 1000).max(0) as u64)
                                                            .unwrap_or(cur_pos_ms)
                                                    } else {
                                                        cur_pos_ms
                                                    };
                                                let delta_us = (target_ms as i64
                                                    - live_pos_ms as i64)
                                                    .saturating_mul(1000);
                                                let _: Result<(), _> =
                                                    player.call("Seek", &(delta_us,)).await;
                                            }
                                        }
                                    }
                                }
                            }
                            sync_state = None;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                Ok::<(), zbus::Error>(())
            });
        })
        .expect("spawn linux media thread");
}

#[derive(Debug, Clone)]
struct MprisSyncState {
    title: String,
    artist: String,
    is_playing: bool,
    shuffle: bool,
    repeat: RepeatMode,
    duration_ms: u64,
    has_art: bool,
    position_ms: u64,
    updated_at: Instant,
    emitted_at: Instant,
    rate: f64,
    lag_count: u8,
}

fn evaluate_mpris_sync(
    prev: &mut Option<MprisSyncState>,
    current: Option<&MediaTrack>,
    rate: f64,
    now: Instant,
) -> bool {
    let Some(track) = current else {
        return prev.take().is_some();
    };
    let has_art = track.album_art.is_some();

    let Some(st) = prev.as_mut() else {
        *prev = Some(MprisSyncState {
            title: track.title.clone(),
            artist: track.artist.clone(),
            is_playing: track.is_playing,
            shuffle: track.shuffle,
            repeat: track.repeat,
            duration_ms: track.duration_ms,
            has_art,
            position_ms: track.position_ms,
            updated_at: track.updated_at,
            emitted_at: now,
            rate,
            lag_count: 0,
        });
        return true;
    };

    let meta_or_state_changed = st.title != track.title
        || st.artist != track.artist
        || st.is_playing != track.is_playing
        || st.shuffle != track.shuffle
        || st.repeat != track.repeat
        || (st.has_art != has_art && has_art)
        || (st.duration_ms == 0 && track.duration_ms > 0)
        || st.duration_ms.abs_diff(track.duration_ms) >= 1000;

    if meta_or_state_changed {
        *st = MprisSyncState {
            title: track.title.clone(),
            artist: track.artist.clone(),
            is_playing: track.is_playing,
            shuffle: track.shuffle,
            repeat: track.repeat,
            duration_ms: track.duration_ms,
            has_art,
            position_ms: track.position_ms,
            updated_at: track.updated_at,
            emitted_at: now,
            rate,
            lag_count: 0,
        };
        return true;
    }

    if !track.is_playing {
        if st.position_ms.abs_diff(track.position_ms) >= 40 {
            st.position_ms = track.position_ms;
            st.updated_at = track.updated_at;
            st.emitted_at = now;
            st.lag_count = 0;
            return true;
        }
        return false;
    }

    let elapsed_ms = now.saturating_duration_since(st.updated_at).as_millis() as f64;
    let expected_ms = st
        .position_ms
        .saturating_add((elapsed_ms * st.rate).round() as u64);
    let actual_ms = track.position_ms;
    let diff = actual_ms.abs_diff(expected_ms);

    let forward_seek = actual_ms > expected_ms.saturating_add(300);
    let rewind_or_restart = actual_ms.saturating_add(900) < expected_ms
        || actual_ms < st.position_ms.saturating_sub(250);
    let persistent_lag = if expected_ms.saturating_sub(actual_ms) >= 350 {
        st.lag_count = st.lag_count.saturating_add(1);
        st.lag_count >= 2
    } else {
        st.lag_count = 0;
        false
    };
    // Only snap forward on periodic lock; pulling backward on small jitter causes karaoke flicker.
    let periodic_lock = now.saturating_duration_since(st.emitted_at) >= Duration::from_millis(2500)
        && actual_ms >= expected_ms
        && diff >= 80;

    if forward_seek || rewind_or_restart || persistent_lag || periodic_lock {
        st.position_ms = actual_ms;
        st.updated_at = track.updated_at;
        st.emitted_at = now;
        st.rate = rate;
        st.lag_count = 0;
        return true;
    }
    false
}

async fn get_or_build_player_proxy<'a>(
    conn: &Connection,
    cache: &'a mut HashMap<String, Proxy<'static>>,
    bus: &str,
) -> Option<&'a Proxy<'static>> {
    if !cache.contains_key(bus)
        && let Ok(proxy) = zbus::proxy::Builder::<Proxy<'static>>::new(conn)
            .destination(bus.to_owned())
            .path("/org/mpris/MediaPlayer2")
            .interface("org.mpris.MediaPlayer2.Player")
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
    {
        cache.insert(bus.to_owned(), proxy);
    }
    cache.get(bus)
}

async fn pick_active_mpris_bus(
    names: &[String],
    props_proxies: &HashMap<String, Proxy<'static>>,
    last_bus: Option<&str>,
) -> Option<String> {
    if names.is_empty() {
        return None;
    }
    if names.len() == 1 {
        return Some(names[0].clone());
    }

    type PlayerScore = (u8, bool, bool, bool, bool);
    let mut best: Option<(PlayerScore, &String)> = None;
    for bus in names {
        let mut status_rank = 0u8;
        let mut has_title = false;
        if let Some(props) = props_proxies.get(bus)
            && let Ok(all) = props
                .call::<_, _, HashMap<String, OwnedVariant>>(
                    "GetAll",
                    &("org.mpris.MediaPlayer2.Player",),
                )
                .await
        {
            let status = all
                .get("PlaybackStatus")
                .and_then(|v| variant_to_str(v))
                .unwrap_or_default();
            status_rank = match status.as_str() {
                "Playing" => 2,
                "Paused" => 1,
                _ => 0,
            };
            if let Some(meta) = all.get("Metadata")
                && let Variant::Dict(dict) = &**meta
            {
                has_title = dict_str(dict, "xesam:title").is_some();
            }
        }
        let lower = bus.to_ascii_lowercase();
        let is_playerctld = lower == "org.mpris.mediaplayer2.playerctld";
        let non_browser = !lower.contains("chromium")
            && !lower.contains("chrome")
            && !lower.contains("firefox")
            && !lower.contains("plasma-browser-integration");
        let sticky = last_bus == Some(bus.as_str());
        let score = (
            if has_title { status_rank } else { 0 },
            has_title,
            non_browser,
            sticky,
            is_playerctld,
        );
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, bus));
        }
    }
    best.map(|(_, bus)| bus.clone())
}

struct ArtCacheState {
    key: (String, String),
    art_url: Option<String>,
    art: Option<Arc<AlbumArt>>,
    failures: u8,
    retry_at: Instant,
}

impl ArtCacheState {
    fn resolve(
        cache: &mut Option<Self>,
        key: &(String, String),
        art_url: Option<&str>,
        now: Instant,
    ) -> Option<Option<Arc<AlbumArt>>> {
        let state = cache.as_ref()?;
        if &state.key != key || state.art_url.as_deref() != art_url {
            return None;
        }
        if state.art.is_some() {
            return Some(state.art.clone());
        }
        if art_url.is_some() && state.failures < 3 && now >= state.retry_at {
            return None;
        }
        Some(None)
    }

    fn record(
        cache: &mut Option<Self>,
        key: (String, String),
        art_url: Option<String>,
        art: Option<Arc<AlbumArt>>,
        now: Instant,
    ) {
        let same_slot = cache
            .as_ref()
            .is_some_and(|s| s.key == key && s.art_url == art_url);
        let prev_failures = if same_slot {
            cache.as_ref().map(|s| s.failures).unwrap_or(0)
        } else {
            0
        };
        let failures = if art.is_some() || art_url.is_none() {
            0
        } else {
            prev_failures.saturating_add(1)
        };
        let wait_secs = if failures <= 1 { 2 } else { 4 };
        *cache = Some(Self {
            key,
            art_url,
            art,
            failures,
            retry_at: now + Duration::from_secs(wait_secs),
        });
    }
}

struct MprisSample {
    track: MediaTrack,
    track_id: Option<String>,
    rate: f64,
}

async fn read_live_position_us(props: &Proxy<'_>) -> Option<i64> {
    let val: OwnedVariant = props
        .call("Get", &("org.mpris.MediaPlayer2.Player", "Position"))
        .await
        .ok()?;
    variant_to_micros(&val)
}

async fn read_mpris_sample(
    props: &Proxy<'_>,
    art_agent: &ureq::Agent,
    cached_art: &mut Option<ArtCacheState>,
) -> Option<MprisSample> {
    let all: HashMap<String, OwnedVariant> = props
        .call("GetAll", &("org.mpris.MediaPlayer2.Player",))
        .await
        .ok()?;

    // MPRIS2 lets players omit or stale-cache `Position` inside `GetAll`; query explicitly and
    // stamp `sampled_at` immediately before any slow cover-art fetch.
    let live_pos_us = read_live_position_us(props).await;
    let mut sampled_at = Instant::now();
    let position_us = live_pos_us
        .or_else(|| all.get("Position").and_then(|v| variant_to_micros(v)))
        .unwrap_or(0);
    let mut position_ms = (position_us / 1000).max(0) as u64;

    let status = all
        .get("PlaybackStatus")
        .and_then(|v| variant_to_str(v))
        .unwrap_or_else(|| "Stopped".to_owned());
    let is_playing = status == "Playing";
    let rate = all
        .get("Rate")
        .and_then(|v| variant_to_f64(v))
        .filter(|r| *r > 0.05)
        .unwrap_or(1.0)
        .clamp(0.25, 4.0);
    let shuffle = all
        .get("Shuffle")
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false);
    let repeat = all
        .get("LoopStatus")
        .and_then(|v| variant_to_str(v))
        .map(|s| match s.as_str() {
            "Track" => RepeatMode::One,
            "Playlist" => RepeatMode::All,
            _ => RepeatMode::Off,
        })
        .unwrap_or(RepeatMode::Off);

    let meta_val = all.get("Metadata")?;
    let Variant::Dict(dict) = &**meta_val else {
        return None;
    };

    let (title, artist, duration_ms, track_id, art_url) = extract_metadata_fields(dict)?;

    let key = (title.clone(), artist.clone());
    let now_art = Instant::now();
    let album_art = if let Some(cached) =
        ArtCacheState::resolve(cached_art, &key, art_url.as_deref(), now_art)
    {
        cached
    } else {
        let fetch_started = Instant::now();
        let art = art_url
            .as_deref()
            .and_then(|url| load_art_from_url(art_agent, url));
        ArtCacheState::record(cached_art, key, art_url, art.clone(), Instant::now());
        // Re-sample Position if album art fetch spent network/disk time so timeline stays locked.
        if is_playing
            && fetch_started.elapsed() > Duration::from_millis(40)
            && let Some(fresh_us) = read_live_position_us(props).await
        {
            sampled_at = Instant::now();
            position_ms = (fresh_us / 1000).max(0) as u64;
        }
        art
    };

    Some(MprisSample {
        track: MediaTrack {
            title,
            artist,
            is_playing,
            position_ms,
            duration_ms,
            shuffle,
            repeat,
            album_art,
            updated_at: sampled_at,
        },
        track_id,
        rate,
    })
}

type ExtractedMeta = (String, String, u64, Option<String>, Option<String>);

fn extract_metadata_fields(dict: &Dict<'_, '_>) -> Option<ExtractedMeta> {
    let title = dict_str(dict, "xesam:title")
        .or_else(|| dict_str(dict, "xesam:url").and_then(|u| file_stem_from_uri(&u)))?;

    let mut artists = dict_string_list(dict, "xesam:artist");
    if artists.is_empty() {
        artists = dict_string_list(dict, "xesam:albumArtist");
    }
    if artists.is_empty()
        && let Some(creator) = dict_str(dict, "xesam:creator")
    {
        artists.push(creator);
    }
    let artist = artists.join(", ");

    let duration_ms = dict_micros(dict, "mpris:length")
        .map(|us| (us / 1000).max(0) as u64)
        .unwrap_or(0);
    let track_id = dict_str(dict, "mpris:trackid");
    let art_url = dict_str(dict, "mpris:artUrl")
        .or_else(|| dict_string_list(dict, "mpris:artUrl").into_iter().next());

    Some((title, artist, duration_ms, track_id, art_url))
}

fn unwrap_variant<'a>(mut v: &'a Variant<'a>) -> &'a Variant<'a> {
    while let Variant::Variant(inner) = v {
        v = inner;
    }
    v
}

fn variant_to_micros(v: &Variant<'_>) -> Option<i64> {
    match unwrap_variant(v) {
        Variant::I64(n) => Some(*n),
        Variant::U64(n) => i64::try_from(*n).ok(),
        Variant::I32(n) => Some(i64::from(*n)),
        Variant::U32(n) => Some(i64::from(*n)),
        Variant::F64(n) if n.is_finite() => Some(*n as i64),
        _ => None,
    }
}

fn variant_to_f64(v: &Variant<'_>) -> Option<f64> {
    match unwrap_variant(v) {
        Variant::F64(n) if n.is_finite() => Some(*n),
        Variant::I64(n) => Some(*n as f64),
        Variant::U64(n) => Some(*n as f64),
        Variant::I32(n) => Some(f64::from(*n)),
        Variant::U32(n) => Some(f64::from(*n)),
        _ => None,
    }
}

fn variant_to_str(v: &Variant<'_>) -> Option<String> {
    match unwrap_variant(v) {
        Variant::Str(s) => {
            let trimmed = s.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        Variant::ObjectPath(p) => {
            let trimmed = p.as_str().trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        _ => None,
    }
}

fn variant_to_string_list(v: &Variant<'_>) -> Vec<String> {
    match unwrap_variant(v) {
        Variant::Str(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                vec![trimmed.to_owned()]
            }
        }
        Variant::Array(arr) => arr.inner().iter().filter_map(variant_to_str).collect(),
        _ => Vec::new(),
    }
}

fn dict_str(dict: &Dict<'_, '_>, key: &str) -> Option<String> {
    dict.get::<&str, Variant>(&key)
        .ok()
        .flatten()
        .and_then(|v| variant_to_str(&v))
}

fn dict_string_list(dict: &Dict<'_, '_>, key: &str) -> Vec<String> {
    dict.get::<&str, Variant>(&key)
        .ok()
        .flatten()
        .map(|v| variant_to_string_list(&v))
        .unwrap_or_default()
}

fn dict_micros(dict: &Dict<'_, '_>, key: &str) -> Option<i64> {
    dict.get::<&str, Variant>(&key)
        .ok()
        .flatten()
        .and_then(|v| variant_to_micros(&v))
}

fn decode_percent_bytes(raw: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(raw.len());
    let src = raw.as_bytes();
    let mut i = 0;
    while i < src.len() {
        if src[i] == b'%'
            && i + 2 < src.len()
            && let Ok(hex) = std::str::from_utf8(&src[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex, 16)
        {
            bytes.push(val);
            i += 3;
            continue;
        }
        bytes.push(src[i]);
        i += 1;
    }
    bytes
}

fn decode_file_uri(uri: &str) -> Option<String> {
    let trimmed = uri.trim();
    let raw = if let Some(rest) = trimmed.strip_prefix("file://localhost/") {
        format!("/{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        rest.to_owned()
    } else if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        return None;
    };
    let bytes = decode_percent_bytes(&raw);
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn file_stem_from_uri(uri: &str) -> Option<String> {
    let decoded = decode_file_uri(uri)?;
    let stem = Path::new(&decoded).file_stem()?.to_str()?.trim();
    (!stem.is_empty()).then(|| stem.to_owned())
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    const MAX_B64_BYTES: usize = 6 * 1024 * 1024;
    if input.len() > MAX_B64_BYTES {
        return None;
    }
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            if out.len() > 4 * 1024 * 1024 {
                return None;
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

fn decode_data_image_uri(uri: &str) -> Option<Vec<u8>> {
    let rest = uri.trim().strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    if !meta.to_ascii_lowercase().starts_with("image/") {
        return None;
    }
    if meta.to_ascii_lowercase().contains(";base64") {
        decode_base64(payload)
    } else {
        let bytes = decode_percent_bytes(payload);
        (!bytes.is_empty() && bytes.len() <= 4 * 1024 * 1024).then_some(bytes)
    }
}

fn art_http_candidates(url: &str) -> Vec<String> {
    let trimmed = url.trim();
    let mut out = vec![trimmed.to_owned()];
    for prefix in [
        "https://open.spotify.com/image/",
        "http://open.spotify.com/image/",
    ] {
        if let Some(id) = trimmed.strip_prefix(prefix)
            && !id.is_empty()
        {
            out.push(format!("https://i.scdn.co/image/{id}"));
        }
    }
    out
}

fn read_local_art_file(path: &str) -> Option<Vec<u8>> {
    if let Ok(bytes) = std::fs::read(path) {
        return Some(bytes);
    }
    if let Some((clean, _)) = path.split_once(['?', '#'])
        && let Ok(bytes) = std::fs::read(clean)
    {
        return Some(bytes);
    }
    None
}

fn load_art_from_url(agent: &ureq::Agent, url: &str) -> Option<Arc<AlbumArt>> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(bytes) = decode_data_image_uri(trimmed) {
        return decode_album_art(&bytes);
    }
    if let Some(path) = decode_file_uri(trimmed) {
        let bytes = read_local_art_file(&path)?;
        return decode_album_art(&bytes);
    }
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        for candidate in art_http_candidates(trimmed) {
            if let Ok(mut resp) = agent
                .get(&candidate)
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (X11; Linux x86_64) LiebertDynamicIsland/0.4.7",
                )
                .header(
                    "Accept",
                    "image/webp,image/png,image/jpeg,image/*,*/*;q=0.8",
                )
                .call()
                && let Ok(bytes) = resp
                    .body_mut()
                    .with_config()
                    .limit(4 * 1024 * 1024)
                    .read_to_vec()
                && let Some(art) = decode_album_art(&bytes)
            {
                return Some(art);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitored_notify_message_decodes_into_notification() {
        let body: NotifyArgs = (
            "WhatsApp Web".to_owned(),
            0,
            String::new(),
            "<b>Title</b> &amp; Alert".to_owned(),
            "<a href=\"https://web.whatsapp.com\">Link</a><br>Hello".to_owned(),
            Vec::new(),
            HashMap::new(),
            -1,
        );
        let msg = zbus::Message::method_call("/", "Notify")
            .interface("org.freedesktop.Notifications")
            .build(&body)
            .expect("monitored Notify message");
        let events = decode_monitored_message(&msg).expect("decoded events");
        match events.as_slice() {
            [PlatformEvent::Notification(item)] => {
                assert_eq!(item.app_name, "WhatsApp Web");
                assert_eq!(item.title, "Title & Alert");
                assert_eq!(item.body, "Link Hello");
                assert!(item.id.parse::<u32>().is_ok());
            }
            other => panic!("unexpected events: {other:?}"),
        }
    }

    #[test]
    fn detect_overlay_hover_fast_paths_avoid_false_collapse() {
        let busy = detect_overlay_hover(HoverPollInput {
            window_title: "Nonexistent",
            ctx_hovered: false,
            pointer_busy: true,
            currently_hovered: true,
            visible: true,
            animating: false,
            top_offset_px: 0.0,
            trigger_width_px: 180.0,
            pixels_per_point: 1.0,
        });
        assert!(busy);

        let ctx_hit = detect_overlay_hover(HoverPollInput {
            window_title: "Nonexistent",
            ctx_hovered: true,
            pointer_busy: false,
            currently_hovered: false,
            visible: true,
            animating: false,
            top_offset_px: 0.0,
            trigger_width_px: 180.0,
            pixels_per_point: 1.0,
        });
        assert!(ctx_hit);
    }

    #[test]
    fn mpris_metadata_extracts_unsigned_length_and_single_string_artist() {
        use zbus::{Signature, zvariant::Type};

        let mut dict = Dict::new(String::SIGNATURE, &Signature::Variant);
        dict.add("xesam:title", Variant::new("Idol")).unwrap();
        // Several Linux players send a single string instead of a string array.
        dict.add("xesam:artist", Variant::new("YOASOBI")).unwrap();
        // Players such as Chromium/mpDris2 send mpris:length as uint64 (`t`).
        dict.add("mpris:length", Variant::new(213_000_000u64))
            .unwrap();

        let (title, artist, duration_ms, _, _) =
            extract_metadata_fields(&dict).expect("metadata extracted");
        assert_eq!(title, "Idol");
        assert_eq!(artist, "YOASOBI");
        assert_eq!(duration_ms, 213_000);
    }

    #[test]
    fn mpris_sync_tracker_detects_seeks_and_ignores_coarse_jitter() {
        let t0 = Instant::now();
        let make = |pos_ms: u64, playing: bool, at: Instant| MediaTrack {
            title: "Song".to_owned(),
            artist: "Artist".to_owned(),
            is_playing: playing,
            position_ms: pos_ms,
            duration_ms: 200_000,
            shuffle: false,
            repeat: RepeatMode::Off,
            album_art: None,
            updated_at: at,
        };

        let mut state = None;
        let first = make(10_000, true, t0);
        assert!(evaluate_mpris_sync(&mut state, Some(&first), 1.0, t0));

        // 400 ms later with player ticking steadily: within deadband, do not reset UI smooth clock.
        let t1 = t0 + Duration::from_millis(400);
        let steady = make(10_380, true, t1);
        assert!(!evaluate_mpris_sync(&mut state, Some(&steady), 1.0, t1));

        // Explicit forward seek > 300 ms ahead emits immediately.
        let t2 = t0 + Duration::from_millis(800);
        let seek_fwd = make(25_000, true, t2);
        assert!(evaluate_mpris_sync(&mut state, Some(&seek_fwd), 1.0, t2));

        // Explicit backward seek / loop restart emits immediately.
        let t3 = t0 + Duration::from_millis(1200);
        let seek_back = make(12_000, true, t3);
        assert!(evaluate_mpris_sync(&mut state, Some(&seek_back), 1.0, t3));
    }

    #[test]
    fn file_uri_decoding_handles_percent_encoding() {
        assert_eq!(
            decode_file_uri("file:///home/user/My%20Music/cover%231.jpg").as_deref(),
            Some("/home/user/My Music/cover#1.jpg")
        );
        assert_eq!(
            decode_file_uri("file://localhost/tmp/Album%20Art.png").as_deref(),
            Some("/tmp/Album Art.png")
        );
        assert_eq!(
            decode_file_uri("/var/tmp/raw_cover.jpg").as_deref(),
            Some("/var/tmp/raw_cover.jpg")
        );
        assert_eq!(
            file_stem_from_uri("file:///tmp/Track%2001.flac").as_deref(),
            Some("Track 01")
        );
    }

    #[test]
    fn data_image_base64_and_spotify_art_cache_work() {
        // Minimal valid 1x1 red PNG encoded as base64 data URI (Chromium/Firefox MPRIS artUrl).
        let png_bytes: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99,
            0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        let b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==";
        assert_eq!(decode_base64(b64).as_deref(), Some(png_bytes));
        let agent = crate::net::http_agent();
        let art = load_art_from_url(agent, &format!("data:image/png;base64,{b64}"))
            .expect("decode data:image PNG");
        assert_eq!(art.width, 128);
        assert_eq!(art.height, 128);
        assert_eq!(art.rgba.len(), 128 * 128 * 4);

        let cands = art_http_candidates("https://open.spotify.com/image/ab67616d00001e02");
        assert_eq!(
            cands,
            vec![
                "https://open.spotify.com/image/ab67616d00001e02".to_owned(),
                "https://i.scdn.co/image/ab67616d00001e02".to_owned(),
            ]
        );

        let t0 = Instant::now();
        let key = ("Artist".to_owned(), "Track".to_owned());
        let mut cache = None;
        // Delayed artUrl arrival on poll 2 invalidates the initial `None` slot cleanly.
        ArtCacheState::record(&mut cache, key.clone(), None, None, t0);
        assert!(
            ArtCacheState::resolve(&mut cache, &key, Some("https://i.scdn.co/a"), t0).is_none()
        );
        ArtCacheState::record(
            &mut cache,
            key.clone(),
            Some("https://i.scdn.co/a".to_owned()),
            Some(art),
            t0,
        );
        assert!(
            ArtCacheState::resolve(&mut cache, &key, Some("https://i.scdn.co/a"), t0)
                .flatten()
                .is_some()
        );
    }
}
