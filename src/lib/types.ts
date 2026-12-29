/** Data shared with Rust and saved files. */
export interface Host {
  name: string;
  user: string;
  address: string;
  /** What to pass to `ssh` to go back; a server of the list only needs its name. */
  target?: string;
}
/** A server of the configuration of the person. */
export interface Server extends Host {
  /** Empty when it is the usual one. */
  port: string;
  /** Path of a private key, or empty. */
  key: string;
  /** Made in the app, which can change it. */
  own: boolean;
}
/** What runs in a pane. `cwd` is always the folder of the local shell. */
export interface Status {
  id: string;
  cwd: string;
  branch: string | null;
  command: string | null;
  waiting: boolean;
  host: Host | null;
}
export type TerminalEvent =
  | ({ type: 'status' } & Status)
  | { type: 'finished'; id: string; command: string; code: number | null; ms: number; cwd: string; host: string | null; hidden: boolean }
  | { type: 'notice'; id: string; text: string }
  | { type: 'exit'; id: string };

export interface HistoryEntry {
  command: string;
  cwd: string | null;
  host: string | null;
  /** Unix time; 0 when it is unknown. */
  at: number;
  code: number | null;
  ms: number;
}
export interface HistoryQuery {
  text: string;
  cwd: string | null;
  servers: boolean;
  failed: boolean;
  limit: number;
}

export interface FileEntry {
  name: string;
  kind: 'folder' | 'file' | 'link' | 'other';
  /** A folder, or a link to one. */
  opens: boolean;
  size: number;
  modified: number;
  mode: string;
}
export interface Listing {
  path: string;
  entries: FileEntry[];
}
export interface Preview {
  text: string | null;
  truncated: boolean;
  size: number;
}
/** Folder of this Mac, or of the server of a pane. */
export interface Place {
  pane: string | null;
  /** Which server, from `hostKey`. Rust does nothing if the pane is already in another. */
  server?: string | null;
  folder: string;
}
export interface Progress {
  done: number;
  total: number;
}
export interface Outcome {
  names: string[];
  skipped: number;
}
/** A version newer than this one. */
export interface Release {
  version: string;
  /** Markdown. */
  notes: string;
}
export interface AppError {
  code: string;
  detail: string;
}
export type Document = 'settings' | 'session' | 'library';
