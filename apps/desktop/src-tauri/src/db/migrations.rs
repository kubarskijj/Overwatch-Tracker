//! Versioned schema. `PRAGMA user_version` holds how many migrations ran. Append new
//! migrations to the list; never edit one that has shipped.

use rusqlite::Connection;

use super::OpenError;

/// No foreign keys from stats to the catalog: the source can report a hero the bundled
/// catalog does not know yet, and that must not make a whole snapshot fail.
const MIGRATIONS: &[&str] = &[
    // 1: catalog and stats snapshots.
    "
    CREATE TABLE heroes (
        id           TEXT PRIMARY KEY,
        name         TEXT NOT NULL,
        role         TEXT NOT NULL,
        portrait_url TEXT NOT NULL
    ) STRICT;

    CREATE TABLE maps (
        id   TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        mode TEXT NOT NULL
    ) STRICT;

    CREATE TABLE patches (
        version     TEXT PRIMARY KEY,
        released_at TEXT NOT NULL,
        notes       TEXT NOT NULL
    ) STRICT;

    -- One snapshot = all rows with the same (patch, map_id, rank_tier, input, region).
    CREATE TABLE hero_map_stats (
        patch      TEXT NOT NULL,
        map_id     TEXT NOT NULL,
        rank_tier  TEXT NOT NULL,
        input      TEXT NOT NULL,
        region     TEXT NOT NULL,
        hero_id    TEXT NOT NULL,
        pick_rate  REAL NOT NULL,
        win_rate   REAL NOT NULL,
        fetched_at TEXT NOT NULL,
        PRIMARY KEY (patch, map_id, rank_tier, input, region, hero_id)
    ) STRICT, WITHOUT ROWID;
    ",
];

/// How many migrations this DB has seen (`PRAGMA user_version`).
fn schema_version(connection: &Connection) -> Result<usize, OpenError> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    usize::try_from(version)
        .map_err(|_| OpenError::Other(format!("invalid DB schema version {version}")))
}

fn set_schema_version(connection: &Connection, version: usize) -> Result<(), OpenError> {
    let version = i64::try_from(version)
        .map_err(|_| OpenError::Other(format!("schema version {version} too large")))?;
    connection.pragma_update(None, "user_version", version)?;
    Ok(())
}

/// Fails with `TooNew` for a DB written by a newer app. Only reads, so it can run before
/// anything (such as switching to WAL) rewrites the file header.
pub fn check_supported(connection: &Connection) -> Result<usize, OpenError> {
    let applied = schema_version(connection)?;
    if applied > MIGRATIONS.len() {
        return Err(OpenError::TooNew {
            found: applied,
            supported: MIGRATIONS.len(),
        });
    }
    Ok(applied)
}

/// Applies the migrations this DB has not seen yet, each in its own transaction.
pub fn run(connection: &mut Connection) -> Result<(), OpenError> {
    let applied = check_supported(connection)?;
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        set_schema_version(&transaction, index + 1)?;
        transaction.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::error::AppError;

    #[test]
    fn brings_a_new_db_to_the_latest_version() -> Result<(), AppError> {
        let mut connection = Connection::open_in_memory()?;
        run(&mut connection)?;
        assert_eq!(schema_version(&connection)?, MIGRATIONS.len());
        Ok(())
    }

    #[test]
    fn running_twice_changes_nothing() -> Result<(), AppError> {
        let mut connection = Connection::open_in_memory()?;
        run(&mut connection)?;
        run(&mut connection)?;
        assert_eq!(schema_version(&connection)?, MIGRATIONS.len());
        Ok(())
    }

    #[test]
    fn refuses_a_db_from_a_newer_app() -> Result<(), AppError> {
        let mut connection = Connection::open_in_memory()?;
        set_schema_version(&connection, MIGRATIONS.len() + 1)?;
        assert!(matches!(
            run(&mut connection),
            Err(OpenError::TooNew { found, supported })
                if found == MIGRATIONS.len() + 1 && supported == MIGRATIONS.len()
        ));
        Ok(())
    }
}
