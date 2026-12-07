//! The catalog (heroes, maps, patches): seeded from `data/static/*.json`, which is compiled
//! into the binary, and read by `get_catalog`.

use std::sync::Arc;

use rusqlite::Connection;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::db::{self, Database};
use crate::domain::{GameMap, Hero, Patch};
use crate::error::AppError;

use super::portrait_url;

const HEROES_JSON: &str = include_str!("../../../../../data/static/heroes.json");
const MAPS_JSON: &str = include_str!("../../../../../data/static/maps.json");
const PATCHES_JSON: &str = include_str!("../../../../../data/static/patches.json");

/// Everything the UI needs to build its selectors (`Catalog` in docs/api.md).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    /// Sorted by name.
    pub heroes: Vec<Hero>,
    /// Sorted by mode, then name.
    pub maps: Vec<GameMap>,
    /// Newest first; `patches[0]` is the current patch.
    pub patches: Vec<Patch>,
}

/// The catalog bundled with this build.
fn bundled_catalog() -> Result<Catalog, AppError> {
    Ok(Catalog {
        heroes: parse("heroes.json", HEROES_JSON)?,
        maps: parse("maps.json", MAPS_JSON)?,
        patches: parse("patches.json", PATCHES_JSON)?,
    })
}

fn parse<T: DeserializeOwned>(file: &str, json: &str) -> Result<Vec<T>, AppError> {
    serde_json::from_str(json)
        .map_err(|error| AppError::Internal(format!("bundled {file} is invalid: {error}")))
}

/// Writes the bundled catalog into the DB, in one transaction.
///
/// Runs on every start, not only the first: upserts are idempotent and take a few
/// milliseconds, and an app update that ships new heroes, maps or patches reaches existing
/// installs without a migration. Entries removed from the JSON stay, because old snapshots
/// may still refer to them.
pub fn seed_catalog(connection: &mut Connection) -> Result<(), AppError> {
    let catalog = bundled_catalog()?;
    let transaction = connection.transaction()?;
    db::upsert_heroes(&transaction, &catalog.heroes)?;
    db::upsert_maps(&transaction, &catalog.maps)?;
    db::upsert_patches(&transaction, &catalog.patches)?;
    transaction.commit()?;
    Ok(())
}

/// The catalog as stored, in contract order. Portrait URLs point at the app's portrait
/// scheme (cached on disk); the DB keeps the remote URL to download from.
pub async fn get_catalog(db: &Arc<Database>) -> Result<Catalog, AppError> {
    db.with_blocking(|connection| {
        let heroes = db::all_heroes(connection)?
            .into_iter()
            .map(|hero| Hero {
                portrait_url: portrait_url(&hero.id, &hero.portrait_url),
                ..hero
            })
            .collect();
        Ok(Catalog {
            heroes,
            maps: db::all_maps(connection)?,
            patches: db::all_patches(connection)?,
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seeded() -> Result<Arc<Database>, AppError> {
        let db = Database::open_in_memory()?;
        db.with(seed_catalog)?;
        Ok(Arc::new(db))
    }

    #[test]
    fn bundled_json_is_valid_and_complete() -> Result<(), AppError> {
        let catalog = bundled_catalog()?;
        assert!(
            catalog.heroes.len() >= 40,
            "{} heroes",
            catalog.heroes.len()
        );
        assert!(catalog.maps.len() >= 20, "{} maps", catalog.maps.len());
        assert!(!catalog.patches.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn get_catalog_returns_the_seeded_catalog_in_contract_order() -> Result<(), AppError> {
        let bundled = bundled_catalog()?;
        let catalog = get_catalog(&seeded()?).await?;
        assert_eq!(catalog.heroes.len(), bundled.heroes.len());
        assert_eq!(catalog.maps.len(), bundled.maps.len());
        assert_eq!(catalog.patches.len(), bundled.patches.len());
        assert!(catalog.heroes.is_sorted_by(|a, b| a.name <= b.name));
        assert!(
            catalog
                .maps
                .is_sorted_by(|a, b| (a.mode, &a.name) <= (b.mode, &b.name))
        );
        assert!(
            catalog
                .patches
                .is_sorted_by(|a, b| a.released_at >= b.released_at)
        );
        Ok(())
    }

    #[tokio::test]
    async fn seeding_twice_changes_nothing() -> Result<(), AppError> {
        let db = seeded()?;
        let once = get_catalog(&db).await?;
        db.with(seed_catalog)?;
        assert_eq!(get_catalog(&db).await?, once);
        Ok(())
    }

    #[tokio::test]
    async fn seeding_restores_bundled_values_and_keeps_extra_rows() -> Result<(), AppError> {
        let db = seeded()?;
        let edited_and_extra = db.with(|connection| {
            let mut heroes = db::all_heroes(connection)?;
            let first = heroes
                .first_mut()
                .ok_or_else(|| AppError::Internal("no heroes".into()))?;
            let original = first.name.clone();
            first.name = "Renamed".into();
            let mut extra = first.clone();
            extra.id = "retired-hero".into();
            db::upsert_heroes(connection, &[first.clone(), extra])?;
            Ok(original)
        })?;
        db.with(seed_catalog)?;
        let heroes = get_catalog(&db).await?.heroes;
        assert!(heroes.iter().any(|hero| hero.name == edited_and_extra));
        assert!(
            heroes
                .iter()
                .all(|hero| hero.name != "Renamed" || hero.id == "retired-hero")
        );
        assert!(heroes.iter().any(|hero| hero.id == "retired-hero"));
        Ok(())
    }

    #[test]
    fn serializes_as_in_the_contract() -> Result<(), AppError> {
        let catalog = bundled_catalog()?;
        let json = serde_json::to_value(&catalog).map_err(|e| AppError::Internal(e.to_string()))?;
        let hero = &json["heroes"][0];
        assert!(hero["portraitUrl"].is_string());
        assert!(json["patches"][0]["releasedAt"].is_string());
        Ok(())
    }
}
