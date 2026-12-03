//! External stats sources behind one trait, so the source can be swapped (ADR 0001).

mod http;
mod overfast;
mod throttled;

use std::future::Future;

use crate::domain::StatsFilters;

pub use http::{USER_AGENT, build_client};
pub use overfast::{OVERFAST_BASE_URL, OverFastSource};
pub use throttled::{RetryPolicy, ThrottledSource};

/// One query to a source: a map and the stats filters. The source always answers for the
/// current patch; the snapshot service tags the result with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsRequest {
    pub map_id: String,
    pub filters: StatsFilters,
}

/// Rates of one hero as the source reports them, before they become a snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct HeroRates {
    pub hero_id: String,
    /// Percent, `0–100`.
    pub pick_rate: f64,
    /// Percent, `0–100`.
    pub win_rate: f64,
}

/// Why a source could not deliver. `AppError` maps it to the kinds the UI shows.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// No answer: offline, DNS, timeout, TLS.
    #[error("request to the stats source failed: {0}")]
    Network(#[from] reqwest::Error),
    /// An answer with a non-success status, e.g. 429 (rate limited) or 503 (throttled upstream).
    #[error("stats source answered HTTP {0}")]
    Status(u16),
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
