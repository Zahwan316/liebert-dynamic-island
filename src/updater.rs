use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const GITHUB_RELEASES_API: &str =
    "https://api.github.com/repos/Zahwan316/liebert-dynamic-island/releases/latest";
pub const GITHUB_RELEASES_PAGE: &str =
    "https://github.com/Zahwan316/liebert-dynamic-island/releases";
pub const GITHUB_RELEASES_LATEST_WEB: &str =
    "https://github.com/Zahwan316/liebert-dynamic-island/releases/latest";
pub const GITHUB_RELEASES_EXPANDED_ASSETS_BASE: &str =
    "https://github.com/Zahwan316/liebert-dynamic-island/releases/expanded_assets/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAsset {
    pub name: String,
    pub download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateReleaseInfo {
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    pub notes: String,
    pub asset: Option<UpdateAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    UpToDate { latest_version: String },
    UpdateAvailable(UpdateReleaseInfo),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateInstallAction {
    RelaunchedAndShouldExit(String),
    DownloadedOrOpened(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateInstallPhase {
    Downloading,
    Installing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateInstallProgress {
    pub phase: UpdateInstallPhase,
    pub downloaded: u64,
    pub total: u64,
}

impl UpdateInstallProgress {
    pub fn downloading(downloaded: u64, total: u64) -> Self {
        Self {
            phase: UpdateInstallPhase::Downloading,
            downloaded,
            total,
        }
    }

    pub fn installing(total: u64) -> Self {
        Self {
            phase: UpdateInstallPhase::Installing,
            downloaded: total,
            total,
        }
    }

    pub fn fraction(self) -> Option<f32> {
        (self.total > 0).then(|| (self.downloaded as f32 / self.total as f32).clamp(0.0, 1.0))
    }

    pub fn percent(self) -> Option<u8> {
        self.fraction()
            .map(|f| (f * 100.0).round().clamp(0.0, 100.0) as u8)
    }

    pub fn status_text(self) -> String {
        match self.phase {
            UpdateInstallPhase::Downloading => match self.percent() {
                Some(percent) if self.total > 0 => format!(
                    "Downloading update {percent}% ({} / {})",
                    format_bytes(self.downloaded),
                    format_bytes(self.total)
                ),
                _ => format!("Downloading update ({})", format_bytes(self.downloaded)),
            },
            UpdateInstallPhase::Installing => "Download complete. Installing update...".to_owned(),
        }
    }
}

pub enum UpdateWorkerMsg {
    Checked(UpdateCheckOutcome),
    InstallProgress(UpdateInstallProgress),
    InstallFinished(Result<UpdateInstallAction, String>),
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Parses a semver string like `"v0.2.4"` or `"0.2.4-rc1"` into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

pub fn select_asset_for_target(
    assets: &[UpdateAsset],
    is_windows: bool,
    win_installed: bool,
    linux_appimage: bool,
) -> Option<UpdateAsset> {
    if is_windows {
        if win_installed {
            assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
                .or_else(|| {
                    assets
                        .iter()
                        .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
                })
                .or_else(|| {
                    assets
                        .iter()
                        .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
                })
                .cloned()
        } else {
            assets
                .iter()
                .find(|a| {
                    let l = a.name.to_ascii_lowercase();
                    l.contains("windows") && l.ends_with(".zip")
                })
                .or_else(|| {
                    assets
                        .iter()
                        .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
                })
                .or_else(|| {
                    assets
                        .iter()
                        .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
                })
                .cloned()
        }
    } else if linux_appimage {
        assets
            .iter()
            .find(|a| a.name.ends_with(".AppImage"))
            .or_else(|| {
                assets.iter().find(|a| {
                    a.name.to_ascii_lowercase().contains("linux") && a.name.ends_with(".tar.gz")
                })
            })
            .cloned()
    } else {
        assets
            .iter()
            .find(|a| {
                let l = a.name.to_ascii_lowercase();
                l.contains("linux") && l.ends_with(".tar.gz") && !l.contains("aur")
            })
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".AppImage")))
            .cloned()
    }
}

pub fn check_latest_release(current_version: &str) -> UpdateCheckOutcome {
    let api_resp = crate::net::http_agent()
        .get(GITHUB_RELEASES_API)
        .header(
            "User-Agent",
            &format!("LiebertDynamicIsland/{current_version}"),
        )
        .header("Accept", "application/vnd.github+json")
        .config()
        .http_status_as_error(false)
        .build()
        .call();

    match api_resp {
        Ok(mut resp) if resp.status().as_u16() == 200 => match resp.body_mut().read_to_string() {
            Ok(body) => parse_release_json(&body, current_version),
            Err(_) => check_latest_release_web(current_version),
        },
        Ok(resp) if matches!(resp.status().as_u16(), 403 | 429) => {
            // GitHub REST API unauthenticated rate limit hit; use rate-limit-free web fallback.
            check_latest_release_web(current_version)
        }
        Ok(resp) => {
            let status = resp.status().as_u16();
            match check_latest_release_web(current_version) {
                UpdateCheckOutcome::Error(_) => {
                    UpdateCheckOutcome::Error(format!("Update check failed: http status {status}"))
                }
                ok => ok,
            }
        }
        Err(err) => match check_latest_release_web(current_version) {
            UpdateCheckOutcome::Error(_) => {
                UpdateCheckOutcome::Error(format!("Update check failed: {err}"))
            }
            ok => ok,
        },
    }
}

/// Rate-limit-free fallback using `github.com/<owner>/<repo>/releases/latest` redirect
/// and `releases/expanded_assets/<tag>` HTML.
pub fn check_latest_release_web(current_version: &str) -> UpdateCheckOutcome {
    let ua = format!("LiebertDynamicIsland/{current_version}");
    let resp = match crate::net::http_agent()
        .get(GITHUB_RELEASES_LATEST_WEB)
        .header("User-Agent", &ua)
        .config()
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .call()
    {
        Ok(r) => r,
        Err(err) => return UpdateCheckOutcome::Error(format!("Update check failed: {err}")),
    };

    let status = resp.status().as_u16();
    let Some(location) = resp.headers().get("location").and_then(|v| v.to_str().ok()) else {
        return UpdateCheckOutcome::Error(format!(
            "Update check failed: http status {status} (missing redirect)"
        ));
    };
    let Some(tag_name) = parse_tag_from_location(location) else {
        return UpdateCheckOutcome::Error("Could not parse latest release tag".to_owned());
    };
    let version = tag_name.trim_start_matches(['v', 'V']).to_owned();
    if version.is_empty() {
        return UpdateCheckOutcome::Error("Empty release tag from GitHub".to_owned());
    }
    if !is_newer_version(&version, current_version) {
        return UpdateCheckOutcome::UpToDate {
            latest_version: version,
        };
    }

    let expanded_url = format!("{GITHUB_RELEASES_EXPANDED_ASSETS_BASE}{tag_name}");
    let assets = match crate::net::http_agent()
        .get(&expanded_url)
        .header("User-Agent", &ua)
        .call()
    {
        Ok(mut r) => r
            .body_mut()
            .read_to_string()
            .map(|html| parse_expanded_assets_html(&html, &tag_name))
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    };

    let asset = select_current_platform_asset(&assets);
    UpdateCheckOutcome::UpdateAvailable(UpdateReleaseInfo {
        version,
        tag_name: tag_name.clone(),
        html_url: format!("{GITHUB_RELEASES_PAGE}/tag/{tag_name}"),
        notes: "New release available on GitHub Releases.".to_owned(),
        asset,
    })
}

pub fn parse_tag_from_location(location: &str) -> Option<String> {
    let tag = location
        .split("/releases/tag/")
        .nth(1)?
        .split(['?', '#'])
        .next()?
        .trim()
        .trim_end_matches('/');
    (!tag.is_empty()).then(|| tag.to_owned())
}

pub fn parse_expanded_assets_html(html: &str, tag_name: &str) -> Vec<UpdateAsset> {
    let needle = format!("/Zahwan316/liebert-dynamic-island/releases/download/{tag_name}/");
    let mut assets = Vec::new();
    let mut rest = html;
    while let Some(idx) = rest.find(&needle) {
        let after = &rest[idx + needle.len()..];
        let Some(end) = after.find('"') else {
            break;
        };
        let raw_name = &after[..end];
        let name = raw_name.split(['?', '#']).next().unwrap_or(raw_name).trim();
        if !name.is_empty() && !assets.iter().any(|a: &UpdateAsset| a.name == name) {
            assets.push(UpdateAsset {
                name: name.to_owned(),
                download_url: format!("https://github.com{needle}{name}"),
                size: 0,
            });
        }
        rest = &after[end..];
    }
    assets
}

fn select_current_platform_asset(assets: &[UpdateAsset]) -> Option<UpdateAsset> {
    let win_installed = if cfg!(windows) {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("uninstall.exe").is_file()))
            .unwrap_or(false)
    } else {
        false
    };
    let linux_appimage = cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some();
    select_asset_for_target(assets, cfg!(windows), win_installed, linux_appimage)
}

pub fn parse_release_json(raw_json: &str, current_version: &str) -> UpdateCheckOutcome {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return UpdateCheckOutcome::Error("Invalid release JSON from GitHub".to_owned());
    };
    if val.get("draft").and_then(|v| v.as_bool()) == Some(true) {
        return UpdateCheckOutcome::UpToDate {
            latest_version: current_version.to_owned(),
        };
    }

    let tag_name = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_owned();
    let version = tag_name.trim_start_matches(['v', 'V']).to_owned();
    if version.is_empty() {
        return UpdateCheckOutcome::Error("Missing tag_name in GitHub Release".to_owned());
    }

    if !is_newer_version(&version, current_version) {
        return UpdateCheckOutcome::UpToDate {
            latest_version: version,
        };
    }

    let html_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(GITHUB_RELEASES_PAGE)
        .to_owned();
    let notes = val
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .lines()
        .find(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#')
        })
        .unwrap_or("New release available on GitHub Releases.")
        .trim()
        .chars()
        .take(160)
        .collect();

    let assets: Vec<UpdateAsset> = val
        .get("assets")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let name = item.get("name")?.as_str()?.to_owned();
                    let download_url = item.get("browser_download_url")?.as_str()?.to_owned();
                    let size = item.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
                    Some(UpdateAsset {
                        name,
                        download_url,
                        size,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let asset = select_current_platform_asset(&assets);

    UpdateCheckOutcome::UpdateAvailable(UpdateReleaseInfo {
        version,
        tag_name,
        html_url,
        notes,
        asset,
    })
}

pub fn spawn_update_check(
    current_version: &'static str,
    delay: Duration,
    tx: mpsc::Sender<UpdateWorkerMsg>,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    let _ = std::thread::Builder::new()
        .name("liebert-update-check".to_owned())
        .stack_size(256 * 1024)
        .spawn(move || {
            if !delay.is_zero() {
                std::thread::sleep(delay);
            }
            let outcome = check_latest_release(current_version);
            let _ = tx.send(UpdateWorkerMsg::Checked(outcome));
            wake();
        });
}

/// Polls GitHub Releases on startup and every 10 minutes using `If-None-Match` ETag caching.
pub fn spawn_release_listener(
    current_version: &'static str,
    initial_delay: Duration,
    tx: mpsc::Sender<UpdateWorkerMsg>,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    let _ = std::thread::Builder::new()
        .name("liebert-release-listener".to_owned())
        .stack_size(256 * 1024)
        .spawn(move || {
            if !initial_delay.is_zero() {
                std::thread::sleep(initial_delay);
            }
            let mut etag: Option<String> = None;
            loop {
                let mut req = crate::net::http_agent()
                    .get(GITHUB_RELEASES_API)
                    .header(
                        "User-Agent",
                        &format!("LiebertDynamicIsland/{current_version}"),
                    )
                    .header("Accept", "application/vnd.github+json")
                    .config()
                    .timeout_global(Some(Duration::from_secs(10)))
                    .http_status_as_error(false)
                    .build();
                if let Some(tag) = &etag {
                    req = req.header("If-None-Match", tag);
                }
                if let Ok(mut resp) = req.call() {
                    let status = resp.status().as_u16();
                    if status == 200 {
                        if let Some(new_etag) =
                            resp.headers().get("etag").and_then(|v| v.to_str().ok())
                        {
                            etag = Some(new_etag.to_owned());
                        }
                        if let Ok(body) = resp.body_mut().read_to_string() {
                            let outcome = parse_release_json(&body, current_version);
                            if tx.send(UpdateWorkerMsg::Checked(outcome)).is_err() {
                                return;
                            }
                            wake();
                        }
                    } else if matches!(status, 403 | 429) {
                        let outcome = check_latest_release_web(current_version);
                        if !matches!(outcome, UpdateCheckOutcome::Error(_)) {
                            if tx.send(UpdateWorkerMsg::Checked(outcome)).is_err() {
                                return;
                            }
                            wake();
                        }
                    }
                    crate::platform::light::trim_heap();
                }
                std::thread::sleep(Duration::from_secs(600));
            }
        });
}

pub fn spawn_update_install(
    info: UpdateReleaseInfo,
    tx: mpsc::Sender<UpdateWorkerMsg>,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    let _ = std::thread::Builder::new()
        .name("liebert-update-install".to_owned())
        .stack_size(256 * 1024)
        .spawn(move || {
            let progress_tx = tx.clone();
            let progress_wake = wake.clone();
            let mut on_progress = move |progress| {
                let _ = progress_tx.send(UpdateWorkerMsg::InstallProgress(progress));
                progress_wake();
            };
            let res = download_and_apply_update(&info, &mut on_progress);
            let _ = tx.send(UpdateWorkerMsg::InstallFinished(res));
            wake();
        });
}

fn stream_download(
    url: &str,
    dest: &Path,
    expected_size: u64,
    on_progress: &mut dyn FnMut(UpdateInstallProgress),
) -> Result<u64, String> {
    let mut resp = crate::net::http_agent()
        .get(url)
        .header(
            "User-Agent",
            concat!("LiebertDynamicIsland/", env!("CARGO_PKG_VERSION")),
        )
        .config()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;

    let total = if expected_size > 0 {
        expected_size
    } else {
        resp.body().content_length().unwrap_or(0)
    };
    on_progress(UpdateInstallProgress::downloading(0, total));
    let mut reader = resp.body_mut().as_reader();
    let tmp = dest.with_extension("download.tmp");
    let mut file = fs::File::create(&tmp).map_err(|e| format!("Create temp file failed: {e}"))?;
    let bytes = copy_with_progress(&mut reader, &mut file, total, &mut |downloaded, total| {
        on_progress(UpdateInstallProgress::downloading(downloaded, total));
    })
    .map_err(|e| format!("Write download failed: {e}"))?;
    let _ = file.flush();
    drop(file);
    if bytes < 1024 {
        let _ = fs::remove_file(&tmp);
        return Err("Downloaded asset unexpectedly small".to_owned());
    }
    if let Ok(mut check) = fs::File::open(&tmp) {
        let mut head = [0u8; 64];
        if let Ok(n) = check.read(&mut head) {
            let prefix = String::from_utf8_lossy(&head[..n])
                .trim_start()
                .to_ascii_lowercase();
            if prefix.starts_with("<!doctype") || prefix.starts_with("<html") {
                let _ = fs::remove_file(&tmp);
                return Err("Release asset returned an HTML page instead of binary".to_owned());
            }
        }
    }
    fs::rename(&tmp, dest).map_err(|e| format!("Finalize downloaded file failed: {e}"))?;
    Ok(bytes)
}

fn copy_with_progress(
    reader: &mut impl Read,
    writer: &mut impl Write,
    total: u64,
    on_progress: &mut dyn FnMut(u64, u64),
) -> std::io::Result<u64> {
    const CHUNK: usize = 64 * 1024;
    let mut buf = vec![0u8; CHUNK];
    let mut downloaded = 0u64;
    let mut last_emitted = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n])?;
        downloaded += n as u64;
        if downloaded - last_emitted >= CHUNK as u64 || (total > 0 && downloaded >= total) {
            on_progress(downloaded, total);
            last_emitted = downloaded;
        }
    }
    if last_emitted != downloaded {
        on_progress(downloaded, total);
    }
    Ok(downloaded)
}

pub fn open_release_url(url: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = url;
}

pub fn download_and_apply_update(
    info: &UpdateReleaseInfo,
    on_progress: &mut dyn FnMut(UpdateInstallProgress),
) -> Result<UpdateInstallAction, String> {
    let Some(asset) = &info.asset else {
        open_release_url(&info.html_url);
        return Ok(UpdateInstallAction::DownloadedOrOpened(format!(
            "Opened GitHub Release v{} in browser",
            info.version
        )));
    };

    let work_dir = std::env::temp_dir().join(format!("liebert-update-{}", info.version));
    let _ = fs::create_dir_all(&work_dir);
    let safe_name: String = asset
        .name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let dest = work_dir.join(if safe_name.is_empty() {
        "release-asset.bin".to_owned()
    } else {
        safe_name
    });

    let bytes = stream_download(&asset.download_url, &dest, asset.size, on_progress)?;
    on_progress(UpdateInstallProgress::installing(bytes));

    #[cfg(target_os = "linux")]
    {
        apply_linux_update(info, &dest, &work_dir)
    }
    #[cfg(windows)]
    {
        apply_windows_update(info, &dest, &work_dir)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = work_dir;
        Ok(UpdateInstallAction::DownloadedOrOpened(format!(
            "Downloaded {} to {}",
            info.version,
            dest.display()
        )))
    }
}

#[cfg(target_os = "linux")]
fn normalize_linux_path(raw: &std::ffi::OsStr) -> PathBuf {
    let s = raw.to_string_lossy();
    let mut out = String::with_capacity(s.len());
    let mut prev_slash = false;
    for ch in s.chars() {
        if ch == '/' {
            if !prev_slash {
                out.push('/');
            }
            prev_slash = true;
        } else {
            prev_slash = false;
            out.push(ch);
        }
    }
    if out.is_empty() {
        PathBuf::from(raw)
    } else {
        PathBuf::from(out)
    }
}

#[cfg(target_os = "linux")]
fn spawn_linux_detached_replace(
    staged: &Path,
    target: &Path,
    work_dir: &Path,
    clear_appimage_env: bool,
) -> Result<(), String> {
    use std::process::Stdio;
    let script = if clear_appimage_env {
        r#"pid="$1"; staged="$2"; target="$3"; wdir="$4"
i=0
while [ "$i" -lt 50 ] && kill -0 "$pid" 2>/dev/null; do
  sleep 0.12
  i=$((i + 1))
done
sleep 0.25
mv -f "$staged" "$target" && chmod 755 "$target" || exit 1
rm -rf "$wdir"
unset APPIMAGE APPDIR ARGV0 OWD
exec "$target" </dev/null >/dev/null 2>&1"#
    } else {
        r#"pid="$1"; staged="$2"; target="$3"; wdir="$4"
i=0
while [ "$i" -lt 50 ] && kill -0 "$pid" 2>/dev/null; do
  sleep 0.12
  i=$((i + 1))
done
sleep 0.25
mv -f "$staged" "$target" && chmod 755 "$target" || exit 1
rm -rf "$wdir"
exec "$target" </dev/null >/dev/null 2>&1"#
    };
    Command::new("sh")
        .arg("-c")
        .arg(script)
        .arg("liebert-updater")
        .arg(std::process::id().to_string())
        .arg(staged)
        .arg(target)
        .arg(work_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn updater helper: {e}"))?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn apply_linux_update(
    info: &UpdateReleaseInfo,
    downloaded: &Path,
    work_dir: &Path,
) -> Result<UpdateInstallAction, String> {
    use std::os::unix::fs::PermissionsExt;

    if let Some(appimage_os) = std::env::var_os("APPIMAGE")
        && downloaded
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".AppImage"))
    {
        let target = normalize_linux_path(&appimage_os);
        let parent = target.parent().unwrap_or(work_dir);
        let probe = parent.join(".liebert-write-check.tmp");
        if fs::File::create(&probe).is_ok() {
            let _ = fs::remove_file(&probe);
            let staged = parent.join(".liebert-dynamic-island.AppImage.new");
            fs::copy(downloaded, &staged).map_err(|e| format!("Stage AppImage failed: {e}"))?;
            let mut perms = fs::metadata(&staged)
                .map_err(|e| format!("Stat staged AppImage failed: {e}"))?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&staged, perms)
                .map_err(|e| format!("Chmod staged AppImage failed: {e}"))?;
            let _ = fs::remove_file(downloaded);
            spawn_linux_detached_replace(&staged, &target, work_dir, true)?;
            return Ok(UpdateInstallAction::RelaunchedAndShouldExit(format!(
                "Updating AppImage to v{}...",
                info.version
            )));
        }
        open_release_url(&info.html_url);
        return Ok(UpdateInstallAction::DownloadedOrOpened(format!(
            "Downloaded v{} to {} (AppImage folder {} is read-only)",
            info.version,
            downloaded.display(),
            parent.display()
        )));
    }

    if downloaded
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(".tar.gz"))
    {
        let extract_dir = work_dir.join("extracted");
        let _ = fs::create_dir_all(&extract_dir);
        let status = Command::new("tar")
            .arg("-xzf")
            .arg(downloaded)
            .arg("-C")
            .arg(&extract_dir)
            .status()
            .map_err(|e| format!("Failed to extract archive: {e}"))?;
        if !status.success() {
            return Err("Archive extraction failed".to_owned());
        }
        let bin_path = find_file_named(&extract_dir, "liebert-dynamic-island")
            .ok_or_else(|| "Updated binary not found in archive".to_owned())?;
        if let Ok(cur_exe_raw) = std::env::current_exe() {
            let cur_exe = normalize_linux_path(cur_exe_raw.as_os_str());
            if let Some(exe_dir) = cur_exe.parent() {
                let probe = exe_dir.join(".liebert-write-check.tmp");
                if fs::File::create(&probe).is_ok() {
                    let _ = fs::remove_file(&probe);
                    let staged = exe_dir.join(".liebert-dynamic-island.new");
                    fs::copy(&bin_path, &staged)
                        .map_err(|e| format!("Stage updated binary failed: {e}"))?;
                    let mut perms = fs::metadata(&staged)
                        .map_err(|e| format!("Stat binary failed: {e}"))?
                        .permissions();
                    perms.set_mode(0o755);
                    let _ = fs::set_permissions(&staged, perms);
                    spawn_linux_detached_replace(&staged, &cur_exe, work_dir, false)?;
                    return Ok(UpdateInstallAction::RelaunchedAndShouldExit(format!(
                        "Updating binary to v{}...",
                        info.version
                    )));
                }
            }
        }
        open_release_url(&info.html_url);
        return Ok(UpdateInstallAction::DownloadedOrOpened(format!(
            "Downloaded v{} to {} (system package path is read-only without package manager)",
            info.version,
            bin_path.display()
        )));
    }

    open_release_url(&info.html_url);
    Ok(UpdateInstallAction::DownloadedOrOpened(format!(
        "Downloaded v{} to {}",
        info.version,
        downloaded.display()
    )))
}

#[cfg(target_os = "linux")]
fn find_file_named(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.file_name().and_then(|n| n.to_str()) == Some(name) {
            return Some(p);
        }
        if p.is_dir()
            && let Some(found) = find_file_named(&p, name)
        {
            return Some(found);
        }
    }
    None
}

#[cfg(windows)]
fn windows_path_for_cmd(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let cleaned = raw
        .strip_prefix(r"\\?\UNC\")
        .map(|p| format!(r"\\{p}"))
        .or_else(|| raw.strip_prefix(r"\\?\").map(str::to_owned))
        .unwrap_or_else(|| raw.to_string());
    // Collapse accidental forward-slash UNC-like prefixes (`//?/C:/...` or `//C:/...`) into native paths.
    let norm = cleaned.replace('/', r"\");
    if let Some(rest) = norm.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else if let Some(rest) = norm.strip_prefix(r"\\")
        && rest.get(1..3) == Some(r":\")
    {
        rest.to_owned()
    } else {
        norm
    }
}

#[cfg(windows)]
fn ps_quote(path: &Path) -> String {
    windows_path_for_cmd(path).replace('\'', "''")
}

#[cfg(windows)]
fn spawn_windows_ps_updater(script_body: &str, work_dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let ps1_path = work_dir.join("apply-update.ps1");
    fs::write(&ps1_path, script_body)
        .map_err(|e| format!("Failed to write Windows updater script: {e}"))?;
    let ps1_arg = windows_path_for_cmd(&ps1_path);
    Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
            &ps1_arg,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to launch Windows updater: {e}"))?;
    Ok(())
}

#[cfg(windows)]
fn apply_windows_update(
    info: &UpdateReleaseInfo,
    downloaded: &Path,
    work_dir: &Path,
) -> Result<UpdateInstallAction, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let cur_exe_raw =
        std::env::current_exe().map_err(|e| format!("Resolve current exe failed: {e}"))?;
    let cur_exe = PathBuf::from(windows_path_for_cmd(&cur_exe_raw));
    let downloaded = PathBuf::from(windows_path_for_cmd(downloaded));
    let work_dir = PathBuf::from(windows_path_for_cmd(work_dir));
    let cur_dir = cur_exe
        .parent()
        .map(windows_path_for_cmd)
        .unwrap_or_else(|| ".".to_owned());
    let name_lower = downloaded
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let self_pid = std::process::id();

    if name_lower.ends_with(".exe") {
        let script = format!(
            concat!(
                "$ErrorActionPreference = 'Stop'\r\n",
                "$selfPid = {pid}\r\n",
                "$curExe = '{cur_exe}'\r\n",
                "$curDir = '{cur_dir}'\r\n",
                "$installer = '{installer}'\r\n",
                "$workDir = '{work_dir}'\r\n",
                "$deadline = (Get-Date).AddSeconds(15)\r\n",
                "while ((Get-Date) -lt $deadline) {{\r\n",
                "  $procs = @(Get-Process -Name 'liebert-dynamic-island','liebert-settings' -ErrorAction SilentlyContinue)\r\n",
                "  if ($procs.Count -eq 0) {{ break }}\r\n",
                "  Wait-Process -Id $selfPid -Timeout 1 -ErrorAction SilentlyContinue\r\n",
                "  Start-Sleep -Milliseconds 250\r\n",
                "}}\r\n",
                "Start-Sleep -Milliseconds 350\r\n",
                "$psi = New-Object System.Diagnostics.ProcessStartInfo\r\n",
                "$psi.FileName = $installer\r\n",
                "$psi.Arguments = \"/S /D=$curDir\"\r\n",
                "$psi.UseShellExecute = $true\r\n",
                "$p = [System.Diagnostics.Process]::Start($psi)\r\n",
                "if ($p) {{ $p.WaitForExit() }}\r\n",
                "if (Test-Path -LiteralPath $curExe) {{\r\n",
                "  Start-Process -FilePath $curExe -WorkingDirectory $curDir\r\n",
                "}}\r\n",
                "Remove-Item -LiteralPath $workDir -Recurse -Force -ErrorAction SilentlyContinue\r\n",
            ),
            pid = self_pid,
            cur_exe = ps_quote(&cur_exe),
            cur_dir = cur_dir.replace('\'', "''"),
            installer = ps_quote(&downloaded),
            work_dir = ps_quote(&work_dir),
        );
        spawn_windows_ps_updater(&script, &work_dir)?;
        return Ok(UpdateInstallAction::RelaunchedAndShouldExit(format!(
            "Installing v{} via setup...",
            info.version
        )));
    }

    if name_lower.ends_with(".zip") {
        let extract_dir = work_dir.join("extracted");
        let _ = fs::create_dir_all(&extract_dir);
        let ps_cmd = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            ps_quote(&downloaded),
            ps_quote(&extract_dir)
        );
        let status = Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &ps_cmd,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to expand update zip: {e}"))?;
        if !status.success() {
            return Err("Update zip extraction failed".to_owned());
        }
        let new_exe = find_file_named_win(&extract_dir, "liebert-dynamic-island.exe")
            .ok_or_else(|| "liebert-dynamic-island.exe missing in update archive".to_owned())?;
        let script = format!(
            concat!(
                "$ErrorActionPreference = 'Stop'\r\n",
                "$selfPid = {pid}\r\n",
                "$curExe = '{cur_exe}'\r\n",
                "$curDir = '{cur_dir}'\r\n",
                "$newExe = '{new_exe}'\r\n",
                "$workDir = '{work_dir}'\r\n",
                "$deadline = (Get-Date).AddSeconds(15)\r\n",
                "while ((Get-Date) -lt $deadline) {{\r\n",
                "  $procs = @(Get-Process -Name 'liebert-dynamic-island','liebert-settings' -ErrorAction SilentlyContinue)\r\n",
                "  if ($procs.Count -eq 0) {{ break }}\r\n",
                "  Wait-Process -Id $selfPid -Timeout 1 -ErrorAction SilentlyContinue\r\n",
                "  Start-Sleep -Milliseconds 250\r\n",
                "}}\r\n",
                "$copied = $false\r\n",
                "for ($i = 0; $i -lt 12; $i++) {{\r\n",
                "  try {{\r\n",
                "    Copy-Item -LiteralPath $newExe -Destination $curExe -Force\r\n",
                "    $copied = $true\r\n",
                "    break\r\n",
                "  }} catch {{\r\n",
                "    Start-Sleep -Milliseconds 350\r\n",
                "  }}\r\n",
                "}}\r\n",
                "if ($copied -and (Test-Path -LiteralPath $curExe)) {{\r\n",
                "  Start-Process -FilePath $curExe -WorkingDirectory $curDir\r\n",
                "}}\r\n",
                "Remove-Item -LiteralPath $workDir -Recurse -Force -ErrorAction SilentlyContinue\r\n",
            ),
            pid = self_pid,
            cur_exe = ps_quote(&cur_exe),
            cur_dir = cur_dir.replace('\'', "''"),
            new_exe = ps_quote(&new_exe),
            work_dir = ps_quote(&work_dir),
        );
        spawn_windows_ps_updater(&script, &work_dir)?;
        return Ok(UpdateInstallAction::RelaunchedAndShouldExit(format!(
            "Updating portable binary to v{}...",
            info.version
        )));
    }

    open_release_url(&info.html_url);
    Ok(UpdateInstallAction::DownloadedOrOpened(format!(
        "Downloaded v{} to {}",
        info.version,
        downloaded.display()
    )))
}

#[cfg(windows)]
fn find_file_named_win(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file()
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        {
            return Some(p);
        }
        if p.is_dir()
            && let Some(found) = find_file_named_win(&p, name)
        {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_double_digits() {
        assert_eq!(parse_semver("v0.2.4"), Some((0, 2, 4)));
        assert_eq!(parse_semver("0.2.10"), Some((0, 2, 10)));
        assert!(is_newer_version("v0.2.4", "0.2.3"));
        assert!(is_newer_version("v0.2.10", "0.2.9"));
        assert!(!is_newer_version("v0.2.3", "0.2.3"));
        assert!(!is_newer_version("v0.2.2", "0.2.3"));
    }

    #[test]
    fn copy_with_progress_reports_final_download_size() {
        let source = vec![7u8; 150 * 1024];
        let total = source.len() as u64;
        let mut output = Vec::new();
        let mut ticks = Vec::new();
        let copied = copy_with_progress(
            &mut source.as_slice(),
            &mut output,
            total,
            &mut |downloaded, total| ticks.push((downloaded, total)),
        )
        .expect("copy succeeds");

        assert_eq!(copied, total);
        assert_eq!(output.len(), source.len());
        assert_eq!(ticks.first(), Some(&(64 * 1024, total)));
        assert_eq!(ticks.last(), Some(&(total, total)));
        assert!(ticks.len() < 10);
    }

    #[test]
    fn install_progress_reports_known_and_unknown_fractions() {
        let downloading = UpdateInstallProgress::downloading(512, 1024);
        assert_eq!(downloading.fraction(), Some(0.5));
        assert_eq!(downloading.percent(), Some(50));
        assert!(downloading.status_text().contains("50%"));

        let unknown = UpdateInstallProgress::downloading(512, 0);
        assert_eq!(unknown.fraction(), None);
        assert_eq!(unknown.percent(), None);
        assert!(unknown.status_text().contains("512 B"));

        let installing = UpdateInstallProgress::installing(1024);
        assert_eq!(installing.fraction(), Some(1.0));
        assert_eq!(installing.percent(), Some(100));
    }

    #[test]
    fn format_bytes_uses_compact_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1500), "1.5 KB");
        assert_eq!(format_bytes(5_000_000), "5.0 MB");
    }

    #[test]
    fn release_json_parsing_picks_platform_asset() {
        let json = r###"{
            "tag_name": "v9.9.9",
            "html_url": "https://github.com/Zahwan316/liebert-dynamic-island/releases/tag/v9.9.9",
            "body": "## What's Changed\nAdded auto-update and sound.",
            "draft": false,
            "assets": [
                {"name": "Liebert_Dynamic_Island-9.9.9-x86_64.AppImage", "browser_download_url": "https://example.com/app.AppImage", "size": 6500000},
                {"name": "liebert-dynamic-island-linux-x86_64.tar.gz", "browser_download_url": "https://example.com/linux.tar.gz", "size": 6100000},
                {"name": "liebert-dynamic-island-windows-x86_64.zip", "browser_download_url": "https://example.com/win.zip", "size": 4400000},
                {"name": "liebert-dynamic-island-windows-x86_64-setup.exe", "browser_download_url": "https://example.com/setup.exe", "size": 3400000}
            ]
        }"###;
        let UpdateCheckOutcome::UpdateAvailable(info) = parse_release_json(json, "0.2.3") else {
            panic!("expected update available");
        };
        assert_eq!(info.version, "9.9.9");
        assert!(info.notes.contains("auto-update"));

        let assets = vec![
            UpdateAsset {
                name: "Liebert_Dynamic_Island-9.9.9-x86_64.AppImage".to_owned(),
                download_url: "a".to_owned(),
                size: 1,
            },
            UpdateAsset {
                name: "liebert-dynamic-island-linux-x86_64.tar.gz".to_owned(),
                download_url: "b".to_owned(),
                size: 1,
            },
            UpdateAsset {
                name: "liebert-dynamic-island-windows-x86_64.zip".to_owned(),
                download_url: "c".to_owned(),
                size: 1,
            },
            UpdateAsset {
                name: "liebert-dynamic-island-windows-x86_64-setup.exe".to_owned(),
                download_url: "d".to_owned(),
                size: 1,
            },
        ];
        assert_eq!(
            select_asset_for_target(&assets, true, true, false)
                .unwrap()
                .name,
            "liebert-dynamic-island-windows-x86_64-setup.exe"
        );
        assert_eq!(
            select_asset_for_target(&assets, true, false, false)
                .unwrap()
                .name,
            "liebert-dynamic-island-windows-x86_64.zip"
        );
        assert_eq!(
            select_asset_for_target(&assets, false, false, true)
                .unwrap()
                .name,
            "Liebert_Dynamic_Island-9.9.9-x86_64.AppImage"
        );
        assert_eq!(
            select_asset_for_target(&assets, false, false, false)
                .unwrap()
                .name,
            "liebert-dynamic-island-linux-x86_64.tar.gz"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn normalize_linux_path_collapses_leading_double_slashes() {
        let cleaned = normalize_linux_path(std::ffi::OsStr::new("//opt//liebert//app.AppImage"));
        assert_eq!(cleaned, PathBuf::from("/opt/liebert/app.AppImage"));
    }

    #[test]
    fn web_fallback_parses_tag_and_expanded_assets() {
        assert_eq!(
            parse_tag_from_location(
                "https://github.com/Zahwan316/liebert-dynamic-island/releases/tag/v0.5.1"
            )
            .as_deref(),
            Some("v0.5.1")
        );
        let html = r#"
            <a href="/Zahwan316/liebert-dynamic-island/releases/download/v0.5.1/Liebert_Dynamic_Island-0.5.1-x86_64.AppImage">AppImage</a>
            <a href="/Zahwan316/liebert-dynamic-island/releases/download/v0.5.1/liebert-dynamic-island-windows-x86_64-setup.exe">Setup</a>
        "#;
        let assets = parse_expanded_assets_html(html, "v0.5.1");
        assert_eq!(assets.len(), 2);
        assert_eq!(
            assets[0].download_url,
            "https://github.com/Zahwan316/liebert-dynamic-island/releases/download/v0.5.1/Liebert_Dynamic_Island-0.5.1-x86_64.AppImage"
        );
        assert_eq!(
            assets[1].name,
            "liebert-dynamic-island-windows-x86_64-setup.exe"
        );
    }
}
