/** Bookmarks in folders, favorite commands and marked servers, without anything of the screen. */
import { record } from './settings';
import { hasControl, isColor, newId, type Color } from './workspace';

export interface Bookmark {
  id: string;
  name: string;
  /** Name of the server, or `null` for this Mac. */
  server: string | null;
  /** Without a folder, the server opens where it always does. */
  folder: string | null;
}
export interface Folder {
  id: string;
  name: string;
  color: Color;
  open: boolean;
  items: Item[];
}
export type Item = Bookmark | Folder;
export interface Favorite {
  id: string;
  name: string;
  /** With `{{name}}` in the parts that change. */
  command: string;
}
export interface Library {
  version: 1;
  bookmarks: Item[];
  favorites: Favorite[];
  /** Servers marked as production. */
  production: string[];
}
export const emptyLibrary = (): Library => ({ version: 1, bookmarks: [], favorites: [], production: [] });

export const isFolder = (item: Item): item is Folder => 'items' in item;

export function findItem(items: Item[], id: string): Item | null {
  for (const item of items) {
    if (item.id === id) return item;
    const inside = isFolder(item) ? findItem(item.items, id) : null;
    if (inside) return inside;
  }
  return null;
}
export const bookmarksIn = (items: Item[]): Bookmark[] => items.flatMap((item) => (isFolder(item) ? bookmarksIn(item.items) : [item]));
/** Every folder with how deep it is. */
export const foldersIn = (items: Item[], depth = 0): { folder: Folder; depth: number }[] =>
  items.flatMap((item) => (isFolder(item) ? [{ folder: item, depth }, ...foldersIn(item.items, depth + 1)] : []));

export const withoutItem = (items: Item[], id: string): Item[] =>
  items.filter((item) => item.id !== id).map((item) => (isFolder(item) ? { ...item, items: withoutItem(item.items, id) } : item));

export const changeItem = (items: Item[], id: string, change: Partial<Folder> & Partial<Bookmark>): Item[] =>
  items.map((item): Item => {
    if (item.id === id) return { ...item, ...change } as Item;
    return isFolder(item) ? { ...item, items: changeItem(item.items, id, change) } : item;
  });

/** At the end of a folder, or of the top level with `null`. */
export function addItem(items: Item[], folder: string | null, added: Item): Item[] {
  if (folder === null) return [...items, added];
  return items.map((item) => {
    if (!isFolder(item)) return item;
    return item.id === folder ? { ...item, open: true, items: [...item.items, added] } : { ...item, items: addItem(item.items, folder, added) };
  });
}

/** A folder cannot go inside itself. */
export function canMove(items: Item[], id: string, target: string | null): boolean {
  if (id === target) return false;
  const item = findItem(items, id);
  return !!item && (target === null || !isFolder(item) || !findItem(item.items, target));
}
export function moveInto(items: Item[], id: string, folder: string | null): Item[] {
  return canMove(items, id, folder) ? addItem(withoutItem(items, id), folder, findItem(items, id)!) : items;
}
/** Next to another item, wherever it is. */
export function moveBeside(items: Item[], id: string, target: string, after: boolean): Item[] {
  if (!canMove(items, id, target)) return items;
  const item = findItem(items, id)!;
  const place = (list: Item[]): Item[] =>
    list.flatMap((x) => {
      if (x.id === target) return after ? [x, item] : [item, x];
      return [isFolder(x) ? { ...x, items: place(x.items) } : x];
    });
  return place(withoutItem(items, id));
}

const HOLE = /\{\{\s*([^{}]+?)\s*\}\}/g;
export const holes = (command: string) => [...new Set([...command.matchAll(HOLE)].map((match) => match[1]))];
export const fill = (command: string, values: Record<string, string>) => command.replace(HOLE, (hole, name) => values[name] ?? hole);
/** Pieces of a command, to paint the parts that change. */
export function pieces(command: string): { text: string; hole: boolean }[] {
  return command
    .split(/(\{\{[^{}]+\}\})/)
    .filter(Boolean)
    .map((text) => ({ text, hole: /^\{\{[^{}]+\}\}$/.test(text) }));
}

const text = (value: unknown): value is string => typeof value === 'string' && value.trim() !== '';
const list = (value: unknown) => (Array.isArray(value) ? value : []);

function readItems(saved: unknown, seen: Set<string>, depth = 0): Item[] {
  return list(saved).flatMap((value): Item[] => {
    const from = record(value);
    if (!text(from.name)) return [];
    const id = text(from.id) && !seen.has(from.id) ? from.id : newId();
    seen.add(id);
    if (Array.isArray(from.items)) {
      const items = depth < 32 ? readItems(from.items, seen, depth + 1) : [];
      return [{ id, name: from.name, color: isColor(from.color) ? from.color : 'blue', open: from.open !== false, items }];
    }
    const server = text(from.server) ? from.server : null;
    const folder = text(from.folder) ? from.folder : null;
    // Nothing real has them, and they could press keys in the terminal.
    if (hasControl(`${server}${folder}`)) return [];
    return server || folder ? [{ id, name: from.name, server, folder }] : [];
  });
}

/** Leaves out whatever is damaged. */
export function readLibrary(saved: unknown): Library {
  const from = record(saved);
  const seen = new Set<string>();
  return {
    version: 1,
    bookmarks: readItems(from.bookmarks, seen),
    favorites: list(from.favorites).flatMap((value) => {
      const { id, name, command } = record(value);
      return text(name) && text(command) ? [{ id: text(id) ? id : newId(), name, command }] : [];
    }),
    production: [...new Set(list(from.production).filter(text))],
  };
}

/** What a backup adds. Folders with the same name and place join, and nothing repeats. */
export function combine(mine: Library, added: Library): Library {
  const join = (a: Item[], b: Item[]): Item[] => {
    const out = [...a];
    for (const item of b) {
      const at = out.findIndex((x) => {
        if (isFolder(item)) return isFolder(x) && x.name === item.name;
        return !isFolder(x) && x.name === item.name && x.server === item.server && x.folder === item.folder;
      });
      if (at < 0) out.push(fresh(item));
      else if (isFolder(item)) out[at] = { ...(out[at] as Folder), items: join((out[at] as Folder).items, item.items) };
    }
    return out;
  };
  const known = (f: Favorite) => mine.favorites.some((x) => x.name === f.name && x.command === f.command);
  return {
    version: 1,
    bookmarks: join(mine.bookmarks, added.bookmarks),
    favorites: [...mine.favorites, ...added.favorites.filter((f) => !known(f)).map((f) => ({ ...f, id: newId() }))],
    production: [...new Set([...mine.production, ...added.production])],
  };
}
const fresh = (item: Item): Item => (isFolder(item) ? { ...item, id: newId(), items: item.items.map(fresh) } : { ...item, id: newId() });
