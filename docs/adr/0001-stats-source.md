# ADR 0001 — Hero stats source

- **Status:** proposed
- **Date:** 2026-12-02
- **Task:** 0.5 (#9)

## Context

The beta needs pick rate and win rate per hero, **per map**, for the current patch. Blizzard
publishes these on the official hero stats page (`overwatch.blizzard.com/<locale>/rates/`).
There are two ways to get them:

1. Parse the official page ourselves.
2. Use [OverFast API](https://overfast-api.tekrop.fr) (open source, MIT). It scrapes the same
   page and serves it as JSON.

The spike checked both on 2026-12-02 (OverFast v4.15.2).

## Findings

### OverFast `GET /heroes/stats`

| Parameter | Required | Values |
|---|---|---|
| `platform` | yes | `pc`, `console` |
| `gamemode` | yes | `competitive`, `quickplay` (role queue only) |
| `region` | yes | `europe`, `americas`, `asia` (no "all regions") |
| `map` | no | 59 map keys, e.g. `kings-row` (same keys as `GET /maps`) |
| `competitive_division` | no | `bronze` … `grandmaster` (8 values); omitted = all ranks |
| `role` | no | `tank`, `damage`, `support` |
| `order_by` | no | `(hero\|winrate\|pickrate\|banrate):(asc\|desc)` |

The **map filter works**: numbers for `kings-row` differ from the all-maps numbers
(e.g. Ana pick rate 29.1 % vs 25.0 %). No re-plan of M2 is needed.

Response: a flat array, one entry per hero (54 entries without a `role` filter).

```json
[{ "hero": "ana", "pickrate": 25, "winrate": 46.7, "banrate": 10.4 }]
```

- Rates are percentages (0–100), with one decimal place or fewer.
- `banrate` is only present in competitive mode.
- The response has **no role, no patch version, no sample size and no timestamp**. Role comes
  from `GET /heroes` (`key`, `name`, `role`, `portrait`). Every hero key in the stats matched a
  key in `/heroes`.
- Caching: `Cache-Control: public, max-age=3600` and `X-Cache-TTL` (1 h upstream cache).
- Latency: 0.17–0.6 s on a cache hit. One uncached combination took 1.4 s.

Limits of the public instance, as stated in its OpenAPI description: **30 req/s per IP
(burst 5), 10 concurrent connections**. When OverFast is throttled by Blizzard it returns
`503`; when we exceed its limits it returns `429`. Self-hosting is offered for higher throughput.

### Official page

`/en-us/rates/?input=PC&map=kings-row&region=Europe&role=All&rq=1&tier=Diamond` returns a
170 KB server-rendered HTML page. Its filters are the same as OverFast's. The data sits in the
markup, so a parser would break whenever Blizzard changes the layout. OverFast already
maintains such a parser.

## Decision

Use **OverFast `GET /heroes/stats`** as the first `StatsSource` implementation, and use
`GET /heroes` for hero roles and portraits.

- Hide it behind the `StatsSource` trait (task 2.1), so that a direct parser of the official
  page or a self-hosted OverFast can replace it without touching services.
- Map our model to its parameters: `rank_tier` → `competitive_division` (`all` = parameter
  omitted); input → `platform`. Region is required, so it becomes a setting (default `europe`).
  Mode is `competitive` for beta.
- Call once per `(map, tier, region, platform)` **without** `role`: one request returns all
  three roles.
- Fetch **lazily**: only the combination the user opens, then cache it for 6 h (our TTL is
  longer than the upstream 1 h on purpose). Filling every map × tier upfront would take about
  38 role-queue maps × 9 tiers ≈ 340 requests and would hit Blizzard throttling (`503`).
- Client: generic User-Agent; at most 1 request in flight. On `429`/`503`, back off with
  retries and keep showing cached data.

## Consequences

- We depend on a community service. Mitigation: the trait, seed snapshots (3.4), and the
  option to self-host OverFast.
- The source has no sample size, so a pick rate threshold replaces a "minimum games"
  threshold (`MIN_SAMPLE_PICK_RATE`).
- The source has no patch info. We tag each snapshot with the current patch ourselves (2.3),
  as planned.
- `maps.json` (task 1.1) must keep only role-queue modes: control, escort, hybrid, push,
  flashpoint, clash. `GET /maps` also lists deathmatch, workshop and others.

## Fixtures

The fixtures were recorded on 2026-12-02 and saved in
`apps/desktop/src-tauri/tests/fixtures/overfast/`:

| File | Request |
|---|---|
| `stats_pc_comp_eu_all_maps.json` | `platform=pc&gamemode=competitive&region=europe` |
| `stats_pc_comp_eu_kings_row.json` | … `&map=kings-row` |
| `stats_pc_comp_eu_kings_row_diamond_tank.json` | … `&map=kings-row&competitive_division=diamond&role=tank` |
| `stats_pc_qp_americas_kings_row.json` | `platform=pc&gamemode=quickplay&region=americas&map=kings-row&competitive_division=gold` (no `banrate`) |
| `heroes.json` | `GET /heroes` |
