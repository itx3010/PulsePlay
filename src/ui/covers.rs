use crate::server::{is_allowed_cover_url, AppState};
use futures_util::StreamExt;
use gpui::{Hsla, RenderImage, Rgba};
use image::imageops::{resize, FilterType};
use image::{Frame, RgbaImage};
use smallvec::smallvec;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::runtime::Handle;

const MAX_CACHED_COVERS: usize = 256;
const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;
const MAX_COVER_EDGE: u32 = 320;
const ACCENT_SAMPLE_EDGE: u32 = 24;

struct CoverCacheInner {
    images: HashMap<String, Arc<RenderImage>>,
    accents: HashMap<String, Option<Hsla>>,
    order: VecDeque<String>,
    inflight: HashSet<String>,
    failed: HashSet<String>,
}

#[derive(Clone)]
pub struct CoverCache {
    inner: Arc<Mutex<CoverCacheInner>>,
    revision: Arc<AtomicU64>,
}

impl CoverCache {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CoverCacheInner {
                images: HashMap::new(),
                accents: HashMap::new(),
                order: VecDeque::new(),
                inflight: HashSet::new(),
                failed: HashSet::new(),
            })),
            revision: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    pub fn accent_for(&self, url: &str) -> Option<Hsla> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }
        let guard = self.inner.lock().ok()?;
        guard.accents.get(trimmed).copied().flatten()
    }

    pub fn get_or_fetch(
        &self,
        url: &str,
        state: &Arc<AppState>,
        rt: &Handle,
    ) -> Option<Arc<RenderImage>> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return None;
        }
        let parsed = is_allowed_cover_url(trimmed)?;

        {
            let mut guard = self.inner.lock().ok()?;
            if let Some(img) = guard.images.get(trimmed) {
                return Some(Arc::clone(img));
            }
            if guard.inflight.contains(trimmed) || guard.failed.contains(trimmed) {
                return None;
            }
            guard.inflight.insert(trimmed.to_string());
        }

        let key = trimmed.to_string();
        let cache = self.clone();
        let app_state = Arc::clone(state);
        rt.spawn(async move {
            let decoded = fetch_and_decode_cover(&app_state, parsed).await;
            if let Ok(mut guard) = cache.inner.lock() {
                guard.inflight.remove(&key);
                match decoded {
                    Some((render_img, accent)) => {
                        if guard.images.len() >= MAX_CACHED_COVERS {
                            if let Some(evicted) = guard.order.pop_front() {
                                guard.images.remove(&evicted);
                                guard.accents.remove(&evicted);
                            }
                        }
                        guard.order.push_back(key.clone());
                        guard.accents.insert(key.clone(), accent);
                        guard.images.insert(key, render_img);
                        cache.revision.fetch_add(1, Ordering::Relaxed);
                    }
                    None => {
                        guard.failed.insert(key);
                    }
                }
            }
        });

        None
    }
}

pub fn extract_album_accent(rgba: &RgbaImage) -> Option<Hsla> {
    if rgba.width() == 0 || rgba.height() == 0 {
        return None;
    }
    let sampled = resize(rgba, ACCENT_SAMPLE_EDGE, ACCENT_SAMPLE_EDGE, FilterType::Nearest);
    let mut best_rgb: Option<(u8, u8, u8)> = None;
    let mut best_score = -1.0f32;

    for pixel in sampled.pixels() {
        if pixel[3] < 128 {
            continue;
        }
        let r = pixel[0] as f32;
        let g = pixel[1] as f32;
        let b = pixel[2] as f32;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let lum = (max + min) / 510.0;
        let sat = if max == 0.0 { 0.0 } else { (max - min) / max };
        if lum < 0.24 || lum > 0.85 || sat < 0.28 {
            continue;
        }
        let score = sat * 1.6 + (1.0 - (lum - 0.56).abs());
        if score > best_score {
            best_score = score;
            best_rgb = Some((pixel[0], pixel[1], pixel[2]));
        }
    }

    best_rgb.map(|(r, g, b)| {
        Rgba {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
        .into()
    })
}

async fn fetch_and_decode_cover(
    state: &Arc<AppState>,
    url: url::Url,
) -> Option<(Arc<RenderImage>, Option<Hsla>)> {
    let resp = state.cover_http.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    if is_allowed_cover_url(resp.url().as_str()).is_none() {
        return None;
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_COVER_BYTES {
            return None;
        }
    }

    let mut bytes = Vec::with_capacity(
        resp.content_length()
            .map(|n| (n as usize).min(MAX_COVER_BYTES))
            .unwrap_or(65_536),
    );
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let data = chunk.ok()?;
        if bytes.len().saturating_add(data.len()) > MAX_COVER_BYTES {
            return None;
        }
        bytes.extend_from_slice(&data);
    }
    if bytes.is_empty() {
        return None;
    }

    tokio::task::spawn_blocking(move || decode_to_render_image(&bytes))
        .await
        .ok()
        .flatten()
}

fn decode_to_render_image(bytes: &[u8]) -> Option<(Arc<RenderImage>, Option<Hsla>)> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = if img.width() > MAX_COVER_EDGE || img.height() > MAX_COVER_EDGE {
        img.resize(MAX_COVER_EDGE, MAX_COVER_EDGE, FilterType::Triangle)
    } else {
        img
    };
    let mut rgba = resized.into_rgba8();
    let accent = extract_album_accent(&rgba);
    for pixel in rgba.chunks_exact_mut(4) {
        let a = pixel[3] as u16;
        let r = ((pixel[0] as u16 * a) / 255) as u8;
        let g = ((pixel[1] as u16 * a) / 255) as u8;
        let b = ((pixel[2] as u16 * a) / 255) as u8;
        pixel[0] = b;
        pixel[1] = g;
        pixel[2] = r;
    }
    Some((
        Arc::new(RenderImage::new(smallvec![Frame::new(rgba)])),
        accent,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba as ImgRgba;

    #[test]
    fn test_extract_album_accent_picks_vivid_color_over_gray() {
        let mut img = RgbaImage::from_pixel(24, 24, ImgRgba([40, 42, 46, 255]));
        for x in 8..16 {
            for y in 8..16 {
                img.put_pixel(x, y, ImgRgba([255, 61, 104, 255]));
            }
        }
        let accent = extract_album_accent(&img).expect("expected vivid accent");
        assert!(accent.s > 0.5);
        assert!(accent.l > 0.3 && accent.l < 0.8);
    }

    #[test]
    fn test_extract_album_accent_returns_none_for_monochrome_or_dark() {
        let dark = RgbaImage::from_pixel(16, 16, ImgRgba([14, 14, 18, 255]));
        assert!(extract_album_accent(&dark).is_none());

        let gray = RgbaImage::from_pixel(16, 16, ImgRgba([140, 140, 140, 255]));
        assert!(extract_album_accent(&gray).is_none());
    }
}
