import { describe, expect, it } from 'vitest';
import { shortcutFor, type KeyPress } from './shortcuts';

function press(key: string, options: Partial<KeyPress> = {}): KeyPress {
  return {
    key,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    inEditable: false,
    ...options,
  };
}

describe('shortcutFor', () => {
  it('maps Ctrl+K to the map search and Ctrl+R to refresh', () => {
    expect(shortcutFor(press('k', { ctrlKey: true }))).toEqual({ kind: 'focus-search' });
    expect(shortcutFor(press('r', { ctrlKey: true }))).toEqual({ kind: 'refresh' });
  });

  it('accepts Caps Lock and Cmd', () => {
    expect(shortcutFor(press('K', { ctrlKey: true }))).toEqual({ kind: 'focus-search' });
    expect(shortcutFor(press('r', { metaKey: true }))).toEqual({ kind: 'refresh' });
  });

  it('works from a text field when Ctrl is held', () => {
    expect(shortcutFor(press('k', { ctrlKey: true, inEditable: true }))).toEqual({
      kind: 'focus-search',
    });
  });

  it('maps 1/2/3 to the role tabs', () => {
    expect(shortcutFor(press('1'))).toEqual({ kind: 'role-tab', role: 'tank' });
    expect(shortcutFor(press('2'))).toEqual({ kind: 'role-tab', role: 'damage' });
    expect(shortcutFor(press('3'))).toEqual({ kind: 'role-tab', role: 'support' });
  });

  it('ignores digits typed into a text field', () => {
    expect(shortcutFor(press('1', { inEditable: true }))).toBeNull();
  });

  it.each([
    press('4'),
    press('0'),
    press('k'),
    press('1', { ctrlKey: true }),
    press('r', { ctrlKey: true, shiftKey: true }),
    press('k', { ctrlKey: true, altKey: true }),
    press('2', { altKey: true }),
  ])('ignores %j', (keyPress) => {
    expect(shortcutFor(keyPress)).toBeNull();
  });
});
