/** Calls to the Rust side. In a plain browser (`npm run dev`) sample data answers instead. */
import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { openUrl } from '@tauri-apps/plugin-opener';
import type { AppError, Document, HistoryEntry, HistoryQuery, Listing, Outcome, Place, Preview, Progress, Release, Server, TerminalEvent } from './types';

export interface Api {
  /** `null` the first time. */
  load(name: Document): Promise<unknown>;
  save(name: Document, value: { version: 1 }): Promise<void>;
  homeFolder(): Promise<string>;
  setMenuLanguage(spanish: boolean): Promise<void>;
  /** Pages of the project, listed in `capabilities/default.json`. */
  openUrl(url: string): Promise<void>;
  /** Any web address written in a terminal. */
  openLink(url: string): Promise<void>;
  copyText(text: string): Promise<void>;
  readClipboard(): Promise<string>;
  notify(pane: string, title: string, body: string): Promise<void>;
  setBadge(count: number): Promise<void>;
  quit(): Promise<void>;

  /** Without a folder, or if it no longer exists, it opens in the person's one. */
  openTerminal(id: string, cwd: string | null, cols: number, rows: number, run: string | null, output: (bytes: Uint8Array) => void): Promise<void>;
  writeTerminal(id: string, data: string): Promise<void>;
  resizeTerminal(id: string, cols: number, rows: number): Promise<void>;
  drawnTerminal(id: string, bytes: number): Promise<void>;
  busyTerminals(): Promise<string[]>;
  closeTerminals(ids: string[]): Promise<void>;
  findPath(cwd: string, text: string): Promise<string | null>;

  searchHistory(query: HistoryQuery): Promise<HistoryEntry[]>;
  removeHistory(command: string): Promise<void>;
  clearHistory(): Promise<void>;
  /** Returns how many commands were new. */
  importHistory(): Promise<number>;
  servers(): Promise<Server[]>;
  /** Adds one, or changes the one called `before`. */
  saveServer(before: string | null, server: Server): Promise<void>;
  /** Only those made in the app. */
  removeServer(name: string): Promise<void>;

  /** Folder where the place starts. */
  filesHome(place: Omit<Place, 'folder'>): Promise<string>;
  listFiles(place: Place): Promise<Listing>;
  existingFiles(place: Place, names: string[]): Promise<string[]>;
  makeFile(place: Place, name: string, isFolder: boolean): Promise<void>;
  renameFile(place: Place, from: string, to: string): Promise<void>;
  deleteFiles(place: Place, names: string[]): Promise<void>;
  previewFile(place: Place, name: string): Promise<Preview>;
  transfer(id: string, from: Place, names: string[], to: Place, cut: boolean, replace: boolean, progress: (now: Progress) => void): Promise<Outcome>;
  stopTransfer(id: string): Promise<void>;
  openFile(path: string): Promise<void>;
  revealFile(path: string): Promise<void>;

  /** False when the person cancels. */
  exportBackup(value: unknown, name: string): Promise<boolean>;
  importBackup(): Promise<unknown>;

  /** `null` when this is the newest. */
  checkUpdate(): Promise<Release | null>;
  /** Downloads the version found and verifies its signature. */
  downloadUpdate(version: string, progress: (percent: number) => void): Promise<void>;
  /** Replaces the app with what was downloaded, and restarts it. */
  installUpdate(): Promise<void>;

  onMenu(run: (id: string) => void): Promise<UnlistenFn>;
  onTerminal(run: (event: TerminalEvent) => void): Promise<UnlistenFn>;
  /** A notification was clicked. */
  onGoToPane(run: (pane: string) => void): Promise<UnlistenFn>;
  /** The window never closes by itself: `run` decides. */
  onClose(run: () => void): Promise<UnlistenFn>;
}

const native: Api = {
  load: (name) => invoke('load', { name }),
  save: (name, value) => invoke('save', { name, value }),
  homeFolder: () => invoke('home_folder'),
  setMenuLanguage: (spanish) => invoke('set_menu_language', { spanish }),
  openUrl: (url) => openUrl(url),
  openLink: (url) => invoke('open_link', { url }),
  copyText: (text) => invoke('copy_text', { text }),
  readClipboard: () => invoke('read_clipboard'),
  notify: (pane, title, body) => invoke('notify', { pane, title, body }),
  setBadge: (count) => invoke('set_badge', { count }),
  quit: () => invoke('quit'),

  openTerminal(id, cwd, cols, rows, run, output) {
    const channel = new Channel<ArrayBuffer | number[]>();
    channel.onmessage = (bytes) => output(new Uint8Array(bytes));
    return invoke('terminal_open', { id, cwd, cols, rows, run, output: channel });
  },
  writeTerminal: (id, data) => invoke('terminal_write', { id, data }),
  resizeTerminal: (id, cols, rows) => invoke('terminal_resize', { id, cols, rows }),
  drawnTerminal: (id, bytes) => invoke('terminal_drawn', { id, bytes }),
  busyTerminals: () => invoke('terminals_busy'),
  closeTerminals: (ids) => invoke('terminals_close', { ids }),
  findPath: (cwd, text) => invoke('find_path', { cwd, text }),

  searchHistory: (query) => invoke('history_search', { query }),
  removeHistory: (command) => invoke('history_remove', { command }),
  clearHistory: () => invoke('history_clear'),
  importHistory: () => invoke('history_import'),
  servers: () => invoke('servers'),
  saveServer: (before, server) => invoke('server_save', { before, server }),
  removeServer: (name) => invoke('server_remove', { name }),

  filesHome: (place) => invoke('files_home', { at: { ...place, folder: '' } }),
  listFiles: (at) => invoke('files_list', { at }),
  existingFiles: (at, names) => invoke('files_existing', { at, names }),
  makeFile: (at, name, isFolder) => invoke('files_make', { at, name, isFolder }),
  renameFile: (at, from, to) => invoke('files_rename', { at, from, to }),
  deleteFiles: (at, names) => invoke('files_delete', { at, names }),
  previewFile: (at, name) => invoke('files_preview', { at, name }),
  transfer(id, from, names, to, cut, replace, progress) {
    const channel = new Channel<Progress>();
    channel.onmessage = progress;
    return invoke('files_transfer', { id, from, names, to, cut, replace, progress: channel });
  },
  stopTransfer: (id) => invoke('files_stop', { id }),
  openFile: (path) => invoke('files_open', { path }),
  revealFile: (path) => invoke('files_reveal', { path }),

  exportBackup: (value, name) => invoke('export_backup', { value, name }),
  importBackup: () => invoke('import_backup'),

  checkUpdate: () => invoke('update_check'),
  downloadUpdate: (version, progress) => invoke('update_download', { version, progress: new Channel<number>(progress) }),
  installUpdate: () => invoke('update_install'),

  onMenu: (run) => listen<string>('menu', (event) => run(event.payload)),
  onTerminal: (run) => listen<TerminalEvent>('terminal', (event) => run(event.payload)),
  onGoToPane: (run) => listen<string>('go-to-pane', (event) => run(event.payload)),
  onClose: (run) =>
    getCurrentWindow().onCloseRequested((event) => {
      event.preventDefault();
      run();
    }),
};

/** Leaves the sample data out of the release build. */
export const inApp = isTauri();
export const api: Api = !inApp && import.meta.env.DEV ? (await import('./demo')).demo : native;

/** Errors of Rust are `{ code, detail }`; those of plugins or JavaScript, anything. */
export function asError(error: unknown): AppError {
  if (typeof error === 'object' && error !== null && 'code' in error && 'detail' in error) return { code: String(error.code), detail: String(error.detail) };
  return { code: 'unknown', detail: error instanceof Error ? error.message : String(error) };
}
