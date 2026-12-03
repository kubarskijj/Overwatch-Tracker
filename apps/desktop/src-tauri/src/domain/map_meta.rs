//! A map's meta for one query: hero entries ranked by meta score, with deltas against the
//! previous patch, and whether the data is stale. Pure; the service feeds it from the DB.

use std::collections::HashMap;
use std::time::Duration;

use serde::Serialize;

use super::{HeroMapStat, Patch, Role, is_low_sample, meta_score};

/// How long a snapshot of the current patch counts as fresh (CLAUDE.md → Caching).
pub const STATS_TTL: Duration = Duration::from_secs(6 * 60 * 60);

/// Deltas are rounded to this many hundredths of a point, hiding float noise such as
/// `48.3 - 48.0 = 0.29999999999999716`.
const DELTA_PRECISION: f64 = 100.0;

/// One hero's line on the board (`HeroMeta` in docs/api.md).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroMeta {
    pub hero_id: String,
    pub role: Role,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub meta_score: f64,
    /// Percentage points against the previous patch; `None` when there is nothing to compare.
    pub win_rate_delta: Option<f64>,
    pub pick_rate_delta: Option<f64>,
    pub low_sample: bool,
}

/// The patch released just before `version`, if the catalog has one.
pub fn previous_patch<'a>(patches: &'a [Patch], version: &str) -> Option<&'a Patch> {
    let current = patches.iter().find(|patch| patch.version == version)?;
    patches
        .iter()
        .filter(|patch| patch.released_at < current.released_at)
        .max_by(|a, b| a.released_at.cmp(&b.released_at))
}

/// Entries for every hero in `current` whose role is known, best meta score first.
/// `previous` is the same map and filters on the previous patch (may be empty).
pub fn hero_meta_entries(
    current: &[HeroMapStat],
    previous: &[HeroMapStat],
    roles: &HashMap<String, Role>,
) -> Vec<HeroMeta> {
    let before: HashMap<&str, &HeroMapStat> = previous
        .iter()
        .map(|stat| (stat.hero_id.as_str(), stat))
        .collect();
    let mut entries: Vec<HeroMeta> = current
        .iter()
        .filter_map(|stat| {
            let role = *roles.get(&stat.hero_id)?;
            let old = before.get(stat.hero_id.as_str());
            Some(HeroMeta {
                hero_id: stat.hero_id.clone(),
                role,
                win_rate: stat.win_rate,
                pick_rate: stat.pick_rate,
                meta_score: meta_score(stat.win_rate, stat.pick_rate),
                win_rate_delta: old.map(|old| delta(stat.win_rate, old.win_rate)),
                pick_rate_delta: old.map(|old| delta(stat.pick_rate, old.pick_rate)),
                low_sample: is_low_sample(stat.pick_rate),
            })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.meta_score
            .total_cmp(&a.meta_score)
            .then_with(|| a.hero_id.cmp(&b.hero_id))
    });
    entries
}

fn delta(now: f64, before: f64) -> f64 {
    ((now - before) * DELTA_PRECISION).round() / DELTA_PRECISION
}

/// Stale = older than [`STATS_TTL`] **and** of the current patch: a past patch's snapshot
/// cannot be refreshed, so it is never stale (docs/api.md).
pub fn is_stale(age: Duration, is_current_patch: bool) -> bool {
    is_current_patch && age > STATS_TTL
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Input, RankTier, Region, StatsFilters};

    fn stat(hero_id: &str, pick_rate: f64, win_rate: f64) -> HeroMapStat {
        HeroMapStat {
            patch: "p".into(),
            map_id: "ilios".into(),
            hero_id: hero_id.into(),
            filters: StatsFilters {
                rank_tier: RankTier::All,
                input: Input::Pc,
                region: Region::Europe,
            },
            pick_rate,
            win_rate,
            fetched_at: "2026-12-03T10:00:00Z".into(),
        }
    }

    fn patch(version: &str, released_at: &str) -> Patch {
        Patch {
            version: version.into(),
            released_at: released_at.into(),
            notes: String::new(),
        }
    }

    fn roles() -> HashMap<String, Role> {
        [
            ("ana", Role::Support),
            ("reinhardt", Role::Tank),
            ("sombra", Role::Damage),
        ]
        .into_iter()
        .map(|(id, role)| (id.to_owned(), role))
        .collect()
    }

    fn ids(entries: &[HeroMeta]) -> Vec<&str> {
        entries.iter().map(|entry| entry.hero_id.as_str()).collect()
    }

    #[test]
    fn ranks_by_meta_score_across_roles() {
        let current = [
            stat("sombra", 1.0, 60.0),
            stat("ana", 29.1, 47.9),
            stat("reinhardt", 17.9, 54.4),
        ];
        let entries = hero_meta_entries(&current, &[], &roles());
        assert_eq!(ids(&entries), ["reinhardt", "sombra", "ana"]);
        assert!(
            entries
                .windows(2)
                .all(|pair| pair[0].meta_score >= pair[1].meta_score)
        );
    }

    #[test]
    fn computes_deltas_against_the_previous_patch() {
        let entries = hero_meta_entries(
            &[stat("ana", 29.1, 48.3), stat("reinhardt", 17.9, 54.4)],
            &[stat("ana", 30.0, 48.0)],
            &roles(),
        );
        let ana = entries.iter().find(|entry| entry.hero_id == "ana");
        assert_eq!(ana.and_then(|ana| ana.win_rate_delta), Some(0.3));
        assert_eq!(ana.and_then(|ana| ana.pick_rate_delta), Some(-0.9));
        let reinhardt = entries.iter().find(|entry| entry.hero_id == "reinhardt");
        assert_eq!(reinhardt.and_then(|hero| hero.win_rate_delta), None);
    }

    #[test]
    fn flags_low_samples_and_skips_heroes_without_a_role() {
        let entries = hero_meta_entries(
            &[stat("sombra", 1.5, 50.0), stat("retired", 5.0, 50.0)],
            &[],
            &roles(),
        );
        assert_eq!(ids(&entries), ["sombra"]);
        assert!(entries.iter().all(|entry| entry.low_sample));
    }

    #[test]
    fn finds_the_previous_patch_by_release_date() {
        let patches = [
            patch("c", "2026-11-18"),
            patch("a", "2026-10-01"),
            patch("b", "2026-11-05"),
        ];
        let previous =
            |version| previous_patch(&patches, version).map(|patch| patch.version.as_str());
        assert_eq!(previous("c"), Some("b"));
        assert_eq!(previous("b"), Some("a"));
        assert_eq!(previous("a"), None);
        assert_eq!(previous("unknown"), None);
    }

    #[test]
    fn only_old_snapshots_of_the_current_patch_are_stale() {
        let old = STATS_TTL + Duration::from_secs(1);
        assert!(is_stale(old, true));
        assert!(!is_stale(STATS_TTL, true));
        assert!(!is_stale(old, false));
    }

    #[test]
    fn serializes_as_in_the_contract() -> Result<(), serde_json::Error> {
        let entries = hero_meta_entries(&[stat("ana", 29.1, 47.9)], &[], &roles());
        let json = serde_json::to_value(&entries)?;
        assert_eq!(json[0]["heroId"], "ana");
        assert_eq!(json[0]["role"], "support");
        assert!(json[0]["winRateDelta"].is_null());
        assert_eq!(json[0]["lowSample"], false);
        Ok(())
    }
}
