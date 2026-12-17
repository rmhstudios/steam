//! Image fetching with an on-disk cache, plugged into egui's loader system.
//!
//! Any `https://` URI given to `egui::Image` is fetched once on the shared
//! async runtime, cached in the user's cache directory and decoded by
//! `egui_extras`. Only HTTPS is allowed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui::load::{BytesLoadResult, BytesLoader, BytesPoll, LoadError};
use eframe::egui::{self, mutex::RwLock};
use sha1::{Digest, Sha1};
use stearmh_steam::net::HttpClient;

const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone)]
enum Entry {
    Pending,
    Ready(Arc<[u8]>),
    Failed(String),
}

pub struct HttpImageLoader {
    cache_dir: PathBuf,
    runtime: tokio::runtime::Handle,
    entries: Arc<RwLock<HashMap<String, Entry>>>,
    http: Mutex<Option<HttpClient>>,
}

impl HttpImageLoader {
    pub fn new(cache_dir: PathBuf, runtime: tokio::runtime::Handle) -> Self {
        Self {
            cache_dir,
            runtime,
            entries: Arc::default(),
            http: Mutex::new(None),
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
        if let Some(entry) = self.entries.read().get(uri).cloned() {
            return match entry {
                Entry::Pending => Ok(BytesPoll::Pending { size: None }),
                Entry::Ready(bytes) => Ok(BytesPoll::Ready {
                    size: None,
                    bytes: bytes.into(),
                    mime: None,
                }),
                Entry::Failed(e) => Err(LoadError::Loading(e)),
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
        self.runtime.spawn(async move {
            let result = fetch(http, &uri_owned, path).await;
            let entry = match result {
                Ok(bytes) => Entry::Ready(bytes.into()),
                Err(e) => Entry::Failed(e),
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

async fn fetch(http: Option<HttpClient>, uri: &str, path: PathBuf) -> Result<Vec<u8>, String> {
    if let Ok(bytes) = tokio::fs::read(&path).await {
        return Ok(bytes);
    }
    let http = http.ok_or("HTTP client unavailable")?;
    let resp = http.get(uri).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("image too large".into());
    }
    if let Some(parent) = path.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }
    let tmp = path.with_extension("tmp");
    if tokio::fs::write(&tmp, &bytes).await.is_ok() {
        let _ = tokio::fs::rename(&tmp, &path).await;
    }
    Ok(bytes.to_vec())
}
