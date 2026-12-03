//! Domain model: plain types and pure functions. Depends on nothing else in the crate.

mod meta_score;
mod patch;
mod types;

pub use meta_score::{MIN_SAMPLE_PICK_RATE, is_low_sample, meta_score};
pub use patch::current_patch;
pub use types::{
    GameMap, Hero, HeroMapStat, HeroRates, Input, MapMode, Patch, RankTier, Region, Role,
    SnapshotKey, StatsFilters,
};
