//! Why opening the DB failed, and moving a damaged file aside. The class decides what startup
//! may do with the file: the DB holds snapshot history of past patches that no source can
//! serve again, so it is never deleted.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use rusqlite::ErrorCode;
use time::OffsetDateTime;

use crate::error::AppError;

/// SQLite's side files next to a DB in WAL mode; they belong to the DB file and move with it.
const SIDE_FILE_SUFFIXES: [&str; 2] = ["-wal", "-shm"];

/// Why the DB could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// Not a SQLite file, or a damaged one: startup moves it aside and starts a fresh DB.
    #[error("the DB file is damaged: {0}")]
    Corrupt(String),
    /// Written by a newer app version: kept as is until the user updates the app.
    #[error("DB schema version {found} is newer than this app ({supported}); update the app")]
    TooNew { found: usize, supported: usize },
    /// The data dir or the file cannot be read or written: kept as is.
    #[error("cannot access the DB: {0}")]
    Io(String),
    /// Anything else, such as a failed migration: kept as is.
    #[error("cannot open the DB: {0}")]
    Other(String),
}

impl From<rusqlite::Error> for OpenError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
                Self::Corrupt(error.to_string())
            }
            Some(
                ErrorCode::CannotOpen
                | ErrorCode::PermissionDenied
                | ErrorCode::ReadOnly
                | ErrorCode::SystemIoFailure
                | ErrorCode::DiskFull
                | ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked,
            ) => Self::Io(error.to_string()),
            _ => Self::Other(error.to_string()),
        }
    }
}

impl From<OpenError> for AppError {
    fn from(error: OpenError) -> Self {
        Self::Storage(error.to_string())
    }
}

/// Renames the DB file and its side files to `<file>.broken-<UTC time>`, so a damaged DB stays
/// on disk for inspection or manual recovery. Returns the new path of the DB file.
///
/// SQLite usually deletes the side files itself when the failed connection closes; the ones
/// left behind (another process still had the DB open, or a checkpoint failed) move along, so
/// the fresh DB never picks up a log that belongs to the damaged one.
pub fn move_aside(db_path: &Path, now: OffsetDateTime) -> Result<PathBuf, OpenError> {
    let target = with_suffix(db_path, &format!(".broken-{}", file_stamp(now)));
    rename(db_path, &target)?;
    for suffix in SIDE_FILE_SUFFIXES {
        let side_file = with_suffix(db_path, suffix);
        if side_file.exists() {
            rename(&side_file, &with_suffix(&target, suffix))?;
        }
    }
    Ok(target)
}

/// `20261206T142501Z`: sorts by time and is valid in a Windows file name (no colons).
fn file_stamp(now: OffsetDateTime) -> String {
    let utc = now.to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second()
    )
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(suffix);
    PathBuf::from(name)
}

fn rename(from: &Path, to: &Path) -> Result<(), OpenError> {
    std::fs::rename(from, to)
        .map_err(|error| OpenError::Io(format!("cannot move {from:?} to {to:?}: {error}")))
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    #[test]
    fn stamps_files_in_utc_without_colons() {
        assert_eq!(
            file_stamp(datetime!(2026-12-06 16:25:01 +02:00)),
            "20261206T142501Z"
        );
    }

    #[test]
    fn moves_side_files_along_with_the_db() -> Result<(), AppError> {
        let io_error = |error: std::io::Error| AppError::Storage(error.to_string());
        let dir = std::env::temp_dir().join(format!("ow-meta-move-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(io_error)?;
        let db_path = dir.join("db.sqlite3");
        std::fs::write(&db_path, "db").map_err(io_error)?;
        std::fs::write(with_suffix(&db_path, "-wal"), "log").map_err(io_error)?;

        let moved = move_aside(&db_path, datetime!(2026-12-06 14:25:01 UTC))?;

        assert_eq!(moved, dir.join("db.sqlite3.broken-20261206T142501Z"));
        let log = std::fs::read_to_string(with_suffix(&moved, "-wal")).map_err(io_error)?;
        assert_eq!(log, "log");
        assert!(!db_path.exists());
        assert!(!with_suffix(&db_path, "-wal").exists());
        std::fs::remove_dir_all(&dir).map_err(io_error)
    }

    #[test]
    fn classifies_sqlite_errors() {
        let failure = |code| {
            OpenError::from(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(code),
                None,
            ))
        };
        assert!(matches!(
            failure(rusqlite::ffi::SQLITE_NOTADB),
            OpenError::Corrupt(_)
        ));
        assert!(matches!(
            failure(rusqlite::ffi::SQLITE_CORRUPT),
            OpenError::Corrupt(_)
        ));
        assert!(matches!(
            failure(rusqlite::ffi::SQLITE_CANTOPEN),
            OpenError::Io(_)
        ));
        assert!(matches!(
            failure(rusqlite::ffi::SQLITE_CONSTRAINT),
            OpenError::Other(_)
        ));
    }
}
