//! `get_map_meta`: the board for one patch, map and filters. Local DB only, never the
//! network; must answer in < 100 ms (CLAUDE.md budgets).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::db::{self, Database};
use crate::domain::{
    HeroMeta, Patch, SnapshotKey, StatsFilters, current_patch, hero_meta_entries, is_stale,
    previous_patch,
};
use crate::error::AppError;

use super::refresh::today;

/// What to show (`MetaQuery` in docs/api.md).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaQuery {
    pub patch: String,
    pub map_id: String,
    #[serde(flatten)]
    pub filters: StatsFilters,
}

/// The board (`MapMeta` in docs/api.md).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MapMeta {
    /// Every role, best meta score first; empty when the snapshot was never fetched.
    pub entries: Vec<HeroMeta>,
    /// `None` = no data for this query yet.
    pub fetched_at: Option<String>,
    pub is_stale: bool,
}

/// Reads the snapshot of `query` and of the previous patch, and builds the board.
pub async fn get_map_meta(
    db: &Arc<Database>,
    query: MetaQuery,
    now: OffsetDateTime,
) -> Result<MapMeta, AppError> {
    db.with_blocking(move |connection| read_map_meta(connection, &query, now))
        .await
}

fn read_map_meta(
    connection: &Connection,
    query: &MetaQuery,
    now: OffsetDateTime,
) -> Result<MapMeta, AppError> {
    let patches = db::all_patches(connection)?;
    validate(connection, query, &patches)?;
    let key = |patch: &str| SnapshotKey {
        patch: patch.to_owned(),
        map_id: query.map_id.clone(),
        filters: query.filters,
    };
    let current = db::read_snapshot(connection, &key(&query.patch))?;
    let Some(fetched_at) = current.first().map(|stat| stat.fetched_at.clone()) else {
        return Ok(MapMeta {
            entries: Vec::new(),
            fetched_at: None,
            is_stale: false,
        });
    };
    let previous = match previous_patch(&patches, &query.patch) {
        Some(patch) => db::read_snapshot(connection, &key(&patch.version))?,
        None => Vec::new(),
    };
    let roles: HashMap<_, _> = db::all_heroes(connection)?
        .into_iter()
        .map(|hero| (hero.id, hero.role))
        .collect();
    let is_current =
        current_patch(&patches, &today(now)).is_some_and(|patch| patch.version == query.patch);
    Ok(MapMeta {
        entries: hero_meta_entries(&current, &previous, &roles),
        is_stale: is_stale(age(&fetched_at, now)?, is_current),
        fetched_at: Some(fetched_at),
    })
}

/// Unknown map or patch is the caller's mistake, not "no data" (docs/api.md).
fn validate(connection: &Connection, query: &MetaQuery, patches: &[Patch]) -> Result<(), AppError> {
    if !patches.iter().any(|patch| patch.version == query.patch) {
        return Err(AppError::InvalidInput(format!(
            "unknown patch {:?}",
            query.patch
        )));
    }
    if !db::all_maps(connection)?
        .iter()
        .any(|map| map.id == query.map_id)
    {
        return Err(AppError::InvalidInput(format!(
            "unknown map {:?}",
            query.map_id
        )));
    }
    Ok(())
}

/// Time since `fetched_at`; a timestamp from the future (clock change) counts as fresh.
fn age(fetched_at: &str, now: OffsetDateTime) -> Result<Duration, AppError> {
    let fetched = OffsetDateTime::parse(fetched_at, &Rfc3339)
        .map_err(|error| AppError::Storage(format!("bad fetchedAt {fetched_at:?}: {error}")))?;
    Ok(Duration::try_from(now - fetched).unwrap_or(Duration::ZERO))
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;
    use crate::domain::{GameMap, Hero, HeroRates, Input, MapMode, RankTier, Region, Role};
    use crate::services::seed_catalog;

    const OLD_PATCH: &str = "2026.11.03";
    const CURRENT: &str = "2026.11.05";
    const NOW: OffsetDateTime = datetime!(2026-12-03 12:00 UTC);

    fn filters(rank_tier: RankTier) -> StatsFilters {
        StatsFilters {
            rank_tier,
            input: Input::Pc,
            region: Region::Europe,
        }
    }

    fn query(patch: &str) -> MetaQuery {
        MetaQuery {
            patch: patch.into(),
            map_id: "ilios".into(),
            filters: filters(RankTier::All),
        }
    }

    fn rates(hero_id: &str, pick_rate: f64, win_rate: f64) -> HeroRates {
        HeroRates {
            hero_id: hero_id.into(),
            pick_rate,
            win_rate,
        }
    }

    fn save(
        db: &Database,
        patch: &str,
        rates: &[HeroRates],
        fetched_at: &str,
    ) -> Result<(), AppError> {
        let key = SnapshotKey {
            patch: patch.into(),
            map_id: "ilios".into(),
            filters: filters(RankTier::All),
        };
        db.with(|connection| db::replace_snapshot(connection, &key, rates, fetched_at))?;
        Ok(())
    }

    fn small_db() -> Result<Arc<Database>, AppError> {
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
                &[OLD_PATCH, CURRENT].map(|version| Patch {
                    version: version.into(),
                    released_at: format!("{}-{}-{}", &version[..4], &version[5..7], &version[8..]),
                    notes: String::new(),
                }),
            )?;
            db::upsert_heroes(
                connection,
                &[("ana", Role::Support), ("reinhardt", Role::Tank)].map(|(id, role)| Hero {
                    id: id.into(),
                    name: id.into(),
                    role,
                    portrait_url: String::new(),
                }),
            )
        })?;
        Ok(Arc::new(db))
    }

    #[tokio::test]
    async fn builds_the_board_with_deltas() -> Result<(), AppError> {
        let db = small_db()?;
        save(
            &db,
            OLD_PATCH,
            &[rates("ana", 30.0, 48.0)],
            "2026-11-04T10:00:00Z",
        )?;
        save(
            &db,
            CURRENT,
            &[rates("ana", 29.1, 47.9), rates("reinhardt", 17.9, 54.4)],
            "2026-12-03T10:00:00Z",
        )?;
        let meta = get_map_meta(&db, query(CURRENT), NOW).await?;
        assert_eq!(meta.fetched_at.as_deref(), Some("2026-12-03T10:00:00Z"));
        assert!(!meta.is_stale);
        let ids: Vec<&str> = meta
            .entries
            .iter()
            .map(|entry| entry.hero_id.as_str())
            .collect();
        assert_eq!(ids, ["reinhardt", "ana"]);
        let ana = meta.entries.iter().find(|entry| entry.hero_id == "ana");
        assert_eq!(ana.and_then(|ana| ana.pick_rate_delta), Some(-0.9));
        Ok(())
    }

    #[tokio::test]
    async fn no_snapshot_is_empty_not_an_error() -> Result<(), AppError> {
        let meta = get_map_meta(&small_db()?, query(CURRENT), NOW).await?;
        assert_eq!(
            meta,
            MapMeta {
                entries: Vec::new(),
                fetched_at: None,
                is_stale: false
            }
        );
        Ok(())
    }

    #[tokio::test]
    async fn an_old_snapshot_of_the_current_patch_is_stale() -> Result<(), AppError> {
        let db = small_db()?;
        save(
            &db,
            CURRENT,
            &[rates("ana", 29.1, 47.9)],
            "2026-12-03T05:59:00Z",
        )?;
        assert!(get_map_meta(&db, query(CURRENT), NOW).await?.is_stale);
        Ok(())
    }

    #[tokio::test]
    async fn a_past_patch_is_never_stale() -> Result<(), AppError> {
        let db = small_db()?;
        save(
            &db,
            OLD_PATCH,
            &[rates("ana", 30.0, 48.0)],
            "2026-11-04T10:00:00Z",
        )?;
        let meta = get_map_meta(&db, query(OLD_PATCH), NOW).await?;
        assert!(!meta.is_stale);
        assert!(
            meta.entries
                .iter()
                .all(|entry| entry.win_rate_delta.is_none())
        );
        Ok(())
    }

    #[tokio::test]
    async fn rejects_an_unknown_patch_or_map() -> Result<(), AppError> {
        let db = small_db()?;
        let unknown_patch = get_map_meta(&db, query("1999.01.01"), NOW).await;
        assert!(matches!(unknown_patch, Err(AppError::InvalidInput(_))));
        let mut unknown_map = query(CURRENT);
        unknown_map.map_id = "atlantis".into();
        let result = get_map_meta(&db, unknown_map, NOW).await;
        assert!(matches!(result, Err(AppError::InvalidInput(_))));
        Ok(())
    }

    #[test]
    fn query_reads_the_contract_shape() -> Result<(), serde_json::Error> {
        let parsed: MetaQuery = serde_json::from_str(
            r#"{"patch":"2026.11.05","mapId":"ilios","rankTier":"all","input":"pc","region":"europe"}"#,
        )?;
        assert_eq!(parsed, query(CURRENT));
        Ok(())
    }

    /// The `get_map_meta` budget (CLAUDE.md → Non-functional requirements).
    const MAP_SWITCH_BUDGET: Duration = Duration::from_millis(100);
    /// Timed calls after the warm-up; the median of these is checked.
    const TIMED_RUNS: usize = 9;

    /// A DB far fuller than a user's: every map, rank tier, input and region for two
    /// patches (~180k rows), with the bundled catalog. Returns it and the hero count.
    fn full_db() -> Result<(Arc<Database>, usize), AppError> {
        let db = Arc::new(Database::open_in_memory()?);
        let (maps, heroes) = db.with(|connection| {
            seed_catalog(connection)?;
            Ok((db::all_maps(connection)?, db::all_heroes(connection)?))
        })?;
        let rates: Vec<HeroRates> = heroes
            .iter()
            .enumerate()
            .map(|(index, hero)| rates(&hero.id, (index % 30) as f64, 45.0 + (index % 10) as f64))
            .collect();
        let tiers = [
            RankTier::All,
            RankTier::Bronze,
            RankTier::Silver,
            RankTier::Gold,
            RankTier::Platinum,
            RankTier::Emerald,
            RankTier::Diamond,
            RankTier::Master,
            RankTier::Grandmaster,
        ];
        db.with(|connection| {
            for patch in [OLD_PATCH, CURRENT] {
                for map in &maps {
                    for rank_tier in tiers {
                        for input in [Input::Pc, Input::Console] {
                            for region in [Region::Europe, Region::Americas, Region::Asia] {
                                let key = SnapshotKey {
                                    patch: patch.into(),
                                    map_id: map.id.clone(),
                                    filters: StatsFilters {
                                        rank_tier,
                                        input,
                                        region,
                                    },
                                };
                                db::replace_snapshot(
                                    connection,
                                    &key,
                                    &rates,
                                    "2026-12-03T10:00:00Z",
                                )?;
                            }
                        }
                    }
                }
            }
            Ok(())
        })?;
        Ok((db, heroes.len()))
    }

    #[tokio::test]
    async fn answers_on_a_full_db() -> Result<(), AppError> {
        let (db, hero_count) = full_db()?;
        let meta = get_map_meta(&db, query(CURRENT), NOW).await?;
        assert_eq!(meta.entries.len(), hero_count);
        assert!(
            meta.entries
                .windows(2)
                .all(|pair| pair[0].meta_score >= pair[1].meta_score)
        );
        Ok(())
    }

    /// Timing is only meaningful in a release build on a quiet machine, so this is kept out
    /// of plain `cargo test` (a shared CI runner would make it flaky). Run it with
    /// `cargo test --release -- --ignored answers_within_budget`.
    #[tokio::test]
    #[ignore = "perf: run with --release"]
    async fn answers_within_budget_on_a_full_db() -> Result<(), AppError> {
        let (db, _) = full_db()?;
        get_map_meta(&db, query(CURRENT), NOW).await?;
        let mut timings = Vec::with_capacity(TIMED_RUNS);
        for _ in 0..TIMED_RUNS {
            let started = std::time::Instant::now();
            get_map_meta(&db, query(CURRENT), NOW).await?;
            timings.push(started.elapsed());
        }
        timings.sort();
        let median = timings[TIMED_RUNS / 2];
        println!("get_map_meta median over {TIMED_RUNS} runs: {median:?}");
        assert!(median < MAP_SWITCH_BUDGET, "median {median:?}");
        Ok(())
    }
}
