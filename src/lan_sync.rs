use crate::backup::{apply_backup_bundle, build_backup_bundle, BackupBundle, ImportMode};
use crate::models::{History, Library, Settings};
use crate::server::AppState;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, options, post};
use axum::{Json, Router};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{oneshot, Mutex};

const LAN_SYNC_TTL_SECS: u64 = 600;
const MAX_LAN_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_FAILED_ATTEMPTS_PER_MINUTE: u32 = 12;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanSyncStatus {
    pub active: bool,
    pub url: String,
    pub base_url: String,
    pub code: String,
    pub expires_at_ms: u64,
    pub qr_svg: String,
}

impl Default for LanSyncStatus {
    fn default() -> Self {
        Self {
            active: false,
            url: String::new(),
            base_url: String::new(),
            code: String::new(),
            expires_at_ms: 0,
            qr_svg: String::new(),
        }
    }
}

struct ActiveLanSync {
    status: LanSyncStatus,
    expires_at: Instant,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

struct RateLimiter {
    attempts: HashMap<IpAddr, (u32, Instant)>,
}

impl RateLimiter {
    fn new() -> Self {
        Self {
            attempts: HashMap::new(),
        }
    }

    fn is_limited(&mut self, ip: IpAddr, now: Instant) -> bool {
        self.attempts
            .retain(|_, (_, ts)| now.duration_since(*ts) < Duration::from_secs(60));
        if let Some((count, _)) = self.attempts.get(&ip) {
            *count >= MAX_FAILED_ATTEMPTS_PER_MINUTE
        } else {
            false
        }
    }

    fn record_failure(&mut self, ip: IpAddr, now: Instant) {
        let entry = self.attempts.entry(ip).or_insert((0, now));
        if now.duration_since(entry.1) >= Duration::from_secs(60) {
            *entry = (1, now);
        } else {
            entry.0 = entry.0.saturating_add(1);
        }
    }

    fn clear(&mut self, ip: IpAddr) {
        self.attempts.remove(&ip);
    }
}

struct LanRouterState {
    app: Arc<AppState>,
    code: String,
    expires_at: Instant,
    limiter: Mutex<RateLimiter>,
}

pub struct LanSyncManager {
    active: Mutex<Option<ActiveLanSync>>,
}

impl LanSyncManager {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(None),
        }
    }

    pub async fn status(&self) -> LanSyncStatus {
        let mut guard = self.active.lock().await;
        if let Some(ref mut sess) = *guard {
            if Instant::now() < sess.expires_at {
                return sess.status.clone();
            }
            if let Some(tx) = sess.shutdown_tx.take() {
                let _ = tx.send(());
            }
        }
        *guard = None;
        LanSyncStatus::default()
    }

    pub async fn stop(&self) {
        let mut guard = self.active.lock().await;
        if let Some(mut sess) = guard.take() {
            if let Some(tx) = sess.shutdown_tx.take() {
                let _ = tx.send(());
            }
        }
    }

    pub async fn start(&self, app: Arc<AppState>) -> Result<LanSyncStatus, String> {
        self.stop().await;

        let listener = tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], 0)))
            .await
            .map_err(|e| format!("Could not bind LAN sync listener: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Could not inspect LAN sync port: {e}"))?
            .port();

        let ip = detect_lan_ipv4();
        let code = generate_pairing_code();
        let base_url = format!("http://{ip}:{port}");
        let url = format!("{base_url}/?code={code}");
        let qr_svg = encode_qr_svg(&url).unwrap_or_default();

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let expires_at_ms = now_ms + LAN_SYNC_TTL_SECS * 1000;
        let expires_at = Instant::now() + Duration::from_secs(LAN_SYNC_TTL_SECS);

        let status = LanSyncStatus {
            active: true,
            url,
            base_url,
            code: code.clone(),
            expires_at_ms,
            qr_svg,
        };

        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let router_state = Arc::new(LanRouterState {
            app,
            code,
            expires_at,
            limiter: Mutex::new(RateLimiter::new()),
        });

        let router = Router::new()
            .route("/", get(handle_lan_landing))
            .route("/sync/export", get(handle_lan_export))
            .route("/sync/export", options(handle_lan_preflight))
            .route("/sync/import", post(handle_lan_import))
            .route("/sync/import", options(handle_lan_preflight))
            .layer(DefaultBodyLimit::max(MAX_LAN_BODY_BYTES))
            .with_state(router_state);

        tokio::spawn(async move {
            let ttl_sleep = tokio::time::sleep(Duration::from_secs(LAN_SYNC_TTL_SECS));
            let shutdown = async move {
                tokio::select! {
                    _ = shutdown_rx => {}
                    _ = ttl_sleep => {}
                }
            };
            let _ = axum::serve(
                listener,
                router.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(shutdown)
            .await;
        });

        let mut guard = self.active.lock().await;
        *guard = Some(ActiveLanSync {
            status: status.clone(),
            expires_at,
            shutdown_tx: Some(shutdown_tx),
        });
        Ok(status)
    }
}

fn detect_lan_ipv4() -> Ipv4Addr {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(SocketAddr::V4(v4)) = sock.local_addr() {
                if !v4.ip().is_loopback() && !v4.ip().is_unspecified() {
                    return *v4.ip();
                }
            }
        }
    }
    Ipv4Addr::LOCALHOST
}

fn generate_pairing_code() -> String {
    let val: u32 = rand::thread_rng().gen_range(0..1_000_000);
    format!("{val:06}")
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn extract_code(headers: &HeaderMap, params: &HashMap<String, String>) -> String {
    if let Some(v) = headers.get("x-sync-code").and_then(|h| h.to_str().ok()) {
        return v.trim().to_string();
    }
    params
        .get("code")
        .or_else(|| params.get("token"))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn with_cors(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static("Content-Type, X-Sync-Code"),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    resp
}

fn lan_json_err(status: StatusCode, msg: impl Into<String>) -> Response {
    with_cors((status, Json(json!({ "ok": false, "error": msg.into() }))).into_response())
}

async fn verify_lan_auth(
    state: &LanRouterState,
    ip: IpAddr,
    headers: &HeaderMap,
    params: &HashMap<String, String>,
) -> Result<(), Response> {
    if Instant::now() >= state.expires_at {
        return Err(lan_json_err(
            StatusCode::GONE,
            "LAN sync session expired. Start a new session on desktop.",
        ));
    }
    let now = Instant::now();
    {
        let mut lim = state.limiter.lock().await;
        if lim.is_limited(ip, now) {
            return Err(lan_json_err(
                StatusCode::TOO_MANY_REQUESTS,
                "Too many invalid pairing code attempts. Wait a minute and retry.",
            ));
        }
    }
    let provided = extract_code(headers, params);
    if provided.is_empty() || !constant_time_eq(&provided, &state.code) {
        let mut lim = state.limiter.lock().await;
        lim.record_failure(ip, now);
        return Err(lan_json_err(
            StatusCode::UNAUTHORIZED,
            "Invalid 6-digit pairing code.",
        ));
    }
    let mut lim = state.limiter.lock().await;
    lim.clear(ip);
    Ok(())
}

async fn handle_lan_preflight() -> Response {
    with_cors(StatusCode::NO_CONTENT.into_response())
}

async fn handle_lan_landing() -> Response {
    let html = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>PulsePlay LAN Sync</title>
<style>
body{margin:0;background:#0a0b10;color:#f3f4f6;font-family:system-ui,-apple-system,sans-serif;padding:24px;display:flex;justify-content:center}
.card{width:min(460px,100%);background:#141722;border:1px solid rgba(255,255,255,.12);border-radius:18px;padding:22px;display:flex;flex-direction:column;gap:14px}
h1{margin:0;font-size:20px}p{margin:0;font-size:13.5px;color:#9ca3af;line-height:1.5}
input,select,button{font:inherit;border-radius:10px;padding:11px 14px;border:1px solid rgba(255,255,255,.14);background:#0f121b;color:#f3f4f6}
button{background:#ff3d68;border:0;font-weight:700;cursor:pointer}button.sec{background:#1f2433}
.row{display:flex;gap:8px;flex-wrap:wrap}.status{font-size:13px;color:#22f0c4;min-height:18px}.err{color:#ff5c77}
</style>
</head>
<body>
<div class="card">
<h1>PulsePlay Wi-Fi Sync</h1>
<p>Transfer your PulsePlay library over local Wi-Fi. Spotify tokens and local paths are never shared.</p>
<label>6-Digit Pairing Code</label>
<input id="code" inputmode="numeric" maxlength="6" placeholder="123456" />
<div class="row">
<button id="btn-dl" type="button">Download Backup JSON</button>
</div>
<hr style="border:0;border-top:1px solid rgba(255,255,255,.1);width:100%">
<label>Upload Backup JSON to Desktop</label>
<select id="mode"><option value="merge">Merge with desktop library</option><option value="replace">Replace desktop library</option></select>
<input id="file" type="file" accept=".json,application/json" />
<button id="btn-up" class="sec" type="button">Send Backup to Desktop</button>
<div class="status" id="status"></div>
</div>
<script>
const p=new URLSearchParams(location.search);
const codeEl=document.getElementById('code');
const st=document.getElementById('status');
if(p.get('code'))codeEl.value=p.get('code').slice(0,6);
function msg(t,err){st.textContent=t;st.className=err?'status err':'status';}
document.getElementById('btn-dl').onclick=async()=>{
  const code=codeEl.value.trim();
  if(code.length!==6){msg('Enter the 6-digit code.',true);return;}
  try{
    const r=await fetch('/sync/export',{headers:{'X-Sync-Code':code}});
    const d=await r.json();
    if(!r.ok)throw new Error(d.error||'Export failed');
    const blob=new Blob([JSON.stringify(d,null,2)],{type:'application/json'});
    const a=document.createElement('a');a.href=URL.createObjectURL(blob);a.download='pulseplay-backup.json';a.click();
    msg('Downloaded pulseplay-backup.json');
  }catch(e){msg(e.message,true);}
};
document.getElementById('btn-up').onclick=async()=>{
  const code=codeEl.value.trim();
  const f=document.getElementById('file').files[0];
  if(code.length!==6){msg('Enter the 6-digit code.',true);return;}
  if(!f){msg('Choose a backup JSON file first.',true);return;}
  try{
    const backup=JSON.parse(await f.text());
    const mode=document.getElementById('mode').value;
    const r=await fetch('/sync/import',{method:'POST',headers:{'Content-Type':'application/json','X-Sync-Code':code},body:JSON.stringify({mode,backup})});
    const d=await r.json();
    if(!r.ok)throw new Error(d.error||'Import failed');
    msg('Synced to desktop: '+d.summary.playlists+' playlists, '+d.summary.likedTracks+' liked songs.');
  }catch(e){msg(e.message,true);}
};
</script>
</body>
</html>"#;
    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-store"),
            ),
        ],
        html,
    )
        .into_response()
}

async fn handle_lan_export(
    State(state): State<Arc<LanRouterState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Err(resp) = verify_lan_auth(&state, addr.ip(), &headers, &params).await {
        return resp;
    }
    let _guard = state.app.store_lock.lock().await;
    let library: Library = state.app.store.read("library.json");
    let settings: Settings = state.app.store.read("settings.json");
    let history: History = state.app.store.read("history.json");
    let bundle = build_backup_bundle(&library, &settings, &history);
    with_cors((StatusCode::OK, Json(bundle)).into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LanImportRequest {
    #[serde(default)]
    mode: ImportMode,
    backup: BackupBundle,
}

async fn handle_lan_import(
    State(state): State<Arc<LanRouterState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    Json(req): Json<LanImportRequest>,
) -> Response {
    if let Err(resp) = verify_lan_auth(&state, addr.ip(), &headers, &params).await {
        return resp;
    }
    let _guard = state.app.store_lock.lock().await;
    let mut library: Library = match state.app.store.read_strict("library.json") {
        Ok(v) => v,
        Err(e) => return lan_json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let mut settings: Settings = match state.app.store.read_strict("settings.json") {
        Ok(v) => v,
        Err(e) => return lan_json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let mut history: History = match state.app.store.read_strict("history.json") {
        Ok(v) => v,
        Err(e) => return lan_json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };

    let summary = match apply_backup_bundle(req.backup, req.mode, &mut library, &mut settings, &mut history) {
        Ok(s) => s,
        Err(e) => return lan_json_err(StatusCode::BAD_REQUEST, e),
    };

    if let Err(e) = state.app.store.write("library.json", &library) {
        return lan_json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    if let Err(e) = state.app.store.write("settings.json", &settings) {
        return lan_json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    if let Err(e) = state.app.store.write("history.json", &history) {
        return lan_json_err(StatusCode::INTERNAL_SERVER_ERROR, e);
    }
    state.app.library_revision.fetch_add(1, Ordering::Relaxed);

    with_cors((StatusCode::OK, Json(json!({ "ok": true, "summary": summary }))).into_response())
}

struct QrVersionSpec {
    version: usize,
    size: usize,
    data_cw: usize,
    ecc_cw: usize,
    align_pos: Option<usize>,
}

const QR_SPECS_L: &[QrVersionSpec] = &[
    QrVersionSpec { version: 1, size: 21, data_cw: 19, ecc_cw: 7, align_pos: None },
    QrVersionSpec { version: 2, size: 25, data_cw: 34, ecc_cw: 10, align_pos: Some(18) },
    QrVersionSpec { version: 3, size: 29, data_cw: 55, ecc_cw: 15, align_pos: Some(22) },
    QrVersionSpec { version: 4, size: 33, data_cw: 80, ecc_cw: 20, align_pos: Some(26) },
    QrVersionSpec { version: 5, size: 37, data_cw: 108, ecc_cw: 26, align_pos: Some(30) },
];

fn gf_mul(mut x: u8, mut y: u8) -> u8 {
    let mut z = 0u8;
    for _ in 0..8 {
        if (y & 1) != 0 {
            z ^= x;
        }
        let carry = (x & 0x80) != 0;
        x <<= 1;
        if carry {
            x ^= 0x1d;
        }
        y >>= 1;
    }
    z
}

fn rs_compute_ecc(data: &[u8], ecc_len: usize) -> Vec<u8> {
    let mut gen = vec![0u8; ecc_len];
    gen[ecc_len - 1] = 1;
    let mut root = 1u8;
    for _ in 0..ecc_len {
        for j in 0..ecc_len {
            gen[j] = gf_mul(gen[j], root);
            if j + 1 < ecc_len {
                gen[j] ^= gen[j + 1];
            }
        }
        root = gf_mul(root, 0x02);
    }

    let mut rem = vec![0u8; ecc_len];
    for &b in data {
        let factor = b ^ rem[0];
        rem.rotate_left(1);
        rem[ecc_len - 1] = 0;
        for j in 0..ecc_len {
            rem[j] ^= gf_mul(gen[j], factor);
        }
    }
    rem
}

fn qr_format_bits_l(mask: u8) -> u16 {
    let data = ((0b01u16) << 3) | u16::from(mask & 7);
    let mut rem = data << 10;
    for i in (0..5).rev() {
        if (rem & (1 << (i + 10))) != 0 {
            rem ^= 0x537 << i;
        }
    }
    ((data << 10) | rem) ^ 0x5412
}

fn qr_mask_bit(mask: u8, r: usize, c: usize) -> bool {
    match mask {
        0 => (r + c) % 2 == 0,
        1 => r % 2 == 0,
        2 => c % 3 == 0,
        3 => (r + c) % 3 == 0,
        4 => ((r / 2) + (c / 3)) % 2 == 0,
        5 => ((r * c) % 2) + ((r * c) % 3) == 0,
        6 => (((r * c) % 2) + ((r * c) % 3)) % 2 == 0,
        _ => (((r + c) % 2) + ((r * c) % 3)) % 2 == 0,
    }
}

fn place_finder(modules: &mut [Vec<bool>], is_func: &mut [Vec<bool>], top: isize, left: isize) {
    let n = modules.len() as isize;
    for dr in -1..=7 {
        for dc in -1..=7 {
            let r = top + dr;
            let c = left + dc;
            if r < 0 || c < 0 || r >= n || c >= n {
                continue;
            }
            let dark = dr >= 0
                && dr <= 6
                && dc >= 0
                && dc <= 6
                && (dr == 0
                    || dr == 6
                    || dc == 0
                    || dc == 6
                    || ((2..=4).contains(&dr) && (2..=4).contains(&dc)));
            modules[r as usize][c as usize] = dark;
            is_func[r as usize][c as usize] = true;
        }
    }
}

fn place_alignment(modules: &mut [Vec<bool>], is_func: &mut [Vec<bool>], center: usize) {
    for dr in -2isize..=2 {
        for dc in -2isize..=2 {
            let r = (center as isize + dr) as usize;
            let c = (center as isize + dc) as usize;
            let dark = dr.abs() == 2 || dc.abs() == 2 || (dr == 0 && dc == 0);
            modules[r][c] = dark;
            is_func[r][c] = true;
        }
    }
}

fn write_format_bits(modules: &mut [Vec<bool>], is_func: &mut [Vec<bool>], bits: u16) {
    let n = modules.len();
    let get = |idx: u8| -> bool { ((bits >> idx) & 1) != 0 };
    for i in 0..6 {
        let dark = get(14 - i as u8);
        modules[8][i] = dark;
        is_func[8][i] = true;
    }
    modules[8][7] = get(8);
    is_func[8][7] = true;
    modules[8][8] = get(7);
    is_func[8][8] = true;
    modules[7][8] = get(6);
    is_func[7][8] = true;
    for i in 0..6 {
        let dark = get(5 - i as u8);
        modules[5 - i][8] = dark;
        is_func[5 - i][8] = true;
    }
    for i in 0..7 {
        let dark = get(14 - i as u8);
        modules[n - 1 - i][8] = dark;
        is_func[n - 1 - i][8] = true;
    }
    modules[n - 8][8] = true;
    is_func[n - 8][8] = true;
    for i in 0..8 {
        let dark = get(7 - i as u8);
        modules[8][n - 8 + i] = dark;
        is_func[8][n - 8 + i] = true;
    }
}

fn qr_penalty(modules: &[Vec<bool>]) -> usize {
    let n = modules.len();
    let mut score = 0usize;
    for r in 0..n {
        let mut run = 1usize;
        for c in 1..n {
            if modules[r][c] == modules[r][c - 1] {
                run += 1;
            } else {
                if run >= 5 {
                    score += run - 2;
                }
                run = 1;
            }
        }
        if run >= 5 {
            score += run - 2;
        }
    }
    for c in 0..n {
        let mut run = 1usize;
        for r in 1..n {
            if modules[r][c] == modules[r - 1][c] {
                run += 1;
            } else {
                if run >= 5 {
                    score += run - 2;
                }
                run = 1;
            }
        }
        if run >= 5 {
            score += run - 2;
        }
    }
    for r in 0..n - 1 {
        for c in 0..n - 1 {
            let v = modules[r][c];
            if modules[r][c + 1] == v && modules[r + 1][c] == v && modules[r + 1][c + 1] == v {
                score += 3;
            }
        }
    }
    let dark_count = modules.iter().flatten().filter(|&&b| b).count();
    let total = n * n;
    let diff = dark_count.abs_diff(total / 2);
    score + (diff * 20 / total) * 10
}

pub fn encode_qr_matrix(text: &str) -> Result<Vec<Vec<bool>>, String> {
    let bytes = text.as_bytes();
    let spec = QR_SPECS_L
        .iter()
        .find(|s| bytes.len() + 2 <= s.data_cw)
        .ok_or_else(|| "QR payload exceeds supported version 5 capacity.".to_string())?;

    let mut bits: Vec<bool> = Vec::with_capacity(spec.data_cw * 8);
    let push_bits = |buf: &mut Vec<bool>, val: u32, len: usize| {
        for i in (0..len).rev() {
            buf.push(((val >> i) & 1) != 0);
        }
    };

    push_bits(&mut bits, 0b0100, 4);
    push_bits(&mut bits, bytes.len() as u32, 8);
    for &b in bytes {
        push_bits(&mut bits, u32::from(b), 8);
    }
    let cap_bits = spec.data_cw * 8;
    let term = (cap_bits.saturating_sub(bits.len())).min(4);
    push_bits(&mut bits, 0, term);
    while bits.len() % 8 != 0 {
        bits.push(false);
    }

    let mut data_cw = Vec::with_capacity(spec.data_cw);
    for chunk in bits.chunks(8) {
        let mut byte = 0u8;
        for &bit in chunk {
            byte = (byte << 1) | u8::from(bit);
        }
        data_cw.push(byte);
    }
    let pad_bytes = [0xec, 0x11];
    let mut pad_idx = 0usize;
    while data_cw.len() < spec.data_cw {
        data_cw.push(pad_bytes[pad_idx % 2]);
        pad_idx += 1;
    }

    let ecc = rs_compute_ecc(&data_cw, spec.ecc_cw);
    let mut codewords = data_cw;
    codewords.extend_from_slice(&ecc);

    let n = spec.size;
    let mut base = vec![vec![false; n]; n];
    let mut is_func = vec![vec![false; n]; n];

    place_finder(&mut base, &mut is_func, 0, 0);
    place_finder(&mut base, &mut is_func, 0, (n - 7) as isize);
    place_finder(&mut base, &mut is_func, (n - 7) as isize, 0);

    for i in 8..n - 8 {
        let dark = i % 2 == 0;
        base[6][i] = dark;
        is_func[6][i] = true;
        base[i][6] = dark;
        is_func[i][6] = true;
    }

    if let Some(pos) = spec.align_pos {
        place_alignment(&mut base, &mut is_func, pos);
    }
    write_format_bits(&mut base, &mut is_func, qr_format_bits_l(0));

    let mut cw_bit_idx = 0usize;
    let total_cw_bits = codewords.len() * 8;
    let mut col = (n as isize) - 1;
    let mut upward = true;
    while col >= 0 {
        if col == 6 {
            col -= 1;
        }
        for step in 0..n {
            let r = if upward { n - 1 - step } else { step };
            for dx in 0..2 {
                let c = (col - dx) as usize;
                if is_func[r][c] {
                    continue;
                }
                let bit = if cw_bit_idx < total_cw_bits {
                    let b = codewords[cw_bit_idx / 8];
                    let shift = 7 - (cw_bit_idx % 8);
                    cw_bit_idx += 1;
                    ((b >> shift) & 1) != 0
                } else {
                    false
                };
                base[r][c] = bit;
            }
        }
        upward = !upward;
        col -= 2;
    }

    let mut best_mask = 0u8;
    let mut best_score = usize::MAX;
    let mut best_grid = base.clone();

    for mask in 0..8u8 {
        let mut candidate = base.clone();
        for r in 0..n {
            for c in 0..n {
                if !is_func[r][c] && qr_mask_bit(mask, r, c) {
                    candidate[r][c] = !candidate[r][c];
                }
            }
        }
        let mut func_copy = is_func.clone();
        write_format_bits(&mut candidate, &mut func_copy, qr_format_bits_l(mask));
        let score = qr_penalty(&candidate);
        if score < best_score {
            best_score = score;
            best_mask = mask;
            best_grid = candidate;
        }
    }
    let _ = (spec.version, best_mask);
    Ok(best_grid)
}

pub fn encode_qr_svg(text: &str) -> Result<String, String> {
    let grid = encode_qr_matrix(text)?;
    let n = grid.len();
    let quiet = 4usize;
    let total = n + quiet * 2;
    let mut path = String::with_capacity(n * n * 8);
    for (r, row) in grid.iter().enumerate() {
        for (c, &dark) in row.iter().enumerate() {
            if dark {
                let x = c + quiet;
                let y = r + quiet;
                path.push_str(&format!("M{x} {y}h1v1h-1z"));
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\"><rect width=\"{total}\" height=\"{total}\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#0b0d14\"/></svg>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_qr_format_bits_and_svg_matrix() {
        assert_eq!(qr_format_bits_l(0), 0x77c4);
        let matrix = encode_qr_matrix("http://192.168.1.42:54321/?code=123456").expect("qr matrix");
        assert_eq!(matrix.len(), 29);
        assert!(matrix[0][0] && matrix[0][6] && matrix[6][0] && matrix[6][6]);
        assert!(matrix[3][3]);
        assert!(!matrix[1][1]);
        assert!(matrix[matrix.len() - 8][8]);

        let svg = encode_qr_svg("http://192.168.1.42:54321/?code=123456").expect("qr svg");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("viewBox=\"0 0 37 37\""));
        assert!(svg.contains("<path "));
    }

    #[test]
    fn test_pairing_code_and_rate_limiter() {
        let code = generate_pairing_code();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
        assert!(constant_time_eq("123456", "123456"));
        assert!(!constant_time_eq("123456", "123457"));
        assert!(!constant_time_eq("123456", "12345"));

        let mut lim = RateLimiter::new();
        let ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 55));
        let now = Instant::now();
        for _ in 0..MAX_FAILED_ATTEMPTS_PER_MINUTE {
            assert!(!lim.is_limited(ip, now));
            lim.record_failure(ip, now);
        }
        assert!(lim.is_limited(ip, now));
        lim.clear(ip);
        assert!(!lim.is_limited(ip, now));
    }
}
