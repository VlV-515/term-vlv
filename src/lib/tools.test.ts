import { expect, test } from 'vitest';
import { arrange, select, steps } from './file-list';
import { duration, size } from './format';
import { cleanPaste, isRisky } from './paste';
import { SHORTCUTS, shortcutOf } from './shortcuts';
import type { FileEntry } from './types';
import menu from '../../src-tauri/src/menu.rs?raw';

test('a paste cannot end itself nor hide anything', () => {
  expect(cleanPaste('a\r\nb\rc\td\x1b[201~e\x00')).toBe('a\nb\nc\td[201~e');
  for (const text of ['a\nb', 'sudo rm x', 'true && sudo x', 'x; doas y']) expect(isRisky(text), text).toBe(true);
  for (const text of ['ls', 'ls\n', 'echo sudoku', 'man sudo']) expect(isRisky(text), text).toBe(false);
});

test('files are in order, with folders first', () => {
  const entry = (name: string, size = 0, opens = false): FileEntry => ({ name, size, opens, kind: opens ? 'folder' : 'file', modified: 0, mode: '' });
  const all = [entry('b10', 1), entry('b2', 5), entry('.hidden'), entry('z', 0, true), entry('Ábaco', 3)];
  const names = (...rest: [Parameters<typeof arrange>[1], string, boolean]) => arrange(all, ...rest).map((x) => x.name);
  expect(names({ by: 'name', up: true }, '', false)).toEqual(['z', 'Ábaco', 'b2', 'b10']);
  expect(names({ by: 'name', up: false }, '', false)).toEqual(['z', 'b10', 'b2', 'Ábaco']);
  expect(names({ by: 'size', up: false }, 'B', true)).toEqual(['b2', 'Ábaco', 'b10']);
  expect(names({ by: 'name', up: true }, 'hid', true)).toEqual(['.hidden']);
});

test('selection works as in Finder', () => {
  const list = ['a', 'b', 'c', 'd'];
  const none = { one: false, range: false };
  expect(select(list, ['a', 'b'], 'a', 'c', none)).toEqual(['c']);
  expect(select(list, ['a'], 'a', 'c', { ...none, one: true })).toEqual(['a', 'c']);
  expect(select(list, ['a', 'c'], 'a', 'c', { ...none, one: true })).toEqual(['a']);
  expect(select(list, ['d'], 'd', 'b', { ...none, range: true })).toEqual(['b', 'c', 'd']);
  expect(select(list, [], 'gone', 'b', { ...none, range: true })).toEqual(['b']);
});

test('sizes, times and paths', () => {
  expect([0, 999, 1000, 999_950, 184_300_000].map(size)).toEqual(['0 B', '999 B', '1.0 KB', '1.0 MB', '184.3 MB']);
  expect([900, 59_400, 61_000, 3_661_000].map(duration)).toEqual(['1 s', '59 s', '1 min 1 s', '1 h 1 min']);
  expect(steps('/a/b').map((x) => x.path)).toEqual(['/', '/a', '/a/b']);
});

test('the menu of macOS and the interface have the same shortcuts', () => {
  const names: Record<string, string> = { Cmd: '⌘', Shift: '⇧', Alt: '⌥', Up: '↑', Down: '↓' };
  const ofMenu = [...menu.matchAll(/item\("([\w-]+)", "[^"]*", "[^"]*", "(Cmd[^"]+)"\)/g)]
    .filter(([, id]) => id !== 'quit')
    .map(([, id, keys]) => [id, keys.split('+').map((key) => names[key] ?? key).join('')]);
  const sorted = (keys: string) => [...keys].sort().join('');
  expect(Object.fromEntries(ofMenu.map(([id, keys]) => [id, sorted(keys)]))).toEqual(Object.fromEntries(SHORTCUTS.map(({ id, keys }) => [id, sorted(keys)])));
  expect(shortcutOf({ metaKey: true, ctrlKey: false, shiftKey: true, altKey: false, code: 'KeyB' })).toBe('bookmarks');
  expect(shortcutOf({ metaKey: true, ctrlKey: false, shiftKey: false, altKey: false, code: 'Digit3' })).toBe('tab-3');
  expect(shortcutOf({ metaKey: false, ctrlKey: true, shiftKey: false, altKey: false, code: 'KeyB' })).toBeNull();
});
