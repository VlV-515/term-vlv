/** xterm.js instances. They live here, not in the components, so changing tabs never ends them. */
import { FitAddon } from '@xterm/addon-fit';
import { SearchAddon } from '@xterm/addon-search';
import { Unicode11Addon } from '@xterm/addon-unicode11';
import { WebLinksAddon } from '@xterm/addon-web-links';
import { Terminal, type ILink } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import { api, asError } from './api';
import { t } from './i18n.svelte';
import { cleanPaste, isRisky } from './paste';
import { terminalTheme, token } from './theme';
import { ui } from './ui.svelte';

interface Session {
  element: HTMLElement;
  terminal: Terminal;
  fit: FitAddon;
  search: SearchAddon;
  alive: boolean;
  started: number;
}
export interface Options {
  folder: string | null;
  /** First command, as if the person had typed it. */
  run: string | null;
  /** Folder of the shell now, to understand the paths on screen; `null` in a server. */
  cwd: () => string | null;
  openPath: (path: string) => void;
}

const FONT = '"SF Mono", ui-monospace, Menlo, monospace';
/** `src/app.ts`, `./run.sh`, `~/notes.md`: words with a slash or an extension. */
const PATH = /[\w@%+~./-]*[/.][\w@%+~./-]*/g;

class Terminals {
  #sessions = new Map<string, Session>();
  #fontSize = 13;
  #safePaste = true;

  /** Shows a terminal inside `host`, starting it the first time. Returns how to take it out. */
  attach(id: string, host: HTMLElement, options: Options): () => void {
    let session = this.#sessions.get(id);
    if (session) {
      host.append(session.element);
    } else {
      session = this.#create(id, host, options);
      this.#sessions.set(id, session);
    }
    const { fit, terminal, element } = session;
    const resize = () => {
      if (host.clientWidth > 40 && host.clientHeight > 30) fit.fit();
    };
    resize();
    if (!session.started) void this.#start(id, session, options);
    const observer = new ResizeObserver(resize);
    observer.observe(host);
    terminal.refresh(0, terminal.rows - 1);
    return () => {
      observer.disconnect();
      if (element.parentElement === host) element.remove();
    };
  }

  #create(id: string, host: HTMLElement, options: Options): Session {
    const element = document.createElement('div');
    element.className = 'terminal-host';
    host.append(element);
    const openLink = (event: MouseEvent, url: string) => {
      if (event.metaKey) api.openLink(url).catch(ui.fail);
    };
    const terminal = new Terminal({
      // The addons of search and Unicode need it.
      allowProposedApi: true,
      fontFamily: FONT,
      fontSize: this.#fontSize,
      lineHeight: 1.2,
      cursorBlink: !matchMedia('(prefers-reduced-motion: reduce)').matches,
      scrollback: 10000,
      macOptionClickForcesSelection: true,
      theme: terminalTheme(),
      linkHandler: { activate: openLink },
    });
    const fit = new FitAddon();
    const search = new SearchAddon();
    terminal.loadAddon(fit);
    terminal.loadAddon(search);
    terminal.loadAddon(new Unicode11Addon());
    terminal.unicode.activeVersion = '11';
    terminal.loadAddon(new WebLinksAddon(openLink));
    terminal.open(element);
    this.#linkPaths(terminal, options);
    const session: Session = { element, terminal, fit, search, alive: false, started: 0 };
    terminal.onData((data) => {
      if (session.alive) api.writeTerminal(id, data).catch(ui.fail);
      else if (data === '\r') void this.#start(id, session, { ...options, run: null });
    });
    terminal.onResize(({ cols, rows }) => {
      if (session.alive) api.resizeTerminal(id, cols, rows).catch(ui.fail);
    });
    terminal.attachCustomKeyEventHandler((event) => {
      if (event.type !== 'keydown' || !event.metaKey || event.ctrlKey || event.altKey) return true;
      // The start and end of the line, as in any text of macOS.
      const keys: Record<string, string> = { ArrowLeft: '\x01', ArrowRight: '\x05', Backspace: '\x15' };
      const send = event.shiftKey ? undefined : keys[event.key];
      if (send) {
        event.preventDefault();
        terminal.input(send);
      }
      return false;
    });
    element.addEventListener(
      'paste',
      (event) => {
        event.preventDefault();
        event.stopPropagation();
        void this.paste(id, event.clipboardData?.getData('text/plain') ?? '');
      },
      { capture: true },
    );
    return session;
  }

  /** Paths that exist in this Mac open with ⌘-click. */
  #linkPaths(terminal: Terminal, { cwd, openPath }: Options) {
    terminal.registerLinkProvider({
      provideLinks(row, done) {
        const folder = cwd();
        const line = terminal.buffer.active.getLine(row - 1);
        const text = line?.translateToString(true) ?? '';
        if (!folder || !line || text.includes('://')) return done(undefined);
        // Wide letters take two columns, so the column is not the position in the text.
        const column = (at: number) => {
          let length = 0;
          for (let x = 0; x < line.length; x++) {
            if (length >= at) return x;
            const cell = line.getCell(x);
            length += cell?.getChars().length || (cell?.getWidth() ? 1 : 0);
          }
          return line.length;
        };
        const found = [...text.matchAll(PATH)].filter((match) => /[\w~]/.test(match[0])).slice(0, 12);
        void Promise.all(
          found.map(async (match): Promise<ILink | null> => {
            const path = await api.findPath(folder, match[0]).catch(() => null);
            if (!path) return null;
            return {
              text: match[0],
              range: { start: { x: column(match.index) + 1, y: row }, end: { x: column(match.index + match[0].length), y: row } },
              activate: (event) => event.metaKey && openPath(path),
            };
          }),
        ).then((links) => done(links.filter((link) => link !== null)));
      },
    });
  }

  async #start(id: string, session: Session, { folder, cwd, run }: Options) {
    const { terminal } = session;
    session.alive = true;
    session.started = Date.now();
    try {
      await api.openTerminal(id, cwd() ?? folder, terminal.cols, terminal.rows, run, (bytes) => {
        // The reader waits for this confirmation when too much output is pending.
        terminal.write(bytes, () => void api.drawnTerminal(id, bytes.length));
      });
    } catch (error) {
      session.alive = false;
      terminal.writeln(asError(error).detail);
      ui.fail(error);
    }
  }

  /** The shell ended. True when it lasted so little that something is wrong with it: then the
   * terminal stays, to read why. */
  ended(id: string): boolean {
    const session = this.#sessions.get(id);
    if (!session) return false;
    session.alive = false;
    const broken = Date.now() - session.started < 2000;
    if (broken) session.terminal.write(`\r\n\x1b[2m${t('shellEnded')}\x1b[0m\r\n`);
    return broken;
  }

  async paste(id: string, raw: string) {
    const terminal = this.#sessions.get(id)?.terminal;
    const text = cleanPaste(raw);
    if (!terminal || !text) return;
    if (this.#safePaste && isRisky(text)) {
      const answer = await ui.ask({ title: t('pasteTitle'), text: t('pasteBody'), code: text, action: t('paste') });
      if (!answer) return;
    }
    terminal.paste(text);
  }

  /** Writes a command, and runs it if asked. */
  type(id: string, command: string, run: boolean) {
    const terminal = this.#sessions.get(id)?.terminal;
    if (!terminal) return;
    const text = cleanPaste(command);
    // What was half written would become part of the command.
    if (run) terminal.input('\x05\x15');
    // Without this mode, each line would run by itself: then it asks first.
    if (!run && text.includes('\n') && !terminal.modes.bracketedPasteMode) void this.paste(id, text);
    else if (text) terminal.paste(text);
    if (run) terminal.input('\r');
    terminal.focus();
  }

  focus(id: string) {
    this.#sessions.get(id)?.terminal.focus();
  }
  /** What is on screen, also when macOS does not draw the window because it is covered. */
  text(id: string): string {
    const buffer = this.#sessions.get(id)?.terminal.buffer.active;
    if (!buffer) return '';
    return Array.from({ length: buffer.length - buffer.baseY }, (_, row) => buffer.getLine(buffer.baseY + row)?.translateToString(true) ?? '').join('\n');
  }
  selection = (id: string) => this.#sessions.get(id)?.terminal.getSelection() ?? '';
  clear = (id: string) => this.#sessions.get(id)?.terminal.clear();

  find(id: string, text: string, step: 'first' | 'next' | 'previous') {
    const search = this.#sessions.get(id)?.search;
    if (!search) return;
    if (!text) return search.clearDecorations();
    const color = token('accent');
    const decorations = { matchBackground: token('selection'), activeMatchBackground: color, activeMatchBorder: color, matchOverviewRuler: color, activeMatchColorOverviewRuler: color };
    if (step === 'previous') search.findPrevious(text, { decorations });
    else search.findNext(text, { decorations, incremental: step === 'first' });
  }
  /** Tells which match is selected, from 0, and how many there are. */
  onFound(id: string, result: (at: number, count: number) => void): () => void {
    const listener = this.#sessions.get(id)?.search.onDidChangeResults((e) => result(e.resultIndex, e.resultCount));
    return () => listener?.dispose();
  }
  endFind(id: string) {
    const session = this.#sessions.get(id);
    session?.search.clearDecorations();
    session?.terminal.clearSelection();
  }

  async close(ids: string[]) {
    for (const id of ids) {
      const session = this.#sessions.get(id);
      session?.terminal.dispose();
      session?.element.remove();
      this.#sessions.delete(id);
    }
    await api.closeTerminals(ids);
  }

  setUp(fontSize: number, safePaste: boolean) {
    this.#fontSize = fontSize;
    this.#safePaste = safePaste;
    for (const { terminal, fit, element } of this.#sessions.values()) {
      terminal.options.theme = terminalTheme();
      terminal.options.fontSize = fontSize;
      if (element.isConnected) fit.fit();
    }
  }
}

export const terminals = new Terminals();
