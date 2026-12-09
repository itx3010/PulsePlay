use crate::server::{is_allowed_cover_url, AppState};
use futures_util::StreamExt;
use gpui::RenderImage;
use image::imageops::FilterType;
use image::Frame;
use smallvec::smallvec;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::runtime::Handle;

const MAX_CACHED_COVERS: usize = 256;
const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;
const MAX_COVER_EDGE: u32 = 320;

struct CoverCacheInner {
    images: HashMap<String, Arc<RenderImage>>,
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
                    Some(render_img) => {
                        if guard.images.len() >= MAX_CACHED_COVERS {
                            if let Some(evicted) = guard.order.pop_front() {
                                guard.images.remove(&evicted);
                            }
                        }
                        guard.order.push_back(key.clone());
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

async fn fetch_and_decode_cover(
    state: &Arc<AppState>,
    url: url::Url,
) -> Option<Arc<RenderImage>> {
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

fn decode_to_render_image(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let img = image::load_from_memory(bytes).ok()?;
    let resized = if img.width() > MAX_COVER_EDGE || img.height() > MAX_COVER_EDGE {
        img.resize(MAX_COVER_EDGE, MAX_COVER_EDGE, FilterType::Triangle)
    } else {
        img
    };
    let mut rgba = resized.into_rgba8();
    for pixel in rgba.chunks_exact_mut(4) {
        let a = pixel[3] as u16;
        let r = ((pixel[0] as u16 * a) / 255) as u8;
        let g = ((pixel[1] as u16 * a) / 255) as u8;
        let b = ((pixel[2] as u16 * a) / 255) as u8;
        pixel[0] = b;
        pixel[1] = g;
        pixel[2] = r;
    }
    Some(Arc::new(RenderImage::new(smallvec![Frame::new(rgba)])))
}
