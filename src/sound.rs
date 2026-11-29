use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{OnceLock, mpsc};
use std::time::{Duration, Instant};

const NOTIFICATION_MP3: &[u8] = include_bytes!("../assets/new-notification.mp3");
const MIN_REPLAY_GAP: Duration = Duration::from_millis(160);

fn sound_sender() -> &'static mpsc::Sender<()> {
    static TX: OnceLock<mpsc::Sender<()>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<()>();
        let _ = std::thread::Builder::new()
            .name("liebert-sound".to_owned())
            .stack_size(128 * 1024)
            .spawn(move || sound_worker_loop(rx));
        tx
    })
}

/// Plays the bundled notification sound asynchronously without blocking the UI thread.
pub fn play_notification_sound() {
    let _ = sound_sender().send(());
}

fn resolve_sound_path() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let beside = dir.join("assets").join("new-notification.mp3");
        if beside.is_file() {
            return Some(beside);
        }
    }
    let local = PathBuf::from("assets/new-notification.mp3");
    if local.is_file() {
        return Some(local);
    }

    let cache_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let cached = cache_dir.join("liebert-notification.mp3");
    let up_to_date = fs::metadata(&cached)
        .map(|m| m.len() == NOTIFICATION_MP3.len() as u64)
        .unwrap_or(false);
    if !up_to_date {
        let tmp = cache_dir.join("liebert-notification.mp3.tmp");
        let mut f = fs::File::create(&tmp).ok()?;
        f.write_all(NOTIFICATION_MP3).ok()?;
        let _ = f.sync_all();
        drop(f);
        fs::rename(&tmp, &cached).ok()?;
    }
    Some(cached)
}

#[cfg(windows)]
fn sound_worker_loop(rx: mpsc::Receiver<()>) {
    use windows::Win32::Media::Multimedia::mciSendStringW;
    use windows::core::PCWSTR;

    fn send_mci(cmd: &str) -> u32 {
        let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { mciSendStringW(PCWSTR(wide.as_ptr()), None, None) }
    }

    let mut last_played: Option<Instant> = None;
    let mut cached_path: Option<PathBuf> = None;

    while rx.recv().is_ok() {
        while rx.try_recv().is_ok() {}
        if let Some(prev) = last_played
            && prev.elapsed() < MIN_REPLAY_GAP
        {
            continue;
        }
        if cached_path.as_ref().is_none_or(|p| !p.is_file()) {
            cached_path = resolve_sound_path();
        }
        let Some(path) = cached_path.as_ref() else {
            continue;
        };
        let path_str = path.to_string_lossy().replace('"', "");
        let _ = send_mci("close liebert_notif");
        let open_cmd = format!("open \"{path_str}\" type mpegvideo alias liebert_notif");
        if send_mci(&open_cmd) == 0 {
            let _ = send_mci("play liebert_notif from 0");
            last_played = Some(Instant::now());
        }
    }
    let _ = send_mci("close liebert_notif");
}

#[cfg(target_os = "linux")]
fn sound_worker_loop(rx: mpsc::Receiver<()>) {
    use std::process::{Child, Command, Stdio};

    const PLAYERS: &[(&str, &[&str])] = &[
        ("pw-play", &[]),
        ("paplay", &[]),
        ("mpg123", &["-q"]),
        ("ffplay", &["-nodisp", "-autoexit", "-loglevel", "quiet"]),
        ("mpv", &["--no-video", "--really-quiet"]),
        ("gst-play-1.0", &["--quiet"]),
    ];

    let mut last_played: Option<Instant> = None;
    let mut cached_path: Option<PathBuf> = None;
    let mut working_idx: Option<usize> = None;
    let mut active_child: Option<Child> = None;

    while rx.recv().is_ok() {
        while rx.try_recv().is_ok() {}
        if let Some(prev) = last_played
            && prev.elapsed() < MIN_REPLAY_GAP
        {
            continue;
        }
        if cached_path.as_ref().is_none_or(|p| !p.is_file()) {
            cached_path = resolve_sound_path();
        }
        let Some(path) = cached_path.as_ref() else {
            continue;
        };

        if let Some(mut old) = active_child.take() {
            let _ = old.kill();
            let _ = old.wait();
        }

        let start_idx = working_idx.unwrap_or(0);
        let order = (start_idx..PLAYERS.len()).chain(0..start_idx);
        let mut interrupted = false;

        for idx in order {
            let (bin, args) = PLAYERS[idx];
            let Ok(mut child) = Command::new(bin)
                .args(args)
                .arg(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            else {
                continue;
            };

            let launched = Instant::now();
            let mut failed_early = false;
            loop {
                if rx.try_recv().is_ok() {
                    while rx.try_recv().is_ok() {}
                    let _ = child.kill();
                    let _ = child.wait();
                    interrupted = true;
                    break;
                }
                match child.try_wait() {
                    Ok(Some(status)) => {
                        if !status.success() && launched.elapsed() < Duration::from_millis(450) {
                            failed_early = true;
                        } else {
                            working_idx = Some(idx);
                            last_played = Some(Instant::now());
                        }
                        break;
                    }
                    Ok(None) => {
                        if launched.elapsed() >= Duration::from_millis(450) {
                            working_idx = Some(idx);
                            last_played = Some(Instant::now());
                            active_child = Some(child);
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    Err(_) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        failed_early = true;
                        break;
                    }
                }
            }
            if interrupted {
                working_idx = Some(idx);
                break;
            }
            if !failed_early {
                break;
            }
            working_idx = None;
        }
    }

    if let Some(mut old) = active_child.take() {
        let _ = old.kill();
        let _ = old.wait();
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn sound_worker_loop(rx: mpsc::Receiver<()>) {
    while rx.recv().is_ok() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_notification_mp3_is_non_empty() {
        assert!(NOTIFICATION_MP3.len() > 10_000);
        // Either ID3 header or MPEG sync frame.
        assert!(
            NOTIFICATION_MP3.starts_with(b"ID3")
                || (NOTIFICATION_MP3[0] == 0xFF && (NOTIFICATION_MP3[1] & 0xE0) == 0xE0)
        );
    }
}
