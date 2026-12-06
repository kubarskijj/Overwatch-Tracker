//! Hero portraits: fetched on first display, shrunk to 64×64 WebP, then served from disk.
//! The UI loads them through the app's `portrait` URI scheme, so the CSP never has to allow
//! a remote image host, and nothing is downloaded for heroes that are never shown.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use image::ImageFormat;
use image::imageops::FilterType;
use tokio::sync::{Mutex, Semaphore};

use crate::db::{self, Database};
use crate::error::AppError;
use crate::sources::ImageSource;

/// URI scheme the UI loads portraits from (registered in `lib.rs`).
pub const PORTRAIT_SCHEME: &str = "portrait";
/// Stored size; shown at 32 px, so it stays sharp on 2× displays (DESIGN.md).
pub const PORTRAIT_SIZE: u32 = 64;
/// The UI asks for every portrait of a board at once; the CDN gets at most this many requests
/// at a time (CLAUDE.md: rate-limit requests).
const MAX_PARALLEL_DOWNLOADS: usize = 4;
const CACHE_EXTENSION: &str = "webp";
/// A portrait being written; renamed to its final name once complete.
const PARTIAL_EXTENSION: &str = "part";

/// The `portraitUrl` the UI gets for a hero. WebView2 (Windows) serves custom schemes as
/// `http://<scheme>.localhost`, the other webviews as `<scheme>://localhost`.
pub fn portrait_url(hero_id: &str) -> String {
    if cfg!(windows) {
        format!("http://{PORTRAIT_SCHEME}.localhost/{hero_id}")
    } else {
        format!("{PORTRAIT_SCHEME}://localhost/{hero_id}")
    }
}

/// The hero id in a portrait request path (`"/ana"` → `"ana"`). Ids are lower-kebab-case;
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
pub fn to_portrait_webp(bytes: &[u8]) -> Result<Vec<u8>, AppError> {
    let image = image::load_from_memory(bytes)
        .map_err(|error| AppError::SourceFormat(format!("portrait is not an image: {error}")))?;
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
        }
    }

    /// WebP bytes of the hero's portrait. Unknown hero → `invalid-input`.
    pub async fn portrait(&self, hero_id: &str) -> Result<Vec<u8>, AppError> {
        let file = self.dir.join(format!("{hero_id}.{CACHE_EXTENSION}"));
        if let Ok(cached) = tokio::fs::read(&file).await {
            return Ok(cached);
        }
        let hero_lock = self.hero_lock(hero_id).await;
        let _downloading = hero_lock.lock().await;
        // Another request may have downloaded it while this one waited.
        if let Ok(cached) = tokio::fs::read(&file).await {
            return Ok(cached);
        }
        let webp = self.download(hero_id).await?;
        let partial = file.with_extension(format!(
            "{}.{PARTIAL_EXTENSION}",
            self.writes.fetch_add(1, Ordering::Relaxed)
        ));
        if let Err(error) = save(&file, &partial, &webp).await {
            // The image is fine; it is just downloaded again next run.
            log::warn!("cannot cache the portrait of {hero_id}: {error}");
        }
        Ok(webp)
    }

    async fn hero_lock(&self, hero_id: &str) -> Arc<Mutex<()>> {
        let mut locks = self.hero_locks.lock().await;
        Arc::clone(locks.entry(hero_id.to_owned()).or_default())
    }

    /// Fetches the hero's image and converts it to a portrait.
    async fn download(&self, hero_id: &str) -> Result<Vec<u8>, AppError> {
        let remote = self.remote_url(hero_id).await?;
        let downloaded = {
            let _permit = self
                .downloads
                .acquire()
                .await
                .map_err(|error| AppError::Internal(error.to_string()))?;
            self.source.fetch_image(&remote).await?
        };
        tokio::task::spawn_blocking(move || to_portrait_webp(&downloaded))
            .await
            .map_err(|error| AppError::Internal(format!("portrait task failed: {error}")))?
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
            if status != 0 {
                return Err(SourceError::Status(status));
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
    fn portrait_urls_use_the_app_scheme() {
        let url = portrait_url("ana");
        assert!(url.ends_with("/ana"));
        assert!(url.contains(PORTRAIT_SCHEME));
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
