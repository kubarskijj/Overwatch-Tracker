//! Seed snapshots: the stats of one patch for every map with the default filters, committed to
//! `data/snapshots/<patch>.json` and compiled into the binary, so the app has data on its first
//! launch, offline included. `cargo run --example fetch_seed_snapshot` writes a new one.

use std::collections::BTreeMap;

use rusqlite::{Connection, Transaction};
use serde::{Deserialize, Serialize};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

use crate::db;
use crate::domain::{HeroRates, Input, MAX_RATE, RankTier, Region, SnapshotKey, StatsFilters};
use crate::error::AppError;

use super::refresh::format_fetched_at;

/// The filters seeds are fetched with: the UI's defaults (`DEFAULT_FILTERS` in
/// `src/lib/domain/selection.ts`), i.e. what a first launch shows.
pub const SEED_FILTERS: StatsFilters = StatsFilters {
    rank_tier: RankTier::All,
    input: Input::Pc,
    region: Region::Europe,
};

/// Seeds shipped with this build, as (file name, JSON). Add a new file here after running
/// the example; keep the previous patch's seed too, it gives the first launch its deltas.
const BUNDLED_SEEDS: &[(&str, &str)] = &[(
    "2026.11.05.json",
    include_str!("../../../../../data/snapshots/2026.11.05.json"),
)];

/// One seed file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeedSnapshot {
    /// Patch the stats were tagged with (`Patch::version`).
    pub patch: String,
    pub filters: StatsFilters,
    /// The earliest fetch among the maps, RFC 3339 UTC. Imported as every map's `fetchedAt`,
    /// so the UI shows seeded data as old as it is and offers a refresh.
    pub fetched_at: String,
    /// Map id → its heroes. Sorted (map id, then hero id), so a new seed diffs cleanly.
    pub maps: BTreeMap<String, Vec<HeroRates>>,
}

/// Imports the bundled seeds in one transaction. Returns the number of map snapshots written.
///
/// Runs on every start, like the catalog seed: it only reads when the DB is up to date, and
/// an app update with a newer seed reaches existing installs.
pub fn import_seed_snapshots(connection: &mut Connection) -> Result<usize, AppError> {
    let transaction = connection.transaction()?;
    let mut written = 0;
    for (file, json) in BUNDLED_SEEDS {
        written += import_seed(&transaction, &parse_seed(file, json)?)?;
    }
    transaction.commit()?;
    Ok(written)
}

/// Reads and checks one bundled seed. CI runs this on every bundled file
/// (`bundled_seeds_cover_the_catalog_with_the_default_filters`), so a bad seed fails there,
/// not at a user's launch.
fn parse_seed(file: &str, json: &str) -> Result<SeedSnapshot, AppError> {
    let invalid =
        |reason: String| AppError::Internal(format!("bundled seed {file} is invalid: {reason}"));
    let mut seed: SeedSnapshot =
        serde_json::from_str(json).map_err(|error| invalid(error.to_string()))?;
    validate_seed(&mut seed).map_err(invalid)?;
    Ok(seed)
}

/// Checks what serde cannot, and puts `fetched_at` in the form refresh writes, so that
/// comparing the two as strings in [`import_seed`] orders them by time. Returns why the
/// seed is invalid.
fn validate_seed(seed: &mut SeedSnapshot) -> Result<(), String> {
    seed.fetched_at = canonical_fetched_at(&seed.fetched_at)?;
    for (map_id, rates) in &seed.maps {
        // Writing no rows leaves no snapshot behind, so the map would be imported again on
        // every start.
        if rates.is_empty() {
            return Err(format!("map {map_id} has no heroes"));
        }
        let out_of_range = rates
            .iter()
            .find(|rates| !is_rate(rates.pick_rate) || !is_rate(rates.win_rate));
        if let Some(rates) = out_of_range {
            return Err(format!(
                "{map_id}/{}: rate out of range (pick {}, win {})",
                rates.hero_id, rates.pick_rate, rates.win_rate
            ));
        }
    }
    Ok(())
}

/// `value` as refresh writes it: RFC 3339 in UTC with a `Z`, whole seconds.
fn canonical_fetched_at(value: &str) -> Result<String, String> {
    let parsed = OffsetDateTime::parse(value, &Rfc3339)
        .map_err(|error| format!("fetchedAt {value:?} is not RFC 3339: {error}"))?;
    format_fetched_at(parsed.to_offset(UtcOffset::UTC)).map_err(|error| error.to_string())
}

/// A percentage. NaN and infinities are outside the range too.
fn is_rate(value: f64) -> bool {
    (0.0..=MAX_RATE).contains(&value)
}

/// Writes each map of `seed`, unless the DB holds that snapshot from the same fetch or a later
/// one: a refresh by the user is never replaced by older bundled data.
fn import_seed(transaction: &Transaction, seed: &SeedSnapshot) -> Result<usize, AppError> {
    let mut written = 0;
    for (map_id, rates) in &seed.maps {
        let key = snapshot_key(&seed.patch, map_id, seed.filters);
        let stored = db::snapshot_fetched_at(transaction, &key)?;
        if stored.is_some_and(|fetched_at| fetched_at >= seed.fetched_at) {
            continue;
        }
        db::write_snapshot(transaction, &key, rates, &seed.fetched_at)?;
        written += 1;
    }
    Ok(written)
}

/// Builds a seed from the snapshots the DB holds for `patch` with [`SEED_FILTERS`].
/// Maps without a snapshot are left out.
pub fn export_seed_snapshot(
    connection: &Connection,
    patch: &str,
) -> Result<SeedSnapshot, AppError> {
    let mut maps = BTreeMap::new();
    let mut fetched = Vec::new();
    for map in db::all_maps(connection)? {
        let stats = db::read_snapshot(connection, &snapshot_key(patch, &map.id, SEED_FILTERS))?;
        // All rows of one snapshot share its fetch time.
        let Some(first) = stats.first() else {
            continue;
        };
        fetched.push(first.fetched_at.clone());
        let rates = stats.into_iter().map(HeroRates::from).collect();
        maps.insert(map.id, rates);
    }
    let fetched_at = fetched
        .into_iter()
        .min()
        .ok_or_else(|| AppError::Internal(format!("no snapshots of {patch} to export")))?;
    Ok(SeedSnapshot {
        patch: patch.to_owned(),
        filters: SEED_FILTERS,
        fetched_at,
        maps,
    })
}

fn snapshot_key(patch: &str, map_id: &str, filters: StatsFilters) -> SnapshotKey {
    SnapshotKey {
        patch: patch.to_owned(),
        map_id: map_id.to_owned(),
        filters,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::db::Database;
    use crate::services::seed_catalog;

    const OLDER: &str = "2026-12-01T10:00:00Z";
    const SEEDED: &str = "2026-12-02T10:00:00Z";
    const NEWER: &str = "2026-12-03T10:00:00Z";

    fn rates(hero_id: &str, pick_rate: f64) -> HeroRates {
        HeroRates {
            hero_id: hero_id.into(),
            pick_rate,
            win_rate: 50.0,
        }
    }

    fn seed(maps: &[&str]) -> SeedSnapshot {
        SeedSnapshot {
            patch: "2026.11.05".into(),
            filters: SEED_FILTERS,
            fetched_at: SEEDED.into(),
            maps: maps
                .iter()
                .map(|map_id| ((*map_id).to_owned(), vec![rates("ana", 25.0)]))
                .collect(),
        }
    }

    fn write(db: &Database, map_id: &str, fetched_at: &str) -> Result<usize, AppError> {
        let key = snapshot_key("2026.11.05", map_id, SEED_FILTERS);
        db.with(|connection| {
            db::replace_snapshot(connection, &key, &[rates("ana", 1.0)], fetched_at)
        })
    }

    fn import(db: &Database, seed: &SeedSnapshot) -> Result<usize, AppError> {
        db.with(|connection| {
            let transaction = connection.transaction()?;
            let written = import_seed(&transaction, seed)?;
            transaction.commit()?;
            Ok(written)
        })
    }

    fn stored_at(db: &Database, map_id: &str) -> Result<Option<String>, AppError> {
        let key = snapshot_key("2026.11.05", map_id, SEED_FILTERS);
        db.with(|connection| db::snapshot_fetched_at(connection, &key))
    }

    #[test]
    fn bundled_seeds_cover_the_catalog_with_the_default_filters() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.with(seed_catalog)?;
        let (maps, heroes, patches) = db.with(|connection| {
            Ok((
                db::all_maps(connection)?,
                db::all_heroes(connection)?,
                db::all_patches(connection)?,
            ))
        })?;
        let heroes: HashSet<String> = heroes.into_iter().map(|hero| hero.id).collect();
        for (file, json) in BUNDLED_SEEDS {
            let seed = parse_seed(file, json)?;
            assert_eq!(seed.filters, SEED_FILTERS, "{file}");
            assert_eq!(format!("{}.json", seed.patch), *file);
            assert!(
                patches.iter().any(|patch| patch.version == seed.patch),
                "{file}"
            );
            let seeded_maps: Vec<&String> = seed.maps.keys().collect();
            let catalog_maps: Vec<&String> = maps.iter().map(|map| &map.id).collect();
            assert_eq!(seeded_maps.len(), catalog_maps.len(), "{file}: maps");
            assert!(
                catalog_maps.iter().all(|id| seed.maps.contains_key(*id)),
                "{file}"
            );
            let unknown: Vec<&str> = seed
                .maps
                .values()
                .flatten()
                .map(|rates| rates.hero_id.as_str())
                .filter(|id| !heroes.contains(*id))
                .collect();
            assert!(unknown.is_empty(), "{file}: unknown heroes {unknown:?}");
        }
        Ok(())
    }

    fn reparse(seed: &SeedSnapshot) -> Result<SeedSnapshot, AppError> {
        let json =
            serde_json::to_string(seed).map_err(|error| AppError::Internal(error.to_string()))?;
        parse_seed("test.json", &json)
    }

    #[test]
    fn puts_fetched_at_in_the_refresh_form() -> Result<(), AppError> {
        for written in [
            "2026-12-02T10:00:00+00:00",
            "2026-12-02T11:00:00.75+01:00",
            "2026-12-02T10:00:00Z",
        ] {
            let seed = SeedSnapshot {
                fetched_at: written.into(),
                ..seed(&["ilios"])
            };
            assert_eq!(reparse(&seed)?.fetched_at, SEEDED, "{written}");
        }
        Ok(())
    }

    #[test]
    fn rejects_a_malformed_fetched_at() {
        for written in ["yesterday", "2026-12-02 10:00:00", ""] {
            let seed = SeedSnapshot {
                fetched_at: written.into(),
                ..seed(&["ilios"])
            };
            assert!(reparse(&seed).is_err(), "{written:?}");
        }
    }

    #[test]
    fn rejects_a_map_without_heroes() {
        let mut seed = seed(&["kings-row"]);
        seed.maps.insert("ilios".into(), Vec::new());
        assert!(reparse(&seed).is_err());
    }

    #[test]
    fn rejects_rates_out_of_range() {
        for (pick_rate, win_rate) in [(250.0, 50.0), (-1.0, 50.0), (10.0, 100.5)] {
            let mut seed = seed(&["ilios"]);
            seed.maps.insert(
                "ilios".into(),
                vec![HeroRates {
                    hero_id: "ana".into(),
                    pick_rate,
                    win_rate,
                }],
            );
            assert!(reparse(&seed).is_err(), "pick {pick_rate}, win {win_rate}");
        }
    }

    #[test]
    fn imports_the_bundled_seeds_once() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.with(seed_catalog)?;
        let mut bundled_maps = 0;
        for (file, json) in BUNDLED_SEEDS {
            bundled_maps += parse_seed(file, json)?.maps.len();
        }
        assert_eq!(db.with(import_seed_snapshots)?, bundled_maps);
        assert_eq!(db.with(import_seed_snapshots)?, 0);
        Ok(())
    }

    #[test]
    fn never_replaces_a_newer_refresh() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        write(&db, "kings-row", NEWER)?;
        write(&db, "ilios", SEEDED)?;
        assert_eq!(import(&db, &seed(&["kings-row", "ilios"]))?, 0);
        assert_eq!(stored_at(&db, "kings-row")?.as_deref(), Some(NEWER));
        Ok(())
    }

    #[test]
    fn replaces_older_data_and_fills_missing_maps() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        write(&db, "kings-row", OLDER)?;
        assert_eq!(import(&db, &seed(&["kings-row", "ilios"]))?, 2);
        assert_eq!(stored_at(&db, "kings-row")?.as_deref(), Some(SEEDED));
        assert_eq!(stored_at(&db, "ilios")?.as_deref(), Some(SEEDED));
        Ok(())
    }

    #[test]
    fn exports_fetched_maps_with_the_earliest_fetch_time() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.with(seed_catalog)?;
        write(&db, "kings-row", NEWER)?;
        write(&db, "ilios", OLDER)?;
        let seed = db.with(|connection| export_seed_snapshot(connection, "2026.11.05"))?;
        assert_eq!(seed.fetched_at, OLDER);
        assert_eq!(seed.maps.keys().collect::<Vec<_>>(), ["ilios", "kings-row"]);
        assert_eq!(seed.maps.get("ilios"), Some(&vec![rates("ana", 1.0)]));
        Ok(())
    }

    #[test]
    fn export_without_snapshots_is_an_error() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.with(seed_catalog)?;
        let exported = db.with(|connection| export_seed_snapshot(connection, "2026.11.05"));
        assert!(exported.is_err());
        Ok(())
    }
}
