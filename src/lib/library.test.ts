import { expect, test } from 'vitest';
import { addItem, bookmarksIn, canMove, changeItem, combine, emptyLibrary, fill, findItem, foldersIn, holes, moveBeside, moveInto, pieces, readLibrary, withoutItem, type Folder, type Item } from './library';

const mark = (id: string, folder = `/${id}`): Item => ({ id, name: id, server: null, folder });
const dir = (id: string, ...items: Item[]): Folder => ({ id, name: id, color: 'blue', open: true, items });
const shape = (items: Item[]): string => items.map((x) => ('items' in x ? `${x.id}(${shape(x.items)})` : x.id)).join(' ');
const tree = () => [dir('A', mark('1'), dir('B', mark('2'))), mark('3')];

test('bookmarks move between folders, never inside themselves', () => {
  const items = tree();
  expect(shape(moveInto(items, '3', 'B'))).toBe('A(1 B(2 3))');
  expect(shape(moveInto(items, 'B', null))).toBe('A(1) 3 B(2)');
  expect(shape(moveBeside(items, '3', '1', false))).toBe('A(3 1 B(2))');
  expect(shape(moveBeside(items, '1', '3', true))).toBe('A(B(2)) 3 1');
  expect(canMove(items, 'A', 'B')).toBe(false);
  expect(moveInto(items, 'A', 'B')).toBe(items);
  expect(moveBeside(items, 'A', '2', true)).toBe(items);
  expect(shape(withoutItem(items, 'B'))).toBe('A(1) 3');
  expect(shape(addItem(items, 'B', mark('4')))).toBe('A(1 B(2 4)) 3');
  expect(findItem(changeItem(items, '2', { name: 'two' }), '2')?.name).toBe('two');
  expect(bookmarksIn(items)).toHaveLength(3);
  expect(foldersIn(items).map((x) => x.depth)).toEqual([0, 1]);
});

test('favorites have parts that change', () => {
  const command = 'tail -f {{file}} -n {{ lines }} {{file}} ${HOME}';
  expect(holes(command)).toEqual(['file', 'lines']);
  expect(fill(command, { file: 'a$&.log', lines: '5' })).toBe('tail -f a$&.log -n 5 a$&.log ${HOME}');
  expect(pieces('a {{b}}')).toEqual([{ text: 'a ', hole: false }, { text: '{{b}}', hole: true }]);
});

test('a damaged library gives what can be used', () => {
  for (const saved of [null, 'x', {}, { bookmarks: 'x' }]) expect(readLibrary(saved)).toEqual(emptyLibrary());
  const library = readLibrary({
    bookmarks: [{ id: 'a', name: 'A', items: [{ id: 'a', name: 'same id', server: 'web' }, { name: 'nowhere' }, { name: 'presses keys', server: 'web', folder: '/a\x03rm' }, 7] }],
    favorites: [{ name: 'x' }, { name: 'ok', command: 'ls' }],
    production: ['web', 'web', 3],
  });
  expect(bookmarksIn(library.bookmarks)).toHaveLength(1);
  expect(bookmarksIn(library.bookmarks)[0].id).not.toBe('a');
  expect(library.favorites).toMatchObject([{ name: 'ok', command: 'ls' }]);
  expect(library.production).toEqual(['web']);
});

test('combining a backup joins folders and repeats nothing', () => {
  const mine = { ...emptyLibrary(), bookmarks: tree(), favorites: [{ id: 'f', name: 'n', command: 'c' }], production: ['web'] };
  expect(combine(mine, JSON.parse(JSON.stringify(mine)))).toEqual(mine);
  const added = { ...mine, bookmarks: [dir('A', mark('9'))], favorites: [{ id: 'f', name: 'other', command: 'c' }], production: ['pi'] };
  const all = combine(mine, added);
  expect(bookmarksIn(all.bookmarks).map((x) => x.name)).toEqual(['1', '2', '9', '3']);
  expect(new Set(all.favorites.map((x) => x.id)).size).toBe(2);
  expect(all.production).toEqual(['web', 'pi']);
});
