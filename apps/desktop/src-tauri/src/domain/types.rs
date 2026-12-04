//! Core types. Field names and enum values follow `docs/api.md`, so the same serde attributes
//! read `data/static/*.json` and can back the IPC DTOs.

use serde::{Deserialize, Serialize};

/// Hero role; one column in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Tank,
    Damage,
    Support,
}

/// Role-queue map modes. Other modes (deathmatch, workshop, …) are not in the catalog.
/// Declaration order is the catalog order of map groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MapMode {
    Control,
    Escort,
    Hybrid,
    Push,
    Flashpoint,
    Clash,
}

/// Competitive rank filter; `All` means no rank filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RankTier {
    All,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Emerald,
    Diamond,
    Master,
    Grandmaster,
}

/// Input device filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Input {
    Pc,
    Console,
}

/// Region filter. The source has no "all regions" (ADR 0001).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Region {
    Europe,
    Americas,
    Asia,
}

/// A playable hero, as in `data/static/heroes.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hero {
    /// Source key, lower-kebab-case (`"ana"`); stable, never translated.
    pub id: String,
    pub name: String,
    pub role: Role,
    pub portrait_url: String,
}

/// A role-queue map, as in `data/static/maps.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMap {
    /// Source key, lower-kebab-case (`"kings-row"`).
    pub id: String,
    pub name: String,
    pub mode: MapMode,
}

/// A game patch, as in `data/static/patches.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Patch {
    /// e.g. `"2026.11.18"`.
    pub version: String,
    /// `"YYYY-MM-DD"`.
    pub released_at: String,
    /// One-line summary, may be empty.
    pub notes: String,
}

/// Filters the source supports. One snapshot exists per (patch, map, filters).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsFilters {
    pub rank_tier: RankTier,
    pub input: Input,
    pub region: Region,
}

/// Identifies one snapshot: all hero stats fetched together for a patch, map and filters.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SnapshotKey {
    pub patch: String,
    pub map_id: String,
    pub filters: StatsFilters,
}

/// Rates of one hero, as a source reports them and as a snapshot stores them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroRates {
    pub hero_id: String,
    /// Percent, `0–100`.
    pub pick_rate: f64,
    /// Percent, `0–100`.
    pub win_rate: f64,
}

/// One hero's stats on one map, from one snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroMapStat {
    /// Patch the snapshot was tagged with (`Patch::version`).
    pub patch: String,
    pub map_id: String,
    pub hero_id: String,
    pub filters: StatsFilters,
    /// Percent, `0–100`, as delivered by the source.
    pub pick_rate: f64,
    /// Percent, `0–100`, as delivered by the source.
    pub win_rate: f64,
    /// When the snapshot was fetched, ISO 8601 UTC (`"2026-12-02T21:05:15Z"`).
    pub fetched_at: String,
}

impl From<HeroMapStat> for HeroRates {
    fn from(stat: HeroMapStat) -> Self {
        Self {
            hero_id: stat.hero_id,
            pick_rate: stat.pick_rate,
            win_rate: stat.win_rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_static_json_shapes() -> Result<(), serde_json::Error> {
        let hero: Hero = serde_json::from_str(
            r#"{ "id": "ana", "name": "Ana", "role": "support", "portraitUrl": "ana.png" }"#,
        )?;
        assert_eq!(hero.role, Role::Support);
        assert_eq!(hero.portrait_url, "ana.png");

        let map: GameMap = serde_json::from_str(
            r#"{ "id": "kings-row", "name": "King's Row", "mode": "hybrid" }"#,
        )?;
        assert_eq!(map.mode, MapMode::Hybrid);

        let patch: Patch = serde_json::from_str(
            r#"{ "version": "2026.11.05", "releasedAt": "2026-11-05", "notes": "" }"#,
        )?;
        assert_eq!(patch.released_at, "2026-11-05");
        Ok(())
    }

    #[test]
    fn writes_contract_enum_values() -> Result<(), serde_json::Error> {
        let filters = StatsFilters {
            rank_tier: RankTier::Grandmaster,
            input: Input::Pc,
            region: Region::Americas,
        };
        assert_eq!(
            serde_json::to_string(&filters)?,
            r#"{"rankTier":"grandmaster","input":"pc","region":"americas"}"#
        );
        Ok(())
    }

    #[test]
    fn rejects_unknown_enum_values() {
        assert!(serde_json::from_str::<MapMode>(r#""deathmatch""#).is_err());
    }
}
