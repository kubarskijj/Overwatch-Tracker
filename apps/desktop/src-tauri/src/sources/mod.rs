//! External sources behind traits, so they can be swapped (ADR 0001) and faked in tests.

mod http;
mod overfast;
mod throttled;

use std::future::Future;
use std::time::Duration;

use crate::domain::{HeroRates, StatsFilters};

use http::status_error;
pub use http::{HttpImageSource, USER_AGENT, build_client};
pub use overfast::{OVERFAST_BASE_URL, OverFastSource};
pub use throttled::{RetryPolicy, ThrottledSource, with_retries};

/// One query to a source: a map and the stats filters. The source always answers for the
/// current patch; the snapshot service tags the result with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsRequest {
    pub map_id: String,
    pub filters: StatsFilters,
}

/// Why a source could not deliver. `AppError` maps it to the kinds the UI shows.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// No answer: offline, DNS, timeout, TLS.
    #[error("request to the stats source failed: {0}")]
    Network(#[from] reqwest::Error),
    /// HTTP 429: the source asks us to slow down, for `retry_after` if it says so.
    #[error("stats source is rate limiting us (retry after {retry_after:?})")]
    RateLimited { retry_after: Option<Duration> },
    /// Any other non-success status, e.g. 503 (throttled upstream) or 404 (API changed).
    #[error("stats source answered HTTP {0}")]
    Status(u16),
    /// The HTTP client could not be built (the TLS backend failed to start): a local problem,
    /// not a connection one.
    #[error("cannot start the HTTP client: {0}")]
    Client(reqwest::Error),
    /// An answer we cannot read: the source changed its format.
    #[error("unexpected stats source response: {0}")]
    Format(String),
}

/// A source of current hero stats.
pub trait StatsSource {
    /// Pick and win rate of every hero with data for this map and filters (all roles).
    fn fetch_hero_rates(
        &self,
        request: &StatsRequest,
    ) -> impl Future<Output = Result<Vec<HeroRates>, SourceError>> + Send;
}

/// A source of image files, such as hero portraits.
pub trait ImageSource {
    /// The raw bytes of the image at `url`, in whatever format the server sends.
    fn fetch_image(&self, url: &str) -> impl Future<Output = Result<Vec<u8>, SourceError>> + Send;
}
