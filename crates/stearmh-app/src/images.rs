//! Image fetching with an on-disk cache, plugged into egui's loader system.
//!
//! Any `https://` URI given to `egui::Image` is fetched on the shared async
//! runtime, cached in the user's cache directory and decoded by
//! `egui_extras`. Only HTTPS is allowed.
//!
//! A library can ask for thousands of images at once, so downloads are
//! limited to a few at a time, and one that fails for a passing reason is
//! tried again. Only a clear "no such image" is final.
//!
//! Files are kept by picture, not by address: Steam serves the same file from
//! several hosts, and adds a time stamp that changes whenever anything about
//! a game does. A picture with a new stamp is only downloaded again if the
//! server says that it changed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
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
/// Texture memory used before the pictures unseen the longest are dropped.
const MAX_TEXTURE_BYTES: u64 = 700 * 1024 * 1024;

/// Fingerprints of the pictures loaded so far, by address.
static PRINTS: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(Mutex::default);

/// Whether two addresses gave exactly the same picture.
pub fn same_picture(a: &str, b: &str) -> bool {
    let prints = PRINTS.lock().expect("prints lock");
    match (prints.get(a), prints.get(b)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn remember_print(uri: &str, bytes: &[u8]) {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    PRINTS
        .lock()
        .expect("prints lock")
        .insert(uri.to_owned(), h.finish());
}

/// Records that `uri` is in use, and frees the textures of images that have
/// not been for a long time, so scrolling a big library does not fill memory.
pub fn touch(ctx: &egui::Context, uri: &str, size: egui::Vec2) {
    #[derive(Default)]
    struct Used {
        /// Last frame and size in memory.
        seen: HashMap<String, (u64, u64)>,
        total: u64,
    }
    type Shared = Arc<Mutex<Used>>;
    let frame = ctx.cumulative_frame_nr();
    let used: Shared = ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Shared>(egui::Id::unique("images-seen"))
            .clone()
    });
    let Ok(mut used) = used.lock() else { return };
    if let Some((last, _)) = used.seen.get_mut(uri) {
        *last = frame;
        return;
    }
    let bytes = (size.x * size.y) as u64 * 4;
    used.seen.insert(uri.to_owned(), (frame, bytes));
    used.total += bytes;
    if used.total <= MAX_TEXTURE_BYTES {
        return;
    }
    let mut by_age: Vec<(u64, String)> = used
        .seen
        .iter()
        // Never drop what was just drawn.
        .filter(|(_, (last, _))| last + 2 < frame)
        .map(|(u, (last, _))| (*last, u.clone()))
        .collect();
    by_age.sort_unstable();
    for (_, old) in by_age {
        if used.total <= MAX_TEXTURE_BYTES / 5 * 4 {
            break;
        }
        ctx.forget_image(&old);
        if let Some((_, bytes)) = used.seen.remove(&old) {
            used.total -= bytes;
        }
    }
}

/// Splits an address into the picture it names and the stamp of its version.
fn picture_key(uri: &str) -> (String, Option<&str>) {
    let (base, query) = uri.split_once('?').unwrap_or((uri, ""));
    let rest = base.strip_prefix("https://").unwrap_or(base);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let steam = host == "steamstatic.com" || host.ends_with(".steamstatic.com");
    if !steam {
        return (uri.to_owned(), None);
    }
    // `shared.fastly.steamstatic.com` and `shared.akamai.steamstatic.com` are
    // the same place, and so are the old and new homes of store artwork.
    let service = host.split('.').next().unwrap_or_default();
    let key = match path.split_once("steam/apps/") {
        Some((before, file)) if before.is_empty() || before == "store_item_assets/" => {
            format!("steam-app/{file}")
        }
        _ => format!("{service}/{path}"),
    };
    match query.strip_prefix("t=") {
        Some(t) if !t.contains('&') => (key, Some(t)),
        _ if query.is_empty() => (key, None),
        _ => (format!("{key}?{query}"), None),
    }
}

/// Whether the file's own address changes with its contents.
fn names_its_contents(key: &str) -> bool {
    key.split(['/', '.'])
        .any(|part| part.len() == 40 && part.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What is known about a file in the cache, kept next to it.
#[derive(Default, PartialEq, Debug)]
struct Note {
    /// The stamp it was last checked for.
    stamp: String,
    etag: String,
}

impl Note {
    fn read(text: &str) -> Self {
        let mut lines = text.lines();
        Self {
            stamp: lines.next().unwrap_or_default().to_owned(),
            etag: lines.next().unwrap_or_default().to_owned(),
        }
    }

    fn text(&self) -> String {
        format!("{}\n{}\n", self.stamp, self.etag)
    }
}

#[derive(Clone)]
enum Entry {
    Pending,
    Ready(Arc<[u8]>),
    /// Worth asking for again at the given time.
    Retry(String, Instant),
    /// Being asked for again; still counts as failed until it is here.
    Retrying(String),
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

    fn cache_path(&self, key: &str) -> PathBuf {
        self.cache_dir
            .join(hex::encode(Sha1::digest(key.as_bytes())))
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
                Entry::Failed(e) | Entry::Retry(e, _) | Entry::Retrying(e) => {
                    Err(LoadError::Loading(e))
                }
            };
        }
        let (entry, answer) = match self.entries.read().get(uri) {
            Some(Entry::Retry(e, _)) => (
                Entry::Retrying(e.clone()),
                Err(LoadError::Loading(e.clone())),
            ),
            _ => (Entry::Pending, Ok(BytesPoll::Pending { size: None })),
        };
        self.entries.write().insert(uri.to_owned(), entry);

        let http = {
            let mut guard = self.http.lock().expect("http lock");
            if guard.is_none() {
                *guard = stearmh_steam::net::http_client().ok();
            }
            guard.clone()
        };
        let uri_owned = uri.to_owned();
        let (key, stamp) = picture_key(uri);
        let file = CacheFile {
            path: self.cache_path(&key),
            // Where versions before this one kept it.
            old: self.cache_path(uri),
            stamp: stamp
                .filter(|_| !names_its_contents(&key))
                .map(str::to_owned),
        };
        let entries = self.entries.clone();
        let ctx = ctx.clone();
        let slots = self.slots.clone();
        self.runtime.spawn(async move {
            let result = fetch(http, &uri_owned, file, &slots).await;
            let entry = match result {
                Ok(bytes) => {
                    remember_print(&uri_owned, &bytes);
                    Entry::Ready(bytes.into())
                }
                Err(Failure::Final(e)) => Entry::Failed(e),
                Err(Failure::Passing(e)) => {
                    ctx.request_repaint_after(RETRY_AFTER + Duration::from_millis(50));
                    Entry::Retry(e, Instant::now() + RETRY_AFTER)
                }
            };
            entries.write().insert(uri_owned, entry);
            ctx.request_repaint();
        });
        answer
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
            .any(|e| matches!(e, Entry::Pending | Entry::Retrying(_)))
    }
}

#[derive(Debug)]
enum Failure {
    /// There is no such image.
    Final(String),
    /// The network or server had a problem.
    Passing(String),
}

struct CacheFile {
    path: PathBuf,
    old: PathBuf,
    /// The version asked for, if the address can stand for several.
    stamp: Option<String>,
}

impl CacheFile {
    fn note(&self) -> PathBuf {
        self.path.with_extension("note")
    }

    async fn read(&self) -> Option<Vec<u8>> {
        if self.old != self.path && !tokio::fs::try_exists(&self.path).await.unwrap_or(false) {
            let _ = tokio::fs::rename(&self.old, &self.path).await;
        }
        let bytes = tokio::fs::read(&self.path).await.ok()?;
        if is_image(&bytes) {
            return Some(bytes);
        }
        // Left over from a cut-off download or an error page.
        let _ = tokio::fs::remove_file(&self.path).await;
        None
    }

    async fn write(&self, bytes: &[u8]) {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        if let Some(parent) = self.path.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        // Two addresses of one picture may arrive at the same time.
        let n = NUMBER.fetch_add(1, Ordering::Relaxed);
        let tmp = self.path.with_extension(format!("tmp{n}"));
        if tokio::fs::write(&tmp, bytes).await.is_ok() {
            let _ = tokio::fs::rename(&tmp, &self.path).await;
        }
    }

    async fn write_note(&self, etag: String) {
        let note = Note {
            stamp: self.stamp.clone().unwrap_or_default(),
            etag,
        };
        let _ = tokio::fs::write(self.note(), note.text()).await;
    }
}

async fn fetch(
    http: Option<HttpClient>,
    uri: &str,
    file: CacheFile,
    slots: &tokio::sync::Semaphore,
) -> Result<Vec<u8>, Failure> {
    let have = file.read().await;
    let mut etag = String::new();
    if let Some(bytes) = &have {
        let Some(stamp) = &file.stamp else {
            return Ok(bytes.clone());
        };
        let note = tokio::fs::read_to_string(file.note())
            .await
            .map(|t| Note::read(&t))
            .unwrap_or_default();
        if note.stamp == *stamp {
            return Ok(bytes.clone());
        }
        etag = note.etag;
    }
    let result = match http {
        Some(http) => download_patiently(&http, uri, &etag, slots).await,
        None => Err(Failure::Passing("HTTP client unavailable".into())),
    };
    match (result, have) {
        (Ok(Answer::Picture(bytes, etag)), _) => {
            file.write(&bytes).await;
            file.write_note(etag).await;
            Ok(bytes)
        }
        (Ok(Answer::Unchanged), Some(bytes)) => {
            file.write_note(etag).await;
            Ok(bytes)
        }
        (Ok(Answer::Unchanged), None) => Err(Failure::Passing("nothing to reuse".into())),
        // An earlier version beats none.
        (Err(Failure::Passing(_)), Some(bytes)) => Ok(bytes),
        (Err(e), _) => Err(e),
    }
}

enum Answer {
    /// The picture and its tag.
    Picture(Vec<u8>, String),
    /// It is still the one with the tag.
    Unchanged,
}

async fn download_patiently(
    http: &HttpClient,
    uri: &str,
    etag: &str,
    slots: &tokio::sync::Semaphore,
) -> Result<Answer, Failure> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let result = {
            let _slot = slots
                .acquire()
                .await
                .map_err(|e| Failure::Passing(e.to_string()))?;
            download(http, uri, etag).await
        };
        match result {
            Err(Failure::Passing(_)) if attempt < ATTEMPTS => {
                tokio::time::sleep(Duration::from_millis(400 << attempt)).await;
            }
            other => return other,
        }
    }
}

async fn download(http: &HttpClient, uri: &str, etag: &str) -> Result<Answer, Failure> {
    let passing = |e: &dyn std::fmt::Display| Failure::Passing(e.to_string());
    let mut request = http.get(uri);
    if !etag.is_empty() {
        request = request.header("If-None-Match", etag);
    }
    let resp = request.send().await.map_err(|e| passing(&e))?;
    let status = resp.status();
    if status.as_u16() == 304 && !etag.is_empty() {
        return Ok(Answer::Unchanged);
    }
    if matches!(status.as_u16(), 400 | 403 | 404 | 410) {
        return Err(Failure::Final(format!("HTTP {status}")));
    }
    if !status.is_success() {
        return Err(Failure::Passing(format!("HTTP {status}")));
    }
    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let bytes = resp.bytes().await.map_err(|e| passing(&e))?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(Failure::Final("image too large".into()));
    }
    if !is_image(&bytes) {
        return Err(Failure::Passing("not an image".into()));
    }
    Ok(Answer::Picture(bytes.to_vec(), etag))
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
        assert!(!loader.has_pending());
        // It keeps counting as failed meanwhile, so what stands in for it
        // does not come and go.
        assert!(loader.load(&ctx, uri).is_err());
        assert!(loader.has_pending());
    }

    #[test]
    fn one_picture_is_kept_once() {
        let hash = "a58588d857b8683f8065e55f97ab82ad8a945c51";
        let old = "https://cdn.cloudflare.steamstatic.com/steam/apps/620/logo.png";
        let new = "https://shared.steamstatic.com/store_item_assets/steam/apps/620/logo.png?t=17";
        assert_eq!(picture_key(old).0, picture_key(new).0);
        assert_eq!(picture_key(new).1, Some("17"));
        assert_eq!(
            picture_key("https://shared.fastly.steamstatic.com/community_assets/images/a.jpg"),
            picture_key("https://shared.akamai.steamstatic.com/community_assets/images/a.jpg"),
        );
        assert!(!names_its_contents(&picture_key(new).0));
        assert!(names_its_contents(&format!(
            "steam-app/620/{hash}/header.jpg"
        )));
        // Elsewhere the whole address counts.
        let ugc = "https://images.steamusercontent.com/ugc/1/A/?imw=150";
        assert_eq!(picture_key(ugc), (ugc.to_owned(), None));
        assert_ne!(
            picture_key("https://community.steamstatic.com/a.png?v=1").0,
            picture_key("https://community.steamstatic.com/a.png?v=2").0
        );
        let note = Note {
            stamp: "17".into(),
            etag: "\"5d-3\"".into(),
        };
        assert_eq!(Note::read(&note.text()), note);
    }

    #[test]
    fn a_kept_picture_needs_no_network() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let dir = std::env::temp_dir().join(format!("stearmh-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = b"\x89PNG picture".to_vec();
        let file = |stamp: Option<&str>| CacheFile {
            path: dir.join("new"),
            old: dir.join("old"),
            stamp: stamp.map(str::to_owned),
        };
        // Moved over from the place earlier versions used.
        std::fs::write(dir.join("old"), &png).unwrap();
        let slots = tokio::sync::Semaphore::new(1);
        let get = |f| rt.block_on(fetch(None, "https://x/", f, &slots)).unwrap();
        assert_eq!(get(file(None)), png);
        assert!(!dir.join("old").exists());
        // A newer stamp cannot be checked offline; the picture is still good.
        assert_eq!(get(file(Some("2"))), png);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn equal_pictures_are_recognised() {
        remember_print("https://t/a", b"one");
        remember_print("https://t/b", b"one");
        remember_print("https://t/c", b"two");
        assert!(same_picture("https://t/a", "https://t/b"));
        assert!(!same_picture("https://t/a", "https://t/c"));
        assert!(!same_picture("https://t/a", "https://t/unknown"));
    }
}
