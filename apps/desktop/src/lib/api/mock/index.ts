import type {
  ApiError,
  CommandArgs,
  CommandName,
  CommandResult,
  HeroMeta,
  MapMeta,
  MetaQuery,
  RefreshRequest,
  RefreshResult,
} from '../types';
import { CATALOG, REFRESH_RATES, SNAPSHOTS, type Rates } from './fixtures';

/** Same TTL as the backend (CLAUDE.md → Data). */
const STATS_TTL_MS = 6 * 60 * 60 * 1000;
const HOUR_MS = 60 * 60 * 1000;
/** Same as the backend `domain::MIN_SAMPLE_PICK_RATE`. */
const MIN_SAMPLE_PICK_RATE = 2;
/** Constants of the backend `domain::meta_score` (ADR 0002). */
const PICK_RATE_CONFIDENCE = 5;
const WIN_EDGE_WEIGHT = 10;
const POPULARITY_WEIGHT = 0.5;
const EVEN_WIN_RATE = 50;
const MAX_RATE = 100;
/** Deltas are rounded to hundredths of a point, as in the backend. */
const DELTA_PRECISION = 100;
/** A refresh takes a moment, so the UI can show its refreshing state. */
const REFRESH_DELAY_MS = 800;

interface Snapshot {
  patch: string;
  mapId: string;
  fetchedAt: Date;
  rates: Rates;
}

type MockCommands = {
  [C in CommandName]: (args: CommandArgs<C>) => Promise<CommandResult<C>>;
};

interface MockOptions {
  now?: () => Date;
  refreshDelayMs?: number;
}

function invalidInput(message: string): ApiError {
  return { kind: 'invalid-input', message };
}

/** Mirror of the backend `domain::meta_score` (ADR 0002), so the browser preview ranks the same. */
function metaScore(winRate: number, pickRate: number): number {
  const trust = pickRate / (pickRate + PICK_RATE_CONFIDENCE);
  const edge = (winRate - EVEN_WIN_RATE) * trust;
  const popularity = (MAX_RATE * Math.log1p(pickRate)) / Math.log1p(MAX_RATE);
  return WIN_EDGE_WEIGHT * edge + POPULARITY_WEIGHT * popularity;
}

function roundDelta(current: number, previous: number | undefined): number | null {
  if (previous === undefined) return null;
  return Math.round((current - previous) * DELTA_PRECISION) / DELTA_PRECISION;
}

function toEntries(rates: Rates, previous: Rates | undefined): HeroMeta[] {
  const entries: HeroMeta[] = [];
  for (const [heroId, [pickRate, winRate]] of Object.entries(rates)) {
    const hero = CATALOG.heroes.find((candidate) => candidate.id === heroId);
    if (!hero) continue;
    const before = previous?.[heroId];
    entries.push({
      heroId,
      role: hero.role,
      winRate,
      pickRate,
      metaScore: metaScore(winRate, pickRate),
      winRateDelta: roundDelta(winRate, before?.[1]),
      pickRateDelta: roundDelta(pickRate, before?.[0]),
      lowSample: pickRate < MIN_SAMPLE_PICK_RATE,
    });
  }
  return entries.sort((a, b) => b.metaScore - a.metaScore);
}

/**
 * In-memory stand-in for the backend commands. Filters (rank, input, region) are accepted
 * but ignored: every filter combination returns the same snapshot.
 */
export function createMockCommands(options: MockOptions = {}): MockCommands {
  const now = options.now ?? (() => new Date());
  const refreshDelayMs = options.refreshDelayMs ?? REFRESH_DELAY_MS;
  const startedAt = now().getTime();
  const snapshots: Snapshot[] = SNAPSHOTS.map(({ ageHours, ...rest }) => ({
    ...rest,
    fetchedAt: new Date(startedAt - ageHours * HOUR_MS),
  }));
  const currentPatch = CATALOG.patches[0]?.version ?? '';

  const findSnapshot = (patch: string, mapId: string) =>
    snapshots.find((snapshot) => snapshot.patch === patch && snapshot.mapId === mapId);

  const assertKnownMap = (mapId: string) => {
    if (!CATALOG.maps.some((map) => map.id === mapId)) {
      throw invalidInput(`Unknown map id: ${mapId}`);
    }
  };

  async function getMapMeta({ query }: { query: MetaQuery }): Promise<MapMeta> {
    assertKnownMap(query.mapId);
    const patchIndex = CATALOG.patches.findIndex((patch) => patch.version === query.patch);
    if (patchIndex === -1) throw invalidInput(`Unknown patch: ${query.patch}`);

    const snapshot = findSnapshot(query.patch, query.mapId);
    if (!snapshot) return { entries: [], fetchedAt: null, isStale: false };

    const previousPatch = CATALOG.patches[patchIndex + 1]?.version;
    const previous = previousPatch ? findSnapshot(previousPatch, query.mapId) : undefined;
    const age = now().getTime() - snapshot.fetchedAt.getTime();
    return {
      entries: toEntries(snapshot.rates, previous?.rates),
      fetchedAt: snapshot.fetchedAt.toISOString(),
      isStale: query.patch === currentPatch && age > STATS_TTL_MS,
    };
  }

  async function refreshStats({ request }: { request: RefreshRequest }): Promise<RefreshResult> {
    assertKnownMap(request.mapId);
    await new Promise((resolve) => setTimeout(resolve, refreshDelayMs));

    const existing = findSnapshot(currentPatch, request.mapId);
    const snapshot = existing ?? {
      patch: currentPatch,
      mapId: request.mapId,
      fetchedAt: now(),
      rates: REFRESH_RATES,
    };
    snapshot.fetchedAt = now();
    if (!existing) snapshots.push(snapshot);
    return {
      patch: currentPatch,
      fetchedAt: snapshot.fetchedAt.toISOString(),
      entriesSaved: Object.keys(snapshot.rates).length,
    };
  }

  return {
    get_app_info: async () => ({ name: 'OW Meta', version: '0.1.0-mock' }),
    get_catalog: async () => structuredClone(CATALOG),
    get_map_meta: getMapMeta,
    refresh_stats: refreshStats,
  };
}

export const mockCommands = createMockCommands();
