/** Favorite commands, groups and marked servers, without anything of the screen. */
import { record } from './settings';
import { moveNextTo, newId, readGroups, type Group } from './workspace';

export interface Favorite {
  id: string;
  name: string;
  /** With `{{name}}` in the parts that change. */
  command: string;
  group: string | null;
}
/** Lists that have groups. */
export type Kind = 'favorites' | 'servers';
export interface Library {
  version: 1;
  favorites: Favorite[];
  groups: Record<Kind, Group[]>;
  /** Group of each server, by its name in `~/.ssh/config`. */
  serverGroup: Record<string, string>;
  /** Names of the servers, as the person sorted them. */
  serverOrder: string[];
  /** Servers marked as production. */
  production: string[];
}
export const emptyLibrary = (): Library => ({ version: 1, favorites: [], groups: { favorites: [], servers: [] }, serverGroup: {}, serverOrder: [], production: [] });

/** Puts a favorite, by its id, or a server, by its name, in a group; `null` takes it out. */
export function setGroup(library: Library, kind: Kind, id: string, group: string | null): Library {
  if (kind === 'favorites') return { ...library, favorites: library.favorites.map((x) => (x.id === id ? { ...x, group } : x)) };
  const { [id]: _, ...rest } = library.serverGroup;
  return { ...library, serverGroup: group ? { ...rest, [id]: group } : rest };
}
/** Servers in the order of the person. Those without a place go at the end, as they come. */
export function sortServers<T extends { name: string }>(servers: T[], order: string[]): T[] {
  const place = (name: string) => (order.includes(name) ? order.indexOf(name) : order.length);
  return [...servers].sort((a, b) => place(a.name) - place(b.name));
}
/** Puts an item beside another, in its group. `servers`: names of all of them, as they are shown. */
export function moveItem(library: Library, kind: Kind, id: string, target: string, after: boolean, servers: string[]): Library {
  if (kind === 'servers') {
    const serverOrder = moveNextTo(servers.map((name) => ({ id: name })), id, target, after).map((x) => x.id);
    return { ...setGroup(library, kind, id, library.serverGroup[target] ?? null), serverOrder };
  }
  const moved = setGroup(library, kind, id, library.favorites.find((x) => x.id === target)?.group ?? null);
  return { ...moved, favorites: moveNextTo(moved.favorites, id, target, after) };
}
/** A server has another name: its place, its group and its mark go with it. Without a name, it is gone. */
export function renameServer(library: Library, before: string, name: string | null): Library {
  const { [before]: group, ...rest } = library.serverGroup;
  const change = (names: string[]) => names.flatMap((x) => (x === before ? (name ? [name] : []) : [x]));
  return { ...library, production: change(library.production), serverOrder: change(library.serverOrder), serverGroup: name && group ? { ...rest, [name]: group } : rest };
}
/** What was inside stays, without a group. */
export function withoutGroup(library: Library, kind: Kind, group: string): Library {
  const groups = { ...library.groups, [kind]: library.groups[kind].filter((x) => x.id !== group) };
  if (kind === 'favorites') return { ...library, groups, favorites: library.favorites.map((x) => (x.group === group ? { ...x, group: null } : x)) };
  return { ...library, groups, serverGroup: Object.fromEntries(Object.entries(library.serverGroup).filter(([, id]) => id !== group)) };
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

/** Leaves out whatever is damaged. */
export function readLibrary(saved: unknown): Library {
  const from = record(saved);
  const all = record(from.groups);
  const groups = { favorites: readGroups(all.favorites), servers: readGroups(all.servers) };
  const known = (kind: Kind, id: unknown): id is string => groups[kind].some((group) => group.id === id);
  return {
    version: 1,
    favorites: list(from.favorites).flatMap((value) => {
      const { id, name, command, group } = record(value);
      return text(name) && text(command) ? [{ id: text(id) ? id : newId(), name, command, group: known('favorites', group) ? group : null }] : [];
    }),
    groups,
    serverGroup: Object.fromEntries(Object.entries(record(from.serverGroup)).filter((pair): pair is [string, string] => known('servers', pair[1]))),
    serverOrder: [...new Set(list(from.serverOrder).filter(text))],
    production: [...new Set(list(from.production).filter(text))],
  };
}

/** What a backup adds. Groups with the same name join, and nothing repeats. What the person
 * already has stays in its group. */
export function combine(mine: Library, added: Library): Library {
  const ids = new Map<string, string>();
  const join = (kind: Kind) => {
    const groups = [...mine.groups[kind]];
    for (const group of added.groups[kind]) {
      const same = groups.find((x) => x.name === group.name);
      const id = same?.id ?? newId();
      ids.set(group.id, id);
      if (!same) groups.push({ ...group, id });
    }
    return groups;
  };
  const groups = { favorites: join('favorites'), servers: join('servers') };
  const known = (f: Favorite) => mine.favorites.some((x) => x.name === f.name && x.command === f.command);
  return {
    version: 1,
    favorites: [...mine.favorites, ...added.favorites.filter((f) => !known(f)).map((f) => ({ ...f, id: newId(), group: f.group && ids.get(f.group)! }))],
    groups,
    serverGroup: { ...Object.fromEntries(Object.entries(added.serverGroup).map(([name, id]) => [name, ids.get(id)!])), ...mine.serverGroup },
    serverOrder: [...new Set([...mine.serverOrder, ...added.serverOrder])],
    production: [...new Set([...mine.production, ...added.production])],
  };
}
