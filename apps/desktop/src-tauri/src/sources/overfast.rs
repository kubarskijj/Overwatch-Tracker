//! OverFast API (`GET /heroes/stats`), which mirrors the official Blizzard hero stats.
//! Parameters and limits: ADR 0001.

use reqwest::StatusCode;
use serde::Deserialize;

use super::{SourceError, StatsRequest, StatsSource, status_error};
use crate::domain::HeroRates;
use crate::domain::{Input, RankTier, Region};

/// The public instance. Self-hosting is the fallback if it becomes unreliable (ADR 0001).
pub const OVERFAST_BASE_URL: &str = "https://overfast-api.tekrop.fr";
const STATS_PATH: &str = "/heroes/stats";
/// Beta shows ranked play only (ADR 0001).
const GAMEMODE: &str = "competitive";
const MAX_RATE: f64 = 100.0;
/// OverFast's 400 body for a map outside the mode's pool, e.g. "Selected map 'redwood-dam' is
/// not compatible with 'competitive' gamemode."
const MAP_NOT_IN_MODE: &str = "is not compatible with";

/// [`StatsSource`] backed by OverFast. The HTTP client is passed in, so its User-Agent,
/// timeouts and rate limiting are configured in one place (task 2.2).
#[derive(Debug, Clone)]
pub struct OverFastSource {
    client: reqwest::Client,
    base_url: String,
}

impl OverFastSource {
    pub fn new(client: reqwest::Client, base_url: impl Into<String>) -> Self {
        Self {
            client,
            base_url: base_url.into(),
        }
    }
}

impl StatsSource for OverFastSource {
    async fn fetch_hero_rates(
        &self,
        request: &StatsRequest,
    ) -> Result<Vec<HeroRates>, SourceError> {
        let response = self
            .client
            .get(format!("{}{STATS_PATH}", self.base_url))
            .query(&stats_query(request))
            .send()
            .await?;
        if response.status() == StatusCode::BAD_REQUEST {
            let error = status_error(&response);
            return no_data_for_map(request, &response.text().await?).ok_or(error);
        }
        if !response.status().is_success() {
            return Err(status_error(&response));
        }
        parse_hero_rates(&response.text().await?)
    }
}

/// A map outside the competitive pool (it left the rotation, or the catalog has a map ranked
/// play never had) has no stats: an empty answer, not a broken source. `None` for any other
/// 400, which still means our request no longer fits the API. Matched on OverFast's message,
/// so if the wording changes this falls back to that error.
fn no_data_for_map(request: &StatsRequest, body: &str) -> Option<Vec<HeroRates>> {
    if !body.contains(MAP_NOT_IN_MODE) {
        return None;
    }
    log::warn!("no {GAMEMODE} stats for map {:?}: {body}", request.map_id);
    Some(Vec::new())
}

/// Query parameters for one request. All roles in one call: no `role` parameter.
fn stats_query(request: &StatsRequest) -> Vec<(&'static str, &str)> {
    let filters = &request.filters;
    let mut query = vec![
        ("platform", platform(filters.input)),
        ("gamemode", GAMEMODE),
        ("region", region(filters.region)),
        ("map", request.map_id.as_str()),
    ];
    if let Some(division) = competitive_division(filters.rank_tier) {
        query.push(("competitive_division", division));
    }
    query
}

fn platform(input: Input) -> &'static str {
    match input {
        Input::Pc => "pc",
        Input::Console => "console",
    }
}

fn region(region: Region) -> &'static str {
    match region {
        Region::Europe => "europe",
        Region::Americas => "americas",
        Region::Asia => "asia",
    }
}

/// `None` = all ranks: OverFast has no "all" value, the parameter is left out.
fn competitive_division(rank: RankTier) -> Option<&'static str> {
    match rank {
        RankTier::All => None,
        RankTier::Bronze => Some("bronze"),
        RankTier::Silver => Some("silver"),
        RankTier::Gold => Some("gold"),
        RankTier::Platinum => Some("platinum"),
        RankTier::Emerald => Some("emerald"),
        RankTier::Diamond => Some("diamond"),
        RankTier::Master => Some("master"),
        RankTier::Grandmaster => Some("grandmaster"),
    }
}

/// One entry of the response. `banrate` (competitive only) is not part of our model.
#[derive(Debug, Deserialize)]
struct StatsEntry {
    hero: String,
    pickrate: f64,
    winrate: f64,
}

/// Parses a `/heroes/stats` body. A hero with a rate outside `0–100` is skipped with a
/// warning, like unknown heroes in `refresh_stats`: one bad row should not hide the rest.
/// Only when every row is bad has the format changed.
fn parse_hero_rates(body: &str) -> Result<Vec<HeroRates>, SourceError> {
    let entries: Vec<StatsEntry> =
        serde_json::from_str(body).map_err(|error| SourceError::Format(error.to_string()))?;
    let total = entries.len();
    let rates: Vec<HeroRates> = entries.into_iter().filter_map(to_hero_rates).collect();
    if total > 0 && rates.is_empty() {
        return Err(SourceError::Format(format!(
            "all {total} rows have rates out of range"
        )));
    }
    Ok(rates)
}

fn to_hero_rates(entry: StatsEntry) -> Option<HeroRates> {
    let in_range = |rate: f64| (0.0..=MAX_RATE).contains(&rate);
    if !in_range(entry.pickrate) || !in_range(entry.winrate) {
        log::warn!(
            "skipping {}: rate out of range (pick {}, win {})",
            entry.hero,
            entry.pickrate,
            entry.winrate
        );
        return None;
    }
    Some(HeroRates {
        hero_id: entry.hero,
        pick_rate: entry.pickrate,
        win_rate: entry.winrate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::StatsFilters;

    const KINGS_ROW: &str =
        include_str!("../../tests/fixtures/overfast/stats_pc_comp_eu_kings_row.json");
    const QUICK_PLAY: &str =
        include_str!("../../tests/fixtures/overfast/stats_pc_qp_americas_kings_row.json");
    const ALL_MAPS: &str =
        include_str!("../../tests/fixtures/overfast/stats_pc_comp_eu_all_maps.json");

    fn request(rank_tier: RankTier) -> StatsRequest {
        StatsRequest {
            map_id: "kings-row".to_owned(),
            filters: StatsFilters {
                rank_tier,
                input: Input::Console,
                region: Region::Asia,
            },
        }
    }

    fn rates_of<'a>(rates: &'a [HeroRates], hero: &str) -> Option<&'a HeroRates> {
        rates.iter().find(|rates| rates.hero_id == hero)
    }

    #[test]
    fn query_has_all_filters_and_no_role() {
        assert_eq!(
            stats_query(&request(RankTier::Diamond)),
            vec![
                ("platform", "console"),
                ("gamemode", "competitive"),
                ("region", "asia"),
                ("map", "kings-row"),
                ("competitive_division", "diamond"),
            ]
        );
    }

    #[test]
    fn all_ranks_leave_out_the_division() {
        let all_ranks = request(RankTier::All);
        let query = stats_query(&all_ranks);
        assert!(
            query
                .iter()
                .all(|(name, _)| *name != "competitive_division")
        );
    }

    #[test]
    fn parses_the_recorded_map_response() -> Result<(), SourceError> {
        let rates = parse_hero_rates(KINGS_ROW)?;
        assert_eq!(rates.len(), 54);
        let ana = rates_of(&rates, "ana");
        assert_eq!(
            ana.map(|ana| (ana.pick_rate, ana.win_rate)),
            Some((29.1, 47.9))
        );
        Ok(())
    }

    #[test]
    fn parses_quick_play_without_ban_rate() -> Result<(), SourceError> {
        let rates = parse_hero_rates(QUICK_PLAY)?;
        assert_eq!(rates_of(&rates, "ana").map(|ana| ana.pick_rate), Some(27.4));
        Ok(())
    }

    #[test]
    fn parses_whole_number_rates() -> Result<(), SourceError> {
        // The all-maps fixture has `"pickrate": 25` for Ana.
        let rates = parse_hero_rates(ALL_MAPS)?;
        assert_eq!(rates_of(&rates, "ana").map(|ana| ana.pick_rate), Some(25.0));
        Ok(())
    }

    #[test]
    fn a_map_outside_the_mode_has_no_data() {
        let body = r#"{"error":"Selected map 'redwood-dam' is not compatible with 'competitive' gamemode."}"#;
        assert_eq!(
            no_data_for_map(&request(RankTier::All), body).map(|rates| rates.len()),
            Some(0)
        );
    }

    #[test]
    fn another_bad_request_stays_an_error() {
        let body = r#"{"error":"Invalid value for 'region'"}"#;
        assert!(no_data_for_map(&request(RankTier::All), body).is_none());
    }

    #[test]
    fn accepts_an_empty_answer() -> Result<(), SourceError> {
        assert!(parse_hero_rates("[]")?.is_empty());
        Ok(())
    }

    #[test]
    fn skips_a_row_with_rates_out_of_range() -> Result<(), SourceError> {
        let body = r#"[
            {"hero": "ana", "pickrate": 29.1, "winrate": 47.9},
            {"hero": "mercy", "pickrate": 0.3, "winrate": 4730}
        ]"#;
        let rates = parse_hero_rates(body)?;
        assert_eq!(rates.len(), 1);
        assert!(rates_of(&rates, "mercy").is_none());
        Ok(())
    }

    #[test]
    fn rejects_a_changed_format() {
        for body in [
            r#"{"error": "oops"}"#,
            r#"[{"hero": "ana", "pick": 1, "win": 2}]"#,
            r#"[{"hero": "ana", "pickrate": 0.3, "winrate": 4730}]"#,
            "<html>maintenance</html>",
        ] {
            assert!(
                matches!(parse_hero_rates(body), Err(SourceError::Format(_))),
                "accepted {body}"
            );
        }
    }
}
