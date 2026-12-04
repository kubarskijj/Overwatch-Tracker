//! Politeness and resilience for any [`StatsSource`]: one request in flight, a pause between
//! requests, and retries with exponential backoff when the source is busy (ADR 0001).

use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::{Instant, sleep, sleep_until};

use super::{SourceError, StatsRequest, StatsSource};
use crate::domain::HeroRates;

const TOO_MANY_REQUESTS: u16 = 429;
const FIRST_SERVER_ERROR: u16 = 500;

/// How hard to try and how gently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Total tries per call, the first one included.
    pub max_attempts: u32,
    /// Wait before the first retry; doubled for each further retry.
    pub first_backoff: Duration,
    /// Smallest gap between the end of one request and the start of the next.
    pub min_interval: Duration,
}

impl Default for RetryPolicy {
    /// 3 tries, waiting 1 s then 2 s; at most one request per second. Far below OverFast's
    /// 30 req/s, because we fetch lazily and only on demand.
    fn default() -> Self {
        Self {
            max_attempts: 3,
            first_backoff: Duration::from_secs(1),
            min_interval: Duration::from_secs(1),
        }
    }
}

/// Wraps a source so that callers never overload it.
#[derive(Debug)]
pub struct ThrottledSource<S> {
    inner: S,
    policy: RetryPolicy,
    /// Held for the whole call, so only one request is in flight. Remembers when the last
    /// request ended, to keep `min_interval`.
    last_request: Mutex<Option<Instant>>,
}

impl<S> ThrottledSource<S> {
    pub fn new(inner: S, policy: RetryPolicy) -> Self {
        Self {
            inner,
            policy,
            last_request: Mutex::new(None),
        }
    }
}

/// Busy or throttled (429, 5xx) is worth another try; offline or a changed format is not.
fn is_retryable(error: &SourceError) -> bool {
    matches!(error, SourceError::Status(status)
        if *status == TOO_MANY_REQUESTS || *status >= FIRST_SERVER_ERROR)
}

fn backoff(policy: &RetryPolicy, retry: u32) -> Duration {
    policy
        .first_backoff
        .saturating_mul(2u32.saturating_pow(retry))
}

impl<S: StatsSource + Sync> StatsSource for ThrottledSource<S> {
    async fn fetch_hero_rates(
        &self,
        request: &StatsRequest,
    ) -> Result<Vec<HeroRates>, SourceError> {
        let mut last_request = self.last_request.lock().await;
        let mut retry = 0;
        loop {
            if let Some(ended) = *last_request {
                sleep_until(ended + self.policy.min_interval).await;
            }
            let result = self.inner.fetch_hero_rates(request).await;
            *last_request = Some(Instant::now());
            match result {
                Err(error) if is_retryable(&error) && retry + 1 < self.policy.max_attempts => {
                    sleep(backoff(&self.policy, retry)).await;
                    retry += 1;
                }
                other => return other,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::domain::{Input, RankTier, Region, StatsFilters};

    /// Answers with the scripted statuses in order (0 = success), then succeeds.
    struct ScriptedSource {
        statuses: std::sync::Mutex<Vec<u16>>,
        calls: AtomicUsize,
    }

    impl ScriptedSource {
        fn new(statuses: &[u16]) -> Self {
            let mut statuses = statuses.to_vec();
            statuses.reverse();
            Self {
                statuses: std::sync::Mutex::new(statuses),
                calls: AtomicUsize::new(0),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl StatsSource for ScriptedSource {
        async fn fetch_hero_rates(&self, _: &StatsRequest) -> Result<Vec<HeroRates>, SourceError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let status = self.statuses.lock().map_or(0, |mut s| s.pop().unwrap_or(0));
            match status {
                0 => Ok(Vec::new()),
                status => Err(SourceError::Status(status)),
            }
        }
    }

    fn request() -> StatsRequest {
        StatsRequest {
            map_id: "ilios".to_owned(),
            filters: StatsFilters {
                rank_tier: RankTier::All,
                input: Input::Pc,
                region: Region::Europe,
            },
        }
    }

    fn throttled(statuses: &[u16]) -> ThrottledSource<ScriptedSource> {
        ThrottledSource::new(ScriptedSource::new(statuses), RetryPolicy::default())
    }

    #[tokio::test(start_paused = true)]
    async fn retries_a_throttled_source_with_backoff() {
        let source = throttled(&[503, 429]);
        let started = Instant::now();
        assert!(source.fetch_hero_rates(&request()).await.is_ok());
        assert_eq!(source.inner.calls(), 3);
        // Backoff 1 s + 2 s; the 1 s minimum interval is covered by the backoff.
        assert_eq!(started.elapsed(), Duration::from_secs(3));
    }

    #[tokio::test(start_paused = true)]
    async fn gives_up_after_the_last_attempt() {
        let source = throttled(&[503, 503, 503, 503]);
        let result = source.fetch_hero_rates(&request()).await;
        assert!(matches!(result, Err(SourceError::Status(503))));
        assert_eq!(source.inner.calls(), 3);
    }

    #[tokio::test(start_paused = true)]
    async fn does_not_retry_a_changed_format() {
        let source = throttled(&[404]);
        let result = source.fetch_hero_rates(&request()).await;
        assert!(matches!(result, Err(SourceError::Status(404))));
        assert_eq!(source.inner.calls(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn keeps_the_minimum_interval_between_calls() {
        let source = throttled(&[]);
        let started = Instant::now();
        assert!(source.fetch_hero_rates(&request()).await.is_ok());
        assert!(source.fetch_hero_rates(&request()).await.is_ok());
        assert_eq!(started.elapsed(), Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn runs_one_request_at_a_time() {
        let source = throttled(&[]);
        let request = request();
        let started = Instant::now();
        let (first, second) = tokio::join!(
            source.fetch_hero_rates(&request),
            source.fetch_hero_rates(&request)
        );
        assert!(first.is_ok() && second.is_ok());
        assert_eq!(source.inner.calls(), 2);
        assert_eq!(started.elapsed(), Duration::from_secs(1));
    }

    #[test]
    fn backoff_doubles() {
        let policy = RetryPolicy::default();
        assert_eq!(backoff(&policy, 0), Duration::from_secs(1));
        assert_eq!(backoff(&policy, 1), Duration::from_secs(2));
        assert_eq!(backoff(&policy, 2), Duration::from_secs(4));
    }
}
