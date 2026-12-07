//! Heroes, maps and patches. Upserts take a `&Connection`, so a caller can run several of
//! them in one transaction (seeding, task 1.4).

use rusqlite::Connection;

use super::text::{from_text, to_text};
use crate::domain::{GameMap, Hero, Patch};
use crate::error::AppError;

/// Inserts new heroes and updates known ones by id.
pub fn upsert_heroes(connection: &Connection, heroes: &[Hero]) -> Result<(), AppError> {
    let mut statement = connection.prepare_cached(
        "INSERT INTO heroes (id, name, role, portrait_url) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (id) DO UPDATE SET
             name = excluded.name, role = excluded.role, portrait_url = excluded.portrait_url",
    )?;
    for hero in heroes {
        let role = to_text(&hero.role)?;
        statement.execute((&hero.id, &hero.name, role, &hero.portrait_url))?;
    }
    Ok(())
}

/// Inserts new maps and updates known ones by id.
pub fn upsert_maps(connection: &Connection, maps: &[GameMap]) -> Result<(), AppError> {
    let mut statement = connection.prepare_cached(
        "INSERT INTO maps (id, name, mode) VALUES (?1, ?2, ?3)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, mode = excluded.mode",
    )?;
    for map in maps {
        statement.execute((&map.id, &map.name, to_text(&map.mode)?))?;
    }
    Ok(())
}

/// Inserts new patches and updates known ones by version.
pub fn upsert_patches(connection: &Connection, patches: &[Patch]) -> Result<(), AppError> {
    let mut statement = connection.prepare_cached(
        "INSERT INTO patches (version, released_at, notes) VALUES (?1, ?2, ?3)
         ON CONFLICT (version) DO UPDATE SET
             released_at = excluded.released_at, notes = excluded.notes",
    )?;
    for patch in patches {
        statement.execute((&patch.version, &patch.released_at, &patch.notes))?;
    }
    Ok(())
}

/// All heroes, sorted by name (contract order).
pub fn all_heroes(connection: &Connection) -> Result<Vec<Hero>, AppError> {
    let mut statement = connection
        .prepare_cached("SELECT id, name, role, portrait_url FROM heroes ORDER BY name")?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<Result<Vec<(String, String, String, String)>, _>>()?;
    rows.into_iter()
        .map(|(id, name, role, portrait_url)| {
            Ok(Hero {
                id,
                name,
                role: from_text(role)?,
                portrait_url,
            })
        })
        .collect()
}

/// The hero with `id`, if the catalog has it.
pub fn find_hero(connection: &Connection, id: &str) -> Result<Option<Hero>, AppError> {
    let mut statement = connection
        .prepare_cached("SELECT id, name, role, portrait_url FROM heroes WHERE id = ?1")?;
    let row = statement
        .query_map([id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .next()
        .transpose()?;
    row.map(
        |(id, name, role, portrait_url): (String, String, String, String)| {
            Ok(Hero {
                id,
                name,
                role: from_text(role)?,
                portrait_url,
            })
        },
    )
    .transpose()
}

/// All maps, sorted by mode (declaration order of `MapMode`), then name (contract order).
pub fn all_maps(connection: &Connection) -> Result<Vec<GameMap>, AppError> {
    let mut statement = connection.prepare_cached("SELECT id, name, mode FROM maps")?;
    let rows = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<Vec<(String, String, String)>, _>>()?;
    let mut maps = rows
        .into_iter()
        .map(|(id, name, mode)| {
            Ok(GameMap {
                id,
                name,
                mode: from_text(mode)?,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    maps.sort_by(|a, b| (a.mode, &a.name).cmp(&(b.mode, &b.name)));
    Ok(maps)
}

/// All patches, newest first: `patches[0]` is the current patch (contract order).
pub fn all_patches(connection: &Connection) -> Result<Vec<Patch>, AppError> {
    let mut statement = connection.prepare_cached(
        "SELECT version, released_at, notes FROM patches ORDER BY released_at DESC, version DESC",
    )?;
    let patches = statement
        .query_map([], |row| {
            Ok(Patch {
                version: row.get(0)?,
                released_at: row.get(1)?,
                notes: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(patches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::domain::{MapMode, Role};

    fn hero(id: &str, name: &str, role: Role) -> Hero {
        Hero {
            id: id.into(),
            name: name.into(),
            role,
            portrait_url: format!("{id}.png"),
        }
    }

    fn map(id: &str, name: &str, mode: MapMode) -> GameMap {
        GameMap {
            id: id.into(),
            name: name.into(),
            mode,
        }
    }

    fn patch(version: &str, released_at: &str) -> Patch {
        Patch {
            version: version.into(),
            released_at: released_at.into(),
            notes: String::new(),
        }
    }

    #[test]
    fn stores_and_lists_heroes_by_name() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let heroes = db.with(|connection| {
            upsert_heroes(
                connection,
                &[
                    hero("zarya", "Zarya", Role::Tank),
                    hero("ana", "Ana", Role::Support),
                ],
            )?;
            all_heroes(connection)
        })?;
        assert_eq!(
            heroes,
            vec![
                hero("ana", "Ana", Role::Support),
                hero("zarya", "Zarya", Role::Tank)
            ]
        );
        Ok(())
    }

    #[test]
    fn upsert_updates_a_known_hero() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let heroes = db.with(|connection| {
            upsert_heroes(connection, &[hero("ana", "Ana", Role::Support)])?;
            upsert_heroes(connection, &[hero("ana", "Ana Amari", Role::Support)])?;
            all_heroes(connection)
        })?;
        assert_eq!(heroes, vec![hero("ana", "Ana Amari", Role::Support)]);
        Ok(())
    }

    #[test]
    fn finds_a_hero_by_id() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let (ana, nobody) = db.with(|connection| {
            upsert_heroes(connection, &[hero("ana", "Ana", Role::Support)])?;
            Ok((
                find_hero(connection, "ana")?,
                find_hero(connection, "nobody")?,
            ))
        })?;
        assert_eq!(ana, Some(hero("ana", "Ana", Role::Support)));
        assert_eq!(nobody, None);
        Ok(())
    }

    #[test]
    fn lists_maps_by_mode_then_name() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let maps = db.with(|connection| {
            upsert_maps(
                connection,
                &[
                    map("kings-row", "King's Row", MapMode::Hybrid),
                    map("ilios", "Ilios", MapMode::Control),
                    map("busan", "Busan", MapMode::Control),
                    map("dorado", "Dorado", MapMode::Escort),
                ],
            )?;
            all_maps(connection)
        })?;
        let ids: Vec<&str> = maps.iter().map(|map| map.id.as_str()).collect();
        assert_eq!(ids, ["busan", "ilios", "dorado", "kings-row"]);
        Ok(())
    }

    #[test]
    fn lists_patches_newest_first() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let patches = db.with(|connection| {
            upsert_patches(
                connection,
                &[
                    patch("2026.11.03", "2026-11-03"),
                    patch("2026.11.05", "2026-11-05"),
                ],
            )?;
            all_patches(connection)
        })?;
        assert_eq!(
            patches.first().map(|patch| patch.version.as_str()),
            Some("2026.11.05")
        );
        Ok(())
    }
}
