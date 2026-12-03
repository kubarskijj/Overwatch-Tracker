import type { Role } from '$lib/api';
import { ROLES } from './meta';

/** App-wide keyboard shortcuts (DESIGN.md → Interaction & accessibility). */
export type Shortcut =
  { kind: 'focus-search' } | { kind: 'refresh' } | { kind: 'role-tab'; role: Role };

/** The parts of a KeyboardEvent the shortcuts depend on. */
export interface KeyPress {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  /** Focus is in a text field or select, where plain keys are typed, not shortcuts. */
  inEditable: boolean;
}

/** Values for `aria-keyshortcuts` and the hints in tooltips. */
export const SHORTCUT_KEYS = { focusSearch: 'Control+K', refresh: 'Control+R' } as const;

/** Ctrl on Windows; Cmd counts too, so the browser preview works on a Mac. */
function commandShortcut(press: KeyPress): Shortcut | null {
  switch (press.key.toLowerCase()) {
    case 'k':
      return { kind: 'focus-search' };
    case 'r':
      return { kind: 'refresh' };
    default:
      return null;
  }
}

/** `1`/`2`/`3` → tank/damage/support, without modifiers and outside text fields. */
function roleShortcut(press: KeyPress): Shortcut | null {
  if (press.inEditable) return null;
  const role = ROLES[Number(press.key) - 1];
  return /^[1-9]$/.test(press.key) && role ? { kind: 'role-tab', role } : null;
}

/** The shortcut a key press triggers, or null when it is an ordinary key. */
export function shortcutFor(press: KeyPress): Shortcut | null {
  if (press.altKey || press.shiftKey) return null;
  if (press.ctrlKey || press.metaKey) return commandShortcut(press);
  return roleShortcut(press);
}
