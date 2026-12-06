//! Politeness and resilience for any [`StatsSource`]: one request in flight, a pause between
//! requests, and retries with exponential backoff when the source is busy (ADR 0001).

use std::future::Future;
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::{Instant, sleep, sleep_until};

use super::{SourceError, StatsRequest, StatsSource};
use crate::domain::HeroRates;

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
    /// Longest `Retry-After` we wait for. A longer one ends the call at once with the
    /// rate-limit error: the user is watching a spinner, and the cache is still shown.
    pub max_retry_after: Duration,
}

impl Default for RetryPolicy {
    /// 3 tries, waiting 1 s then 2 s (or longer if `Retry-After` asks, up to 10 s); at most
    /// one request per second. Far below OverFast's 30 req/s: we fetch lazily, on demand.
    fn default() -> Self {
        Self {
            max_attempts: 3,
            first_backoff: Duration::from_secs(1),
            min_interval: Duration::from_secs(1),
            max_retry_after: Duration::from_secs(10),
        }
    }
}

/// Wraps a source so that callers never overload it.
#[derive(Debug)]
pub struct ThrottledSource<S> {
    inner: S,
    policy: RetryPolicy,
    /// Held for the whole call, retries included, so only one request is in flight.
    in_flight: Mutex<()>,
    /// When the last request ended, to keep `min_interval`.
    last_request: Mutex<Option<Instant>>,
}

impl<S> ThrottledSource<S> {
    pub fn new(inner: S, policy: RetryPolicy) -> Self {
        Self {
            inner,
            policy,
            in_flight: Mutex::new(()),
            last_request: Mutex::new(None),
        }
    }
}

/// Runs `attempt` until it succeeds, fails in a way not worth retrying, or `policy` runs out
/// of attempts, backing off between tries. Returns the last result.
pub async fn with_retries<T, Attempt, Fut>(
    policy: &RetryPolicy,
    mut attempt: Attempt,
) -> Result<T, SourceError>
where
    Attempt: FnMut() -> Fut,
    Fut: Future<Output = Result<T, SourceError>>,
{
    let mut retry = 0;
    loop {
        let result = attempt().await;
        let delay = match &result {
            Err(error) if retry + 1 < policy.max_attempts => retry_delay(policy, error, retry),
            _ => None,
        };
        let Some(delay) = delay else {
            return result;
        };
        sleep(delay).await;
        retry += 1;
    }
}

/// How long to wait before retrying after `error`, or `None` if it is not worth another try.
/// Busy or throttled (429, 5xx) is; offline, a changed format, or a `Retry-After` longer than
/// the policy allows is not.
fn retry_delay(policy: &RetryPolicy, error: &SourceError, retry: u32) -> Option<Duration> {
    let backoff = backoff(policy, retry);
    match error {
        SourceError::RateLimited { retry_after: None } => Some(backoff),
        SourceError::RateLimited {
            retry_after: Some(wait),
        } => (*wait <= policy.max_retry_after).then(|| backoff.max(*wait)),
        SourceError::Status(status) if *status >= FIRST_SERVER_ERROR => Some(backoff),
        _ => None,
    }
}

fn backoff(policy: &RetryPolicy, retry: u32) -> Duration {
    policy
        .first_backoff
        .saturating_mul(2u32.saturating_pow(retry))
}

impl<S: StatsSource + Sync> ThrottledSource<S> {
    /// One request, at least `min_interval` after the previous one ended.
    async fn attempt(&self, request: &StatsRequest) -> Result<Vec<HeroRates>, SourceError> {
        let mut last_request = self.last_request.lock().await;
        if let Some(ended) = *last_request {
            sleep_until(ended + self.policy.min_interval).await;
        }
        let result = self.inner.fetch_hero_rates(request).await;
        *last_request = Some(Instant::now());
        result
    }
}

impl<S: StatsSource + Sync> StatsSource for ThrottledSource<S> {
    async fn fetch_hero_rates(
        &self,
        request: &StatsRequest,
    ) -> Result<Vec<HeroRates>, SourceError> {
        let _turn = self.in_flight.lock().await;
        with_retries(&self.policy, || self.attempt(request)).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::domain::{Input, RankTier, Region, StatsFilters};

    /// Answers with the scripted statuses in order (0 = success), then succeeds. 429 comes
    /// with `retry_after`.
    struct ScriptedSource {
        statuses: std::sync::Mutex<Vec<u16>>,
        retry_after: Option<Duration>,
        calls: AtomicUsize,
    }

    impl ScriptedSource {
        fn new(statuses: &[u16]) -> Self {
            let mut statuses = statuses.to_vec();
            statuses.reverse();
            Self {
                statuses: std::sync::Mutex::new(statuses),
                retry_after: None,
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
                429 => Err(SourceError::RateLimited {
                    retry_after: self.retry_after,
                }),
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

    fn rate_limited(retry_after: u64) -> ThrottledSource<ScriptedSource> {
        let source = ScriptedSource {
            retry_after: Some(Duration::from_secs(retry_after)),
            ..ScriptedSource::new(&[429])
        };
        ThrottledSource::new(source, RetryPolicy::default())
    }

    #[tokio::test(start_paused = true)]
    async fn waits_as_long_as_retry_after_asks() {
        let source = rate_limited(5);
        let started = Instant::now();
        assert!(source.fetch_hero_rates(&request()).await.is_ok());
        assert_eq!(source.inner.calls(), 2);
        assert_eq!(started.elapsed(), Duration::from_secs(5));
    }

    #[tokio::test(start_paused = true)]
    async fn gives_up_when_retry_after_is_too_long() {
        let source = rate_limited(60);
        let started = Instant::now();
        let result = source.fetch_hero_rates(&request()).await;
        assert!(matches!(result, Err(SourceError::RateLimited { .. })));
        assert_eq!(source.inner.calls(), 1);
        assert_eq!(started.elapsed(), Duration::ZERO);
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
