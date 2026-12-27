/** Tabs, groups and split panes, without anything of the screen. */
import { clamp, record } from './settings';
import type { Host } from './types';

export const COLORS = ['blue', 'green', 'yellow', 'red', 'purple', 'orange', 'teal', 'pink', 'gray'] as const;
export type Color = (typeof COLORS)[number];

export type Direction = 'row' | 'column';
/** The id of a pane, or two halves. */
export type Layout = string | Split;
export interface Split {
  direction: Direction;
  /** Part of the first half, from 0 to 1. */
  ratio: number;
  first: Layout;
  second: Layout;
}
export interface Tab {
  id: string;
  /** Without a name, it shows the folder or the server. */
  name: string | null;
  group: string | null;
  layout: Layout;
  /** Pane with the keyboard. */
  focus: string;
  /** Folder of each pane, to open it there again. */
  folders: Record<string, string | null>;
}
export interface Group {
  id: string;
  name: string;
  color: Color;
  open: boolean;
}
export interface Sizes {
  /** Pixels. */
  tabs: number;
  /** Parts of the window, from 0 to 1. */
  files: number;
  both: number;
}
export interface Session {
  version: 1;
  tabs: Tab[];
  groups: Group[];
  active: string;
  sizes: Sizes;
  /** What the person chose with ⌘B; `null` shows the panel with two tabs or more. */
  panel: boolean | null;
}
export const normalSizes: Sizes = { tabs: 256, files: 0.5, both: 0.5 };

export const newId = () => crypto.randomUUID();
export const isColor = (value: unknown): value is Color => COLORS.includes(value as Color);
export const panesOf = (layout: Layout): string[] => (typeof layout === 'string' ? [layout] : [...panesOf(layout.first), ...panesOf(layout.second)]);

export function newTab(folder: string | null, options: Partial<Pick<Tab, 'name' | 'group'>> = {}): Tab {
  const pane = newId();
  return { id: newId(), name: null, group: null, layout: pane, focus: pane, folders: { [pane]: folder }, ...options };
}

/** Puts `added` to the right of a pane, or below it. */
export function split(layout: Layout, pane: string, direction: Direction, added: string): Layout {
  if (typeof layout === 'string') return layout === pane ? { direction, ratio: 0.5, first: pane, second: added } : layout;
  return { ...layout, first: split(layout.first, pane, direction, added), second: split(layout.second, pane, direction, added) };
}

/** `null` when it was the only pane. */
export function without(layout: Layout, pane: string): Layout | null {
  if (typeof layout === 'string') return layout === pane ? null : layout;
  const first = without(layout.first, pane);
  const second = without(layout.second, pane);
  return first && second ? { ...layout, first, second } : (first ?? second);
}

/** Position in the area of the tab, from 0 to 1. */
export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}
/** Every pane, and every edge between two halves, with where it goes. `path` finds the split again. */
export function place(layout: Layout, box: Box = { left: 0, top: 0, width: 1, height: 1 }, path = ''): { panes: (Box & { id: string })[]; edges: (Box & { path: string; direction: Direction; ratio: number })[] } {
  if (typeof layout === 'string') return { panes: [{ id: layout, ...box }], edges: [] };
  const { direction, ratio } = layout;
  const row = direction === 'row';
  const first = row ? { ...box, width: box.width * ratio } : { ...box, height: box.height * ratio };
  const second = row
    ? { ...box, left: box.left + box.width * ratio, width: box.width * (1 - ratio) }
    : { ...box, top: box.top + box.height * ratio, height: box.height * (1 - ratio) };
  const a = place(layout.first, first, `${path}1`);
  const b = place(layout.second, second, `${path}2`);
  return { panes: [...a.panes, ...b.panes], edges: [{ path, direction, ratio, ...box }, ...a.edges, ...b.edges] };
}
export function setRatio(layout: Layout, path: string, ratio: number): Layout {
  if (typeof layout === 'string') return layout;
  if (!path) return { ...layout, ratio: clamp(ratio, 0.1, 0.9) };
  const half = path[0] === '1' ? 'first' : 'second';
  return { ...layout, [half]: setRatio(layout[half], path.slice(1), ratio) };
}

/** As they are on screen: those of each group, and then the loose ones. */
export function ordered(tabs: Tab[], groups: Group[]): Tab[] {
  return [...groups.flatMap((group) => tabs.filter((tab) => tab.group === group.id)), ...tabs.filter((tab) => !groups.some((group) => group.id === tab.group))];
}

/** Moves an item next to another one of the same list. */
export function moveNextTo<T extends { id: string }>(list: T[], id: string, target: string, after: boolean): T[] {
  const item = list.find((x) => x.id === id);
  if (!item || id === target || !list.some((x) => x.id === target)) return list;
  const rest = list.filter((x) => x.id !== id);
  rest.splice(rest.findIndex((x) => x.id === target) + (after ? 1 : 0), 0, item);
  return rest;
}

/** Changes place with the tab above or below, inside its group. */
export function step(tabs: Tab[], id: string, by: 1 | -1): Tab[] {
  const tab = tabs.find((x) => x.id === id);
  const mates = tabs.filter((x) => x.group === tab?.group);
  const other = mates[mates.findIndex((x) => x.id === id) + by];
  return other ? moveNextTo(tabs, id, other.id, by === 1) : tabs;
}

export function baseName(path: string, home: string): string {
  if (path === home) return '~';
  return path.split('/').filter(Boolean).at(-1) ?? '/';
}
export function shortPath(path: string, home: string): string {
  return path === home ? '~' : home !== '/' && path.startsWith(`${home}/`) ? `~${path.slice(home.length)}` : path;
}
export const parentPath = (path: string) => path.replace(/\/+$/, '').replace(/\/[^/]*$/, '') || '/';
export const joinPath = (folder: string, name: string) => `${folder.replace(/\/+$/, '')}/${name}`;

/** For a shell: as is when it is plain, otherwise in single quotes. */
export const quote = (text: string) => (/^[\w@%+:,./-]+$/.test(text) && !text.startsWith('-') ? text : `'${text.replaceAll("'", `'\\''`)}'`);
/** Control characters would press keys in the terminal, also inside quotes. */
export const hasControl = (text: string) => /[\x00-\x1f\x7f-\x9f]/.test(text);
/** Command that opens a server, in a folder if there is one. */
export function connectCommand(server: string, folder?: string | null): string {
  // After `--`, a server that starts with a dash is not an option.
  const name = server.startsWith('-') ? `-- ${quote(server)}` : quote(server);
  return folder ? `ssh -t ${name} ${quote(`cd ${quote(folder)} && exec "$SHELL" -l`)}` : `ssh ${name}`;
}
/** Name of a server saved as `name`, `user@name` or `ssh://user@name:port`. */
export const serverName = (server: string) => server.replace(/^ssh:\/\/(.*?)(:\d+)?$/, '$1').replace(/^.*@/, '');
/** Tells servers apart, also with the same name. Rust makes the same text. */
export const hostKey = (host: Host) => `${host.name} ${host.user}@${host.address}`;

const text = (value: unknown): value is string => typeof value === 'string' && value !== '';

function readLayout(saved: unknown, seen: Set<string>): Layout | null {
  if (text(saved)) {
    if (seen.has(saved)) return null;
    seen.add(saved);
    return saved;
  }
  const from = record(saved);
  if (from.direction !== 'row' && from.direction !== 'column') return null;
  const first = readLayout(from.first, seen);
  const second = readLayout(from.second, seen);
  if (!first || !second) return first ?? second;
  const ratio = typeof from.ratio === 'number' && Number.isFinite(from.ratio) ? clamp(from.ratio, 0.1, 0.9) : 0.5;
  return { direction: from.direction, ratio, first, second };
}

/** Leaves out whatever is damaged. Without any tab, there is nothing to restore. */
export function readSession(saved: unknown): Session | null {
  const from = record(saved);
  const list = (value: unknown) => (Array.isArray(value) ? value.map(record) : []);
  const groups = list(from.groups)
    .filter((g) => text(g.id) && text(g.name))
    .map((g): Group => ({ id: g.id as string, name: g.name as string, color: isColor(g.color) ? g.color : 'blue', open: g.open !== false }));
  const seen = new Set<string>();
  const tabs = list(from.tabs).flatMap((saved): Tab[] => {
    const layout = readLayout(saved.layout, seen);
    if (!text(saved.id) || !layout) return [];
    const panes = panesOf(layout);
    const folders = record(saved.folders);
    return [
      {
        id: saved.id,
        name: text(saved.name) ? saved.name : null,
        group: groups.some((g) => g.id === saved.group) ? (saved.group as string) : null,
        layout,
        focus: panes.includes(saved.focus as string) ? (saved.focus as string) : panes[0],
        folders: Object.fromEntries(panes.map((pane) => [pane, text(folders[pane]) ? folders[pane] : null])),
      },
    ];
  });
  if (!tabs.length) return null;
  const sizes = record(from.sizes);
  const size = (key: keyof Sizes, min: number, max: number) => (typeof sizes[key] === 'number' && Number.isFinite(sizes[key]) ? clamp(sizes[key], min, max) : normalSizes[key]);
  return {
    version: 1,
    tabs,
    groups,
    active: tabs.some((tab) => tab.id === from.active) ? (from.active as string) : tabs[0].id,
    sizes: { tabs: size('tabs', 180, 460), files: size('files', 0.15, 0.85), both: size('both', 0.2, 0.8) },
    panel: typeof from.panel === 'boolean' ? from.panel : null,
  };
}
