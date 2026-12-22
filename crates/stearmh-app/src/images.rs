//! Image fetching with an on-disk cache, plugged into egui's loader system.
//!
//! Any `https://` URI given to `egui::Image` is fetched on the shared async
//! runtime, cached in the user's cache directory and decoded by
//! `egui_extras`. Only HTTPS is allowed.
//!
//! A library can ask for thousands of images at once, so downloads are
//! limited to a few at a time, and one that fails for a passing reason is
//! tried again. Only a clear "no such image" is final.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::load::{BytesLoadResult, BytesLoader, BytesPoll, LoadError};
use eframe::egui::{self, mutex::RwLock};
use sha1::{Digest, Sha1};
use stearmh_steam::net::HttpClient;

const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;
/// Downloads running at the same time.
const PARALLEL: usize = 24;
/// Attempts before an image is given up on for a while.
const ATTEMPTS: u32 = 3;
/// How long until an image that failed for a passing reason is asked for again.
const RETRY_AFTER: Duration = Duration::from_secs(20);
/// Textures kept before the ones unseen the longest are dropped.
const MAX_TEXTURES: usize = 700;

/// Records that `uri` is on screen, and frees the textures of images that
/// have not been for a long time, so scrolling a big library does not fill
/// memory.
pub fn touch(ctx: &egui::Context, uri: &str) {
    type Seen = Arc<Mutex<HashMap<String, u64>>>;
    let frame = ctx.cumulative_frame_nr();
    let seen: Seen = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Seen>(egui::Id::unique("images-seen"))
            .clone()
    });
    let Ok(mut seen) = seen.lock() else { return };
    if let Some(last) = seen.get_mut(uri) {
        *last = frame;
        return;
    }
    seen.insert(uri.to_owned(), frame);
    if seen.len() > MAX_TEXTURES {
        let mut by_age: Vec<(u64, String)> = seen.iter().map(|(u, f)| (*f, u.clone())).collect();
        by_age.sort_unstable();
        for (last, old) in by_age.into_iter().take(MAX_TEXTURES / 5) {
            // Never drop what was just drawn.
            if last + 2 < frame {
                ctx.forget_image(&old);
                seen.remove(&old);
            }
        }
    }
}

#[derive(Clone)]
enum Entry {
    Pending,
    Ready(Arc<[u8]>),
    /// Worth asking for again at the given time.
    Retry(String, Instant),
    Failed(String),
}

pub struct HttpImageLoader {
    cache_dir: PathBuf,
    runtime: tokio::runtime::Handle,
    entries: Arc<RwLock<HashMap<String, Entry>>>,
    http: Mutex<Option<HttpClient>>,
    slots: Arc<tokio::sync::Semaphore>,
}

impl HttpImageLoader {
    pub fn new(cache_dir: PathBuf, runtime: tokio::runtime::Handle) -> Self {
        Self {
            cache_dir,
            runtime,
            entries: Arc::default(),
            http: Mutex::new(None),
            slots: Arc::new(tokio::sync::Semaphore::new(PARALLEL)),
        }
    }

    fn cache_path(&self, uri: &str) -> PathBuf {
        self.cache_dir
            .join(hex::encode(Sha1::digest(uri.as_bytes())))
    }
}

impl BytesLoader for HttpImageLoader {
    fn id(&self) -> &str {
        egui::generate_loader_id!(HttpImageLoader)
    }

    fn load(&self, ctx: &egui::Context, uri: &str) -> BytesLoadResult {
        if !uri.starts_with("https://") {
            return Err(LoadError::NotSupported);
        }
        let known = self.entries.read().get(uri).cloned();
        let due = matches!(&known, Some(Entry::Retry(_, at)) if *at <= Instant::now());
        if let Some(entry) = known.filter(|_| !due) {
            return match entry {
                Entry::Pending => Ok(BytesPoll::Pending { size: None }),
                Entry::Ready(bytes) => Ok(BytesPoll::Ready {
                    size: None,
                    bytes: bytes.into(),
                    mime: None,
                }),
                Entry::Failed(e) | Entry::Retry(e, _) => Err(LoadError::Loading(e)),
            };
        }
        self.entries.write().insert(uri.to_owned(), Entry::Pending);

        let http = {
            let mut guard = self.http.lock().expect("http lock");
            if guard.is_none() {
                *guard = stearmh_steam::net::http_client().ok();
            }
            guard.clone()
        };
        let uri_owned = uri.to_owned();
        let path = self.cache_path(uri);
        let entries = self.entries.clone();
        let ctx = ctx.clone();
        let slots = self.slots.clone();
        self.runtime.spawn(async move {
            let result = fetch(http, &uri_owned, path, &slots).await;
            let entry = match result {
                Ok(bytes) => Entry::Ready(bytes.into()),
                Err(Failure::Final(e)) => Entry::Failed(e),
                Err(Failure::Passing(e)) => {
                    ctx.request_repaint_after(RETRY_AFTER + Duration::from_millis(50));
                    Entry::Retry(e, Instant::now() + RETRY_AFTER)
                }
            };
            entries.write().insert(uri_owned, entry);
            ctx.request_repaint();
        });
        Ok(BytesPoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        self.entries.write().remove(uri);
    }

    fn forget_all(&self) {
        self.entries.write().clear();
    }

    fn byte_size(&self) -> usize {
        self.entries
            .read()
            .values()
            .map(|e| match e {
                Entry::Ready(b) => b.len(),
                _ => 0,
            })
            .sum()
    }

    fn has_pending(&self) -> bool {
        self.entries
            .read()
            .values()
            .any(|e| matches!(e, Entry::Pending))
    }
}

#[derive(Debug)]
enum Failure {
    /// There is no such image.
    Final(String),
    /// The network or server had a problem.
    Passing(String),
}

async fn fetch(
    http: Option<HttpClient>,
    uri: &str,
    path: PathBuf,
    slots: &tokio::sync::Semaphore,
) -> Result<Vec<u8>, Failure> {
    if let Ok(bytes) = tokio::fs::read(&path).await {
        if is_image(&bytes) {
            return Ok(bytes);
        }
        // Left over from a cut-off download or an error page.
        let _ = tokio::fs::remove_file(&path).await;
    }
    let http = http.ok_or_else(|| Failure::Passing("HTTP client unavailable".into()))?;
    let mut attempt = 0;
    let bytes = loop {
        attempt += 1;
        let result = {
            let _slot = slots
                .acquire()
                .await
                .map_err(|e| Failure::Passing(e.to_string()))?;
            download(&http, uri).await
        };
        match result {
            Err(Failure::Passing(_)) if attempt < ATTEMPTS => {
                tokio::time::sleep(Duration::from_millis(400 << attempt)).await;
            }
            other => break other?,
        }
    };
    if let Some(parent) = path.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }
    let tmp = path.with_extension("tmp");
    if tokio::fs::write(&tmp, &bytes).await.is_ok() {
        let _ = tokio::fs::rename(&tmp, &path).await;
    }
    Ok(bytes)
}

async fn download(http: &HttpClient, uri: &str) -> Result<Vec<u8>, Failure> {
    let passing = |e: &dyn std::fmt::Display| Failure::Passing(e.to_string());
    let resp = http.get(uri).send().await.map_err(|e| passing(&e))?;
    let status = resp.status();
    if matches!(status.as_u16(), 400 | 403 | 404 | 410) {
        return Err(Failure::Final(format!("HTTP {status}")));
    }
    if !status.is_success() {
        return Err(Failure::Passing(format!("HTTP {status}")));
    }
    let bytes = resp.bytes().await.map_err(|e| passing(&e))?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(Failure::Final("image too large".into()));
    }
    if !is_image(&bytes) {
        return Err(Failure::Passing("not an image".into()));
    }
    Ok(bytes.to_vec())
}

/// Whether `bytes` start like a JPEG, PNG, GIF or WebP file.
fn is_image(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"\x89PNG")
        || bytes.starts_with(b"GIF8")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_images() {
        assert!(is_image(&[0xff, 0xd8, 0xff, 0xe0]));
        assert!(is_image(b"\x89PNG\r\n"));
        assert!(is_image(b"GIF89a"));
        assert!(is_image(b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(!is_image(b"<!DOCTYPE html>"));
        assert!(!is_image(b""));
    }

    #[test]
    fn a_failed_image_is_asked_for_again() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let loader = HttpImageLoader::new(std::env::temp_dir(), rt.handle().clone());
        let ctx = egui::Context::default();
        let uri = "https://invalid.invalid/a.png";
        let put = |e| loader.entries.write().insert(uri.to_owned(), e);
        put(Entry::Failed("404".into()));
        assert!(loader.load(&ctx, uri).is_err());
        put(Entry::Retry("reset".into(), Instant::now() + RETRY_AFTER));
        assert!(loader.load(&ctx, uri).is_err());
        put(Entry::Retry("reset".into(), Instant::now()));
        assert!(matches!(
            loader.load(&ctx, uri),
            Ok(BytesPoll::Pending { .. })
        ));
    }
}
