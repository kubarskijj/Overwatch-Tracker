//! How strong a hero is in the current meta. Changes to the formula need an ADR
//! (see `docs/adr/0002-meta-score.md`).

/// Pick rate (percent) below which a hero's stats are flagged as a low sample in the UI.
/// The source has no game counts, so pick rate stands in for sample size (ADR 0001).
pub const MIN_SAMPLE_PICK_RATE: f64 = 2.0;

/// Pick rate (percent) at which half of a hero's win-rate edge is trusted. Lower pick rates
/// pull the win rate harder towards 50 %, because it rests on fewer games.
const PICK_RATE_CONFIDENCE: f64 = 5.0;
/// Points per percentage point of (trusted) win rate above 50 %.
const WIN_EDGE_WEIGHT: f64 = 10.0;
/// Points per point of popularity (`0–100`).
const POPULARITY_WEIGHT: f64 = 0.5;
const EVEN_WIN_RATE: f64 = 50.0;
/// Rates are percentages: `0–100`.
pub const MAX_RATE: f64 = 100.0;

/// Meta score of a hero from its win rate and pick rate, both in percent (`0–100`).
/// Higher is better.
///
/// ```text
/// trust      = pick_rate / (pick_rate + 5)
/// edge       = (win_rate − 50) × trust                    percentage points, −50…+50
/// popularity = 100 × ln(1 + pick_rate) / ln(101)          0…100, log scale
/// meta_score = 10 × edge + 0.5 × popularity
/// ```
///
/// - Winning matters most: one trusted point of win rate is worth 10 points.
/// - Popularity adds up to 50 points: a hero the players keep picking is part of the meta even
///   at a 50 % win rate. The log scale stops a 30 % pick rate from drowning out the win rate.
/// - `trust` stands in for sample size, which the source does not give: a 60 % hero at 1 %
///   pick rate ranks below a 54 % hero at 18 %.
///
/// Scale: about −430 to +530 in theory; real data lands around −30…+80. Only the order
/// within a role matters, because the UI derives tiers from percentiles.
///
/// Inputs outside `0–100` are clamped; NaN counts as 0.
pub fn meta_score(win_rate: f64, pick_rate: f64) -> f64 {
    let win_rate = to_rate(win_rate);
    let pick_rate = to_rate(pick_rate);
    let trust = pick_rate / (pick_rate + PICK_RATE_CONFIDENCE);
    let edge = (win_rate - EVEN_WIN_RATE) * trust;
    let popularity = MAX_RATE * pick_rate.ln_1p() / MAX_RATE.ln_1p();
    WIN_EDGE_WEIGHT * edge + POPULARITY_WEIGHT * popularity
}

/// Whether the stats rest on too few games to trust (pick rate below [`MIN_SAMPLE_PICK_RATE`]).
pub fn is_low_sample(pick_rate: f64) -> bool {
    to_rate(pick_rate) < MIN_SAMPLE_PICK_RATE
}

fn to_rate(value: f64) -> f64 {
    if value.is_nan() {
        return 0.0;
    }
    value.clamp(0.0, MAX_RATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 1e-9;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < TOLERANCE,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn unpicked_hero_scores_zero() {
        assert_close(meta_score(50.0, 0.0), 0.0);
        assert_close(meta_score(100.0, 0.0), 0.0);
    }

    #[test]
    fn even_win_rate_scores_popularity_only() {
        // 50 % win rate leaves only popularity: 0.5 × 100 × ln(11) / ln(101).
        assert_close(meta_score(50.0, 10.0), 50.0 * 11f64.ln() / 101f64.ln());
    }

    #[test]
    fn edges_of_the_scale() {
        let trust = 100.0 / 105.0;
        assert_close(meta_score(100.0, 100.0), 500.0 * trust + 50.0);
        assert_close(meta_score(0.0, 100.0), -500.0 * trust + 50.0);
    }

    #[test]
    fn higher_win_rate_scores_higher() {
        assert!(meta_score(55.0, 10.0) > meta_score(52.0, 10.0));
        assert!(meta_score(48.0, 10.0) > meta_score(45.0, 10.0));
    }

    #[test]
    fn more_picks_score_higher_at_a_positive_win_rate() {
        assert!(meta_score(54.0, 20.0) > meta_score(54.0, 10.0));
        assert!(meta_score(50.0, 20.0) > meta_score(50.0, 10.0));
    }

    #[test]
    fn low_sample_win_rate_is_trusted_less() {
        // A niche hero with a great win rate must not beat a popular strong one.
        assert!(meta_score(60.0, 1.0) < meta_score(54.0, 18.0));
    }

    #[test]
    fn ranks_recorded_kings_row_heroes_sensibly() {
        // (hero, pick rate, win rate) from the recorded OverFast fixture, King's Row.
        let reinhardt = meta_score(54.4, 17.9);
        let genji = meta_score(53.7, 14.0);
        let ana = meta_score(47.9, 29.1);
        let lucio = meta_score(47.3, 3.5);
        assert!(reinhardt > genji && genji > ana && ana > lucio);
    }

    #[test]
    fn clamps_out_of_range_input() {
        assert_close(meta_score(120.0, 150.0), meta_score(100.0, 100.0));
        assert_close(meta_score(-5.0, -1.0), meta_score(0.0, 0.0));
    }

    #[test]
    fn treats_nan_as_zero() {
        assert_close(meta_score(f64::NAN, 10.0), meta_score(0.0, 10.0));
        assert_close(meta_score(50.0, f64::NAN), 0.0);
    }

    #[test]
    fn flags_low_sample_below_the_threshold() {
        assert!(is_low_sample(0.0));
        assert!(is_low_sample(1.9));
        assert!(!is_low_sample(MIN_SAMPLE_PICK_RATE));
        assert!(!is_low_sample(15.0));
        assert!(is_low_sample(f64::NAN));
    }
}
