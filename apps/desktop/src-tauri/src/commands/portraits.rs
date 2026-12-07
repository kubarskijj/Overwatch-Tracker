//! Handler of the `portrait` URI scheme: `<scheme>/<hero id>?v=<hash>` → 64×64 WebP.

use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderValue};
use tauri::http::{Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

use crate::error::{AppError, ErrorKind};
use crate::services::hero_id_from_path;
use crate::state::LivePortraits;

/// The URL names the source image (`?v=<hash>`), so its content never changes; a new
/// image gets a new URL.
const CACHE_FOREVER: &str = "max-age=31536000, immutable";
/// For a URL whose `v` is not the image being served: it must not stick to that URL.
const NO_CACHE: &str = "no-cache";

/// Answers asynchronously: a missing portrait is downloaded first.
pub fn handle<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let path = request.uri().path().to_owned();
    let query = request.uri().query().map(str::to_owned);
    tauri::async_runtime::spawn(async move {
        let Some(hero_id) = hero_id_from_path(&path) else {
            responder.respond(empty(StatusCode::NOT_FOUND));
            return;
        };
        let portraits = app.state::<LivePortraits>();
        let response = match portraits.portrait(hero_id).await {
            Ok(portrait) => {
                let requested = requested_version(query.as_deref());
                image(portrait.webp, cache_control(requested, &portrait.version))
            }
            Err(error) => {
                log::warn!("portrait of {hero_id} unavailable: {error}");
                empty(status_for(&error))
            }
        };
        responder.respond(response);
    });
}

/// The `v` the UI asked for, if the query has one.
fn requested_version(query: Option<&str>) -> Option<&str> {
    query?.split('&').find_map(|pair| pair.strip_prefix("v="))
}

/// `immutable` only when the URL names the image being served. A stale `v` (the catalog
/// changed after the UI got its URLs) must not pin today's image to that URL for a year.
fn cache_control(requested: Option<&str>, served: &str) -> &'static str {
    if requested == Some(served) {
        CACHE_FOREVER
    } else {
        NO_CACHE
    }
}

fn image(webp: Vec<u8>, cache_control: &'static str) -> Response<Vec<u8>> {
    let mut response = Response::new(webp);
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("image/webp"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(cache_control));
    response
}

fn empty(status: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = status;
    response
}

/// The `<img>` only needs to fail; the status helps when reading the network log.
fn status_for(error: &AppError) -> StatusCode {
    match error.kind() {
        ErrorKind::InvalidInput => StatusCode::NOT_FOUND,
        ErrorKind::Network
        | ErrorKind::RateLimited
        | ErrorKind::SourceUnavailable
        | ErrorKind::SourceFormat => StatusCode::BAD_GATEWAY,
        ErrorKind::Storage | ErrorKind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_from_the_query() {
        assert_eq!(requested_version(Some("v=abc")), Some("abc"));
        assert_eq!(requested_version(Some("x=1&v=abc")), Some("abc"));
        assert_eq!(requested_version(Some("x=1")), None);
        assert_eq!(requested_version(None), None);
    }

    #[test]
    fn caches_forever_only_the_version_the_url_names() {
        assert_eq!(cache_control(Some("abc"), "abc"), CACHE_FOREVER);
        assert_eq!(cache_control(Some("old"), "abc"), NO_CACHE);
        assert_eq!(cache_control(None, "abc"), NO_CACHE);
    }
}
