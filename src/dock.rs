use std::path::Path;
use std::process::Command;

use crate::config::DockPinnedApp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockAppEntry {
    pub name: String,
    pub exec: String,
    pub icon_name: String,
    pub wm_class: String,
    pub category: String,
}

pub fn app_search_matches(app: &DockAppEntry, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || [
            app.name.as_str(),
            app.category.as_str(),
            app.wm_class.as_str(),
            app.exec.as_str(),
        ]
        .into_iter()
        .any(|field| field.to_lowercase().contains(&query))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockTrayItem {
    pub id: String,
    pub label: String,
    pub status: String,
}

pub fn current_os_username() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "User".to_owned())
}

pub fn list_dock_tray_items() -> Vec<DockTrayItem> {
    let snap = crate::controls::read_shared_snapshot();
    let mut items = Vec::with_capacity(4);
    items.push(DockTrayItem {
        id: "wifi".to_owned(),
        label: if snap.wifi_enabled {
            snap.wifi_active_ssid
                .clone()
                .unwrap_or_else(|| "Wi-Fi On".to_owned())
        } else {
            "Wi-Fi Off".to_owned()
        },
        status: if snap.wifi_enabled { "on" } else { "off" }.to_owned(),
    });
    items.push(DockTrayItem {
        id: "bt".to_owned(),
        label: if snap.bt_enabled {
            snap.bt_active_device
                .clone()
                .unwrap_or_else(|| "Bluetooth On".to_owned())
        } else {
            "Bluetooth Off".to_owned()
        },
        status: if snap.bt_enabled { "on" } else { "off" }.to_owned(),
    });
    items.push(DockTrayItem {
        id: "vol".to_owned(),
        label: if snap.muted {
            "Audio Muted".to_owned()
        } else {
            format!("Volume {}%", snap.volume_pct)
        },
        status: if snap.muted { "off" } else { "on" }.to_owned(),
    });
    items
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockRunningApp {
    pub id: String,
    pub title: String,
    pub app_name: String,
    pub wm_class: String,
    pub exec: String,
    pub pid: u32,
    pub focused: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Shutdown,
    Restart,
    Sleep,
    Logout,
    Lock,
    OsSettings,
    DeviceManager,
    TaskManager,
    FileExplorer,
    CommandPrompt,
    PowerShell,
}

impl PowerAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Shutdown => "Shutdown",
            Self::Restart => "Restart",
            Self::Sleep => "Sleep",
            Self::Logout => "Logout",
            Self::Lock => "Lock",
            Self::OsSettings => {
                if cfg!(windows) {
                    "Windows Settings"
                } else {
                    "System Settings"
                }
            }
            Self::DeviceManager => "Device Manager",
            Self::TaskManager => "Task Manager",
            Self::FileExplorer => {
                if cfg!(windows) {
                    "Windows Explorer"
                } else {
                    "File Manager"
                }
            }
            Self::CommandPrompt => {
                if cfg!(windows) {
                    "Command Prompt"
                } else {
                    "Terminal"
                }
            }
            Self::PowerShell => "PowerShell",
        }
    }

    pub fn requires_confirm(self) -> bool {
        matches!(
            self,
            Self::Shutdown | Self::Restart | Self::Sleep | Self::Logout
        )
    }
}

pub fn matches_pinned(pinned: &DockPinnedApp, running: &DockRunningApp) -> bool {
    let p_cls = pinned.wm_class.trim().to_ascii_lowercase();
    let p_name = pinned.name.trim().to_ascii_lowercase();
    let r_cls = running.wm_class.trim().to_ascii_lowercase();
    let r_app = running.app_name.trim().to_ascii_lowercase();

    if !p_cls.is_empty() && !r_cls.is_empty() && (r_cls == p_cls || r_cls.contains(&p_cls)) {
        return true;
    }
    if !p_name.is_empty() && !r_app.is_empty() && (r_app == p_name || r_cls == p_name) {
        return true;
    }
    let p_bin = pinned
        .exec
        .split_whitespace()
        .next()
        .and_then(|s| Path::new(s).file_stem()?.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let r_bin = Path::new(&running.exec)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    !p_bin.is_empty() && !r_bin.is_empty() && p_bin == r_bin
}

/// Discovers installed desktop applications for the All Apps launcher.
pub fn discover_installed_apps() -> Vec<DockAppEntry> {
    #[cfg(target_os = "linux")]
    {
        discover_linux_apps()
    }
    #[cfg(windows)]
    {
        discover_windows_apps()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Vec::new()
    }
}

/// Discovers pinned applications from the Windows Taskbar (`User Pinned\TaskBar`).
pub fn discover_windows_taskbar_pinned_apps() -> Vec<DockPinnedApp> {
    #[cfg(windows)]
    {
        let Some(appdata) = std::env::var_os("APPDATA") else {
            return Vec::new();
        };
        let dir = std::path::PathBuf::from(appdata)
            .join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            {
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let lower = stem.to_ascii_lowercase();
                if lower.contains("liebert dynamic island") {
                    continue;
                }
                let full = path.to_string_lossy().into_owned();
                out.push(DockPinnedApp {
                    name: stem.to_owned(),
                    exec: full.clone(),
                    icon_name: full,
                    wm_class: lower,
                });
            }
        }
        out.sort_by_key(|a| a.name.to_ascii_lowercase());
        out
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Queries currently open top-level application windows for the Dock.
pub fn list_running_apps() -> Vec<DockRunningApp> {
    #[cfg(target_os = "linux")]
    {
        list_linux_running_apps()
    }
    #[cfg(windows)]
    {
        list_windows_running_apps()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Vec::new()
    }
}

/// Focuses/raises an active window identified by `DockRunningApp::id`.
pub fn focus_running_app(id: &str) {
    #[cfg(target_os = "linux")]
    {
        focus_linux_running_app(id);
    }
    #[cfg(windows)]
    {
        focus_windows_running_app(id);
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = id;
}

/// Requests a graceful window close (`WM_CLOSE` / `_NET_CLOSE_WINDOW` / Hyprland `closewindow`).
pub fn close_running_app(id: &str) {
    #[cfg(target_os = "linux")]
    {
        close_linux_running_app(id);
    }
    #[cfg(windows)]
    {
        close_windows_running_app(id);
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = id;
}

/// Force-terminates the application process (`SIGKILL` / `TerminateProcess`).
pub fn force_close_running_app(pid: u32, id: &str) {
    if pid == 0 || pid == std::process::id() {
        close_running_app(id);
        return;
    }
    #[cfg(target_os = "linux")]
    {
        let _ = id;
        unsafe {
            libc::kill(pid as i32, libc::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        let _ = id;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
        if let Ok(handle) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            let _ = unsafe { TerminateProcess(handle, 1) };
            let _ = unsafe { CloseHandle(handle) };
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = (pid, id);
}

/// Loads a `32x32` RGBA8 application icon for a dock tile or All Apps entry.
pub fn load_app_icon_rgba(
    icon_name: &str,
    exec: &str,
    wm_class: &str,
    app_name: &str,
) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(target_os = "linux")]
    {
        load_linux_icon_rgba(icon_name, exec, wm_class, app_name)
    }
    #[cfg(windows)]
    {
        load_windows_icon_rgba(icon_name, exec, wm_class, app_name)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (icon_name, exec, wm_class, app_name);
        None
    }
}

/// Captures a compact live thumbnail (`160x96` RGBA8) for a running window when supported.
pub fn capture_window_preview_rgba(id: &str) -> Option<(u32, u32, Vec<u8>)> {
    #[cfg(windows)]
    {
        capture_windows_preview_rgba(id)
    }
    #[cfg(target_os = "linux")]
    {
        capture_linux_preview_rgba(id)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = id;
        None
    }
}

/// Launches an application command or shortcut path detached from the overlay process.
pub fn launch_app(exec: &str) {
    let trimmed = exec.trim();
    if trimmed.is_empty() {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        use std::process::Stdio;
        let parts = split_exec_args(trimmed);
        let Some((prog, args)) = parts.split_first() else {
            return;
        };
        let mut cmd = Command::new(prog);
        cmd.args(args)
            .env_remove("APPIMAGE")
            .env_remove("APPDIR")
            .env_remove("ARGV0")
            .env_remove("OWD")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        unsafe {
            cmd.pre_exec(|| {
                let _ = libc::setsid();
                Ok(())
            });
        }
        let _ = cmd.spawn();
    }
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, PCWSTR, w};
        let (prog, args_str) = split_windows_exec(trimmed);
        if prog.is_empty() {
            return;
        }
        let target = HSTRING::from(prog.as_str());
        let args_h = HSTRING::from(args_str.as_str());
        let args_ptr = if args_str.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(args_h.as_ptr())
        };
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &target,
                args_ptr,
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = trimmed;
}

/// Requests an elevated launch using the platform's standard consent prompt.
pub fn launch_app_as_admin(exec: &str) {
    let trimmed = exec.trim();
    if trimmed.is_empty() {
        return;
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::Stdio;
        let parts = split_exec_args(trimmed);
        let Some((prog, args)) = parts.split_first() else {
            return;
        };
        let _ = Command::new("pkexec")
            .arg(prog)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{HSTRING, PCWSTR, w};
        let (prog, args_str) = split_windows_exec(trimmed);
        if prog.is_empty() {
            return;
        }
        let target = HSTRING::from(prog);
        let args = HSTRING::from(args_str);
        let args_ptr = if args.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(args.as_ptr())
        };
        unsafe {
            ShellExecuteW(
                None,
                w!("runas"),
                &target,
                args_ptr,
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = trimmed;
}

/// Asks the window manager or desktop shell to reveal/toggle the desktop.
pub fn show_desktop() {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
            VK_LWIN,
        };
        let key_d = VIRTUAL_KEY(0x44);
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: key_d,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: key_d,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_LWIN,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
        ];
        unsafe {
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
    #[cfg(target_os = "linux")]
    {
        if show_desktop_x11() || show_desktop_kde() {
            return;
        }
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            let _ = Command::new("wtype")
                .args(["-M", "logo", "-P", "d", "-p", "d", "-m", "logo"])
                .spawn();
        }
    }
}

#[cfg(target_os = "linux")]
fn show_desktop_x11() -> bool {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{
        AtomEnum, CLIENT_MESSAGE_EVENT, ClientMessageData, ClientMessageEvent, ConnectionExt as _,
        EventMask,
    };
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return false;
    };
    let Some(screen) = conn.setup().roots.get(screen_num) else {
        return false;
    };
    let Ok(cookie) = conn.intern_atom(false, b"_NET_SHOWING_DESKTOP") else {
        return false;
    };
    let Ok(atom) = cookie.reply() else {
        return false;
    };
    let currently_showing = conn
        .get_property(false, screen.root, atom.atom, AtomEnum::CARDINAL, 0, 1)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|p| p.value32().and_then(|mut it| it.next()))
        .unwrap_or(0);
    let next_val = if currently_showing == 0 { 1 } else { 0 };
    let event = ClientMessageEvent {
        response_type: CLIENT_MESSAGE_EVENT,
        format: 32,
        sequence: 0,
        window: screen.root,
        type_: atom.atom,
        data: ClientMessageData::from([next_val, 0, 0, 0, 0]),
    };
    conn.send_event(
        false,
        screen.root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    )
    .is_ok()
        && conn.flush().is_ok()
}

#[cfg(target_os = "linux")]
fn show_desktop_kde() -> bool {
    for program in ["qdbus6", "qdbus"] {
        if Command::new(program)
            .args([
                "org.kde.KWin",
                "/KWin",
                "org.kde.KWin.showDesktop",
                "true",
            ])
            .status()
            .is_ok_and(|status| status.success())
        {
            return true;
        }
    }
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.kde.KWin",
            "--object-path",
            "/KWin",
            "--method",
            "org.kde.KWin.showDesktop",
            "true",
        ])
        .status()
        .is_ok_and(|status| status.success())
}

pub fn open_task_manager() {
    #[cfg(windows)]
    {
        launch_app("taskmgr.exe");
    }
    #[cfg(target_os = "linux")]
    {
        for candidate in [
            "plasma-systemmonitor",
            "gnome-system-monitor",
            "missioncenter",
            "resources",
            "xfce4-taskmanager",
            "lxtask",
            "mate-system-monitor",
        ] {
            if Command::new(candidate)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_ok()
            {
                return;
            }
        }
    }
}

/// Opens the parent folder of an application executable in the OS file manager.
pub fn open_app_location(exec: &str) {
    let trimmed = exec.trim();
    if trimmed.is_empty() {
        return;
    }
    #[cfg(windows)]
    {
        let (prog, _) = split_windows_exec(trimmed);
        if prog.is_empty() {
            return;
        }
        let path = std::path::Path::new(&prog);
        if path.exists() {
            let _ = Command::new("explorer.exe")
                .arg(format!("/select,{}", path.display()))
                .spawn();
        } else if let Some(parent) = path.parent() {
            let _ = Command::new("explorer.exe").arg(parent).spawn();
        }
    }
    #[cfg(target_os = "linux")]
    {
        let parts = split_exec_args(trimmed);
        let Some(prog) = parts.first() else {
            return;
        };
        let resolved = if std::path::Path::new(prog).is_absolute() {
            Some(std::path::PathBuf::from(prog))
        } else {
            std::env::var_os("PATH").and_then(|paths| {
                std::env::split_paths(&paths)
                    .map(|dir| dir.join(prog))
                    .find(|p| p.is_file())
            })
        };
        if let Some(dir) = resolved.and_then(|p| p.parent().map(std::path::Path::to_path_buf)) {
            let _ = Command::new("xdg-open").arg(dir).spawn();
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = trimmed;
}

/// Detects a standalone tap (press + release within 450ms, no other key pressed) of the
/// Windows / Super key so the Dock & All Apps search can open automatically.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub fn poll_super_key_tap() -> bool {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    #[derive(Default)]
    struct SuperTapState {
        down_since: Option<Instant>,
        chord_used: bool,
        last_poll: Option<Instant>,
    }

    static STATE: OnceLock<Mutex<SuperTapState>> = OnceLock::new();
    let mutex = STATE.get_or_init(|| Mutex::new(SuperTapState::default()));
    let Ok(mut st) = mutex.lock() else {
        return false;
    };
    let now = Instant::now();
    if st
        .last_poll
        .is_some_and(|t| now.duration_since(t) < Duration::from_millis(24))
    {
        return false;
    }
    st.last_poll = Some(now);

    let (super_down, other_down) = platform_super_key_state();
    if super_down {
        if st.down_since.is_none() {
            st.down_since = Some(now);
            st.chord_used = other_down;
        } else if other_down {
            st.chord_used = true;
        }
        false
    } else if let Some(since) = st.down_since.take() {
        let was_chord = st.chord_used;
        st.chord_used = false;
        !was_chord && now.duration_since(since) <= Duration::from_millis(450)
    } else {
        false
    }
}

#[cfg(windows)]
fn platform_super_key_state() -> (bool, bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LWIN, VK_RWIN};
    let is_down = |vk: i32| unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };
    let lwin = is_down(VK_LWIN.0 as i32);
    let rwin = is_down(VK_RWIN.0 as i32);
    let super_down = lwin || rwin;
    if !super_down {
        return (false, false);
    }
    let mut other = false;
    for vk in 0x08i32..=0xFEi32 {
        if vk == VK_LWIN.0 as i32 || vk == VK_RWIN.0 as i32 {
            continue;
        }
        if is_down(vk) {
            other = true;
            break;
        }
    }
    (true, other)
}

#[cfg(target_os = "linux")]
fn platform_super_key_state() -> (bool, bool) {
    use std::sync::{Mutex, OnceLock};
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::ConnectionExt as _;

    struct X11KeymapCtx {
        conn: x11rb::rust_connection::RustConnection,
        super_keycodes: Vec<u8>,
    }

    static X11_CTX: OnceLock<Mutex<Option<X11KeymapCtx>>> = OnceLock::new();
    let lock = X11_CTX.get_or_init(|| {
        let ctx = (|| {
            let (conn, _) = x11rb::connect(None).ok()?;
            let setup = conn.setup();
            let min_kc = setup.min_keycode;
            let count = setup.max_keycode.saturating_sub(min_kc).saturating_add(1);
            let map = conn.get_keyboard_mapping(min_kc, count).ok()?.reply().ok()?;
            let syms_per = map.keysyms_per_keycode.max(1) as usize;
            let mut super_keycodes = Vec::new();
            for offset in 0..count as usize {
                let start = offset * syms_per;
                let end = (start + syms_per).min(map.keysyms.len());
                if map.keysyms[start..end]
                    .iter()
                    .any(|&sym| sym == 0xFFEB || sym == 0xFFEC)
                {
                    super_keycodes.push(min_kc.saturating_add(offset as u8));
                }
            }
            if super_keycodes.is_empty() {
                return None;
            }
            Some(X11KeymapCtx {
                conn,
                super_keycodes,
            })
        })();
        Mutex::new(ctx)
    });
    let Ok(guard) = lock.lock() else {
        return (false, false);
    };
    let Some(ctx) = guard.as_ref() else {
        return (false, false);
    };
    let Ok(cookie) = ctx.conn.query_keymap() else {
        return (false, false);
    };
    let Ok(reply) = cookie.reply() else {
        return (false, false);
    };
    let mut super_down = false;
    let mut other_down = false;
    for (byte_idx, &byte) in reply.keys.iter().enumerate() {
        if byte == 0 {
            continue;
        }
        for bit in 0..8 {
            if (byte & (1 << bit)) != 0 {
                let kc = (byte_idx * 8 + bit) as u8;
                if ctx.super_keycodes.contains(&kc) {
                    super_down = true;
                } else if kc >= 8 {
                    other_down = true;
                }
            }
        }
    }
    (super_down, other_down)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn platform_super_key_state() -> (bool, bool) {
    (false, false)
}

/// Executes OS power & system actions on Windows and Linux.
pub fn execute_power_action(action: PowerAction) {
    #[cfg(target_os = "linux")]
    {
        match action {
            PowerAction::Shutdown | PowerAction::Restart | PowerAction::Sleep => {
                let arg = match action {
                    PowerAction::Shutdown => "poweroff",
                    PowerAction::Restart => "reboot",
                    PowerAction::Sleep => "suspend",
                    _ => unreachable!(),
                };
                if Command::new("systemctl").arg(arg).spawn().is_err() {
                    let _ = Command::new("loginctl").arg(arg).spawn();
                }
            }
            PowerAction::Logout => {
                if let Ok(user) = std::env::var("USER") {
                    let _ = Command::new("loginctl").args(["terminate-user", &user]).spawn();
                } else {
                    let _ = Command::new("gnome-session-quit").args(["--logout", "--no-prompt"]).spawn();
                }
            }
            PowerAction::Lock => {
                if Command::new("loginctl").arg("lock-session").spawn().is_err() {
                    let _ = Command::new("xdg-screensaver").arg("lock").spawn();
                }
            }
            PowerAction::OsSettings => {
                for cmd in ["gnome-control-center", "systemsettings", "xfce4-settings-manager"] {
                    if Command::new(cmd).spawn().is_ok() {
                        break;
                    }
                }
            }
            PowerAction::DeviceManager => {
                for cmd in ["hardinfo2", "hardinfo", "kinfocenter", "gnome-control-center"] {
                    if Command::new(cmd).spawn().is_ok() {
                        break;
                    }
                }
            }
            PowerAction::TaskManager => open_task_manager(),
            PowerAction::FileExplorer => {
                let home = std::env::var_os("HOME").unwrap_or_else(|| ".".into());
                let _ = Command::new("xdg-open").arg(home).spawn();
            }
            PowerAction::CommandPrompt => {
                for term in ["x-terminal-emulator", "kitty", "alacritty", "gnome-terminal", "konsole", "xfce4-terminal"] {
                    if Command::new(term).spawn().is_ok() {
                        break;
                    }
                }
            }
            PowerAction::PowerShell => {
                if Command::new("pwsh").spawn().is_err() {
                    for term in ["x-terminal-emulator", "kitty", "alacritty", "gnome-terminal", "konsole"] {
                        if Command::new(term).spawn().is_ok() {
                            break;
                        }
                    }
                }
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        match action {
            PowerAction::Shutdown => {
                let _ = Command::new("shutdown")
                    .args(["/s", "/t", "0"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
            PowerAction::Restart => {
                let _ = Command::new("shutdown")
                    .args(["/r", "/t", "0"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
            PowerAction::Sleep => {
                let _ = Command::new("rundll32.exe")
                    .args(["powrprof.dll,SetSuspendState", "0,0,0"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
            PowerAction::Logout => {
                let _ = Command::new("shutdown")
                    .args(["/l"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
            PowerAction::Lock => {
                let _ = Command::new("rundll32.exe")
                    .args(["user32.dll,LockWorkStation"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
            PowerAction::OsSettings => {
                let _ = Command::new("cmd")
                    .args(["/C", "start", "", "ms-settings:"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
            PowerAction::DeviceManager => {
                let _ = Command::new("cmd")
                    .args(["/C", "start", "", "devmgmt.msc"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
            PowerAction::TaskManager => open_task_manager(),
            PowerAction::FileExplorer => {
                let _ = Command::new("explorer.exe").spawn();
            }
            PowerAction::CommandPrompt => {
                let _ = Command::new("cmd.exe").args(["/C", "start", "cmd.exe"]).creation_flags(CREATE_NO_WINDOW).spawn();
            }
            PowerAction::PowerShell => {
                let _ = Command::new("cmd.exe").args(["/C", "start", "powershell.exe"]).creation_flags(CREATE_NO_WINDOW).spawn();
            }
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = action;
}

/// Opens the OS Sound Settings directly (Windows `ms-settings:sound` or Linux audio settings).
pub fn open_os_sound_settings() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("cmd")
            .args(["/C", "start", "", "ms-settings:sound"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        for (prog, args) in [
            ("gnome-control-center", vec!["sound"]),
            ("systemsettings", vec!["kcm_pulseaudio"]),
            ("pavucontrol", vec![]),
            ("xfce4-settings-manager", vec![]),
        ] {
            if Command::new(prog).args(&args).spawn().is_ok() {
                return;
            }
        }
    }
}

/// Opens the OS Wi-Fi Settings directly (Windows `ms-settings:network-wifi` or Linux network settings).
pub fn open_os_wifi_settings() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("cmd")
            .args(["/C", "start", "", "ms-settings:network-wifi"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        for (prog, args) in [
            ("gnome-control-center", vec!["wifi"]),
            ("systemsettings", vec!["kcm_networkmanagement"]),
            ("nm-connection-editor", vec![]),
            ("xfce4-settings-manager", vec![]),
        ] {
            if Command::new(prog).args(&args).spawn().is_ok() {
                return;
            }
        }
    }
}

/// Activates or opens context action on a background tray app (`StatusNotifierItem` on Linux, window focus on Windows).
pub fn activate_tray_app(wm_class: &str, exec: &str, secondary: bool) {
    #[cfg(target_os = "linux")]
    {
        let target_id = wm_class.to_owned();
        let handled = zbus::block_on(async {
            let conn = zbus::Connection::session().await.ok()?;
            let proxy = zbus::Proxy::new(
                &conn,
                "org.kde.StatusNotifierWatcher",
                "/StatusNotifierWatcher",
                "org.kde.StatusNotifierWatcher",
            )
            .await
            .ok()?;
            let items: Vec<String> = proxy
                .get_property("RegisteredStatusNotifierItems")
                .await
                .ok()?;
            for item in items {
                let (dest, path) = if let Some((d, p)) = item.split_once('/') {
                    (d.to_owned(), format!("/{p}"))
                } else {
                    (item.clone(), "/StatusNotifierItem".to_owned())
                };
                if let Ok(ip) = zbus::Proxy::new(
                    &conn,
                    dest.as_str(),
                    path.as_str(),
                    "org.kde.StatusNotifierItem",
                )
                .await
                {
                    let id: String = ip.get_property("Id").await.unwrap_or_default();
                    let title: String = ip.get_property("Title").await.unwrap_or_default();
                    if id.eq_ignore_ascii_case(&target_id) || title.eq_ignore_ascii_case(&target_id) {
                        let method = if secondary {
                            "SecondaryActivate"
                        } else {
                            "Activate"
                        };
                        let _ = ip.call::<_, _, ()>(method, &(0i32, 0i32)).await;
                        return Some(true);
                    }
                }
            }
            None
        })
        .unwrap_or(false);
        if handled {
            return;
        }
    }
    let _ = secondary;
    if let Some(win) = list_running_apps().into_iter().find(|r| {
        (!wm_class.is_empty() && r.wm_class.eq_ignore_ascii_case(wm_class))
            || r.app_name.eq_ignore_ascii_case(wm_class)
    }) {
        focus_running_app(&win.id);
    } else if !exec.is_empty() {
        launch_app(exec);
    }
}

/// Closes a background tray app (matching running windows or process by name).
pub fn close_tray_app(wm_class: &str, name: &str) {
    let needle_wc = wm_class.trim().to_ascii_lowercase();
    let needle_nm = name.trim().to_ascii_lowercase();
    let mut closed_any = false;
    for r in list_running_apps() {
        let m = (!needle_wc.is_empty() && r.wm_class.to_ascii_lowercase().contains(&needle_wc))
            || (!needle_nm.is_empty() && r.app_name.to_ascii_lowercase().contains(&needle_nm));
        if m {
            close_running_app(&r.id);
            closed_any = true;
        }
    }
    if !closed_any {
        #[cfg(target_os = "linux")]
        {
            if !needle_wc.is_empty() {
                let _ = Command::new("pkill").args(["-f", &needle_wc]).spawn();
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            if !needle_wc.is_empty() {
                let exe = if needle_wc.ends_with(".exe") {
                    needle_wc
                } else {
                    format!("{needle_wc}.exe")
                };
                let _ = Command::new("taskkill")
                    .args(["/IM", &exe])
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn();
            }
        }
    }
}

/// Lists background tray applications (StatusNotifierItem on Linux, background tray apps on Windows).
pub fn list_background_tray_apps() -> Vec<DockAppEntry> {
    let mut apps = Vec::new();
    #[cfg(target_os = "linux")]
    {
        let _ = zbus::block_on(async {
            let conn = zbus::Connection::session().await.ok()?;
            let proxy = zbus::Proxy::new(
                &conn,
                "org.kde.StatusNotifierWatcher",
                "/StatusNotifierWatcher",
                "org.kde.StatusNotifierWatcher",
            )
            .await
            .ok()?;
            let items: Vec<String> = proxy
                .get_property("RegisteredStatusNotifierItems")
                .await
                .ok()?;
            for item in items {
                let (dest, path) = if let Some((d, p)) = item.split_once('/') {
                    (d.to_owned(), format!("/{p}"))
                } else {
                    (item.clone(), "/StatusNotifierItem".to_owned())
                };
                if let Ok(ip) = zbus::Proxy::new(
                    &conn,
                    dest.as_str(),
                    path.as_str(),
                    "org.kde.StatusNotifierItem",
                )
                .await
                {
                    let id: String = ip.get_property("Id").await.unwrap_or_default();
                    let title: String = ip.get_property("Title").await.unwrap_or_default();
                    let icon: String = ip.get_property("IconName").await.unwrap_or_default();
                    let name = if !title.is_empty() {
                        title
                    } else if !id.is_empty() {
                        pretty_app_name(&id)
                    } else {
                        continue;
                    };
                    if name.to_ascii_lowercase().contains("liebert") {
                        continue;
                    }
                    apps.push(DockAppEntry {
                        name,
                        exec: String::new(),
                        icon_name: icon,
                        wm_class: id,
                        category: "Tray".to_owned(),
                    });
                }
            }
            Some(())
        });
    }
    #[cfg(windows)]
    {
        // Include running apps + common background tray apps if present
        let running = list_running_apps();
        let mut seen = std::collections::HashSet::new();
        for r in running {
            let key = r.app_name.to_ascii_lowercase();
            if seen.insert(key) {
                apps.push(DockAppEntry {
                    name: r.app_name,
                    exec: r.exec,
                    icon_name: String::new(),
                    wm_class: r.wm_class,
                    category: "Tray".to_owned(),
                });
            }
        }
    }
    apps
}

#[cfg(any(target_os = "linux", test))]
fn split_exec_args(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for ch in raw.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if !in_single => escaped = true,
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            c if c.is_whitespace() && !in_single && !in_double => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.into_iter()
        .filter(|tok| {
            !matches!(
                tok.as_str(),
                "%f" | "%F"
                    | "%u"
                    | "%U"
                    | "%i"
                    | "%c"
                    | "%k"
                    | "%d"
                    | "%D"
                    | "%n"
                    | "%N"
                    | "%v"
                    | "%m"
            )
        })
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn parse_desktop_entry(raw: &str, stem: &str) -> Option<DockAppEntry> {
    let mut in_entry = false;
    let mut is_app = false;
    let mut hidden = false;
    let mut name: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut icon_name = String::new();
    let mut wm_class = stem.to_owned();
    let mut categories = String::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') {
            if in_entry {
                break;
            }
            in_entry = trimmed == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "Type" => is_app = val.eq_ignore_ascii_case("Application"),
            "NoDisplay" | "Hidden" if val.eq_ignore_ascii_case("true") => hidden = true,
            "Name" if name.is_none() && !val.is_empty() => name = Some(val.to_owned()),
            "Exec" if exec.is_none() && !val.is_empty() => exec = Some(val.to_owned()),
            "Icon" if icon_name.is_empty() => icon_name = val.to_owned(),
            "StartupWMClass" if !val.is_empty() => wm_class = val.to_owned(),
            "Categories" if categories.is_empty() => categories = val.to_owned(),
            _ => {}
        }
    }

    if !is_app || hidden {
        return None;
    }
    let name = name?;
    let exec = exec?;
    if name.eq_ignore_ascii_case("Liebert Dynamic Island") {
        return None;
    }
    let category = categorize_app(&name, &categories);
    Some(DockAppEntry {
        name,
        exec,
        icon_name,
        wm_class,
        category,
    })
}

#[cfg(target_os = "linux")]
fn discover_linux_apps() -> Vec<DockAppEntry> {
    use std::collections::HashSet;
    let mut dirs = vec![
        std::path::PathBuf::from("/usr/share/applications"),
        std::path::PathBuf::from("/usr/local/share/applications"),
        std::path::PathBuf::from("/var/lib/flatpak/exports/share/applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let h = std::path::PathBuf::from(home);
        dirs.push(h.join(".local/share/applications"));
        dirs.push(h.join(".local/share/flatpak/exports/share/applications"));
    }

    let mut apps = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&path) else {
                continue;
            };
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_owned();
            if let Some(app) = parse_desktop_entry(&raw, &stem)
                && seen.insert(app.name.to_ascii_lowercase())
            {
                apps.push(app);
            }
        }
    }
    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    apps
}

#[cfg(target_os = "linux")]
fn list_linux_running_apps() -> Vec<DockRunningApp> {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let mut out = Vec::new();
    let self_pid = std::process::id();

    if let (Some(sig), Some(runtime)) = (
        std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE"),
        std::env::var_os("XDG_RUNTIME_DIR"),
    ) {
        let sock = std::path::PathBuf::from(runtime)
            .join("hypr")
            .join(sig)
            .join(".socket.sock");
        if let Ok(mut stream) = UnixStream::connect(&sock) {
            let t = Some(Duration::from_millis(120));
            let _ = stream.set_read_timeout(t);
            let _ = stream.set_write_timeout(t);
            if stream.write_all(b"j/clients").is_ok() {
                let mut raw = String::new();
                if stream.read_to_string(&mut raw).is_ok()
                    && let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(&raw)
                {
                    for win in list {
                        if win.get("mapped").and_then(|v| v.as_bool()) == Some(false) {
                            continue;
                        }
                        let pid = win.get("pid").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        if pid == self_pid {
                            continue;
                        }
                        let cls = win
                            .get("class")
                            .or_else(|| win.get("initialClass"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_owned();
                        if cls.is_empty()
                            || cls.eq_ignore_ascii_case("liebert-dynamic-island")
                            || cls.eq_ignore_ascii_case("liebert-dynamic-island-settings")
                        {
                            continue;
                        }
                        let address = win
                            .get("address")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_owned();
                        if address.is_empty() {
                            continue;
                        }
                        let title = win
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or(&cls)
                            .to_owned();
                        let focused = win
                            .get("focusHistoryID")
                            .and_then(|v| v.as_i64())
                            .is_some_and(|i| i == 0);
                        let exec = linux_proc_exe(pid);
                        out.push(DockRunningApp {
                            id: address,
                            title,
                            app_name: pretty_app_name(&cls),
                            wm_class: cls,
                            exec,
                            pid,
                            focused,
                        });
                    }
                }
            }
        }
    }

    if out.is_empty() && std::env::var_os("DISPLAY").is_some() {
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
        if let Ok((conn, screen_num)) = x11rb::connect(None)
            && let Some(screen) = conn.setup().roots.get(screen_num)
            && let (Ok(list_a), Ok(class_a), Ok(name_a), Ok(active_a), Ok(pid_a)) = (
                conn.intern_atom(false, b"_NET_CLIENT_LIST"),
                conn.intern_atom(false, b"WM_CLASS"),
                conn.intern_atom(false, b"_NET_WM_NAME"),
                conn.intern_atom(false, b"_NET_ACTIVE_WINDOW"),
                conn.intern_atom(false, b"_NET_WM_PID"),
            )
            && let (Ok(list_r), Ok(class_r), Ok(name_r), Ok(active_r), Ok(pid_r)) = (
                list_a.reply(),
                class_a.reply(),
                name_a.reply(),
                active_a.reply(),
                pid_a.reply(),
            )
        {
            let active_win = conn
                .get_property(false, screen.root, active_r.atom, AtomEnum::WINDOW, 0, 1)
                .ok()
                .and_then(|c| c.reply().ok())
                .and_then(|p| p.value32().and_then(|mut it| it.next()));
            if let Ok(Ok(prop)) = conn
                .get_property(false, screen.root, list_r.atom, AtomEnum::WINDOW, 0, 256)
                .map(|c| c.reply())
                && let Some(wins) = prop.value32()
            {
                for w in wins {
                    let pid = conn
                        .get_property(false, w, pid_r.atom, AtomEnum::CARDINAL, 0, 1)
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .and_then(|p| p.value32().and_then(|mut it| it.next()))
                        .unwrap_or(0);
                    if pid == self_pid {
                        continue;
                    }
                    let cls = conn
                        .get_property(false, w, class_r.atom, AtomEnum::STRING, 0, 128)
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .and_then(|wc| {
                            wc.value
                                .split(|&b| b == 0)
                                .map(|p| String::from_utf8_lossy(p).trim().to_owned())
                                .rfind(|s| !s.is_empty())
                        })
                        .unwrap_or_default();
                    let title = conn
                        .get_property(false, w, name_r.atom, AtomEnum::ANY, 0, 256)
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .map(|p| String::from_utf8_lossy(&p.value).trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| cls.clone());
                    let exec = linux_proc_exe(pid);
                    let effective_cls = if cls.is_empty() {
                        Path::new(&exec)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_owned()
                    } else {
                        cls
                    };
                    if effective_cls.is_empty()
                        || effective_cls.eq_ignore_ascii_case("liebert-dynamic-island")
                        || effective_cls.eq_ignore_ascii_case("liebert-dynamic-island-settings")
                    {
                        continue;
                    }
                    out.push(DockRunningApp {
                        id: format!("x11:{w}"),
                        title,
                        app_name: pretty_app_name(&effective_cls),
                        wm_class: effective_cls,
                        exec,
                        pid,
                        focused: active_win == Some(w),
                    });
                }
            }
        }
    }

    if out.is_empty()
        && let Ok(sway_sock) = std::env::var("SWAYSOCK")
        && !sway_sock.is_empty()
        && let Ok(output) = Command::new("swaymsg").args(["-t", "get_tree"]).output()
        && output.status.success()
        && let Ok(tree) = serde_json::from_slice::<serde_json::Value>(&output.stdout)
    {
        collect_sway_windows(&tree, self_pid, &mut out);
    }

    out
}

#[cfg(target_os = "linux")]
fn collect_sway_windows(node: &serde_json::Value, self_pid: u32, out: &mut Vec<DockRunningApp>) {
    if let Some(pid) = node.get("pid").and_then(|v| v.as_u64()).map(|v| v as u32)
        && pid > 0
        && pid != self_pid
        && node.get("type").and_then(|v| v.as_str()) == Some("con")
    {
        let cls = node
            .get("app_id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                node.get("window_properties")
                    .and_then(|wp| wp.get("class"))
                    .and_then(|v| v.as_str())
            })
            .unwrap_or("")
            .trim()
            .to_owned();
        if !cls.is_empty()
            && !cls.eq_ignore_ascii_case("liebert-dynamic-island")
            && !cls.eq_ignore_ascii_case("liebert-dynamic-island-settings")
        {
            let id = node
                .get("id")
                .and_then(|v| v.as_u64())
                .map(|n| format!("sway:{n}"))
                .unwrap_or_default();
            if !id.is_empty() {
                let title = node
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&cls)
                    .to_owned();
                let focused = node.get("focused").and_then(|v| v.as_bool()).unwrap_or(false);
                out.push(DockRunningApp {
                    id,
                    title,
                    app_name: pretty_app_name(&cls),
                    wm_class: cls,
                    exec: linux_proc_exe(pid),
                    pid,
                    focused,
                });
            }
        }
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(arr) = node.get(key).and_then(|v| v.as_array()) {
            for child in arr {
                collect_sway_windows(child, self_pid, out);
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn linux_proc_exe(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    std::fs::read_link(format!("/proc/{pid}/exe"))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn focus_linux_running_app(id: &str) {
    if let Some(con_id) = id.strip_prefix("sway:") {
        let _ = Command::new("swaymsg")
            .arg(format!("[con_id={con_id}] focus"))
            .spawn();
        return;
    }
    if let Some(win_str) = id.strip_prefix("x11:")
        && let Ok(win) = win_str.parse::<u32>()
    {
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{
            CLIENT_MESSAGE_EVENT, ClientMessageData, ClientMessageEvent, ConfigureWindowAux,
            ConnectionExt as _, EventMask, StackMode,
        };
        if let Ok((conn, screen_num)) = x11rb::connect(None)
            && let Some(screen) = conn.setup().roots.get(screen_num)
            && let Ok(Ok(atom)) = conn
                .intern_atom(false, b"_NET_ACTIVE_WINDOW")
                .map(|c| c.reply())
        {
            if let (Ok(Ok(wm_state)), Ok(Ok(hidden))) = (
                conn.intern_atom(false, b"_NET_WM_STATE").map(|c| c.reply()),
                conn.intern_atom(false, b"_NET_WM_STATE_HIDDEN").map(|c| c.reply()),
            ) {
                let unhide_ev = ClientMessageEvent {
                    response_type: CLIENT_MESSAGE_EVENT,
                    format: 32,
                    sequence: 0,
                    window: win,
                    type_: wm_state.atom,
                    data: ClientMessageData::from([0, hidden.atom, 0, 1, 0]),
                };
                let _ = conn.send_event(
                    false,
                    screen.root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                    unhide_ev,
                );
            }
            let _ = conn.map_window(win);
            let _ = conn.configure_window(
                win,
                &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
            );
            let ev = ClientMessageEvent {
                response_type: CLIENT_MESSAGE_EVENT,
                format: 32,
                sequence: 0,
                window: win,
                type_: atom.atom,
                data: ClientMessageData::from([2, 0, 0, 0, 0]),
            };
            let _ = conn.send_event(
                false,
                screen.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ev,
            );
            let _ = conn.flush();
        }
        return;
    }

    if let (Some(sig), Some(runtime)) = (
        std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE"),
        std::env::var_os("XDG_RUNTIME_DIR"),
    ) {
        use std::io::Write;
        use std::os::unix::net::UnixStream;
        use std::time::Duration;
        let sock = std::path::PathBuf::from(runtime)
            .join("hypr")
            .join(sig)
            .join(".socket.sock");
        if let Ok(mut stream) = UnixStream::connect(&sock) {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(120)));
            let cmd = format!("dispatch focuswindow address:{id}");
            let _ = stream.write_all(cmd.as_bytes());
        }
    }
}

#[cfg(target_os = "linux")]
fn close_linux_running_app(id: &str) {
    if let Some(win_str) = id.strip_prefix("x11:")
        && let Ok(win) = win_str.parse::<u32>()
    {
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{
            CLIENT_MESSAGE_EVENT, ClientMessageData, ClientMessageEvent, ConnectionExt as _,
            EventMask,
        };
        if let Ok((conn, screen_num)) = x11rb::connect(None)
            && let Some(screen) = conn.setup().roots.get(screen_num)
            && let Ok(Ok(atom)) = conn
                .intern_atom(false, b"_NET_CLOSE_WINDOW")
                .map(|c| c.reply())
        {
            let ev = ClientMessageEvent {
                response_type: CLIENT_MESSAGE_EVENT,
                format: 32,
                sequence: 0,
                window: win,
                type_: atom.atom,
                data: ClientMessageData::from([0, 1, 0, 0, 0]),
            };
            let _ = conn.send_event(
                false,
                screen.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ev,
            );
            let _ = conn.flush();
        }
        return;
    }

    if let (Some(sig), Some(runtime)) = (
        std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE"),
        std::env::var_os("XDG_RUNTIME_DIR"),
    ) {
        use std::io::Write;
        use std::os::unix::net::UnixStream;
        use std::time::Duration;
        let sock = std::path::PathBuf::from(runtime)
            .join("hypr")
            .join(sig)
            .join(".socket.sock");
        if let Ok(mut stream) = UnixStream::connect(&sock) {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(120)));
            let cmd = format!("dispatch closewindow address:{id}");
            let _ = stream.write_all(cmd.as_bytes());
        }
    }
}

#[cfg(target_os = "linux")]
fn load_linux_icon_rgba(
    icon_name: &str,
    exec: &str,
    wm_class: &str,
    app_name: &str,
) -> Option<(u32, u32, Vec<u8>)> {
    use std::path::PathBuf;
    let exec_stem = exec
        .split_whitespace()
        .next()
        .and_then(|s| Path::new(s).file_stem()?.to_str())
        .unwrap_or("");
    let mut candidates: Vec<String> = Vec::new();
    for c in [icon_name.trim(), wm_class.trim(), exec_stem, app_name.trim()] {
        if !c.is_empty() && !candidates.iter().any(|x| x.eq_ignore_ascii_case(c)) {
            candidates.push(c.to_owned());
        }
    }
    // Also consult installed .desktop entries so running windows with odd wm_class
    // (e.g. "spotify-client", "zen", "code-oss") resolve to their real Icon= name/path.
    if let Some(desktop_icon) = resolve_desktop_icon_name(wm_class, exec_stem, app_name)
        && !candidates.iter().any(|x| x.eq_ignore_ascii_case(&desktop_icon))
    {
        candidates.insert(0, desktop_icon);
    }

    let mut search_roots = vec![
        PathBuf::from("/usr/share/icons/hicolor"),
        PathBuf::from("/usr/share/icons/Papirus"),
        PathBuf::from("/usr/share/icons/Adwaita"),
        PathBuf::from("/usr/share/icons/breeze"),
        PathBuf::from("/usr/share/icons/breeze-dark"),
        PathBuf::from("/usr/share/icons/WhiteSur"),
        PathBuf::from("/usr/share/icons/Tela"),
        PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        search_roots.insert(0, h.join(".local/share/icons/hicolor"));
        search_roots.insert(1, h.join(".local/share/icons"));
        search_roots.insert(2, h.join(".icons"));
        search_roots.insert(3, h.join(".local/share/flatpak/exports/share/icons/hicolor"));
    }
    // Include any other installed icon theme directories under /usr/share/icons
    if let Ok(rd) = std::fs::read_dir("/usr/share/icons") {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() && !search_roots.contains(&p) {
                search_roots.push(p);
            }
        }
    }

    let mut found_path: Option<PathBuf> = None;
    for cand in &candidates {
        let p = Path::new(cand);
        if p.is_absolute() && p.is_file() {
            found_path = Some(p.to_path_buf());
            break;
        }
        let stripped = cand
            .strip_suffix(".png")
            .or_else(|| cand.strip_suffix(".svg"))
            .or_else(|| cand.strip_suffix(".xpm"))
            .unwrap_or(cand.as_str());
        let lower = stripped.to_ascii_lowercase();
        let dashed = lower.replace(' ', "-");
        let name_variants: Vec<&str> = [stripped, lower.as_str(), dashed.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();

        'outer: for root in &search_roots {
            for sz in ["48x48", "64x64", "128x128", "32x32", "96x96", "256x256", "512x512", "24x24", "22x22"] {
                for name_try in &name_variants {
                    for ext in ["png", "webp", "jpg"] {
                        let candidate = root.join(sz).join("apps").join(format!("{name_try}.{ext}"));
                        if candidate.is_file() {
                            found_path = Some(candidate);
                            break 'outer;
                        }
                        let alt = root.join("apps").join(sz).join(format!("{name_try}.{ext}"));
                        if alt.is_file() {
                            found_path = Some(alt);
                            break 'outer;
                        }
                    }
                }
            }
            for sz_short in ["48", "64", "32", "128"] {
                for name_try in &name_variants {
                    let alt2 = root.join("apps").join(sz_short).join(format!("{name_try}.png"));
                    if alt2.is_file() {
                        found_path = Some(alt2);
                        break 'outer;
                    }
                }
            }
        }
        if found_path.is_some() {
            break;
        }
        for name_try in &name_variants {
            for ext in ["png", "jpg", "webp"] {
                let pix = PathBuf::from("/usr/share/pixmaps").join(format!("{name_try}.{ext}"));
                if pix.is_file() {
                    found_path = Some(pix);
                    break;
                }
            }
            if found_path.is_some() {
                break;
            }
        }
        if found_path.is_some() {
            break;
        }
        // Fallback: scalable SVG icon in icon themes (converted via rsvg-convert / magick / GdkPixbuf)
        'svg_outer: for root in &search_roots {
            for sub in ["scalable/apps", "apps/scalable", "symbolic/apps"] {
                for name_try in &name_variants {
                    let svg = root.join(sub).join(format!("{name_try}.svg"));
                    if svg.is_file() {
                        found_path = Some(svg);
                        break 'svg_outer;
                    }
                }
            }
        }
        if found_path.is_some() {
            break;
        }
    }

    let path = found_path?;
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return rasterize_svg_icon(&path);
    }
    let img = image::open(&path).ok()?;
    let resized = img.resize_exact(32, 32, image::imageops::FilterType::Triangle);
    let rgba = resized.to_rgba8();
    Some((32, 32, rgba.into_raw()))
}

#[cfg(target_os = "linux")]
fn rasterize_svg_icon(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    if let Ok(out) = Command::new("rsvg-convert")
        .args(["-w", "32", "-h", "32", "-f", "png"])
        .arg(path)
        .output()
        && out.status.success()
        && let Ok(img) = image::load_from_memory(&out.stdout)
    {
        return Some((32, 32, img.resize_exact(32, 32, image::imageops::FilterType::Triangle).to_rgba8().into_raw()));
    }
    if let Ok(out) = Command::new("magick")
        .args(["-background", "none", "-resize", "32x32"])
        .arg(path)
        .arg("png:-")
        .output()
        && out.status.success()
        && let Ok(img) = image::load_from_memory(&out.stdout)
    {
        return Some((32, 32, img.resize_exact(32, 32, image::imageops::FilterType::Triangle).to_rgba8().into_raw()));
    }
    None
}

#[cfg(target_os = "linux")]
fn downsample_rgb_to_rgba(
    src_w: u32,
    src_h: u32,
    bytes_per_px: usize,
    is_bgr: bool,
    raw: &[u8],
) -> Option<(u32, u32, Vec<u8>)> {
    if src_w < 8 || src_h < 8 || raw.len() < (src_w as usize) * (src_h as usize) * bytes_per_px {
        return None;
    }
    const TW: u32 = 160;
    const TH: u32 = 96;
    let mut out = Vec::with_capacity((TW * TH * 4) as usize);
    for ty in 0..TH {
        let sy = (ty * src_h) / TH;
        for tx in 0..TW {
            let sx = (tx * src_w) / TW;
            let idx = ((sy * src_w + sx) as usize) * bytes_per_px;
            if is_bgr {
                out.push(raw[idx + 2]);
                out.push(raw[idx + 1]);
                out.push(raw[idx]);
            } else {
                out.push(raw[idx]);
                out.push(raw[idx + 1]);
                out.push(raw[idx + 2]);
            }
            out.push(255);
        }
    }
    Some((TW, TH, out))
}

#[cfg(target_os = "linux")]
fn capture_grim_region_rgba(x: i32, y: i32, w: i32, h: i32) -> Option<(u32, u32, Vec<u8>)> {
    if w < 16 || h < 16 {
        return None;
    }
    let geom = format!("{x},{y} {w}x{h}");
    let out = Command::new("grim")
        .args(["-g", &geom, "-t", "ppm", "-"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let data = out.stdout;
    // Parse binary PPM header: P6\n<w> <h>\n255\n<rgb bytes>
    if !data.starts_with(b"P6") {
        return None;
    }
    let mut pos = 2usize;
    let mut nums = [0u32; 3];
    let mut n_idx = 0usize;
    while pos < data.len() && n_idx < 3 {
        while pos < data.len() && data[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < data.len() && data[pos] == b'#' {
            while pos < data.len() && data[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }
        let start = pos;
        while pos < data.len() && data[pos].is_ascii_digit() {
            pos += 1;
        }
        if start == pos {
            return None;
        }
        nums[n_idx] = std::str::from_utf8(&data[start..pos]).ok()?.parse().ok()?;
        n_idx += 1;
    }
    if n_idx < 3 || nums[2] == 0 || pos >= data.len() {
        return None;
    }
    pos += 1; // single whitespace separator after maxval
    downsample_rgb_to_rgba(nums[0], nums[1], 3, false, &data[pos..])
}

#[cfg(target_os = "linux")]
fn capture_linux_preview_rgba(id: &str) -> Option<(u32, u32, Vec<u8>)> {
    if let Some(win_str) = id.strip_prefix("x11:") {
        let win: u32 = win_str.parse().ok()?;
        use x11rb::connection::Connection as _;
        use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat};
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let screen = conn.setup().roots.get(screen_num)?;
        let geom = conn.get_geometry(win).ok()?.reply().ok()?;
        let w = geom.width as i32;
        let h = geom.height as i32;
        if w < 16 || h < 16 {
            return None;
        }
        // Capture from root window using translated coordinates to avoid BadMatch on reparented/clipped windows
        let tr = conn
            .translate_coordinates(win, screen.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        let sw = screen.width_in_pixels as i32;
        let sh = screen.height_in_pixels as i32;
        let dx = tr.dst_x as i32;
        let dy = tr.dst_y as i32;
        let x0 = dx.clamp(0, sw);
        let y0 = dy.clamp(0, sh);
        let x1 = (dx + w).clamp(0, sw);
        let y1 = (dy + h).clamp(0, sh);
        let cw = (x1 - x0).max(0) as u16;
        let ch = (y1 - y0).max(0) as u16;
        if cw >= 16
            && ch >= 16
            && let Ok(Ok(img)) = conn
                .get_image(ImageFormat::Z_PIXMAP, screen.root, x0 as i16, y0 as i16, cw, ch, !0)
                .map(|c| c.reply())
            && let Some(res) = downsample_rgb_to_rgba(cw as u32, ch as u32, 4, true, &img.data)
        {
            return Some(res);
        }
        if let Ok(Ok(img)) = conn
            .get_image(ImageFormat::Z_PIXMAP, win, 0, 0, w as u16, h as u16, !0)
            .map(|c| c.reply())
        {
            return downsample_rgb_to_rgba(w as u32, h as u32, 4, true, &img.data);
        }
        return None;
    }

    if let Some(con_str) = id.strip_prefix("sway:")
        && let Ok(con_id) = con_str.parse::<u64>()
        && let Ok(out) = Command::new("swaymsg").args(["-t", "get_tree"]).output()
        && out.status.success()
        && let Ok(tree) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
        && let Some((rx, ry, rw, rh)) = find_sway_window_rect(&tree, con_id)
    {
        return capture_grim_region_rgba(rx, ry, rw, rh);
    }

    // Wayland Hyprland preview via grim on visible workspace windows
    if id.starts_with("0x")
        && let (Some(sig), Some(runtime)) = (
            std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE"),
            std::env::var_os("XDG_RUNTIME_DIR"),
        )
    {
        use std::io::{Read as _, Write as _};
        use std::os::unix::net::UnixStream;
        use std::time::Duration;
        let sock_path = std::path::PathBuf::from(runtime)
            .join("hypr")
            .join(sig)
            .join(".socket.sock");
        let mut active_ws: Vec<i64> = Vec::new();
        if let Ok(mut ms) = UnixStream::connect(&sock_path) {
            let t = Some(Duration::from_millis(80));
            let _ = ms.set_read_timeout(t);
            let _ = ms.set_write_timeout(t);
            if ms.write_all(b"j/monitors").is_ok() {
                let mut raw = String::new();
                if ms.read_to_string(&mut raw).is_ok()
                    && let Ok(mons) = serde_json::from_str::<Vec<serde_json::Value>>(&raw)
                {
                    for m in mons {
                        if let Some(ws_id) = m.get("activeWorkspace").and_then(|w| w.get("id")).and_then(|v| v.as_i64()) {
                            active_ws.push(ws_id);
                        }
                    }
                }
            }
        }
        if let Ok(mut cs) = UnixStream::connect(&sock_path) {
            let t = Some(Duration::from_millis(80));
            let _ = cs.set_read_timeout(t);
            let _ = cs.set_write_timeout(t);
            if cs.write_all(b"j/clients").is_ok() {
                let mut raw = String::new();
                if cs.read_to_string(&mut raw).is_ok()
                    && let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(&raw)
                {
                    for win in list {
                        if win.get("address").and_then(|v| v.as_str()) != Some(id) {
                            continue;
                        }
                        if win.get("mapped").and_then(|v| v.as_bool()) == Some(false) {
                            return None;
                        }
                        let ws_id = win
                            .get("workspace")
                            .and_then(|w| w.get("id"))
                            .and_then(|v| v.as_i64())
                            .unwrap_or(-1);
                        if !active_ws.is_empty() && !active_ws.contains(&ws_id) {
                            return None;
                        }
                        let at = win.get("at").and_then(|v| v.as_array())?;
                        let size = win.get("size").and_then(|v| v.as_array())?;
                        let x = at.first()?.as_i64()? as i32;
                        let y = at.get(1)?.as_i64()? as i32;
                        let w = size.first()?.as_i64()? as i32;
                        let h = size.get(1)?.as_i64()? as i32;
                        return capture_grim_region_rgba(x, y, w, h);
                    }
                }
            }
        }
    }

    None
}

#[cfg(target_os = "linux")]
fn find_sway_window_rect(node: &serde_json::Value, target_id: u64) -> Option<(i32, i32, i32, i32)> {
    if node.get("id").and_then(|v| v.as_u64()) == Some(target_id)
        && let Some(rect) = node.get("rect")
    {
        let x = rect.get("x").and_then(|v| v.as_i64())? as i32;
        let y = rect.get("y").and_then(|v| v.as_i64())? as i32;
        let w = rect.get("width").and_then(|v| v.as_i64())? as i32;
        let h = rect.get("height").and_then(|v| v.as_i64())? as i32;
        return Some((x, y, w, h));
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(arr) = node.get(key).and_then(|v| v.as_array()) {
            for child in arr {
                if let Some(found) = find_sway_window_rect(child, target_id) {
                    return Some(found);
                }
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn resolve_desktop_icon_name(wm_class: &str, exec_stem: &str, app_name: &str) -> Option<String> {
    use std::sync::OnceLock;
    static DESKTOP_ICONS: OnceLock<Vec<(String, String, String, String)>> = OnceLock::new();
    let table = DESKTOP_ICONS.get_or_init(|| {
        discover_linux_apps()
            .into_iter()
            .filter(|e| !e.icon_name.is_empty())
            .map(|e| {
                let stem = e
                    .exec
                    .split_whitespace()
                    .next()
                    .and_then(|s| Path::new(s).file_stem()?.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                (
                    e.wm_class.to_ascii_lowercase(),
                    stem,
                    e.name.to_ascii_lowercase(),
                    e.icon_name,
                )
            })
            .collect()
    });
    let wc = wm_class.trim().to_ascii_lowercase();
    let es = exec_stem.trim().to_ascii_lowercase();
    let an = app_name.trim().to_ascii_lowercase();
    for (d_wc, d_es, d_name, icon) in table {
        if (!wc.is_empty() && (*d_wc == wc || *d_es == wc))
            || (!es.is_empty() && (*d_es == es || *d_wc == es))
            || (!an.is_empty() && *d_name == an)
        {
            return Some(icon.clone());
        }
    }
    None
}

#[cfg(windows)]
fn discover_windows_apps() -> Vec<DockAppEntry> {
    use std::collections::HashSet;
    fn walk_lnk(dir: &Path, depth: u8, out: &mut Vec<DockAppEntry>, seen: &mut HashSet<String>) {
        if depth == 0 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk_lnk(&path, depth - 1, out, seen);
                continue;
            }
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            {
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                let lower = stem.to_ascii_lowercase();
                if lower.contains("uninstall")
                    || lower.contains("readme")
                    || lower.contains("help")
                    || lower.contains("liebert dynamic island")
                {
                    continue;
                }
                if seen.insert(lower.clone()) {
                    let full = path.to_string_lossy().into_owned();
                    let category = categorize_app(stem, "");
                    out.push(DockAppEntry {
                        name: stem.to_owned(),
                        exec: full.clone(),
                        icon_name: full,
                        wm_class: lower,
                        category,
                    });
                }
            }
        }
    }

    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    for var in ["APPDATA", "ProgramData"] {
        if let Some(base) = std::env::var_os(var) {
            let root =
                std::path::PathBuf::from(base).join("Microsoft\\Windows\\Start Menu\\Programs");
            walk_lnk(&root, 4, &mut apps, &mut seen);
        }
    }
    apps.sort_by_key(|a| a.name.to_ascii_lowercase());
    apps
}

#[cfg(windows)]
fn split_windows_exec(raw: &str) -> (String, String) {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix('"')
        && let Some(end_q) = rest.find('"')
    {
        return (
            rest[..end_q].trim().to_owned(),
            rest[end_q + 1..].trim().to_owned(),
        );
    }
    if Path::new(s).exists() {
        return (s.to_owned(), String::new());
    }
    if let Some((prog, args)) = s.split_once(char::is_whitespace) {
        (prog.trim().to_owned(), args.trim().to_owned())
    } else {
        (s.to_owned(), String::new())
    }
}

#[cfg(windows)]
fn list_windows_running_apps() -> Vec<DockRunningApp> {
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow,
        GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible, WS_EX_TOOLWINDOW,
    };
    use windows::core::{BOOL, PWSTR, w};

    struct Ctx {
        out: Vec<DockRunningApp>,
        self_pid: u32,
        fg_hwnd: isize,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        let _ = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                (&mut cloaked as *mut u32).cast(),
                std::mem::size_of::<u32>() as u32,
            )
        };
        let is_iconic = unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) }.as_bool();
        if cloaked != 0 && !is_iconic {
            return BOOL(1);
        }
        let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0
            && (ex_style & windows::Win32::UI::WindowsAndMessaging::WS_EX_APPWINDOW.0) == 0
        {
            return BOOL(1);
        }
        let tlen = unsafe { GetWindowTextLengthW(hwnd) };
        if tlen <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == 0 || pid == ctx.self_pid {
            return BOOL(1);
        }
        let mut cls = [0u16; 64];
        let clen = unsafe { GetClassNameW(hwnd, &mut cls) };
        let cname = if clen > 0 {
            String::from_utf16_lossy(&cls[..clen as usize])
        } else {
            String::new()
        };
        if matches!(
            cname.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "ApplicationManager_ImmersiveShellWindow"
        ) {
            return BOOL(1);
        }
        // Resolve real UWP child CoreWindow PID inside ApplicationFrameWindow
        if cname == "ApplicationFrameWindow"
            && let Ok(core) =
                unsafe { FindWindowExW(Some(hwnd), None, w!("Windows.UI.Core.CoreWindow"), None) }
            && !core.is_invalid()
        {
            let mut core_pid = 0u32;
            unsafe { GetWindowThreadProcessId(core, Some(&mut core_pid)) };
            if core_pid != 0 && core_pid != ctx.self_pid {
                pid = core_pid;
            }
        }
        let mut title_buf = vec![0u16; (tlen as usize + 1).min(256)];
        let got = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
        let title = if got > 0 {
            String::from_utf16_lossy(&title_buf[..got as usize])
        } else {
            String::new()
        };
        if title.trim().is_empty() {
            return BOOL(1);
        }
        let mut exec = String::new();
        let mut app_name = title.clone();
        if let Ok(proc_handle) =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        {
            let mut buf = [0u16; 260];
            let mut len = buf.len() as u32;
            let ok = unsafe {
                QueryFullProcessImageNameW(
                    proc_handle,
                    PROCESS_NAME_WIN32,
                    PWSTR(buf.as_mut_ptr()),
                    &mut len,
                )
            };
            let _ = unsafe { CloseHandle(proc_handle) };
            if ok.is_ok() && len > 0 {
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                if let Some(stem) = Path::new(&full).file_stem().and_then(|s| s.to_str()) {
                    if stem.eq_ignore_ascii_case("liebert-dynamic-island") {
                        return BOOL(1);
                    }
                    app_name = pretty_app_name(stem);
                }
                exec = full;
            }
        }
        let hwnd_raw = hwnd.0 as isize;
        ctx.out.push(DockRunningApp {
            id: format!("hwnd:{hwnd_raw}"),
            title,
            wm_class: app_name.to_ascii_lowercase(),
            app_name,
            exec,
            pid,
            focused: hwnd_raw == ctx.fg_hwnd,
        });
        BOOL(1)
    }

    let fg = unsafe { GetForegroundWindow() }.0 as isize;
    let mut ctx = Ctx {
        out: Vec::new(),
        self_pid: std::process::id(),
        fg_hwnd: fg,
    };
    let _ = unsafe { EnumWindows(Some(enum_proc), LPARAM((&mut ctx as *mut Ctx) as isize)) };
    ctx.out.sort_by(|a, b| a.id.cmp(&b.id));
    ctx.out
}

#[cfg(windows)]
fn focus_windows_running_app(id: &str) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        ASFW_ANY, AllowSetForegroundWindow, BringWindowToTop, GetForegroundWindow,
        GetWindowThreadProcessId, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
        SwitchToThisWindow,
    };
    let Some(raw) = id
        .strip_prefix("hwnd:")
        .and_then(|s| s.parse::<isize>().ok())
    else {
        return;
    };
    let hwnd = HWND(raw as *mut c_void);
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        SwitchToThisWindow(hwnd, true);
        let fg = GetForegroundWindow();
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if !fg.is_invalid() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let target_tid = GetWindowThreadProcessId(hwnd, None);
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, true);
        }
        if target_tid != 0 && target_tid != cur_tid && target_tid != fg_tid {
            let _ = AttachThreadInput(cur_tid, target_tid, true);
        }
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
        if target_tid != 0 && target_tid != cur_tid && target_tid != fg_tid {
            let _ = AttachThreadInput(cur_tid, target_tid, false);
        }
    }
}

#[cfg(windows)]
fn close_windows_running_app(id: &str) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let Some(raw) = id
        .strip_prefix("hwnd:")
        .and_then(|s| s.parse::<isize>().ok())
    else {
        return;
    };
    let hwnd = HWND(raw as *mut c_void);
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

#[cfg(windows)]
fn hicon_to_rgba32(hicon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDIBits, GetObjectW, SelectObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

    if hicon.is_invalid() {
        return None;
    }
    let mut icon_info = ICONINFO::default();
    if unsafe { GetIconInfo(hicon, &mut icon_info) }.is_err() {
        return None;
    }

    let mut bmp = BITMAP::default();
    let got_bmp = if !icon_info.hbmColor.is_invalid() {
        (unsafe {
            GetObjectW(
                icon_info.hbmColor.into(),
                std::mem::size_of::<BITMAP>() as i32,
                Some((&mut bmp as *mut BITMAP).cast()),
            )
        }) > 0
    } else {
        false
    };

    let src_w = bmp.bmWidth.max(1);
    let src_h = bmp.bmHeight.abs().max(1);
    let mut rgba = Vec::new();
    if got_bmp {
        rgba.resize((src_w * src_h * 4) as usize, 0);
        let hdc = unsafe { CreateCompatibleDC(None) };
        if !hdc.is_invalid() {
            let old = unsafe { SelectObject(hdc, icon_info.hbmColor.into()) };
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: src_w,
                    biHeight: -src_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let lines = unsafe {
                GetDIBits(
                    hdc,
                    icon_info.hbmColor,
                    0,
                    src_h as u32,
                    Some(rgba.as_mut_ptr().cast()),
                    &mut bmi,
                    DIB_RGB_COLORS,
                )
            };
            unsafe {
                SelectObject(hdc, old);
                let _ = DeleteDC(hdc);
            }
            if lines == 0 {
                rgba.clear();
            } else {
                let mut any_alpha = false;
                for px in rgba.as_chunks_mut::<4>().0 {
                    px.swap(0, 2); // BGRA -> RGBA
                    if px[3] != 0 {
                        any_alpha = true;
                    }
                }
                if !any_alpha {
                    for px in rgba.as_chunks_mut::<4>().0 {
                        if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                            px[3] = 255;
                        }
                    }
                }
            }
        }
    }

    if !icon_info.hbmColor.is_invalid() {
        let _ = unsafe { DeleteObject(icon_info.hbmColor.into()) };
    }
    if !icon_info.hbmMask.is_invalid() {
        let _ = unsafe { DeleteObject(icon_info.hbmMask.into()) };
    }

    if rgba.is_empty() {
        return None;
    }
    if src_w == 32 && src_h == 32 {
        return Some((32, 32, rgba));
    }
    let img = image::RgbaImage::from_raw(src_w as u32, src_h as u32, rgba)?;
    let resized = image::imageops::resize(&img, 32, 32, image::imageops::FilterType::Triangle);
    Some((32, 32, resized.into_raw()))
}

#[cfg(windows)]
fn load_windows_icon_rgba(
    icon_name: &str,
    exec: &str,
    wm_class: &str,
    app_name: &str,
) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::Shell::{
        ExtractIconExW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GCLP_HICON, GCLP_HICONSM, GetClassLongPtrW, HICON, ICON_BIG, ICON_SMALL2,
        SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_GETICON,
    };
    use windows::core::HSTRING;

    for raw_src in [icon_name.trim(), exec.trim()] {
        if raw_src.is_empty() {
            continue;
        }
        let (prog, _) = split_windows_exec(raw_src);
        let candidate = if Path::new(&prog).exists() {
            prog.as_str()
        } else {
            raw_src
        };
        let hpath = HSTRING::from(candidate);
        let mut sfi = SHFILEINFOW::default();
        let res = unsafe {
            SHGetFileInfoW(
                &hpath,
                windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut sfi),
                std::mem::size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };
        if res != 0 && !sfi.hIcon.is_invalid() {
            let out = hicon_to_rgba32(sfi.hIcon);
            let _ = unsafe { DestroyIcon(sfi.hIcon) };
            if out.is_some() {
                return out;
            }
        }
        let mut h_large = HICON::default();
        let extracted = unsafe { ExtractIconExW(&hpath, 0, Some(&mut h_large), None, 1) };
        if extracted > 0 && !h_large.is_invalid() {
            let out = hicon_to_rgba32(h_large);
            let _ = unsafe { DestroyIcon(h_large) };
            if out.is_some() {
                return out;
            }
        }
    }

    // Fallback: query WM_GETICON / class icon from matching running HWND
    let needle_wc = wm_class.trim().to_ascii_lowercase();
    let needle_name = app_name.trim().to_ascii_lowercase();
    for r in list_windows_running_apps() {
        let matches = (!needle_wc.is_empty() && r.wm_class.eq_ignore_ascii_case(&needle_wc))
            || (!needle_name.is_empty() && r.app_name.eq_ignore_ascii_case(&needle_name));
        if !matches {
            continue;
        }
        if let Some(raw) = r.id.strip_prefix("hwnd:").and_then(|s| s.parse::<isize>().ok()) {
            let hwnd = HWND(raw as *mut std::ffi::c_void);
            for icon_arg in [ICON_BIG as usize, ICON_SMALL2 as usize] {
                let mut res_ptr: usize = 0;
                let ok = unsafe {
                    SendMessageTimeoutW(
                        hwnd,
                        WM_GETICON,
                        WPARAM(icon_arg),
                        LPARAM(0),
                        SMTO_ABORTIFHUNG,
                        80,
                        Some(&mut res_ptr),
                    )
                };
                if ok.0 != 0 && res_ptr != 0 {
                    let hicon = HICON(res_ptr as *mut std::ffi::c_void);
                    if let Some(out) = hicon_to_rgba32(hicon) {
                        return Some(out);
                    }
                }
            }
            for idx in [GCLP_HICON, GCLP_HICONSM] {
                let ptr = unsafe { GetClassLongPtrW(hwnd, idx) };
                if ptr != 0 {
                    let hicon = HICON(ptr as *mut std::ffi::c_void);
                    if let Some(out) = hicon_to_rgba32(hicon) {
                        return Some(out);
                    }
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn capture_windows_preview_rgba(id: &str) -> Option<(u32, u32, Vec<u8>)> {
    use std::ffi::c_void;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HALFTONE, ReleaseDC, SRCCOPY,
        SelectObject, SetStretchBltMode, StretchBlt,
    };
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsWindowVisible};

    let raw = id.strip_prefix("hwnd:")?.parse::<isize>().ok()?;
    let hwnd = HWND(raw as *mut c_void);
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return None;
        }
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc).is_err() {
            return None;
        }
        let sw = rc.right - rc.left;
        let sh = rc.bottom - rc.top;
        if sw <= 16 || sh <= 16 {
            return None;
        }

        const TW: i32 = 160;
        const TH: i32 = 96;
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return None;
        }
        let full_dc = CreateCompatibleDC(Some(screen_dc));
        let full_bmp = CreateCompatibleBitmap(screen_dc, sw, sh);
        let dst_dc = CreateCompatibleDC(Some(screen_dc));
        let dst_bmp = CreateCompatibleBitmap(screen_dc, TW, TH);
        let mut rgba = Vec::new();
        if !full_dc.is_invalid() && !full_bmp.is_invalid() && !dst_dc.is_invalid() && !dst_bmp.is_invalid() {
            let old_full = SelectObject(full_dc, full_bmp.into());
            // PW_RENDERFULLCONTENT (2) captures DWM/hardware-accelerated apps (Chrome, Electron, etc.)
            let printed = PrintWindow(hwnd, full_dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            let old_dst = SelectObject(dst_dc, dst_bmp.into());
            let _ = SetStretchBltMode(dst_dc, HALFTONE);
            let mut ok = if printed {
                StretchBlt(dst_dc, 0, 0, TW, TH, Some(full_dc), 0, 0, sw, sh, SRCCOPY).as_bool()
            } else {
                StretchBlt(
                    dst_dc,
                    0,
                    0,
                    TW,
                    TH,
                    Some(screen_dc),
                    rc.left,
                    rc.top,
                    sw,
                    sh,
                    SRCCOPY,
                )
                .as_bool()
            };
            // Deselect dst_bmp before GetDIBits (MSDN requires bitmap not selected in any DC)
            SelectObject(dst_dc, old_dst);
            SelectObject(full_dc, old_full);
            if ok {
                rgba.resize((TW * TH * 4) as usize, 0);
                let mut bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: TW,
                        biHeight: -TH,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                if GetDIBits(
                    dst_dc,
                    dst_bmp,
                    0,
                    TH as u32,
                    Some(rgba.as_mut_ptr().cast()),
                    &mut bmi,
                    DIB_RGB_COLORS,
                ) == 0
                {
                    rgba.clear();
                } else {
                    let all_zero = rgba.iter().all(|&b| b == 0);
                    if all_zero && printed {
                        // Some GPU/DirectComposition windows return an empty PrintWindow buffer;
                        // retry capturing the visible screen rectangle directly.
                        let old_dst2 = SelectObject(dst_dc, dst_bmp.into());
                        let _ = SetStretchBltMode(dst_dc, HALFTONE);
                        ok = StretchBlt(
                            dst_dc,
                            0,
                            0,
                            TW,
                            TH,
                            Some(screen_dc),
                            rc.left,
                            rc.top,
                            sw,
                            sh,
                            SRCCOPY,
                        )
                        .as_bool();
                        SelectObject(dst_dc, old_dst2);
                        if ok {
                            let _ = GetDIBits(
                                dst_dc,
                                dst_bmp,
                                0,
                                TH as u32,
                                Some(rgba.as_mut_ptr().cast()),
                                &mut bmi,
                                DIB_RGB_COLORS,
                            );
                        }
                    }
                    for px in rgba.as_chunks_mut::<4>().0 {
                        px.swap(0, 2);
                        if px[3] == 0 {
                            px[3] = 255;
                        }
                    }
                }
            }
        }
        if !dst_bmp.is_invalid() {
            let _ = DeleteObject(dst_bmp.into());
        }
        if !dst_dc.is_invalid() {
            let _ = DeleteDC(dst_dc);
        }
        if !full_bmp.is_invalid() {
            let _ = DeleteObject(full_bmp.into());
        }
        if !full_dc.is_invalid() {
            let _ = DeleteDC(full_dc);
        }
        let _ = ReleaseDC(None, screen_dc);
        (!rgba.is_empty()).then_some((TW as u32, TH as u32, rgba))
    }
}

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn categorize_app(name: &str, categories: &str) -> String {
    let cats = categories.to_ascii_lowercase();
    let nm = name.to_ascii_lowercase();
    if cats.contains("network") || cats.contains("webbrowser") || nm.contains("browser")
        || nm.contains("chrome") || nm.contains("firefox") || nm.contains("edge")
        || nm.contains("discord") || nm.contains("telegram") || nm.contains("slack")
    {
        "Internet".to_owned()
    } else if cats.contains("development") || cats.contains("ide") || nm.contains("code")
        || nm.contains("studio") || nm.contains("terminal") || nm.contains("kitty")
        || nm.contains("alacritty") || nm.contains("wezterm")
    {
        "Development".to_owned()
    } else if cats.contains("audiovideo") || cats.contains("music") || cats.contains("video")
        || nm.contains("spotify") || nm.contains("vlc") || nm.contains("obs")
        || nm.contains("mpv") || nm.contains("music")
    {
        "Media".to_owned()
    } else if cats.contains("game") || nm.contains("steam") || nm.contains("lutris") {
        "Games".to_owned()
    } else if cats.contains("office") || nm.contains("word") || nm.contains("excel")
        || nm.contains("notion") || nm.contains("obsidian") || nm.contains("libreoffice")
    {
        "Productivity".to_owned()
    } else if cats.contains("system") || cats.contains("utility") || cats.contains("settings")
        || nm.contains("settings") || nm.contains("files") || nm.contains("explorer")
        || nm.contains("manager")
    {
        "System".to_owned()
    } else {
        "Apps".to_owned()
    }
}

#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn pretty_app_name(raw: &str) -> String {
    let base = raw.rsplit('.').next().unwrap_or(raw).trim();
    let mut chars = base.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => raw.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_desktop_entry_and_strips_field_codes() {
        let sample = "\
[Desktop Entry]
Type=Application
Name=Firefox
Exec=firefox %u --new-window
Icon=firefox
StartupWMClass=firefox
";
        let app = parse_desktop_entry(sample, "firefox").expect("valid desktop app");
        assert_eq!(app.name, "Firefox");
        assert_eq!(app.wm_class, "firefox");
        assert_eq!(split_exec_args(&app.exec), vec!["firefox", "--new-window"]);
    }

    #[test]
    fn app_search_matches_name_category_and_windows_class_without_case_sensitivity() {
        let app = DockAppEntry {
            name: "Visual Studio Code".to_owned(),
            exec: "code".to_owned(),
            icon_name: "code".to_owned(),
            wm_class: "Code".to_owned(),
            category: "Development".to_owned(),
        };
        assert!(app_search_matches(&app, "  VISUAL  "));
        assert!(app_search_matches(&app, "development"));
        assert!(app_search_matches(&app, "CODE"));
        assert!(!app_search_matches(&app, "browser"));
    }

    #[test]
    fn skips_nodisplay_desktop_entries() {
        let sample = "\
[Desktop Entry]
Type=Application
Name=Hidden Helper
Exec=helper
NoDisplay=true
";
        assert!(parse_desktop_entry(sample, "helper").is_none());
    }

    #[test]
    fn matches_pinned_app_against_running_window() {
        let pinned = DockPinnedApp {
            name: "Firefox".to_owned(),
            exec: "firefox".to_owned(),
            icon_name: "firefox".to_owned(),
            wm_class: "firefox".to_owned(),
        };
        let running = DockRunningApp {
            id: "0x1".to_owned(),
            title: "Docs - Mozilla Firefox".to_owned(),
            app_name: "Firefox".to_owned(),
            wm_class: "firefox".to_owned(),
            exec: "/usr/lib/firefox/firefox".to_owned(),
            pid: 1234,
            focused: true,
        };
        assert!(matches_pinned(&pinned, &running));
    }

    #[test]
    fn power_action_logout_requires_confirm_and_has_label() {
        assert_eq!(PowerAction::Logout.label(), "Logout");
        assert!(PowerAction::Logout.requires_confirm());
        assert!(PowerAction::Shutdown.requires_confirm());
        assert!(!PowerAction::Lock.requires_confirm());
    }
}
