use std::path::Path;
use std::process::Command;

use crate::config::DockPinnedApp;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockAppEntry {
    pub name: String,
    pub exec: String,
    pub icon_name: String,
    pub wm_class: String,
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
}

impl PowerAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Shutdown => "Shutdown",
            Self::Restart => "Restart",
            Self::Sleep => "Sleep",
        }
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
        let target = HSTRING::from(trimmed);
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &target,
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = trimmed;
}

/// Executes OS power actions (Shutdown, Restart, Sleep) on Windows and Linux.
pub fn execute_power_action(action: PowerAction) {
    #[cfg(target_os = "linux")]
    {
        let arg = match action {
            PowerAction::Shutdown => "poweroff",
            PowerAction::Restart => "reboot",
            PowerAction::Sleep => "suspend",
        };
        if Command::new("systemctl").arg(arg).spawn().is_err() {
            let _ = Command::new("loginctl").arg(arg).spawn();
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
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = action;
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
    Some(DockAppEntry {
        name,
        exec,
        icon_name,
        wm_class,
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
                    if cls.is_empty() || cls.eq_ignore_ascii_case("liebert-dynamic-island") {
                        continue;
                    }
                    let title = conn
                        .get_property(false, w, name_r.atom, AtomEnum::ANY, 0, 256)
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .map(|p| String::from_utf8_lossy(&p.value).trim().to_owned())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| cls.clone());
                    out.push(DockRunningApp {
                        id: format!("x11:{w}"),
                        title,
                        app_name: pretty_app_name(&cls),
                        wm_class: cls,
                        exec: linux_proc_exe(pid),
                        pid,
                        focused: active_win == Some(w),
                    });
                }
            }
        }
    }

    out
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
                .intern_atom(false, b"_NET_ACTIVE_WINDOW")
                .map(|c| c.reply())
        {
            let ev = ClientMessageEvent {
                response_type: CLIENT_MESSAGE_EVENT,
                format: 32,
                sequence: 0,
                window: win,
                type_: atom.atom,
                data: ClientMessageData::from([1, 0, 0, 0, 0]),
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
                    out.push(DockAppEntry {
                        name: stem.to_owned(),
                        exec: path.to_string_lossy().into_owned(),
                        icon_name: String::new(),
                        wm_class: lower,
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
fn list_windows_running_apps() -> Vec<DockRunningApp> {
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW,
        GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
        WS_EX_TOOLWINDOW,
    };
    use windows::core::{BOOL, PWSTR};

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
        let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0 {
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
        if clen > 0 {
            let cname = String::from_utf16_lossy(&cls[..clen as usize]);
            if matches!(
                cname.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "Windows.UI.Core.CoreWindow"
            ) {
                return BOOL(1);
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
    ctx.out
}

#[cfg(windows)]
fn focus_windows_running_app(id: &str) {
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    let Some(raw) = id
        .strip_prefix("hwnd:")
        .and_then(|s| s.parse::<isize>().ok())
    else {
        return;
    };
    let hwnd = HWND(raw as *mut c_void);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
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
}
