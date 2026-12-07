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
use tokio::io::AsyncWriteExt;
use tokio::sync::{Mutex, Semaphore};
use tokio::time::Instant;

use crate::db::{self, Database};
use crate::error::{AppError, ErrorKind};
use crate::sources::{ImageSource, RetryPolicy, SourceError, with_retries};

/// URI scheme the UI loads portraits from (registered in `lib.rs`).
pub const PORTRAIT_SCHEME: &str = "portrait";
/// Stored size; shown at 32 px, so it stays sharp on 2× displays (DESIGN.md).
pub const PORTRAIT_SIZE: u32 = 64;
/// The UI asks for every portrait of a board at once; the CDN gets at most this many requests
/// at a time (CLAUDE.md: rate-limit requests).
const MAX_PARALLEL_DOWNLOADS: usize = 4;
const CACHE_EXTENSION: &str = "webp";
/// After the CDN refuses an image or sends one we cannot use, requests for it fail at once
/// for this long, so map switches do not hit the CDN again and again for a broken portrait.
const FAILED_PORTRAIT_COOLDOWN: Duration = Duration::from_secs(5 * 60);
/// After a download fails for lack of network, requests for that image fail at once for this
/// long: short, so portraits come back soon after the network does (the app may start before
/// Wi-Fi connects), but long enough that map switches while offline do not retry every image.
const OFFLINE_PORTRAIT_COOLDOWN: Duration = Duration::from_secs(30);
/// Largest source image we decode. Portraits are a few hundred pixels; this only stops a
/// huge or decompression-bomb image from blowing the RAM budget.
const MAX_SOURCE_SIDE: u32 = 2048;
const MAX_DECODE_ALLOC: u64 = 32 * 1024 * 1024;
/// A portrait being written; renamed to its final name once complete.
const PARTIAL_EXTENSION: &str = "part";
/// A WebP file starts with `RIFF`, then the size of the rest of the file (little-endian u32).
const RIFF_HEADER_LEN: usize = 8;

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

fn is_source_hash(text: &str) -> bool {
    text.len() == SOURCE_HASH_LEN && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The part of `name` between `<hero_id>-` and `.<extension>`. Ids may contain `-`
/// (`soldier-76`), so callers check that this part is exactly what they expect.
fn file_stem_of<'a>(name: &'a str, hero_id: &str, extension: &str) -> Option<&'a str> {
    name.strip_prefix(hero_id)?
        .strip_prefix('-')?
        .strip_suffix(extension)?
        .strip_suffix('.')
}

/// Whether `name` is a cached portrait of `hero_id`, for any source image.
fn is_cache_file_of(name: &str, hero_id: &str) -> bool {
    file_stem_of(name, hero_id, CACHE_EXTENSION).is_some_and(is_source_hash)
}

/// Whether `name` is a temporary file of `hero_id` (`<hero>-<hash>.<n>.part`), left behind
/// when a write was cut short.
fn is_partial_file_of(name: &str, hero_id: &str) -> bool {
    file_stem_of(name, hero_id, PARTIAL_EXTENSION)
        .and_then(|stem| stem.split_once('.'))
        .is_some_and(|(hash, write)| {
            is_source_hash(hash) && !write.is_empty() && write.bytes().all(|b| b.is_ascii_digit())
        })
}

/// How long a failed download blocks the image: [`FAILED_PORTRAIT_COOLDOWN`] when the CDN
/// refused it or sent something unusable, [`OFFLINE_PORTRAIT_COOLDOWN`] when there was no
/// network. A local failure says nothing about the image, so the next request tries again.
fn cooldown_for(error: &AppError) -> Option<Duration> {
    match error.kind() {
        ErrorKind::RateLimited | ErrorKind::SourceUnavailable | ErrorKind::SourceFormat => {
            Some(FAILED_PORTRAIT_COOLDOWN)
        }
        ErrorKind::Network => Some(OFFLINE_PORTRAIT_COOLDOWN),
        _ => None,
    }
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

/// A hero portrait and the [`source_hash`] of the image it was made from: the `v` that its
/// current `portraitUrl` carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portrait {
    pub webp: Vec<u8>,
    pub version: String,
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
    /// Source URLs whose last download failed, and until when they are not requested again.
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

    /// The hero's portrait. Unknown hero → `invalid-input`; an image whose download failed
    /// less than its [`cooldown_for`] ago → `rate-limited`, without a request.
    pub async fn portrait(&self, hero_id: &str) -> Result<Portrait, AppError> {
        let remote = self.remote_url(hero_id).await?;
        let version = source_hash(&remote);
        let file = self
            .dir
            .join(format!("{hero_id}-{version}.{CACHE_EXTENSION}"));
        if let Some(webp) = read_cached(&file).await {
            return Ok(Portrait { webp, version });
        }
        let hero_lock = self.hero_lock(hero_id).await;
        let _downloading = hero_lock.lock().await;
        // Another request may have downloaded it while this one waited.
        let webp = match read_cached(&file).await {
            Some(webp) => webp,
            None => self.download_and_cache(hero_id, &remote, &file).await?,
        };
        Ok(Portrait { webp, version })
    }

    /// Downloads the portrait into `file`. Called with the hero's lock held, so no other
    /// write for this hero runs at the same time.
    async fn download_and_cache(
        &self,
        hero_id: &str,
        remote: &str,
        file: &Path,
    ) -> Result<Vec<u8>, AppError> {
        self.check_cooldown(remote).await?;
        let webp = match self.download(remote).await {
            Ok(webp) => webp,
            Err(error) => {
                self.note_failure(remote, &error).await;
                return Err(error);
            }
        };
        let partial = file.with_extension(format!(
            "{}.{PARTIAL_EXTENSION}",
            self.writes.fetch_add(1, Ordering::Relaxed)
        ));
        match save(file, &partial, &webp).await {
            Ok(()) => self.remove_stale_files(hero_id, file).await,
            // The image is fine; it is just downloaded again next run.
            Err(error) => log::warn!("cannot cache the portrait of {hero_id}: {error}"),
        }
        Ok(webp)
    }

    async fn hero_lock(&self, hero_id: &str) -> Arc<Mutex<()>> {
        let mut locks = self.hero_locks.lock().await;
        Arc::clone(locks.entry(hero_id.to_owned()).or_default())
    }

    async fn note_failure(&self, remote: &str, error: &AppError) {
        if let Some(cooldown) = cooldown_for(error) {
            let mut failures = self.failures.lock().await;
            failures.insert(remote.to_owned(), Instant::now() + cooldown);
        }
    }

    async fn check_cooldown(&self, remote: &str) -> Result<(), AppError> {
        let failures = self.failures.lock().await;
        let blocked = failures
            .get(remote)
            .is_some_and(|until| Instant::now() < *until);
        if blocked {
            return Err(AppError::RateLimited);
        }
        Ok(())
    }

    /// Fetches the image at `remote`, retrying a busy CDN, and converts it to a portrait.
    async fn download(&self, remote: &str) -> Result<Vec<u8>, AppError> {
        let downloaded = with_retries(&self.retry, || self.fetch_once(remote)).await?;
        tokio::task::spawn_blocking(move || to_portrait_webp(&downloaded))
            .await
            .map_err(|error| AppError::Internal(format!("portrait task failed: {error}")))?
    }

    /// One request, holding a download slot only while it runs and not through the retry
    /// backoff, so a throttled hero does not hold up the rest of the board.
    async fn fetch_once(&self, remote: &str) -> Result<Vec<u8>, SourceError> {
        // The semaphore is never closed, so this cannot fail; if it ever did, downloading
        // without a slot is better than no portrait.
        let _slot = self.downloads.acquire().await.ok();
        self.source.fetch_image(remote).await
    }

    /// Deletes the hero's files other than `current`: portraits of an image the catalog no
    /// longer points at, and temporary files of writes that were cut short. Called with the
    /// hero's lock held, so none of them is being written. Best effort; a leftover file is
    /// only wasted space.
    async fn remove_stale_files(&self, hero_id: &str, current: &Path) {
        let Ok(mut entries) = tokio::fs::read_dir(&self.dir).await else {
            return;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let name = entry.file_name();
            let is_stale = path != current
                && name.to_str().is_some_and(|name| {
                    is_cache_file_of(name, hero_id) || is_partial_file_of(name, hero_id)
                });
            if !is_stale {
                continue;
            }
            if let Err(error) = tokio::fs::remove_file(&path).await {
                log::warn!("cannot remove the stale portrait file {path:?}: {error}");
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
/// empty, non-WebP or truncated one (a disk error, a write cut short) with a warning.
async fn read_cached(file: &Path) -> Option<Vec<u8>> {
    let bytes = match tokio::fs::read(file).await {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            log::warn!("cannot read the cached portrait {file:?}: {error}");
            return None;
        }
    };
    if !is_complete_webp(&bytes) {
        log::warn!("the cached portrait {file:?} is not a whole WebP image; downloading it again");
        return None;
    }
    Some(bytes)
}

/// Reads only the header: cheap, and enough to catch empty, foreign and truncated files,
/// since the RIFF header records the length the file should have.
fn is_complete_webp(bytes: &[u8]) -> bool {
    let riff_size = bytes
        .get(4..RIFF_HEADER_LEN)
        .and_then(|size| <[u8; 4]>::try_from(size).ok())
        .map(u32::from_le_bytes)
        .and_then(|size| usize::try_from(size).ok());
    image::guess_format(bytes).ok() == Some(ImageFormat::WebP)
        && riff_size.is_some_and(|size| size.checked_add(RIFF_HEADER_LEN) == Some(bytes.len()))
}

/// Writes through the temporary file `partial`, so a crash never leaves a half-written
/// portrait that would be served forever. A failed write removes `partial` again.
async fn save(file: &Path, partial: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let storage = |error: std::io::Error| AppError::Storage(format!("{file:?}: {error}"));
    if let Some(dir) = file.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(storage)?;
    }
    let written = async {
        write_synced(partial, bytes).await?;
        tokio::fs::rename(partial, file).await
    }
    .await;
    if written.is_err() {
        // Best effort: if this fails too, the next download's cleanup removes the file.
        let _ = tokio::fs::remove_file(partial).await;
    }
    written.map_err(storage)
}

/// Flushed to disk before the rename: otherwise a power cut can leave the final name on a
/// file whose tail was never written.
async fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = tokio::fs::File::create(path).await?;
    file.write_all(bytes).await?;
    file.sync_all().await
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

    #[test]
    fn recognizes_partial_files_of_one_hero() {
        let hash = source_hash("x");
        assert!(is_partial_file_of(&format!("ana-{hash}.0.part"), "ana"));
        assert!(is_partial_file_of(
            &format!("soldier-76-{hash}.12.part"),
            "soldier-76"
        ));
        assert!(!is_partial_file_of(
            &format!("soldier-76-{hash}.0.part"),
            "soldier"
        ));
        assert!(!is_partial_file_of(&format!("ana-{hash}.webp"), "ana"));
        assert!(!is_partial_file_of(&format!("ana-{hash}..part"), "ana"));
        assert!(!is_partial_file_of("ana-old.0.part", "ana"));
    }

    #[test]
    fn a_refused_image_waits_long_an_offline_one_briefly_a_local_failure_not_at_all() {
        let refused = Some(FAILED_PORTRAIT_COOLDOWN);
        assert_eq!(cooldown_for(&AppError::RateLimited), refused);
        assert_eq!(cooldown_for(&AppError::SourceUnavailable(503)), refused);
        assert_eq!(cooldown_for(&AppError::SourceFormat("404".into())), refused);
        assert_eq!(
            cooldown_for(&AppError::Network("offline".into())),
            Some(OFFLINE_PORTRAIT_COOLDOWN)
        );
        assert_eq!(
            cooldown_for(&AppError::Internal("task failed".into())),
            None
        );
        assert_eq!(cooldown_for(&AppError::Storage("disk full".into())), None);
    }

    #[test]
    fn a_truncated_webp_is_not_complete() -> Result<(), Box<dyn std::error::Error>> {
        let webp = to_portrait_webp(&png(80, 80)?)?;
        assert!(is_complete_webp(&webp));
        assert!(!is_complete_webp(&webp[..webp.len() - 1]));
        assert!(!is_complete_webp(&webp[..RIFF_HEADER_LEN]));
        assert!(!is_complete_webp(b""));
        Ok(())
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
        let whole = std::fs::read(&file).map_err(|error| AppError::Storage(error.to_string()))?;
        let truncated = &whole[..whole.len() / 2];
        for (calls, broken) in [
            (2, &b""[..]),
            (3, &b"<html>oops</html>"[..]),
            (4, truncated),
        ] {
            std::fs::write(&file, broken).map_err(|error| AppError::Storage(error.to_string()))?;
            let webp = portraits.portrait("ana").await?.webp;
            assert!(is_complete_webp(&webp));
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

    #[tokio::test(start_paused = true)]
    async fn an_offline_failure_blocks_the_image_only_briefly() -> Result<(), AppError> {
        let portraits = portraits(temp_dir("portrait-offline"), &[])?;
        let remote = "https://cdn.example/ana.png";
        portraits
            .note_failure(remote, &AppError::Network("offline".into()))
            .await;
        assert!(matches!(
            portraits.check_cooldown(remote).await,
            Err(AppError::RateLimited)
        ));
        tokio::time::advance(OFFLINE_PORTRAIT_COOLDOWN).await;
        portraits.check_cooldown(remote).await
    }

    #[tokio::test]
    async fn a_download_removes_leftover_partial_files() -> Result<(), AppError> {
        let dir = temp_dir("portrait-partial");
        let storage = |error: std::io::Error| AppError::Storage(error.to_string());
        std::fs::create_dir_all(&dir).map_err(storage)?;
        let leftover = format!("ana-{}.7.part", source_hash("https://cdn.example/old.png"));
        std::fs::write(dir.join(&leftover), b"half").map_err(storage)?;
        let other_hero = format!("ashe-{}.7.part", source_hash("x"));
        std::fs::write(dir.join(&other_hero), b"half").map_err(storage)?;
        let portraits = portraits(dir.clone(), &[])?;
        let version = portraits.portrait("ana").await?.version;
        let mut files = cached_files(&dir)?;
        files.sort();
        assert_eq!(files, [format!("ana-{version}.webp"), other_hero]);
        clean_up(&dir)
    }

    #[tokio::test(start_paused = true)]
    async fn a_throttled_portrait_does_not_hold_up_the_others() -> Result<(), AppError> {
        let dir = temp_dir("portrait-throttled");
        // The first MAX_PARALLEL_DOWNLOADS requests are throttled and wait for a retry.
        let portraits = &portraits(dir.clone(), &[429; MAX_PARALLEL_DOWNLOADS])?;
        let start = Instant::now();
        let timed = |hero: &'static str| async move {
            portraits.portrait(hero).await.map(|_| start.elapsed())
        };
        let times = tokio::join!(
            timed("ana"),
            timed("ashe"),
            timed("baptiste"),
            timed("bastion"),
            timed("brigitte"),
        );
        let times = [times.0?, times.1?, times.2?, times.3?, times.4?];
        // The one that was not throttled needs no slot that a waiting retry holds.
        assert_eq!(times.iter().min(), Some(&Duration::ZERO), "{times:?}");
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
        let webp = portraits(dir.clone(), &[])?.portrait("ana").await?.webp;
        assert_eq!(image::guess_format(&webp).ok(), Some(ImageFormat::WebP));
        std::fs::remove_file(&dir).map_err(|error| AppError::Storage(error.to_string()))
    }

    #[tokio::test]
    async fn a_portrait_names_its_source_image() -> Result<(), AppError> {
        let dir = temp_dir("portrait-version");
        let portraits = portraits(dir.clone(), &[])?;
        point_ana_at(&portraits, "https://cdn.example/ana-new.png")?;
        let version = portraits.portrait("ana").await?.version;
        assert_eq!(version, source_hash("https://cdn.example/ana-new.png"));
        clean_up(&dir)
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
