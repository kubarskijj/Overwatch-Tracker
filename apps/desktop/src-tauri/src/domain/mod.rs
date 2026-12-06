//! Domain model: plain types and pure functions. Depends on nothing else in the crate.

mod map_meta;
mod meta_score;
mod patch;
mod types;

pub use map_meta::{HeroMeta, STATS_TTL, hero_meta_entries, is_stale, previous_patch};
pub use meta_score::{MAX_RATE, MIN_SAMPLE_PICK_RATE, is_low_sample, meta_score};
pub use patch::current_patch;
pub use types::{
    GameMap, Hero, HeroMapStat, HeroRates, Input, MapMode, Patch, RankTier, Region, Role,
    SnapshotKey, StatsFilters,
};
