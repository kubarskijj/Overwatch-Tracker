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

#[tokio::test]
#[ignore = "network: downloads a portrait from the live CDN"]
async fn downloads_and_shrinks_a_portrait() -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::Arc;

    use ow_meta_lib::db::{Database, upsert_heroes};
    use ow_meta_lib::domain::{Hero, Role};
    use ow_meta_lib::services::{PORTRAIT_SIZE, Portraits};
    use ow_meta_lib::sources::HttpImageSource;

    let db = Database::open_in_memory()?;
    db.with(|connection| {
        upsert_heroes(
            connection,
            &[Hero {
                id: "ana".to_owned(),
                name: "Ana".to_owned(),
                role: Role::Support,
                portrait_url: "https://d15f34w2p8l1cc.cloudfront.net/overwatch/985b06beae46b7ba3ca87d1512d0fc62ca7f206ceca58ef16fc44d43a1cc84ed.png".to_owned(),
            }],
        )
    })?;
    let dir = std::env::temp_dir().join(format!("ow-meta-live-portrait-{}", std::process::id()));
    let source = HttpImageSource::new(build_client()?);
    let portraits = Portraits::new(Arc::new(db), source, dir.clone());
    let webp = portraits.portrait("ana").await?.webp;
    let decoded = image::load_from_memory(&webp)?;
    assert_eq!(
        (decoded.width(), decoded.height()),
        (PORTRAIT_SIZE, PORTRAIT_SIZE)
    );
    let cached = std::fs::read_dir(&dir)?.filter_map(Result::ok).count();
    assert_eq!(cached, 1);
    println!("portrait: {} bytes", webp.len());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
