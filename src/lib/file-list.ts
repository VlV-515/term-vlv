/** Order, filter and selection of a list of files, without anything of the screen. */
import type { FileEntry } from './types';

export type SortBy = 'name' | 'size' | 'modified';
export interface Sort {
  by: SortBy;
  up: boolean;
}

const names = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

/** Folders go first. */
export function arrange(entries: FileEntry[], { by, up }: Sort, filter: string, hidden: boolean): FileEntry[] {
  const text = filter.trim().toLowerCase();
  const side = up ? 1 : -1;
  return entries
    .filter((entry) => (hidden || !entry.name.startsWith('.')) && entry.name.toLowerCase().includes(text))
    .sort((a, b) => Number(b.opens) - Number(a.opens) || side * (by === 'name' ? 0 : a[by] - b[by]) || (by === 'name' ? side : 1) * names.compare(a.name, b.name));
}

/** As in Finder: ⌘ adds or takes out one, and ⇧ everything since the last one. */
export function select(list: string[], selected: string[], last: string | null, name: string, { one, range }: { one: boolean; range: boolean }): string[] {
  if (range && last !== null && list.includes(last)) {
    const [from, to] = [list.indexOf(last), list.indexOf(name)].sort((a, b) => a - b);
    return list.slice(from, to + 1);
  }
  if (one) return selected.includes(name) ? selected.filter((x) => x !== name) : [...selected, name];
  return [name];
}

/** Every folder of a path, to go to any of them. */
export function steps(path: string): { name: string; path: string }[] {
  const parts = path.split('/').filter(Boolean);
  return [{ name: '/', path: '/' }, ...parts.map((name, at) => ({ name, path: `/${parts.slice(0, at + 1).join('/')}` }))];
}
