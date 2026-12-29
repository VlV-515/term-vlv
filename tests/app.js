// Runs inside the window of the real app. `scripts/test-app.mjs` starts it and reads the result.
// CONFIG, PASSPHRASE, MAC, REMOTE and PHASE are written before this text.
(async () => {
  const { app, files, terminals, ui, api } = window.termVlv;
  const { invoke } = window.__TAURI_INTERNALS__;
  const results = [];
  const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  async function until(what, test, seconds = 12) {
    const end = Date.now() + seconds * 1000;
    while (Date.now() < end) {
      const value = await test();
      if (value) return value;
      await pause(50);
    }
    throw new Error(`waited for: ${what}\n${screen()}`);
  }
  /** After each check, so a window that hangs also tells how far it got. */
  const keep = async () => invoke('save', { name: 'library', value: { ...(await api.load('library')), version: 1, results } });
  async function check(name, run) {
    const limit = pause(20000).then(() => Promise.reject(new Error(`took too long\n${screen()}`)));
    try {
      await Promise.race([run(), limit]);
      results.push({ name, ok: true });
    } catch (error) {
      results.push({ name, ok: false, error: String(error?.message ?? JSON.stringify(error)) });
    }
    await keep();
    // Without a shell, nothing else can work.
    if (results.length === 1 && !results[0].ok) throw new Error('stopped');
  }
  const equal = (got, wanted) => {
    if (JSON.stringify(got) !== JSON.stringify(wanted)) throw new Error(`got ${JSON.stringify(got)}, wanted ${JSON.stringify(wanted)}`);
  };
  const screen = (pane = app.pane) => terminals.text(pane);
  const run = (command, pane = app.pane) => terminals.type(pane, command, true);
  const idle = (pane = app.pane) => until('an idle shell', () => app.status[pane] && !app.status[pane].command && screen(pane).trim());
  const answer = async (values = {}) => {
    const question = await until('a question', () => ui.question);
    question.answer(values);
    return question;
  };

  // The person can use another app while this runs.
  for (const type of ['blur', 'focus']) addEventListener(type, (event) => event.stopImmediatePropagation(), true);
  app.setFocused(true);
  if (PHASE === 1) {
    await check('a shell opens and answers', async () => {
      await idle();
      run('echo real-$((20 + 22))');
      await until('the answer', () => screen().includes('real-42'));
    });
    await check('it follows the folder and the branch', async () => {
      run(`mkdir -p ${MAC}/work && cd ${MAC}/work && git init -q -b trunk .`);
      await until('the folder', () => app.status[app.pane].cwd.endsWith('/work') && app.status[app.pane].branch === 'trunk');
    });
    await check('the size of the terminal reaches the shell', async () => {
      app.split('row');
      await idle();
      run('stty size');
      const text = await until('the size', () => screen().match(/^(\d+) (\d+)\s*$/m));
      if (Number(text[2]) > 90 || Number(text[1]) < 10) throw new Error(`strange size ${text[0]}`);
      equal(app.status[app.pane].cwd.endsWith('/work'), true);
    });
    await check('a pane that runs something asks before closing', async () => {
      const pane = app.pane;
      run('sleep 60');
      await until('the command', () => app.status[pane]?.command === 'sleep 60');
      app.run('close');
      await answer(null);
      equal(app.tab.focus, pane);
      app.run('close');
      await answer({});
      await until('one pane', () => typeof app.tab.layout === 'string');
    });
    await check('a tab tells that it failed, is done or waits', async () => {
      const first = app.activeId;
      const second = app.newTab().id;
      const pane = app.pane;
      await idle();
      equal(app.panelShown, true);
      const sign = (kind) => until(kind, () => document.querySelector(`.tab.${kind}`));
      run('sleep 0.5; false');
      app.goTo(first);
      await sign('failed');
      app.goTo(second);
      await until('no sign', () => !document.querySelector('.tab.notice'));
      run('sleep 0.5');
      app.goTo(first);
      await sign('done');
      app.goTo(second);
      run('read "?Continue? (y/n) "');
      app.goTo(first);
      await sign('waiting');
      app.goTo(second);
      run('y', pane);
      await until('the end of the wait', () => !app.status[pane].command);
      app.goTo(first);
      await pause(300);
      equal(app.noticeCount, 0);
      // From another app, the active tab also keeps its sign until the person comes back.
      app.setFocused(false);
      run('sleep 0.3');
      await sign('done');
      app.setFocused(true);
      await until('no sign', () => !document.querySelector('.tab.notice'));
    });
    await check('the shortcuts of the menu reach the interface', async () => {
      const [shift, command] = [1 << 17, 1 << 20];
      const press = async (key, code, flags = 0) => equal([key, flags, await invoke('press_key', { code, flags: flags | command })], [key, flags, true]);
      const count = app.tabs.length;
      await press('t', 17);
      await until('a tab', () => app.tabs.length === count + 1);
      await idle();
      await press('d', 2);
      await until('two panes', () => typeof app.tab.layout !== 'string');
      await idle();
      await press('w', 13);
      await until('one pane', () => typeof app.tab.layout === 'string');
      await press('w', 13);
      await until('the tab closed', () => app.tabs.length === count);
      for (const [key, code, popup] of [['f', 3, 'favorites'], ['h', 4, 'history'], ['s', 1, 'servers']]) {
        await press(key, code, shift);
        await until(popup, () => app.popup === popup && document.querySelector('.quick'));
      }
      await press('w', 13);
      await until('no window', () => !app.popup);
      await press('b', 11);
      await until('no tabs', () => !app.panelShown);
      await press('b', 11);
      await press('k', 40);
      await until('the palette', () => app.palette);
      await press('k', 40);
      await press(',', 43);
      await until('the settings', () => app.section);
      await press('w', 13);
      await until('no settings', () => !app.section);
      app.panel = null;
    });
    await check('running a command does not join what was half written', async () => {
      terminals.type(app.pane, 'echo half', false);
      await until('the text', () => screen().includes('echo half'));
      run('echo whole-$((3 + 4))');
      await until('the result', () => /^whole-7$/m.test(screen()));
    });
    await check('the keyboard goes where the person expects', async () => {
      const inTerminal = () => document.activeElement?.closest('.terminal-host');
      app.focusTerminal();
      // macOS does not draw a covered window, and the keyboard waits for a drawing.
      if (!(await Promise.race([new Promise((r) => requestAnimationFrame(() => r(true))), pause(1500)]))) {
        results.push({ name: '  (the window was covered: the keyboard was not checked)', ok: true });
        return;
      }
      await until('the terminal', inTerminal);
      const named = ui.askName('Test', 'old name');
      await until('the field', () => document.activeElement?.name === 'name');
      equal(getSelection().toString() || document.activeElement.value.slice(document.activeElement.selectionStart, document.activeElement.selectionEnd), 'old name');
      ui.question.answer(null);
      await named;
      await until('the terminal again', inTerminal);
      const plain = ui.ask({ title: 'Test', action: 'Go' });
      await until('the main button', () => document.activeElement?.type === 'submit');
      ui.question.answer(null);
      await plain;
      app.run('find');
      await until('the bar', () => document.activeElement?.closest('.find'));
      terminals.focus(app.pane);
      app.run('find');
      await until('the bar again', () => document.activeElement?.closest('.find'));
      app.finding = false;
      app.run('palette');
      await until('the palette', () => document.activeElement?.role === 'combobox');
      app.run('palette');
      await until('the terminal at the end', inTerminal);
    });
    await check('files dropped from Finder write their paths', async () => {
      const box = document.querySelector('.terminal-host').getBoundingClientRect();
      const payload = { paths: [`${MAC}/a b.txt`], position: { x: box.left + 20, y: box.top + 20 } };
      await invoke('plugin:event|emit_to', { target: { kind: 'Webview', label: 'main' }, event: 'tauri://drag-drop', payload });
      await until('the path', () => screen().replaceAll('\n', '').includes("a b.txt'"));
      run('true');
    });
    await check('a lot of output does not stop the window', async () => {
      const started = Date.now();
      run('seq 1 150000; echo all-$((1 + 1))');
      await until('the end', () => screen().includes('all-2'), 40);
      results.push({ name: `  150000 lines took ${Date.now() - started} ms`, ok: true });
    });
    await check('find, clear and the palette', async () => {
      app.run('find');
      const input = await until('the bar', () => document.querySelector('.find input'));
      input.value = '14999';
      input.dispatchEvent(new Event('input', { bubbles: true }));
      await until('matches', () => /\d+\/\d+/.test(document.querySelector('.find [role=status]').textContent));
      app.finding = false;
      app.run('clear');
      await until('a clean screen', () => !screen().includes('all-2'));
      app.run('palette');
      await until('results', () => document.querySelectorAll('.results button').length > 10);
      app.palette = false;
    });
    await check('a risky paste asks, and a clean one does not', async () => {
      void terminals.paste(app.pane, 'echo one\necho two');
      equal((await answer(null)).code, 'echo one\necho two');
      await terminals.paste(app.pane, 'echo pasted');
      await until('the text', () => screen().includes('echo pasted'));
      terminals.type(app.pane, '', true);
    });
    await check('commands reach the history, without secrets', async () => {
      run('echo --token abc123');
      await until('its end', () => screen().includes('\n--token abc123'));
      run('echo last');
      const find = (text) => api.searchHistory({ text, cwd: null, servers: false, failed: false, limit: 9 });
      await until('the entry', async () => (await find('echo last')).length);
      equal((await find('abc123')).length, 0);
      equal((await find('echo real'))[0].code, 0);
    });
    await check('paths of the screen are found', async () => {
      equal((await api.findPath(MAC, 'work'))?.endsWith('/work'), true);
      equal(await api.findPath(MAC, 'nothing.txt'), null);
    });
    await check('the servers of the configuration are listed', async () => {
      await app.loadServers();
      equal(app.servers.map((x) => x.name), ['box']);
      void app.newListGroup('servers', 'box');
      await answer({ name: 'Work' });
      await until('the group', () => app.library.serverGroup.box);
      void app.newListGroup('favorites');
      await answer({ name: 'Daily' });
      await until('the other group', () => app.library.groups.favorites.length === 1);
      app.popup = 'servers';
      await until('the server in its group', () => document.querySelector('.quick .inside')?.textContent.includes('box'));
      app.popup = null;
    });
    await check('ssh asks for the passphrase once and the server is known', async () => {
      app.newTab(null, { run: `ssh -t -F ${CONFIG} box 'cd ${REMOTE} && HOME=${REMOTE} exec /bin/sh -i'` });
      const pane = app.pane;
      await until('the question', () => app.status[pane]?.waiting);
      await api.writeTerminal(pane, `${PASSPHRASE}\r`);
      await until('the server', () => app.host?.name === 'box');
      await until('its shell', () => screen().includes('sh-3.2$'));
    });
    await check('a server is made, corrected, changed and deleted', async () => {
      const group = app.library.groups.servers[0].id;
      const fields = { name: 'my server', address: '127.0.0.1', user: 'ana', port: '2200', key: '', group };
      void app.editServer();
      await answer(fields);
      const again = await until('the correction', () => ui.question?.problem && ui.question);
      equal(again.fields[0].value, 'my server');
      again.answer({ ...fields, name: 'mine' });
      const mine = await until('the server', () => app.servers.find((x) => x.name === 'mine'));
      equal([mine.own, mine.port, app.servers.length, app.library.serverGroup.mine], [true, '2200', 2, group]);
      const names = () => app.servers.map((x) => x.name).join();
      equal(names(), 'mine,box');
      app.popup = 'servers';
      const rows = await until('both rows', () => {
        const found = [...document.querySelectorAll('.quick .inside .item')];
        return found.length === 2 && found;
      });
      const point = (element, at) => {
        const box = element.getBoundingClientRect();
        return { clientX: box.left + 60, clientY: box.top + box.height * at, button: 0, bubbles: true };
      };
      rows[0].dispatchEvent(new PointerEvent('pointerdown', point(rows[0], 0.5)));
      dispatchEvent(new PointerEvent('pointermove', point(rows[1], 0.9)));
      dispatchEvent(new PointerEvent('pointerup', point(rows[1], 0.9)));
      await until('the new order', () => names() === 'box,mine');
      app.placeItems('servers', 'mine', group)[0].run();
      equal(names(), 'mine,box');
      app.popup = null;
      void app.editServer('mine');
      await answer({ ...fields, name: 'mine-2', port: '' });
      const changed = await until('the change', () => app.servers.find((x) => x.name === 'mine-2'));
      equal(names(), 'mine-2,box');
      equal([changed.port, app.library.serverGroup['mine-2'], 'mine' in app.library.serverGroup], ['', group, false]);
      void app.removeServer('mine-2');
      await answer();
      await until('only the other', () => app.servers.length === 1 && !app.library.serverGroup['mine-2']);
    });
    await check('files of the server, with every operation', async () => {
      app.run('files');
      const side = await until('the files', () => files.side?.server && !files.side.loading && files.side.folder && files.side);
      equal(side.error, '');
      await side.go(REMOTE);
      equal(side.entries.map((x) => x.name), ['hello.txt']);
      files.toggleBoth();
      await files.mac.go(MAC);
      await api.makeFile(files.mac.place, 'up ñ.txt', false);
      await files.transfer(files.mac.place, ['up ñ.txt', 'work'], side.place, false);
      await until('the upload', () => side.entries.length === 3);
      void files.make(side, true);
      await answer({ name: 'inside' });
      await until('the folder', () => side.entries.some((x) => x.name === 'inside'));
      void files.rename(side, 'up ñ.txt');
      await answer({ name: 'renamed.txt' });
      await until('the name', () => side.entries.some((x) => x.name === 'renamed.txt'));
      files.hold(side, ['renamed.txt'], true);
      await files.transfer(files.clipboard.from, ['renamed.txt'], { ...side.place, folder: `${REMOTE}/inside` }, true);
      await files.transfer({ ...side.place, folder: `${REMOTE}/inside` }, ['renamed.txt'], files.mac.place, false);
      await until('the download', () => files.mac.entries.some((x) => x.name === 'renamed.txt'));
      // Taken names: keep both.
      const again = files.transfer(side.place, ['hello.txt'], { pane: null, folder: `${MAC}/work` }, false);
      await again;
      const taken = files.transfer(side.place, ['hello.txt'], { pane: null, folder: `${MAC}/work` }, false);
      await answer({});
      await taken;
      equal((await api.listFiles({ pane: null, folder: `${MAC}/work` })).entries.map((x) => x.name).filter((x) => x.startsWith('hello')).sort(), ['hello copy.txt', 'hello.txt']);
      await files.show(side, `${REMOTE}/hello.txt`);
      equal(files.preview.content.text, 'hello');
      files.closePreview();
      void files.remove(side, ['inside', 'work']);
      const question = await answer({});
      equal(question.danger, true);
      await until('they are gone', () => side.entries.length === 1);
      equal(ui.toasts.filter((x) => x.error).map((x) => x.text), []);
    });
    await check('without the session, the files are those of this Mac', async () => {
      run('exit');
      await until('the end', () => !app.host);
      await until('the Mac', () => files.side.server === null && files.side.folder && !files.side.loading);
      files.open = false;
    });
    await check('a restart asks about what is running, and can be cancelled', async () => {
      equal(await api.checkUpdate().catch((error) => error.code), 'update_off');
      await idle();
      run('sleep 30');
      await until('the command', () => app.status[app.pane].command);
      let ended = 0;
      const cancelled = app.leave('restart', async () => void ended++);
      equal((await answer(null)).danger, true);
      await cancelled;
      equal([ended, app.ending], [0, false]);
      // The update could not be installed: everything goes on.
      const broken = app.leave('restart', () => Promise.reject({ code: 'update', detail: '' })).catch((error) => error.code);
      await answer({});
      equal([await broken, app.ending], ['update', false]);
      equal((await api.busyTerminals()).includes(app.pane), true);
      await api.writeTerminal(app.pane, '\x03');
      await idle();
    });
    await check('library and settings are saved', async () => {
      const group = app.addGroup('Project', 'green');
      app.toGroup(app.activeId, group);
      app.changeLibrary({ favorites: [{ id: 'f', name: 'List', command: 'ls', group: app.library.groups.favorites[0].id }], production: ['box'] });
      app.change({ language: 'es', fontSize: 15 });
      await until('the language', () => document.querySelector('aside h2').textContent === 'Pestañas');
      await pause(900);
      equal((await api.load('library')).favorites[0].command, 'ls');
      equal((await api.load('settings')).fontSize, 15);
    });
  } else {
    await check('the session of before comes back', async () => {
      await idle();
      equal(app.tabs.length, 3);
      equal(app.groups.map((x) => x.name), ['Project']);
      equal(app.settings.language, 'es');
      equal(app.isProduction({ name: 'box' }), true);
      const { groups, serverGroup, favorites } = app.library;
      equal([groups.servers[0].name, groups.favorites[0].name], ['Work', 'Daily']);
      equal([serverGroup.box, favorites[0].group], [groups.servers[0].id, groups.favorites[0].id]);
      app.goTo(app.order.at(-1).id);
      app.goTo(app.tabs[0].id);
      await until('its folder', () => app.status[app.pane]?.cwd.endsWith('/work'));
    });
    await check('exit closes the tab', async () => {
      const count = app.tabs.length;
      await idle();
      await pause(2100);
      run('exit');
      await until('one less', () => app.tabs.length === count - 1);
    });
  }
  results.push({ name: 'no errors on screen', ok: !ui.toasts.some((x) => x.error), error: JSON.stringify(ui.toasts) });
  await keep();
  void app.quit();
  await pause(500);
  ui.question?.answer({});
})().catch(() => window.__TAURI_INTERNALS__.invoke('quit'));
