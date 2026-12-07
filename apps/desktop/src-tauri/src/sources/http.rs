//! The HTTP client every source uses: generic User-Agent and timeouts in one place.

use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{HeaderMap, RETRY_AFTER};

use super::{ImageSource, SourceError};

/// Names the app without anything about the user (CLAUDE.md → Data: respect the source).
pub const USER_AGENT: &str = concat!("ow-meta/", env!("CARGO_PKG_VERSION"));
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// OverFast answers in under 1.5 s even uncached (ADR 0001); beyond this it is not coming.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// Largest image body we accept. A hero portrait on the CDN is ~100 KB.
const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;

/// Builds the shared client. Fails only if the TLS backend cannot start.
pub fn build_client() -> Result<reqwest::Client, SourceError> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(SourceError::Client)
}

/// The error for a non-success answer. 429 carries `Retry-After`, so retries can honour it.
pub(super) fn status_error(response: &reqwest::Response) -> SourceError {
    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        return SourceError::RateLimited {
            retry_after: retry_after(response.headers()),
        };
    }
    SourceError::Status(response.status().as_u16())
}

/// `Retry-After` in seconds. The HTTP-date form is ignored: the backoff covers it.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let seconds = headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(seconds))
}

/// [`ImageSource`] over plain HTTP GET, on the shared client.
#[derive(Debug, Clone)]
pub struct HttpImageSource {
    client: reqwest::Client,
}

impl HttpImageSource {
    /// Sends every request through `client`: pass the app's shared one, so portraits go out
    /// with the same user agent and timeouts as the stats requests.
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

impl ImageSource for HttpImageSource {
    /// A non-success status is an error (`RateLimited` for 429, `Status` otherwise), and so
    /// is a body over [`MAX_IMAGE_BYTES`] (`Format`).
    async fn fetch_image(&self, url: &str) -> Result<Vec<u8>, SourceError> {
        let response = self.client.get(url).send().await?;
        if !response.status().is_success() {
            return Err(status_error(&response));
        }
        read_capped(response, MAX_IMAGE_BYTES).await
    }
}

/// The body, refused as soon as it is known to be over `max` bytes: from `Content-Length`
/// when the server sends it, otherwise while reading, so a huge body is never held whole.
async fn read_capped(mut response: reqwest::Response, max: usize) -> Result<Vec<u8>, SourceError> {
    let too_large = || SourceError::Format(format!("body is over {max} bytes"));
    let declared = response.content_length().map(usize::try_from);
    if declared.is_some_and(|length| length.map_or(true, |length| length > max)) {
        return Err(too_large());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() > max {
            return Err(too_large());
        }
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    #[test]
    fn user_agent_is_generic() {
        assert!(USER_AGENT.starts_with("ow-meta/"));
        assert!(!USER_AGENT.contains('@'));
    }

    fn headers(retry_after: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(RETRY_AFTER, HeaderValue::from_static(retry_after));
        headers
    }

    #[test]
    fn reads_retry_after_in_seconds() {
        assert_eq!(retry_after(&headers("7")), Some(Duration::from_secs(7)));
        assert_eq!(retry_after(&headers(" 0 ")), Some(Duration::ZERO));
    }

    #[test]
    fn ignores_a_missing_or_date_retry_after() {
        assert_eq!(retry_after(&HeaderMap::new()), None);
        assert_eq!(retry_after(&headers("Wed, 21 Oct 2026 07:28:00 GMT")), None);
        assert_eq!(retry_after(&headers("-1")), None);
    }

    fn response(size: usize) -> reqwest::Response {
        reqwest::Response::from(tauri::http::Response::new(vec![0_u8; size]))
    }

    #[tokio::test]
    async fn reads_a_body_up_to_the_cap() -> Result<(), SourceError> {
        assert_eq!(read_capped(response(10), 10).await?.len(), 10);
        Ok(())
    }

    #[tokio::test]
    async fn refuses_a_body_over_the_cap() {
        let result = read_capped(response(11), 10).await;
        assert!(matches!(result, Err(SourceError::Format(_))));
    }

    #[test]
    fn builds_the_client() {
        assert!(build_client().is_ok());
    }
}
