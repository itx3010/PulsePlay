use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_DISCORD_CLIENT_ID: &str = "1314665249061634139";
pub const MAX_DISCORD_CLIENT_ID_LEN: usize = 22;
const MIN_DISCORD_CLIENT_ID_LEN: usize = 17;
const MAX_PRESENCE_FIELD_LEN: usize = 512;
const MAX_DISCORD_TEXT_LEN: usize = 128;
const MAX_DISCORD_IMAGE_LEN: usize = 256;
const MAX_IPC_FRAME_BYTES: usize = 64 * 1024;
const RECONNECT_BACKOFF: Duration = Duration::from_secs(15);

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PresenceUpdate {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub position_ms: u64,
    #[serde(default)]
    pub playing: bool,
}

pub fn is_valid_discord_client_id(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    let len = trimmed.len();
    (MIN_DISCORD_CLIENT_ID_LEN..=MAX_DISCORD_CLIENT_ID_LEN).contains(&len)
        && trimmed.bytes().all(|b| b.is_ascii_digit())
}

pub fn resolve_discord_client_id(raw: &str) -> &str {
    let trimmed = raw.trim();
    if !trimmed.is_empty() && is_valid_discord_client_id(trimmed) {
        trimmed
    } else {
        DEFAULT_DISCORD_CLIENT_ID
    }
}

pub fn validate_presence_update(update: &PresenceUpdate) -> Result<(), String> {
    if update.title.len() > MAX_PRESENCE_FIELD_LEN
        || update.artist.len() > MAX_PRESENCE_FIELD_LEN
        || update.album.len() > MAX_PRESENCE_FIELD_LEN
        || update.image.len() > MAX_PRESENCE_FIELD_LEN
    {
        return Err("Presence field exceeds maximum allowed length.".to_string());
    }
    Ok(())
}

fn truncate_discord_text(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect();
    if cleaned.chars().count() == 1 {
        format!("{cleaned} ")
    } else {
        cleaned
    }
}

fn sanitize_discord_image_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if !trimmed.starts_with("https://")
        || trimmed.len() > MAX_DISCORD_IMAGE_LEN
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return None;
    }
    Some(trimmed.to_string())
}

pub fn encode_ipc_frame(opcode: u32, payload: &Value) -> Result<Vec<u8>, String> {
    let json_bytes = serde_json::to_vec(payload)
        .map_err(|e| format!("Failed serializing Discord IPC payload: {e}"))?;
    if json_bytes.len() > MAX_IPC_FRAME_BYTES {
        return Err("Discord IPC payload exceeds maximum frame size.".to_string());
    }
    let len = json_bytes.len() as u32;
    let mut out = Vec::with_capacity(8 + json_bytes.len());
    out.extend_from_slice(&opcode.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    Ok(out)
}

pub fn decode_ipc_frame(bytes: &[u8]) -> Result<(u32, Value), String> {
    if bytes.len() < 8 {
        return Err("Discord IPC frame header is truncated.".to_string());
    }
    let opcode = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let length = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    if length > MAX_IPC_FRAME_BYTES {
        return Err("Discord IPC frame exceeds maximum size.".to_string());
    }
    if bytes.len() < 8 + length {
        return Err("Discord IPC frame body is truncated.".to_string());
    }
    let payload: Value = serde_json::from_slice(&bytes[8..8 + length])
        .map_err(|e| format!("Invalid Discord IPC JSON payload: {e}"))?;
    Ok((opcode, payload))
}

pub fn build_set_activity_payload(
    pid: u32,
    nonce: &str,
    update: Option<&PresenceUpdate>,
    now_unix_secs: u64,
) -> Value {
    let Some(u) = update.filter(|u| u.playing && !u.title.trim().is_empty()) else {
        return json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": pid,
                "activity": Value::Null
            },
            "nonce": nonce
        });
    };

    let details = truncate_discord_text(&u.title, MAX_DISCORD_TEXT_LEN);
    let artist_clean = truncate_discord_text(&u.artist, MAX_DISCORD_TEXT_LEN.saturating_sub(3));
    let state = if artist_clean.is_empty() {
        "Pulse Play".to_string()
    } else {
        format!("by {artist_clean}")
    };

    let large_text = {
        let album_clean = truncate_discord_text(&u.album, MAX_DISCORD_TEXT_LEN);
        if album_clean.is_empty() {
            "Pulse Play".to_string()
        } else {
            album_clean
        }
    };

    let mut assets = serde_json::Map::new();
    assets.insert("large_text".to_string(), Value::String(large_text));
    if let Some(img) = sanitize_discord_image_url(&u.image) {
        assets.insert("large_image".to_string(), Value::String(img));
    }

    let mut activity = serde_json::Map::new();
    activity.insert("type".to_string(), json!(2));
    activity.insert("details".to_string(), Value::String(details));
    activity.insert("state".to_string(), Value::String(state));
    activity.insert("assets".to_string(), Value::Object(assets));

    if u.duration_ms > 0 {
        let dur_secs = u.duration_ms / 1000;
        let pos_secs = (u.position_ms / 1000).min(dur_secs);
        let start = now_unix_secs.saturating_sub(pos_secs);
        let end = start.saturating_add(dur_secs);
        activity.insert(
            "timestamps".to_string(),
            json!({
                "start": start,
                "end": end
            }),
        );
    }

    json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": Value::Object(activity)
        },
        "nonce": nonce
    })
}

enum RpcCommand {
    Update(PresenceUpdate),
    Clear,
    Configure { enabled: bool, client_id: String },
    Shutdown,
}

#[cfg(windows)]
mod transport {
    use super::{encode_ipc_frame, MAX_IPC_FRAME_BYTES, OP_CLOSE, OP_FRAME, OP_HANDSHAKE};
    use serde_json::{json, Value};
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};

    pub struct IpcConnection {
        pipe: File,
        client_id: String,
    }

    impl IpcConnection {
        pub fn connect(client_id: &str) -> Result<Self, String> {
            let mut last_err = String::from("Discord desktop IPC pipe not found.");
            for idx in 0..10 {
                let path = format!(r"\\.\pipe\discord-ipc-{idx}");
                match OpenOptions::new().read(true).write(true).open(&path) {
                    Ok(mut pipe) => {
                        let handshake = json!({
                            "v": 1,
                            "client_id": client_id,
                        });
                        let frame = encode_ipc_frame(OP_HANDSHAKE, &handshake)?;
                        pipe.write_all(&frame)
                            .map_err(|e| format!("Discord handshake write failed: {e}"))?;
                        let _ = read_frame(&mut pipe)?;
                        return Ok(Self {
                            pipe,
                            client_id: client_id.to_string(),
                        });
                    }
                    Err(e) => {
                        last_err = e.to_string();
                    }
                }
            }
            Err(last_err)
        }

        pub fn client_id(&self) -> &str {
            &self.client_id
        }

        pub fn send_activity(&mut self, payload: &Value) -> Result<(), String> {
            let frame = encode_ipc_frame(OP_FRAME, payload)?;
            self.pipe
                .write_all(&frame)
                .map_err(|e| format!("Discord IPC write failed: {e}"))?;
            let _ = read_frame(&mut self.pipe)?;
            Ok(())
        }

        pub fn close(mut self) {
            if let Ok(frame) = encode_ipc_frame(OP_CLOSE, &json!({})) {
                let _ = self.pipe.write_all(&frame);
            }
        }
    }

    fn read_frame(pipe: &mut File) -> Result<(u32, Value), String> {
        let mut header = [0u8; 8];
        pipe.read_exact(&mut header)
            .map_err(|e| format!("Discord IPC header read failed: {e}"))?;
        let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if length > MAX_IPC_FRAME_BYTES {
            return Err("Discord IPC response exceeded size limit.".to_string());
        }
        let mut body = vec![0u8; length];
        if length > 0 {
            pipe.read_exact(&mut body)
                .map_err(|e| format!("Discord IPC body read failed: {e}"))?;
        }
        let val = if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body).unwrap_or(Value::Null)
        };
        Ok((opcode, val))
    }
}

#[cfg(not(windows))]
mod transport {
    use serde_json::Value;

    pub struct IpcConnection {
        client_id: String,
    }

    impl IpcConnection {
        pub fn connect(client_id: &str) -> Result<Self, String> {
            Ok(Self {
                client_id: client_id.to_string(),
            })
        }

        pub fn client_id(&self) -> &str {
            &self.client_id
        }

        pub fn send_activity(&mut self, _payload: &Value) -> Result<(), String> {
            Ok(())
        }

        pub fn close(self) {}
    }
}

struct WorkerState {
    enabled: bool,
    client_id: String,
    conn: Option<transport::IpcConnection>,
    retry_after: Option<Instant>,
    nonce_seq: u64,
    pid: u32,
}

impl WorkerState {
    fn next_nonce(&mut self) -> String {
        self.nonce_seq = self.nonce_seq.wrapping_add(1);
        format!("pp-{}-{}", self.pid, self.nonce_seq)
    }

    fn disconnect(&mut self) {
        if let Some(conn) = self.conn.take() {
            conn.close();
        }
    }

    fn clear_if_connected(&mut self) {
        if let Some(mut conn) = self.conn.take() {
            let nonce = self.next_nonce();
            let payload = build_set_activity_payload(self.pid, &nonce, None, unix_now_secs());
            if conn.send_activity(&payload).is_ok() {
                self.conn = Some(conn);
            }
        }
    }

    fn apply_update(&mut self, update: Option<&PresenceUpdate>) {
        if !self.enabled {
            self.clear_if_connected();
            self.disconnect();
            return;
        }
        let active_id = resolve_discord_client_id(&self.client_id).to_string();
        if let Some(ref conn) = self.conn {
            if conn.client_id() != active_id {
                self.disconnect();
            }
        }

        if self.conn.is_none() {
            if update.map(|u| !u.playing).unwrap_or(true) {
                return;
            }
            if let Some(until) = self.retry_after {
                if Instant::now() < until {
                    return;
                }
            }
            match transport::IpcConnection::connect(&active_id) {
                Ok(conn) => {
                    self.conn = Some(conn);
                    self.retry_after = None;
                }
                Err(_) => {
                    self.retry_after = Some(Instant::now() + RECONNECT_BACKOFF);
                    return;
                }
            }
        }

        let nonce = self.next_nonce();
        let payload = build_set_activity_payload(self.pid, &nonce, update, unix_now_secs());
        if let Some(mut conn) = self.conn.take() {
            if conn.send_activity(&payload).is_ok() {
                self.conn = Some(conn);
            } else {
                self.retry_after = Some(Instant::now() + RECONNECT_BACKOFF);
            }
        }
    }
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct DiscordRpcManager {
    tx: Mutex<Option<Sender<RpcCommand>>>,
}

impl DiscordRpcManager {
    pub fn new(enabled: bool, client_id: String) -> Self {
        let (tx, rx) = mpsc::channel::<RpcCommand>();
        let _ = thread::Builder::new()
            .name("pulseplay-discord-rpc".to_string())
            .spawn(move || {
                let mut worker = WorkerState {
                    enabled,
                    client_id,
                    conn: None,
                    retry_after: None,
                    nonce_seq: 0,
                    pid: std::process::id(),
                };

                while let Ok(first) = rx.recv() {
                    let mut batch = vec![first];
                    while let Ok(more) = rx.try_recv() {
                        batch.push(more);
                    }

                    let mut latest_presence: Option<Option<PresenceUpdate>> = None;
                    let mut should_shutdown = false;

                    for cmd in batch {
                        match cmd {
                            RpcCommand::Configure { enabled, client_id } => {
                                let changed =
                                    worker.enabled != enabled || worker.client_id != client_id;
                                worker.enabled = enabled;
                                worker.client_id = client_id;
                                if changed {
                                    worker.retry_after = None;
                                }
                                if !worker.enabled {
                                    worker.clear_if_connected();
                                    worker.disconnect();
                                    latest_presence = None;
                                }
                            }
                            RpcCommand::Update(u) => {
                                latest_presence = Some(Some(u));
                            }
                            RpcCommand::Clear => {
                                latest_presence = Some(None);
                            }
                            RpcCommand::Shutdown => {
                                should_shutdown = true;
                            }
                        }
                    }

                    if should_shutdown {
                        worker.clear_if_connected();
                        worker.disconnect();
                        break;
                    }

                    if let Some(pres) = latest_presence {
                        worker.apply_update(pres.as_ref());
                    }
                }
            });

        Self {
            tx: Mutex::new(Some(tx)),
        }
    }

    pub fn update(&self, update: PresenceUpdate) {
        if let Ok(guard) = self.tx.lock() {
            if let Some(ref tx) = *guard {
                let _ = tx.send(RpcCommand::Update(update));
            }
        }
    }

    pub fn clear(&self) {
        if let Ok(guard) = self.tx.lock() {
            if let Some(ref tx) = *guard {
                let _ = tx.send(RpcCommand::Clear);
            }
        }
    }

    pub fn configure(&self, enabled: bool, client_id: String) {
        if let Ok(guard) = self.tx.lock() {
            if let Some(ref tx) = *guard {
                let _ = tx.send(RpcCommand::Configure { enabled, client_id });
            }
        }
    }
}

impl Drop for DiscordRpcManager {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.tx.lock() {
            if let Some(tx) = guard.take() {
                let _ = tx.send(RpcCommand::Shutdown);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ipc_frame_roundtrip_and_bounds() {
        let payload = json!({
            "v": 1,
            "client_id": DEFAULT_DISCORD_CLIENT_ID
        });
        let encoded = encode_ipc_frame(OP_HANDSHAKE, &payload).expect("encode frame");
        assert_eq!(&encoded[0..4], &OP_HANDSHAKE.to_le_bytes());
        let expected_len = (encoded.len() - 8) as u32;
        assert_eq!(&encoded[4..8], &expected_len.to_le_bytes());

        let (op, decoded) = decode_ipc_frame(&encoded).expect("decode frame");
        assert_eq!(op, OP_HANDSHAKE);
        assert_eq!(decoded["v"], 1);
        assert_eq!(decoded["client_id"], DEFAULT_DISCORD_CLIENT_ID);

        assert!(decode_ipc_frame(&[0, 1, 2]).is_err());
        let mut oversized = Vec::new();
        oversized.extend_from_slice(&OP_FRAME.to_le_bytes());
        oversized.extend_from_slice(&((MAX_IPC_FRAME_BYTES as u32) + 1).to_le_bytes());
        assert!(decode_ipc_frame(&oversized).is_err());
    }

    #[test]
    fn test_build_activity_payload_playing_and_cleared() {
        let update = PresenceUpdate {
            title: "Tamally Maak".to_string(),
            artist: "Amr Diab".to_string(),
            album: "Tamally Maak".to_string(),
            image: "https://cdn-images.dzcdn.net/images/cover/abc/500x500.jpg".to_string(),
            duration_ms: 270_000,
            position_ms: 30_000,
            playing: true,
        };
        let payload = build_set_activity_payload(4242, "nonce-1", Some(&update), 1_700_000_100);
        assert_eq!(payload["cmd"], "SET_ACTIVITY");
        assert_eq!(payload["args"]["pid"], 4242);
        assert_eq!(payload["nonce"], "nonce-1");
        assert_eq!(payload["args"]["activity"]["type"], 2);
        assert_eq!(payload["args"]["activity"]["details"], "Tamally Maak");
        assert_eq!(payload["args"]["activity"]["state"], "by Amr Diab");
        assert_eq!(payload["args"]["activity"]["timestamps"]["start"], 1_700_000_070);
        assert_eq!(payload["args"]["activity"]["timestamps"]["end"], 1_700_000_340);
        assert_eq!(
            payload["args"]["activity"]["assets"]["large_image"],
            "https://cdn-images.dzcdn.net/images/cover/abc/500x500.jpg"
        );
        assert_eq!(payload["args"]["activity"]["assets"]["large_text"], "Tamally Maak");

        let paused = PresenceUpdate {
            playing: false,
            ..update
        };
        let paused_payload =
            build_set_activity_payload(4242, "nonce-2", Some(&paused), 1_700_000_200);
        assert!(paused_payload["args"]["activity"].is_null());

        let cleared_payload = build_set_activity_payload(4242, "nonce-3", None, 1_700_000_200);
        assert!(cleared_payload["args"]["activity"].is_null());
    }

    #[test]
    fn test_discord_client_id_validation() {
        assert!(is_valid_discord_client_id(""));
        assert!(is_valid_discord_client_id("   "));
        assert!(is_valid_discord_client_id(DEFAULT_DISCORD_CLIENT_ID));
        assert!(is_valid_discord_client_id("123456789012345678"));
        assert!(!is_valid_discord_client_id("12345"));
        assert!(!is_valid_discord_client_id("12345678901234567890123"));
        assert!(!is_valid_discord_client_id("12345678901234567a"));
        assert_eq!(resolve_discord_client_id(""), DEFAULT_DISCORD_CLIENT_ID);
        assert_eq!(
            resolve_discord_client_id("123456789012345678"),
            "123456789012345678"
        );
    }

    #[test]
    fn test_presence_update_validation() {
        let ok = PresenceUpdate {
            title: "Song".to_string(),
            artist: "Artist".to_string(),
            playing: true,
            ..Default::default()
        };
        assert!(validate_presence_update(&ok).is_ok());

        let too_long = PresenceUpdate {
            title: "x".repeat(MAX_PRESENCE_FIELD_LEN + 1),
            ..ok
        };
        assert!(validate_presence_update(&too_long).is_err());
    }
}
