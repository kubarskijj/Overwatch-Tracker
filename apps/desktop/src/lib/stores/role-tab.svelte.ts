import type { Role } from '$lib/api';

/** The role shown in the narrow (tabs) layout; shared so the `1/2/3` shortcuts can set it. */
export const roleTab = $state<{ current: Role }>({ current: 'tank' });
