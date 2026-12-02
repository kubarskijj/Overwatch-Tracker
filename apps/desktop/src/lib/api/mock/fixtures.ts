import type { Catalog, Hero, Role } from '../types';

const CDN = 'https://d15f34w2p8l1cc.cloudfront.net/overwatch';

function hero(id: string, name: string, role: Role, portraitHash: string): Hero {
  return { id, name, role, portraitUrl: `${CDN}/${portraitHash}.png` };
}

// Data tables in this file are prettier-ignored to keep one entry per line.

/** A subset of the real catalog: 5 heroes per role, 3 maps of different modes, 2 patches. */
// prettier-ignore
export const CATALOG: Catalog = {
  heroes: [
    hero('ana', 'Ana', 'support', '985b06beae46b7ba3ca87d1512d0fc62ca7f206ceca58ef16fc44d43a1cc84ed'),
    hero('cassidy', 'Cassidy', 'damage', '9240cd64cc8ef58df9acbf55204ab1b5d8578f743fda5931f0dbccbd75ab841b'),
    hero('dva', 'D.Va', 'tank', 'df5a5532862d9292634fb3dc0e51a4705aa601de65e5e815513ccc663d84de56'),
    hero('genji', 'Genji', 'damage', '156b12c20b1aea872c1eeb5bb37a7de1047b2ab30ecefd0663a8925badde1ea8'),
    hero('kiriko', 'Kiriko', 'support', '408603fe037e8576078eaac5eab2fb251489ced4003b11f5f522776d43d0b83d'),
    hero('lucio', 'Lúcio', 'support', '040bb13f5123ab93faad2f95627ba184608aef4b2469a4d3003859c7087df044'),
    hero('mercy', 'Mercy', 'support', '3bfb8bd8ec827e53d870f1238ab73d8aa1f5dbfbcfaaf7f96ffcd35b5c6102ab'),
    hero('moira', 'Moira', 'support', 'f48f8485056d5d00dad195859188d23e50f7126b8b08b5646f46ef1b42f5e1de'),
    hero('reinhardt', 'Reinhardt', 'tank', '551fbe070c16fdfcc17f7f1de63af22c53e7d2f1340fc2f3172441504527bc4e'),
    hero('sigma', 'Sigma', 'tank', 'a4c032fa466c9a6d9c6974747635d7ef910027f91cd58892af0c899db565f92d'),
    hero('sojourn', 'Sojourn', 'damage', '82b8c1b8765dcb9a0ba16e343c3516bf324c771ac81e9878473280216e70a889'),
    hero('tracer', 'Tracer', 'damage', '4504f6f15cb3feaa92ecd38e01dcf751cb5abdac2e0bb52d0555727e53277502'),
    hero('widowmaker', 'Widowmaker', 'damage', '6e4702b45f196aaf51555cf57327322721f45458b17f5f0643ed008a88378259'),
    hero('winston', 'Winston', 'tank', '46a10db3aa908c590ddc4e7606376a88143d1f1306ecfbea043263040f9529a5'),
    hero('zarya', 'Zarya', 'tank', '9b6f63cc66ddf9d5e0862173c733cc0d2e574c5c89357798d91b93b2f95a7080'),
  ],
  maps: [
    { id: 'ilios', name: 'Ilios', mode: 'control' },
    { id: 'dorado', name: 'Dorado', mode: 'escort' },
    { id: 'kings-row', name: 'King’s Row', mode: 'hybrid' },
  ],
  patches: [
    { version: '2026.11.05', releasedAt: '2026-11-05', notes: 'Hotfix: Wrecking Ball grappling speed increase' },
    { version: '2026.11.03', releasedAt: '2026-11-03', notes: 'Hero balance changes, Taking Reign event' },
  ],
};

/** Pick rate and win rate in percent, per hero id. */
export type Rates = Record<string, readonly [pickRate: number, winRate: number]>;

export interface SnapshotFixture {
  patch: string;
  mapId: string;
  /** Age of the snapshot when the mock starts, so freshness does not depend on the date. */
  ageHours: number;
  rates: Rates;
}

// Numbers come from the recorded OverFast responses in src-tauri/tests/fixtures/overfast/.
// prettier-ignore
const KINGS_ROW_COMPETITIVE: Rates = {
  dva: [4.6, 43.9], reinhardt: [17.9, 54.4], winston: [5.6, 48.8], zarya: [5.3, 47.3], sigma: [9.7, 48.5],
  cassidy: [12.5, 45.3], genji: [14.0, 53.7], sojourn: [11.8, 44.1], tracer: [5.5, 48.5], widowmaker: [10.3, 53.8],
  ana: [29.1, 47.9], kiriko: [26.3, 46.4], lucio: [3.5, 47.3], mercy: [17.6, 48.9], moira: [29.7, 49.1],
};

// All-maps numbers stand in for the previous patch. Tracer is left out to show a null delta.
// prettier-ignore
const KINGS_ROW_PREVIOUS_PATCH: Rates = {
  dva: [5.6, 45.5], reinhardt: [14.0, 53.3], winston: [7.5, 52.1], zarya: [4.5, 46.5], sigma: [8.7, 48.5],
  cassidy: [15.1, 46.5], genji: [15.0, 53.7], sojourn: [11.3, 45.0], widowmaker: [7.0, 50.6],
  ana: [25.0, 46.7], kiriko: [26.7, 46.8], lucio: [5.1, 51.2], mercy: [17.8, 50.1], moira: [30.5, 50.1],
};

// Quick play numbers stand in for another map.
// prettier-ignore
const ILIOS: Rates = {
  dva: [7.1, 44.1], reinhardt: [16.9, 56.4], winston: [4.1, 50.8], zarya: [3.6, 46.9], sigma: [7.9, 49.7],
  cassidy: [10.1, 45.1], genji: [12.6, 52.5], sojourn: [7.1, 43.6], tracer: [4.4, 47.5], widowmaker: [18.6, 50.0],
  ana: [27.4, 46.9], kiriko: [17.8, 46.8], lucio: [5.0, 49.6], mercy: [23.1, 49.1], moira: [20.7, 51.3],
};

/**
 * Covers every UI state: King's Row is fresh with deltas, Ilios is stale with no previous patch,
 * Dorado has no data until it is refreshed.
 */
export const SNAPSHOTS: readonly SnapshotFixture[] = [
  { patch: '2026.11.05', mapId: 'kings-row', ageHours: 1, rates: KINGS_ROW_COMPETITIVE },
  { patch: '2026.11.03', mapId: 'kings-row', ageHours: 72, rates: KINGS_ROW_PREVIOUS_PATCH },
  { patch: '2026.11.05', mapId: 'ilios', ageHours: 8, rates: ILIOS },
];

/** Rates saved when a map without data is refreshed. */
export const REFRESH_RATES: Rates = KINGS_ROW_COMPETITIVE;
