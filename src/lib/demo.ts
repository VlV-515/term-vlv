/** Sample data for `npm run dev` in a browser, and for the pictures of the docs. Nothing here
 * reaches the app. A small shell answers: `help` lists what it knows. */
import type { Api } from './api';
import type { FileEntry, HistoryEntry, Place, Server, Status, TerminalEvent } from './types';
import { joinPath, parentPath } from './workspace';

const HOME = '/Users/ana';
const now = Math.floor(Date.now() / 1000);
let HOSTS: Server[] = [
  { name: 'web-1', user: 'deploy', address: '203.0.113.10', port: '', key: '', own: false },
  { name: 'staging', user: 'deploy', address: 'staging.example.com', port: '', key: '', own: false },
  { name: 'pi', user: 'ana', address: '192.168.1.20', port: '', key: '', own: true },
];

type Node = { text?: string; folder?: Record<string, Node>; link?: string; at: number; mode: string; size?: number };
const file = (text = '', size?: number, mode = 'rw-r--r--'): Node => ({ text, size, at: now - text.length * 997, mode });
const folder = (inside: Record<string, Node> = {}): Node => ({ folder: inside, at: now - Object.keys(inside).length * 9973, mode: 'rwxr-xr-x' });
const shop = () =>
  folder({
    '.env.example': file('API_URL=\n'),
    'README.md': file('# Shop\n\nThe online store.\n'),
    'package.json': file('{\n  "name": "shop",\n  "scripts": { "dev": "vite", "test": "vitest" }\n}\n'),
    src: folder({ 'cart.ts': file('export const total = (items: { price: number }[]) =>\n  items.reduce((sum, item) => sum + item.price, 0);\n'), 'main.ts': file("import './app.css';\n"), components: folder() }),
    public: folder({ 'logo.svg': file('<svg/>') }),
  });
const mac = folder({ Users: folder({ ana: folder({ '.zshrc': file('alias ll="ls -l"\n'), Desktop: folder(), Documents: folder({ 'notes.md': file('# Notes\n') }), Downloads: folder({ 'photo.png': file('\0', 2_480_000) }), Projects: folder({ shop: shop(), api: folder({ 'main.rs': file('fn main() {}\n') }), blog: folder() }) }) }) });
const server = () =>
  folder({
    home: folder({ deploy: folder({ 'backup.sh': file('#!/bin/sh\ntar czf backup.tar.gz /var/www\n', undefined, 'rwxr-xr-x'), 'backup.tar.gz': file('\0', 184_300_000), logs: folder({ 'access.log': file('GET / 200\n'.repeat(300)), 'error.log': file('') }) }) }),
    var: folder({ www: folder({ shop: shop() }) }),
  });

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const failure = (code: string) => ({ code, detail: '' });
const copy = (node: Node): Node => JSON.parse(JSON.stringify(node));

interface Shell {
  status: Status;
  output: (bytes: Uint8Array) => void;
  line: string;
  answer: ((line: string) => void) | null;
  stop: boolean;
}
const shells = new Map<string, Shell>();
const trees = new Map<string, Node>();
const listeners = new Set<(event: TerminalEvent) => void>();
const stopped = new Set<string>();
const update = new URLSearchParams(location.search).get('update');
const saved: Record<string, unknown> = {
  library: {
    version: 1,
    production: ['web-1'],
    groups: {
      favorites: [{ id: 'g1', name: 'Shop', color: 'blue', open: true }, { id: 'g2', name: 'Server care', color: 'green', open: true }],
      servers: [{ id: 'g3', name: 'Work', color: 'orange', open: true }],
    },
    serverGroup: { 'web-1': 'g3', staging: 'g3' },
    serverOrder: [],
    favorites: [
      { id: 'f1', name: 'Run the tests', command: 'npm test', group: 'g1' },
      { id: 'f2', name: 'Follow a log', command: 'tail -f {{file}} -n {{lines}}', group: 'g2' },
      { id: 'f3', name: 'Free space', command: 'df -h', group: 'g2' },
      { id: 'f4', name: 'Git status', command: 'git status', group: null },
    ],
  },
};
let past: HistoryEntry[] = ['npm test', 'git status', 'ssh web-1', 'npm run build', 'docker compose up -d', 'git push', 'cargo clippy --all-targets'].map((command, at) => ({
  command,
  cwd: `${HOME}/Projects/${at % 3 ? 'shop' : 'api'}`,
  host: command.startsWith('ssh') ? 'web-1' : null,
  at: now - (at + 1) ** 3 * 700,
  code: at === 3 ? 1 : 0,
  ms: at * 2600,
}));

const tell = (event: TerminalEvent) => listeners.forEach((run) => run(event));
function change(shell: Shell, part: Partial<Status>) {
  Object.assign(shell.status, part);
  tell({ type: 'status', ...shell.status });
}
const encoder = new TextEncoder();
const print = (shell: Shell, text: string) => shell.output(encoder.encode(text.replaceAll('\n', '\r\n')));
function prompt(shell: Shell) {
  const { host, cwd, branch } = shell.status;
  const where = cwd.replace(HOME, '~');
  print(shell, host ? `\x1b[32m${host.user}@${host.name}\x1b[0m:\x1b[34m~\x1b[0m$ ` : `\x1b[34m${where}\x1b[0m${branch ? ` \x1b[35m${branch}\x1b[0m` : ''} \x1b[33m❯\x1b[0m `);
}
const ask = (shell: Shell, question: string) => {
  print(shell, question);
  change(shell, { waiting: true });
  return new Promise<string>((resolve) => (shell.answer = resolve)).then((answer) => (change(shell, { waiting: false }), answer));
};

async function run(shell: Shell, command: string): Promise<number> {
  const [name, ...rest] = command.split(/\s+/);
  const target = rest.at(-1) ?? '';
  if (name === 'help') print(shell, 'ls, cd, npm test, npm run build, ask, wait <seconds>, fail, seq <n>, ssh <server>, exit\n');
  else if (name === 'ls') print(shell, `${Object.keys(find(shell.status.host ? trees.get(shell.status.host.name)! : mac, shell.status.host ? '/home/deploy' : shell.status.cwd).folder!).filter((x) => !x.startsWith('.')).join('  ')}\n`);
  else if (name === 'cd') {
    const path = target.startsWith('/') ? target : target === '..' ? parentPath(shell.status.cwd) : !target || target === '~' ? HOME : joinPath(shell.status.cwd, target);
    if (shell.status.host) return 0;
    try {
      if (!find(mac, path).folder) throw 0;
    } catch {
      print(shell, `cd: no such file or directory: ${target}\n`);
      return 1;
    }
    change(shell, { cwd: path, branch: path.includes('/shop') ? 'main' : null });
  } else if (command === 'npm test' || command.startsWith('npm run')) {
    print(shell, '\n\x1b[1m RUN \x1b[0m v5.0.0\n\n');
    for (const test of ['cart', 'session', 'price', 'search']) {
      await pause(command === 'npm test' ? 350 : 1500);
      if (shell.stop) return 130;
      print(shell, ` \x1b[32m✓\x1b[0m src/${test}.test.ts\n`);
    }
    print(shell, '\n \x1b[32m24 passed\x1b[0m  https://example.com/report\n warning in \x1b[33msrc/cart.ts\x1b[0m\n');
  } else if (name === 'ask') print(shell, `\n${await ask(shell, 'Overwrite dist? (y/n) ')}\n`);
  else if (name === 'wait') for (let at = 0; at < Number(target) * 10 && !shell.stop; at++) await pause(100);
  else if (name === 'fail') {
    print(shell, '\x1b[31merror\x1b[0m: something failed\n');
    return 1;
  } else if (name === 'seq') print(shell, `${Array.from({ length: Number(target) }, (_, at) => at + 1).join('\n')}\n`);
  else if (name === 'ssh') {
    const host = HOSTS.find((x) => command.includes(x.name));
    if (!host) {
      print(shell, `ssh: Could not resolve hostname ${target}\n`);
      return 255;
    }
    await ask(shell, `${host.user}@${host.address}'s password: `);
    if (!trees.has(host.name)) trees.set(host.name, server());
    print(shell, '\nWelcome to Ubuntu 24.04 LTS\n');
    change(shell, { host });
    while (true) {
      prompt(shell);
      const line = await new Promise<string>((resolve) => (shell.answer = resolve));
      print(shell, '\n');
      if (line === 'exit') break;
      if (line) await run(shell, line);
    }
    change(shell, { host: null });
  } else print(shell, `zsh: command not found: ${name}\n`);
  return 0;
}
async function enter(shell: Shell, line: string) {
  print(shell, '\n');
  if (line === 'exit') return tell({ type: 'exit', id: shell.status.id });
  if (line) {
    const started = Date.now();
    shell.stop = false;
    change(shell, { command: line });
    const code = shell.stop ? 130 : await run(shell, line);
    if (!shells.has(shell.status.id)) return;
    change(shell, { command: null });
    const entry = { command: line, cwd: shell.status.cwd, host: line.startsWith('ssh') ? 'web-1' : null, code, ms: Date.now() - started };
    past = [{ ...entry, at: Math.floor(Date.now() / 1000) }, ...past];
    tell({ type: 'finished', id: shell.status.id, hidden: false, ...entry });
  }
  prompt(shell);
}
function type(shell: Shell, data: string) {
  for (const key of data.replace(/\x1b\[20[01]~/g, '')) {
    if (key === '\r') {
      const { line, answer } = shell;
      shell.line = '';
      shell.answer = null;
      if (answer) answer(line);
      else if (!shell.status.command) void enter(shell, line.trim());
    } else if (key === '\x03') shell.stop = true;
    else if (key === '\x7f') {
      if (shell.line) print(shell, '\b \b');
      shell.line = shell.line.slice(0, -1);
    } else if (key >= ' ') {
      shell.line += key;
      print(shell, shell.status.waiting && shell.status.command?.startsWith('ssh') ? '' : key);
    }
  }
}

function find(tree: Node, path: string): Node {
  let node: Node | undefined = tree;
  for (const part of path.split('/').filter(Boolean)) node = node?.folder?.[part];
  if (!node) throw failure('missing');
  return node;
}
function tree(pane: string | null): Node {
  if (!pane) return mac;
  const host = shells.get(pane)?.status.host;
  if (!host) throw failure('disconnected');
  return trees.get(host.name)!;
}
const inside = ({ pane, folder }: Place) => find(tree(pane), folder).folder!;
const weight = (node: Node): number => (node.folder ? Object.values(node.folder).reduce((sum, x) => sum + weight(x), 0) : (node.size ?? node.text?.length ?? 0));
function free(names: Record<string, Node>, name: string): string {
  const dot = name.lastIndexOf('.') > 0 ? name.lastIndexOf('.') : name.length;
  let next = name;
  for (let at = 1; next in names; at++) next = `${name.slice(0, dot)} copy${at > 1 ? ` ${at}` : ''}${name.slice(dot)}`;
  return next;
}

export const demo: Api = {
  load: async (name) => {
    const own = localStorage.getItem(`term-vlv-${name}`);
    return own ? JSON.parse(own) : (saved[name] ?? null);
  },
  save: async (name, value) => localStorage.setItem(`term-vlv-${name}`, JSON.stringify(value)),
  homeFolder: async () => HOME,
  setMenuLanguage: async () => {},
  openUrl: async (url) => void open(url, '_blank', 'noopener'),
  openLink: async (url) => void open(url, '_blank', 'noopener'),
  copyText: (text) => navigator.clipboard.writeText(text),
  readClipboard: () => navigator.clipboard.readText(),
  notify: async (_pane, title, body) => console.info(`notification: ${title}. ${body}`),
  setBadge: async () => {},
  quit: async () => location.reload(),

  async openTerminal(id, cwd, _cols, _rows, first, output) {
    const start = cwd ?? HOME;
    const shell: Shell = { status: { id, cwd: start, branch: start.includes('/shop') ? 'main' : null, command: null, waiting: false, host: null }, output, line: '', answer: null, stop: false };
    shells.set(id, shell);
    change(shell, {});
    prompt(shell);
    if (first) type(shell, `${first}\r`);
  },
  writeTerminal: async (id, data) => type(shells.get(id)!, data),
  resizeTerminal: async () => {},
  drawnTerminal: async () => {},
  busyTerminals: async () => [...shells.values()].filter((shell) => shell.status.command).map((shell) => shell.status.id),
  closeTerminals: async (ids) => ids.forEach((id) => shells.delete(id)),
  async findPath(cwd, text) {
    const path = text.startsWith('/') ? text : text.startsWith('~/') ? joinPath(HOME, text.slice(2)) : joinPath(cwd, text);
    try {
      return find(mac, path) && path;
    } catch {
      return null;
    }
  },

  async searchHistory({ text, cwd, servers, failed, limit }) {
    const words = text.toLowerCase().split(/\s+/).filter(Boolean);
    const seen = new Set<string>();
    return past
      .filter((x) => words.every((word) => x.command.toLowerCase().includes(word)) && (!cwd || x.cwd === cwd) && (!servers || x.host) && (!failed || x.code))
      .filter((x) => !seen.has(x.command) && seen.add(x.command))
      .slice(0, limit);
  },
  removeHistory: async (command) => void (past = past.filter((x) => x.command !== command)),
  clearHistory: async () => void (past = []),
  importHistory: async () => past.push({ command: 'git log --oneline', cwd: null, host: null, at: now - 9e6, code: null, ms: 0 }) && 1,
  servers: async () => HOSTS,
  async saveServer(before, server) {
    if (!/^[\w.-]+$/.test(server.name)) throw failure('bad_server_name');
    if (!server.address) throw failure('bad_address');
    if (server.name !== before && HOSTS.some((x) => x.name === server.name)) throw failure('server_exists');
    HOSTS = before ? HOSTS.map((x) => (x.name === before ? server : x)) : [server, ...HOSTS];
  },
  removeServer: async (name) => void (HOSTS = HOSTS.filter((x) => x.name !== name)),

  filesHome: async ({ pane }) => (tree(pane), pane ? '/home/deploy' : HOME),
  async listFiles(place) {
    await pause(place.pane ? 120 : 10);
    const names = inside(place);
    if (!names) throw failure('io');
    const entries = Object.entries(names).map(([name, node]): FileEntry => ({ name, kind: node.folder ? 'folder' : 'file', opens: !!node.folder, size: node.folder ? 0 : weight(node), modified: node.at, mode: node.mode }));
    return { path: place.folder, entries };
  },
  existingFiles: async (place, names) => names.filter((name) => name in inside(place)),
  async makeFile(place, name, isFolder) {
    if (name.includes('/')) throw failure('bad_name');
    if (name in inside(place)) throw failure('exists');
    inside(place)[name] = isFolder ? folder() : file();
  },
  async renameFile(place, from, to) {
    const names = inside(place);
    if (to in names) throw failure('exists');
    names[to] = names[from];
    delete names[from];
  },
  deleteFiles: async (place, names) => names.forEach((name) => delete inside(place)[name]),
  async previewFile(place, name) {
    const node = inside(place)[name];
    const text = node.text ?? '\0';
    return { text: text.includes('\0') ? null : text, truncated: false, size: weight(node) };
  },
  async transfer(id, from, names, to, cut, replace, progress) {
    const source = inside(from);
    const target = inside(to);
    const total = names.reduce((sum, name) => sum + weight(source[name]), 0);
    const steps = from.pane === to.pane ? 1 : Math.min(30, 3 + total / 5e6);
    for (let at = 1; at <= steps; at++) {
      await pause(100);
      if (stopped.delete(id)) throw failure('stopped');
      progress({ done: Math.round((total * at) / steps), total });
    }
    const done = names.map((name) => {
      const final = replace ? name : free(target, name);
      target[final] = copy(source[name]);
      if (cut) delete source[name];
      return final;
    });
    return { names: done, skipped: 0 };
  },
  stopTransfer: async (id) => void stopped.add(id),
  openFile: async () => {},
  revealFile: async () => {},

  exportBackup: async (value) => (sessionStorage.setItem('term-vlv-backup', JSON.stringify(value)), true),
  importBackup: async () => JSON.parse(sessionStorage.getItem('term-vlv-backup') ?? 'null'),

  // `?update` pretends that there is a new version, and `?update=fail` that its download fails.
  async checkUpdate() {
    await pause(600);
    return update === null ? null : { version: '9.0.0', notes: '## New\n\n- **Fictional feature:** only to see this window.' };
  },
  async downloadUpdate(_version, progress) {
    for (let percent = 0; percent <= 100; percent += 5) {
      if (update === 'fail' && percent > 50) throw { code: 'update_network', detail: 'Download request failed with status: 503' };
      progress(percent);
      await pause(80);
    }
  },
  installUpdate: () => pause(1500).then(() => location.reload()),

  onMenu: async () => () => {},
  onTerminal: async (run) => (listeners.add(run), () => listeners.delete(run)),
  onGoToPane: async () => () => {},
  onClose: async () => () => {},
};
