//! `refresh_stats`: fetch the current patch's stats for one map and filters, save them as
//! that patch's snapshot. The only use case that touches the network.

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::db::{self, Database};
use crate::domain::{HeroRates, SnapshotKey, StatsFilters, current_patch};
use crate::error::AppError;
use crate::sources::{StatsRequest, StatsSource};

/// What to refresh. Always the current patch: Blizzard publishes only current stats.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshRequest {
    pub map_id: String,
    #[serde(flatten)]
    pub filters: StatsFilters,
}

/// What was saved.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshResult {
    /// The patch the snapshot was tagged with.
    pub patch: String,
    /// RFC 3339, UTC.
    pub fetched_at: String,
    /// `0`: the source has no data for this query. Nothing was saved, the cached snapshot stays.
    pub entries_saved: usize,
}

/// When the refresh started, in wall-clock and monotonic time.
#[derive(Debug, Clone, Copy)]
pub struct RefreshClock {
    pub now: OffsetDateTime,
    pub started: Instant,
}

impl RefreshClock {
    pub fn now() -> Self {
        Self {
            now: OffsetDateTime::now_utc(),
            started: Instant::now(),
        }
    }
}

/// A finished refresh, kept so a call that waited for it can reuse its result.
#[derive(Debug)]
struct Completed {
    request: RefreshRequest,
    finished: Instant,
    result: RefreshResult,
}

/// Runs refreshes one at a time (docs/api.md, Concurrency).
#[derive(Debug)]
pub struct Refresher<S> {
    db: Arc<Database>,
    source: S,
    last: Mutex<Option<Completed>>,
}

/// What the DB says about a request before fetching.
struct Target {
    key: SnapshotKey,
    known_heroes: HashSet<String>,
}

impl<S: StatsSource + Sync> Refresher<S> {
    pub fn new(db: Arc<Database>, source: S) -> Self {
        Self {
            db,
            source,
            last: Mutex::new(None),
        }
    }

    /// Fetches and saves the snapshot. A call that waited while the same request ran
    /// gets that result instead of fetching again. On error the old snapshot stays.
    pub async fn refresh(
        &self,
        request: RefreshRequest,
        clock: RefreshClock,
    ) -> Result<RefreshResult, AppError> {
        let mut last = self.last.lock().await;
        if let Some(done) = last
            .as_ref()
            .filter(|done| done.request == request && done.finished >= clock.started)
        {
            return Ok(done.result.clone());
        }
        let result = self.fetch_and_save(&request, clock.now).await?;
        *last = Some(Completed {
            request,
            finished: Instant::now(),
            result: result.clone(),
        });
        Ok(result)
    }

    async fn fetch_and_save(
        &self,
        request: &RefreshRequest,
        now: OffsetDateTime,
    ) -> Result<RefreshResult, AppError> {
        let target = self.find_target(request, today(now)).await?;
        let source_request = StatsRequest {
            map_id: request.map_id.clone(),
            filters: request.filters,
        };
        let fetched = self.source.fetch_hero_rates(&source_request).await?;
        let fetched_at = format_fetched_at(now)?;
        let patch = target.key.patch.clone();
        if fetched.is_empty() {
            // No data is not an error (docs/api.md → Errors): nothing to save, the cache stays.
            return Ok(RefreshResult {
                patch,
                fetched_at,
                entries_saved: 0,
            });
        }
        let rates = keep_known_heroes(fetched, &target.known_heroes)?;
        let saved_at = fetched_at.clone();
        let entries_saved = self
            .db
            .with_blocking(move |connection| {
                db::replace_snapshot(connection, &target.key, &rates, &saved_at)
            })
            .await?;
        Ok(RefreshResult {
            patch,
            fetched_at,
            entries_saved,
        })
    }

    /// Validates the map and finds the current patch and the catalog's heroes.
    async fn find_target(
        &self,
        request: &RefreshRequest,
        today: String,
    ) -> Result<Target, AppError> {
        let map_id = request.map_id.clone();
        let filters = request.filters;
        self.db
            .with_blocking(move |connection| {
                if !db::all_maps(connection)?.iter().any(|map| map.id == map_id) {
                    return Err(AppError::InvalidInput(format!("unknown map {map_id:?}")));
                }
                let patches = db::all_patches(connection)?;
                let patch = current_patch(&patches, &today).ok_or_else(|| {
                    AppError::Internal(format!("no patch released by {today} in the catalog"))
                })?;
                let known_heroes = db::all_heroes(connection)?
                    .into_iter()
                    .map(|hero| hero.id)
                    .collect();
                Ok(Target {
                    key: SnapshotKey {
                        patch: patch.version.clone(),
                        map_id,
                        filters,
                    },
                    known_heroes,
                })
            })
            .await
    }
}

/// RFC 3339 in whole seconds (`"2026-12-03T20:11:08Z"`), as in docs/api.md: sub-second
/// digits add nothing to "updated N min ago", and not every date parser takes 7 of them.
pub(super) fn format_fetched_at(now: OffsetDateTime) -> Result<String, AppError> {
    let whole_seconds = now
        .replace_nanosecond(0)
        .map_err(|error| AppError::Internal(error.to_string()))?;
    whole_seconds
        .format(&Rfc3339)
        .map_err(|error| AppError::Internal(error.to_string()))
}

/// `"YYYY-MM-DD"` of `now`, the format of `Patch::released_at`.
pub(super) fn today(now: OffsetDateTime) -> String {
    let date = now.date();
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// Drops heroes the catalog does not know (released after it was seeded; docs/api.md).
/// Nothing known at all means the answer is not usable, and must not wipe the cache.
fn keep_known_heroes(
    rates: Vec<HeroRates>,
    known: &HashSet<String>,
) -> Result<Vec<HeroRates>, AppError> {
    let (kept, skipped): (Vec<_>, Vec<_>) = rates
        .into_iter()
        .partition(|rates| known.contains(&rates.hero_id));
    if !skipped.is_empty() {
        let ids: Vec<&str> = skipped.iter().map(|rates| rates.hero_id.as_str()).collect();
        log::warn!(
            "skipped heroes missing from the catalog: {}",
            ids.join(", ")
        );
    }
    if kept.is_empty() {
        return Err(AppError::SourceFormat(
            "no known heroes in the response".to_owned(),
        ));
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use time::macros::datetime;

    use super::*;
    use crate::domain::{GameMap, Hero, Input, MapMode, Patch, RankTier, Region, Role};
    use crate::sources::SourceError;

    const NOW: OffsetDateTime = datetime!(2026-12-03 10:00 UTC);

    /// Answers with `rates` or a 503, after yielding so concurrent calls interleave.
    struct FakeSource {
        rates: Vec<HeroRates>,
        fail: bool,
        calls: AtomicUsize,
    }

    impl StatsSource for FakeSource {
        async fn fetch_hero_rates(&self, _: &StatsRequest) -> Result<Vec<HeroRates>, SourceError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
            if self.fail {
                return Err(SourceError::Status(503));
            }
            Ok(self.rates.clone())
        }
    }

    fn rates(hero_id: &str, pick_rate: f64) -> HeroRates {
        HeroRates {
            hero_id: hero_id.into(),
            pick_rate,
            win_rate: 50.0,
        }
    }

    fn source(rates: Vec<HeroRates>, fail: bool) -> FakeSource {
        FakeSource {
            rates,
            fail,
            calls: AtomicUsize::new(0),
        }
    }

    fn seeded_db() -> Result<Arc<Database>, AppError> {
        let db = Database::open_in_memory()?;
        db.with(|connection| {
            db::upsert_maps(
                connection,
                &[GameMap {
                    id: "ilios".into(),
                    name: "Ilios".into(),
                    mode: MapMode::Control,
                }],
            )?;
            db::upsert_patches(
                connection,
                &[
                    patch("2026.11.05", "2026-11-05"),
                    patch("2026.12.10", "2026-12-10"),
                ],
            )?;
            let heroes = ["ana", "reinhardt"].map(|id| Hero {
                id: id.into(),
                name: id.into(),
                role: Role::Support,
                portrait_url: String::new(),
            });
            db::upsert_heroes(connection, &heroes)
        })?;
        Ok(Arc::new(db))
    }

    fn patch(version: &str, released_at: &str) -> Patch {
        Patch {
            version: version.into(),
            released_at: released_at.into(),
            notes: String::new(),
        }
    }

    fn request(map_id: &str) -> RefreshRequest {
        RefreshRequest {
            map_id: map_id.into(),
            filters: StatsFilters {
                rank_tier: RankTier::All,
                input: Input::Pc,
                region: Region::Europe,
            },
        }
    }

    fn clock() -> RefreshClock {
        RefreshClock {
            now: NOW,
            started: Instant::now(),
        }
    }

    fn saved(db: &Database) -> Result<Vec<String>, AppError> {
        let key = SnapshotKey {
            patch: "2026.11.05".into(),
            map_id: "ilios".into(),
            filters: request("ilios").filters,
        };
        let stats = db.with(|connection| db::read_snapshot(connection, &key))?;
        Ok(stats.into_iter().map(|stat| stat.hero_id).collect())
    }

    #[tokio::test]
    async fn saves_a_snapshot_of_the_current_patch() -> Result<(), AppError> {
        let db = seeded_db()?;
        let fake = source(
            vec![
                rates("ana", 29.1),
                rates("new-hero", 9.0),
                rates("reinhardt", 17.9),
            ],
            false,
        );
        let refresher = Refresher::new(Arc::clone(&db), fake);
        let result = refresher.refresh(request("ilios"), clock()).await?;
        assert_eq!(
            result,
            RefreshResult {
                patch: "2026.11.05".into(),
                fetched_at: "2026-12-03T10:00:00Z".into(),
                entries_saved: 2,
            }
        );
        assert_eq!(saved(&db)?, ["ana", "reinhardt"]);
        Ok(())
    }

    #[tokio::test]
    async fn rejects_an_unknown_map_without_fetching() -> Result<(), AppError> {
        let refresher = Refresher::new(seeded_db()?, source(vec![rates("ana", 1.0)], false));
        let result = refresher.refresh(request("atlantis"), clock()).await;
        assert!(matches!(result, Err(AppError::InvalidInput(_))));
        assert_eq!(refresher.source.calls.load(Ordering::SeqCst), 0);
        Ok(())
    }

    #[tokio::test]
    async fn a_failed_refresh_keeps_the_old_snapshot() -> Result<(), AppError> {
        let db = seeded_db()?;
        Refresher::new(Arc::clone(&db), source(vec![rates("ana", 29.1)], false))
            .refresh(request("ilios"), clock())
            .await?;
        let failing = Refresher::new(Arc::clone(&db), source(Vec::new(), true));
        let result = failing.refresh(request("ilios"), clock()).await;
        assert!(matches!(result, Err(AppError::SourceUnavailable(503))));
        assert_eq!(saved(&db)?, ["ana"]);
        Ok(())
    }

    #[tokio::test]
    async fn an_answer_without_known_heroes_keeps_the_old_snapshot() -> Result<(), AppError> {
        let db = seeded_db()?;
        Refresher::new(Arc::clone(&db), source(vec![rates("ana", 29.1)], false))
            .refresh(request("ilios"), clock())
            .await?;
        let strange = Refresher::new(Arc::clone(&db), source(vec![rates("new-hero", 9.0)], false));
        let result = strange.refresh(request("ilios"), clock()).await;
        assert!(matches!(result, Err(AppError::SourceFormat(_))));
        assert_eq!(saved(&db)?, ["ana"]);
        Ok(())
    }

    #[tokio::test]
    async fn an_empty_answer_is_no_data_and_keeps_the_old_snapshot() -> Result<(), AppError> {
        let db = seeded_db()?;
        Refresher::new(Arc::clone(&db), source(vec![rates("ana", 29.1)], false))
            .refresh(request("ilios"), clock())
            .await?;
        let empty = Refresher::new(Arc::clone(&db), source(Vec::new(), false));
        let result = empty.refresh(request("ilios"), clock()).await?;
        assert_eq!(result.entries_saved, 0);
        assert_eq!(result.patch, "2026.11.05");
        assert_eq!(saved(&db)?, ["ana"]);
        Ok(())
    }

    #[tokio::test]
    async fn a_call_that_waited_reuses_the_running_refresh() -> Result<(), AppError> {
        let refresher = Refresher::new(seeded_db()?, source(vec![rates("ana", 29.1)], false));
        let (first, second) = tokio::join!(
            refresher.refresh(request("ilios"), clock()),
            refresher.refresh(request("ilios"), clock())
        );
        assert_eq!(first?, second?);
        assert_eq!(refresher.source.calls.load(Ordering::SeqCst), 1);
        Ok(())
    }

    #[tokio::test]
    async fn a_later_call_fetches_again() -> Result<(), AppError> {
        let refresher = Refresher::new(seeded_db()?, source(vec![rates("ana", 29.1)], false));
        refresher.refresh(request("ilios"), clock()).await?;
        refresher.refresh(request("ilios"), clock()).await?;
        assert_eq!(refresher.source.calls.load(Ordering::SeqCst), 2);
        Ok(())
    }

    #[test]
    fn fetched_at_has_whole_seconds() -> Result<(), AppError> {
        let now = datetime!(2026-12-03 20:11:08.2810612 UTC);
        assert_eq!(format_fetched_at(now)?, "2026-12-03T20:11:08Z");
        Ok(())
    }

    #[test]
    fn today_is_an_iso_date() {
        assert_eq!(today(datetime!(2027-01-07 23:59 UTC)), "2027-01-07");
    }

    #[test]
    fn request_reads_the_contract_shape() -> Result<(), serde_json::Error> {
        let parsed: RefreshRequest = serde_json::from_str(
            r#"{"mapId":"ilios","rankTier":"all","input":"pc","region":"europe"}"#,
        )?;
        assert_eq!(parsed, request("ilios"));
        Ok(())
    }
}
