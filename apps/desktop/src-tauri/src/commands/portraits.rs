//! Handler of the `portrait` URI scheme: `<scheme>/<hero id>` → 64×64 WebP.

use tauri::http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderValue};
use tauri::http::{Request, Response, StatusCode};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

use crate::error::{AppError, ErrorKind};
use crate::services::hero_id_from_path;
use crate::state::AppState;

/// The URL names the source image (`?v=<hash>`), so its content never changes; a new
/// image gets a new URL.
const CACHE_FOREVER: &str = "max-age=31536000, immutable";

/// Answers asynchronously: a missing portrait is downloaded first.
pub fn handle<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let path = request.uri().path().to_owned();
    tauri::async_runtime::spawn(async move {
        let Some(hero_id) = hero_id_from_path(&path) else {
            responder.respond(empty(StatusCode::NOT_FOUND));
            return;
        };
        let state = app.state::<AppState>();
        let portrait = match state.portraits() {
            Ok(portraits) => portraits.portrait(hero_id).await,
            Err(error) => Err(error),
        };
        let response = match portrait {
            Ok(webp) => image(webp),
            Err(error) => {
                log::warn!("portrait of {hero_id} unavailable: {error}");
                empty(status_for(&error))
            }
        };
        responder.respond(response);
    });
}

fn image(webp: Vec<u8>) -> Response<Vec<u8>> {
    let mut response = Response::new(webp);
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("image/webp"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(CACHE_FOREVER));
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
