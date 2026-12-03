const RATE_DECIMALS = 1;
const DELTA_DECIMALS = 1;
/** Typographic minus (U+2212): same width as `+`, so delta columns line up. */
const MINUS_SIGN = '−';
/** Shown instead of a delta when there is no previous patch to compare with (DESIGN.md → Delta). */
export const NO_DELTA = '—';

/** Rate in percent (`0–100`, as in the API) → `"54.1%"`. */
export function formatRate(rate: number): string {
  return `${rate.toFixed(RATE_DECIMALS)}%`;
}

/**
 * Delta in percentage points → `"+1.2"`, `"−0.8"`, `"0.0"`; `null` → `"—"`.
 * A value that rounds to zero is shown unsigned, so `-0.04` never becomes `"−0.0"`.
 */
export function formatDelta(delta: number | null): string {
  if (delta === null) return NO_DELTA;
  const rounded = Number(delta.toFixed(DELTA_DECIMALS));
  const magnitude = Math.abs(rounded).toFixed(DELTA_DECIMALS);
  if (rounded > 0) return `+${magnitude}`;
  if (rounded < 0) return `${MINUS_SIGN}${magnitude}`;
  return magnitude;
}
