//! Writes `data/snapshots/<patch>.json`: the current patch's stats for every map with the
//! seed filters, fetched through the app's own throttled source (one request per second).
//!
//! Run from `apps/desktop/src-tauri`: `cargo run --example fetch_seed_snapshot`, then add the
//! file to `BUNDLED_SEEDS` in `src/services/seed.rs`. If any map fails, nothing is written
//! and the run fails; `-- --allow-partial` writes the maps that worked.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use ow_meta_lib::db::{self, Database};
use ow_meta_lib::services::{
    RefreshClock, RefreshRequest, Refresher, SEED_FILTERS, SeedSnapshot, export_seed_snapshot,
    seed_catalog,
};
use ow_meta_lib::sources::{
    OVERFAST_BASE_URL, OverFastSource, RetryPolicy, ThrottledSource, build_client,
};

/// Where seeds live, relative to this crate.
const SNAPSHOT_DIR: &str = "../../../data/snapshots";
/// Writes the seed even if some maps failed. CI rejects such a seed (it must cover every
/// map), so this is for looking at the data, not for committing it.
const ALLOW_PARTIAL: &str = "--allow-partial";

fn main() -> Result<(), Box<dyn Error>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(fetch_and_write())
}

async fn fetch_and_write() -> Result<(), Box<dyn Error>> {
    let allow_partial = std::env::args().any(|arg| arg == ALLOW_PARTIAL);
    let database = Arc::new(Database::open_in_memory()?);
    database.with(seed_catalog)?;
    let (patch, failed) = refresh_all_maps(&database).await?;
    if !failed.is_empty() && !allow_partial {
        return Err(format!(
            "nothing written: {} maps failed ({}). Run again, or pass {ALLOW_PARTIAL}.",
            failed.len(),
            failed.join(", ")
        )
        .into());
    }
    let seed = database.with(|connection| export_seed_snapshot(connection, &patch))?;
    write_seed(&seed)
}

/// Refreshes every catalog map with the seed filters, one request per second. Returns the
/// current patch and the ids of the maps that failed; one failure does not stop the rest.
async fn refresh_all_maps(
    database: &Arc<Database>,
) -> Result<(String, Vec<String>), Box<dyn Error>> {
    let source = ThrottledSource::new(
        OverFastSource::new(build_client()?, OVERFAST_BASE_URL),
        RetryPolicy::default(),
    );
    let refresher = Refresher::new(Arc::clone(database), source);
    let mut patch = None;
    let mut failed = Vec::new();
    for map in database.with(|connection| db::all_maps(connection))? {
        let request = RefreshRequest {
            map_id: map.id.clone(),
            filters: SEED_FILTERS,
        };
        match refresher.refresh(request, RefreshClock::now()).await {
            Ok(result) => {
                println!("{}: {} heroes", map.id, result.entries_saved);
                patch = Some(result.patch);
            }
            Err(error) => {
                eprintln!("{}: failed, {error}", map.id);
                failed.push(map.id);
            }
        }
    }
    let patch = patch.ok_or("no map could be fetched")?;
    Ok((patch, failed))
}

/// Writes `data/snapshots/<patch>.json`, pretty-printed so a new seed diffs cleanly.
fn write_seed(seed: &SeedSnapshot) -> Result<(), Box<dyn Error>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(SNAPSHOT_DIR)
        .join(format!("{}.json", seed.patch));
    std::fs::create_dir_all(path.parent().ok_or("snapshot path has no parent")?)?;
    std::fs::write(&path, serde_json::to_string_pretty(seed)? + "\n")?;
    println!("wrote {} ({} maps)", path.display(), seed.maps.len());
    Ok(())
}
