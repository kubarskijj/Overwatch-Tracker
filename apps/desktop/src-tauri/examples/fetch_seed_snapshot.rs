//! Writes `data/snapshots/<patch>.json`: the current patch's stats for every map with the
//! seed filters, fetched through the app's own throttled source (one request per second).
//!
//! Run from `apps/desktop/src-tauri`: `cargo run --example fetch_seed_snapshot`, then add the
//! file to `BUNDLED_SEEDS` in `src/services/seed.rs`.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use ow_meta_lib::db::{self, Database};
use ow_meta_lib::services::{
    RefreshClock, RefreshRequest, Refresher, SEED_FILTERS, export_seed_snapshot, seed_catalog,
};
use ow_meta_lib::sources::{
    OVERFAST_BASE_URL, OverFastSource, RetryPolicy, ThrottledSource, build_client,
};

/// Where seeds live, relative to this crate.
const SNAPSHOT_DIR: &str = "../../../data/snapshots";

fn main() -> Result<(), Box<dyn Error>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(fetch_and_write())
}

async fn fetch_and_write() -> Result<(), Box<dyn Error>> {
    let database = Arc::new(Database::open_in_memory()?);
    database.with(seed_catalog)?;
    let source = ThrottledSource::new(
        OverFastSource::new(build_client()?, OVERFAST_BASE_URL),
        RetryPolicy::default(),
    );
    let refresher = Refresher::new(Arc::clone(&database), source);
    let mut patch = None;
    for map in database.with(|connection| db::all_maps(connection))? {
        let request = RefreshRequest {
            map_id: map.id.clone(),
            filters: SEED_FILTERS,
        };
        // One map without data must not cost the whole seed: report it and go on.
        match refresher.refresh(request, RefreshClock::now()).await {
            Ok(result) => {
                println!("{}: {} heroes", map.id, result.entries_saved);
                patch = Some(result.patch);
            }
            Err(error) => eprintln!("{}: skipped, {error}", map.id),
        }
    }
    let patch = patch.ok_or("no map could be fetched")?;
    let seed = database.with(|connection| export_seed_snapshot(connection, &patch))?;
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(SNAPSHOT_DIR)
        .join(format!("{patch}.json"));
    std::fs::create_dir_all(path.parent().ok_or("snapshot path has no parent")?)?;
    std::fs::write(&path, serde_json::to_string_pretty(&seed)? + "\n")?;
    println!("wrote {} ({} maps)", path.display(), seed.maps.len());
    Ok(())
}
