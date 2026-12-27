import { expect, test } from 'vitest';
import { combine, emptyLibrary, fill, holes, moveItem, pieces, readLibrary, renameServer, setGroup, sortServers, withoutGroup, type Library } from './library';

const group = (id: string, name = id) => ({ id, name, color: 'blue' as const, open: true });
const sample = (): Library => ({
  version: 1,
  favorites: [{ id: 'f', name: 'n', command: 'c', group: 'A' }],
  groups: { favorites: [group('A')], servers: [group('S')] },
  serverGroup: { web: 'S' },
  serverOrder: ['web', 'pi'],
  production: ['web'],
});

test('favorites and servers change group, and deleting one keeps its content', () => {
  expect(setGroup(sample(), 'favorites', 'f', null).favorites[0].group).toBeNull();
  expect(setGroup(sample(), 'servers', 'pi', 'S').serverGroup).toEqual({ web: 'S', pi: 'S' });
  expect(setGroup(sample(), 'servers', 'web', null).serverGroup).toEqual({});
  const left = withoutGroup(withoutGroup(sample(), 'favorites', 'A'), 'servers', 'S');
  expect(left).toEqual({ ...sample(), groups: { favorites: [], servers: [] }, serverGroup: {}, favorites: [{ id: 'f', name: 'n', command: 'c', group: null }] });
});

test('servers and favorites are sorted, and take the group of the one beside them', () => {
  const names = (order: string[]) => sortServers([{ name: 'a' }, { name: 'b' }, { name: 'c' }], order).map((x) => x.name);
  expect(names([])).toEqual(['a', 'b', 'c']);
  expect(names(['c', 'gone', 'a'])).toEqual(['c', 'a', 'b']);
  const servers = moveItem(sample(), 'servers', 'new', 'web', false, ['web', 'pi', 'new']);
  expect([servers.serverOrder, servers.serverGroup]).toEqual([['new', 'web', 'pi'], { web: 'S', new: 'S' }]);
  expect(moveItem(sample(), 'servers', 'web', 'pi', true, ['web', 'pi'])).toMatchObject({ serverOrder: ['pi', 'web'], serverGroup: {} });
  const two = { ...sample(), favorites: [...sample().favorites, { id: 'g', name: 'm', command: 'd', group: null }] };
  expect(moveItem(two, 'favorites', 'g', 'f', false, []).favorites.map((x) => [x.id, x.group])).toEqual([['g', 'A'], ['f', 'A']]);
});

test('a server takes its group and its mark to its new name', () => {
  expect(renameServer(sample(), 'web', 'shop')).toEqual({ ...sample(), serverGroup: { shop: 'S' }, serverOrder: ['shop', 'pi'], production: ['shop'] });
  expect(renameServer(sample(), 'web', null)).toEqual({ ...sample(), serverGroup: {}, serverOrder: ['pi'], production: [] });
  expect(renameServer(sample(), 'none', 'other')).toEqual(sample());
});

test('favorites have parts that change', () => {
  const command = 'tail -f {{file}} -n {{ lines }} {{file}} ${HOME}';
  expect(holes(command)).toEqual(['file', 'lines']);
  expect(fill(command, { file: 'a$&.log', lines: '5' })).toBe('tail -f a$&.log -n 5 a$&.log ${HOME}');
  expect(pieces('a {{b}}')).toEqual([{ text: 'a ', hole: false }, { text: '{{b}}', hole: true }]);
});

test('a damaged library gives what can be used', () => {
  for (const saved of [null, 'x', {}, { favorites: 'x', groups: 7, serverGroup: [] }]) expect(readLibrary(saved)).toEqual(emptyLibrary());
  const library = readLibrary({
    favorites: [{ name: 'x' }, { name: 'ok', command: 'ls', group: 'gone' }],
    groups: { favorites: [{ name: 'no id' }], servers: [{ id: 'S', name: 'Work', color: 'unknown' }] },
    serverGroup: { web: 'S', pi: 'gone', other: 3 },
    production: ['web', 'web', 3],
  });
  expect(library.favorites).toMatchObject([{ name: 'ok', command: 'ls', group: null }]);
  expect(library.groups).toEqual({ favorites: [], servers: [{ ...group('S', 'Work') }] });
  expect(library.serverGroup).toEqual({ web: 'S' });
  expect(library.production).toEqual(['web']);
  expect(readLibrary(JSON.parse(JSON.stringify(sample())))).toEqual(sample());
});

test('a library of before, with bookmarks and without groups, still opens', () => {
  const old = { version: 1, bookmarks: [{ id: 'b', name: 'Code', server: null, folder: '/a' }], favorites: [{ id: 'f', name: 'n', command: 'c' }], production: ['web'] };
  expect(readLibrary(old)).toEqual({ ...emptyLibrary(), favorites: [{ id: 'f', name: 'n', command: 'c', group: null }], production: ['web'] });
});

test('combining a backup joins groups and repeats nothing', () => {
  expect(combine(sample(), sample())).toEqual(sample());
  const added: Library = {
    version: 1,
    favorites: [{ id: 'f', name: 'other', command: 'c', group: 'X' }, { id: 'h', name: 'new', command: 'd', group: 'Y' }],
    groups: { favorites: [group('X', 'A'), group('Y', 'B')], servers: [group('Z', 'Home')] },
    serverGroup: { web: 'Z', pi: 'Z' },
    serverOrder: ['nas', 'web'],
    production: ['pi'],
  };
  const all = combine(sample(), added);
  expect(all.groups.favorites.map((x) => x.name)).toEqual(['A', 'B']);
  expect(all.favorites.map((x) => x.group)).toEqual(['A', 'A', all.groups.favorites[1].id]);
  expect(new Set(all.favorites.map((x) => x.id)).size).toBe(3);
  expect(all.serverGroup).toEqual({ web: 'S', pi: all.groups.servers[1].id });
  expect(all.serverOrder).toEqual(['web', 'pi', 'nas']);
  expect(all.production).toEqual(['web', 'pi']);
});
