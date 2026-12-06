//! Asynchronous OS Quick Controls backend (Volume, Mute, Brightness, Wi-Fi, Bluetooth,
//! Audio Output routing, Night Light, and Screenshot) for Linux and Windows.

use std::sync::{Arc, mpsc};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub connected: bool,
    pub secured: bool,
    /// Saved Windows WLAN profile name when present (empty if unsaved).
    pub profile_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub id: String,
    pub name: String,
    pub connected: bool,
    pub paired: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioOutputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SystemControlsSnapshot {
    pub volume_pct: u8,
    pub muted: bool,
    pub brightness_pct: Option<u8>,
    pub brightness_available: bool,
    pub wifi_available: bool,
    pub wifi_enabled: bool,
    pub wifi_active_ssid: Option<String>,
    pub wifi_networks: Vec<WifiNetwork>,
    pub bt_available: bool,
    pub bt_enabled: bool,
    pub bt_active_device: Option<String>,
    pub bt_devices: Vec<BluetoothDevice>,
    pub audio_outputs: Vec<AudioOutputDevice>,
    pub night_light_enabled: bool,
    pub night_light_available: bool,
    pub recording: bool,
    pub recording_area: bool,
    pub record_mic: bool,
    pub record_output: bool,
    pub status_message: Option<String>,
}

#[allow(dead_code)] // Variants used incrementally as UI controls dispatch actions.
#[derive(Debug, Clone)]
pub enum ControlsCommand {
    SetPollingActive(bool),
    RefreshAll,
    RefreshWifi,
    RefreshBluetooth,
    RefreshAudioOutputs,
    SetVolume(u8),
    ToggleMute,
    SetBrightness(u8),
    ToggleWifi,
    ConnectWifi(WifiNetwork),
    ConnectWifiSecured {
        network: WifiNetwork,
        password: String,
    },
    DisconnectWifi(String),
    ToggleBluetooth,
    ConnectBluetooth(String),
    DisconnectBluetooth(String),
    SelectAudioOutput(String),
    ToggleNightLight,
    TriggerScreenshot,
    CaptureArea,
    CaptureFullscreen,
    StartRecording {
        area: bool,
    },
    RecorderDownloadFinished {
        area: bool,
        result: Result<String, String>,
    },
    StopRecording,
    SetRecordMic(bool),
    SetRecordOutput(bool),
}

static SHARED_CONTROLS: std::sync::OnceLock<
    std::sync::Mutex<(SystemControlsSnapshot, Option<mpsc::Sender<ControlsCommand>>)>,
> = std::sync::OnceLock::new();

fn shared_controls_slot()
-> &'static std::sync::Mutex<(SystemControlsSnapshot, Option<mpsc::Sender<ControlsCommand>>)> {
    SHARED_CONTROLS.get_or_init(|| std::sync::Mutex::new((SystemControlsSnapshot::default(), None)))
}

pub fn read_shared_snapshot() -> SystemControlsSnapshot {
    shared_controls_slot()
        .lock()
        .map(|g| g.0.clone())
        .unwrap_or_default()
}

pub fn dispatch_widget_control(cmd: ControlsCommand) {
    if let Ok(g) = shared_controls_slot().lock()
        && let Some(tx) = &g.1
    {
        let _ = tx.send(cmd);
    }
}

pub struct ControlsHandle {
    pub cmd_tx: mpsc::Sender<ControlsCommand>,
    pub snap_rx: mpsc::Receiver<SystemControlsSnapshot>,
}

impl ControlsHandle {
    /// Spawns the low-memory background OS controls worker (`256 KiB` stack).
    pub fn spawn(on_wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<ControlsCommand>();
        let (snap_tx, snap_rx) = mpsc::channel::<SystemControlsSnapshot>();
        let worker_cmd_tx = cmd_tx.clone();
        if let Ok(mut g) = shared_controls_slot().lock() {
            g.1 = Some(cmd_tx.clone());
        }

        let _ = std::thread::Builder::new()
            .name("os-controls".to_owned())
            .stack_size(256 * 1024)
            .spawn(move || controls_worker_loop(worker_cmd_tx, cmd_rx, snap_tx, on_wake));

        Self { cmd_tx, snap_rx }
    }
}

fn schedule_delayed_refresh(
    tx: mpsc::Sender<ControlsCommand>,
    delay_ms: u64,
    cmd: ControlsCommand,
) {
    let _ = std::thread::Builder::new()
        .name("controls-followup".to_owned())
        .stack_size(96 * 1024)
        .spawn(move || {
            std::thread::sleep(Duration::from_millis(delay_ms));
            let _ = tx.send(cmd);
        });
}

fn controls_worker_loop(
    cmd_tx: mpsc::Sender<ControlsCommand>,
    cmd_rx: mpsc::Receiver<ControlsCommand>,
    snap_tx: mpsc::Sender<SystemControlsSnapshot>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    #[cfg(windows)]
    windows_ctrl::init_thread_com();

    let mut polling_active = false;
    let mut snapshot = SystemControlsSnapshot::default();
    let mut backend = PlatformControlsState::new();
    let mut recording_child: Option<std::process::Child> = None;
    let mut downloading_recorder = false;

    refresh_all(&mut backend, &mut snapshot, false);
    if let Ok(mut g) = shared_controls_slot().lock() {
        g.0 = snapshot.clone();
    }
    let _ = snap_tx.send(snapshot.clone());
    on_wake();

    loop {
        let wait = if polling_active {
            Duration::from_secs(4)
        } else {
            Duration::from_secs(3600)
        };

        let first = match cmd_rx.recv_timeout(wait) {
            Ok(cmd) => Some(cmd),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };

        let mut latest_vol: Option<u8> = None;
        let mut latest_bright: Option<u8> = None;
        let mut do_refresh_all = first.is_none() && polling_active;
        let mut do_refresh_wifi = false;
        let mut do_refresh_bt = false;
        let mut do_refresh_audio = false;
        let mut followup_wifi = false;
        let mut followup_bt = false;
        let mut discrete = Vec::new();

        for cmd in first.into_iter().chain(cmd_rx.try_iter()) {
            match cmd {
                ControlsCommand::SetPollingActive(active) => {
                    if active && !polling_active {
                        do_refresh_all = true;
                    }
                    polling_active = active;
                }
                ControlsCommand::RefreshAll => do_refresh_all = true,
                ControlsCommand::RefreshWifi => do_refresh_wifi = true,
                ControlsCommand::RefreshBluetooth => do_refresh_bt = true,
                ControlsCommand::RefreshAudioOutputs => do_refresh_audio = true,
                ControlsCommand::SetVolume(v) => latest_vol = Some(v.min(100)),
                ControlsCommand::SetBrightness(b) => latest_bright = Some(b.min(100)),
                other => discrete.push(other),
            }
        }

        let mut changed = false;

        if let Some(vol) = latest_vol {
            set_volume_pct(&mut backend, &mut snapshot, vol);
            changed = true;
        }
        if let Some(bright) = latest_bright {
            set_brightness_pct(&mut backend, &mut snapshot, bright);
            changed = true;
        }

        for cmd in discrete {
            snapshot.status_message = None;
            match cmd {
                ControlsCommand::ToggleMute => toggle_mute(&mut backend, &mut snapshot),
                ControlsCommand::ToggleWifi => {
                    toggle_wifi(&mut backend, &mut snapshot);
                    do_refresh_wifi = true;
                    followup_wifi = true;
                }
                ControlsCommand::ConnectWifi(net) => {
                    connect_wifi(&mut backend, &mut snapshot, &net, None);
                    do_refresh_wifi = true;
                    followup_wifi = true;
                }
                ControlsCommand::ConnectWifiSecured { network, password } => {
                    connect_wifi(&mut backend, &mut snapshot, &network, Some(&password));
                    do_refresh_wifi = true;
                    followup_wifi = true;
                }
                ControlsCommand::DisconnectWifi(ssid) => {
                    disconnect_wifi(&mut backend, &mut snapshot, &ssid);
                    do_refresh_wifi = true;
                    followup_wifi = true;
                }
                ControlsCommand::ToggleBluetooth => {
                    toggle_bluetooth(&mut backend, &mut snapshot);
                    do_refresh_bt = true;
                    followup_bt = true;
                }
                ControlsCommand::ConnectBluetooth(id) => {
                    set_bluetooth_connected(&mut backend, &mut snapshot, &id, true);
                    do_refresh_bt = true;
                    followup_bt = true;
                }
                ControlsCommand::DisconnectBluetooth(id) => {
                    set_bluetooth_connected(&mut backend, &mut snapshot, &id, false);
                    do_refresh_bt = true;
                    followup_bt = true;
                }
                ControlsCommand::SelectAudioOutput(id) => {
                    select_audio_output(&mut backend, &mut snapshot, &id);
                    do_refresh_audio = true;
                }
                ControlsCommand::ToggleNightLight => {
                    toggle_night_light(&mut backend, &mut snapshot);
                }
                ControlsCommand::TriggerScreenshot | ControlsCommand::CaptureArea => {
                    capture_area(&mut snapshot);
                }
                ControlsCommand::CaptureFullscreen => capture_fullscreen(&mut snapshot),
                ControlsCommand::StartRecording { area } => {
                    if let Some(child) = start_recording(&snapshot, area) {
                        recording_child = Some(child);
                        snapshot.recording = true;
                        snapshot.recording_area = area;
                        snapshot.status_message = Some(if area {
                            "Area recording uses fullscreen desktop capture".to_owned()
                        } else {
                            "Recording started".to_owned()
                        });
                    } else if !downloading_recorder {
                        downloading_recorder = true;
                        snapshot.status_message =
                            Some("No recorder found — downloading ffmpeg...".to_owned());
                        let _ = snap_tx.send(snapshot.clone());
                        on_wake();
                        let tx_dl = cmd_tx.clone();
                        let _ = std::thread::Builder::new()
                            .name("ffmpeg-download".to_owned())
                            .stack_size(256 * 1024)
                            .spawn(move || {
                                let res = download_ffmpeg_backend();
                                let _ = tx_dl.send(ControlsCommand::RecorderDownloadFinished {
                                    area,
                                    result: res,
                                });
                            });
                    } else {
                        snapshot.status_message =
                            Some("Still downloading ffmpeg recorder backend...".to_owned());
                    }
                }
                ControlsCommand::RecorderDownloadFinished { area, result } => {
                    downloading_recorder = false;
                    match result {
                        Ok(path) => {
                            if let Some(child) = start_recording(&snapshot, area) {
                                recording_child = Some(child);
                                snapshot.recording = true;
                                snapshot.recording_area = area;
                                snapshot.status_message =
                                    Some(format!("Recorder ready ({path}), recording started"));
                            } else {
                                snapshot.status_message =
                                    Some(format!("Downloaded {path}, click Record to start"));
                            }
                        }
                        Err(err) => {
                            snapshot.status_message =
                                Some(format!("Recorder download failed: {err}"));
                        }
                    }
                }
                ControlsCommand::StopRecording => {
                    if let Some(mut child) = recording_child.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                    snapshot.recording = false;
                    snapshot.status_message = Some("Recording stopped".to_owned());
                }
                ControlsCommand::SetRecordMic(enabled) => {
                    snapshot.record_mic = enabled;
                    snapshot.status_message = Some(if enabled {
                        "Microphone will be included".to_owned()
                    } else {
                        "Microphone muted".to_owned()
                    });
                }
                ControlsCommand::SetRecordOutput(enabled) => {
                    snapshot.record_output = enabled;
                    snapshot.status_message = Some(if enabled {
                        "Output audio will be included".to_owned()
                    } else {
                        "Output audio muted".to_owned()
                    });
                }
                _ => {}
            }
            changed = true;
        }

        if do_refresh_all {
            refresh_all(&mut backend, &mut snapshot, false);
            changed = true;
        } else {
            if do_refresh_wifi {
                refresh_wifi(&mut backend, &mut snapshot, true);
                changed = true;
            }
            if do_refresh_bt {
                refresh_bluetooth(&mut backend, &mut snapshot);
                changed = true;
            }
            if do_refresh_audio {
                refresh_audio(&mut backend, &mut snapshot);
                changed = true;
            }
        }

        if changed {
            if let Ok(mut g) = shared_controls_slot().lock() {
                g.0 = snapshot.clone();
            }
            let _ = snap_tx.send(snapshot.clone());
            on_wake();
        }
        if followup_wifi {
            schedule_delayed_refresh(cmd_tx.clone(), 950, ControlsCommand::RefreshWifi);
        }
        if followup_bt {
            schedule_delayed_refresh(cmd_tx.clone(), 950, ControlsCommand::RefreshBluetooth);
        }
    }
}

fn app_bin_dir() -> std::path::PathBuf {
    directories::ProjectDirs::from("com", "liebert", "dynamic-island")
        .map(|d| d.data_local_dir().join("bin"))
        .unwrap_or_else(|| std::path::PathBuf::from("bin"))
}

fn download_ffmpeg_backend() -> Result<String, String> {
    let bin_dir = app_bin_dir();
    std::fs::create_dir_all(&bin_dir).map_err(|e| format!("create bin dir: {e}"))?;
    let agent = crate::net::http_agent();

    #[cfg(windows)]
    {
        use std::io::Write;
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let url = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
        let zip_path = bin_dir.join("ffmpeg-download.zip");
        let extract_dir = bin_dir.join("ffmpeg-extract");
        let mut resp = agent
            .get(url)
            .header(
                "User-Agent",
                concat!("LiebertDynamicIsland/", env!("CARGO_PKG_VERSION")),
            )
            .config()
            .timeout_global(Some(Duration::from_secs(180)))
            .build()
            .call()
            .map_err(|e| format!("GET ffmpeg: {e}"))?;
        let mut reader = resp.body_mut().as_reader();
        let mut file = std::fs::File::create(&zip_path).map_err(|e| format!("create zip: {e}"))?;
        std::io::copy(&mut reader, &mut file).map_err(|e| format!("write zip: {e}"))?;
        file.flush().map_err(|e| format!("flush zip: {e}"))?;
        drop(file);

        let _ = std::fs::remove_dir_all(&extract_dir);
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force; $exe = Get-ChildItem -Path '{}' -Filter 'ffmpeg.exe' -Recurse | Select-Object -First 1; if ($exe) {{ Copy-Item $exe.FullName '{}' -Force }}",
            zip_path.display(),
            extract_dir.display(),
            extract_dir.display(),
            bin_dir.join("ffmpeg.exe").display(),
        );
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("extract ffmpeg: {e}"))?;
        let _ = std::fs::remove_file(&zip_path);
        let _ = std::fs::remove_dir_all(&extract_dir);
        let dest = bin_dir.join("ffmpeg.exe");
        if status.success() && dest.is_file() {
            return Ok(dest.to_string_lossy().into_owned());
        }
        Err("ffmpeg.exe not found in archive".to_owned())
    }

    #[cfg(target_os = "linux")]
    {
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
        let url = "https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz";
        let tar_path = bin_dir.join("ffmpeg-download.tar.xz");
        let extract_dir = bin_dir.join("ffmpeg-extract");
        let mut resp = agent
            .get(url)
            .header(
                "User-Agent",
                concat!("LiebertDynamicIsland/", env!("CARGO_PKG_VERSION")),
            )
            .config()
            .timeout_global(Some(Duration::from_secs(180)))
            .build()
            .call()
            .map_err(|e| format!("GET ffmpeg: {e}"))?;
        let mut reader = resp.body_mut().as_reader();
        let mut file = std::fs::File::create(&tar_path).map_err(|e| format!("create tar: {e}"))?;
        std::io::copy(&mut reader, &mut file).map_err(|e| format!("write tar: {e}"))?;
        file.flush().map_err(|e| format!("flush tar: {e}"))?;
        drop(file);

        let _ = std::fs::remove_dir_all(&extract_dir);
        std::fs::create_dir_all(&extract_dir).map_err(|e| format!("mkdir extract: {e}"))?;
        let status = std::process::Command::new("tar")
            .args([
                "-xJf",
                &tar_path.to_string_lossy(),
                "-C",
                &extract_dir.to_string_lossy(),
                "--strip-components=1",
            ])
            .status()
            .map_err(|e| format!("tar extract: {e}"))?;
        let _ = std::fs::remove_file(&tar_path);
        let extracted = extract_dir.join("ffmpeg");
        let dest = bin_dir.join("ffmpeg");
        if status.success() && extracted.is_file() {
            std::fs::rename(&extracted, &dest).map_err(|e| format!("move ffmpeg: {e}"))?;
            let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755));
            let _ = std::fs::remove_dir_all(&extract_dir);
            return Ok(dest.to_string_lossy().into_owned());
        }
        let _ = std::fs::remove_dir_all(&extract_dir);
        Err("ffmpeg binary not found in archive".to_owned())
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (bin_dir, agent);
        Err("Auto-download is only supported on Windows and Linux".to_owned())
    }
}

#[cfg(target_os = "linux")]
use linux_ctrl::{
    PlatformControlsState, capture_area, capture_fullscreen, connect_wifi, disconnect_wifi,
    refresh_all, refresh_audio, refresh_bluetooth, refresh_wifi, select_audio_output,
    set_bluetooth_connected, set_brightness_pct, set_volume_pct, start_recording, toggle_bluetooth,
    toggle_mute, toggle_night_light, toggle_wifi,
};

#[cfg(windows)]
use windows_ctrl::{
    PlatformControlsState, capture_area, capture_fullscreen, connect_wifi, disconnect_wifi,
    refresh_all, refresh_audio, refresh_bluetooth, refresh_wifi, select_audio_output,
    set_bluetooth_connected, set_brightness_pct, set_volume_pct, start_recording, toggle_bluetooth,
    toggle_mute, toggle_night_light, toggle_wifi,
};

#[cfg(not(any(target_os = "linux", windows)))]
mod fallback_ctrl {
    use super::*;
    pub struct PlatformControlsState;
    impl PlatformControlsState {
        pub fn new() -> Self {
            Self
        }
    }
    pub fn refresh_all(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot, _: bool) {}
    pub fn refresh_audio(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot) {}
    pub fn refresh_wifi(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot, _: bool) {}
    pub fn refresh_bluetooth(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot) {}
    pub fn set_volume_pct(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot, _: u8) {}
    pub fn toggle_mute(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot) {}
    pub fn set_brightness_pct(
        _: &mut PlatformControlsState,
        _: &mut SystemControlsSnapshot,
        _: u8,
    ) {
    }
    pub fn toggle_wifi(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot) {}
    pub fn connect_wifi(
        _: &mut PlatformControlsState,
        _: &mut SystemControlsSnapshot,
        _: &WifiNetwork,
        _: Option<&str>,
    ) {
    }
    pub fn disconnect_wifi(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot, _: &str) {
    }
    pub fn toggle_bluetooth(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot) {}
    pub fn set_bluetooth_connected(
        _: &mut PlatformControlsState,
        _: &mut SystemControlsSnapshot,
        _: &str,
        _: bool,
    ) {
    }
    pub fn select_audio_output(
        _: &mut PlatformControlsState,
        _: &mut SystemControlsSnapshot,
        _: &str,
    ) {
    }
    pub fn toggle_night_light(_: &mut PlatformControlsState, _: &mut SystemControlsSnapshot) {}
    pub fn capture_area(_: &mut SystemControlsSnapshot) {}
    pub fn capture_fullscreen(_: &mut SystemControlsSnapshot) {}
    pub fn start_recording(_: &SystemControlsSnapshot, _: bool) -> Option<std::process::Child> {
        None
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
use fallback_ctrl::*;

#[cfg(target_os = "linux")]
mod linux_ctrl {
    use super::*;
    use std::collections::HashMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use zbus::{Connection, OwnedObjectPath, OwnedVariant, Proxy, Variant};

    pub struct PlatformControlsState {
        has_wpctl: bool,
        has_pactl: bool,
        has_nmcli: bool,
        has_brightnessctl: bool,
        backlight_dir: Option<PathBuf>,
        night_light_child: Option<Child>,
        last_gamma_pct: Option<u8>,
    }

    impl PlatformControlsState {
        pub fn new() -> Self {
            Self {
                has_wpctl: cmd_exists("wpctl"),
                has_pactl: cmd_exists("pactl"),
                has_nmcli: cmd_exists("nmcli"),
                has_brightnessctl: cmd_exists("brightnessctl"),
                backlight_dir: find_sysfs_backlight(),
                night_light_child: None,
                last_gamma_pct: None,
            }
        }
    }

    fn cmd_exists(bin: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let p = dir.join(bin);
                p.is_file()
            })
        })
    }

    fn run_out(program: &str, args: &[&str]) -> Option<(bool, String, String)> {
        let out = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .ok()?;
        Some((
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ))
    }

    fn find_sysfs_backlight() -> Option<PathBuf> {
        let entries = fs::read_dir("/sys/class/backlight").ok()?;
        entries
            .flatten()
            .map(|e| e.path())
            .find(|p| p.join("brightness").is_file() && p.join("max_brightness").is_file())
    }

    fn read_sysfs_brightness(dir: &Path) -> Option<u8> {
        let cur: f32 = fs::read_to_string(dir.join("brightness"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let max: f32 = fs::read_to_string(dir.join("max_brightness"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        if max <= 0.0 {
            return None;
        }
        Some(((cur / max) * 100.0).round().clamp(0.0, 100.0) as u8)
    }

    pub fn refresh_all(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        rescan_wifi: bool,
    ) {
        refresh_audio(st, snap);
        refresh_brightness(st, snap);
        refresh_wifi(st, snap, rescan_wifi);
        refresh_bluetooth(st, snap);
        refresh_night_light(st, snap);
    }

    pub fn refresh_audio(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if st.has_wpctl {
            if let Some((true, out, _)) = run_out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])
                && let Some((vol, muted)) = parse_wpctl_volume(&out)
            {
                snap.volume_pct = vol;
                snap.muted = muted;
            }
            if let Some((true, status, _)) = run_out("wpctl", &["status"]) {
                let sinks = parse_wpctl_status_sinks(&status);
                if !sinks.is_empty() {
                    snap.audio_outputs = sinks;
                }
            }
            return;
        }

        if st.has_pactl {
            if let Some((true, out, _)) = run_out("pactl", &["get-sink-volume", "@DEFAULT_SINK@"])
                && let Some(pct) = parse_percent_token(&out)
            {
                snap.volume_pct = pct;
            }
            if let Some((true, out, _)) = run_out("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]) {
                snap.muted = out.to_ascii_lowercase().contains("yes");
            }
            let default_sink = run_out("pactl", &["get-default-sink"])
                .filter(|(ok, _, _)| *ok)
                .map(|(_, s, _)| s.trim().to_owned())
                .unwrap_or_default();
            if let Some((true, list, _)) = run_out("pactl", &["list", "short", "sinks"]) {
                snap.audio_outputs = list
                    .lines()
                    .filter_map(|line| {
                        let cols: Vec<&str> = line.split('\t').collect();
                        let name = cols.get(1)?.trim();
                        if name.is_empty() {
                            return None;
                        }
                        Some(AudioOutputDevice {
                            id: name.to_owned(),
                            name: name.replace('_', " "),
                            is_default: name == default_sink,
                        })
                    })
                    .collect();
            }
        }
    }

    pub fn set_volume_pct(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        pct: u8,
    ) {
        let clamped = pct.min(100);
        snap.volume_pct = clamped;
        if st.has_wpctl {
            let arg = format!("{clamped}%");
            let _ = run_out("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &arg]);
        } else if st.has_pactl {
            let arg = format!("{clamped}%");
            let _ = run_out("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &arg]);
        }
    }

    pub fn toggle_mute(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if st.has_wpctl {
            let _ = run_out("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
        } else if st.has_pactl {
            let _ = run_out("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "toggle"]);
        }
        refresh_audio(st, snap);
    }

    pub fn select_audio_output(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        id: &str,
    ) {
        if st.has_wpctl {
            let _ = run_out("wpctl", &["set-default", id]);
        } else if st.has_pactl {
            let _ = run_out("pactl", &["set-default-sink", id]);
        }
        refresh_audio(st, snap);
    }

    fn refresh_brightness(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if st.backlight_dir.is_none() {
            st.backlight_dir = find_sysfs_backlight();
        }
        if let Some(dir) = &st.backlight_dir
            && let Some(pct) = read_sysfs_brightness(dir)
        {
            snap.brightness_available = true;
            snap.brightness_pct = Some(pct);
            return;
        }
        if st.has_brightnessctl
            && let Some((true, out, _)) = run_out("brightnessctl", &["-c", "backlight", "-m"])
            && let Some(pct) = parse_percent_token(&out)
        {
            snap.brightness_available = true;
            snap.brightness_pct = Some(pct);
            return;
        }
        if cmd_exists("hyprctl")
            && let Some((true, out, _)) = run_out("hyprctl", &["hyprsunset", "gamma"])
            && let Ok(val) = out.trim().trim_end_matches('%').parse::<f32>()
        {
            let pct = val.round().clamp(10.0, 100.0) as u8;
            st.last_gamma_pct = Some(pct);
            snap.brightness_available = true;
            snap.brightness_pct = Some(pct);
            return;
        }
        snap.brightness_available = false;
        snap.brightness_pct = st.last_gamma_pct;
    }

    pub fn set_brightness_pct(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        pct: u8,
    ) {
        let clamped = pct.clamp(5, 100);
        if st.has_brightnessctl && st.backlight_dir.is_some() {
            let arg = format!("{clamped}%");
            if let Some((true, _, _)) = run_out("brightnessctl", &["-c", "backlight", "set", &arg])
            {
                snap.brightness_pct = Some(clamped);
                snap.brightness_available = true;
                return;
            }
        }
        if let Some(dir) = &st.backlight_dir
            && let Some(max) = fs::read_to_string(dir.join("max_brightness"))
                .ok()
                .and_then(|s| s.trim().parse::<f32>().ok())
        {
            let raw = ((max * clamped as f32) / 100.0).round().max(1.0) as u32;
            if fs::write(dir.join("brightness"), raw.to_string()).is_ok() {
                snap.brightness_pct = Some(clamped);
                snap.brightness_available = true;
                return;
            }
        }
        if cmd_exists("hyprctl") {
            let g = clamped.max(20);
            if let Some((true, _, _)) = run_out("hyprctl", &["hyprsunset", "gamma", &g.to_string()])
            {
                st.last_gamma_pct = Some(g);
                snap.brightness_pct = Some(g);
                snap.brightness_available = true;
                return;
            }
        }
        snap.brightness_pct = Some(clamped);
    }

    pub fn refresh_wifi(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        rescan: bool,
    ) {
        if !st.has_nmcli {
            snap.wifi_available = false;
            snap.wifi_enabled = false;
            snap.wifi_active_ssid = None;
            snap.wifi_networks.clear();
            return;
        }

        let Some((true, radio, _)) = run_out("nmcli", &["-t", "-f", "WIFI", "radio"]) else {
            snap.wifi_available = false;
            return;
        };
        let hw_ok = run_out("nmcli", &["-t", "-f", "WIFI-HW", "radio"])
            .map(|(_, hw, _)| hw.trim().eq_ignore_ascii_case("enabled"))
            .unwrap_or(true);
        let has_wifi_dev = run_out("nmcli", &["-t", "-f", "TYPE", "device"])
            .map(|(_, devs, _)| devs.lines().any(|l| l.trim() == "wifi"))
            .unwrap_or(hw_ok);

        snap.wifi_available = hw_ok && has_wifi_dev;
        snap.wifi_enabled = radio.trim().eq_ignore_ascii_case("enabled");

        if !snap.wifi_available || !snap.wifi_enabled {
            snap.wifi_active_ssid = None;
            snap.wifi_networks.clear();
            return;
        }

        let rescan_flag = if rescan { "yes" } else { "no" };
        if let Some((true, list, _)) = run_out(
            "nmcli",
            &[
                "-t",
                "-f",
                "IN-USE,SSID,SIGNAL,SECURITY",
                "device",
                "wifi",
                "list",
                "--rescan",
                rescan_flag,
            ],
        ) {
            snap.wifi_networks = parse_nmcli_wifi_list(&list);
            if let Some((true, conns, _)) =
                run_out("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"])
            {
                let profiles = parse_nmcli_wifi_profiles(&conns);
                apply_saved_wifi_profiles(&mut snap.wifi_networks, &profiles);
            }
            snap.wifi_active_ssid = snap
                .wifi_networks
                .iter()
                .find(|n| n.connected)
                .map(|n| n.ssid.clone());
        }
    }

    pub fn toggle_wifi(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if !st.has_nmcli {
            snap.status_message = Some("nmcli (NetworkManager) not available".to_owned());
            return;
        }
        let currently_on = run_out("nmcli", &["-t", "-f", "WIFI", "radio"])
            .map(|(_, out, _)| out.trim().eq_ignore_ascii_case("enabled"))
            .unwrap_or(snap.wifi_enabled);
        let want_on = !currently_on;
        let next = if want_on { "on" } else { "off" };
        match run_out("nmcli", &["radio", "wifi", next]) {
            Some((true, _, _)) => {
                snap.wifi_enabled = want_on;
                if !want_on {
                    snap.wifi_active_ssid = None;
                    snap.wifi_networks.clear();
                }
            }
            Some((false, _, err)) => {
                let msg = err.lines().next().unwrap_or("Wi-Fi toggle failed").trim();
                snap.status_message = Some(if msg.is_empty() {
                    "Wi-Fi toggle failed".to_owned()
                } else {
                    msg.to_owned()
                });
            }
            None => {
                snap.status_message = Some("Failed to execute nmcli".to_owned());
            }
        }
    }

    fn saved_wifi_profile(st: &PlatformControlsState, ssid: &str) -> Option<String> {
        if !st.has_nmcli {
            return None;
        }
        let (_, out, _) = run_out("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"])?;
        for name in parse_nmcli_wifi_profiles(&out).into_iter().take(32) {
            if name == ssid {
                return Some(name);
            }
            if let Some((_, saved_ssid, _)) = run_out(
                "nmcli",
                &["-g", "802-11-wireless.ssid", "connection", "show", &name],
            ) && saved_ssid.trim() == ssid
            {
                return Some(name);
            }
        }
        None
    }

    fn wifi_device_name() -> Option<String> {
        let (_, out, _) = run_out("nmcli", &["-t", "-f", "DEVICE,TYPE", "device", "status"])?;
        parse_nmcli_wifi_devices(&out).into_iter().next()
    }

    pub fn connect_wifi(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        net: &WifiNetwork,
        password: Option<&str>,
    ) {
        if !st.has_nmcli {
            snap.status_message = Some("nmcli (NetworkManager) not available".to_owned());
            return;
        }
        let result = if let Some(pw) = password.filter(|p| !p.is_empty()) {
            run_out(
                "nmcli",
                &["device", "wifi", "connect", &net.ssid, "password", pw],
            )
        } else {
            let profile = if net.profile_name.is_empty() {
                saved_wifi_profile(st, &net.ssid)
            } else {
                Some(net.profile_name.clone())
            };
            match profile.as_deref() {
                Some(profile) => run_out("nmcli", &["connection", "up", "id", profile]),
                None => run_out("nmcli", &["device", "wifi", "connect", &net.ssid]),
            }
        };
        if let Some((ok, _, err)) = result
            && !ok
        {
            let msg = err.lines().next().unwrap_or("Connect failed").trim();
            snap.status_message = Some(if msg.is_empty() {
                format!("Could not connect to {}", net.ssid)
            } else {
                msg.to_owned()
            });
        }
    }

    pub fn disconnect_wifi(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        ssid: &str,
    ) {
        if !st.has_nmcli {
            return;
        }
        let result = if let Some(profile) = saved_wifi_profile(st, ssid) {
            run_out("nmcli", &["connection", "down", "id", &profile])
        } else if let Some(device) = wifi_device_name() {
            run_out("nmcli", &["device", "disconnect", &device])
        } else {
            None
        };
        if let Some((ok, _, err)) = result
            && !ok
        {
            let msg = err.lines().next().unwrap_or("Disconnect failed").trim();
            if !msg.is_empty() {
                snap.status_message = Some(msg.to_owned());
            }
        }
    }

    type ManagedObjects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedVariant>>>;

    pub fn refresh_bluetooth(_st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        let Ok((objects,)) = zbus::block_on(async {
            let conn = Connection::system().await?;
            let proxy = Proxy::new(
                &conn,
                "org.bluez",
                "/",
                "org.freedesktop.DBus.ObjectManager",
            )
            .await?;
            proxy
                .call::<_, _, (ManagedObjects,)>("GetManagedObjects", &())
                .await
        }) else {
            snap.bt_available = false;
            snap.bt_enabled = false;
            snap.bt_devices.clear();
            snap.bt_active_device = None;
            return;
        };

        let mut adapter_found = false;
        let mut powered = false;
        let mut devices = Vec::new();

        for (path, ifaces) in &objects {
            if let Some(props) = ifaces.get("org.bluez.Adapter1") {
                adapter_found = true;
                powered |= props
                    .get("Powered")
                    .and_then(|v| bool::try_from(v).ok())
                    .unwrap_or(false);
            }
            if let Some(props) = ifaces.get("org.bluez.Device1") {
                let paired = props
                    .get("Paired")
                    .and_then(|v| bool::try_from(v).ok())
                    .unwrap_or(false);
                let connected = props
                    .get("Connected")
                    .and_then(|v| bool::try_from(v).ok())
                    .unwrap_or(false);
                if !paired && !connected {
                    continue;
                }
                let name = props
                    .get("Alias")
                    .or_else(|| props.get("Name"))
                    .and_then(|v| <&str>::try_from(v).ok())
                    .map(str::to_owned)
                    .or_else(|| {
                        props
                            .get("Address")
                            .and_then(|v| <&str>::try_from(v).ok())
                            .map(str::to_owned)
                    })
                    .unwrap_or_else(|| path.as_str().to_owned());
                devices.push(BluetoothDevice {
                    id: path.as_str().to_owned(),
                    name,
                    connected,
                    paired,
                });
            }
        }

        devices.sort_by(|a, b| {
            b.connected
                .cmp(&a.connected)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        snap.bt_available = adapter_found;
        snap.bt_enabled = adapter_found && powered;
        snap.bt_active_device = devices.iter().find(|d| d.connected).map(|d| d.name.clone());
        snap.bt_devices = devices;
    }

    pub fn toggle_bluetooth(_st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        let next = !snap.bt_enabled;
        match zbus::block_on(async {
            let conn = Connection::system().await?;
            let om = Proxy::new(
                &conn,
                "org.bluez",
                "/",
                "org.freedesktop.DBus.ObjectManager",
            )
            .await?;
            let (objects,) = om
                .call::<_, _, (ManagedObjects,)>("GetManagedObjects", &())
                .await?;
            let mut toggled = false;
            for (path, ifaces) in objects {
                if ifaces.contains_key("org.bluez.Adapter1") {
                    let p = Proxy::new(
                        &conn,
                        "org.bluez",
                        path.as_str(),
                        "org.freedesktop.DBus.Properties",
                    )
                    .await?;
                    if p.call::<_, _, ()>(
                        "Set",
                        &("org.bluez.Adapter1", "Powered", Variant::from(next)),
                    )
                    .await
                    .is_ok()
                    {
                        toggled = true;
                    }
                }
            }
            Ok::<bool, zbus::Error>(toggled)
        }) {
            Ok(true) => {
                snap.bt_enabled = next;
                if !next {
                    snap.bt_active_device = None;
                }
            }
            Ok(false) => {
                snap.status_message = Some("No BlueZ Bluetooth adapter found".to_owned());
            }
            Err(err) => {
                snap.status_message = Some(format!("Bluetooth: {err}"));
            }
        }
    }

    pub fn set_bluetooth_connected(
        _st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        device_path: &str,
        connect: bool,
    ) {
        let need_power = connect && !snap.bt_enabled;
        let method = if connect { "Connect" } else { "Disconnect" };
        if let Err(err) = zbus::block_on(async {
            let conn = Connection::system().await?;
            if need_power {
                let om = Proxy::new(
                    &conn,
                    "org.bluez",
                    "/",
                    "org.freedesktop.DBus.ObjectManager",
                )
                .await?;
                if let Ok((objects,)) = om
                    .call::<_, _, (ManagedObjects,)>("GetManagedObjects", &())
                    .await
                {
                    for (path, ifaces) in objects {
                        if ifaces.contains_key("org.bluez.Adapter1")
                            && let Ok(p) = Proxy::new(
                                &conn,
                                "org.bluez",
                                path.as_str(),
                                "org.freedesktop.DBus.Properties",
                            )
                            .await
                        {
                            let _ = p
                                .call::<_, _, ()>(
                                    "Set",
                                    &("org.bluez.Adapter1", "Powered", Variant::from(true)),
                                )
                                .await;
                        }
                    }
                }
            }
            let proxy = Proxy::new(&conn, "org.bluez", device_path, "org.bluez.Device1").await?;
            proxy.call::<_, _, ()>(method, &()).await
        }) {
            snap.status_message = Some(format!("Bluetooth: {err}"));
        }
    }

    fn is_gnome_color_session() -> bool {
        let desktop_gnome = std::env::var("XDG_CURRENT_DESKTOP")
            .ok()
            .is_some_and(|d| is_gnome_desktop_env(&d));
        desktop_gnome || process_running("gsd-color") || process_running("gsd-color-settings")
    }

    fn refresh_night_light(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if let Some(child) = &mut st.night_light_child
            && let Ok(Some(_)) = child.try_wait()
        {
            st.night_light_child = None;
        }
        if cmd_exists("hyprctl")
            && let Some((true, out, _)) = run_out("hyprctl", &["hyprsunset", "temperature"])
            && !out.contains("err")
        {
            snap.night_light_available = true;
            let temp = out.trim().parse::<u32>().unwrap_or(6500);
            snap.night_light_enabled = temp < 6000;
            return;
        }
        if is_gnome_color_session()
            && cmd_exists("gsettings")
            && let Some((true, out, _)) = run_out(
                "gsettings",
                &[
                    "get",
                    "org.gnome.settings-daemon.plugins.color",
                    "night-light-enabled",
                ],
            )
        {
            snap.night_light_available = true;
            snap.night_light_enabled = out.trim() == "true";
            return;
        }
        if cmd_exists("hyprsunset")
            || cmd_exists("wlsunset")
            || cmd_exists("gammastep")
            || cmd_exists("redshift")
        {
            snap.night_light_available = true;
            snap.night_light_enabled = st.night_light_child.is_some()
                || process_running("hyprsunset")
                || process_running("wlsunset")
                || process_running("gammastep");
            return;
        }
        snap.night_light_available = false;
    }

    fn process_running(name: &str) -> bool {
        run_out("pgrep", &["-x", name]).is_some_and(|(ok, _, _)| ok)
    }

    pub fn toggle_night_light(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if cmd_exists("hyprctl")
            && let Some((true, out, _)) = run_out("hyprctl", &["hyprsunset", "temperature"])
            && !out.contains("err")
        {
            let cur = out.trim().parse::<u32>().unwrap_or(6500);
            let enabling = cur >= 6000;
            if enabling {
                let _ = run_out("hyprctl", &["hyprsunset", "temperature", "4200"]);
            } else {
                let _ = run_out("hyprctl", &["hyprsunset", "identity"]);
            }
            snap.night_light_available = true;
            snap.night_light_enabled = enabling;
            return;
        }

        if is_gnome_color_session()
            && cmd_exists("gsettings")
            && let Some((true, out, _)) = run_out(
                "gsettings",
                &[
                    "get",
                    "org.gnome.settings-daemon.plugins.color",
                    "night-light-enabled",
                ],
            )
        {
            let next = if out.trim() == "true" {
                "false"
            } else {
                "true"
            };
            let _ = run_out(
                "gsettings",
                &[
                    "set",
                    "org.gnome.settings-daemon.plugins.color",
                    "night-light-enabled",
                    next,
                ],
            );
            snap.night_light_available = true;
            snap.night_light_enabled = next == "true";
            return;
        }

        let was_on = st.night_light_child.is_some()
            || process_running("hyprsunset")
            || process_running("wlsunset")
            || process_running("gammastep");

        if was_on {
            if let Some(mut c) = st.night_light_child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            for bin in ["hyprsunset", "wlsunset", "gammastep"] {
                let _ = run_out("pkill", &["-x", bin]);
            }
            if cmd_exists("redshift") {
                let _ = run_out("redshift", &["-x"]);
            }
            snap.night_light_enabled = false;
            return;
        }

        let child = if cmd_exists("hyprsunset") {
            Command::new("hyprsunset")
                .args(["-t", "4200"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
        } else if cmd_exists("wlsunset") {
            Command::new("wlsunset")
                .args(["-T", "4200", "-t", "4199"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
        } else if cmd_exists("gammastep") {
            Command::new("gammastep")
                .args(["-O", "4200"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
        } else if cmd_exists("redshift") {
            Command::new("redshift")
                .args(["-O", "4200"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok()
        } else {
            None
        };
        if let Some(c) = child {
            st.night_light_child = Some(c);
            snap.night_light_available = true;
            snap.night_light_enabled = true;
        } else {
            snap.status_message = Some("No Night Light backend found".to_owned());
        }
    }

    pub fn capture_area(snap: &mut SystemControlsSnapshot) {
        std::thread::sleep(Duration::from_millis(180));
        let dir = std::env::var_os("XDG_PICTURES_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Pictures")))
            .unwrap_or_else(|| PathBuf::from("Pictures"))
            .join("Screenshots");
        let _ = fs::create_dir_all(&dir);
        let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let file_name = format!("Screenshot_{stamp}.png");
        let out_path = dir.join(&file_name);

        let is_hypr = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
        if is_hypr && cmd_exists("hyprshot") {
            let dir_s = dir.to_string_lossy().into_owned();
            if Command::new("hyprshot")
                .args(["-m", "region", "-o", &dir_s, "-f", &file_name])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
            {
                snap.status_message = Some("Select area for screenshot".to_owned());
                return;
            }
        }

        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && cmd_exists("grim")
            && cmd_exists("slurp")
        {
            let path_s = out_path.to_string_lossy().into_owned();
            let has_wl_copy = cmd_exists("wl-copy");
            let _ = std::thread::Builder::new()
                .name("linux-screenshot".to_owned())
                .stack_size(128 * 1024)
                .spawn(move || {
                    if let Some((true, geom, _)) = run_out("slurp", &[]) {
                        let g = geom.trim();
                        if !g.is_empty()
                            && let Some((true, _, _)) = run_out("grim", &["-g", g, &path_s])
                            && has_wl_copy
                            && let Ok(bytes) = fs::read(&path_s)
                            && let Ok(mut child) = Command::new("wl-copy")
                                .args(["--type", "image/png"])
                                .stdin(Stdio::piped())
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .spawn()
                        {
                            use std::io::Write;
                            if let Some(mut stdin) = child.stdin.take() {
                                let _ = stdin.write_all(&bytes);
                            }
                            let _ = child.wait();
                        }
                    }
                });
            snap.status_message = Some(format!("Saving to Screenshots/{file_name}"));
            return;
        }

        for (bin, args) in [
            ("spectacle", &["-r"][..]),
            ("gnome-screenshot", &["-i"][..]),
            ("flameshot", &["gui"][..]),
            ("xfce4-screenshooter", &["-r"][..]),
        ] {
            if cmd_exists(bin)
                && Command::new(bin)
                    .args(args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .is_ok()
            {
                snap.status_message = Some(format!("Launched {bin}"));
                return;
            }
        }

        let opened = zbus::block_on(async {
            let conn = Connection::session().await?;
            let proxy = Proxy::new(
                &conn,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Screenshot",
            )
            .await?;
            let opts: HashMap<&str, Variant<'_>> =
                HashMap::from([("interactive", Variant::from(true))]);
            proxy
                .call::<_, _, OwnedObjectPath>("Screenshot", &("", opts))
                .await
                .map(|_| ())
        });
        if opened.is_ok() {
            snap.status_message = Some("Opened screenshot portal".to_owned());
            return;
        }
        snap.status_message = Some("No screenshot tool installed".to_owned());
    }

    fn screenshot_dir() -> PathBuf {
        std::env::var_os("XDG_PICTURES_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Pictures")))
            .unwrap_or_else(|| PathBuf::from("Pictures"))
            .join("Screenshots")
    }

    fn stamp_file(prefix: &str, ext: &str) -> PathBuf {
        let dir = screenshot_dir();
        let _ = fs::create_dir_all(&dir);
        dir.join(format!(
            "{prefix}_{}.{ext}",
            chrono::Local::now().format("%Y%m%d_%H%M%S")
        ))
    }

    pub fn capture_fullscreen(snap: &mut SystemControlsSnapshot) {
        std::thread::sleep(Duration::from_millis(180));
        let path = stamp_file("Screenshot", "png");
        let path_s = path.to_string_lossy().into_owned();
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && cmd_exists("grim")
            && Command::new("grim")
                .arg(&path_s)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
        {
            snap.status_message = Some(format!("Saving to {}", path.display()));
            return;
        }
        for (bin, args) in [
            ("gnome-screenshot", vec!["-f".to_owned(), path_s.clone()]),
            ("scrot", vec![path_s.clone()]),
            (
                "import",
                vec!["-window".to_owned(), "root".to_owned(), path_s.clone()],
            ),
        ] {
            if cmd_exists(bin)
                && Command::new(bin)
                    .args(&args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .is_ok()
            {
                snap.status_message = Some(format!("Saving to {}", path.display()));
                return;
            }
        }
        snap.status_message = Some("No fullscreen screenshot tool installed".to_owned());
    }

    pub fn start_recording(snap: &SystemControlsSnapshot, area: bool) -> Option<Child> {
        let path = stamp_file("Recording", "mp4");
        let path_s = path.to_string_lossy().into_owned();
        let geometry = if area && cmd_exists("slurp") {
            run_out("slurp", &[]).and_then(|(_, out, _)| parse_slurp_geometry(out.trim()))
        } else {
            None
        };
        if std::env::var_os("WAYLAND_DISPLAY").is_some() && cmd_exists("wf-recorder") {
            let mut args = vec!["-f".to_owned(), path_s.clone()];
            if let Some((x, y, w, h)) = geometry {
                args.push("-g".to_owned());
                args.push(format!("{x},{y} {w}x{h}"));
            }
            if snap.record_mic || snap.record_output {
                args.push("--audio".to_owned());
            }
            return Command::new("wf-recorder")
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok();
        }
        if cmd_exists("ffmpeg") {
            let mut input = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".to_owned());
            let video_size = geometry.map(|(x, y, w, h)| {
                input = format!("{input}+{x},{y}");
                format!("{w}x{h}")
            });
            let mut args = vec![
                "-y".to_owned(),
                "-f".to_owned(),
                "x11grab".to_owned(),
                "-framerate".to_owned(),
                "30".to_owned(),
            ];
            if let Some(size) = &video_size {
                args.extend(["-video_size".to_owned(), size.clone()]);
            }
            args.extend(["-i".to_owned(), input]);
            if snap.record_mic {
                args.extend([
                    "-f".to_owned(),
                    "pulse".to_owned(),
                    "-i".to_owned(),
                    "default".to_owned(),
                ]);
            }
            if snap.record_output {
                args.extend([
                    "-f".to_owned(),
                    "pulse".to_owned(),
                    "-i".to_owned(),
                    "@DEFAULT_SINK@.monitor".to_owned(),
                ]);
            }
            args.extend([
                "-c:v".to_owned(),
                "libx264".to_owned(),
                "-preset".to_owned(),
                "ultrafast".to_owned(),
                path_s,
            ]);
            return Command::new("ffmpeg")
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok();
        }
        None
    }
}

#[cfg(windows)]
mod windows_ctrl {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use windows::Devices::Radios::{Radio, RadioKind, RadioState};
    use windows::Win32::Devices::Bluetooth::{
        BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS, BLUETOOTH_SERVICE_DISABLE,
        BLUETOOTH_SERVICE_ENABLE, BluetoothFindDeviceClose, BluetoothFindFirstDevice,
        BluetoothFindNextDevice, BluetoothSetServiceState, HBLUETOOTH_DEVICE_FIND,
    };
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
    };
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        DEVICE_STATE_ACTIVE, ERole, IMMDeviceEnumerator, MMDeviceEnumerator, eCommunications,
        eConsole, eMultimedia, eRender,
    };
    use windows::Win32::NetworkManagement::WiFi::{
        WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_PARAMETERS,
        WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanConnect, WlanDisconnect, WlanEnumInterfaces,
        WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle, WlanScan, WlanSetProfile,
        dot11_BSS_type_any, wlan_connection_mode_profile, wlan_interface_state_connected,
    };
    use windows::Win32::System::Com::StructuredStorage::{
        PropVariantClear, PropVariantToStringAlloc,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        STGM_READ,
    };
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_VALUE_TYPE, RegCloseKey,
        RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{BOOL, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, w};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const AUDIO_SINK_UUID: GUID = GUID::from_u128(0x0000110B_0000_1000_8000_00805F9B34FB);
    const HANDSFREE_UUID: GUID = GUID::from_u128(0x0000111E_0000_1000_8000_00805F9B34FB);

    const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

    const NIGHT_LIGHT_PATHS: [PCWSTR; 2] = [
        w!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate"
        ),
        w!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\Cache\\DefaultAccount\\$$windows.data.bluelightreduction.bluelightreductionstate\\Current"
        ),
    ];

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum BrightnessMode {
        Unknown,
        DdcCi,
        Wmi,
    }

    pub struct PlatformControlsState {
        brightness_mode: BrightnessMode,
    }

    impl PlatformControlsState {
        pub fn new() -> Self {
            Self {
                brightness_mode: BrightnessMode::Unknown,
            }
        }
    }

    pub fn init_thread_com() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }

    fn pwstr_to_string_and_free(p: PWSTR) -> Option<String> {
        if p.is_null() {
            return None;
        }
        let s = unsafe { p.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(p.as_ptr().cast::<c_void>())) };
        s
    }

    fn utf16_z_to_string(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end]).trim().to_owned()
    }

    pub fn refresh_all(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        rescan_wifi: bool,
    ) {
        refresh_audio(st, snap);
        refresh_brightness(st, snap);
        refresh_radios_and_wifi_bt(st, snap, rescan_wifi);
        refresh_night_light(st, snap);
    }

    pub fn refresh_audio(_st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        let Ok(enumerator) = (unsafe {
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        }) else {
            return;
        };

        let mut default_id = None;
        if let Ok(def_dev) = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) } {
            if let Ok(id_pw) = unsafe { def_dev.GetId() } {
                default_id = pwstr_to_string_and_free(id_pw);
            }
            if let Ok(ep_vol) =
                unsafe { def_dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
            {
                if let Ok(scalar) = unsafe { ep_vol.GetMasterVolumeLevelScalar() } {
                    snap.volume_pct = (scalar * 100.0).round().clamp(0.0, 100.0) as u8;
                }
                if let Ok(muted) = unsafe { ep_vol.GetMute() } {
                    snap.muted = muted.as_bool();
                }
            }
        }

        if let Ok(col) = unsafe { enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) } {
            let count = unsafe { col.GetCount() }.unwrap_or(0);
            let mut outputs = Vec::with_capacity(count as usize);
            for i in 0..count {
                let Ok(dev) = (unsafe { col.Item(i) }) else {
                    continue;
                };
                let Some(id) = (unsafe { dev.GetId() })
                    .ok()
                    .and_then(pwstr_to_string_and_free)
                else {
                    continue;
                };
                let friendly = unsafe { dev.OpenPropertyStore(STGM_READ) }
                    .ok()
                    .and_then(|store| {
                        let mut prop = unsafe { store.GetValue(&PKEY_Device_FriendlyName) }.ok()?;
                        let pw = unsafe { PropVariantToStringAlloc(&prop) }.ok();
                        let _ = unsafe { PropVariantClear(&mut prop) };
                        pw.and_then(pwstr_to_string_and_free)
                    })
                    .unwrap_or_else(|| "Audio Output".to_owned());
                outputs.push(AudioOutputDevice {
                    is_default: default_id.as_deref() == Some(id.as_str()),
                    id,
                    name: friendly,
                });
            }
            snap.audio_outputs = outputs;
        }
    }

    pub fn set_volume_pct(
        _st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        pct: u8,
    ) {
        let clamped = pct.min(100);
        snap.volume_pct = clamped;
        let Ok(enumerator) = (unsafe {
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        }) else {
            return;
        };
        if let Ok(def_dev) = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }
            && let Ok(ep_vol) =
                unsafe { def_dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
        {
            let _ = unsafe {
                ep_vol.SetMasterVolumeLevelScalar(f32::from(clamped) / 100.0, std::ptr::null())
            };
        }
    }

    pub fn toggle_mute(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        let Ok(enumerator) = (unsafe {
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        }) else {
            return;
        };
        if let Ok(def_dev) = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia) }
            && let Ok(ep_vol) =
                unsafe { def_dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
            && let Ok(cur) = unsafe { ep_vol.GetMute() }
        {
            let next = !cur.as_bool();
            let _ = unsafe { ep_vol.SetMute(next, std::ptr::null()) };
            snap.muted = next;
        }
        refresh_audio(st, snap);
    }

    #[repr(C)]
    struct PolicyConfigVtbl {
        // IUnknown (0..2)
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        // IPolicyConfig slots 3..12 before SetDefaultEndpoint (slot 13)
        _reserved: [usize; 10],
        set_default_endpoint: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT,
    }

    pub fn select_audio_output(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        id: &str,
    ) {
        let wide_id = HSTRING::from(id);
        let mut applied = false;
        if let Ok(unk) =
            unsafe { CoCreateInstance::<_, IUnknown>(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL) }
        {
            let mut pc_ptr: *mut c_void = std::ptr::null_mut();
            let hr = unsafe { unk.query(&IID_POLICY_CONFIG, &mut pc_ptr) };
            if hr.is_ok() && !pc_ptr.is_null() {
                let vtbl_ptr = unsafe { *(pc_ptr as *const *const PolicyConfigVtbl) };
                for role in [eConsole, eMultimedia, eCommunications] {
                    let res = unsafe {
                        ((*vtbl_ptr).set_default_endpoint)(pc_ptr, PCWSTR(wide_id.as_ptr()), role)
                    };
                    if res.is_ok() {
                        applied = true;
                    }
                }
                unsafe { ((*vtbl_ptr).release)(pc_ptr) };
            }
        }
        if !applied {
            snap.status_message = Some("Could not switch audio endpoint".to_owned());
        }
        refresh_audio(st, snap);
    }

    struct DdcBrightnessCtx {
        target_pct: Option<u32>,
        read_pct: Option<u8>,
        updated: bool,
    }

    unsafe extern "system" fn enum_monitor_brightness_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let ctx = unsafe { &mut *(data.0 as *mut DdcBrightnessCtx) };
        let mut count = 0u32;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count) }.is_err()
            || count == 0
        {
            return BOOL(1);
        }
        let mut mons = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(hmon, &mut mons) }.is_err() {
            return BOOL(1);
        }
        for mon in &mons {
            let (mut min_b, mut cur_b, mut max_b) = (0u32, 0u32, 0u32);
            if unsafe {
                GetMonitorBrightness(mon.hPhysicalMonitor, &mut min_b, &mut cur_b, &mut max_b)
            } != 0
                && max_b > min_b
            {
                if let Some(target_pct) = ctx.target_pct {
                    let scaled = min_b + ((max_b - min_b) * target_pct.min(100) + 50) / 100;
                    if unsafe { SetMonitorBrightness(mon.hPhysicalMonitor, scaled) } != 0 {
                        ctx.updated = true;
                    }
                } else {
                    let pct = ((cur_b.saturating_sub(min_b)) * 100 + (max_b - min_b) / 2)
                        / (max_b - min_b);
                    ctx.read_pct = Some(pct.min(100) as u8);
                }
            }
        }
        let _ = unsafe { DestroyPhysicalMonitors(&mons) };
        BOOL(1)
    }

    fn query_wmi_brightness() -> Option<u8> {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness | Select-Object -First 1).CurrentBrightness",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u8>()
            .ok()
            .map(|v| v.min(100))
    }

    fn set_wmi_brightness(pct: u8) -> bool {
        let script = format!(
            "Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{{Timeout=1;Brightness={}}}",
            pct.min(100)
        );
        Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .output()
            .is_ok_and(|o| o.status.success())
    }

    fn refresh_brightness(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if st.brightness_mode != BrightnessMode::Wmi {
            let mut ctx = DdcBrightnessCtx {
                target_pct: None,
                read_pct: None,
                updated: false,
            };
            let _ = unsafe {
                EnumDisplayMonitors(
                    None,
                    None,
                    Some(enum_monitor_brightness_cb),
                    LPARAM(&mut ctx as *mut DdcBrightnessCtx as isize),
                )
            };
            if let Some(pct) = ctx.read_pct {
                st.brightness_mode = BrightnessMode::DdcCi;
                snap.brightness_available = true;
                snap.brightness_pct = Some(pct);
                return;
            }
        }

        if let Some(pct) = query_wmi_brightness() {
            st.brightness_mode = BrightnessMode::Wmi;
            snap.brightness_available = true;
            snap.brightness_pct = Some(pct);
        } else {
            snap.brightness_available = false;
        }
    }

    pub fn set_brightness_pct(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        pct: u8,
    ) {
        let clamped = pct.min(100);
        snap.brightness_pct = Some(clamped);
        if st.brightness_mode != BrightnessMode::Wmi {
            let mut ctx = DdcBrightnessCtx {
                target_pct: Some(u32::from(clamped)),
                read_pct: None,
                updated: false,
            };
            let _ = unsafe {
                EnumDisplayMonitors(
                    None,
                    None,
                    Some(enum_monitor_brightness_cb),
                    LPARAM(&mut ctx as *mut DdcBrightnessCtx as isize),
                )
            };
            if ctx.updated {
                st.brightness_mode = BrightnessMode::DdcCi;
                snap.brightness_available = true;
                return;
            }
        }
        if set_wmi_brightness(clamped) {
            st.brightness_mode = BrightnessMode::Wmi;
            snap.brightness_available = true;
        }
    }

    fn refresh_radios_and_wifi_bt(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        rescan_wifi: bool,
    ) {
        let mut wifi_radio_state = None;
        let mut bt_radio_state = None;
        let _ = Radio::RequestAccessAsync().and_then(|op| op.join());
        if let Ok(radios) = Radio::GetRadiosAsync().and_then(|op| op.join()) {
            for r in &radios {
                let Ok(kind) = r.Kind() else { continue };
                let on = r.State().is_ok_and(|s| s == RadioState::On);
                if kind == RadioKind::WiFi {
                    wifi_radio_state = Some(on);
                } else if kind == RadioKind::Bluetooth {
                    bt_radio_state = Some(on);
                }
            }
        }

        refresh_wifi_with_radio(st, snap, wifi_radio_state, rescan_wifi);
        refresh_bluetooth_with_radio(snap, bt_radio_state);
    }

    fn refresh_wifi_with_radio(
        _st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        radio_on: Option<bool>,
        rescan: bool,
    ) {
        let mut neg = 0u32;
        let mut handle = HANDLE::default();
        if unsafe { WlanOpenHandle(2, None, &mut neg, &mut handle) } != 0 {
            snap.wifi_available = radio_on.is_some();
            snap.wifi_enabled = radio_on.unwrap_or(false);
            snap.wifi_networks.clear();
            snap.wifi_active_ssid = None;
            return;
        }

        let mut iface_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let enum_ok = unsafe { WlanEnumInterfaces(handle, None, &mut iface_ptr) } == 0
            && !iface_ptr.is_null();
        let mut networks = Vec::new();
        let mut active_ssid = None;
        let mut any_iface = false;

        if enum_ok {
            let n_ifaces = unsafe { (*iface_ptr).dwNumberOfItems } as usize;
            let ifaces = unsafe {
                std::slice::from_raw_parts((*iface_ptr).InterfaceInfo.as_ptr(), n_ifaces)
            };
            for iface in ifaces {
                any_iface = true;
                if rescan && radio_on != Some(false) {
                    let _ = unsafe { WlanScan(handle, &iface.InterfaceGuid, None, None, None) };
                }
                let mut net_ptr: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
                if unsafe {
                    WlanGetAvailableNetworkList(handle, &iface.InterfaceGuid, 0, None, &mut net_ptr)
                } == 0
                    && !net_ptr.is_null()
                {
                    let n_nets = unsafe { (*net_ptr).dwNumberOfItems } as usize;
                    let nets =
                        unsafe { std::slice::from_raw_parts((*net_ptr).Network.as_ptr(), n_nets) };
                    for net in nets {
                        let len = (net.dot11Ssid.uSSIDLength as usize).min(32);
                        let ssid = String::from_utf8_lossy(&net.dot11Ssid.ucSSID[..len])
                            .trim()
                            .to_owned();
                        if ssid.is_empty() {
                            continue;
                        }
                        let connected = (net.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED) != 0
                            && iface.isState == wlan_interface_state_connected;
                        let profile = utf16_z_to_string(&net.strProfileName);
                        if connected && active_ssid.is_none() {
                            active_ssid = Some(ssid.clone());
                        }
                        merge_wifi_candidate(
                            &mut networks,
                            WifiNetwork {
                                ssid,
                                signal: net.wlanSignalQuality.min(100) as u8,
                                connected,
                                secured: net.bSecurityEnabled.as_bool(),
                                profile_name: profile,
                            },
                        );
                    }
                    unsafe { WlanFreeMemory(net_ptr.cast::<c_void>()) };
                }
            }
            unsafe { WlanFreeMemory(iface_ptr.cast::<c_void>()) };
        }
        unsafe { WlanCloseHandle(handle, None) };

        sort_wifi_networks(&mut networks);
        snap.wifi_available = radio_on.is_some() || any_iface;
        snap.wifi_enabled = radio_on.unwrap_or(any_iface && !networks.is_empty());
        snap.wifi_active_ssid = active_ssid;
        snap.wifi_networks = networks;
    }

    pub fn refresh_wifi(
        st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        rescan: bool,
    ) {
        refresh_radios_and_wifi_bt(st, snap, rescan);
    }

    pub fn toggle_wifi(_st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if let Some(next_on) = toggle_radio_kind_flipped(RadioKind::WiFi, snap.wifi_enabled) {
            snap.wifi_enabled = next_on;
            if !next_on {
                snap.wifi_active_ssid = None;
                snap.wifi_networks.clear();
            }
        } else {
            snap.status_message = Some("Wi-Fi radio control unavailable".to_owned());
        }
    }

    pub fn connect_wifi(
        _st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        net: &WifiNetwork,
        password: Option<&str>,
    ) {
        let mut neg = 0u32;
        let mut handle = HANDLE::default();
        if unsafe { WlanOpenHandle(2, None, &mut neg, &mut handle) } != 0 {
            snap.status_message = Some("WLAN service unavailable".to_owned());
            return;
        }
        let mut iface_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let mut connected_ok = false;
        if unsafe { WlanEnumInterfaces(handle, None, &mut iface_ptr) } == 0 && !iface_ptr.is_null()
        {
            let n_ifaces = unsafe { (*iface_ptr).dwNumberOfItems } as usize;
            let ifaces = unsafe {
                std::slice::from_raw_parts((*iface_ptr).InterfaceInfo.as_ptr(), n_ifaces)
            };
            if let Some(first) = ifaces.first() {
                let mut target_profile: Option<&str> = Some(if net.profile_name.is_empty() {
                    &net.ssid
                } else {
                    &net.profile_name
                });
                if let Some(pw) = password.filter(|p| !p.is_empty()) {
                    let xml = build_wpa2_profile_xml(&net.ssid, pw);
                    let wide_xml = HSTRING::from(xml.as_str());
                    let mut reason = 0u32;
                    let set_rc = unsafe {
                        WlanSetProfile(
                            handle,
                            &first.InterfaceGuid,
                            0,
                            PCWSTR(wide_xml.as_ptr()),
                            PCWSTR::null(),
                            true,
                            None,
                            &mut reason,
                        )
                    };
                    if set_rc == 0 {
                        target_profile = Some(&net.ssid);
                    } else {
                        target_profile = None;
                    }
                }
                if let Some(prof_name) = target_profile {
                    let wide_prof = HSTRING::from(prof_name);
                    let params = WLAN_CONNECTION_PARAMETERS {
                        wlanConnectionMode: wlan_connection_mode_profile,
                        strProfile: PCWSTR(wide_prof.as_ptr()),
                        pDot11Ssid: std::ptr::null_mut(),
                        pDesiredBssidList: std::ptr::null_mut(),
                        dot11BssType: dot11_BSS_type_any,
                        dwFlags: 0,
                    };
                    connected_ok =
                        unsafe { WlanConnect(handle, &first.InterfaceGuid, &params, None) } == 0;
                }
            }
            unsafe { WlanFreeMemory(iface_ptr.cast::<c_void>()) };
        }
        unsafe { WlanCloseHandle(handle, None) };

        if !connected_ok {
            let _ = unsafe {
                ShellExecuteW(
                    Some(HWND::default()),
                    w!("open"),
                    w!("ms-availablenetworks:"),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
            };
            snap.status_message = Some(format!(
                "Enter credentials for {} in Windows Wi-Fi",
                net.ssid
            ));
        }
    }

    pub fn disconnect_wifi(
        _st: &mut PlatformControlsState,
        _snap: &mut SystemControlsSnapshot,
        _ssid: &str,
    ) {
        let mut neg = 0u32;
        let mut handle = HANDLE::default();
        if unsafe { WlanOpenHandle(2, None, &mut neg, &mut handle) } != 0 {
            return;
        }
        let mut iface_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        if unsafe { WlanEnumInterfaces(handle, None, &mut iface_ptr) } == 0 && !iface_ptr.is_null()
        {
            let n_ifaces = unsafe { (*iface_ptr).dwNumberOfItems } as usize;
            let ifaces = unsafe {
                std::slice::from_raw_parts((*iface_ptr).InterfaceInfo.as_ptr(), n_ifaces)
            };
            for iface in ifaces {
                let _ = unsafe { WlanDisconnect(handle, &iface.InterfaceGuid, None) };
            }
            unsafe { WlanFreeMemory(iface_ptr.cast::<c_void>()) };
        }
        unsafe { WlanCloseHandle(handle, None) };
    }

    fn enum_win_bt_devices() -> Vec<BluetoothDevice> {
        let mut out = Vec::new();
        let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: BOOL(1),
            fReturnRemembered: BOOL(1),
            fReturnUnknown: BOOL(0),
            fReturnConnected: BOOL(1),
            fIssueInquiry: BOOL(0),
            cTimeoutMultiplier: 0,
            hRadio: HANDLE::default(),
        };
        let mut info = BLUETOOTH_DEVICE_INFO {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
            ..Default::default()
        };
        let Ok(find_handle): Result<HBLUETOOTH_DEVICE_FIND, _> =
            (unsafe { BluetoothFindFirstDevice(&params, &mut info) })
        else {
            return out;
        };

        loop {
            let name = utf16_z_to_string(&info.szName);
            let addr = unsafe { info.Address.Anonymous.ullLong };
            if !name.is_empty() {
                out.push(BluetoothDevice {
                    id: addr.to_string(),
                    name,
                    connected: info.fConnected.as_bool(),
                    paired: info.fRemembered.as_bool() || info.fAuthenticated.as_bool(),
                });
            }
            if unsafe { BluetoothFindNextDevice(find_handle, &mut info) }.is_err() {
                break;
            }
        }
        let _ = unsafe { BluetoothFindDeviceClose(find_handle) };
        out.sort_by(|a, b| {
            b.connected
                .cmp(&a.connected)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        out
    }

    fn refresh_bluetooth_with_radio(snap: &mut SystemControlsSnapshot, radio_on: Option<bool>) {
        let devices = enum_win_bt_devices();
        snap.bt_available = radio_on.is_some() || !devices.is_empty();
        snap.bt_enabled = radio_on.unwrap_or(!devices.is_empty());
        snap.bt_active_device = devices.iter().find(|d| d.connected).map(|d| d.name.clone());
        snap.bt_devices = devices;
    }

    pub fn refresh_bluetooth(_st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        let mut bt_on = None;
        if let Ok(radios) = Radio::GetRadiosAsync().and_then(|op| op.join()) {
            for r in &radios {
                if r.Kind().is_ok_and(|k| k == RadioKind::Bluetooth) {
                    bt_on = Some(r.State().is_ok_and(|s| s == RadioState::On));
                }
            }
        }
        refresh_bluetooth_with_radio(snap, bt_on);
    }

    fn toggle_radio_kind_flipped(kind: RadioKind, fallback_on: bool) -> Option<bool> {
        let _ = Radio::RequestAccessAsync().and_then(|op| op.join());
        let mut next_state: Option<bool> = None;
        if let Ok(radios) = Radio::GetRadiosAsync().and_then(|op| op.join()) {
            for r in &radios {
                if r.Kind().is_ok_and(|k| k == kind) {
                    let cur = r
                        .State()
                        .map(|s| s == RadioState::On)
                        .unwrap_or(fallback_on);
                    let want = !cur;
                    let target = if want {
                        RadioState::On
                    } else {
                        RadioState::Off
                    };
                    if let Ok(op) = r.SetStateAsync(target)
                        && op.join().is_ok()
                    {
                        next_state = Some(want);
                    }
                }
            }
        }
        next_state
    }

    pub fn toggle_bluetooth(_st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if let Some(next_on) = toggle_radio_kind_flipped(RadioKind::Bluetooth, snap.bt_enabled) {
            snap.bt_enabled = next_on;
            if !next_on {
                snap.bt_active_device = None;
            }
        } else {
            snap.status_message = Some("Bluetooth radio control unavailable".to_owned());
        }
    }

    pub fn set_bluetooth_connected(
        _st: &mut PlatformControlsState,
        snap: &mut SystemControlsSnapshot,
        id: &str,
        connect: bool,
    ) {
        let Ok(target_addr) = id.parse::<u64>() else {
            return;
        };
        // shortcut: toggles audio services only; upgrade to device connect API for general devices.
        let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: BOOL(1),
            fReturnRemembered: BOOL(1),
            fReturnUnknown: BOOL(0),
            fReturnConnected: BOOL(1),
            fIssueInquiry: BOOL(0),
            cTimeoutMultiplier: 0,
            hRadio: HANDLE::default(),
        };
        let mut info = BLUETOOTH_DEVICE_INFO {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
            ..Default::default()
        };
        let mut matched = None;
        if let Ok(h) = unsafe { BluetoothFindFirstDevice(&params, &mut info) } {
            loop {
                let addr = unsafe { info.Address.Anonymous.ullLong };
                if addr == target_addr {
                    matched = Some(info);
                    break;
                }
                if unsafe { BluetoothFindNextDevice(h, &mut info) }.is_err() {
                    break;
                }
            }
            let _ = unsafe { BluetoothFindDeviceClose(h) };
        }

        if let Some(dev_info) = matched {
            let flag = if connect {
                BLUETOOTH_SERVICE_ENABLE
            } else {
                BLUETOOTH_SERVICE_DISABLE
            };
            let rc1 = unsafe { BluetoothSetServiceState(None, &dev_info, &AUDIO_SINK_UUID, flag) };
            let rc2 = unsafe { BluetoothSetServiceState(None, &dev_info, &HANDSFREE_UUID, flag) };
            if rc1 != 0 && rc2 != 0 {
                let _ = unsafe {
                    ShellExecuteW(
                        Some(HWND::default()),
                        w!("open"),
                        w!("ms-settings:bluetooth"),
                        PCWSTR::null(),
                        PCWSTR::null(),
                        SW_SHOWNORMAL,
                    )
                };
                snap.status_message = Some("Opened Windows Bluetooth settings".to_owned());
            }
        }
    }

    fn read_night_light_blob() -> Option<(PCWSTR, Vec<u8>)> {
        for &subkey in &NIGHT_LIGHT_PATHS {
            let mut hkey = HKEY::default();
            if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey, None, KEY_READ, &mut hkey) }.0 != 0
            {
                continue;
            }
            let mut val_type = REG_VALUE_TYPE(0);
            let mut len = 0u32;
            let ok_len = unsafe {
                RegQueryValueExW(
                    hkey,
                    w!("Data"),
                    None,
                    Some(&mut val_type),
                    None,
                    Some(&mut len),
                )
            };
            if ok_len.0 == 0 && len > 20 && len < 1024 {
                let mut buf = vec![0u8; len as usize];
                let ok_data = unsafe {
                    RegQueryValueExW(
                        hkey,
                        w!("Data"),
                        None,
                        Some(&mut val_type),
                        Some(buf.as_mut_ptr()),
                        Some(&mut len),
                    )
                };
                let _ = unsafe { RegCloseKey(hkey) };
                if ok_data.0 == 0 {
                    buf.truncate(len as usize);
                    return Some((subkey, buf));
                }
            } else {
                let _ = unsafe { RegCloseKey(hkey) };
            }
        }
        None
    }

    fn refresh_night_light(_st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if let Some((_, data)) = read_night_light_blob() {
            snap.night_light_available = true;
            snap.night_light_enabled = is_cloudstore_night_light_enabled(&data);
        } else {
            snap.night_light_available = false;
        }
    }

    pub fn toggle_night_light(st: &mut PlatformControlsState, snap: &mut SystemControlsSnapshot) {
        if let Some((subkey, data)) = read_night_light_blob()
            && let Some((next_bytes, next_enabled)) = toggle_cloudstore_night_light_bytes(&data)
        {
            let mut hkey = HKEY::default();
            if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey, None, KEY_SET_VALUE, &mut hkey) }.0
                == 0
            {
                let res = unsafe {
                    RegSetValueExW(hkey, w!("Data"), None, REG_BINARY, Some(&next_bytes))
                };
                let _ = unsafe { RegCloseKey(hkey) };
                if res.0 == 0 {
                    snap.night_light_available = true;
                    snap.night_light_enabled = next_enabled;
                    return;
                }
            }
        }
        let _ = unsafe {
            ShellExecuteW(
                Some(HWND::default()),
                w!("open"),
                w!("ms-settings:nightlight"),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        snap.status_message = Some("Opened Night Light settings".to_owned());
        refresh_night_light(st, snap);
    }

    pub fn capture_area(snap: &mut SystemControlsSnapshot) {
        std::thread::sleep(Duration::from_millis(180));
        let rc = unsafe {
            ShellExecuteW(
                Some(HWND::default()),
                w!("open"),
                w!("ms-screenclip:"),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if rc.0 as isize <= 32 {
            snap.status_message = Some("Could not launch Windows Snipping Tool".to_owned());
        } else {
            snap.status_message = Some("Snipping overlay launched".to_owned());
        }
    }

    fn find_ffmpeg() -> Option<std::path::PathBuf> {
        let local = super::app_bin_dir().join("ffmpeg.exe");
        if local.is_file() {
            return Some(local);
        }
        std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|dir| dir.join("ffmpeg.exe"))
                .find(|p| p.is_file())
        })
    }

    fn recording_path() -> String {
        let dir = std::env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("Pictures")
            .join("Screenshots");
        let _ = std::fs::create_dir_all(&dir);
        dir.join(format!(
            "Recording_{}.mp4",
            chrono::Local::now().format("%Y%m%d_%H%M%S")
        ))
        .to_string_lossy()
        .into_owned()
    }

    pub fn capture_fullscreen(snap: &mut SystemControlsSnapshot) {
        std::thread::sleep(Duration::from_millis(180));
        let dir = std::env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("Pictures")
            .join("Screenshots");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir
            .join(format!(
                "Screenshot_{}.png",
                chrono::Local::now().format("%Y%m%d_%H%M%S")
            ))
            .to_string_lossy()
            .into_owned();
        let ps_path = path.replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height; $g=[System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $bmp.Save('{ps_path}'); $g.Dispose(); $bmp.Dispose()"
        );
        if Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            snap.status_message = Some(format!("Saving to {path}"));
        } else {
            snap.status_message = Some("Fullscreen screenshot failed".to_owned());
        }
    }

    pub fn start_recording(snap: &SystemControlsSnapshot, _area: bool) -> Option<Child> {
        let ffmpeg_bin = find_ffmpeg()?;
        // shortcut: Windows area recording uses fullscreen gdigrab, upgrade when Graphics Capture is available.
        let path = recording_path();
        let mut args = vec![
            "-y".to_owned(),
            "-f".to_owned(),
            "gdigrab".to_owned(),
            "-framerate".to_owned(),
            "30".to_owned(),
            "-i".to_owned(),
            "desktop".to_owned(),
        ];
        if snap.record_mic {
            args.extend([
                "-f".to_owned(),
                "dshow".to_owned(),
                "-i".to_owned(),
                "audio=Microphone".to_owned(),
            ]);
        }
        if snap.record_output {
            // shortcut: loopback needs a "Stereo Mix"/virtual cable device, upgrade to WASAPI loopback.
            args.extend([
                "-f".to_owned(),
                "dshow".to_owned(),
                "-i".to_owned(),
                "audio=Stereo Mix".to_owned(),
            ]);
        }
        args.extend([
            "-c:v".to_owned(),
            "libx264".to_owned(),
            "-preset".to_owned(),
            "ultrafast".to_owned(),
            path,
        ]);
        let mut command = Command::new(ffmpeg_bin);
        command
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        command.spawn().ok()
    }
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_wpctl_volume(output: &str) -> Option<(u8, bool)> {
    // e.g. "Volume: 0.70" or "Volume: 0.70 [MUTED]"
    let muted = output.to_ascii_uppercase().contains("[MUTED]");
    let num_str = output
        .split_whitespace()
        .find_map(|tok| tok.parse::<f32>().ok())?;
    let pct = (num_str * 100.0).round().clamp(0.0, 100.0) as u8;
    Some((pct, muted))
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_wpctl_status_sinks(status: &str) -> Vec<AudioOutputDevice> {
    let mut in_audio = false;
    let mut in_sinks = false;
    let mut sinks = Vec::new();
    for raw in status.lines() {
        let trimmed = raw.trim();
        if trimmed == "Audio" {
            in_audio = true;
            in_sinks = false;
            continue;
        }
        if !in_audio {
            continue;
        }
        if trimmed == "Video" || trimmed == "Settings" {
            break;
        }
        if trimmed.contains("├─ Sinks:") || trimmed.contains("└─ Sinks:") {
            in_sinks = true;
            continue;
        }
        if in_sinks && (trimmed.starts_with("├─") || trimmed.starts_with("└─")) {
            in_sinks = false;
            continue;
        }
        if !in_sinks {
            continue;
        }
        let cleaned = raw.trim_start_matches(['│', ' ', '\t']).trim_end();
        if cleaned.is_empty() {
            continue;
        }
        let (is_default, rest) = if let Some(after) = cleaned.strip_prefix('*') {
            (true, after.trim_start())
        } else {
            (false, cleaned)
        };
        let Some((id_part, label_part)) = rest.split_once('.') else {
            continue;
        };
        let id = id_part.trim();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let name = label_part
            .split("[vol:")
            .next()
            .unwrap_or(label_part)
            .trim()
            .to_owned();
        if !name.is_empty() {
            sinks.push(AudioOutputDevice {
                id: id.to_owned(),
                name,
                is_default,
            });
        }
    }
    sinks
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_percent_token(output: &str) -> Option<u8> {
    for tok in output.split(|c: char| c.is_whitespace() || c == ',') {
        if let Some(num) = tok.strip_suffix('%')
            && let Ok(val) = num.trim().parse::<u16>()
        {
            return Some(val.min(100) as u8);
        }
    }
    None
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn split_nmcli_escaped(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                cur.push(next);
            }
        } else if c == ':' {
            fields.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    fields.push(cur);
    fields
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_nmcli_wifi_list(output: &str) -> Vec<WifiNetwork> {
    let mut list = Vec::new();
    for line in output.lines() {
        let cols = split_nmcli_escaped(line);
        if cols.len() < 3 {
            continue;
        }
        let connected = cols[0].trim() == "*";
        let ssid = cols[1].trim().to_owned();
        if ssid.is_empty() {
            continue;
        }
        let signal = cols[2].trim().parse::<u8>().unwrap_or(0).min(100);
        let secured = cols
            .get(3)
            .map(|s| {
                let t = s.trim();
                !t.is_empty() && t != "--"
            })
            .unwrap_or(false);
        merge_wifi_candidate(
            &mut list,
            WifiNetwork {
                ssid,
                signal,
                connected,
                secured,
                profile_name: String::new(),
            },
        );
    }
    sort_wifi_networks(&mut list);
    list
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_nmcli_wifi_profiles(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let mut cols = line.splitn(2, ':');
            let name = cols.next()?.trim();
            let kind = cols.next()?.trim();
            (!name.is_empty() && kind == "802-11-wireless").then(|| name.to_owned())
        })
        .collect()
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn apply_saved_wifi_profiles(networks: &mut [WifiNetwork], profiles: &[String]) {
    for net in networks {
        if net.profile_name.is_empty()
            && let Some(prof) = profiles.iter().find(|p| *p == &net.ssid)
        {
            net.profile_name = prof.clone();
        }
    }
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_nmcli_wifi_devices(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let mut cols = line.split(':');
            let dev = cols.next()?.trim();
            let kind = cols.next()?.trim();
            (!dev.is_empty() && kind == "wifi").then(|| dev.to_owned())
        })
        .collect()
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_slurp_geometry(output: &str) -> Option<(u32, u32, u32, u32)> {
    let mut nums = output
        .split(|c: char| matches!(c, ',' | 'x' | 'X' | '×') || c.is_whitespace())
        .filter(|s| !s.is_empty());
    let x = nums.next()?.parse().ok()?;
    let y = nums.next()?.parse().ok()?;
    let w = nums.next()?.parse().ok()?;
    let h = nums.next()?.parse().ok()?;
    Some((x, y, w, h))
}

#[cfg_attr(not(any(target_os = "linux", windows, test)), allow(dead_code))]
fn merge_wifi_candidate(list: &mut Vec<WifiNetwork>, cand: WifiNetwork) {
    if let Some(existing) = list.iter_mut().find(|n| n.ssid == cand.ssid) {
        existing.connected |= cand.connected;
        existing.signal = existing.signal.max(cand.signal);
        existing.secured |= cand.secured;
        if existing.profile_name.is_empty() && !cand.profile_name.is_empty() {
            existing.profile_name = cand.profile_name;
        }
    } else {
        list.push(cand);
    }
}

#[cfg_attr(not(any(target_os = "linux", windows, test)), allow(dead_code))]
fn sort_wifi_networks(list: &mut [WifiNetwork]) {
    list.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| b.signal.cmp(&a.signal))
            .then_with(|| a.ssid.to_lowercase().cmp(&b.ssid.to_lowercase()))
    });
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
const CLOUDSTORE_MARKER: [u8; 4] = [0x43, 0x42, 0x01, 0x00];

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn is_cloudstore_night_light_enabled(data: &[u8]) -> bool {
    if let Some(pos) = data.windows(4).position(|w| w == CLOUDSTORE_MARKER)
        && data.len() >= pos + 6
    {
        return data[pos + 4] == 0x10 && data[pos + 5] == 0x00;
    }
    data.len() > 24 && data[18] == 0x15
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn toggle_cloudstore_night_light_bytes(data: &[u8]) -> Option<(Vec<u8>, bool)> {
    let pos = data.windows(4).position(|w| w == CLOUDSTORE_MARKER)?;
    if data.len() < 19 || data.len() < pos + 6 {
        return None;
    }
    let currently_on = data[pos + 4] == 0x10 && data[pos + 5] == 0x00;
    let mut out = if currently_on {
        let mut v = Vec::with_capacity(data.len().saturating_sub(2));
        v.extend_from_slice(&data[..pos + 4]);
        v.extend_from_slice(&data[pos + 6..]);
        if v.len() > 18 {
            v[18] = v[18].saturating_sub(2);
        }
        v
    } else {
        let mut v = Vec::with_capacity(data.len() + 2);
        v.extend_from_slice(&data[..pos + 4]);
        v.extend_from_slice(&[0x10, 0x00]);
        v.extend_from_slice(&data[pos + 4..]);
        if v.len() > 18 {
            v[18] = v[18].saturating_add(2);
        }
        v
    };

    if out.len() >= 18 {
        let mut ts = u64::from_le_bytes(out[10..18].try_into().ok()?);
        ts = ts.wrapping_add(10_000_000);
        out[10..18].copy_from_slice(&ts.to_le_bytes());
    }
    Some((out, !currently_on))
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn is_gnome_desktop_env(xdg_current_desktop: &str) -> bool {
    xdg_current_desktop
        .split(':')
        .any(|part| part.trim().eq_ignore_ascii_case("gnome"))
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn xml_escape_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn build_wpa2_profile_xml(ssid: &str, passphrase: &str) -> String {
    let esc_ssid = xml_escape_text(ssid);
    let esc_pw = xml_escape_text(passphrase);
    format!(
        "<?xml version=\"1.0\"?>\
<WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\">\
<name>{esc_ssid}</name>\
<SSIDConfig><SSID><name>{esc_ssid}</name></SSID></SSIDConfig>\
<connectionType>ESS</connectionType>\
<connectionMode>auto</connectionMode>\
<MSM><security><authEncryption><authentication>WPA2PSK</authentication><encryption>AES</encryption><useOneX>false</useOneX></authEncryption>\
<sharedKey><keyType>passPhrase</keyType><protected>false</protected><keyMaterial>{esc_pw}</keyMaterial></sharedKey>\
</security></MSM></WLANProfile>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wpctl_volume_parses_normal_and_muted() {
        assert_eq!(parse_wpctl_volume("Volume: 0.70"), Some((70, false)));
        assert_eq!(parse_wpctl_volume("Volume: 0.35 [MUTED]"), Some((35, true)));
        assert_eq!(parse_wpctl_volume("Volume: 1.25"), Some((100, false)));
    }

    #[test]
    fn wpctl_sinks_parses_default_and_multiple_outputs() {
        let sample = "\
Audio
 ├─ Devices:
 │      74. Card A [alsa]
 │
 ├─ Sinks:
 │      85. HDMI Output [VA2432] [vol: 0.40]
 │  *   90. Built-in Audio Analog Stereo        [vol: 0.70]
 │
 ├─ Sources:
 │  *   92. Mic [vol: 1.00]
";
        let sinks = parse_wpctl_status_sinks(sample);
        assert_eq!(sinks.len(), 2);
        assert_eq!(sinks[0].id, "85");
        assert!(!sinks[0].is_default);
        assert_eq!(sinks[0].name, "HDMI Output [VA2432]");
        assert_eq!(sinks[1].id, "90");
        assert!(sinks[1].is_default);
        assert_eq!(sinks[1].name, "Built-in Audio Analog Stereo");
    }

    #[test]
    fn nmcli_escaped_wifi_list_parses_and_dedups() {
        let raw = "\
*:Home\\:5G:82:WPA2
 :CafeWifi:45:--
 :Home\\:5G:64:WPA2
";
        let nets = parse_nmcli_wifi_list(raw);
        assert_eq!(nets.len(), 2);
        assert_eq!(nets[0].ssid, "Home:5G");
        assert!(nets[0].connected);
        assert_eq!(nets[0].signal, 82);
        assert!(nets[0].secured);
        assert_eq!(nets[1].ssid, "CafeWifi");
        assert!(!nets[1].secured);
    }

    #[test]
    fn nmcli_profiles_devices_and_slurp_geometry_parse() {
        assert_eq!(
            parse_nmcli_wifi_profiles(
                "Home:802-11-wireless\nEthernet:802-3-ethernet\nCafe:802-11-wireless\n"
            ),
            vec!["Home", "Cafe"]
        );
        assert_eq!(
            parse_nmcli_wifi_devices("wlan0:wifi\neth0:ethernet\nwlp2s0:wifi\n"),
            vec!["wlan0", "wlp2s0"]
        );
        assert_eq!(
            parse_slurp_geometry("120,80 640x480"),
            Some((120, 80, 640, 480))
        );
        assert_eq!(
            parse_slurp_geometry("10,20 300×200"),
            Some((10, 20, 300, 200))
        );
        assert_eq!(parse_slurp_geometry("nonsense"), None);
    }

    #[test]
    fn wpctl_sinks_ignore_nested_branch_markers() {
        let sample = "\
Audio
 ├─ Sinks:
 │      85. HDMI Output [vol: 0.40]
 │  *   90. Built-in Audio [vol: 0.70]
 │  ├─ extra detail
 │
 ├─ Sources:
";
        let sinks = parse_wpctl_status_sinks(sample);
        assert_eq!(sinks.len(), 2);
    }

    #[test]
    fn cloudstore_night_light_round_trip() {
        let mut off_blob = vec![0u8; 41];
        off_blob[18] = 0x13;
        off_blob[19..23].copy_from_slice(&[0x43, 0x42, 0x01, 0x00]);
        off_blob[23..25].copy_from_slice(&[0xD0, 0x0A]);
        assert!(!is_cloudstore_night_light_enabled(&off_blob));

        let (on_blob, enabled) =
            toggle_cloudstore_night_light_bytes(&off_blob).expect("enable night light");
        assert!(enabled);
        assert_eq!(on_blob.len(), 43);
        assert_eq!(on_blob[18], 0x15);
        assert!(is_cloudstore_night_light_enabled(&on_blob));

        let (back_off, disabled) =
            toggle_cloudstore_night_light_bytes(&on_blob).expect("disable night light");
        assert!(!disabled);
        assert_eq!(back_off.len(), 41);
        assert_eq!(back_off[18], 0x13);
        assert!(!is_cloudstore_night_light_enabled(&back_off));
    }

    #[test]
    fn gnome_desktop_detection_ignores_hyprland_and_matches_gnome() {
        assert!(!is_gnome_desktop_env("Hyprland"));
        assert!(!is_gnome_desktop_env("sway:wlroots"));
        assert!(is_gnome_desktop_env("GNOME"));
        assert!(is_gnome_desktop_env("ubuntu:GNOME"));
    }

    #[test]
    fn wpa2_profile_xml_escapes_special_chars() {
        let xml = build_wpa2_profile_xml("Café & <5G>", "p@ss'&\"<w>");
        assert!(xml.contains("<name>Café &amp; &lt;5G&gt;</name>"));
        assert!(xml.contains("<keyMaterial>p@ss&apos;&amp;&quot;&lt;w&gt;</keyMaterial>"));
        assert!(xml.contains("WPA2PSK"));
    }

    #[test]
    fn saved_wifi_profiles_match_unsaved_ssids_cleanly() {
        let mut nets = vec![
            WifiNetwork {
                ssid: "Studio_5G".to_owned(),
                signal: 88,
                connected: true,
                secured: true,
                profile_name: String::new(),
            },
            WifiNetwork {
                ssid: "Lab_Guest".to_owned(),
                signal: 54,
                connected: false,
                secured: true,
                profile_name: String::new(),
            },
        ];
        let profiles = vec!["Studio_5G".to_owned(), "Home_Backup".to_owned()];
        apply_saved_wifi_profiles(&mut nets, &profiles);
        assert_eq!(nets[0].profile_name, "Studio_5G");
        assert!(nets[1].profile_name.is_empty());
    }
}
