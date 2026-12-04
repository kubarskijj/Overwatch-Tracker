# DESIGN.md — UI/UX design guide

> Ukrainian translation: [DESIGN.uk.md](DESIGN.uk.md). This English file is the source of truth;
> update both in the same commit. Architecture and code rules live in [CLAUDE.md](CLAUDE.md).

## Principles

1. **Answer in 3 seconds.** A player opens the app before a match, picks a map and immediately sees
   who is strong. Everything else is secondary.
2. **Data first, decoration last.** Numbers, tiers and hero names carry the screen; no ornaments,
   no heavy backgrounds, no video.
3. **Fast is a feature.** Every interaction responds < 100 ms. No spinners for local data, no
   blocking modals. Animations are short and optional.
4. **Dark by default.** Players open it next to the game, often at night. A light theme may come later;
   tokens make it a CSS-only change.
5. **Accessible.** Text contrast ≥ 4.5:1, borders of controls ≥ 3:1, full keyboard navigation, color is never the only signal.
6. **Our own identity.** We are a fan tool, not affiliated with Blizzard. Do not copy official
   Overwatch logos, fonts or UI chrome. Hero portraits and map images are used only as content
   identifiers, per Blizzard's fan content policy, with the disclaimer in the About screen.

## Design tokens

All values live as CSS custom properties in `apps/desktop/src/lib/styles/tokens.css`.
Components use tokens only — **no raw hex values or px literals in components**.

### Colors (dark theme)

| Token | Value | Use |
|---|---|---|
| `--color-bg` | `#0F1218` | App background |
| `--color-surface` | `#171B23` | Panels, sidebar |
| `--color-surface-raised` | `#1F2430` | Cards, rows on hover, inputs |
| `--color-border` | `#5F6980` | Dividers, outlines (≥ 3:1 on `--color-surface`, WCAG 1.4.11) |
| `--color-text` | `#E6E9EF` | Primary text |
| `--color-text-muted` | `#9AA3B2` | Labels, secondary numbers |
| `--color-accent` | `#4FB3FF` | Selection, focus ring, links |
| `--color-positive` | `#4ADE80` | Rate went up vs previous patch |
| `--color-negative` | `#F87171` | Rate went down |
| `--color-warning` | `#FBBF24` | Stale data, low sample size |

Role colors:

| Token | Value |
|---|---|
| `--color-role-tank` | `#5AA9E6` |
| `--color-role-damage` | `#F07167` |
| `--color-role-support` | `#7BD389` |

Tier colors (badge background, text is `--color-bg`):

| Tier | Token | Value |
|---|---|---|
| S | `--color-tier-s` | `#FF7A59` |
| A | `--color-tier-a` | `#FFB347` |
| B | `--color-tier-b` | `#E8D44D` |
| C | `--color-tier-c` | `#8FBF7F` |
| D | `--color-tier-d` | `#8A93A3` |

All foreground colors above measured ≥ 5:1 against `--color-bg` and `--color-surface-raised`.
Re-check contrast when adding or changing a color.

### Typography

System font stack only — **no web fonts** (zero download, instant render):

```css
--font-sans: "Segoe UI Variable", "Segoe UI", system-ui, -apple-system, "Inter", sans-serif;
--font-mono: "Cascadia Mono", ui-monospace, "SF Mono", Consolas, monospace;
```

| Token | Size / line-height | Weight | Use |
|---|---|---|---|
| `--text-xs` | 12 / 16 | 400 | Captions, sample size |
| `--text-sm` | 13 / 18 | 400 | Table cells, labels |
| `--text-md` | 15 / 22 | 500 | Hero names, body |
| `--text-lg` | 18 / 24 | 600 | Section titles (roles) |
| `--text-xl` | 24 / 32 | 700 | Screen title (map name) |

Numbers (rates, deltas) use `font-variant-numeric: tabular-nums` so columns line up.

### Spacing, radius, elevation, motion

- Spacing scale (4 px base): `--space-1: 4px`, `-2: 8px`, `-3: 12px`, `-4: 16px`, `-6: 24px`, `-8: 32px`.
- Radius: `--radius-sm: 4px` (badges), `--radius-md: 8px` (cards, inputs).
- Border width: `--border-width: 1px` for dividers and outlines.
- Elevation: borders instead of shadows; one shadow token `--shadow-popover` for dropdowns only.
- Motion: `--duration-fast: 120ms`, `--easing: cubic-bezier(.2,.8,.2,1)`. Only `opacity` and
  `transform` are animated. Respect `prefers-reduced-motion: reduce` → no animation.

## Layout

- Default window 1280 × 800, minimum 960 × 600. Layout must work at the minimum without horizontal scroll.
- Structure: top bar + left sidebar (maps) + main content (meta by role).

```
┌──────────────────────────────────────────────────────────────────────────┐
│ OW Meta   Patch [2026.11.18 ▾]  Rank [All ▾]  Input [PC ▾]   ⟳ 2h ago  │ top bar
├───────────────┬──────────────────────────────────────────────────────────┤
│ 🔍 Search map │  King's Row · Hybrid                                     │
│               │                                                          │
│ CONTROL       │  TANK            DAMAGE              SUPPORT             │
│  Busan        │  ┌─────────────┐ ┌─────────────────┐ ┌─────────────────┐ │
│  Ilios        │  │S ▣ Hero A   │ │S ▣ Hero D       │ │S ▣ Hero G       │ │
│ HYBRID        │  │  WR 54.1 ▲  │ │  WR 53.0 ▲      │ │  WR 52.7 ▼      │ │
│ ▸ King's Row  │  │  PR 12.3    │ │  PR 9.8         │ │  PR 15.1        │ │
│  Numbani      │  ├─────────────┤ ├─────────────────┤ ├─────────────────┤ │
│ ESCORT        │  │A ▣ Hero B   │ │A ▣ Hero E       │ │A ▣ Hero H       │ │
│  ...          │  │  ...        │ │  ...            │ │  ...            │ │
└───────────────┴──────────────────────────────────────────────────────────┘
```

- Sidebar: maps grouped by mode, searchable, current map highlighted with `--color-accent`.
- Main: three role columns side by side; below 1100 px width they become tabs (Tank / Damage / Support).
- Each column lists heroes sorted by meta score, grouped visually by tier.

## Screens (beta)

| Screen | Purpose |
|---|---|
| **Map meta** (main) | Heroes by role for selected map + patch + filters |
| **Patch picker** | Dropdown in the top bar; shows version + release date; latest is default |
| **About** | Data source, last refresh time, fan-content disclaimer, app version |

No other screens in beta. Hero detail pages, comparison, history charts — later.

## Components

| Component | Notes |
|---|---|
| `TopBar` | Patch, rank tier, input selectors; refresh button with "updated N ago" |
| `Select` | Native `<select>` styled with tokens (accessible and light by default) |
| `MapSidebar` | Search field + grouped list; ↑/↓ to move, Enter to select |
| `RoleColumn` | Role header (role color + icon) + list of `HeroRow` |
| `HeroRow` | Tier badge, portrait 32 px, name, win rate + delta, pick rate |
| `TierBadge` | Letter **and** color (never color alone) |
| `Delta` | ▲/▼ arrow + value + color; `—` when no previous patch data |
| `StatusBanner` | Stale / offline / error messages, inline at top of content |
| `Skeleton` | Only for first launch with empty DB |

Icons: inline SVG components, `currentColor`, 16/20 px. No icon fonts, no icon libraries.

## Data presentation rules

- Win rate and pick rate shown with one decimal: `54.1%`. Deltas with sign: `+1.2`, `−0.8`.
- Delta compares with the previous patch snapshot for the same map and filters; hidden if absent.
- Tier is derived from meta score percentile within the role (S top 10 %, A next 20 %, B 40 %,
  C 20 %, D 10 %). Thresholds are constants in `lib/domain`, not in components.
- Low sample size (pick rate below `MIN_SAMPLE_PICK_RATE`): row text muted + warning icon with tooltip.
- Tooltip on a row: exact values, sample note, fetch date.

## States

| State | Behaviour |
|---|---|
| First launch, no data | Skeleton rows + "Loading stats…"; then content |
| Cached, fresh | Content instantly |
| Cached, stale (> TTL) | Content instantly + `StatusBanner` warning with "Refresh" |
| Refreshing | Refresh icon rotates; content stays visible and interactive |
| Offline / source error | Content from cache + banner with reason; never an empty screen if cache exists |
| No data for map/patch | Empty state text: "No stats for this map in patch X" + link to latest patch |

## Interaction & accessibility

- Every interactive element reachable by Tab, visible focus ring (`2px solid var(--color-accent)`).
- Shortcuts: `Ctrl+K` focus map search, `Ctrl+R` refresh, `1/2/3` switch role tab in narrow layout.
- Hit targets ≥ 32 × 32 px.
- Hero portraits have `alt` = hero name; decorative icons `aria-hidden="true"`.
- Selections (patch, map, filters) persist between launches.

## Localization

All UI strings live in `lib/i18n` (simple key → string dictionaries, no library).
Beta languages: English (default) and Ukrainian. Hero and map names stay in English.

## Assets & performance

- Portraits: WebP, 64 × 64 (shown at 32 px for HiDPI), cached on disk after first load.
- Map thumbnails are not used in beta.
- Lists are short (~15–20 heroes per role), so no virtualization needed.
- Avoid CSS that triggers layout on hover (`width`, `height`, `top`); use `background`, `opacity`, `transform`.
