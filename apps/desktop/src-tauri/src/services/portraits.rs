//! Hero portraits: fetched on first display, shrunk to 64×64 WebP, then served from disk.
//! The UI loads them through the app's `portrait` URI scheme, so the CSP never has to allow
//! a remote image host, and nothing is downloaded for heroes that are never shown.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::ImageFormat;
use image::imageops::FilterType;
use tokio::sync::Semaphore;

use crate::db::{self, Database};
use crate::error::AppError;
use crate::sources::fetch_bytes;

/// URI scheme the UI loads portraits from (registered in `lib.rs`).
pub const PORTRAIT_SCHEME: &str = "portrait";
/// Stored size; shown at 32 px, so it stays sharp on 2× displays (DESIGN.md).
pub const PORTRAIT_SIZE: u32 = 64;
/// The UI asks for every portrait of a board at once; the CDN gets at most this many requests
/// at a time (CLAUDE.md: rate-limit requests).
const MAX_PARALLEL_DOWNLOADS: usize = 4;
const CACHE_EXTENSION: &str = "webp";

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

/// Serves portraits from the disk cache, fetching the missing ones.
#[derive(Debug)]
pub struct Portraits {
    db: Arc<Database>,
    client: reqwest::Client,
    dir: PathBuf,
    downloads: Semaphore,
}

impl Portraits {
    /// `dir` is created on the first download.
    pub fn new(db: Arc<Database>, client: reqwest::Client, dir: PathBuf) -> Self {
        Self {
            db,
            client,
            dir,
            downloads: Semaphore::new(MAX_PARALLEL_DOWNLOADS),
        }
    }

    /// WebP bytes of the hero's portrait. Unknown hero → `invalid-input`.
    pub async fn portrait(&self, hero_id: &str) -> Result<Vec<u8>, AppError> {
        let file = self.dir.join(format!("{hero_id}.{CACHE_EXTENSION}"));
        if let Ok(cached) = tokio::fs::read(&file).await {
            return Ok(cached);
        }
        let remote = self.remote_url(hero_id).await?;
        let downloaded = {
            let _permit = self
                .downloads
                .acquire()
                .await
                .map_err(|error| AppError::Internal(error.to_string()))?;
            fetch_bytes(&self.client, &remote).await?
        };
        let webp = tokio::task::spawn_blocking(move || to_portrait_webp(&downloaded))
            .await
            .map_err(|error| AppError::Internal(format!("portrait task failed: {error}")))??;
        save(&file, &webp).await?;
        Ok(webp)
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

/// Writes through a temporary file, so a crash never leaves a half-written portrait that
/// would be served forever.
async fn save(file: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let storage = |error: std::io::Error| AppError::Storage(format!("{file:?}: {error}"));
    if let Some(dir) = file.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(storage)?;
    }
    let partial = file.with_extension("part");
    tokio::fs::write(&partial, bytes).await.map_err(storage)?;
    tokio::fs::rename(&partial, file).await.map_err(storage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::build_client;

    fn png(width: u32, height: u32) -> Result<Vec<u8>, image::ImageError> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([240, 100, 0, 255]));
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
        Ok(bytes)
    }

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ow-meta-{name}-{}", std::process::id()))
    }

    fn portraits(dir: PathBuf) -> Result<Portraits, AppError> {
        Ok(Portraits::new(
            Arc::new(Database::open_in_memory()?),
            build_client()?,
            dir,
        ))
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
    async fn serves_a_cached_portrait_without_the_network() -> Result<(), AppError> {
        let dir = temp_dir("portrait-cache");
        save(&dir.join("ana.webp"), b"cached").await?;
        let served = portraits(dir.clone())?.portrait("ana").await?;
        assert_eq!(served, b"cached");
        tokio::fs::remove_dir_all(&dir)
            .await
            .map_err(|error| AppError::Storage(error.to_string()))
    }

    #[tokio::test]
    async fn an_unknown_hero_is_invalid_input() -> Result<(), AppError> {
        let result = portraits(temp_dir("portrait-unknown"))?
            .portrait("nobody")
            .await;
        assert!(matches!(result, Err(AppError::InvalidInput(_))));
        Ok(())
    }
}
