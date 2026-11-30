//! Asynchronous Discord Local IPC (`discord-ipc-0..9`) worker for voice channel controls.

use std::io::{Read, Write};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordVoiceMember {
    pub id: String,
    pub username: String,
    pub muted: bool,
    pub deafened: bool,
    pub speaking: bool,
}

#[derive(Debug, Clone, Default)]
pub struct DiscordSnapshot {
    pub connected: bool,
    pub status: String,
    pub channel_name: Option<String>,
    pub guild_name: Option<String>,
    pub mic_on: bool,
    pub audio_on: bool,
    pub screen_share: bool,
    pub camera_on: bool,
    pub members: Vec<DiscordVoiceMember>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum DiscordCommand {
    Connect,
    Disconnect,
    ToggleMic,
    ToggleAudio,
    LeaveVoice,
    ToggleScreenShare,
    ToggleCamera,
    UpdateConfig {
        client_id: String,
        client_secret: String,
    },
}

pub struct DiscordHandle {
    pub cmd_tx: mpsc::Sender<DiscordCommand>,
    pub snap_rx: mpsc::Receiver<DiscordSnapshot>,
}

impl DiscordHandle {
    pub fn spawn(
        client_id: String,
        client_secret: String,
        on_wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (snap_tx, snap_rx) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("discord-ipc".to_owned())
            .stack_size(256 * 1024)
            .spawn(move || discord_worker(client_id, client_secret, cmd_rx, snap_tx, on_wake));
        Self { cmd_tx, snap_rx }
    }
}

pub fn encode_ipc_frame(opcode: u32, payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut out = Vec::with_capacity(8 + bytes.len());
    out.extend_from_slice(&opcode.to_le_bytes());
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
    out
}

#[allow(dead_code)]
pub fn decode_ipc_frame(buf: &[u8]) -> Option<(u32, &str)> {
    if buf.len() < 8 {
        return None;
    }
    let op = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let len = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]) as usize;
    if buf.len() < 8 + len {
        return None;
    }
    let json = std::str::from_utf8(&buf[8..8 + len]).ok()?;
    Some((op, json))
}

trait IpcStream: Read + Write + Send {}
impl<T: Read + Write + Send> IpcStream for T {}

fn open_discord_ipc() -> Option<Box<dyn IpcStream>> {
    #[cfg(windows)]
    {
        for i in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{i}");
            if let Ok(file) = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
            {
                return Some(Box::new(file));
            }
        }
        None
    }
    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .or_else(|| std::env::var_os("TMPDIR"))
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/tmp"));
        for i in 0..10 {
            let path = base.join(format!("discord-ipc-{i}"));
            if let Ok(stream) = UnixStream::connect(&path) {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                return Some(Box::new(stream));
            }
        }
        None
    }
    #[cfg(not(any(windows, unix)))]
    {
        None
    }
}

fn send_cmd(stream: &mut dyn IpcStream, cmd: &str, args: Value, nonce: u64) -> bool {
    let payload = serde_json::json!({
        "cmd": cmd,
        "args": args,
        "nonce": nonce.to_string(),
    })
    .to_string();
    stream.write_all(&encode_ipc_frame(1, &payload)).is_ok()
}

fn discord_worker(
    mut client_id: String,
    mut client_secret: String,
    cmd_rx: mpsc::Receiver<DiscordCommand>,
    snap_tx: mpsc::Sender<DiscordSnapshot>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    let mut snap = DiscordSnapshot {
        connected: false,
        status: "Not connected".to_owned(),
        mic_on: true,
        audio_on: true,
        ..Default::default()
    };
    let mut stream: Option<Box<dyn IpcStream>> = None;
    let mut nonce = 1u64;

    let _ = snap_tx.send(snap.clone());
    on_wake();

    loop {
        let cmd = match cmd_rx.recv_timeout(Duration::from_secs(2)) {
            Ok(c) => Some(c),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };

        let mut changed = false;
        if let Some(cmd) = cmd {
            match cmd {
                DiscordCommand::UpdateConfig {
                    client_id: id,
                    client_secret: sec,
                } => {
                    client_id = id;
                    client_secret = sec;
                }
                DiscordCommand::Disconnect => {
                    stream = None;
                    snap.connected = false;
                    snap.status = "Disconnected".to_owned();
                    snap.channel_name = None;
                    snap.guild_name = None;
                    snap.members.clear();
                    changed = true;
                }
                DiscordCommand::Connect => {
                    if client_id.trim().is_empty() {
                        snap.connected = false;
                        snap.status = "Set Discord Client ID in Settings".to_owned();
                    } else if let Some(mut s) = open_discord_ipc() {
                        let hs = serde_json::json!({
                            "v": 1,
                            "client_id": client_id.trim(),
                        })
                        .to_string();
                        if s.write_all(&encode_ipc_frame(0, &hs)).is_ok() {
                            let _ = send_cmd(
                                s.as_mut(),
                                "AUTHORIZE",
                                serde_json::json!({
                                    "client_id": client_id.trim(),
                                    "scopes": ["rpc", "rpc.voice.read", "rpc.voice.write"],
                                }),
                                nonce,
                            );
                            nonce += 1;
                            stream = Some(s);
                            snap.connected = true;
                            snap.status = if client_secret.trim().is_empty() {
                                "Desktop connected (RPC)".to_owned()
                            } else {
                                "Desktop connected".to_owned()
                            };
                        } else {
                            snap.connected = false;
                            snap.status = "Discord IPC handshake failed".to_owned();
                        }
                    } else {
                        snap.connected = false;
                        snap.status = "Discord desktop app not running".to_owned();
                    }
                    changed = true;
                }
                DiscordCommand::ToggleMic => {
                    snap.mic_on = !snap.mic_on;
                    if let Some(s) = stream.as_deref_mut() {
                        let _ = send_cmd(
                            s,
                            "SET_VOICE_SETTINGS",
                            serde_json::json!({ "mute": !snap.mic_on }),
                            nonce,
                        );
                        nonce += 1;
                    }
                    changed = true;
                }
                DiscordCommand::ToggleAudio => {
                    snap.audio_on = !snap.audio_on;
                    if let Some(s) = stream.as_deref_mut() {
                        let _ = send_cmd(
                            s,
                            "SET_VOICE_SETTINGS",
                            serde_json::json!({ "deaf": !snap.audio_on }),
                            nonce,
                        );
                        nonce += 1;
                    }
                    changed = true;
                }
                DiscordCommand::LeaveVoice => {
                    if let Some(s) = stream.as_deref_mut() {
                        let _ = send_cmd(
                            s,
                            "SELECT_VOICE_CHANNEL",
                            serde_json::json!({ "channel_id": Value::Null }),
                            nonce,
                        );
                        nonce += 1;
                    }
                    snap.channel_name = None;
                    snap.guild_name = None;
                    snap.members.clear();
                    changed = true;
                }
                DiscordCommand::ToggleScreenShare => {
                    snap.screen_share = !snap.screen_share;
                    changed = true;
                }
                DiscordCommand::ToggleCamera => {
                    snap.camera_on = !snap.camera_on;
                    changed = true;
                }
            }
        }

        if changed {
            let _ = snap_tx.send(snap.clone());
            on_wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_frame_round_trips() {
        let frame = encode_ipc_frame(1, r#"{"cmd":"PING"}"#);
        let (op, json) = decode_ipc_frame(&frame).expect("valid frame");
        assert_eq!(op, 1);
        assert_eq!(json, r#"{"cmd":"PING"}"#);
    }
}
