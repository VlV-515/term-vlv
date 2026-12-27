import { expect, test } from 'vitest';
import { connectCommand, moveNextTo, newTab, normalSizes, ordered, panesOf, place, quote, readSession, serverName, setRatio, shortPath, split, step, without, type Layout, type Tab } from './workspace';

const tab = (id: string, group: string | null = null): Tab => ({ ...newTab(null), id, group });
const ids = (tabs: Tab[]) => tabs.map((x) => x.id).join('');

test('panes split, and closing one leaves its place to the other', () => {
  let layout: Layout = split('a', 'a', 'row', 'b');
  layout = split(layout, 'b', 'column', 'c');
  expect(panesOf(layout)).toEqual(['a', 'b', 'c']);
  layout = setRatio(layout, '2', 0.25);
  const { panes, edges } = place(layout);
  expect(panes).toEqual([
    { id: 'a', left: 0, top: 0, width: 0.5, height: 1 },
    { id: 'b', left: 0.5, top: 0, width: 0.5, height: 0.25 },
    { id: 'c', left: 0.5, top: 0.25, width: 0.5, height: 0.75 },
  ]);
  expect(edges.map((edge) => edge.path)).toEqual(['', '2']);
  expect(setRatio(layout, '', 5)).toMatchObject({ ratio: 0.9 });
  expect(without(layout, 'b')).toEqual({ direction: 'row', ratio: 0.5, first: 'a', second: 'c' });
  expect(without('a', 'a')).toBeNull();
});

test('tabs follow the order of the screen', () => {
  const groups = [{ id: 'g', name: 'G', color: 'blue' as const, open: true }];
  const tabs = [tab('1'), tab('2', 'g'), tab('3'), tab('4', 'g')];
  expect(ids(ordered(tabs, groups))).toBe('2413');
  // Only between those of the same group.
  expect(ids(ordered(step(tabs, '4', -1), groups))).toBe('4213');
  expect(ids(ordered(step(tabs, '3', -1), groups))).toBe('2431');
  expect(step(tabs, '1', -1)).toBe(tabs);
  expect(ids(moveNextTo(tabs, '1', '4', true))).toBe('2341');
  expect(moveNextTo(tabs, '1', 'no', true)).toBe(tabs);
});

test('a damaged session gives what can be used', () => {
  for (const saved of [null, 'x', {}, { tabs: [] }, { tabs: [{ id: 'a' }] }]) expect(readSession(saved)).toBeNull();
  const session = readSession({
    tabs: [
      { id: 'a', name: '', group: 'gone', layout: { direction: 'row', ratio: 9, first: 'p', second: { direction: 'x' } }, focus: 'z', folders: { p: '/a', other: '/b' } },
      { id: 'b', group: 'g', layout: { direction: 'column', ratio: 'x', first: 'q', second: 'r' }, focus: 'r' },
      { id: 'c', layout: 'q' },
    ],
    groups: [{ id: 'g', name: 'G', color: 'nope' }, { id: 'h' }],
    active: 'c',
    sizes: { tabs: 9999, files: 'x' },
  })!;
  expect(session.tabs).toEqual([
    { id: 'a', name: null, group: null, layout: 'p', focus: 'p', folders: { p: '/a' } },
    { id: 'b', name: null, group: 'g', layout: { direction: 'column', ratio: 0.5, first: 'q', second: 'r' }, focus: 'r', folders: { q: null, r: null } },
  ]);
  expect(session).toMatchObject({ groups: [{ id: 'g', color: 'blue', open: true }], active: 'a', sizes: { ...normalSizes, tabs: 460 }, panel: null });
  expect(readSession(JSON.parse(JSON.stringify(session)))).toEqual(session);
});

test('commands are safe for a shell', () => {
  expect(quote('/var/www')).toBe('/var/www');
  expect(quote("it's $HOME")).toBe(`'it'\\''s $HOME'`);
  expect(quote('-oProxyCommand=x')).toBe("'-oProxyCommand=x'");
  expect(connectCommand('web')).toBe('ssh web');
  expect(connectCommand('-oProxyCommand=x')).toBe(`ssh -- '-oProxyCommand=x'`);
  expect(connectCommand('ssh://ana@box:2200')).toBe(`ssh ssh://ana@box:2200`);
  expect(['web', 'ana@web', 'ssh://ana@web:22'].map(serverName)).toEqual(['web', 'web', 'web']);
  expect(connectCommand('web', '/my site')).toBe(`ssh -t web 'cd '\\''/my site'\\'' && exec "$SHELL" -l'`);
  expect(shortPath('/Users/ana2/x', '/Users/ana')).toBe('/Users/ana2/x');
  expect(shortPath('/Users/ana/x', '/Users/ana')).toBe('~/x');
});
