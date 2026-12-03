//! Calls the real OverFast API. Ignored by default, so CI and `cargo test` stay offline.
//! Run by hand after changing the source or the HTTP client:
//! `cargo test --test live_overfast -- --ignored`

use ow_meta_lib::domain::{Input, RankTier, Region, StatsFilters};
use ow_meta_lib::error::AppError;
use ow_meta_lib::sources::{
    OVERFAST_BASE_URL, OverFastSource, RetryPolicy, StatsRequest, StatsSource, ThrottledSource,
    build_client,
};

#[tokio::test]
#[ignore = "network: calls the live OverFast API"]
async fn fetches_kings_row_from_overfast() -> Result<(), AppError> {
    let source = ThrottledSource::new(
        OverFastSource::new(build_client()?, OVERFAST_BASE_URL),
        RetryPolicy::default(),
    );
    let request = StatsRequest {
        map_id: "kings-row".to_owned(),
        filters: StatsFilters {
            rank_tier: RankTier::Diamond,
            input: Input::Pc,
            region: Region::Europe,
        },
    };
    let rates = source.fetch_hero_rates(&request).await?;
    assert!(rates.len() > 40, "only {} heroes", rates.len());
    assert!(rates.iter().any(|rates| rates.hero_id == "ana"));
    Ok(())
}
