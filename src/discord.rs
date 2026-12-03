//! Asynchronous Discord Local IPC (`discord-ipc-0..9`) & OAuth2 PKCE worker for live voice controls.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;

pub const DISCORD_DEFAULT_REDIRECT_URI: &str = "http://127.0.0.1:17420/callback";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscordVoiceMember {
    pub id: String,
    pub username: String,
    pub muted: bool,
    pub deafened: bool,
    pub speaking: bool,
}

pub fn resolve_discord_oauth_credentials(client_id: &str, client_secret: &str) -> (String, String) {
    let id = client_id.trim();
    let id = if !id.is_empty() {
        id.to_owned()
    } else if let Ok(v) = std::env::var("LIEBERT_DISCORD_CLIENT_ID")
        && !v.trim().is_empty()
    {
        v.trim().to_owned()
    } else {
        option_env!("LIEBERT_DISCORD_CLIENT_ID")
            .unwrap_or("")
            .trim()
            .to_owned()
    };

    let sec = client_secret.trim();
    let sec = if !sec.is_empty() {
        sec.to_owned()
    } else if let Ok(v) = std::env::var("LIEBERT_DISCORD_CLIENT_SECRET")
        && !v.trim().is_empty()
    {
        v.trim().to_owned()
    } else {
        option_env!("LIEBERT_DISCORD_CLIENT_SECRET")
            .unwrap_or("")
            .trim()
            .to_owned()
    };

    (id, sec)
}

#[derive(Debug, Clone, Default)]
pub struct DiscordSnapshot {
    pub connected: bool,
    pub authenticated: bool,
    pub desktop_detected: bool,
    pub status: String,
    pub username: Option<String>,
    pub channel_name: Option<String>,
    pub guild_name: Option<String>,
    pub mic_on: bool,
    pub audio_on: bool,
    pub members: Vec<DiscordVoiceMember>,
    pub saved_access_token: Option<String>,
}

#[derive(Debug, Clone)]
pub enum DiscordCommand {
    Connect,
    Disconnect,
    LoginWithDiscord,
    Logout,
    ToggleMic,
    ToggleAudio,
    LeaveVoice,
    UpdateConfig {
        client_id: String,
        client_secret: String,
        redirect_uri: String,
        access_token: String,
        auto_link: bool,
    },
}

pub struct DiscordHandle {
    pub cmd_tx: mpsc::Sender<DiscordCommand>,
    pub snap_rx: mpsc::Receiver<DiscordSnapshot>,
}

struct DiscordWorkerInit {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    access_token: String,
    auto_link: bool,
}

type DiscordOAuthResult = Result<(String, Option<String>), String>;

impl DiscordHandle {
    pub fn spawn(
        client_id: String,
        client_secret: String,
        redirect_uri: String,
        access_token: String,
        auto_link: bool,
        on_wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (snap_tx, snap_rx) = mpsc::channel();
        let init = DiscordWorkerInit {
            client_id,
            client_secret,
            redirect_uri,
            access_token,
            auto_link,
        };
        let _ = std::thread::Builder::new()
            .name("discord-ipc".to_owned())
            .stack_size(256 * 1024)
            .spawn(move || discord_worker(init, cmd_rx, snap_tx, on_wake));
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

pub(crate) trait IpcStream: Read + Write + Send {
    fn has_pending_bytes(&mut self) -> bool;
}

#[cfg(windows)]
impl IpcStream for std::fs::File {
    fn has_pending_bytes(&mut self) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Pipes::PeekNamedPipe;
        let handle = HANDLE(self.as_raw_handle());
        let mut avail = 0u32;
        if unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut avail), None) }.is_ok() {
            avail > 0
        } else {
            false
        }
    }
}

#[cfg(unix)]
impl IpcStream for std::os::unix::net::UnixStream {
    fn has_pending_bytes(&mut self) -> bool {
        use std::os::unix::io::AsRawFd;
        let mut peek = 0u8;
        let n = unsafe {
            libc::recv(
                self.as_raw_fd(),
                (&mut peek as *mut u8).cast::<libc::c_void>(),
                1,
                libc::MSG_PEEK | libc::MSG_DONTWAIT,
            )
        };
        // `n > 0`: unread frame bytes waiting; `n == 0`: peer closed (let read_exact return Closed).
        n >= 0
    }
}

#[cfg(unix)]
fn unix_ipc_candidates() -> Vec<std::path::PathBuf> {
    let mut bases: Vec<std::path::PathBuf> = Vec::new();
    let uid = unsafe { libc::geteuid() };
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(format!("/run/user/{uid}")));
    bases.push(runtime.clone());
    bases.push(runtime.join("app/com.discordapp.Discord"));
    bases.push(runtime.join("app/com.discordapp.DiscordCanary"));
    bases.push(runtime.join("app/com.discordapp.DiscordPTB"));
    bases.push(runtime.join("app/dev.vencord.Vesktop"));
    bases.push(runtime.join("snap.discord"));
    if let Some(tmp) = std::env::var_os("TMPDIR") {
        bases.push(std::path::PathBuf::from(tmp));
    }
    bases.push(std::path::PathBuf::from("/tmp"));

    let mut out = Vec::new();
    for base in bases {
        for i in 0..10 {
            out.push(base.join(format!("discord-ipc-{i}")));
        }
    }
    out
}

pub fn is_discord_desktop_running() -> bool {
    #[cfg(windows)]
    {
        (0..10).any(|i| std::path::Path::new(&format!(r"\\.\pipe\discord-ipc-{i}")).exists())
    }
    #[cfg(unix)]
    {
        unix_ipc_candidates().into_iter().any(|p| p.exists())
    }
    #[cfg(not(any(windows, unix)))]
    {
        false
    }
}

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
        for path in unix_ipc_candidates() {
            if let Ok(stream) = UnixStream::connect(&path) {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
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

#[derive(Debug, PartialEq, Eq)]
enum ReadFrameStatus {
    Frame(u32, String),
    NoneAvailable,
    Closed,
}

fn try_read_ipc_frame(stream: &mut dyn IpcStream) -> ReadFrameStatus {
    if !stream.has_pending_bytes() {
        return ReadFrameStatus::NoneAvailable;
    }
    let mut hdr = [0u8; 8];
    if stream.read_exact(&mut hdr).is_err() {
        return ReadFrameStatus::Closed;
    }
    let op = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
    if len > 2 * 1024 * 1024 {
        return ReadFrameStatus::Closed;
    }
    let mut payload = vec![0u8; len];
    if len > 0 && stream.read_exact(&mut payload).is_err() {
        return ReadFrameStatus::Closed;
    }
    match String::from_utf8(payload) {
        Ok(text) => ReadFrameStatus::Frame(op, text),
        Err(_) => ReadFrameStatus::NoneAvailable,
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

fn send_subscribe(stream: &mut dyn IpcStream, evt: &str, args: Value, nonce: u64) -> bool {
    let payload = serde_json::json!({
        "cmd": "SUBSCRIBE",
        "evt": evt,
        "args": args,
        "nonce": nonce.to_string(),
    })
    .to_string();
    stream.write_all(&encode_ipc_frame(1, &payload)).is_ok()
}

fn send_subscribe_voice_events(
    stream: &mut dyn IpcStream,
    nonce: &mut u64,
    channel_id: Option<&str>,
) {
    let empty = serde_json::json!({});
    let _ = send_subscribe(stream, "VOICE_CHANNEL_SELECT", empty.clone(), *nonce);
    *nonce += 1;
    let _ = send_subscribe(stream, "VOICE_SETTINGS_UPDATE", empty, *nonce);
    *nonce += 1;
    if let Some(cid) = channel_id {
        let ch_args = serde_json::json!({ "channel_id": cid });
        for evt in [
            "VOICE_STATE_CREATE",
            "VOICE_STATE_UPDATE",
            "VOICE_STATE_DELETE",
            "SPEAKING_START",
            "SPEAKING_STOP",
        ] {
            let _ = send_subscribe(stream, evt, ch_args.clone(), *nonce);
            *nonce += 1;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_rpc_message(
    op: u32,
    json_str: &str,
    snap: &mut DiscordSnapshot,
    client_id: &str,
    client_secret: &str,
    access_token: &mut String,
    stream: &mut dyn IpcStream,
    nonce: &mut u64,
    active_channel_id: &mut Option<String>,
) -> bool {
    if op == 3 {
        // Ping -> Pong
        let _ = stream.write_all(&encode_ipc_frame(4, json_str));
        return false;
    }
    if op == 2 {
        snap.connected = false;
        snap.authenticated = false;
        snap.status = "Discord closed IPC connection".to_owned();
        return true;
    }
    let Ok(val) = serde_json::from_str::<Value>(json_str) else {
        return false;
    };
    let cmd = val.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
    let evt = val.get("evt").and_then(|v| v.as_str()).unwrap_or("");
    let data = val.get("data").unwrap_or(&Value::Null);

    if evt == "ERROR" {
        let msg = data
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("Discord RPC error");
        let code = data.get("code").and_then(|v| v.as_i64()).unwrap_or(0);
        // If stored token expired/rejected/lacks RPC scope (4006/4009), fall back to desktop AUTHORIZE.
        let lower_msg = msg.to_ascii_lowercase();
        if (code == 4009
            || code == 4006
            || lower_msg.contains("token")
            || lower_msg.contains("scope"))
            && !access_token.is_empty()
        {
            access_token.clear();
            snap.saved_access_token = Some(String::new());
            snap.authenticated = false;
            snap.status = "Token expired — requesting Discord authorization...".to_owned();
            let _ = send_cmd(
                stream,
                "AUTHORIZE",
                serde_json::json!({
                    "client_id": client_id.trim(),
                    "scopes": ["identify", "rpc", "rpc.voice.read", "rpc.voice.write"],
                }),
                *nonce,
            );
            *nonce += 1;
            return true;
        }
        snap.status = format!("Discord: {msg}");
        return true;
    }

    match (cmd, evt) {
        ("DISPATCH", "READY") => {
            if let Some(u) = data
                .pointer("/user/global_name")
                .or_else(|| data.pointer("/user/username"))
                .and_then(|v| v.as_str())
            {
                snap.username = Some(u.to_owned());
            }
            if !access_token.trim().is_empty() {
                snap.status = "Authenticating with Discord...".to_owned();
                let _ = send_cmd(
                    stream,
                    "AUTHENTICATE",
                    serde_json::json!({ "access_token": access_token.trim() }),
                    *nonce,
                );
                *nonce += 1;
            } else {
                snap.status = "Authorizing in Discord desktop...".to_owned();
                let _ = send_cmd(
                    stream,
                    "AUTHORIZE",
                    serde_json::json!({
                        "client_id": client_id.trim(),
                        "scopes": ["identify", "rpc", "rpc.voice.read", "rpc.voice.write"],
                    }),
                    *nonce,
                );
                *nonce += 1;
            }
            true
        }
        ("AUTHORIZE", _) => {
            if let Some(code) = data.get("code").and_then(|v| v.as_str()) {
                match exchange_code_for_token(client_id, client_secret, code, None, None) {
                    Ok(tok) => {
                        *access_token = tok.clone();
                        snap.saved_access_token = Some(tok.clone());
                        snap.status = "Authenticating RPC session...".to_owned();
                        let _ = send_cmd(
                            stream,
                            "AUTHENTICATE",
                            serde_json::json!({ "access_token": tok }),
                            *nonce,
                        );
                        *nonce += 1;
                    }
                    Err(err) => {
                        snap.status = err;
                    }
                }
                true
            } else {
                false
            }
        }
        ("AUTHENTICATE", _) => {
            snap.authenticated = true;
            if let Some(u) = data
                .pointer("/user/global_name")
                .or_else(|| data.pointer("/user/username"))
                .and_then(|v| v.as_str())
            {
                snap.username = Some(u.to_owned());
            }
            snap.status = snap
                .username
                .as_ref()
                .map_or_else(|| "Linked".to_owned(), |u| format!("Linked · @{u}"));
            let _ = send_cmd(
                stream,
                "GET_SELECTED_VOICE_CHANNEL",
                serde_json::json!({}),
                *nonce,
            );
            *nonce += 1;
            let _ = send_cmd(stream, "GET_VOICE_SETTINGS", serde_json::json!({}), *nonce);
            *nonce += 1;
            send_subscribe_voice_events(stream, nonce, None);
            true
        }
        ("GET_SELECTED_VOICE_CHANNEL", _) => {
            update_channel_from_payload(data, snap, active_channel_id);
            if let Some(cid) = active_channel_id.clone() {
                send_subscribe_voice_events(stream, nonce, Some(&cid));
            }
            true
        }
        ("DISPATCH", "VOICE_CHANNEL_SELECT") => {
            let cid = data
                .get("channel_id")
                .and_then(|v| v.as_str())
                .map(str::to_owned);
            if cid.is_none() {
                *active_channel_id = None;
                snap.channel_name = None;
                snap.guild_name = None;
                snap.members.clear();
            } else {
                *active_channel_id = cid.clone();
                let _ = send_cmd(
                    stream,
                    "GET_SELECTED_VOICE_CHANNEL",
                    serde_json::json!({}),
                    *nonce,
                );
                *nonce += 1;
                if let Some(c) = cid.as_deref() {
                    send_subscribe_voice_events(stream, nonce, Some(c));
                }
            }
            true
        }
        ("GET_VOICE_SETTINGS", _)
        | ("SET_VOICE_SETTINGS", _)
        | ("DISPATCH", "VOICE_SETTINGS_UPDATE") => {
            let mute = data
                .get("mute")
                .and_then(|v| v.as_bool())
                .unwrap_or(!snap.mic_on);
            let deaf = data
                .get("deaf")
                .and_then(|v| v.as_bool())
                .unwrap_or(!snap.audio_on);
            snap.mic_on = !mute;
            snap.audio_on = !deaf;
            true
        }
        ("DISPATCH", "VOICE_STATE_CREATE") | ("DISPATCH", "VOICE_STATE_UPDATE") => {
            if let Some(member) = parse_voice_member(data) {
                if let Some(existing) = snap.members.iter_mut().find(|m| m.id == member.id) {
                    let speaking = existing.speaking;
                    *existing = member;
                    existing.speaking = speaking;
                } else {
                    snap.members.push(member);
                }
                true
            } else {
                false
            }
        }
        ("DISPATCH", "VOICE_STATE_DELETE") => {
            if let Some(uid) = data.pointer("/user/id").and_then(|v| v.as_str()) {
                snap.members.retain(|m| m.id != uid);
                true
            } else {
                false
            }
        }
        ("DISPATCH", "SPEAKING_START") => {
            if let Some(uid) = data.get("user_id").and_then(|v| v.as_str()) {
                for m in &mut snap.members {
                    if m.id == uid {
                        m.speaking = true;
                    }
                }
                true
            } else {
                false
            }
        }
        ("DISPATCH", "SPEAKING_STOP") => {
            if let Some(uid) = data.get("user_id").and_then(|v| v.as_str()) {
                for m in &mut snap.members {
                    if m.id == uid {
                        m.speaking = false;
                    }
                }
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

fn parse_voice_member(state_val: &Value) -> Option<DiscordVoiceMember> {
    let uid = state_val
        .pointer("/user/id")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    if uid.is_empty() {
        return None;
    }
    let nick = state_val
        .get("nick")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            state_val
                .pointer("/user/global_name")
                .and_then(|v| v.as_str())
        })
        .or_else(|| state_val.pointer("/user/username").and_then(|v| v.as_str()))
        .unwrap_or("Member")
        .to_owned();
    let muted = state_val
        .pointer("/voice_state/mute")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || state_val
            .pointer("/voice_state/self_mute")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    let deafened = state_val
        .pointer("/voice_state/deaf")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || state_val
            .pointer("/voice_state/self_deaf")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
    Some(DiscordVoiceMember {
        id: uid.to_owned(),
        username: nick,
        muted,
        deafened,
        speaking: false,
    })
}

fn update_channel_from_payload(
    data: &Value,
    snap: &mut DiscordSnapshot,
    active_channel_id: &mut Option<String>,
) {
    if data.is_null() {
        *active_channel_id = None;
        snap.channel_name = None;
        snap.guild_name = None;
        snap.members.clear();
        return;
    }
    let cid = data.get("id").and_then(|v| v.as_str()).map(str::to_owned);
    let name = data.get("name").and_then(|v| v.as_str()).map(str::to_owned);
    let guild = data
        .get("guild_id")
        .and_then(|v| v.as_str())
        .map(|g| format!("Server {g}"));
    *active_channel_id = cid;
    snap.channel_name = name;
    snap.guild_name = guild;
    snap.members.clear();
    if let Some(arr) = data.get("voice_states").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(member) = parse_voice_member(item) {
                snap.members.push(member);
            }
        }
    }
}

pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn base64url_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((b1 & 0x0F) << 2) | (b2 >> 6)] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[b2 & 0x3F] as char);
        }
    }
    out
}

/// FIPS 180-4 SHA-256 implementation for PKCE S256 without external dependencies.
pub(crate) fn sha256_bytes(msg: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut padded = msg.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&((msg.len() as u64) * 8).to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        let next = [a, b, c, d, e, f, g, hh];
        for (slot, delta) in h.iter_mut().zip(next) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub(crate) fn generate_pkce_pair() -> (String, String) {
    let now_ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1);
    let pid = u128::from(std::process::id());
    let seed_bytes = [
        now_ns.to_le_bytes(),
        now_ns.rotate_left(37).wrapping_add(pid).to_le_bytes(),
    ]
    .concat();
    let digest = sha256_bytes(&seed_bytes);
    let verifier = base64url_encode(&digest);
    let challenge = base64url_encode(&sha256_bytes(verifier.as_bytes()));
    (verifier, challenge)
}

/// Validates and parses a loopback HTTP OAuth redirect URI into `(host, port, canonical_uri)`.
pub(crate) fn parse_loopback_redirect_uri(
    raw: &str,
    default_uri: &str,
) -> Result<(String, u16, String), String> {
    let trimmed = if raw.trim().is_empty() {
        default_uri
    } else {
        raw.trim()
    };
    let rest = trimmed.strip_prefix("http://").ok_or_else(|| {
        "Redirect URI must start with http:// (e.g. http://127.0.0.1:17420/callback)".to_owned()
    })?;
    let (authority, _path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    let (host, port_str) = if let Some(after_v6) = authority.strip_prefix('[') {
        let end = after_v6
            .find(']')
            .ok_or_else(|| "Invalid IPv6 host in Redirect URI".to_owned())?;
        let host = &after_v6[..end];
        let port_part = after_v6[end + 1..]
            .strip_prefix(':')
            .ok_or_else(|| "Redirect URI must include a port (e.g. :17420)".to_owned())?;
        (host, port_part)
    } else {
        authority.rsplit_once(':').ok_or_else(|| {
            "Redirect URI must include a port (e.g. http://127.0.0.1:17420/callback)".to_owned()
        })?
    };
    if !matches!(
        host.to_ascii_lowercase().as_str(),
        "127.0.0.1" | "localhost" | "::1"
    ) {
        return Err("Redirect URI host must be 127.0.0.1 or localhost".to_owned());
    }
    let port: u16 =
        port_str.parse().ok().filter(|&p| p > 0).ok_or_else(|| {
            "Redirect URI port must be a valid number between 1 and 65535".to_owned()
        })?;
    Ok((host.to_ascii_lowercase(), port, trimmed.to_owned()))
}

pub(crate) fn bind_loopback_listeners(
    host: &str,
    port: u16,
) -> Result<(Vec<TcpListener>, u16), String> {
    let v4 = TcpListener::bind(("127.0.0.1", port)).map_err(|e| {
        if port == 0 {
            format!("OAuth bind failed: {e}")
        } else {
            format!("Port {port} is busy ({e}) — wait a moment or change Redirect URI")
        }
    })?;
    let bound_port = v4
        .local_addr()
        .map_err(|e| format!("OAuth addr: {e}"))?
        .port();
    let _ = v4.set_nonblocking(true);
    let mut listeners = vec![v4];
    if host == "localhost"
        && let Ok(v6) = TcpListener::bind(("::1", bound_port))
    {
        let _ = v6.set_nonblocking(true);
        listeners.push(v6);
    }
    Ok((listeners, bound_port))
}

pub(crate) fn wait_for_oauth_callback(
    listeners: &[TcpListener],
    service_label: &str,
    timeout: Duration,
) -> Result<String, String> {
    let deadline = Instant::now() + timeout;
    loop {
        for listener in listeners {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let req_target = req
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/");
                    let qs = req_target.split('?').nth(1).unwrap_or("");
                    let find_param = |key: &str| {
                        qs.split('&').find_map(|kv| {
                            kv.split_once('=')
                                .filter(|(k, _)| *k == key)
                                .map(|(_, v)| url_decode(v))
                        })
                    };
                    if let Some(code) = find_param("code").filter(|c| !c.is_empty()) {
                        let html = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<html><body style=\"font-family:sans-serif;background:#101014;color:#f5f5f8;padding:32px\"><h3>{service_label} connected!</h3><p>You can close this browser tab and return to Liebert Dynamic Island.</p></body></html>"
                        );
                        let _ = stream.write_all(html.as_bytes());
                        return Ok(code);
                    }
                    if let Some(err) = find_param("error") {
                        let desc = find_param("error_description").unwrap_or_else(|| err.clone());
                        let html = format!(
                            "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<html><body style=\"font-family:sans-serif;background:#101014;color:#f5f5f8;padding:32px\"><h3>{service_label} authorization error</h3><p>{desc}</p></body></html>"
                        );
                        let _ = stream.write_all(html.as_bytes());
                        return Err(format!("{service_label}: {desc}"));
                    }
                    // Ignore browser `/favicon.ico` or preconnect requests and keep waiting.
                    let _ =
                        stream.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n");
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(format!("{service_label} OAuth callback error: {e}")),
            }
        }
        if Instant::now() >= deadline {
            return Err(format!("{service_label} login timed out — try again"));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

pub(crate) fn extract_oauth_error(body: &str, status: u16, fallback: &str) -> String {
    if let Ok(json) = serde_json::from_str::<Value>(body)
        && let Some(msg) = json
            .get("error_description")
            .or_else(|| json.get("message"))
            .or_else(|| json.get("error"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
    {
        return msg.to_owned();
    }
    if status >= 400 {
        format!("{fallback} (HTTP {status})")
    } else {
        fallback.to_owned()
    }
}

fn exchange_code_for_token(
    client_id: &str,
    client_secret: &str,
    code: &str,
    redirect_uri: Option<&str>,
    code_verifier: Option<&str>,
) -> Result<String, String> {
    let mut form = format!(
        "client_id={}&grant_type=authorization_code&code={}",
        url_encode(client_id.trim()),
        url_encode(code),
    );
    if !client_secret.trim().is_empty() {
        form.push_str("&client_secret=");
        form.push_str(&url_encode(client_secret.trim()));
    }
    if let Some(redir) = redirect_uri {
        form.push_str("&redirect_uri=");
        form.push_str(&url_encode(redir));
    }
    if let Some(ver) = code_verifier {
        form.push_str("&code_verifier=");
        form.push_str(&url_encode(ver));
    }
    let mut resp = crate::net::http_agent()
        .post("https://discord.com/api/v10/oauth2/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .config()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .send(form.as_str())
        .map_err(|e| format!("Discord OAuth token error: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    crate::platform::light::trim_heap();
    let json: Value = serde_json::from_str(&body)
        .map_err(|_| extract_oauth_error(&body, status, "Invalid Discord token JSON"))?;
    json.get("access_token")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .ok_or_else(|| {
            extract_oauth_error(
                &body,
                status,
                "Discord OAuth failed (check Client ID/Secret/Redirect URI)",
            )
        })
}

fn fetch_discord_username(access_token: &str) -> Option<String> {
    let mut resp = crate::net::http_agent()
        .get("https://discord.com/api/v10/users/@me")
        .header("Authorization", &format!("Bearer {access_token}"))
        .config()
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .call()
        .ok()?;
    let body = resp.body_mut().read_to_string().ok()?;
    crate::platform::light::trim_heap();
    let json: Value = serde_json::from_str(&body).ok()?;
    json.get("global_name")
        .or_else(|| json.get("username"))
        .and_then(|v| v.as_str())
        .map(str::to_owned)
}

pub fn run_discord_oauth_browser(
    client_id: &str,
    client_secret: &str,
    custom_redirect_uri: &str,
) -> Result<(String, Option<String>), String> {
    if client_id.trim().is_empty() {
        return Err("Enter Discord Client ID first".to_owned());
    }
    let (host, port, redirect_uri) =
        parse_loopback_redirect_uri(custom_redirect_uri, DISCORD_DEFAULT_REDIRECT_URI)?;
    let (listeners, _) = bind_loopback_listeners(&host, port)?;
    let (verifier, challenge) = generate_pkce_pair();
    let auth_url = format!(
        "https://discord.com/oauth2/authorize?client_id={}&redirect_uri={}&response_type=code&scope=identify&code_challenge={}&code_challenge_method=S256&prompt=consent",
        url_encode(client_id.trim()),
        url_encode(&redirect_uri),
        url_encode(&challenge),
    );
    crate::updater::open_release_url(&auth_url);

    let code = wait_for_oauth_callback(&listeners, "Discord", Duration::from_secs(120))?;
    drop(listeners);
    let tok = exchange_code_for_token(
        client_id,
        client_secret,
        &code,
        Some(&redirect_uri),
        Some(&verifier),
    )?;
    let user = fetch_discord_username(&tok);
    Ok((tok, user))
}

fn try_connect_ipc(
    client_id: &str,
    snap: &mut DiscordSnapshot,
    stream: &mut Option<Box<dyn IpcStream>>,
    active_channel_id: &mut Option<String>,
) -> bool {
    if client_id.trim().is_empty() {
        snap.connected = false;
        snap.authenticated = false;
        snap.status = "Set Discord Client ID first".to_owned();
        return false;
    }
    if let Some(mut s) = open_discord_ipc() {
        let hs = serde_json::json!({
            "v": 1,
            "client_id": client_id.trim(),
        })
        .to_string();
        if s.write_all(&encode_ipc_frame(0, &hs)).is_ok() {
            *stream = Some(s);
            *active_channel_id = None;
            snap.connected = true;
            snap.desktop_detected = true;
            snap.status = "Handshaking with Discord...".to_owned();
            return true;
        }
        snap.connected = false;
        snap.authenticated = false;
        snap.status = "Discord IPC handshake failed".to_owned();
    } else {
        snap.connected = false;
        snap.authenticated = false;
        snap.desktop_detected = false;
        snap.status = "Discord desktop app not running".to_owned();
    }
    false
}

fn discord_worker(
    init: DiscordWorkerInit,
    cmd_rx: mpsc::Receiver<DiscordCommand>,
    snap_tx: mpsc::Sender<DiscordSnapshot>,
    on_wake: Arc<dyn Fn() + Send + Sync>,
) {
    let DiscordWorkerInit {
        mut client_id,
        mut client_secret,
        mut redirect_uri,
        mut access_token,
        mut auto_link,
    } = init;
    let mut snap = DiscordSnapshot {
        connected: false,
        authenticated: !access_token.trim().is_empty(),
        desktop_detected: is_discord_desktop_running(),
        status: if client_id.trim().is_empty() {
            "Configure Discord Client ID".to_owned()
        } else {
            "Ready to link".to_owned()
        },
        mic_on: true,
        audio_on: true,
        ..Default::default()
    };
    let mut stream: Option<Box<dyn IpcStream>> = None;
    let mut nonce = 1u64;
    let mut active_channel_id: Option<String> = None;
    let mut last_auto_attempt = Instant::now() - Duration::from_secs(10);
    let mut manual_disconnect = false;
    let mut oauth_rx: Option<mpsc::Receiver<DiscordOAuthResult>> = None;

    if auto_link && !client_id.trim().is_empty() && is_discord_desktop_running() {
        try_connect_ipc(&client_id, &mut snap, &mut stream, &mut active_channel_id);
        last_auto_attempt = Instant::now();
    }

    let _ = snap_tx.send(snap.clone());
    on_wake();

    loop {
        let poll_timeout = if stream.is_some() {
            Duration::from_millis(60)
        } else {
            Duration::from_millis(1200)
        };
        let cmd = match cmd_rx.recv_timeout(poll_timeout) {
            Ok(c) => Some(c),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };

        let mut changed = false;
        let desktop_now = is_discord_desktop_running();
        if desktop_now != snap.desktop_detected {
            snap.desktop_detected = desktop_now;
            changed = true;
        }

        if let Some(cmd) = cmd {
            match cmd {
                DiscordCommand::UpdateConfig {
                    client_id: id,
                    client_secret: sec,
                    redirect_uri: redir,
                    access_token: tok,
                    auto_link: auto,
                } => {
                    client_id = id;
                    client_secret = sec;
                    redirect_uri = redir;
                    access_token = tok;
                    auto_link = auto;
                    manual_disconnect = false;
                }
                DiscordCommand::Disconnect => {
                    manual_disconnect = true;
                    stream = None;
                    active_channel_id = None;
                    snap.connected = false;
                    snap.authenticated = false;
                    snap.status = "Disconnected".to_owned();
                    snap.channel_name = None;
                    snap.guild_name = None;
                    snap.members.clear();
                    changed = true;
                }
                DiscordCommand::Logout => {
                    manual_disconnect = true;
                    stream = None;
                    active_channel_id = None;
                    access_token.clear();
                    snap.saved_access_token = Some(String::new());
                    snap.username = None;
                    snap.connected = false;
                    snap.authenticated = false;
                    snap.channel_name = None;
                    snap.guild_name = None;
                    snap.members.clear();
                    snap.status = "Logged out".to_owned();
                    changed = true;
                }
                DiscordCommand::Connect => {
                    manual_disconnect = false;
                    try_connect_ipc(&client_id, &mut snap, &mut stream, &mut active_channel_id);
                    last_auto_attempt = Instant::now();
                    changed = true;
                }
                DiscordCommand::LoginWithDiscord => {
                    if oauth_rx.is_none() {
                        manual_disconnect = false;
                        snap.status = "Waiting for Discord browser login...".to_owned();
                        changed = true;
                        let (tx, rx) = mpsc::channel();
                        oauth_rx = Some(rx);
                        let (id, sec) =
                            resolve_discord_oauth_credentials(&client_id, &client_secret);
                        let redir = redirect_uri.clone();
                        let wake = on_wake.clone();
                        let _ = std::thread::Builder::new()
                            .name("discord-oauth-overlay".to_owned())
                            .stack_size(256 * 1024)
                            .spawn(move || {
                                let res = run_discord_oauth_browser(&id, &sec, &redir);
                                let _ = tx.send(res);
                                wake();
                            });
                    }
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
                    active_channel_id = None;
                    snap.channel_name = None;
                    snap.guild_name = None;
                    snap.members.clear();
                    changed = true;
                }
            }
        }

        if let Some(mut s) = stream.take() {
            let mut keep_stream = true;
            for _ in 0..16 {
                match try_read_ipc_frame(s.as_mut()) {
                    ReadFrameStatus::Frame(op, json_str) => {
                        changed |= apply_rpc_message(
                            op,
                            &json_str,
                            &mut snap,
                            &client_id,
                            &client_secret,
                            &mut access_token,
                            s.as_mut(),
                            &mut nonce,
                            &mut active_channel_id,
                        );
                    }
                    ReadFrameStatus::NoneAvailable => break,
                    ReadFrameStatus::Closed => {
                        keep_stream = false;
                        snap.connected = false;
                        snap.authenticated = false;
                        snap.channel_name = None;
                        snap.guild_name = None;
                        snap.members.clear();
                        snap.status = "Discord disconnected".to_owned();
                        changed = true;
                        break;
                    }
                }
            }
            if keep_stream {
                stream = Some(s);
            }
        } else if auto_link
            && !manual_disconnect
            && !client_id.trim().is_empty()
            && desktop_now
            && last_auto_attempt.elapsed() >= Duration::from_secs(4)
        {
            last_auto_attempt = Instant::now();
            try_connect_ipc(&client_id, &mut snap, &mut stream, &mut active_channel_id);
            changed = true;
        }

        if let Some(rx) = &oauth_rx
            && let Ok(res) = rx.try_recv()
        {
            oauth_rx = None;
            match res {
                Ok((tok, user)) => {
                    access_token = tok.clone();
                    snap.saved_access_token = Some(tok);
                    snap.username = user;
                    snap.authenticated = true;
                    try_connect_ipc(&client_id, &mut snap, &mut stream, &mut active_channel_id);
                    if !snap.connected {
                        snap.status = snap.username.as_ref().map_or_else(
                            || "Logged in (open Discord desktop)".to_owned(),
                            |u| format!("Logged in @{u} (open Discord)"),
                        );
                    }
                }
                Err(err) => {
                    snap.status = err;
                }
            }
            changed = true;
        }

        if changed {
            let _ = snap_tx.send(snap.clone());
            on_wake();
            snap.saved_access_token = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MemStream {
        written: Vec<u8>,
    }

    impl Read for MemStream {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            Ok(0)
        }
    }

    impl Write for MemStream {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl IpcStream for MemStream {
        fn has_pending_bytes(&mut self) -> bool {
            false
        }
    }

    #[test]
    fn ipc_frame_round_trips() {
        let frame = encode_ipc_frame(1, r#"{"cmd":"PING"}"#);
        let (op, json) = decode_ipc_frame(&frame).expect("valid frame");
        assert_eq!(op, 1);
        assert_eq!(json, r#"{"cmd":"PING"}"#);
    }

    #[test]
    fn sha256_matches_nist_abc_vector() {
        let digest = sha256_bytes(b"abc");
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn handles_ready_auth_voice_channel_and_speaking_events() {
        let mut snap = DiscordSnapshot {
            connected: true,
            mic_on: true,
            audio_on: true,
            ..Default::default()
        };
        let mut token = "tok_123".to_owned();
        let mut mem = MemStream {
            written: Vec::new(),
        };
        let mut nonce = 1u64;
        let mut ch = None;

        // READY sends AUTHENTICATE using saved token.
        let ready = r#"{"cmd":"DISPATCH","evt":"READY","data":{"user":{"username":"zahwan"}}}"#;
        assert!(apply_rpc_message(
            1, ready, &mut snap, "123456", "", &mut token, &mut mem, &mut nonce, &mut ch
        ));
        assert_eq!(snap.username.as_deref(), Some("zahwan"));
        assert!(String::from_utf8_lossy(&mem.written).contains("AUTHENTICATE"));

        mem.written.clear();
        let auth = r#"{"cmd":"AUTHENTICATE","data":{"user":{"global_name":"Zahwan"}}}"#;
        assert!(apply_rpc_message(
            1, auth, &mut snap, "123456", "", &mut token, &mut mem, &mut nonce, &mut ch
        ));
        assert!(snap.authenticated);
        let sent = String::from_utf8_lossy(&mem.written);
        assert!(sent.contains("GET_SELECTED_VOICE_CHANNEL"));
        assert!(sent.contains("VOICE_CHANNEL_SELECT"));

        let vc = r#"{"cmd":"GET_SELECTED_VOICE_CHANNEL","data":{"id":"c1","name":"General","guild_id":"g1","voice_states":[{"nick":"Alice","user":{"id":"u1","username":"alice"},"voice_state":{"mute":false,"self_mute":false,"deaf":false,"self_deaf":false}}]}}"#;
        assert!(apply_rpc_message(
            1, vc, &mut snap, "123456", "", &mut token, &mut mem, &mut nonce, &mut ch
        ));
        assert_eq!(snap.channel_name.as_deref(), Some("General"));
        assert_eq!(snap.members.len(), 1);
        assert_eq!(snap.members[0].username, "Alice");

        let speak = r#"{"cmd":"DISPATCH","evt":"SPEAKING_START","data":{"user_id":"u1"}}"#;
        assert!(apply_rpc_message(
            1, speak, &mut snap, "123456", "", &mut token, &mut mem, &mut nonce, &mut ch
        ));
        assert!(snap.members[0].speaking);
    }

    #[test]
    fn parse_loopback_redirect_uri_validates_host_and_port() {
        let (h, p, u) =
            parse_loopback_redirect_uri("", DISCORD_DEFAULT_REDIRECT_URI).expect("default ok");
        assert_eq!(h, "127.0.0.1");
        assert_eq!(p, 17420);
        assert_eq!(u, DISCORD_DEFAULT_REDIRECT_URI);

        let (lh, lp, lu) =
            parse_loopback_redirect_uri("http://localhost:8080/auth", "").expect("localhost ok");
        assert_eq!(lh, "localhost");
        assert_eq!(lp, 8080);
        assert_eq!(lu, "http://localhost:8080/auth");

        assert!(parse_loopback_redirect_uri("https://127.0.0.1:17420/callback", "").is_err());
        assert!(parse_loopback_redirect_uri("http://example.com:17420/callback", "").is_err());
        assert!(parse_loopback_redirect_uri("http://127.0.0.1/callback", "").is_err());
    }
}
