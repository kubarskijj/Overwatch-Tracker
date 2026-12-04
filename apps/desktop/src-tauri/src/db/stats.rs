//! Stats snapshots: every row of one (patch, map, filters) is written and read together.

use rusqlite::{Connection, Transaction, params};

use super::text::to_text;
use crate::domain::{HeroMapStat, HeroRates, SnapshotKey, StatsFilters};
use crate::error::AppError;

/// The key's filters as stored text: (rank_tier, input, region).
fn filter_texts(filters: &StatsFilters) -> Result<(String, String, String), AppError> {
    Ok((
        to_text(&filters.rank_tier)?,
        to_text(&filters.input)?,
        to_text(&filters.region)?,
    ))
}

/// Replaces the snapshot for `key` with `rates`, atomically: readers see the old snapshot
/// or the new one, never a mix. Returns the number of rows saved.
pub fn replace_snapshot(
    connection: &mut Connection,
    key: &SnapshotKey,
    rates: &[HeroRates],
    fetched_at: &str,
) -> Result<usize, AppError> {
    let transaction = connection.transaction()?;
    let saved = write_snapshot(&transaction, key, rates, fetched_at)?;
    transaction.commit()?;
    Ok(saved)
}

/// [`replace_snapshot`] inside the caller's transaction, for writing several snapshots in
/// one commit. Not atomic on its own.
pub fn write_snapshot(
    transaction: &Transaction,
    key: &SnapshotKey,
    rates: &[HeroRates],
    fetched_at: &str,
) -> Result<usize, AppError> {
    let (rank_tier, input, region) = filter_texts(&key.filters)?;
    transaction.execute(
        "DELETE FROM hero_map_stats
         WHERE patch = ?1 AND map_id = ?2 AND rank_tier = ?3 AND input = ?4 AND region = ?5",
        params![key.patch, key.map_id, rank_tier, input, region],
    )?;
    {
        let mut insert = transaction.prepare_cached(
            "INSERT INTO hero_map_stats
                 (patch, map_id, rank_tier, input, region, hero_id, pick_rate, win_rate, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for rate in rates {
            insert.execute(params![
                key.patch,
                key.map_id,
                rank_tier,
                input,
                region,
                rate.hero_id,
                rate.pick_rate,
                rate.win_rate,
                fetched_at
            ])?;
        }
    }
    Ok(rates.len())
}

/// When the snapshot for `key` was fetched; `None` when it was never fetched.
pub fn snapshot_fetched_at(
    connection: &Connection,
    key: &SnapshotKey,
) -> Result<Option<String>, AppError> {
    let (rank_tier, input, region) = filter_texts(&key.filters)?;
    let fetched_at = connection
        .prepare_cached(
            "SELECT MAX(fetched_at) FROM hero_map_stats
             WHERE patch = ?1 AND map_id = ?2 AND rank_tier = ?3 AND input = ?4 AND region = ?5",
        )?
        .query_row(
            params![key.patch, key.map_id, rank_tier, input, region],
            |row| row.get(0),
        )?;
    Ok(fetched_at)
}

/// The snapshot for `key`, sorted by hero id; empty when it was never fetched.
pub fn read_snapshot(
    connection: &Connection,
    key: &SnapshotKey,
) -> Result<Vec<HeroMapStat>, AppError> {
    let (rank_tier, input, region) = filter_texts(&key.filters)?;
    let mut statement = connection.prepare_cached(
        "SELECT hero_id, pick_rate, win_rate, fetched_at FROM hero_map_stats
         WHERE patch = ?1 AND map_id = ?2 AND rank_tier = ?3 AND input = ?4 AND region = ?5
         ORDER BY hero_id",
    )?;
    let stats = statement
        .query_map(
            params![key.patch, key.map_id, rank_tier, input, region],
            |row| {
                Ok(HeroMapStat {
                    patch: key.patch.clone(),
                    map_id: key.map_id.clone(),
                    hero_id: row.get(0)?,
                    filters: key.filters,
                    pick_rate: row.get(1)?,
                    win_rate: row.get(2)?,
                    fetched_at: row.get(3)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::db::text::from_text;
    use crate::domain::{Input, RankTier, Region};

    const FETCHED: &str = "2026-12-03T10:00:00Z";

    fn key(patch: &str, map_id: &str, rank_tier: RankTier) -> SnapshotKey {
        SnapshotKey {
            patch: patch.into(),
            map_id: map_id.into(),
            filters: StatsFilters {
                rank_tier,
                input: Input::Pc,
                region: Region::Europe,
            },
        }
    }

    fn rates(hero_id: &str, pick_rate: f64, win_rate: f64) -> HeroRates {
        HeroRates {
            hero_id: hero_id.into(),
            pick_rate,
            win_rate,
        }
    }

    #[test]
    fn saves_and_reads_a_snapshot() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let kings_row = key("2026.11.05", "kings-row", RankTier::All);
        let stats = db.with(|connection| {
            let saved = replace_snapshot(
                connection,
                &kings_row,
                &[rates("reinhardt", 17.9, 54.4), rates("ana", 29.1, 47.9)],
                FETCHED,
            )?;
            assert_eq!(saved, 2);
            read_snapshot(connection, &kings_row)
        })?;
        let heroes: Vec<&str> = stats.iter().map(|stat| stat.hero_id.as_str()).collect();
        assert_eq!(heroes, ["ana", "reinhardt"]);
        assert_eq!(
            stats.first().map(|ana| (ana.pick_rate, ana.win_rate)),
            Some((29.1, 47.9))
        );
        assert!(
            stats
                .iter()
                .all(|stat| stat.fetched_at == FETCHED && stat.filters == kings_row.filters)
        );
        Ok(())
    }

    #[test]
    fn tells_when_a_snapshot_was_fetched() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let kings_row = key("2026.11.05", "kings-row", RankTier::All);
        let (before, after) = db.with(|connection| {
            let before = snapshot_fetched_at(connection, &kings_row)?;
            replace_snapshot(connection, &kings_row, &[rates("ana", 29.1, 47.9)], FETCHED)?;
            Ok((before, snapshot_fetched_at(connection, &kings_row)?))
        })?;
        assert_eq!(before, None);
        assert_eq!(after.as_deref(), Some(FETCHED));
        Ok(())
    }

    #[test]
    fn a_new_snapshot_replaces_the_old_one() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let kings_row = key("2026.11.05", "kings-row", RankTier::All);
        let stats = db.with(|connection| {
            replace_snapshot(
                connection,
                &kings_row,
                &[rates("ana", 29.1, 47.9), rates("lucio", 3.5, 47.3)],
                FETCHED,
            )?;
            replace_snapshot(
                connection,
                &kings_row,
                &[rates("ana", 30.0, 48.0)],
                "2026-12-03T17:00:00Z",
            )?;
            read_snapshot(connection, &kings_row)
        })?;
        assert_eq!(stats.len(), 1);
        assert_eq!(
            stats.first().map(|ana| ana.fetched_at.as_str()),
            Some("2026-12-03T17:00:00Z")
        );
        Ok(())
    }

    #[test]
    fn snapshots_with_other_keys_stay_apart() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let all_ranks = key("2026.11.05", "kings-row", RankTier::All);
        let diamond = key("2026.11.05", "kings-row", RankTier::Diamond);
        let old_patch = key("2026.11.03", "kings-row", RankTier::All);
        let (diamond_stats, old_stats) = db.with(|connection| {
            replace_snapshot(connection, &all_ranks, &[rates("ana", 29.1, 47.9)], FETCHED)?;
            replace_snapshot(connection, &diamond, &[rates("ana", 42.6, 49.0)], FETCHED)?;
            replace_snapshot(connection, &all_ranks, &[], FETCHED)?;
            Ok((
                read_snapshot(connection, &diamond)?,
                read_snapshot(connection, &old_patch)?,
            ))
        })?;
        assert_eq!(diamond_stats.first().map(|ana| ana.pick_rate), Some(42.6));
        assert!(old_stats.is_empty());
        Ok(())
    }

    #[test]
    fn filters_are_stored_as_contract_text() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let diamond = key("2026.11.05", "kings-row", RankTier::Diamond);
        let stored: String = db.with(|connection| {
            replace_snapshot(connection, &diamond, &[rates("ana", 1.0, 2.0)], FETCHED)?;
            Ok(connection
                .query_row("SELECT rank_tier FROM hero_map_stats", [], |row| row.get(0))?)
        })?;
        assert_eq!(stored, "diamond");
        assert_eq!(from_text::<RankTier>(stored)?, RankTier::Diamond);
        Ok(())
    }
}
