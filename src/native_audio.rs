use crate::audio::ResolveInput;
use crate::models::Track;
use crate::server::AppState;
use futures_util::StreamExt;
use rodio::source::SeekError;
use rodio::{ChannelCount, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Sample, SampleRate, Source};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const MAX_REMOTE_AUDIO_BYTES: usize = 64 * 1024 * 1024;
const AUDIO_POLL_INTERVAL: Duration = Duration::from_millis(33);
const METER_WINDOW_SAMPLES: usize = 256;
pub const SPECTRUM_BANDS: usize = 8;

#[derive(Default)]
struct BeatMeter {
    energy_bits: AtomicU32,
    bass_bits: AtomicU32,
    band_bits: [AtomicU32; SPECTRUM_BANDS],
}

impl BeatMeter {
    fn store(&self, energy: f32, bass: f32, bands: [f32; SPECTRUM_BANDS]) {
        self.energy_bits
            .store(energy.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.bass_bits
            .store(bass.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        for (slot, val) in self.band_bits.iter().zip(bands.iter()) {
            slot.store(val.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        }
    }

    fn reset(&self) {
        self.store(0.0, 0.0, [0.0; SPECTRUM_BANDS]);
    }

    fn read(&self) -> (f32, f32, [f32; SPECTRUM_BANDS]) {
        let energy = f32::from_bits(self.energy_bits.load(Ordering::Relaxed));
        let bass = f32::from_bits(self.bass_bits.load(Ordering::Relaxed));
        let mut bands = [0.0f32; SPECTRUM_BANDS];
        for (dst, slot) in bands.iter_mut().zip(self.band_bits.iter()) {
            *dst = f32::from_bits(slot.load(Ordering::Relaxed));
        }
        (energy, bass, bands)
    }
}

struct BeatTapSource<S> {
    inner: S,
    meter: Arc<BeatMeter>,
    sum_sq: f32,
    bass_sum_sq: f32,
    high_sum_sq: f32,
    lp_state: f32,
    mid_lp_state: f32,
    mid_sum_sq: f32,
    prev_sample: f32,
    sample_count: usize,
    smooth_energy: f32,
    smooth_bass: f32,
    smooth_bands: [f32; SPECTRUM_BANDS],
}

impl<S: Source> BeatTapSource<S> {
    fn new(inner: S, meter: Arc<BeatMeter>) -> Self {
        Self {
            inner,
            meter,
            sum_sq: 0.0,
            bass_sum_sq: 0.0,
            high_sum_sq: 0.0,
            lp_state: 0.0,
            mid_lp_state: 0.0,
            mid_sum_sq: 0.0,
            prev_sample: 0.0,
            sample_count: 0,
            smooth_energy: 0.0,
            smooth_bass: 0.0,
            smooth_bands: [0.0; SPECTRUM_BANDS],
        }
    }

    fn push_sample(&mut self, sample: f32) {
        self.lp_state += 0.045 * (sample - self.lp_state);
        self.mid_lp_state += 0.22 * (sample - self.mid_lp_state);
        let mid = self.mid_lp_state - self.lp_state;
        let high = sample - self.prev_sample;
        self.prev_sample = sample;

        self.sum_sq += sample * sample;
        self.bass_sum_sq += self.lp_state * self.lp_state;
        self.mid_sum_sq += mid * mid;
        self.high_sum_sq += high * high;
        self.sample_count += 1;

        if self.sample_count >= METER_WINDOW_SAMPLES {
            let n = self.sample_count as f32;
            let rms = (self.sum_sq / n).sqrt();
            let bass_rms = (self.bass_sum_sq / n).sqrt();
            let mid_rms = (self.mid_sum_sq / n).sqrt();
            let high_rms = (self.high_sum_sq / n).sqrt();

            let raw_energy = (rms * 3.0).clamp(0.0, 1.0);
            let raw_bass = (bass_rms * 3.8).clamp(0.0, 1.0);
            let raw_mid = (mid_rms * 3.6).clamp(0.0, 1.0);
            let raw_high = (high_rms * 2.8).clamp(0.0, 1.0);

            self.smooth_energy = self.smooth_energy * 0.65 + raw_energy * 0.35;
            self.smooth_bass = self.smooth_bass * 0.60 + raw_bass * 0.40;

            let target_bands = [
                raw_bass,
                (raw_bass * 0.78 + raw_mid * 0.22).clamp(0.0, 1.0),
                (raw_bass * 0.42 + raw_mid * 0.58).clamp(0.0, 1.0),
                raw_mid,
                (raw_mid * 0.72 + raw_energy * 0.28).clamp(0.0, 1.0),
                (raw_mid * 0.45 + raw_high * 0.55).clamp(0.0, 1.0),
                (raw_high * 0.85 + raw_mid * 0.15).clamp(0.0, 1.0),
                (raw_high * 0.95).clamp(0.0, 1.0),
            ];
            for (cur, tgt) in self.smooth_bands.iter_mut().zip(target_bands.iter()) {
                *cur = (*cur * 0.58 + *tgt * 0.42).clamp(0.0, 1.0);
            }

            self.meter
                .store(self.smooth_energy, self.smooth_bass, self.smooth_bands);

            self.sum_sq = 0.0;
            self.bass_sum_sq = 0.0;
            self.mid_sum_sq = 0.0;
            self.high_sum_sq = 0.0;
            self.sample_count = 0;
        }
    }
}

impl<S: Source> Iterator for BeatTapSource<S> {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.inner.next()?;
        self.push_sample(sample);
        Some(sample)
    }
}

impl<S: Source> Source for BeatTapSource<S> {
    #[inline]
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    #[inline]
    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }

    #[inline]
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    #[inline]
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.inner.try_seek(pos)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Idle,
    Loading,
    Playing,
    Paused,
    Ended,
    Error,
}

#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub state: PlaybackState,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub muted: bool,
    pub source_label: String,
    pub request_id: u64,
    pub error: Option<String>,
    pub energy: f32,
    pub bass: f32,
    pub bands: [f32; SPECTRUM_BANDS],
}

impl Default for AudioSnapshot {
    fn default() -> Self {
        Self {
            state: PlaybackState::Idle,
            position_ms: 0,
            duration_ms: 0,
            volume: 0.85,
            muted: false,
            source_label: String::new(),
            request_id: 0,
            error: None,
            energy: 0.0,
            bass: 0.0,
            bands: [0.0; SPECTRUM_BANDS],
        }
    }
}

enum AudioCommand {
    BeginLoading {
        request_id: u64,
        duration_hint_ms: u64,
        source_label: String,
    },
    LoadBytes {
        request_id: u64,
        bytes: Vec<u8>,
        duration_hint_ms: u64,
        source_label: String,
    },
    LoadFile {
        request_id: u64,
        path: PathBuf,
        duration_hint_ms: u64,
        source_label: String,
    },
    FailLoading {
        request_id: u64,
        message: String,
    },
    TogglePause,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    ToggleMute,
}

#[derive(Clone)]
pub struct AudioEngine {
    tx: Sender<AudioCommand>,
    snapshot: Arc<Mutex<AudioSnapshot>>,
    next_request_id: Arc<AtomicU64>,
    active_request_id: Arc<AtomicU64>,
}

impl AudioEngine {
    pub fn new(initial_volume: f32) -> Self {
        let clamped_vol = initial_volume.clamp(0.0, 1.0);
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let snapshot = Arc::new(Mutex::new(AudioSnapshot {
            volume: clamped_vol,
            ..AudioSnapshot::default()
        }));
        let active_request_id = Arc::new(AtomicU64::new(0));
        let next_request_id = Arc::new(AtomicU64::new(1));

        let snap_worker = Arc::clone(&snapshot);
        let active_worker = Arc::clone(&active_request_id);

        let _ = thread::Builder::new()
            .name("pulseplay-audio".to_string())
            .spawn(move || {
                audio_worker_loop(rx, snap_worker, active_worker, clamped_vol);
            });

        Self {
            tx,
            snapshot,
            next_request_id,
            active_request_id,
        }
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        self.snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn is_request_active(&self, request_id: u64) -> bool {
        self.active_request_id.load(Ordering::SeqCst) == request_id
    }

    pub fn begin_loading(&self, duration_hint_ms: u64, source_label: &str) -> u64 {
        let id = self.next_request_id.fetch_add(1, Ordering::SeqCst);
        self.active_request_id.store(id, Ordering::SeqCst);
        let _ = self.tx.send(AudioCommand::BeginLoading {
            request_id: id,
            duration_hint_ms,
            source_label: source_label.to_string(),
        });
        id
    }

    pub fn load_bytes(
        &self,
        request_id: u64,
        bytes: Vec<u8>,
        duration_hint_ms: u64,
        source_label: String,
    ) {
        if !self.is_request_active(request_id) {
            return;
        }
        let _ = self.tx.send(AudioCommand::LoadBytes {
            request_id,
            bytes,
            duration_hint_ms,
            source_label,
        });
    }

    pub fn load_file(
        &self,
        request_id: u64,
        path: PathBuf,
        duration_hint_ms: u64,
        source_label: String,
    ) {
        if !self.is_request_active(request_id) {
            return;
        }
        let _ = self.tx.send(AudioCommand::LoadFile {
            request_id,
            path,
            duration_hint_ms,
            source_label,
        });
    }

    pub fn fail_loading(&self, request_id: u64, message: String) {
        if !self.is_request_active(request_id) {
            return;
        }
        let _ = self.tx.send(AudioCommand::FailLoading {
            request_id,
            message,
        });
    }

    pub fn toggle_pause(&self) {
        let _ = self.tx.send(AudioCommand::TogglePause);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(AudioCommand::Stop);
    }

    pub fn seek_ms(&self, ms: u64) {
        let _ = self.tx.send(AudioCommand::Seek(Duration::from_millis(ms)));
    }

    pub fn set_volume(&self, vol: f32) {
        let _ = self.tx.send(AudioCommand::SetVolume(vol.clamp(0.0, 1.0)));
    }

    pub fn toggle_mute(&self) {
        let _ = self.tx.send(AudioCommand::ToggleMute);
    }
}

struct OutputSlot {
    _sink: MixerDeviceSink,
    player: Player,
}

impl OutputSlot {
    fn open(volume: f32) -> Result<Self, String> {
        let mut sink = DeviceSinkBuilder::open_default_sink()
            .map_err(|e| format!("Audio output unavailable: {e}"))?;
        sink.log_on_drop(false);
        let player = Player::connect_new(sink.mixer());
        player.set_volume(volume);
        Ok(Self {
            _sink: sink,
            player,
        })
    }
}

fn effective_volume(volume: f32, muted: bool) -> f32 {
    if muted {
        0.0
    } else {
        volume.clamp(0.0, 1.0)
    }
}

fn audio_worker_loop(
    rx: mpsc::Receiver<AudioCommand>,
    snapshot: Arc<Mutex<AudioSnapshot>>,
    active_request_id: Arc<AtomicU64>,
    initial_volume: f32,
) {
    let mut output: Option<OutputSlot> = OutputSlot::open(initial_volume).ok();
    let meter = Arc::new(BeatMeter::default());
    let mut volume = initial_volume;
    let mut muted = false;
    let mut loaded_request_id: u64 = 0;

    loop {
        match rx.recv_timeout(AUDIO_POLL_INTERVAL) {
            Ok(cmd) => match cmd {
                AudioCommand::BeginLoading {
                    request_id,
                    duration_hint_ms,
                    source_label,
                } => {
                    if let Some(slot) = &output {
                        slot.player.stop();
                    }
                    meter.reset();
                    loaded_request_id = 0;
                    if let Ok(mut snap) = snapshot.lock() {
                        snap.state = PlaybackState::Loading;
                        snap.position_ms = 0;
                        snap.duration_ms = duration_hint_ms;
                        snap.source_label = source_label;
                        snap.request_id = request_id;
                        snap.error = None;
                        snap.energy = 0.0;
                        snap.bass = 0.0;
                        snap.bands = [0.0; SPECTRUM_BANDS];
                    }
                }
                AudioCommand::LoadBytes {
                    request_id,
                    bytes,
                    duration_hint_ms,
                    source_label,
                } => {
                    if active_request_id.load(Ordering::SeqCst) != request_id {
                        continue;
                    }
                    if output.is_none() {
                        match OutputSlot::open(effective_volume(volume, muted)) {
                            Ok(slot) => output = Some(slot),
                            Err(msg) => {
                                if let Ok(mut snap) = snapshot.lock() {
                                    snap.state = PlaybackState::Error;
                                    snap.error = Some(msg);
                                }
                                continue;
                            }
                        }
                    }
                    let cursor = Cursor::new(bytes);
                    match Decoder::new(cursor) {
                        Ok(decoder) => {
                            let decoded_dur = decoder
                                .total_duration()
                                .map(|d| d.as_millis() as u64)
                                .filter(|&ms| ms > 0)
                                .unwrap_or(duration_hint_ms);
                            if let Some(slot) = &output {
                                slot.player.stop();
                                meter.reset();
                                slot.player.set_volume(effective_volume(volume, muted));
                                slot.player.append(BeatTapSource::new(decoder, Arc::clone(&meter)));
                                slot.player.play();
                                loaded_request_id = request_id;
                            }
                            if let Ok(mut snap) = snapshot.lock() {
                                snap.state = PlaybackState::Playing;
                                snap.position_ms = 0;
                                snap.duration_ms = decoded_dur;
                                snap.source_label = source_label;
                                snap.request_id = request_id;
                                snap.error = None;
                            }
                        }
                        Err(e) => {
                            if let Ok(mut snap) = snapshot.lock() {
                                snap.state = PlaybackState::Error;
                                snap.error = Some(format!("Audio decode error: {e}"));
                            }
                        }
                    }
                }
                AudioCommand::LoadFile {
                    request_id,
                    path,
                    duration_hint_ms,
                    source_label,
                } => {
                    if active_request_id.load(Ordering::SeqCst) != request_id {
                        continue;
                    }
                    if output.is_none() {
                        match OutputSlot::open(effective_volume(volume, muted)) {
                            Ok(slot) => output = Some(slot),
                            Err(msg) => {
                                if let Ok(mut snap) = snapshot.lock() {
                                    snap.state = PlaybackState::Error;
                                    snap.error = Some(msg);
                                }
                                continue;
                            }
                        }
                    }
                    match File::open(&path)
                        .map_err(|e| format!("Failed opening local audio: {e}"))
                        .and_then(|f| {
                            Decoder::try_from(BufReader::new(f))
                                .map_err(|e| format!("Failed decoding local audio: {e}"))
                        }) {
                        Ok(decoder) => {
                            let decoded_dur = decoder
                                .total_duration()
                                .map(|d| d.as_millis() as u64)
                                .filter(|&ms| ms > 0)
                                .unwrap_or(duration_hint_ms);
                            if let Some(slot) = &output {
                                slot.player.stop();
                                meter.reset();
                                slot.player.set_volume(effective_volume(volume, muted));
                                slot.player.append(BeatTapSource::new(decoder, Arc::clone(&meter)));
                                slot.player.play();
                                loaded_request_id = request_id;
                            }
                            if let Ok(mut snap) = snapshot.lock() {
                                snap.state = PlaybackState::Playing;
                                snap.position_ms = 0;
                                snap.duration_ms = decoded_dur;
                                snap.source_label = source_label;
                                snap.request_id = request_id;
                                snap.error = None;
                            }
                        }
                        Err(msg) => {
                            if let Ok(mut snap) = snapshot.lock() {
                                snap.state = PlaybackState::Error;
                                snap.error = Some(msg);
                            }
                        }
                    }
                }
                AudioCommand::FailLoading {
                    request_id,
                    message,
                } => {
                    if active_request_id.load(Ordering::SeqCst) != request_id {
                        continue;
                    }
                    loaded_request_id = 0;
                    if let Ok(mut snap) = snapshot.lock() {
                        snap.state = PlaybackState::Error;
                        snap.error = Some(message);
                    }
                }
                AudioCommand::TogglePause => {
                    if let Some(slot) = &output {
                        if !slot.player.empty() {
                            if slot.player.is_paused() {
                                slot.player.play();
                                if let Ok(mut snap) = snapshot.lock() {
                                    snap.state = PlaybackState::Playing;
                                }
                            } else {
                                slot.player.pause();
                                if let Ok(mut snap) = snapshot.lock() {
                                    snap.state = PlaybackState::Paused;
                                }
                            }
                        }
                    }
                }
                AudioCommand::Stop => {
                    if let Some(slot) = &output {
                        slot.player.stop();
                    }
                    meter.reset();
                    loaded_request_id = 0;
                    if let Ok(mut snap) = snapshot.lock() {
                        snap.state = PlaybackState::Idle;
                        snap.position_ms = 0;
                        snap.energy = 0.0;
                        snap.bass = 0.0;
                        snap.bands = [0.0; SPECTRUM_BANDS];
                    }
                }
                AudioCommand::Seek(target) => {
                    if let Some(slot) = &output {
                        if !slot.player.empty() {
                            let _ = slot.player.try_seek(target);
                            if let Ok(mut snap) = snapshot.lock() {
                                snap.position_ms = target.as_millis() as u64;
                            }
                        }
                    }
                }
                AudioCommand::SetVolume(vol) => {
                    volume = vol.clamp(0.0, 1.0);
                    if volume > 0.0 {
                        muted = false;
                    }
                    if let Some(slot) = &output {
                        slot.player.set_volume(effective_volume(volume, muted));
                    }
                    if let Ok(mut snap) = snapshot.lock() {
                        snap.volume = volume;
                        snap.muted = muted;
                    }
                }
                AudioCommand::ToggleMute => {
                    muted = !muted;
                    if let Some(slot) = &output {
                        slot.player.set_volume(effective_volume(volume, muted));
                    }
                    if let Ok(mut snap) = snapshot.lock() {
                        snap.muted = muted;
                    }
                }
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        if let Some(slot) = &output {
            if loaded_request_id != 0
                && loaded_request_id == active_request_id.load(Ordering::SeqCst)
            {
                if slot.player.empty() {
                    loaded_request_id = 0;
                    meter.reset();
                    if let Ok(mut snap) = snapshot.lock() {
                        if snap.state == PlaybackState::Playing {
                            snap.position_ms = snap.duration_ms;
                            snap.state = PlaybackState::Ended;
                        }
                        snap.energy = 0.0;
                        snap.bass = 0.0;
                        snap.bands = [0.0; SPECTRUM_BANDS];
                    }
                } else {
                    let pos_ms = slot.player.get_pos().as_millis() as u64;
                    let paused = slot.player.is_paused();
                    let (energy, bass, bands) = if paused {
                        (0.0, 0.0, [0.0; SPECTRUM_BANDS])
                    } else {
                        meter.read()
                    };
                    if let Ok(mut snap) = snapshot.lock() {
                        snap.position_ms = pos_ms;
                        if snap.duration_ms > 0 && snap.position_ms > snap.duration_ms {
                            snap.duration_ms = snap.position_ms;
                        }
                        if paused {
                            snap.energy *= 0.72;
                            snap.bass *= 0.72;
                            for b in &mut snap.bands {
                                *b *= 0.72;
                            }
                        } else {
                            snap.energy = energy;
                            snap.bass = bass;
                            snap.bands = bands;
                        }
                    }
                }
            }
        }
    }
}

async fn download_audio_bytes(
    state: &Arc<AppState>,
    url: &str,
    headers: &HashMap<String, String>,
    engine: &AudioEngine,
    request_id: u64,
) -> Result<Vec<u8>, (Option<u16>, String)> {
    let mut req = state.stream_http.get(url);
    for (k, v) in headers {
        if !k.eq_ignore_ascii_case("host") && !k.eq_ignore_ascii_case("range") {
            req = req.header(k.as_str(), v.as_str());
        }
    }
    let resp = req
        .send()
        .await
        .map_err(|e| (None, format!("Stream request error: {e}")))?;
    let status = resp.status().as_u16();
    if !resp.status().is_success() {
        return Err((Some(status), format!("Audio stream returned HTTP {status}")));
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_REMOTE_AUDIO_BYTES {
            return Err((Some(status), "Audio stream exceeds size limit.".to_string()));
        }
    }
    let mut out = Vec::with_capacity(
        resp.content_length()
            .map(|n| (n as usize).min(MAX_REMOTE_AUDIO_BYTES))
            .unwrap_or(1024 * 1024),
    );
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        if !engine.is_request_active(request_id) {
            return Err((None, "Cancelled".to_string()));
        }
        let data = chunk.map_err(|e| (None, format!("Audio stream read error: {e}")))?;
        if out.len().saturating_add(data.len()) > MAX_REMOTE_AUDIO_BYTES {
            return Err((None, "Audio stream exceeds size limit.".to_string()));
        }
        out.extend_from_slice(&data);
    }
    if out.is_empty() {
        return Err((Some(status), "Empty audio stream.".to_string()));
    }
    Ok(out)
}

pub async fn resolve_and_load_track(
    state: Arc<AppState>,
    engine: AudioEngine,
    request_id: u64,
    track: Track,
) {
    let input = ResolveInput {
        id: track.id.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        youtube_id: track.youtube_id.clone(),
    };

    let mut resolve_error: Option<String> = None;

    for attempt in 0..2 {
        if !engine.is_request_active(request_id) {
            return;
        }
        match state.audio.resolve_track(input.clone()).await {
            Ok(entry) => {
                if !engine.is_request_active(request_id) {
                    return;
                }
                let hint_ms = if entry.duration_ms > 0 {
                    entry.duration_ms
                } else {
                    track.duration_ms
                };
                if entry.kind == "local" && !entry.file_path.is_empty() {
                    engine.load_file(
                        request_id,
                        PathBuf::from(entry.file_path),
                        hint_ms,
                        "Local".to_string(),
                    );
                    return;
                }
                match download_audio_bytes(
                    &state,
                    &entry.url,
                    &entry.http_headers,
                    &engine,
                    request_id,
                )
                .await
                {
                    Ok(bytes) => {
                        engine.load_bytes(request_id, bytes, hint_ms, "Stream".to_string());
                        return;
                    }
                    Err((Some(code), msg)) if (code == 403 || code == 410) && attempt == 0 => {
                        state
                            .audio
                            .invalidate_stream(&entry.id, Some(&entry.url));
                        resolve_error = Some(msg);
                        continue;
                    }
                    Err((_, msg)) => {
                        resolve_error = Some(msg);
                        break;
                    }
                }
            }
            Err(err) => {
                resolve_error = Some(err);
                break;
            }
        }
    }

    if !engine.is_request_active(request_id) {
        return;
    }

    if !track.preview_url.trim().is_empty() {
        let headers = HashMap::new();
        if let Ok(bytes) =
            download_audio_bytes(&state, &track.preview_url, &headers, &engine, request_id).await
        {
            engine.load_bytes(request_id, bytes, 30_000, "Preview".to_string());
            return;
        }
    }

    engine.fail_loading(
        request_id,
        resolve_error.unwrap_or_else(|| "Unable to load audio stream for this track.".to_string()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effective_volume_clamping_and_mute() {
        assert_eq!(effective_volume(0.75, false), 0.75);
        assert_eq!(effective_volume(1.5, false), 1.0);
        assert_eq!(effective_volume(-0.2, false), 0.0);
        assert_eq!(effective_volume(0.85, true), 0.0);
    }

    #[test]
    fn test_request_id_supersedes_previous_load() {
        let engine = AudioEngine::new(0.8);
        let first = engine.begin_loading(180_000, "Stream");
        assert!(engine.is_request_active(first));
        let second = engine.begin_loading(210_000, "Stream");
        assert!(!engine.is_request_active(first));
        assert!(engine.is_request_active(second));
    }

    #[test]
    fn test_beat_tap_source_tracks_silence_and_signal_energy() {
        let meter = Arc::new(BeatMeter::default());
        let silence = rodio::buffer::SamplesBuffer::new(
            ChannelCount::new(1).unwrap(),
            SampleRate::new(44_100).unwrap(),
            vec![0.0f32; 512],
        );
        let tap_silent = BeatTapSource::new(silence, Arc::clone(&meter));
        assert_eq!(tap_silent.count(), 512);
        let (e_silent, b_silent, _) = meter.read();
        assert_eq!(e_silent, 0.0);
        assert_eq!(b_silent, 0.0);

        let wave: Vec<f32> = (0..1024)
            .map(|i| (2.0 * std::f32::consts::PI * 90.0 * (i as f32) / 44_100.0).sin() * 0.6)
            .collect();
        let tone = rodio::buffer::SamplesBuffer::new(
            ChannelCount::new(1).unwrap(),
            SampleRate::new(44_100).unwrap(),
            wave,
        );
        let tap_tone = BeatTapSource::new(tone, Arc::clone(&meter));
        assert_eq!(tap_tone.count(), 1024);
        let (e_tone, b_tone, bands) = meter.read();
        assert!(e_tone > 0.2, "expected non-zero energy, got {e_tone}");
        assert!(b_tone > 0.2, "expected strong bass energy, got {b_tone}");
        assert!(bands[0] > 0.1, "expected low band activity, got {}", bands[0]);
    }
}
