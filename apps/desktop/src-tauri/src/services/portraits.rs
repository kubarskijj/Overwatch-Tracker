//! Hero portraits: fetched on first display, shrunk to 64×64 WebP, then served from disk.
//! The UI loads them through the app's `portrait` URI scheme, so the CSP never has to allow
//! a remote image host, and nothing is downloaded for heroes that are never shown.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use image::ImageFormat;
use image::imageops::FilterType;
use tokio::sync::{Mutex, Semaphore};
use tokio::time::Instant;

use crate::db::{self, Database};
use crate::error::AppError;
use crate::sources::{ImageSource, RetryPolicy, with_retries};

/// URI scheme the UI loads portraits from (registered in `lib.rs`).
pub const PORTRAIT_SCHEME: &str = "portrait";
/// Stored size; shown at 32 px, so it stays sharp on 2× displays (DESIGN.md).
pub const PORTRAIT_SIZE: u32 = 64;
/// The UI asks for every portrait of a board at once; the CDN gets at most this many requests
/// at a time (CLAUDE.md: rate-limit requests).
const MAX_PARALLEL_DOWNLOADS: usize = 4;
const CACHE_EXTENSION: &str = "webp";
/// After a failed download, requests for the same image fail at once for this long, so map
/// switches do not hit the CDN again and again for a broken portrait.
const FAILED_PORTRAIT_COOLDOWN: Duration = Duration::from_secs(5 * 60);
/// Largest source image we decode. Portraits are a few hundred pixels; this only stops a
/// huge or decompression-bomb image from blowing the RAM budget.
const MAX_SOURCE_SIDE: u32 = 2048;
const MAX_DECODE_ALLOC: u64 = 32 * 1024 * 1024;
/// A portrait being written; renamed to its final name once complete.
const PARTIAL_EXTENSION: &str = "part";

/// Length of [`source_hash`] in hex digits.
const SOURCE_HASH_LEN: usize = 16;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// The `portraitUrl` the UI gets for a hero whose image is at `remote`. WebView2 (Windows)
/// serves custom schemes as `http://<scheme>.localhost`, the other webviews as
/// `<scheme>://localhost`. The `v` query names the source image, so a new image gets a new
/// URL and the webview's own cache never serves the old one.
pub fn portrait_url(hero_id: &str, remote: &str) -> String {
    let version = source_hash(remote);
    if cfg!(windows) {
        format!("http://{PORTRAIT_SCHEME}.localhost/{hero_id}?v={version}")
    } else {
        format!("{PORTRAIT_SCHEME}://localhost/{hero_id}?v={version}")
    }
}

/// FNV-1a of the source URL, as fixed-width hex. Stable across builds and Rust versions,
/// unlike `DefaultHasher`, so cached files keep their names after an update.
fn source_hash(remote: &str) -> String {
    let hash = remote.bytes().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    });
    format!("{hash:0width$x}", width = SOURCE_HASH_LEN)
}

/// Whether `name` is a cached portrait of `hero_id`, for any source image. Ids may contain
/// `-` (`soldier-76`), so the rest must be exactly a hash.
fn is_cache_file_of(name: &str, hero_id: &str) -> bool {
    name.strip_prefix(hero_id)
        .and_then(|rest| rest.strip_prefix('-'))
        .and_then(|rest| rest.strip_suffix(&format!(".{CACHE_EXTENSION}")))
        .is_some_and(|hash| {
            hash.len() == SOURCE_HASH_LEN && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

/// The hero id in a portrait request path (`"/ana"` → `"ana"`; the query is not part of
/// the path). Ids are lower-kebab-case;
/// anything else is refused, so a path can never leave the cache directory.
pub fn hero_id_from_path(path: &str) -> Option<&str> {
    let id = path.strip_prefix('/')?;
    let valid = !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    valid.then_some(id)
}

/// Any image the CDN serves, cropped to a centred square and shrunk to a 64×64 WebP.
/// Images over [`MAX_SOURCE_SIDE`] are refused.
pub fn to_portrait_webp(bytes: &[u8]) -> Result<Vec<u8>, AppError> {
    let not_an_image =
        |error: &dyn std::fmt::Display| AppError::SourceFormat(format!("bad portrait: {error}"));
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| not_an_image(&error))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SOURCE_SIDE);
    limits.max_image_height = Some(MAX_SOURCE_SIDE);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    reader.limits(limits);
    let image = reader.decode().map_err(|error| not_an_image(&error))?;
    let small = image.resize_to_fill(PORTRAIT_SIZE, PORTRAIT_SIZE, FilterType::Lanczos3);
    let mut webp = Vec::new();
    image::DynamicImage::ImageRgba8(small.to_rgba8())
        .write_to(&mut Cursor::new(&mut webp), ImageFormat::WebP)
        .map_err(|error| AppError::Internal(format!("cannot encode portrait: {error}")))?;
    Ok(webp)
}

/// Serves portraits from the disk cache, fetching the missing ones from `S`.
#[derive(Debug)]
pub struct Portraits<S> {
    db: Arc<Database>,
    source: S,
    dir: PathBuf,
    downloads: Semaphore,
    /// One lock per hero, so parallel requests for the same uncached hero download it once.
    hero_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    /// Makes every temporary file name unique.
    writes: AtomicU64,
    retry: RetryPolicy,
    /// When the download of a source URL last failed.
    failures: Mutex<HashMap<String, Instant>>,
}

impl<S: ImageSource + Sync> Portraits<S> {
    /// `dir` is created on the first download.
    pub fn new(db: Arc<Database>, source: S, dir: PathBuf) -> Self {
        Self {
            db,
            source,
            dir,
            downloads: Semaphore::new(MAX_PARALLEL_DOWNLOADS),
            hero_locks: Mutex::default(),
            writes: AtomicU64::new(0),
            retry: RetryPolicy::default(),
            failures: Mutex::default(),
        }
    }

    /// WebP bytes of the hero's portrait. Unknown hero → `invalid-input`; an image that failed
    /// less than [`FAILED_PORTRAIT_COOLDOWN`] ago → `rate-limited`, without a request.
    pub async fn portrait(&self, hero_id: &str) -> Result<Vec<u8>, AppError> {
        let remote = self.remote_url(hero_id).await?;
        let file = self.dir.join(format!(
            "{hero_id}-{}.{CACHE_EXTENSION}",
            source_hash(&remote)
        ));
        if let Some(cached) = read_cached(&file).await {
            return Ok(cached);
        }
        let hero_lock = self.hero_lock(hero_id).await;
        let _downloading = hero_lock.lock().await;
        // Another request may have downloaded it while this one waited.
        if let Some(cached) = read_cached(&file).await {
            return Ok(cached);
        }
        self.check_cooldown(&remote).await?;
        let webp = match self.download(&remote).await {
            Ok(webp) => webp,
            Err(error) => {
                self.failures
                    .lock()
                    .await
                    .insert(remote.clone(), Instant::now());
                return Err(error);
            }
        };
        let partial = file.with_extension(format!(
            "{}.{PARTIAL_EXTENSION}",
            self.writes.fetch_add(1, Ordering::Relaxed)
        ));
        match save(&file, &partial, &webp).await {
            Ok(()) => self.remove_older_versions(hero_id, &file).await,
            // The image is fine; it is just downloaded again next run.
            Err(error) => log::warn!("cannot cache the portrait of {hero_id}: {error}"),
        }
        Ok(webp)
    }

    async fn hero_lock(&self, hero_id: &str) -> Arc<Mutex<()>> {
        let mut locks = self.hero_locks.lock().await;
        Arc::clone(locks.entry(hero_id.to_owned()).or_default())
    }

    async fn check_cooldown(&self, remote: &str) -> Result<(), AppError> {
        let failures = self.failures.lock().await;
        let recent = failures
            .get(remote)
            .is_some_and(|failed| failed.elapsed() < FAILED_PORTRAIT_COOLDOWN);
        if recent {
            return Err(AppError::RateLimited);
        }
        Ok(())
    }

    /// Fetches the image at `remote`, retrying a busy CDN, and converts it to a portrait.
    async fn download(&self, remote: &str) -> Result<Vec<u8>, AppError> {
        let downloaded = {
            let _permit = self
                .downloads
                .acquire()
                .await
                .map_err(|error| AppError::Internal(error.to_string()))?;
            with_retries(&self.retry, || self.source.fetch_image(remote)).await?
        };
        tokio::task::spawn_blocking(move || to_portrait_webp(&downloaded))
            .await
            .map_err(|error| AppError::Internal(format!("portrait task failed: {error}")))?
    }

    /// Deletes the hero's cached portraits other than `current`: they came from an image
    /// the catalog no longer points at. Best effort; a leftover file is only wasted space.
    async fn remove_older_versions(&self, hero_id: &str, current: &Path) {
        let Ok(mut entries) = tokio::fs::read_dir(&self.dir).await else {
            return;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let name = entry.file_name();
            let is_old = path != current
                && name
                    .to_str()
                    .is_some_and(|name| is_cache_file_of(name, hero_id));
            if !is_old {
                continue;
            }
            if let Err(error) = tokio::fs::remove_file(&path).await {
                log::warn!("cannot remove the old portrait {path:?}: {error}");
            }
        }
    }

    async fn remote_url(&self, hero_id: &str) -> Result<String, AppError> {
        let id = hero_id.to_owned();
        let hero = self
            .db
            .with_blocking(move |connection| db::find_hero(connection, &id))
            .await?;
        hero.map(|hero| hero.portrait_url)
            .ok_or_else(|| AppError::InvalidInput(format!("unknown hero {hero_id:?}")))
    }
}

/// The cached portrait, if there is a usable one. Anything else is a miss, so the portrait
/// is downloaded again and the file overwritten: a missing file silently, and an unreadable,
/// empty or non-WebP one (a disk error, a write cut short outside our rename) with a warning.
async fn read_cached(file: &Path) -> Option<Vec<u8>> {
    let bytes = match tokio::fs::read(file).await {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            log::warn!("cannot read the cached portrait {file:?}: {error}");
            return None;
        }
    };
    // Reads only the header: cheap, and enough to catch empty or foreign files.
    if image::guess_format(&bytes).ok() != Some(ImageFormat::WebP) {
        log::warn!("the cached portrait {file:?} is not a WebP image; downloading it again");
        return None;
    }
    Some(bytes)
}

/// Writes through the temporary file `partial`, so a crash never leaves a half-written
/// portrait that would be served forever.
async fn save(file: &Path, partial: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let storage = |error: std::io::Error| AppError::Storage(format!("{file:?}: {error}"));
    if let Some(dir) = file.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(storage)?;
    }
    tokio::fs::write(partial, bytes).await.map_err(storage)?;
    tokio::fs::rename(partial, file).await.map_err(storage)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::services::seed_catalog;
    use crate::sources::SourceError;

    fn png(width: u32, height: u32) -> Result<Vec<u8>, image::ImageError> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([240, 100, 0, 255]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
        Ok(bytes)
    }

    /// Answers with the scripted statuses in order (0 = success), then with a PNG. Counts
    /// calls, and yields once per call so that a parallel request can run in between.
    #[derive(Default)]
    struct FakeImages {
        statuses: std::sync::Mutex<Vec<u16>>,
        calls: AtomicUsize,
    }

    impl FakeImages {
        fn new(statuses: &[u16]) -> Self {
            let mut statuses = statuses.to_vec();
            statuses.reverse();
            Self {
                statuses: std::sync::Mutex::new(statuses),
                ..Self::default()
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl ImageSource for FakeImages {
        async fn fetch_image(&self, _url: &str) -> Result<Vec<u8>, SourceError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
            let status = self.statuses.lock().map_or(0, |mut s| s.pop().unwrap_or(0));
            match status {
                0 => {}
                429 => return Err(SourceError::RateLimited { retry_after: None }),
                status => return Err(SourceError::Status(status)),
            }
            png(80, 80).map_err(|error| SourceError::Format(error.to_string()))
        }
    }

    /// A unique, empty cache directory per test.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ow-meta-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn portraits(dir: PathBuf, statuses: &[u16]) -> Result<Portraits<FakeImages>, AppError> {
        let db = Database::open_in_memory()?;
        db.with(seed_catalog)?;
        Ok(Portraits::new(Arc::new(db), FakeImages::new(statuses), dir))
    }

    fn clean_up(dir: &Path) -> Result<(), AppError> {
        std::fs::remove_dir_all(dir).map_err(|error| AppError::Storage(error.to_string()))
    }

    #[test]
    fn shrinks_any_image_to_a_square_webp() -> Result<(), Box<dyn std::error::Error>> {
        let webp = to_portrait_webp(&png(200, 120)?)?;
        assert_eq!(image::guess_format(&webp)?, ImageFormat::WebP);
        let decoded = image::load_from_memory(&webp)?;
        assert_eq!(
            (decoded.width(), decoded.height()),
            (PORTRAIT_SIZE, PORTRAIT_SIZE)
        );
        Ok(())
    }

    #[test]
    fn rejects_bytes_that_are_not_an_image() {
        let result = to_portrait_webp(b"<html>not found</html>");
        assert!(matches!(result, Err(AppError::SourceFormat(_))));
    }

    #[test]
    fn refuses_a_huge_image() -> Result<(), image::ImageError> {
        let result = to_portrait_webp(&png(MAX_SOURCE_SIDE + 1, 4)?);
        assert!(matches!(result, Err(AppError::SourceFormat(_))));
        Ok(())
    }

    #[test]
    fn reads_hero_ids_from_request_paths() {
        assert_eq!(hero_id_from_path("/ana"), Some("ana"));
        assert_eq!(hero_id_from_path("/soldier-76"), Some("soldier-76"));
        for bad in [
            "",
            "/",
            "ana",
            "/Ana",
            "/../ana",
            "/a/b",
            "/ana.webp",
            "/%2e%2e",
        ] {
            assert_eq!(hero_id_from_path(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn portrait_urls_use_the_app_scheme_and_name_the_source() {
        let url = portrait_url("ana", "https://cdn.example/ana.png");
        assert!(url.contains(PORTRAIT_SCHEME));
        assert!(url.contains("/ana?v="));
        assert_ne!(url, portrait_url("ana", "https://cdn.example/ana-v2.png"));
    }

    #[test]
    fn source_hash_is_fnv1a_and_fixed_width() {
        // Known FNV-1a 64 values, so the hash cannot drift between builds.
        assert_eq!(source_hash(""), "cbf29ce484222325");
        assert_eq!(source_hash("a"), "af63dc4c8601ec8c");
    }

    #[test]
    fn recognizes_cache_files_of_one_hero() {
        let hash = source_hash("x");
        assert!(is_cache_file_of(&format!("ana-{hash}.webp"), "ana"));
        assert!(is_cache_file_of(
            &format!("soldier-76-{hash}.webp"),
            "soldier-76"
        ));
        assert!(!is_cache_file_of(
            &format!("soldier-76-{hash}.webp"),
            "soldier"
        ));
        assert!(!is_cache_file_of(&format!("ana-{hash}.0.part"), "ana"));
        assert!(!is_cache_file_of("ana-old.webp", "ana"));
    }

    #[tokio::test]
    async fn downloads_once_then_serves_from_disk() -> Result<(), AppError> {
        let dir = temp_dir("portrait-cache");
        let portraits = portraits(dir.clone(), &[])?;
        let downloaded = portraits.portrait("ana").await?;
        assert_eq!(portraits.portrait("ana").await?, downloaded);
        assert_eq!(portraits.source.calls(), 1);
        clean_up(&dir)
    }

    fn cached_files(dir: &Path) -> Result<Vec<String>, AppError> {
        let entries =
            std::fs::read_dir(dir).map_err(|error| AppError::Storage(error.to_string()))?;
        Ok(entries
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect())
    }

    fn point_ana_at(portraits: &Portraits<FakeImages>, remote: &str) -> Result<(), AppError> {
        portraits.db.with(|connection| {
            let mut ana = db::find_hero(connection, "ana")?
                .ok_or_else(|| AppError::Internal("ana is not seeded".into()))?;
            ana.portrait_url = remote.to_owned();
            db::upsert_heroes(connection, &[ana])
        })
    }

    #[tokio::test]
    async fn a_new_source_image_is_downloaded_and_replaces_the_old_one() -> Result<(), AppError> {
        let dir = temp_dir("portrait-changed");
        let portraits = portraits(dir.clone(), &[])?;
        portraits.portrait("ana").await?;
        let before = cached_files(&dir)?;
        point_ana_at(&portraits, "https://cdn.example/ana-new.png")?;
        portraits.portrait("ana").await?;
        let after = cached_files(&dir)?;
        assert_eq!(portraits.source.calls(), 2);
        assert_eq!((before.len(), after.len()), (1, 1));
        assert_ne!(before, after);
        assert_eq!(
            after,
            [format!(
                "ana-{}.webp",
                source_hash("https://cdn.example/ana-new.png")
            )]
        );
        clean_up(&dir)
    }

    #[tokio::test]
    async fn an_empty_or_corrupt_cached_file_is_downloaded_again() -> Result<(), AppError> {
        let dir = temp_dir("portrait-corrupt");
        let portraits = portraits(dir.clone(), &[])?;
        portraits.portrait("ana").await?;
        let [file] = cached_files(&dir)?.try_into().map_err(|files| {
            AppError::Internal(format!("expected one cached file, got {files:?}"))
        })?;
        let file = dir.join(file);
        for (calls, broken) in [(2, &b""[..]), (3, &b"<html>oops</html>"[..])] {
            std::fs::write(&file, broken).map_err(|error| AppError::Storage(error.to_string()))?;
            let webp = portraits.portrait("ana").await?;
            assert_eq!(image::guess_format(&webp).ok(), Some(ImageFormat::WebP));
            assert_eq!(portraits.source.calls(), calls);
            let rewritten =
                std::fs::read(&file).map_err(|error| AppError::Storage(error.to_string()))?;
            assert_eq!(rewritten, webp);
        }
        clean_up(&dir)
    }

    #[tokio::test(start_paused = true)]
    async fn retries_a_busy_source() -> Result<(), AppError> {
        let dir = temp_dir("portrait-busy");
        let portraits = portraits(dir.clone(), &[503, 429])?;
        portraits.portrait("ana").await?;
        assert_eq!(portraits.source.calls(), 3);
        clean_up(&dir)
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_portrait_waits_for_the_cooldown() -> Result<(), AppError> {
        let dir = temp_dir("portrait-failed");
        let portraits = portraits(dir.clone(), &[404])?;
        assert!(matches!(
            portraits.portrait("ana").await,
            Err(AppError::SourceFormat(_))
        ));
        assert!(matches!(
            portraits.portrait("ana").await,
            Err(AppError::RateLimited)
        ));
        assert_eq!(portraits.source.calls(), 1);
        assert!(!dir.exists(), "a failed portrait must not be cached");
        tokio::time::advance(FAILED_PORTRAIT_COOLDOWN).await;
        portraits.portrait("ana").await?;
        assert_eq!(portraits.source.calls(), 2);
        clean_up(&dir)
    }

    #[tokio::test]
    async fn parallel_requests_download_a_portrait_once() -> Result<(), AppError> {
        let dir = temp_dir("portrait-parallel");
        let portraits = portraits(dir.clone(), &[])?;
        let (first, second) = tokio::join!(portraits.portrait("ana"), portraits.portrait("ana"));
        assert_eq!(first?, second?);
        assert_eq!(portraits.source.calls(), 1);
        clean_up(&dir)
    }

    #[tokio::test]
    async fn serves_the_portrait_when_it_cannot_be_cached() -> Result<(), AppError> {
        // A file where the cache directory should be: every write fails.
        let dir = temp_dir("portrait-unwritable");
        std::fs::write(&dir, b"").map_err(|error| AppError::Storage(error.to_string()))?;
        let webp = portraits(dir.clone(), &[])?.portrait("ana").await?;
        assert_eq!(image::guess_format(&webp).ok(), Some(ImageFormat::WebP));
        std::fs::remove_file(&dir).map_err(|error| AppError::Storage(error.to_string()))
    }

    #[tokio::test]
    async fn an_unknown_hero_is_invalid_input() -> Result<(), AppError> {
        let portraits = portraits(temp_dir("portrait-unknown"), &[])?;
        let result = portraits.portrait("nobody").await;
        assert!(matches!(result, Err(AppError::InvalidInput(_))));
        assert_eq!(portraits.source.calls(), 0);
        Ok(())
    }
}
