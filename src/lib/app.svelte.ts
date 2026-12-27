/** Shared state of the window and every action. Components read it and call it. */
import { api } from './api';
import { duration } from './format';
import { language, t } from './i18n.svelte';
import { addItem, bookmarksIn, changeItem, combine, emptyLibrary, findItem, foldersIn, holes, fill, isFolder, moveBeside, moveInto, readLibrary, withoutItem, type Bookmark, type Favorite, type Folder, type Library } from './library';
import { clamp, defaults, FONT, readSettings, record, type Settings } from './settings';
import { terminals, type Options } from './terminals';
import type { Document, Host, Status, TerminalEvent } from './types';
import { ui } from './ui.svelte';
import * as work from './workspace';
import type { Direction, Group, Session, Sizes, Tab } from './workspace';

export type Section = 'general' | 'shortcuts' | 'servers' | 'backup' | 'about';
export type Popup = 'bookmarks' | 'favorites' | 'history' | 'servers';
export interface Notice {
  kind: 'done' | 'failed' | 'waiting';
  text: string;
  ms: number;
}
/** From here on, a command is long enough to tell that it ended. */
const LONG = 5000;
const POPUPS: Popup[] = ['bookmarks', 'favorites', 'history', 'servers'];

class App {
  ready = $state(false);
  settings = $state.raw<Settings>({ ...defaults });
  library = $state.raw<Library>(emptyLibrary());
  home = $state('/');

  tabs = $state.raw<Tab[]>([]);
  groups = $state.raw<Group[]>([]);
  activeId = $state('');
  sizes = $state.raw<Sizes>({ ...work.normalSizes });
  /** What the person chose; `null` shows the tabs when there are two or more. */
  panel = $state<boolean | null>(null);

  status = $state.raw<Record<string, Status>>({});
  /** Of the panes the person has not seen since something happened. */
  notices = $state.raw<Record<string, Notice>>({});
  flash = $state.raw<{ pane: string; kind: Notice['kind'] } | null>(null);
  servers = $state.raw<Host[]>([]);

  section = $state<Section | null>(null);
  popup = $state<Popup | null>(null);
  palette = $state(false);
  finding = $state(false);
  /** Grows each time the person asks to find, also with the bar open. */
  finds = $state(0);
  /** The file manager says how many copies are running. */
  transfers = () => 0;
  /** Opens something of this Mac in the file manager. */
  openPath: (path: string) => void = () => {};
  toggleFiles = () => {};
  /** Folder on screen in the file manager, for the server of a pane. */
  remoteFolder: (pane: string) => string | null = () => null;
  /** Closes what the file manager has on top. True if there was something. */
  closePreview = () => false;

  order = $derived(work.ordered(this.tabs, this.groups));
  tab = $derived(this.tabs.find((tab) => tab.id === this.activeId));
  pane = $derived(this.tab?.focus ?? '');
  host = $derived(this.status[this.pane]?.host ?? null);
  panelShown = $derived(this.panel ?? this.tabs.length > 1);
  noticeCount = $derived(this.tabs.filter((tab) => this.noticeOf(tab)).length);
  session = $derived<Session>({ version: 1, tabs: this.tabs, groups: this.groups, active: this.activeId, sizes: this.sizes, panel: this.panel });

  #focused = true;
  /** First command of the panes that have not opened yet. */
  #first = new Map<string, string>();
  /** Saves go one after another, so the last one is the one that stays. */
  #saving: Promise<void> = Promise.resolve();
  /** Files that could not be read. Saving would replace what they still have. */
  #unread = new Set<Document>();
  #sessionTimer: ReturnType<typeof setTimeout> | undefined;
  #quitting = false;

  async start() {
    const read = (name: Document) =>
      api.load(name).catch((error) => {
        this.#unread.add(name);
        ui.fail(error);
      });
    const [settings, library, saved, home] = await Promise.all([read('settings'), read('library'), read('session'), api.homeFolder().catch(() => '/')]);
    this.home = home;
    this.settings = readSettings(settings);
    this.library = readLibrary(library);
    language.current = this.settings.language;
    terminals.setUp(this.settings.fontSize, this.settings.safePaste);
    const session = work.readSession(saved);
    if (session) {
      this.sizes = session.sizes;
      this.panel = session.panel;
    }
    if (session && this.settings.restore) {
      this.groups = session.groups;
      this.tabs = session.tabs;
      this.activeId = session.active;
    } else {
      this.newTab(null);
    }
    this.ready = true;
    this.focusTerminal();
    void this.loadServers();
  }

  // ---------- Saving ----------

  #save(name: Document, value: { version: 1 }) {
    if (!this.ready || this.#unread.has(name)) return;
    this.#saving = this.#saving.then(() => api.save(name, value)).catch(ui.fail);
  }
  /** Many changes in a row, such as a drag, are saved once. */
  keepSession(session: Session) {
    clearTimeout(this.#sessionTimer);
    this.#sessionTimer = setTimeout(() => this.#save('session', session), 500);
  }
  change(part: Partial<Omit<Settings, 'version'>>) {
    const before = this.settings.language;
    this.settings = { ...this.settings, ...part };
    language.current = this.settings.language;
    this.#save('settings', this.settings);
    if (before !== this.settings.language) api.setMenuLanguage(this.settings.language === 'es').catch(ui.fail);
  }
  changeLibrary(part: Partial<Omit<Library, 'version'>>) {
    this.library = { ...this.library, ...part };
    this.#save('library', this.library);
  }

  // ---------- Tabs ----------

  newTab(folder: string | null = this.folderOf(this.pane), options: { run?: string; group?: string | null; name?: string | null; stay?: boolean } = {}): Tab {
    const tab = work.newTab(folder, { group: options.group ?? null, name: options.name ?? null });
    if (options.run) this.#first.set(tab.focus, options.run);
    this.tabs = [...this.tabs, tab];
    if (options.group) this.changeGroup(options.group, { open: true });
    if (!options.stay) this.goTo(tab.id);
    return tab;
  }
  /** Local folder of a pane: the one of now, or the saved one. */
  folderOf(pane: string): string | null {
    return this.status[pane]?.cwd ?? this.tabs.find((tab) => pane in tab.folders)?.folders[pane] ?? null;
  }
  goTo(id: string) {
    const tab = this.tabs.find((x) => x.id === id);
    if (!tab) return;
    this.activeId = id;
    this.finding = false;
    if (tab.group && this.groups.some((g) => g.id === tab.group && !g.open)) this.changeGroup(tab.group, { open: true });
    this.seen();
    this.focusTerminal();
  }
  goToPane(pane: string) {
    const tab = this.tabs.find((x) => pane in x.folders);
    if (!tab) return;
    this.focusPane(pane);
    this.goTo(tab.id);
  }
  #next(by: 1 | -1) {
    const at = this.order.findIndex((tab) => tab.id === this.activeId);
    this.goTo(this.order.at((at + by) % this.order.length)!.id);
  }
  changeTab(id: string, part: Partial<Tab>) {
    this.tabs = this.tabs.map((tab) => (tab.id === id ? { ...tab, ...part } : tab));
  }
  async renameTab(tab: Tab) {
    const answer = await ui.ask({ title: t('rename'), fields: [{ name: 'name', label: t('name'), value: tab.name ?? this.titleOf(tab) }], action: t('save') });
    // Without a name, it shows the folder again.
    if (answer) this.changeTab(tab.id, { name: answer.name.trim() || null });
  }
  duplicate(tab: Tab) {
    const host = this.status[tab.focus]?.host;
    this.newTab(this.folderOf(tab.focus), { group: tab.group, name: tab.name, run: host ? work.connectCommand(host.target ?? host.name) : undefined });
  }
  moveTab(id: string, by: 1 | -1) {
    this.tabs = work.step(this.tabs, id, by);
  }
  /** Leaves a tab beside another, in its group. */
  dropTab(id: string, target: string, after: boolean) {
    const group = this.tabs.find((tab) => tab.id === target)?.group ?? null;
    this.changeTab(id, { group });
    this.tabs = work.moveNextTo(this.tabs, id, target, after);
  }
  toGroup(id: string, group: string | null) {
    const tab = this.tabs.find((x) => x.id === id);
    if (!tab) return;
    this.tabs = [...this.tabs.filter((x) => x.id !== id), { ...tab, group }];
    if (group) this.changeGroup(group, { open: true });
  }
  async newGroup(tab?: string) {
    const name = await ui.askName(t('newGroup'), '', t('create'));
    if (!name) return;
    const group = this.addGroup(name);
    if (tab) this.toGroup(tab, group);
    else this.newTab(undefined, { group });
  }
  addGroup(name: string, color = work.COLORS[this.groups.length % (work.COLORS.length - 1)]): string {
    const id = work.newId();
    this.groups = [...this.groups, { id, name, color, open: true }];
    return id;
  }
  changeGroup(id: string, part: Partial<Group>) {
    this.groups = this.groups.map((group) => (group.id === id ? { ...group, ...part } : group));
  }
  moveGroup(id: string, target: string, after: boolean) {
    this.groups = work.moveNextTo(this.groups, id, target, after);
  }
  ungroup(id: string) {
    this.tabs = this.tabs.map((tab) => (tab.group === id ? { ...tab, group: null } : tab));
    this.groups = this.groups.filter((group) => group.id !== id);
  }
  async closeGroup(group: Group) {
    const tabs = this.tabs.filter((tab) => tab.group === group.id);
    if (tabs.length && !(await this.closeTabs(tabs, group.name))) return;
    this.groups = this.groups.filter((x) => x.id !== group.id);
  }

  /** Asks first if something is running. */
  async #mayClose(panes: string[], name: string): Promise<boolean> {
    const busy = (await api.busyTerminals().catch(() => [] as string[])).filter((pane) => panes.includes(pane));
    if (!busy.length) return true;
    const commands = busy.map((pane) => this.status[pane]?.command ?? '…').join(', ');
    return !!(await ui.ask({ title: t('runningTitle', { name }), text: t('runningBody', { commands }), action: t('close'), danger: true }));
  }
  async closeTabs(tabs: Tab[], name = this.titleOf(tabs[0])): Promise<boolean> {
    const panes = tabs.flatMap((tab) => work.panesOf(tab.layout));
    if (!(await this.#mayClose(panes, name))) return false;
    this.#remove(panes);
    return true;
  }
  async closePane(pane = this.pane) {
    const tab = this.tabs.find((x) => pane in x.folders);
    if (tab && (await this.#mayClose([pane], this.titleOf(tab)))) this.#remove([pane]);
  }
  /** Takes panes out, and the tabs that end up empty. There is always one tab. */
  #remove(panes: string[]) {
    const at = this.order.findIndex((tab) => tab.id === this.activeId);
    const folder = this.folderOf(panes[0]);
    const tabs = this.tabs.flatMap((tab) => {
      const layout = panes.reduce<work.Layout | null>((layout, pane) => layout && work.without(layout, pane), tab.layout);
      if (!layout) return [];
      const left = work.panesOf(layout);
      if (left.length === Object.keys(tab.folders).length) return [tab];
      const folders = Object.fromEntries(left.map((pane) => [pane, tab.folders[pane]]));
      return [{ ...tab, layout, folders, focus: left.includes(tab.focus) ? tab.focus : left[0] }];
    });
    void terminals.close(panes).catch(ui.fail);
    for (const pane of panes) this.#first.delete(pane);
    const without = <T>(from: Record<string, T>) => Object.fromEntries(Object.entries(from).filter(([pane]) => !panes.includes(pane)));
    this.status = without(this.status);
    this.notices = without(this.notices);
    this.tabs = tabs;
    if (!tabs.length) this.newTab(folder);
    else if (!this.tab) this.goTo(this.order[clamp(at, 0, this.order.length - 1)].id);
    else this.focusTerminal();
  }

  titleOf(tab: Tab): string {
    if (tab.name) return tab.name;
    const host = this.status[tab.focus]?.host;
    return host ? host.name : work.baseName(this.folderOf(tab.focus) ?? this.home, this.home);
  }
  noticeOf(tab: Tab): Notice | null {
    const found = work.panesOf(tab.layout).flatMap((pane): Notice[] => {
      const status = this.status[pane];
      // It stays until it is answered, also after a look.
      if (status?.waiting && tab.id !== this.activeId) return [{ kind: 'waiting', text: status.command ?? '', ms: 0 }];
      return this.notices[pane] ? [this.notices[pane]] : [];
    });
    return found.find((n) => n.kind === 'waiting') ?? found.find((n) => n.kind === 'failed') ?? found[0] ?? null;
  }
  /** Second line of a tab: what matters the most now. */
  subtitleOf(tab: Tab): string {
    const notice = this.noticeOf(tab);
    if (notice) return [notice.text, t(notice.kind), notice.ms >= 1000 ? duration(notice.ms) : ''].filter(Boolean).join(' · ');
    const status = this.status[tab.focus];
    if (status?.host) return status.host.user ? `${status.host.user}@${status.host.address}` : status.host.address;
    if (status?.command) return status.command;
    return [work.shortPath(this.folderOf(tab.focus) ?? this.home, this.home), status?.branch].filter(Boolean).join(' · ');
  }
  isProduction = (host: Host | null | undefined) => !!host && this.library.production.includes(host.name);

  // ---------- Panes ----------

  paneOptions(pane: string): Options {
    const run = this.#first.get(pane) ?? null;
    this.#first.delete(pane);
    return {
      folder: this.folderOf(pane),
      run,
      cwd: () => (this.status[pane]?.host ? null : this.folderOf(pane)),
      openPath: (path) => this.openPath(path),
    };
  }
  split(direction: Direction) {
    const tab = this.tab;
    if (!tab) return;
    const pane = work.newId();
    this.changeTab(tab.id, { layout: work.split(tab.layout, tab.focus, direction, pane), focus: pane, folders: { ...tab.folders, [pane]: this.folderOf(tab.focus) } });
    this.focusTerminal();
  }
  focusPane(pane: string) {
    const tab = this.tabs.find((x) => pane in x.folders);
    if (tab && tab.focus !== pane) this.changeTab(tab.id, { focus: pane });
  }
  #nextPane(by: 1 | -1) {
    if (!this.tab) return;
    const panes = work.panesOf(this.tab.layout);
    this.focusPane(panes.at((panes.indexOf(this.pane) + by) % panes.length)!);
    this.focusTerminal();
  }
  /** After the screen has the terminal in its place. */
  focusTerminal = () => {
    const { finds } = this;
    requestAnimationFrame(() => {
      // Something that needs the keyboard can open in between.
      if (!this.palette && !this.section && !this.popup && !ui.question && finds === this.finds) terminals.focus(this.pane);
    });
  };

  // ---------- Notices ----------

  setFocused(focused: boolean) {
    this.#focused = focused;
    if (focused) this.seen();
  }
  #sees = (pane: string) => this.#focused && !!this.tab && pane in this.tab.folders;
  /** The person looks at the active tab. */
  seen() {
    const panes = this.#focused && this.tab ? work.panesOf(this.tab.layout) : [];
    if (panes.some((pane) => this.notices[pane])) this.notices = Object.fromEntries(Object.entries(this.notices).filter(([pane]) => !panes.includes(pane)));
  }
  #mark(pane: string, notice: Notice) {
    const tab = this.tabs.find((x) => pane in x.folders);
    if (!tab) return;
    if (this.#sees(pane)) {
      if (notice.ms >= LONG || (notice.kind === 'waiting' && pane !== this.pane)) this.flash = { pane, kind: notice.kind };
      return;
    }
    this.notices = { ...this.notices, [pane]: notice };
    if (!this.#focused && this.settings.notify && (notice.ms >= LONG || notice.kind === 'waiting')) {
      const body = [notice.text, notice.ms ? duration(notice.ms) : ''].filter(Boolean).join(' · ');
      api.notify(pane, `${this.titleOf(tab)}: ${t(notice.kind)}`, body).catch(ui.fail);
    }
  }

  onTerminal(event: TerminalEvent) {
    // It can arrive late, from a pane that was just closed.
    if (!this.tabs.some((tab) => event.id in tab.folders)) return;
    if (event.type === 'status') {
      const { type: _, ...status } = event;
      const before = this.status[event.id];
      this.status = { ...this.status, [event.id]: status };
      this.tabs = this.tabs.map((tab) => (event.id in tab.folders && tab.folders[event.id] !== event.cwd ? { ...tab, folders: { ...tab.folders, [event.id]: event.cwd } } : tab));
      if (event.waiting && !before?.waiting) this.#mark(event.id, { kind: 'waiting', text: event.command ?? '', ms: 0 });
      if (!event.waiting && before?.waiting && this.notices[event.id]?.kind === 'waiting') {
        const { [event.id]: _, ...rest } = this.notices;
        this.notices = rest;
      }
    } else if (event.type === 'finished') {
      // Stopped with Control-C, or a session that ended with the code of its last command.
      if (event.code === 130 || (event.host && event.code !== 255)) return;
      this.#mark(event.id, { kind: event.code ? 'failed' : 'done', text: event.command.split('\n')[0], ms: event.ms });
    } else if (event.type === 'notice') {
      this.#mark(event.id, { kind: 'waiting', text: event.text || (this.status[event.id]?.command ?? ''), ms: 0 });
    } else if (!terminals.ended(event.id)) {
      this.#remove([event.id]);
    }
  }

  // ---------- Commands ----------

  /** Writes a command in the terminal. Running it in production needs a confirmation. */
  async type(command: string, run = false) {
    const pane = this.pane;
    const text = command.trim();
    if (run && this.isProduction(this.host)) {
      const answer = await ui.ask({ title: `${t('run')}: ${this.host?.name}`, production: true, code: text, action: t('run'), danger: true });
      if (!answer) return;
    }
    this.popup = null;
    terminals.type(pane, text, run);
  }
  async useFavorite(favorite: Favorite, run: boolean) {
    const names = holes(favorite.command);
    let command = favorite.command;
    if (names.length) {
      const answer = await ui.ask({ title: favorite.name, code: command, fields: names.map((name) => ({ name, label: name })), action: run ? t('run') : t('insert') });
      if (!answer) return;
      command = fill(command, answer);
    }
    await this.type(command, run);
  }
  async editFavorite(favorite: Partial<Favorite> = {}) {
    const answer = await ui.ask({
      title: favorite.id ? t('edit') : t('newFavorite'),
      fields: [
        { name: 'name', label: t('name'), value: favorite.name },
        { name: 'command', label: t('command'), value: favorite.command, hint: t('holesHint'), mono: true },
      ],
      action: t('save'),
    });
    const command = answer?.command.trim();
    if (!answer || !command) return;
    const saved = { id: favorite.id ?? work.newId(), name: answer.name.trim() || command, command };
    const { favorites } = this.library;
    this.changeLibrary({ favorites: favorite.id ? favorites.map((x) => (x.id === saved.id ? saved : x)) : [...favorites, saved] });
    ui.toast(t('saved'));
  }
  removeFavorite(id: string) {
    this.changeLibrary({ favorites: this.library.favorites.filter((x) => x.id !== id) });
  }
  moveFavorite(id: string, target: string, after: boolean) {
    this.changeLibrary({ favorites: work.moveNextTo(this.library.favorites, id, target, after) });
  }

  // ---------- Servers ----------

  async loadServers() {
    this.servers = await api.servers().catch((error) => (ui.fail(error), []));
  }
  connect(server: string, folder?: string | null, options: { group?: string; name?: string; stay?: boolean } = {}): Tab {
    this.popup = null;
    return this.newTab(null, { ...options, run: work.connectCommand(server, folder) });
  }
  toggleProduction(name: string) {
    const { production } = this.library;
    this.changeLibrary({ production: production.includes(name) ? production.filter((x) => x !== name) : [...production, name] });
  }

  // ---------- Bookmarks ----------

  openBookmark(bookmark: Bookmark, options: { group?: string; stay?: boolean } = {}) {
    this.popup = null;
    if (bookmark.server) this.connect(bookmark.server, bookmark.folder, { ...options, name: bookmark.name });
    else this.newTab(bookmark.folder, { ...options, name: bookmark.name });
  }
  openAll(folder: Folder) {
    const all = bookmarksIn(folder.items);
    if (!all.length) return;
    const group = this.addGroup(folder.name, folder.color);
    all.forEach((bookmark, at) => this.openBookmark(bookmark, { group, stay: at > 0 }));
  }
  #folderOptions(except?: string) {
    const inside = except ? findItem(this.library.bookmarks, except) : null;
    return [
      { value: '', label: t('topLevel') },
      ...foldersIn(this.library.bookmarks)
        .filter(({ folder }) => folder.id !== except && !(inside && isFolder(inside) && findItem(inside.items, folder.id)))
        .map(({ folder, depth }) => ({ value: folder.id, label: `${'\u2003'.repeat(depth + 1)}${folder.name}` })),
    ];
  }
  /** Place of the active pane: the server, with the folder of its files if they are open, or the local folder. */
  async addBookmark() {
    const { host, pane } = this;
    const folder = host ? this.remoteFolder(pane) : (this.folderOf(pane) ?? this.home);
    const place = folder && work.baseName(folder, host ? '' : this.home);
    const answer = await ui.ask({
      title: t('addBookmark'),
      code: [host?.name, folder && (host ? folder : work.shortPath(folder, this.home))].filter(Boolean).join(':'),
      fields: [
        { name: 'name', label: t('name'), value: [host?.name, place].filter(Boolean).join(' ') },
        { name: 'folder', label: t('folder'), options: this.#folderOptions() },
      ],
      action: t('save'),
    });
    if (!answer) return;
    const bookmark: Bookmark = { id: work.newId(), name: answer.name.trim() || place || host!.name, server: host ? (host.target ?? host.name) : null, folder };
    this.changeLibrary({ bookmarks: addItem(this.library.bookmarks, answer.folder || null, bookmark) });
    ui.toast(t('saved'));
  }
  async newFolder(parent: string | null = null) {
    const name = await ui.askName(t('newFolder'), '', t('create'));
    if (!name) return;
    const color = work.COLORS[foldersIn(this.library.bookmarks).length % (work.COLORS.length - 1)];
    this.changeLibrary({ bookmarks: addItem(this.library.bookmarks, parent, { id: work.newId(), name, color, open: true, items: [] }) });
  }
  async renameBookmark(id: string, name: string) {
    const next = await ui.askName(t('rename'), name);
    if (next) this.changeBookmark(id, { name: next });
  }
  changeBookmark(id: string, part: Partial<Folder>) {
    this.changeLibrary({ bookmarks: changeItem(this.library.bookmarks, id, part) });
  }
  async moveBookmark(id: string) {
    const answer = await ui.ask({ title: t('moveTo'), fields: [{ name: 'folder', label: t('folder'), options: this.#folderOptions(id) }], action: t('save') });
    if (answer) this.dropBookmark(id, answer.folder || null, 'inside');
  }
  dropBookmark(id: string, target: string | null, where: 'before' | 'after' | 'inside') {
    const { bookmarks } = this.library;
    this.changeLibrary({ bookmarks: where === 'inside' || !target ? moveInto(bookmarks, id, target) : moveBeside(bookmarks, id, target, where === 'after') });
  }
  async removeBookmark(id: string) {
    const item = findItem(this.library.bookmarks, id);
    if (!item) return;
    if (isFolder(item) && item.items.length) {
      const sure = await ui.ask({ title: t('deleteTitle', { name: item.name }), text: t('deleteFolder'), action: t('remove'), danger: true });
      if (!sure) return;
    }
    this.changeLibrary({ bookmarks: withoutItem(this.library.bookmarks, id) });
  }

  // ---------- Backup ----------

  async exportBackup() {
    const { version: _, ...library } = this.library;
    const date = new Date().toLocaleDateString('sv');
    const saved = await api.exportBackup({ app: 'term-vlv', version: 1, settings: this.settings, ...library }, `term-vlv-${date}.json`).catch(ui.fail);
    if (saved) ui.toast(t('exported'));
  }
  async importBackup() {
    const file = await api.importBackup().catch(ui.fail);
    if (!file) return;
    const from = record(file);
    if (from.app !== 'term-vlv' || from.version !== 1) return ui.fail({ code: 'invalid', detail: '' });
    const library = readLibrary(from);
    const answer = await ui.ask({
      title: t('importAsk'),
      text: `${t('importCount', { bookmarks: bookmarksIn(library.bookmarks).length, favorites: library.favorites.length })} ${t('importReplace')}`,
      action: t('combine'),
      other: t('replace'),
    });
    if (!answer) return;
    if (answer.other) {
      this.changeLibrary(library);
      if (from.settings) this.change(readSettings(from.settings));
    } else {
      this.changeLibrary(combine(this.library, library));
    }
    ui.toast(t('importDone'));
  }

  // ---------- Window ----------

  toggle(popup: Popup) {
    this.popup = this.popup === popup ? null : popup;
    if (!this.popup) this.focusTerminal();
    else if (popup === 'servers') void this.loadServers();
  }
  resize(part: Partial<Sizes>) {
    this.sizes = { ...this.sizes, ...part };
  }
  #zoom(by: number) {
    this.change({ fontSize: by ? clamp(this.settings.fontSize + by, FONT.min, FONT.max) : FONT.normal });
  }
  openUrl(url: string) {
    api.openUrl(url).catch(ui.fail);
  }
  /** Closes what is on top, and otherwise the pane. */
  #close() {
    if (ui.question) ui.question.answer(null);
    else if (ui.menu) ui.menu = null;
    else if (this.palette || this.section) {
      this.palette = false;
      this.section = null;
      this.focusTerminal();
    } else if (this.closePreview()) return;
    else if (this.popup) this.toggle(this.popup);
    else void this.closePane();
  }
  async quit() {
    if (this.#quitting) return;
    this.#quitting = true;
    const busy = await api.busyTerminals().catch(() => [] as string[]);
    if (busy.length || this.transfers()) {
      const commands = busy.map((pane) => this.status[pane]?.command ?? '…').join(', ');
      const text = [commands && t('runningBody', { commands }), this.transfers() ? t('quitTransfers') : ''].filter(Boolean).join(' ');
      if (!(await ui.ask({ title: t('quitTitle'), text, action: t('quit'), danger: true }))) {
        this.#quitting = false;
        return;
      }
    }
    clearTimeout(this.#sessionTimer);
    this.#save('session', this.session);
    await this.#saving;
    await api.quit();
  }

  /** Runs an action of the menu, a shortcut or the palette. */
  run(id: string) {
    // A question has to be answered first.
    if (ui.question && id !== 'close' && id !== 'quit') return;
    const popup = POPUPS.find((name) => name === id);
    if (popup) return this.toggle(popup);
    if (id.startsWith('tab-')) return this.goTo(this.order[Number(id.slice(4)) - 1]?.id ?? '');
    const actions: Record<string, () => unknown> = {
      about: () => (this.section = 'about'),
      settings: () => (this.section = 'general'),
      quit: () => this.quit(),
      'new-tab': () => this.newTab(),
      'split-right': () => this.split('row'),
      'split-down': () => this.split('column'),
      'add-bookmark': () => this.addBookmark(),
      close: () => this.#close(),
      find: () => {
        this.finding = true;
        this.finds++;
      },
      clear: () => terminals.clear(this.pane),
      palette: () => {
        this.palette = !this.palette;
        if (!this.palette) this.focusTerminal();
      },
      tabs: () => (this.panel = !this.panelShown),
      files: () => this.toggleFiles(),
      bigger: () => this.#zoom(1),
      smaller: () => this.#zoom(-1),
      'normal-size': () => this.#zoom(0),
      'next-tab': () => this.#next(1),
      'previous-tab': () => this.#next(-1),
      'move-up': () => this.moveTab(this.activeId, -1),
      'move-down': () => this.moveTab(this.activeId, 1),
      'next-pane': () => this.#nextPane(1),
      'previous-pane': () => this.#nextPane(-1),
    };
    actions[id]?.();
  }
}

export const app = new App();
ui.refocus = app.focusTerminal;
