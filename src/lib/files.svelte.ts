/** File manager: this Mac and the servers of the terminals, with the same actions. */
import { api, asError } from './api';
import { app } from './app.svelte';
import { arrange, select, type Sort, type SortBy } from './file-list';
import { t } from './i18n.svelte';
import { terminals } from './terminals';
import type { FileEntry, Host, Place, Preview, Progress } from './types';
import { errorText, ui } from './ui.svelte';
import { hasControl, hostKey, joinPath, newId, parentPath, quote } from './workspace';

/** One column: a folder of a place. */
export class Side {
  /** Pane whose server it shows; `null` is this Mac. */
  pane = $state<string | null>(null);
  host = $state.raw<Host | null>(null);
  folder = $state('');
  entries = $state.raw<FileEntry[]>([]);
  loading = $state(false);
  error = $state('');
  selected = $state.raw<string[]>([]);
  filter = $state('');
  hidden = $state(false);
  sort = $state.raw<Sort>({ by: 'name', up: true });
  shown = $derived(arrange(this.entries, this.sort, this.filter, this.hidden));
  #last: string | null = null;
  #request = 0;

  constructor(pane: string | null, host: Host | null) {
    this.pane = pane;
    this.host = host;
  }
  get server() {
    return this.host?.name ?? null;
  }

  get place(): Place {
    return { pane: this.pane, server: this.host && hostKey(this.host), folder: this.folder };
  }
  get label() {
    return this.server ?? t('thisMac');
  }

  /** Without a folder, the one where the place starts. */
  async go(folder: string | null) {
    const request = ++this.#request;
    this.loading = true;
    this.error = '';
    try {
      const { place } = this;
      const { path, entries } = await api.listFiles({ ...place, folder: folder ?? (await api.filesHome(place)) });
      if (request !== this.#request) return;
      if (path !== this.folder) {
        this.selected = [];
        this.filter = '';
      }
      this.folder = path;
      this.entries = entries;
      this.selected = this.selected.filter((name) => entries.some((entry) => entry.name === name));
    } catch (error) {
      if (request !== this.#request) return;
      this.error = errorText(error);
      this.entries = [];
      this.selected = [];
      if (folder) this.folder = folder;
    } finally {
      if (request === this.#request) this.loading = false;
    }
  }
  reload = () => this.go(this.folder || null);

  sortBy(by: SortBy) {
    // Sizes and dates start with the largest and the newest.
    this.sort = { by, up: this.sort.by === by ? !this.sort.up : by === 'name' };
  }
  pick(name: string, how = { one: false, range: false }) {
    const names = this.shown.map((entry) => entry.name);
    this.selected = select(names, this.selected, this.#last, name, how);
    if (!how.range) this.#last = name;
  }
  step(by: 1 | -1, range: boolean): string | null {
    const names = this.shown.map((entry) => entry.name);
    const now = by > 0 ? this.selected.at(-1) : this.selected[0];
    const next = names[now === undefined ? (by > 0 ? 0 : names.length - 1) : names.indexOf(now) + by];
    if (next === undefined) return null;
    if (range) this.selected = names.filter((name) => name === next || this.selected.includes(name));
    else this.pick(next);
    return next;
  }
}

export interface Transfer {
  id: string;
  name: string;
  to: string;
  progress: Progress;
}

class Files {
  open = $state(false);
  /** Shows this Mac beside the server. */
  both = $state(false);
  side = $state.raw<Side | null>(null);
  mac = new Side(null, null);
  clipboard = $state.raw<{ from: Place; names: string[]; cut: boolean } | null>(null);
  transfers = $state.raw<Transfer[]>([]);
  preview = $state.raw<{ side: Side; path: string; name: string; content: Preview | null; error: string } | null>(null);
  /** Each pane remembers where its files were. */
  #sides = new Map<string, Side>();
  #followed = new Map<string, string>();

  toggle = () => {
    this.open = !this.open;
    if (!this.open) app.focusTerminal();
  };

  /** Shows the files of a pane. In this Mac they follow the folder of the shell. */
  follow(pane: string, host: Host | null, cwd: string | null) {
    const server = host && hostKey(host);
    let side = this.#sides.get(pane);
    if (!side || side.place.server !== server) {
      side = new Side(host ? pane : null, host);
      this.#sides.set(pane, side);
      this.#followed.delete(pane);
    }
    this.side = side;
    const target = server ?? cwd ?? '';
    if (this.#followed.get(pane) !== target) {
      this.#followed.set(pane, target);
      void side.go(server ? null : cwd);
    }
    if (this.both && !this.mac.folder) void this.mac.go(null);
  }
  /** Forgets the panes that were closed. */
  keep(panes: string[]) {
    for (const pane of this.#sides.keys()) {
      if (panes.includes(pane)) continue;
      this.#sides.delete(pane);
      this.#followed.delete(pane);
    }
  }
  remoteFolder = (pane: string) => {
    const side = this.#sides.get(pane);
    return side?.server && !side.error && side.folder ? side.folder : null;
  };
  toggleBoth() {
    this.both = !this.both;
    if (this.both) void this.mac.go(this.mac.folder || null);
  }
  other(side: Side): Side | null {
    if (!this.both || !this.side) return null;
    return side === this.mac ? this.side : this.mac;
  }
  #reload(places: Place[]) {
    for (const side of new Set([this.mac, ...this.#sides.values()])) {
      if (side.folder && places.some((place) => place.pane === side.pane && place.folder === side.folder)) void side.reload();
    }
  }

  /** Opens what was clicked: a folder, or the preview of a file. */
  async enter(side: Side, entry: FileEntry) {
    const path = joinPath(side.folder, entry.name);
    if (entry.opens) await side.go(path);
    else await this.show(side, path);
  }
  async show(side: Side, path: string) {
    const name = path.split('/').at(-1) ?? path;
    this.preview = { side, path, name, content: null, error: '' };
    const { content, error } = await api.previewFile({ ...side.place, folder: parentPath(path) }, name).then(
      (content) => ({ content, error: '' }),
      (error) => ({ content: null, error: errorText(error) }),
    );
    if (this.preview?.path === path) this.preview = { side, path, name, content, error };
  }
  closePreview = () => {
    if (!this.preview) return false;
    this.preview = null;
    return true;
  };
  /** A path written in the terminal. It is shown, never run. */
  openPath = async (path: string) => {
    const local = new Side(null, null);
    try {
      await api.listFiles({ pane: null, folder: path });
    } catch {
      return this.show(local, path);
    }
    this.open = true;
    if (this.side && !this.side.server) void this.side.go(path);
    else {
      this.both = true;
      void this.mac.go(path);
    }
  };

  // ---------- Actions ----------

  async make(side: Side, isFolder: boolean) {
    // The folder on screen can change while the question is open.
    const { place } = side;
    const name = await ui.askName(isFolder ? t('newFolder') : t('newFile'), '', t('create'));
    if (name) await this.#change(side, place, () => api.makeFile(place, name, isFolder), name);
  }
  async rename(side: Side, name: string) {
    const { place } = side;
    const next = await ui.askName(t('rename'), name);
    if (next && next !== name) await this.#change(side, place, () => api.renameFile(place, name, next), next);
  }
  async #change(side: Side, place: Place, run: () => Promise<void>, select?: string) {
    try {
      await run();
    } catch (error) {
      ui.fail(error);
    }
    this.#reload([place]);
    if (select && side.folder === place.folder) side.selected = [select];
  }
  async remove(side: Side, names: string[]) {
    if (!names.length) return;
    const { place } = side;
    const local = side.pane === null;
    const sure = await ui.ask({
      title: local ? t('toTrash') : t('deleteFiles', { place: side.label }),
      text: local ? undefined : t('noUndo'),
      production: !local && app.library.production.includes(side.label),
      code: names.map((name) => joinPath(place.folder, name)).join('\n'),
      action: local ? t('toTrashAction') : t('remove'),
      danger: true,
    });
    if (sure) await this.#change(side, place, () => api.deleteFiles(place, names));
  }
  hold(side: Side, names: string[], cut: boolean) {
    if (!names.length) return;
    this.clipboard = { from: side.place, names, cut };
    ui.toast(t(cut ? 'readyToMove' : 'readyToCopy', { count: names.length }));
  }
  async paste(side: Side) {
    const held = this.clipboard;
    if (!held) return;
    if (held.cut) this.clipboard = null;
    await this.transfer(held.from, held.names, side.place, held.cut);
  }
  /** To the other column, or to Downloads. */
  async send(side: Side, names: string[]) {
    const other = this.other(side);
    const folder = other ? null : joinPath(app.home, 'Downloads');
    await this.transfer(side.place, names, other?.place ?? { pane: null, folder: folder! }, false);
  }
  async copyPath(side: Side, name?: string) {
    await api.copyText(name ? joinPath(side.folder, name) : side.folder).then(() => ui.toast(t('copied')), ui.fail);
  }
  /** Goes to a folder in the terminal. In a server it is only written: something can be running there. */
  goHere(side: Side) {
    if (hasControl(side.folder)) return ui.fail({ code: 'bad_name', detail: side.folder });
    const command = `cd ${quote(side.folder)}`;
    const status = app.status[app.pane];
    if (side.host) {
      if (side.pane === app.pane) terminals.type(app.pane, command, false);
      else app.connect(side.host.target ?? side.host.name, side.folder);
    } else if (status && !status.command) terminals.type(app.pane, command, true);
    else app.newTab(side.folder);
  }

  #label(place: Place) {
    return place.server?.split(' ')[0] ?? t('thisMac');
  }
  async transfer(from: Place, names: string[], to: Place, cut: boolean) {
    if (!names.length || !to.folder) return;
    const sameFolder = from.pane === to.pane && from.folder === to.folder;
    if (sameFolder && cut) return;
    let replace = false;
    try {
      // A copy next to the original always gets another name.
      const taken = sameFolder ? [] : await api.existingFiles(to, names);
      if (taken.length) {
        const place = this.#label(to);
        const answer = await ui.ask({ title: t('takenTitle'), text: t('takenBody', { place }), production: app.library.production.includes(place), code: taken.join('\n'), action: t('keepBoth'), other: t('replace') });
        if (!answer) return;
        replace = !!answer.other;
      }
    } catch (error) {
      return ui.fail(error);
    }
    const id = newId();
    const name = names.length === 1 ? names[0] : t('items', { count: names.length });
    this.transfers = [...this.transfers, { id, name, to: this.#label(to), progress: { done: 0, total: 0 } }];
    try {
      const { skipped } = await api.transfer(id, from, names, to, cut, replace, (progress) => {
        this.transfers = this.transfers.map((transfer) => (transfer.id === id ? { ...transfer, progress } : transfer));
      });
      ui.toast(t('transferDone', { name }), { detail: skipped ? t('transferSkipped', { count: skipped }) : undefined });
    } catch (error) {
      if (asError(error).code === 'stopped') ui.toast(t('transferStopped', { name }));
      else ui.fail(error);
    }
    this.transfers = this.transfers.filter((transfer) => transfer.id !== id);
    this.#reload([from, to]);
  }
  stop(id: string) {
    api.stopTransfer(id).catch(ui.fail);
  }

  /** Files dropped from Finder. */
  async receive(paths: string[], to: Place) {
    for (const folder of new Set(paths.map(parentPath))) {
      const names = paths.filter((path) => parentPath(path) === folder).map((path) => path.split('/').at(-1)!);
      await this.transfer({ pane: null, folder }, names, to, false);
    }
  }
}

export const files = new Files();
app.transfers = () => files.transfers.length;
app.toggleFiles = files.toggle;
app.openPath = files.openPath;
app.remoteFolder = files.remoteFolder;
app.closePreview = files.closePreview;
