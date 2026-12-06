use std::collections::VecDeque;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use crate::battery::BatteryInfo;
use crate::platform::PlatformEvent;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct GpuSample {
    pub temp_c: Option<f32>,
    pub util_pct: Option<f32>,
    pub vram_used_mb: Option<f32>,
    pub vram_total_mb: Option<f32>,
}

pub fn clean_cpu_brand(raw: &str) -> String {
    let mut s = raw
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(tm)", "")
        .replace("CPU", "");
    if let Some(idx) = s.find(" @ ") {
        s.truncate(idx);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DiskPartitionInfo {
    pub name: String,
    pub mount: String,
    pub used_gb: f32,
    pub total_gb: f32,
    pub free_gb: f32,
    pub used_pct: f32,
}

/// Aggregate `(used_pct, used_gb, total_gb, per-disk details)` storage snapshot.
pub type DiskUsageSnapshot = (f32, f32, f32, Vec<DiskPartitionInfo>);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SystemMetrics {
    pub cpu_pct: f32,
    pub cpu_temp_c: Option<f32>,
    pub gpu_pct: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub gpu_vram_used_mb: Option<f32>,
    pub gpu_vram_total_mb: Option<f32>,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_used_pct: Option<f32>,
    pub disk_used_gb: Option<f32>,
    pub disk_total_gb: Option<f32>,
    pub disks: Vec<DiskPartitionInfo>,
    pub disk_activity_pct: Option<f32>,
    pub net_down_bps: u64,
    pub net_up_bps: u64,
    pub battery: Option<BatteryInfo>,
    pub mic_active: bool,
    pub camera_active: bool,
    pub os_name: String,
    pub cpu_brand: String,
    pub cpu_cores: u16,
    pub cpu_threads: u16,
    pub uptime_secs: u64,
    pub game_active: bool,
    pub game_name: String,
    pub fps: Option<f32>,
    pub fps_avg: Option<f32>,
    pub fps_min: Option<f32>,
    pub fps_max: Option<f32>,
    pub frametime_ms: Option<f32>,
    pub fps_source: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct FpsTracker {
    samples: VecDeque<(Instant, f32, f32)>,
}

impl FpsTracker {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn reset(&mut self) {
        self.samples.clear();
    }

    #[cfg_attr(windows, allow(dead_code))]
    pub fn record_frame_dt(&mut self, at: Instant, dt_secs: f32) {
        if !(0.001..=0.5).contains(&dt_secs) || !dt_secs.is_finite() {
            return;
        }
        let fps = (1.0 / dt_secs).clamp(1.0, 999.0);
        let ft_ms = (dt_secs * 1000.0).clamp(1.0, 999.0);
        self.push_sample(at, fps, ft_ms);
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn record_sampled(&mut self, at: Instant, fps: f32, frametime_ms: f32) {
        if !(1.0..=999.0).contains(&fps) || !fps.is_finite() {
            return;
        }
        let ft = if (0.5..=999.0).contains(&frametime_ms) && frametime_ms.is_finite() {
            frametime_ms
        } else {
            1000.0 / fps
        };
        self.push_sample(at, fps, ft);
    }

    fn push_sample(&mut self, at: Instant, fps: f32, ft_ms: f32) {
        self.samples.push_back((at, fps, ft_ms));
        while self.samples.len() > 240 {
            let _ = self.samples.pop_front();
        }
        self.prune(at);
    }

    fn prune(&mut self, now: Instant) {
        while let Some(&(t, _, _)) = self.samples.front() {
            if now.saturating_duration_since(t) > Duration::from_secs(5) {
                let _ = self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    /// Returns `(current_fps, avg_fps, min_fps, max_fps, frametime_ms)`.
    pub fn summarize(&mut self, now: Instant) -> Option<(f32, f32, f32, f32, f32)> {
        self.prune(now);
        if self.samples.is_empty() {
            return None;
        }
        let mut sum_fps = 0.0f32;
        let mut min_fps = f32::MAX;
        let mut max_fps = 0.0f32;
        let mut recent_fps_sum = 0.0f32;
        let mut recent_ft_sum = 0.0f32;
        let mut recent_cnt = 0usize;
        for &(at, fps, ft_ms) in &self.samples {
            sum_fps += fps;
            min_fps = min_fps.min(fps);
            max_fps = max_fps.max(fps);
            if now.saturating_duration_since(at) <= Duration::from_millis(650) {
                recent_fps_sum += fps;
                recent_ft_sum += ft_ms;
                recent_cnt += 1;
            }
        }
        let n = self.samples.len() as f32;
        let avg = sum_fps / n;
        let (curr_fps, curr_ft) = if recent_cnt > 0 {
            (
                recent_fps_sum / recent_cnt as f32,
                recent_ft_sum / recent_cnt as f32,
            )
        } else {
            let &(_, f, ft) = self.samples.back().expect("non-empty");
            (f, ft)
        };
        Some((curr_fps, avg, min_fps, max_fps, curr_ft))
    }
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum SysmonCommand {
    SetConfig {
        enabled: bool,
        interval_ms: u64,
        collect_disk: bool,
        collect_net: bool,
    },
}

pub fn format_speed_bps(bps: u64) -> String {
    if bps >= 1_048_576 {
        format!("{:.1}M", bps as f64 / 1_048_576.0)
    } else if bps >= 1024 {
        format!("{}K", bps / 1024)
    } else {
        format!("{bps}B")
    }
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

#[allow(dead_code)]
pub fn format_vram_mb(used_mb: f32, total_mb: Option<f32>) -> String {
    let used_clean = used_mb.max(0.0);
    if let Some(total) = total_mb
        && total > 0.0
    {
        if total >= 1024.0 {
            return format!("{:.1}/{:.1}G", used_clean / 1024.0, total / 1024.0);
        }
        return format!("{:.0}/{:.0}M", used_clean, total);
    }
    if used_clean >= 1024.0 {
        format!("{:.1}G", used_clean / 1024.0)
    } else {
        format!("{used_clean:.0}M")
    }
}

#[allow(dead_code)]
pub fn compute_cpu_delta(prev: (u64, u64, u64), curr: (u64, u64, u64)) -> f32 {
    let d_idle = curr.0.saturating_sub(prev.0);
    let d_kernel = curr.1.saturating_sub(prev.1);
    let d_user = curr.2.saturating_sub(prev.2);
    let d_total = d_kernel.saturating_add(d_user);
    if d_total == 0 {
        return 0.0;
    }
    let busy = d_total.saturating_sub(d_idle);
    ((busy as f64 / d_total as f64) * 100.0).clamp(0.0, 100.0) as f32
}

/// Parses `nvidia-smi --query-gpu=temperature.gpu,utilization.gpu,memory.used,memory.total --format=csv,noheader,nounits`.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub(crate) fn parse_nvidia_smi_csv(text: &str) -> Option<GpuSample> {
    let mut best: Option<(f32, GpuSample)> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = trimmed.split(',').map(str::trim).collect();
        if cols.len() < 4 {
            continue;
        }
        let parse_opt = |s: &str| -> Option<f32> {
            let v = s.parse::<f32>().ok()?;
            v.is_finite().then_some(v)
        };
        let temp_c = parse_opt(cols[0]).filter(|v| (5.0..=125.0).contains(v));
        let util_pct = parse_opt(cols[1]).map(|v| v.clamp(0.0, 100.0));
        let vram_used_mb = parse_opt(cols[2]).filter(|v| *v >= 0.0);
        let vram_total_mb = parse_opt(cols[3]).filter(|v| *v > 0.0);
        if temp_c.is_none()
            && util_pct.is_none()
            && vram_used_mb.is_none()
            && vram_total_mb.is_none()
        {
            continue;
        }
        let score = util_pct.unwrap_or(0.0) + vram_used_mb.unwrap_or(0.0) * 0.001;
        let sample = GpuSample {
            temp_c,
            util_pct,
            vram_used_mb,
            vram_total_mb,
        };
        if best.is_none_or(|(b_score, _)| score > b_score) {
            best = Some((score, sample));
        }
    }
    best.map(|(_, sample)| sample)
}

fn cached_privacy(
    cache: &mut Option<(Instant, bool, bool)>,
    sample: impl FnOnce() -> (bool, bool),
) -> (bool, bool) {
    if let Some((at, mic, camera)) = cache
        && at.elapsed() < Duration::from_millis(1800)
    {
        return (*mic, *camera);
    }
    let (mic, camera) = sample();
    *cache = Some((Instant::now(), mic, camera));
    (mic, camera)
}

#[cfg(windows)]
fn detect_privacy_activity() -> (bool, bool) {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, REG_BINARY, REG_QWORD, REG_VALUE_TYPE, RegCloseKey,
        RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::core::{PCWSTR, PWSTR};

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn query_u64(hkey: HKEY, name: &str) -> Option<u64> {
        let name_w = wide(name);
        let mut kind = REG_VALUE_TYPE::default();
        let mut data = 0u64;
        let mut size = std::mem::size_of::<u64>() as u32;
        let status = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(name_w.as_ptr()),
                None,
                Some(&mut kind),
                Some(&mut data as *mut u64 as *mut u8),
                Some(&mut size),
            )
        };
        (status.0 == 0
            && size >= std::mem::size_of::<u64>() as u32
            && (kind == REG_QWORD || kind == REG_BINARY))
            .then_some(data)
    }

    fn key_in_use(hkey: HKEY, depth: u8) -> bool {
        let start = query_u64(hkey, "LastUsedTimeStart").unwrap_or(0);
        let stop = query_u64(hkey, "LastUsedTimeStop").unwrap_or(0);
        if start > 0 && start > stop {
            return true;
        }
        if depth == 0 {
            return false;
        }
        let mut index = 0u32;
        loop {
            let mut name = [0u16; 256];
            let mut name_len = name.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    hkey,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut name_len,
                    None,
                    None,
                    None,
                    None::<*mut FILETIME>,
                )
            };
            if status.0 != 0 {
                break;
            }
            index = index.saturating_add(1);
            let child_name = String::from_utf16_lossy(&name[..name_len as usize]);
            let child_w = wide(&child_name);
            let mut child = HKEY::default();
            if unsafe { RegOpenKeyExW(hkey, PCWSTR(child_w.as_ptr()), None, KEY_READ, &mut child) }
                .0
                == 0
            {
                let active = key_in_use(child, depth - 1);
                unsafe {
                    let _ = RegCloseKey(child);
                }
                if active {
                    return true;
                }
            }
        }
        false
    }

    fn consent_store_active(capability: &str) -> bool {
        let subkey = format!(
            "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{capability}"
        );
        let subkey_w = wide(&subkey);
        let mut hkey = HKEY::default();
        if unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey_w.as_ptr()),
                None,
                KEY_READ,
                &mut hkey,
            )
        }
        .0 != 0
        {
            return false;
        }
        let active = key_in_use(hkey, 3);
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        active
    }

    (
        consent_store_active("microphone"),
        consent_store_active("webcam"),
    )
}

#[cfg(target_os = "linux")]
fn detect_privacy_activity() -> (bool, bool) {
    fn pactl_capture_active() -> bool {
        let Ok(output) = std::process::Command::new("pactl")
            .args(["list", "source-outputs"])
            .output()
        else {
            return false;
        };
        output.status.success() && parse_pactl_capture(&String::from_utf8_lossy(&output.stdout))
    }

    fn process_uses_device(prefix: &str) -> bool {
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return false;
        };
        let own_pid = std::process::id();
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid) = name.to_str().and_then(|s| s.parse::<u32>().ok()) else {
                continue;
            };
            if pid == own_pid {
                continue;
            }
            let Ok(fds) = std::fs::read_dir(entry.path().join("fd")) else {
                continue;
            };
            for fd in fds.flatten() {
                let Ok(target) = std::fs::read_link(fd.path()) else {
                    continue;
                };
                if target.to_string_lossy().starts_with(prefix) {
                    return true;
                }
            }
        }
        false
    }

    (
        pactl_capture_active()
            || process_uses_device("/dev/snd/pcm")
            || process_uses_device("/dev/dsp"),
        process_uses_device("/dev/video"),
    )
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn detect_privacy_activity() -> (bool, bool) {
    (false, false)
}

#[cfg(any(target_os = "linux", test))]
fn parse_pactl_capture(text: &str) -> bool {
    text.lines()
        .any(|line| line.trim().eq_ignore_ascii_case("State: RUNNING"))
}

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    use windows::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::Win32::System::Performance::{
        PDH_FMT, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_FMT_LARGE,
        PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
        PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
    };
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::GetSystemTimes;
    use windows::core::w;

    use super::{
        GpuSample, SystemMetrics, cached_privacy, compute_cpu_delta, detect_privacy_activity,
        parse_nvidia_smi_csv,
    };
    use crate::battery::read_battery;

    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const CREATE_NO_WINDOW_FLAG: u32 = 0x0800_0000;
    const PDH_MORE_DATA_ERR: u32 = 0x8000_07D2;
    const PDH_CSTATUS_VALID_MAX: u32 = 1;
    const DXGI_ADAPTER_FLAG_SOFTWARE_BIT: u32 = 2;

    fn ft_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn read_cpu_times() -> Option<(u64, u64, u64)> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
        Some((ft_to_u64(idle), ft_to_u64(kernel), ft_to_u64(user)))
    }

    fn read_ram() -> (f32, f32, f32) {
        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_err() {
            return (0.0, 0.0, 0.0);
        }
        const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
        let total = mem.ullTotalPhys as f64 / GIB;
        let avail = mem.ullAvailPhys as f64 / GIB;
        let used = (total - avail).max(0.0);
        (mem.dwMemoryLoad as f32, used as f32, total as f32)
    }

    fn read_all_storage_usage() -> Option<super::DiskUsageSnapshot> {
        use windows::Win32::Storage::FileSystem::{
            GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
        };
        const DRIVE_FIXED: u32 = 3;
        const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
        let mask = unsafe { GetLogicalDrives() };
        if mask == 0 {
            return None;
        }
        let mut total_bytes_sum = 0u64;
        let mut total_free_sum = 0u64;
        let mut disks = Vec::new();
        for i in 0..26u32 {
            if (mask & (1 << i)) == 0 {
                continue;
            }
            let letter_byte = b'A' + i as u8;
            let root: [u16; 4] = [letter_byte as u16, b':' as u16, b'\\' as u16, 0];
            let pcw = windows::core::PCWSTR(root.as_ptr());
            if unsafe { GetDriveTypeW(pcw) } != DRIVE_FIXED {
                continue;
            }
            let mut free_avail = 0u64;
            let mut total_bytes = 0u64;
            let mut total_free = 0u64;
            if unsafe {
                GetDiskFreeSpaceExW(
                    pcw,
                    Some(&mut free_avail),
                    Some(&mut total_bytes),
                    Some(&mut total_free),
                )
            }
            .is_ok()
                && total_bytes > 0
            {
                let mut vol_buf = [0u16; 128];
                let label = if unsafe {
                    GetVolumeInformationW(pcw, Some(&mut vol_buf), None, None, None, None)
                }
                .is_ok()
                {
                    let end = vol_buf
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(vol_buf.len());
                    String::from_utf16_lossy(&vol_buf[..end]).trim().to_owned()
                } else {
                    String::new()
                };
                let letter_char = letter_byte as char;
                let mount = format!("{letter_char}:\\");
                let name = if label.is_empty() {
                    mount.clone()
                } else {
                    format!("{letter_char}: ({label})")
                };
                let used = total_bytes.saturating_sub(total_free);
                let total_gb = (total_bytes as f64 / GIB) as f32;
                let used_gb = (used as f64 / GIB) as f32;
                let free_gb = (total_free as f64 / GIB) as f32;
                let used_pct =
                    ((used as f64 / total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32;
                disks.push(super::DiskPartitionInfo {
                    name,
                    mount,
                    used_gb,
                    total_gb,
                    free_gb,
                    used_pct,
                });
                total_bytes_sum = total_bytes_sum.saturating_add(total_bytes);
                total_free_sum = total_free_sum.saturating_add(total_free);
            }
        }
        if total_bytes_sum == 0 {
            return None;
        }
        let used = total_bytes_sum.saturating_sub(total_free_sum);
        let pct = ((used as f64 / total_bytes_sum as f64) * 100.0).clamp(0.0, 100.0) as f32;
        Some((
            pct,
            (used as f64 / GIB) as f32,
            (total_bytes_sum as f64 / GIB) as f32,
            disks,
        ))
    }

    fn read_windows_cpu_info() -> (String, u16, u16) {
        use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
        use windows::Win32::System::SystemInformation::{
            GetLogicalProcessorInformationEx, RelationProcessorCore,
            SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
        };

        let threads = std::thread::available_parallelism()
            .map(|n| n.get() as u16)
            .unwrap_or(1);

        let mut buf = [0u16; 256];
        let mut cb_data = (buf.len() * std::mem::size_of::<u16>()) as u32;
        let brand = if unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
                w!("ProcessorNameString"),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut cb_data),
            )
        }
        .is_ok()
        {
            let len = (cb_data as usize / 2).min(buf.len());
            let raw = String::from_utf16_lossy(&buf[..len]);
            super::clean_cpu_brand(raw.trim_end_matches('\0'))
        } else {
            String::new()
        };

        let mut needed = 0u32;
        let _ =
            unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut needed) };
        let mut cores = 0u16;
        if needed > 0 {
            let mut raw_buf = vec![0u8; needed as usize];
            if unsafe {
                GetLogicalProcessorInformationEx(
                    RelationProcessorCore,
                    Some(raw_buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX),
                    &mut needed,
                )
            }
            .is_ok()
            {
                let mut offset = 0usize;
                while offset + std::mem::size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>()
                    <= needed as usize
                {
                    let info = unsafe {
                        &*(raw_buf.as_ptr().add(offset)
                            as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX)
                    };
                    if info.Size == 0 {
                        break;
                    }
                    cores = cores.saturating_add(1);
                    offset += info.Size as usize;
                }
            }
        }
        if cores == 0 {
            cores = threads;
        }
        (brand, cores, threads)
    }

    fn read_dxgi_vram_total_mb() -> Option<f32> {
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
        let mut best_mb: Option<f32> = None;
        let mut idx = 0u32;
        while let Ok(adapter) = unsafe { factory.EnumAdapters1(idx) } {
            idx += 1;
            let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
                continue;
            };
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE_BIT) != 0 {
                continue;
            }
            let bytes = if desc.DedicatedVideoMemory > 0 {
                desc.DedicatedVideoMemory
            } else {
                desc.DedicatedSystemMemory
            };
            if bytes > 0 {
                let mb = (bytes as f64 / (1024.0 * 1024.0)) as f32;
                if best_mb.is_none_or(|b| mb > b) {
                    best_mb = Some(mb);
                }
            }
        }
        best_mb
    }

    fn find_nvidia_smi_exe() -> Option<PathBuf> {
        static CACHE: OnceLock<Option<PathBuf>> = OnceLock::new();
        CACHE
            .get_or_init(|| {
                let candidates = [
                    r"C:\Windows\System32\nvidia-smi.exe",
                    r"C:\Program Files\NVIDIA Corporation\NVSMI\nvidia-smi.exe",
                    "nvidia-smi.exe",
                ];
                for c in candidates {
                    if let Ok(out) = std::process::Command::new(c)
                        .args([
                            "--query-gpu=temperature.gpu",
                            "--format=csv,noheader,nounits",
                        ])
                        .creation_flags(CREATE_NO_WINDOW_FLAG)
                        .output()
                        && out.status.success()
                    {
                        return Some(PathBuf::from(c));
                    }
                }
                None
            })
            .clone()
    }

    fn read_nvidia_smi() -> Option<GpuSample> {
        let exe = find_nvidia_smi_exe()?;
        let out = std::process::Command::new(exe)
            .args([
                "--query-gpu=temperature.gpu,utilization.gpu,memory.used,memory.total",
                "--format=csv,noheader,nounits",
            ])
            .creation_flags(CREATE_NO_WINDOW_FLAG)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        parse_nvidia_smi_csv(&String::from_utf8_lossy(&out.stdout))
    }

    fn read_net_totals() -> Option<(u64, u64)> {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if unsafe { GetIfTable2(&mut table_ptr) }.is_err() || table_ptr.is_null() {
            return None;
        }
        let mut rx = 0u64;
        let mut tx = 0u64;
        unsafe {
            let num = (*table_ptr).NumEntries as usize;
            let rows: &[MIB_IF_ROW2] = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), num);
            for row in rows {
                if row.Type == IF_TYPE_SOFTWARE_LOOPBACK || row.OperStatus != IfOperStatusUp {
                    continue;
                }
                rx = rx.saturating_add(row.InOctets);
                tx = tx.saturating_add(row.OutOctets);
            }
            FreeMibTable(table_ptr as *const c_void);
        }
        Some((rx, tx))
    }

    struct PdhCounter {
        query: PDH_HQUERY,
        counter: PDH_HCOUNTER,
        primed: bool,
    }

    impl PdhCounter {
        fn new(path: windows::core::PCWSTR) -> Option<Self> {
            let mut query = PDH_HQUERY::default();
            if unsafe { PdhOpenQueryW(None, 0, &mut query) } != 0 {
                return None;
            }
            let mut counter = PDH_HCOUNTER::default();
            let status = unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) };
            if status != 0 {
                unsafe { PdhCloseQuery(query) };
                return None;
            }
            let _ = unsafe { PdhCollectQueryData(query) };
            Some(Self {
                query,
                counter,
                primed: false,
            })
        }

        fn sample_scalar_double(&mut self) -> Option<f32> {
            if unsafe { PdhCollectQueryData(self.query) } != 0 {
                return None;
            }
            if !self.primed {
                self.primed = true;
                return None;
            }
            let mut val = PDH_FMT_COUNTERVALUE::default();
            if unsafe { PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, None, &mut val) }
                != 0
                || val.CStatus > PDH_CSTATUS_VALID_MAX
            {
                return None;
            }
            let pct = unsafe { val.Anonymous.doubleValue };
            pct.is_finite().then_some((pct as f32).clamp(0.0, 100.0))
        }

        fn sample_array<F>(&mut self, fmt: PDH_FMT, mut collect_fn: F) -> bool
        where
            F: FnMut(&str, PDH_FMT_COUNTERVALUE),
        {
            if unsafe { PdhCollectQueryData(self.query) } != 0 {
                return false;
            }
            if !self.primed {
                self.primed = true;
                return false;
            }
            let mut buf_size = 0u32;
            let mut count = 0u32;
            let status = unsafe {
                PdhGetFormattedCounterArrayW(self.counter, fmt, &mut buf_size, &mut count, None)
            };
            if status != PDH_MORE_DATA_ERR || buf_size == 0 || count == 0 {
                return false;
            }
            let elem_sz = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>().max(1);
            let cap = (buf_size as usize).div_ceil(elem_sz);
            let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); cap];
            let status2 = unsafe {
                PdhGetFormattedCounterArrayW(
                    self.counter,
                    fmt,
                    &mut buf_size,
                    &mut count,
                    Some(items.as_mut_ptr()),
                )
            };
            if status2 != 0 {
                return false;
            }
            let valid_len = (count as usize).min(items.len());
            for item in &items[..valid_len] {
                if item.FmtValue.CStatus > PDH_CSTATUS_VALID_MAX {
                    continue;
                }
                let name = if item.szName.0.is_null() {
                    String::new()
                } else {
                    unsafe { item.szName.to_string() }.unwrap_or_default()
                };
                collect_fn(&name, item.FmtValue);
            }
            true
        }
    }

    impl Drop for PdhCounter {
        fn drop(&mut self) {
            if !self.query.is_invalid() {
                unsafe { PdhCloseQuery(self.query) };
            }
        }
    }

    fn extract_luid_key(instance_name: &str) -> &str {
        if let Some(pos) = instance_name.find("luid_") {
            let tail = &instance_name[pos..];
            if let Some(end) = tail.find("_eng_") {
                return &tail[..end];
            }
            return tail;
        }
        "default"
    }

    fn extract_pid_from_gpu_instance(instance_name: &str) -> Option<u32> {
        let rest = instance_name.strip_prefix("pid_")?;
        let end = rest.find('_')?;
        rest[..end].parse::<u32>().ok()
    }

    #[derive(Debug, Clone, Copy, Default)]
    struct DwmTimingSample {
        frames_displayed: u64,
        dx_presents: u64,
        frames_complete: u64,
    }

    pub struct Sampler {
        prev_cpu: Option<(u64, u64, u64)>,
        prev_net: Option<(u64, u64, Instant)>,
        last_disk_cap: Option<(super::DiskUsageSnapshot, Instant)>,
        pdh_disk: Option<PdhCounter>,
        pdh_gpu_util: Option<PdhCounter>,
        pdh_gpu_refresh_ticks: u8,
        pdh_gpu_vram: Option<PdhCounter>,
        pdh_thermal: Option<PdhCounter>,
        dxgi_vram_total_mb: Option<f32>,
        nvidia_cache: Option<(GpuSample, Instant)>,
        fps_tracker: super::FpsTracker,
        last_game_pid: Option<u32>,
        prev_dwm_sample: Option<(DwmTimingSample, Instant)>,
        privacy_cache: Option<(Instant, bool, bool)>,
        cpu_brand: String,
        cpu_cores: u16,
        cpu_threads: u16,
    }

    fn read_rtss_sample(target_pid: Option<u32>, target_app: &str) -> Option<(f32, f32, u32)> {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Memory::{
            FILE_MAP_READ, MEMORY_BASIC_INFORMATION, MapViewOfFile, OpenFileMappingW,
            UnmapViewOfFile, VirtualQuery,
        };
        let handle =
            unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, w!("RTSSSharedMemoryV2")) }.ok()?;
        let view = unsafe { MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0) };
        if view.Value.is_null() {
            let _ = unsafe { CloseHandle(handle) };
            return None;
        }
        let mut mbi = MEMORY_BASIC_INFORMATION::default();
        let region_bytes = if unsafe {
            VirtualQuery(
                Some(view.Value),
                &mut mbi,
                std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        } >= std::mem::size_of::<MEMORY_BASIC_INFORMATION>()
        {
            mbi.RegionSize
        } else {
            0
        };
        let mut best: Option<(u8, f32, f32, u32)> = None;
        if region_bytes >= 20 {
            let base = view.Value as *const u8;
            let read_u32 = |off: usize| -> u32 {
                let ptr = unsafe { base.add(off) as *const [u8; 4] };
                u32::from_le_bytes(unsafe { *ptr })
            };
            let sig = read_u32(0);
            let ver = read_u32(4);
            let entry_sz = read_u32(8) as usize;
            let arr_off = read_u32(12) as usize;
            let arr_len = (read_u32(16) as usize).min(256);
            let target_lc = target_app.trim().to_ascii_lowercase();
            // 'RTSS' ASCII signature 0x52545353 and version >= 2.0.
            if sig == 0x5254_5353 && ver >= 0x0002_0000 && entry_sz >= 288 && arr_off > 0 {
                for i in 0..arr_len {
                    let off = arr_off.saturating_add(i.saturating_mul(entry_sz));
                    if off.saturating_add(284) > region_bytes {
                        break;
                    }
                    let pid = read_u32(off);
                    if pid == 0 {
                        continue;
                    }
                    let t0 = read_u32(off + 268);
                    let t1 = read_u32(off + 272);
                    let frames = read_u32(off + 276);
                    let frametime_us = read_u32(off + 280);
                    let dt_ms = t1.wrapping_sub(t0);
                    let fps = if dt_ms > 0 && dt_ms < 10_000 && frames > 0 {
                        (frames as f32 * 1000.0) / dt_ms as f32
                    } else if frametime_us > 0 {
                        1_000_000.0 / frametime_us as f32
                    } else {
                        0.0
                    };
                    if !(1.0..=999.0).contains(&fps) {
                        continue;
                    }
                    let ft_ms = if frametime_us > 0 {
                        frametime_us as f32 / 1000.0
                    } else {
                        1000.0 / fps
                    };
                    let prio = if target_pid == Some(pid) {
                        3
                    } else if !target_lc.is_empty() {
                        let name_bytes =
                            unsafe { std::slice::from_raw_parts(base.add(off + 4), 260) };
                        let nul = name_bytes
                            .iter()
                            .position(|&b| b == 0)
                            .unwrap_or(name_bytes.len());
                        let name_lc =
                            String::from_utf8_lossy(&name_bytes[..nul]).to_ascii_lowercase();
                        if name_lc.contains(&target_lc) { 2 } else { 1 }
                    } else {
                        1
                    };
                    if best.is_none_or(|(bp, ..)| prio > bp) {
                        best = Some((prio, fps, ft_ms, pid));
                        if prio == 3 {
                            break;
                        }
                    }
                }
            }
        }
        let _ = unsafe { UnmapViewOfFile(view) };
        let _ = unsafe { CloseHandle(handle) };
        best.map(|(_, fps, ft, pid)| (fps, ft, pid))
    }

    fn read_dwm_timing_sample() -> Option<DwmTimingSample> {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Dwm::{DWM_TIMING_INFO, DwmGetCompositionTimingInfo};
        let mut info = DWM_TIMING_INFO {
            cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
            ..Default::default()
        };
        unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut info) }.ok()?;
        Some(DwmTimingSample {
            frames_displayed: info.cFramesDisplayed,
            dx_presents: u64::from(info.cDXPresent),
            frames_complete: info.cFramesComplete,
        })
    }

    impl Sampler {
        pub fn new() -> Self {
            let (cpu_brand, cpu_cores, cpu_threads) = read_windows_cpu_info();
            Self {
                prev_cpu: read_cpu_times(),
                prev_net: None,
                last_disk_cap: None,
                pdh_disk: None,
                pdh_gpu_util: PdhCounter::new(w!(
                    "\\GPU Engine(*engtype_3D)\\Utilization Percentage"
                )),
                pdh_gpu_refresh_ticks: 0,
                pdh_gpu_vram: PdhCounter::new(w!("\\GPU Adapter Memory(*)\\Dedicated Usage")),
                pdh_thermal: PdhCounter::new(w!(
                    "\\Thermal Zone Information(*)\\High Precision Temperature"
                ))
                .or_else(|| PdhCounter::new(w!("\\Thermal Zone Information(*)\\Temperature"))),
                dxgi_vram_total_mb: read_dxgi_vram_total_mb(),
                nvidia_cache: None,
                fps_tracker: super::FpsTracker::default(),
                last_game_pid: None,
                prev_dwm_sample: None,
                privacy_cache: None,
                cpu_brand,
                cpu_cores,
                cpu_threads,
            }
        }

        pub fn sample(&mut self, collect_disk: bool, collect_net: bool) -> SystemMetrics {
            let cpu_pct = if let Some(curr) = read_cpu_times() {
                let pct = self
                    .prev_cpu
                    .map(|prev| compute_cpu_delta(prev, curr))
                    .unwrap_or(0.0);
                self.prev_cpu = Some(curr);
                pct
            } else {
                0.0
            };

            let (ram_pct, ram_used_gb, ram_total_gb) = read_ram();

            let now = Instant::now();
            let disk_cap = match &self.last_disk_cap {
                Some((v, at)) if now.duration_since(*at) < Duration::from_secs(10) => {
                    Some(v.clone())
                }
                _ => {
                    let v = read_all_storage_usage();
                    if let Some(cap) = v.as_ref() {
                        self.last_disk_cap = Some((cap.clone(), now));
                    }
                    v
                }
            };
            let (disk_used_pct, disk_used_gb, disk_total_gb, disks) = match disk_cap {
                Some((p, u, t, list)) => (Some(p), Some(u), Some(t), list),
                None => (None, None, None, Vec::new()),
            };

            let disk_activity_pct = if collect_disk {
                if self.pdh_disk.is_none() {
                    self.pdh_disk = PdhCounter::new(w!("\\PhysicalDisk(_Total)\\% Disk Time"));
                }
                self.pdh_disk
                    .as_mut()
                    .and_then(|p| p.sample_scalar_double())
            } else {
                None
            };

            let (net_down_bps, net_up_bps) = if collect_net {
                if let Some((rx, tx)) = read_net_totals() {
                    let speeds = if let Some((prx, ptx, pat)) = self.prev_net {
                        let dt = now.duration_since(pat).as_secs_f64().max(0.05);
                        let down = (rx.saturating_sub(prx) as f64 / dt) as u64;
                        let up = (tx.saturating_sub(ptx) as f64 / dt) as u64;
                        (down, up)
                    } else {
                        (0, 0)
                    };
                    self.prev_net = Some((rx, tx, now));
                    speeds
                } else {
                    (0, 0)
                }
            } else {
                self.prev_net = None;
                (0, 0)
            };

            let mut cpu_temp_c: Option<f32> = None;
            if let Some(therm) = self.pdh_thermal.as_mut() {
                let mut best_temp: Option<f32> = None;
                therm.sample_array(PDH_FMT_DOUBLE, |_, val| {
                    let raw = unsafe { val.Anonymous.doubleValue };
                    if !raw.is_finite() {
                        return;
                    }
                    let c = if raw > 2000.0 {
                        (raw / 10.0) - 273.15
                    } else if raw > 200.0 {
                        raw - 273.15
                    } else {
                        raw
                    } as f32;
                    if (5.0..=125.0).contains(&c) && best_temp.is_none_or(|b| c > b) {
                        best_temp = Some(c);
                    }
                });
                cpu_temp_c = best_temp;
            }

            let fg = crate::platform::snapshot_foreground();
            let mut gpu_pct: Option<f32> = None;
            let mut fg_pid_gpu_pct: Option<f32> = None;
            let mut saw_gpu_sample = false;
            if let Some(gpu_counter) = self.pdh_gpu_util.as_mut() {
                let mut by_luid: HashMap<String, f64> = HashMap::new();
                let mut pid_sum = 0.0f64;
                let mut pid_seen = false;
                if gpu_counter.sample_array(PDH_FMT_DOUBLE, |name, val| {
                    let v = unsafe { val.Anonymous.doubleValue };
                    if v.is_finite() && v >= 0.0 {
                        saw_gpu_sample = true;
                        *by_luid
                            .entry(extract_luid_key(name).to_owned())
                            .or_default() += v;
                        if let Some(target_pid) = fg.pid
                            && extract_pid_from_gpu_instance(name) == Some(target_pid)
                        {
                            pid_sum += v;
                            pid_seen = true;
                        }
                    }
                }) {
                    gpu_pct = by_luid
                        .into_values()
                        .fold(None, |acc: Option<f64>, v| {
                            Some(acc.map_or(v, |prev| prev.max(v)))
                        })
                        .map(|v| (v as f32).clamp(0.0, 100.0));
                    if pid_seen {
                        fg_pid_gpu_pct = Some((pid_sum as f32).clamp(0.0, 100.0));
                    }
                }
            }
            // Refresh wildcard PDH GPU Engine query periodically if a newly launched .exe game
            // isn't appearing in the existing counter instance snapshot.
            if (!saw_gpu_sample || (fg.pid.is_some() && fg_pid_gpu_pct.is_none()))
                && !crate::platform::is_known_non_game_app(&fg.app_name)
            {
                self.pdh_gpu_refresh_ticks = self.pdh_gpu_refresh_ticks.saturating_add(1);
                if self.pdh_gpu_refresh_ticks >= 12 {
                    self.pdh_gpu_refresh_ticks = 0;
                    self.pdh_gpu_util =
                        PdhCounter::new(w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"));
                }
            } else {
                self.pdh_gpu_refresh_ticks = 0;
            }

            let mut gpu_vram_used_mb: Option<f32> = None;
            if let Some(vram_counter) = self.pdh_gpu_vram.as_mut() {
                let mut max_bytes: Option<i64> = None;
                if vram_counter.sample_array(PDH_FMT_LARGE, |_, val| {
                    let b = unsafe { val.Anonymous.largeValue };
                    if b >= 0 && max_bytes.is_none_or(|m| b > m) {
                        max_bytes = Some(b);
                    }
                }) {
                    gpu_vram_used_mb = max_bytes.map(|b| (b as f64 / (1024.0 * 1024.0)) as f32);
                }
            }

            let mut gpu_vram_total_mb = self.dxgi_vram_total_mb;
            let mut gpu_temp_c: Option<f32> = None;

            let nv = match self.nvidia_cache {
                Some((cached, at)) if now.duration_since(at) < Duration::from_secs(3) => {
                    Some(cached)
                }
                _ => {
                    let fresh = read_nvidia_smi();
                    if let Some(v) = fresh {
                        self.nvidia_cache = Some((v, now));
                    }
                    fresh
                }
            };
            if let Some(nv) = nv {
                gpu_temp_c = nv.temp_c.or(gpu_temp_c);
                // Keep the higher active GPU utilization so an idle discrete/integrated GPU at 0%
                // never masks the GPU actually rendering the game.
                gpu_pct = match (nv.util_pct, gpu_pct) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                gpu_vram_used_mb = nv.vram_used_mb.or(gpu_vram_used_mb);
                gpu_vram_total_mb = nv.vram_total_mb.or(gpu_vram_total_mb);
            }

            let rtss_sample = read_rtss_sample(fg.pid, &fg.app_name);
            let non_game = crate::platform::is_known_non_game_app(&fg.app_name);
            let rtss_matched = rtss_sample.is_some_and(|(_, _, rpid)| {
                fg.pid == Some(rpid) || (!non_game && (fg.exclusive || fg.windowed))
            });
            let exe_rendering_3d = !non_game
                && (fg_pid_gpu_pct.is_some_and(|g| g >= 3.0)
                    || ((fg.exclusive || fg.windowed) && gpu_pct.is_some_and(|g| g >= 8.0))
                    || (fg.app_name.to_ascii_lowercase().ends_with(".exe")
                        && gpu_pct.is_some_and(|g| g >= 10.0)));
            let game_active = fg.is_game || rtss_matched || exe_rendering_3d;
            let mut game_name = String::new();
            let mut fps = None;
            let mut fps_avg = None;
            let mut fps_min = None;
            let mut fps_max = None;
            let mut frametime_ms = None;
            let mut fps_source = String::new();

            if game_active {
                game_name = fg.app_name.clone();
                if self.last_game_pid != fg.pid {
                    self.last_game_pid = fg.pid;
                    self.fps_tracker.reset();
                    self.prev_dwm_sample = None;
                }
                if let Some((rtss_fps, rtss_ft, _)) = rtss_sample {
                    self.fps_tracker.record_sampled(now, rtss_fps, rtss_ft);
                    fps_source = "RTSS".to_owned();
                } else if let Some(curr_dwm) = read_dwm_timing_sample() {
                    if let Some((prev_dwm, prev_at)) = self.prev_dwm_sample {
                        let dt = now.duration_since(prev_at).as_secs_f32();
                        let df = if curr_dwm.frames_displayed > prev_dwm.frames_displayed {
                            curr_dwm.frames_displayed - prev_dwm.frames_displayed
                        } else if curr_dwm.dx_presents > prev_dwm.dx_presents {
                            curr_dwm.dx_presents - prev_dwm.dx_presents
                        } else {
                            curr_dwm
                                .frames_complete
                                .saturating_sub(prev_dwm.frames_complete)
                        };
                        if dt >= 0.12 && df > 0 {
                            let sampled_fps = df as f32 / dt;
                            if sampled_fps >= 1.5 {
                                self.fps_tracker.record_sampled(
                                    now,
                                    sampled_fps,
                                    1000.0 / sampled_fps,
                                );
                            }
                        }
                    }
                    self.prev_dwm_sample = Some((curr_dwm, now));
                    if fps_source.is_empty() {
                        fps_source = "DWM".to_owned();
                    }
                }
                if let Some((c, a, mn, mx, ft)) = self.fps_tracker.summarize(now) {
                    fps = Some(c);
                    fps_avg = Some(a);
                    fps_min = Some(mn);
                    fps_max = Some(mx);
                    frametime_ms = Some(ft);
                }
            } else {
                self.last_game_pid = None;
                self.prev_dwm_sample = None;
                self.fps_tracker.reset();
            }

            let (mic_active, camera_active) =
                cached_privacy(&mut self.privacy_cache, detect_privacy_activity);
            SystemMetrics {
                cpu_pct,
                cpu_temp_c,
                gpu_pct,
                gpu_temp_c,
                gpu_vram_used_mb,
                gpu_vram_total_mb,
                ram_pct,
                ram_used_gb,
                ram_total_gb,
                disk_used_pct,
                disk_used_gb,
                disk_total_gb,
                disks,
                disk_activity_pct,
                net_down_bps,
                net_up_bps,
                battery: read_battery(),
                mic_active,
                camera_active,
                os_name: "Windows".to_owned(),
                cpu_brand: self.cpu_brand.clone(),
                cpu_cores: self.cpu_cores,
                cpu_threads: self.cpu_threads,
                uptime_secs: unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
                    / 1000,
                game_active,
                game_name,
                fps,
                fps_avg,
                fps_min,
                fps_max,
                frametime_ms,
                fps_source,
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::collections::{HashMap, HashSet};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use super::{
        FpsTracker, GpuSample, SystemMetrics, cached_privacy, compute_cpu_delta,
        detect_privacy_activity, parse_nvidia_smi_csv,
    };
    use crate::battery::read_battery;

    struct LinuxDamageWatcher {
        window_id: u32,
        stop: Arc<AtomicBool>,
        tracker: Arc<Mutex<FpsTracker>>,
    }

    impl Drop for LinuxDamageWatcher {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
        }
    }

    impl LinuxDamageWatcher {
        fn spawn(window_id: u32) -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let tracker = Arc::new(Mutex::new(FpsTracker::default()));
            let stop_c = stop.clone();
            let trk_c = tracker.clone();
            let _ = std::thread::Builder::new()
                .name("xdamage-fps".to_owned())
                .stack_size(96 * 1024)
                .spawn(move || {
                    use x11rb::connection::Connection as _;
                    use x11rb::protocol::Event;
                    use x11rb::protocol::damage::{ConnectionExt as _, ReportLevel};

                    let Ok((conn, _)) = x11rb::connect(None) else {
                        return;
                    };
                    if conn.damage_query_version(1, 1).is_err() {
                        return;
                    }
                    let Ok(damage_id) = conn.generate_id() else {
                        return;
                    };
                    let Ok(dc) = conn.damage_create(damage_id, window_id, ReportLevel::NON_EMPTY)
                    else {
                        return;
                    };
                    if dc.check().is_err() {
                        return;
                    }
                    let _ = conn.flush();
                    let mut last_present: Option<Instant> = None;

                    while !stop_c.load(Ordering::Acquire) {
                        let mut saw_damage = false;
                        while let Ok(Some(ev)) = conn.poll_for_event() {
                            if let Event::DamageNotify(d) = ev
                                && d.drawable == window_id
                            {
                                saw_damage = true;
                                let now = Instant::now();
                                if let Some(prev) = last_present {
                                    let dt = now.duration_since(prev).as_secs_f32();
                                    if dt >= 0.001
                                        && let Ok(mut guard) = trk_c.lock()
                                    {
                                        guard.record_frame_dt(now, dt);
                                    }
                                }
                                last_present = Some(now);
                            }
                        }
                        if saw_damage {
                            let _ = conn.damage_subtract(damage_id, 0u32, 0u32);
                            let _ = conn.flush();
                            std::thread::sleep(Duration::from_millis(4));
                        } else {
                            std::thread::sleep(Duration::from_millis(24));
                        }
                    }
                    let _ = conn.damage_destroy(damage_id);
                    let _ = conn.flush();
                });
            Self {
                window_id,
                stop,
                tracker,
            }
        }
    }

    pub struct Sampler {
        prev_cpu: Option<(u64, u64, u64)>,
        prev_disk: Option<(u64, u64, Instant)>,
        prev_net: Option<(u64, u64, Instant)>,
        disk_capacity: Option<(Instant, super::DiskUsageSnapshot)>,
        cpu_temp_sensor: Option<(Instant, Option<PathBuf>)>,
        gpu_cache: Option<(Instant, GpuSample)>,
        damage_watcher: Option<LinuxDamageWatcher>,
        privacy_cache: Option<(Instant, bool, bool)>,
        cpu_brand: String,
        cpu_cores: u16,
        cpu_threads: u16,
    }

    fn parse_linux_cpuinfo(text: &str) -> (String, u16, u16) {
        let mut brand = String::new();
        let mut physical_id: Option<&str> = None;
        let mut core_id: Option<&str> = None;
        let mut unique_cores = std::collections::HashSet::new();
        let mut logical = 0u16;

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                if let (Some(p), Some(c)) = (physical_id.take(), core_id.take()) {
                    unique_cores.insert((p, c));
                }
                physical_id = None;
                core_id = None;
                continue;
            }
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "processor" => logical = logical.saturating_add(1),
                    "model name" | "Hardware" if brand.is_empty() => {
                        brand = super::clean_cpu_brand(val);
                    }
                    "physical id" => physical_id = Some(val),
                    "core id" => core_id = Some(val),
                    _ => {}
                }
            }
        }
        if let (Some(p), Some(c)) = (physical_id, core_id) {
            unique_cores.insert((p, c));
        }

        let threads = if logical > 0 {
            logical
        } else {
            std::thread::available_parallelism()
                .map(|n| n.get() as u16)
                .unwrap_or(1)
        };
        let cores = if !unique_cores.is_empty() {
            unique_cores.len() as u16
        } else {
            threads
        };
        (brand, cores, threads)
    }

    impl Sampler {
        pub fn new() -> Self {
            let (cpu_brand, cpu_cores, cpu_threads) = std::fs::read_to_string("/proc/cpuinfo")
                .map(|s| parse_linux_cpuinfo(&s))
                .unwrap_or_else(|_| {
                    let t = std::thread::available_parallelism()
                        .map(|n| n.get() as u16)
                        .unwrap_or(1);
                    (String::new(), t, t)
                });
            Self {
                prev_cpu: None,
                prev_disk: None,
                prev_net: None,
                disk_capacity: None,
                cpu_temp_sensor: None,
                gpu_cache: None,
                damage_watcher: None,
                privacy_cache: None,
                cpu_brand,
                cpu_cores,
                cpu_threads,
            }
        }

        pub fn sample(&mut self, collect_disk: bool, collect_net: bool) -> SystemMetrics {
            let (mic_active, camera_active) =
                cached_privacy(&mut self.privacy_cache, detect_privacy_activity);
            let mut out = SystemMetrics {
                battery: read_battery(),
                mic_active,
                camera_active,
                os_name: "Linux".to_owned(),
                cpu_brand: self.cpu_brand.clone(),
                cpu_cores: self.cpu_cores,
                cpu_threads: self.cpu_threads,
                uptime_secs: std::fs::read_to_string("/proc/uptime")
                    .ok()
                    .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
                    .map(|v| v as u64)
                    .unwrap_or(0),
                ..Default::default()
            };

            if let Some(curr) = read_cpu_ticks() {
                if let Some(prev) = self.prev_cpu {
                    out.cpu_pct = compute_cpu_delta(prev, curr);
                }
                self.prev_cpu = Some(curr);
            }
            out.cpu_temp_c = self.read_cpu_temp();

            let (total_kb, avail_kb) = read_meminfo().unwrap_or((0, 0));
            if total_kb > 0 {
                let used_kb = total_kb.saturating_sub(avail_kb);
                out.ram_total_gb = total_kb as f32 / 1_048_576.0;
                out.ram_used_gb = used_kb as f32 / 1_048_576.0;
                out.ram_pct = (used_kb as f32 / total_kb as f32 * 100.0).clamp(0.0, 100.0);
            }

            // Always sample storage capacity (10s cached) so System & Home tabs display real usage
            // even when taskbar_show_disk is false.
            let recently_cached = self
                .disk_capacity
                .as_ref()
                .is_some_and(|(at, ..)| at.elapsed() < Duration::from_secs(10));
            if !recently_cached && let Some(snapshot) = disk_capacity() {
                self.disk_capacity = Some((Instant::now(), snapshot));
            }
            if let Some((_, (pct, used_gb, total_gb, disks))) = &self.disk_capacity {
                out.disk_used_pct = Some(*pct);
                out.disk_used_gb = Some(*used_gb);
                out.disk_total_gb = Some(*total_gb);
                out.disks = disks.clone();
            }

            if collect_disk {
                if let Some((read_ticks, write_ticks)) = disk_io_ticks() {
                    let now = Instant::now();
                    if let Some((prev_r, prev_w, prev_at)) = self.prev_disk {
                        let elapsed_ms = now.duration_since(prev_at).as_millis().max(1) as f64;
                        let busy_ms =
                            read_ticks.saturating_sub(prev_r) + write_ticks.saturating_sub(prev_w);
                        out.disk_activity_pct =
                            Some((busy_ms as f64 / elapsed_ms / 10.0).clamp(0.0, 100.0) as f32);
                    }
                    self.prev_disk = Some((read_ticks, write_ticks, now));
                }
            } else {
                self.prev_disk = None;
            }

            if collect_net {
                if let Some((rx, tx)) = net_bytes() {
                    let now = Instant::now();
                    if let Some((prev_rx, prev_tx, prev_at)) = self.prev_net {
                        let elapsed = now.duration_since(prev_at).as_secs_f64().max(0.001);
                        out.net_down_bps = (rx.saturating_sub(prev_rx) as f64 / elapsed) as u64;
                        out.net_up_bps = (tx.saturating_sub(prev_tx) as f64 / elapsed) as u64;
                    }
                    self.prev_net = Some((rx, tx, now));
                }
            } else {
                self.prev_net = None;
            }

            let (gpu_temp, gpu_pct, vram_used, vram_total) = self.read_gpu_metrics();
            out.gpu_temp_c = gpu_temp;
            out.gpu_pct = gpu_pct;
            out.gpu_vram_used_mb = vram_used;
            out.gpu_vram_total_mb = vram_total;

            let fg = crate::platform::snapshot_foreground();
            let game_active =
                fg.is_game || ((fg.exclusive || fg.windowed) && gpu_pct.is_some_and(|g| g >= 12.0));
            out.game_active = game_active;
            if game_active {
                out.game_name = fg.app_name.clone();
                if let Some(win_id) = fg.x11_window_id {
                    let need_respawn = self
                        .damage_watcher
                        .as_ref()
                        .is_none_or(|w| w.window_id != win_id);
                    if need_respawn {
                        self.damage_watcher = Some(LinuxDamageWatcher::spawn(win_id));
                    }
                    if let Some(w) = &self.damage_watcher
                        && let Ok(mut guard) = w.tracker.lock()
                        && let Some((c, a, mn, mx, ft)) = guard.summarize(Instant::now())
                    {
                        out.fps = Some(c);
                        out.fps_avg = Some(a);
                        out.fps_min = Some(mn);
                        out.fps_max = Some(mx);
                        out.frametime_ms = Some(ft);
                        out.fps_source = if fg.xwayland {
                            "XWayland".to_owned()
                        } else {
                            "XDamage".to_owned()
                        };
                    }
                } else {
                    self.damage_watcher = None;
                    out.fps_source = "Wayland".to_owned();
                }
            } else {
                self.damage_watcher = None;
            }

            out
        }

        fn read_cpu_temp(&mut self) -> Option<f32> {
            let need_discover = self
                .cpu_temp_sensor
                .as_ref()
                .is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(30));
            if need_discover {
                let path = discover_cpu_temp_sensor();
                self.cpu_temp_sensor = Some((Instant::now(), path));
            }
            let path = self.cpu_temp_sensor.as_ref()?.1.as_ref()?;
            if let Some(temp) = read_sysfs_temp_c(path) {
                return Some(temp);
            }
            self.cpu_temp_sensor = None;
            None
        }

        fn read_gpu_metrics(&mut self) -> (Option<f32>, Option<f32>, Option<f32>, Option<f32>) {
            let (mut temp, mut util, mut vram_used, mut vram_total, has_nvidia_active) =
                read_drm_sysfs_gpu();

            let need_nvidia = has_nvidia_active || (util.is_none() && temp.is_none());
            if need_nvidia {
                let cached = self
                    .gpu_cache
                    .as_ref()
                    .filter(|(at, _)| at.elapsed() < Duration::from_secs(2))
                    .map(|(_, data)| *data);
                let nv = match cached {
                    Some(v) => Some(v),
                    None => {
                        let fresh = read_nvidia_smi();
                        if let Some(v) = fresh {
                            self.gpu_cache = Some((Instant::now(), v));
                        }
                        fresh
                    }
                };
                if let Some(nv) = nv {
                    temp = nv.temp_c.or(temp);
                    util = nv.util_pct.or(util);
                    vram_used = nv.vram_used_mb.or(vram_used);
                    vram_total = nv.vram_total_mb.or(vram_total);
                }
            }
            (temp, util, vram_used, vram_total)
        }
    }

    pub(crate) fn parse_sysfs_millidegrees(raw: &str) -> Option<f32> {
        let val = raw.trim().parse::<f32>().ok()?;
        if !val.is_finite() {
            return None;
        }
        let c = if val > 250.0 { val / 1000.0 } else { val };
        (5.0..=125.0).contains(&c).then_some(c)
    }

    fn read_sysfs_temp_c(path: &Path) -> Option<f32> {
        let raw = fs::read_to_string(path).ok()?;
        parse_sysfs_millidegrees(&raw)
    }

    fn discover_cpu_temp_sensor() -> Option<PathBuf> {
        let mut best: Option<(u8, PathBuf)> = None;
        if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
            for entry in entries.flatten() {
                let dir = entry.path();
                let name = fs::read_to_string(dir.join("name"))
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                let driver_prio = if matches!(
                    name.as_str(),
                    "coretemp" | "k10temp" | "zenpower" | "cpu_thermal" | "cros_ec"
                ) {
                    30
                } else if matches!(name.as_str(), "thinkpad" | "dell_smm" | "asus-ec-sensors")
                    || name.starts_with("nct")
                    || name.starts_with("it87")
                {
                    20
                } else if name == "acpitz" {
                    5
                } else {
                    0
                };
                if driver_prio == 0 {
                    continue;
                }
                for idx in 1..=12u8 {
                    let input = dir.join(format!("temp{idx}_input"));
                    if !input.is_file() || read_sysfs_temp_c(&input).is_none() {
                        continue;
                    }
                    let label = fs::read_to_string(dir.join(format!("temp{idx}_label")))
                        .unwrap_or_default()
                        .trim()
                        .to_ascii_lowercase();
                    let label_bonus = if label.contains("package")
                        || label.contains("tctl")
                        || label.contains("tdie")
                        || label == "cpu"
                    {
                        9
                    } else if label.contains("core 0") || idx == 1 {
                        5
                    } else {
                        1
                    };
                    let score = driver_prio + label_bonus;
                    if best.as_ref().is_none_or(|(b, _)| score > *b) {
                        best = Some((score, input));
                    }
                }
            }
        }
        if let Some((_, p)) = best {
            return Some(p);
        }

        if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
            let mut zbest: Option<(u8, PathBuf)> = None;
            for entry in entries.flatten() {
                let dir = entry.path();
                if !dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.starts_with("thermal_zone"))
                {
                    continue;
                }
                let ttype = fs::read_to_string(dir.join("type"))
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                let score = if ttype.contains("x86_pkg_temp") {
                    20
                } else if ttype.contains("cpu") || ttype.contains("soc") {
                    15
                } else if ttype.contains("acpitz") {
                    5
                } else {
                    1
                };
                let temp_path = dir.join("temp");
                if temp_path.is_file()
                    && read_sysfs_temp_c(&temp_path).is_some()
                    && zbest.as_ref().is_none_or(|(b, _)| score > *b)
                {
                    zbest = Some((score, temp_path));
                }
            }
            if let Some((_, p)) = zbest {
                return Some(p);
            }
        }
        None
    }

    fn read_drm_sysfs_gpu() -> (Option<f32>, Option<f32>, Option<f32>, Option<f32>, bool) {
        let mut temp: Option<f32> = None;
        let mut util: Option<f32> = None;
        let mut vram_used: Option<f32> = None;
        let mut vram_total: Option<f32> = None;
        let mut nvidia_active = false;

        let Ok(entries) = fs::read_dir("/sys/class/drm") else {
            return (None, None, None, None, false);
        };
        for entry in entries.flatten() {
            let fname = entry.file_name();
            let name_str = fname.to_string_lossy();
            if !name_str.starts_with("card") || name_str.contains('-') {
                continue;
            }
            let dev = entry.path().join("device");
            let vendor = fs::read_to_string(dev.join("vendor")).unwrap_or_default();
            if vendor.trim().eq_ignore_ascii_case("0x10de") {
                let rt = fs::read_to_string(dev.join("power/runtime_status")).unwrap_or_default();
                if rt.trim() != "suspended" {
                    nvidia_active = true;
                }
            }
            if util.is_none()
                && let Ok(raw) = fs::read_to_string(dev.join("gpu_busy_percent"))
                && let Ok(v) = raw.trim().parse::<f32>()
                && v.is_finite()
            {
                util = Some(v.clamp(0.0, 100.0));
            }
            if vram_used.is_none()
                && let Ok(raw) = fs::read_to_string(dev.join("mem_info_vram_used"))
                && let Ok(bytes) = raw.trim().parse::<u64>()
            {
                vram_used = Some((bytes as f64 / 1_048_576.0) as f32);
            }
            if vram_total.is_none()
                && let Ok(raw) = fs::read_to_string(dev.join("mem_info_vram_total"))
                && let Ok(bytes) = raw.trim().parse::<u64>()
                && bytes > 0
            {
                vram_total = Some((bytes as f64 / 1_048_576.0) as f32);
            }
            if temp.is_none()
                && let Ok(hwmons) = fs::read_dir(dev.join("hwmon"))
            {
                for hw in hwmons.flatten() {
                    if let Some(t) = read_sysfs_temp_c(&hw.path().join("temp1_input")) {
                        temp = Some(t);
                        break;
                    }
                }
            }
        }
        (temp, util, vram_used, vram_total, nvidia_active)
    }

    fn find_nvidia_smi() -> Option<PathBuf> {
        static CACHE: OnceLock<Option<PathBuf>> = OnceLock::new();
        CACHE
            .get_or_init(|| {
                for cand in ["/usr/bin/nvidia-smi", "nvidia-smi"] {
                    if cand.starts_with('/') && !Path::new(cand).is_file() {
                        continue;
                    }
                    if let Ok(out) = std::process::Command::new(cand)
                        .args([
                            "--query-gpu=temperature.gpu",
                            "--format=csv,noheader,nounits",
                        ])
                        .output()
                        && out.status.success()
                    {
                        return Some(PathBuf::from(cand));
                    }
                }
                None
            })
            .clone()
    }

    fn read_nvidia_smi() -> Option<GpuSample> {
        let exe = find_nvidia_smi()?;
        let out = std::process::Command::new(exe)
            .args([
                "--query-gpu=temperature.gpu,utilization.gpu,memory.used,memory.total",
                "--format=csv,noheader,nounits",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        parse_nvidia_smi_csv(&String::from_utf8_lossy(&out.stdout))
    }

    fn read_cpu_ticks() -> Option<(u64, u64, u64)> {
        let text = fs::read_to_string("/proc/stat").ok()?;
        parse_cpu_line(&text)
    }

    fn parse_cpu_line(text: &str) -> Option<(u64, u64, u64)> {
        let line = text.lines().find(|line| line.starts_with("cpu "))?;
        let vals = line
            .split_whitespace()
            .skip(1)
            .map(|v| v.parse::<u64>().ok())
            .collect::<Option<Vec<_>>>()?;
        let user = vals.first().copied()? + vals.get(1).copied().unwrap_or(0);
        let idle = vals.get(3).copied()? + vals.get(4).copied().unwrap_or(0);
        let total = vals
            .iter()
            .copied()
            .enumerate()
            .filter(|(i, _)| *i < 8)
            .fold(0u64, |sum, (_, v)| sum.saturating_add(v));
        Some((idle, total - user, user))
    }

    fn read_meminfo() -> Option<(u64, u64)> {
        let text = fs::read_to_string("/proc/meminfo").ok()?;
        parse_meminfo(&text)
    }

    fn parse_meminfo(text: &str) -> Option<(u64, u64)> {
        let mut total = None;
        let mut available = None;
        let mut free = None;
        let mut buffers = None;
        let mut cached = None;
        for line in text.lines() {
            let (key, rest) = line.split_once(':')?;
            let value = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())?;
            match key {
                "MemTotal" => total = Some(value),
                "MemAvailable" => available = Some(value),
                "MemFree" => free = Some(value),
                "Buffers" => buffers = Some(value),
                "Cached" => cached = Some(value),
                _ => {}
            }
        }
        let total = total?;
        let avail =
            available.or_else(|| Some(free? + buffers.unwrap_or(0) + cached.unwrap_or(0)))?;
        Some((total, avail.min(total)))
    }

    fn parse_proc_mounts_fstypes(text: &str) -> HashMap<String, String> {
        let mut map = HashMap::new();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let Some(_src) = parts.next() else { continue };
            let Some(mount) = parts.next() else { continue };
            let Some(fstype) = parts.next() else { continue };
            let unescaped = mount.replace("\\040", " ");
            map.insert(unescaped, fstype.to_owned());
        }
        map
    }

    fn statvfs_root() -> Option<super::DiskUsageSnapshot> {
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        let rc = unsafe { libc::statvfs(c"/".as_ptr(), &mut st) };
        if rc != 0 || st.f_blocks == 0 || st.f_frsize == 0 {
            return None;
        }
        let bsize = u128::from(st.f_frsize);
        let total_b = u128::from(st.f_blocks) * bsize;
        let free_b = u128::from(st.f_bfree) * bsize;
        let avail_b = u128::from(st.f_bavail) * bsize;
        let used_b = total_b.saturating_sub(free_b);
        let denom = used_b.saturating_add(avail_b).max(1);
        let pct = ((used_b as f64 / denom as f64) * 100.0).clamp(0.0, 100.0) as f32;
        const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
        let used_gb = (used_b as f64 / GIB) as f32;
        let total_gb = (total_b as f64 / GIB) as f32;
        let free_gb = (avail_b as f64 / GIB) as f32;
        let disks = vec![super::DiskPartitionInfo {
            name: "/".to_owned(),
            mount: "/".to_owned(),
            used_gb,
            total_gb,
            free_gb,
            used_pct: pct,
        }];
        Some((pct, used_gb, total_gb, disks))
    }

    /// Aggregate unique backing filesystems via POSIX `df -P -k` + `/proc/mounts` fstype filtering,
    /// deduplicating Btrfs/bind subvolumes and excluding pseudo/loop/AppImage mounts, with a direct
    /// `statvfs("/")` fallback when `df` cannot inspect `/` (e.g. sandboxed environments).
    fn disk_capacity() -> Option<super::DiskUsageSnapshot> {
        let mounts_raw = fs::read_to_string("/proc/mounts").unwrap_or_default();
        let fstypes = parse_proc_mounts_fstypes(&mounts_raw);
        let out = std::process::Command::new("df")
            .args(["-P", "-k"])
            .env("LC_ALL", "C")
            .output()
            .ok();
        if let Some(out) = out
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(res) = parse_df_capacity_with_fs(&text, &fstypes) {
                return Some(res);
            }
        }
        statvfs_root()
    }

    pub(crate) fn parse_df_capacity_with_fs(
        text: &str,
        fstypes: &HashMap<String, String>,
    ) -> Option<super::DiskUsageSnapshot> {
        const PSEUDO_FS: &[&str] = &[
            "tmpfs",
            "devtmpfs",
            "proc",
            "sysfs",
            "devpts",
            "cgroup",
            "cgroup2",
            "mqueue",
            "hugetlbfs",
            "securityfs",
            "pstore",
            "debugfs",
            "tracefs",
            "bpf",
            "configfs",
            "fusectl",
            "efivarfs",
            "ramfs",
            "autofs",
            "binfmt_misc",
            "nsfs",
            "squashfs",
            "overlay",
            "iso9660",
            "fuse.AppImage",
            "fuse.portal",
            "fuse.gvfsd-fuse",
        ];

        let mut total_kb = 0_u64;
        let mut used_kb = 0_u64;
        let mut seen_devs: HashSet<&str> = HashSet::new();
        let mut disks = Vec::new();
        let mut found = false;

        for line in text.lines().skip(1) {
            let cols = line.split_whitespace().collect::<Vec<_>>();
            if cols.len() < 6 {
                continue;
            }
            let fs = cols[0];
            let mount = cols[5..].join(" ");
            if PSEUDO_FS.contains(&fs)
                || fs.starts_with("/dev/loop")
                || fs.starts_with("/dev/zram")
                || fs.ends_with(".AppImage")
                || fs.contains(".AppImage")
                || mount.starts_with("/tmp/.mount_")
                || mount.starts_with("/snap/")
            {
                continue;
            }
            if let Some(fstype) = fstypes.get(&mount)
                && PSEUDO_FS.contains(&fstype.as_str())
            {
                continue;
            }
            let Some(total) = cols[1].parse::<u64>().ok() else {
                continue;
            };
            let Some(used) = cols[2].parse::<u64>().ok() else {
                continue;
            };
            let avail_kb = cols[3]
                .parse::<u64>()
                .ok()
                .unwrap_or_else(|| total.saturating_sub(used));
            if total == 0 {
                continue;
            }
            if fs.starts_with('/') && !seen_devs.insert(fs) {
                // Btrfs subvolumes (@, @home, @var) or bind mounts share one partition; count once.
                continue;
            }
            let dev_short = fs.rsplit('/').next().unwrap_or(fs);
            let name = if mount == "/" {
                format!("/ ({dev_short})")
            } else {
                format!("{mount} ({dev_short})")
            };
            let d_total_gb = (total as f64 / 1_048_576.0) as f32;
            let d_used_gb = (used as f64 / 1_048_576.0) as f32;
            let d_free_gb = (avail_kb as f64 / 1_048_576.0) as f32;
            let d_pct = (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0) as f32;
            disks.push(super::DiskPartitionInfo {
                name,
                mount,
                used_gb: d_used_gb,
                total_gb: d_total_gb,
                free_gb: d_free_gb,
                used_pct: d_pct,
            });
            total_kb = total_kb.saturating_add(total);
            used_kb = used_kb.saturating_add(used);
            found = true;
        }
        if !found || total_kb == 0 {
            return None;
        }
        let pct = (used_kb as f64 / total_kb as f64 * 100.0).clamp(0.0, 100.0) as f32;
        Some((
            pct,
            (used_kb as f64 / 1_048_576.0) as f32,
            (total_kb as f64 / 1_048_576.0) as f32,
            disks,
        ))
    }

    #[cfg(test)]
    pub(crate) fn parse_df_capacity(text: &str) -> Option<(f32, Vec<super::DiskPartitionInfo>)> {
        parse_df_capacity_with_fs(text, &HashMap::new()).map(|(pct, _, _, disks)| (pct, disks))
    }

    fn disk_io_ticks() -> Option<(u64, u64)> {
        let text = fs::read_to_string("/proc/diskstats").ok()?;
        let mut reads = 0_u64;
        let mut writes = 0_u64;
        let mut found = false;
        for line in text.lines() {
            let cols = line.split_whitespace().collect::<Vec<_>>();
            let Some(name) = cols.get(2) else { continue };
            if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("dm-") {
                continue;
            }
            let Some(r) = cols.get(6).and_then(|v| v.parse::<u64>().ok()) else {
                continue;
            };
            let Some(w) = cols.get(10).and_then(|v| v.parse::<u64>().ok()) else {
                continue;
            };
            reads = reads.saturating_add(r);
            writes = writes.saturating_add(w);
            found = true;
        }
        found.then_some((reads, writes))
    }

    fn net_bytes() -> Option<(u64, u64)> {
        let text = fs::read_to_string("/proc/net/dev").ok()?;
        let mut rx = 0_u64;
        let mut tx = 0_u64;
        let mut found = false;
        for line in text.lines().skip(2) {
            let Some((name, rest)) = line.split_once(':') else {
                continue;
            };
            if name.trim() == "lo" {
                continue;
            }
            let cols = rest.split_whitespace().collect::<Vec<_>>();
            let Some(r) = cols.first().and_then(|v| v.parse::<u64>().ok()) else {
                continue;
            };
            let Some(t) = cols.get(8).and_then(|v| v.parse::<u64>().ok()) else {
                continue;
            };
            rx = rx.saturating_add(r);
            tx = tx.saturating_add(t);
            found = true;
        }
        found.then_some((rx, tx))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn linux_cpu_line_maps_idle_total_user() {
            let (idle, total_excluding_user, user) =
                parse_cpu_line("cpu  10 2 30 4 5 6 7 8 9 10\n").unwrap();
            assert_eq!(idle, 9);
            assert_eq!(total_excluding_user, 60);
            assert_eq!(user, 12);
            assert_eq!(compute_cpu_delta((9, 60, 12), (21, 70, 18)), 25.0);
        }

        #[test]
        fn linux_meminfo_uses_available_or_fallback() {
            let text = "MemTotal: 1000 kB\nMemFree: 100 kB\nBuffers: 50 kB\nCached: 250 kB\n";
            assert_eq!(parse_meminfo(text), Some((1000, 400)));
        }

        #[test]
        fn linux_sampler_reads_live_proc_metrics() {
            let mut sampler = Sampler::new();
            let metrics = sampler.sample(true, true);
            assert!(metrics.ram_total_gb > 0.0);
            assert!(metrics.ram_pct.is_finite());
            assert!(metrics.cpu_pct.is_finite());
            assert!(metrics.disk_used_pct.is_some());
        }

        #[test]
        fn linux_df_capacity_aggregates_system_mounts_and_skips_pseudo_filesystems() {
            // Shortened POSIX `df -P -k` output: root plus a separate /home mount, plus Btrfs
            // duplicate subvolume on /dev/sda1 and AppImage mount that must not skew totals.
            let text = "Filesystem 1024-blocks Used Available Capacity Mounted on\n\
                        /dev/sda1 100000 40000 60000 40% /\n\
                        /dev/sda1 100000 40000 60000 40% /var/log\n\
                        tmpfs 10000 8000 2000 80% /dev/shm\n\
                        Liebert_Dynamic_Island-0.2.0-x86_64.AppImage 5632 5632 0 100% /tmp/.mount_Lieber\n\
                        /dev/sdb1 200000 100000 100000 50% /home\n";
            let (pct, disks) = super::parse_df_capacity(text).expect("capacity");
            assert!((pct - 46.666_668).abs() < 0.01, "unexpected {pct}");
            assert_eq!(disks.len(), 2);
            assert_eq!(disks[0].mount, "/");
            assert_eq!(disks[1].mount, "/home");
        }

        #[test]
        fn parses_sysfs_millidegrees_and_nvidia_smi() {
            assert_eq!(parse_sysfs_millidegrees("54000\n"), Some(54.0));
            assert_eq!(parse_sysfs_millidegrees("42"), Some(42.0));
            assert_eq!(parse_sysfs_millidegrees("0"), None);

            let nv = parse_nvidia_smi_csv("39, 3, 1432, 2048\n").expect("nvidia row");
            assert_eq!(
                nv,
                GpuSample {
                    temp_c: Some(39.0),
                    util_pct: Some(3.0),
                    vram_used_mb: Some(1432.0),
                    vram_total_mb: Some(2048.0),
                }
            );
            assert_eq!(
                parse_nvidia_smi_csv("[N/A], 15, [Not Supported], 4096"),
                Some(GpuSample {
                    temp_c: None,
                    util_pct: Some(15.0),
                    vram_used_mb: None,
                    vram_total_mb: Some(4096.0),
                })
            );
        }
    }
}

#[cfg(all(not(windows), not(target_os = "linux")))]
#[allow(dead_code)]
mod imp {
    use super::SystemMetrics;
    use crate::battery::read_battery;

    pub struct Sampler;
    impl Sampler {
        pub fn new() -> Self {
            Self
        }
        pub fn sample(&mut self, _collect_disk: bool, _collect_net: bool) -> SystemMetrics {
            SystemMetrics {
                battery: read_battery(),
                ..Default::default()
            }
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn spawn_sysmon_worker(
    cmd_rx: mpsc::Receiver<SysmonCommand>,
    initial_enabled: bool,
    initial_interval_ms: u64,
    initial_disk: bool,
    initial_net: bool,
    event_tx: mpsc::Sender<PlatformEvent>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::Builder::new()
        .name("sysmon-worker".to_owned())
        .stack_size(128 * 1024)
        .spawn(move || {
            let mut enabled = initial_enabled;
            let mut interval_ms = initial_interval_ms.clamp(500, 5000);
            let mut collect_disk = initial_disk;
            let mut collect_net = initial_net;
            let mut sampler = imp::Sampler::new();
            let mut last_privacy: Option<(bool, bool)> = None;

            loop {
                let mut is_gaming = false;
                if enabled {
                    let metrics = sampler.sample(enabled && collect_disk, enabled && collect_net);
                    is_gaming = metrics.game_active;
                    last_privacy = Some((metrics.mic_active, metrics.camera_active));
                    if event_tx
                        .send(PlatformEvent::SystemMetrics(metrics))
                        .is_err()
                    {
                        break;
                    }
                    on_wake();
                } else {
                    let (mic_active, camera_active) = detect_privacy_activity();
                    if last_privacy != Some((mic_active, camera_active)) {
                        last_privacy = Some((mic_active, camera_active));
                        if event_tx
                            .send(PlatformEvent::PrivacyActivity {
                                mic_active,
                                camera_active,
                            })
                            .is_err()
                        {
                            break;
                        }
                        on_wake();
                    }
                }

                let wait = if is_gaming {
                    Duration::from_millis(interval_ms.min(250))
                } else if enabled {
                    Duration::from_millis(interval_ms)
                } else {
                    Duration::from_millis(1800)
                };

                match cmd_rx.recv_timeout(wait) {
                    Ok(SysmonCommand::SetConfig {
                        enabled: e,
                        interval_ms: iv,
                        collect_disk: d,
                        collect_net: n,
                    }) => {
                        enabled = e;
                        interval_ms = iv.clamp(500, 5000);
                        collect_disk = d;
                        collect_net = n;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        })
        .expect("spawn sysmon worker thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_delta_computes_percentage() {
        assert_eq!(compute_cpu_delta((100, 200, 100), (150, 250, 150)), 50.0);
        assert_eq!(compute_cpu_delta((100, 100, 100), (100, 100, 100)), 0.0);
    }

    #[test]
    fn format_speed_and_vram_scale_units() {
        assert_eq!(format_speed_bps(512), "512B");
        assert_eq!(format_speed_bps(15 * 1024), "15K");
        assert_eq!(format_speed_bps(2_621_440), "2.5M");
        assert_eq!(format_vram_mb(512.0, Some(1024.0)), "0.5/1.0G");
        assert_eq!(format_vram_mb(420.0, Some(512.0)), "420/512M");
    }

    #[test]
    fn pactl_capture_detection_only_counts_running_sources() {
        assert!(parse_pactl_capture(
            "Source Output #7\n\tState: RUNNING\n\tapplication.name = \"Discord\"\n"
        ));
        assert!(!parse_pactl_capture(
            "Source Output #8\n\tState: CORKED\n\tapplication.name = \"Firefox\"\n"
        ));
    }

    #[test]
    fn parses_nvidia_csv_rows() {
        let parsed = parse_nvidia_smi_csv("44, 12, 1200, 8192\n51, 68, 3072, 8192\n")
            .expect("picks busiest gpu");
        assert_eq!(
            parsed,
            GpuSample {
                temp_c: Some(51.0),
                util_pct: Some(68.0),
                vram_used_mb: Some(3072.0),
                vram_total_mb: Some(8192.0),
            }
        );
    }

    #[test]
    fn clean_cpu_brand_strips_trademarks_and_clock_suffix() {
        assert_eq!(
            super::clean_cpu_brand("Intel(R) Core(TM) i7-13700H CPU @ 2.40GHz"),
            "Intel Core i7-13700H"
        );
        assert_eq!(
            super::clean_cpu_brand("AMD Ryzen 7 7840HS w/ Radeon 780M Graphics"),
            "AMD Ryzen 7 7840HS w/ Radeon 780M Graphics"
        );
    }

    #[test]
    fn fps_tracker_computes_avg_min_max_and_frametime() {
        let mut tracker = FpsTracker::default();
        let t0 = Instant::now();
        tracker.record_frame_dt(t0, 0.010); // 100 FPS, 10.0 ms
        tracker.record_frame_dt(t0 + Duration::from_millis(16), 0.020); // 50 FPS, 20.0 ms
        tracker.record_frame_dt(t0 + Duration::from_millis(32), 0.008); // 125 FPS, 8.0 ms
        let (curr, avg, min, max, ft) = tracker
            .summarize(t0 + Duration::from_millis(40))
            .expect("fps summary");
        assert!((min - 50.0).abs() < 0.1, "min={min}");
        assert!((max - 125.0).abs() < 0.1, "max={max}");
        assert!((avg - 91.666).abs() < 0.5, "avg={avg}");
        assert!((curr - 91.666).abs() < 0.5, "curr={curr}");
        assert!((ft - 12.666).abs() < 0.5, "ft={ft}");

        // Samples older than 5 seconds expire cleanly.
        assert!(tracker.summarize(t0 + Duration::from_secs(10)).is_none());
    }
}
