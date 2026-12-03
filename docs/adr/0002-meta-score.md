# ADR 0002 — Meta score formula

- **Status:** proposed
- **Date:** 2026-12-03
- **Task:** 1.3 (#13)

## Context

The main screen ranks heroes per role and gives each a tier (S–D) from its percentile within the
role (DESIGN.md). It needs one number per hero that combines **win rate** and **pick rate**: the
meta score (`HeroMeta.metaScore` in `docs/api.md`).

Constraints:

- Rates are percentages `0–100`, as the source delivers them.
- The source has **no game counts** (ADR 0001), so win rate cannot be weighted by sample size
  directly. Pick rate is the only proxy.
- Only the order within a role matters: tiers come from percentiles, so the scale is free.
- It must be a pure function in Rust `domain`, unit-tested, explainable in a few lines.

Options considered:

1. **Win rate only.** Simple, but a hero picked in 1 % of games with 60 % ranks first: noise wins.
2. **Pick rate only.** Shows what is popular, not what is strong.
3. **Win rate × pick rate.** Mixes the scales badly: a 30 % pick rate dominates everything, and
   below 50 % win rate the product still grows with picks.
4. **Shrunk win-rate edge + log popularity** (chosen). Win rate counts most, low-sample win rates
   are pulled towards 50 %, popularity adds a bounded bonus.

## Decision

```text
trust      = pick_rate / (pick_rate + 5)
edge       = (win_rate − 50) × trust                 percentage points, −50…+50
popularity = 100 × ln(1 + pick_rate) / ln(101)       0…100
meta_score = 10 × edge + 0.5 × popularity
```

| Constant | Value | Meaning |
|---|---|---|
| `PICK_RATE_CONFIDENCE` | 5 | at 5 % pick rate half of the win-rate edge is trusted |
| `WIN_EDGE_WEIGHT` | 10 | points per trusted percentage point of win rate |
| `POPULARITY_WEIGHT` | 0.5 | popularity adds at most 50 points |
| `MIN_SAMPLE_PICK_RATE` | 2 | below this pick rate the UI marks the row as low sample |

Inputs outside `0–100` are clamped; NaN counts as 0. The source of truth is the doc comment of
`domain::meta_score` in `apps/desktop/src-tauri/src/domain/meta_score.rs`.

Example: King's Row, competitive, recorded fixture (ADR 0001):

| Hero | Pick % | Win % | Score |
|---|---|---|---|
| Reinhardt | 17.9 | 54.4 | 66.2 |
| Genji | 14.0 | 53.7 | 56.6 |
| Widowmaker | 10.3 | 53.8 | 51.9 |
| Moira | 29.7 | 49.1 | 29.4 |
| Ana | 29.1 | 47.9 | 19.0 |
| Lúcio | 3.5 | 47.3 | 5.2 |
| Sojourn | 11.8 | 44.1 | −13.8 |

## Consequences

- Strong and popular heroes lead; heavily picked heroes with an average win rate stay in the
  middle; rare heroes cannot top the list on a lucky win rate.
- Scale is roughly −30…+80 on real data, −430…+530 in theory. The UI must not show the raw
  number as a percentage; it shows tiers.
- The constants are a first guess, tuned on one recorded map. Revisit them once real snapshots
  for all maps exist (task 3.4). Any change updates this ADR.
- `MIN_SAMPLE_PICK_RATE` is 2 here. The `lib/api` mock uses a placeholder of 5 and should follow.
