# Architecture

Tauri 2 runs one window. Rust owns processes, SSH, files and saved data. Svelte 5 draws, and xterm.js shows the terminals.

```text
zsh ── pseudo terminal ── terminal.rs ── channel ── terminals.ts ── xterm.js
             scanner.rs ┘      └─ events ── app.svelte.ts ── components
ssh ── socket ── connection.rs ── files.rs ── files.svelte.ts ── FileSide
```

## Rust: `src-tauri/src`

| File | What it does |
| --- | --- |
| `terminal.rs` | Shells of each pane: open, write, resize, close, and a watcher that tells their state |
| `scanner.rs` | Reads the output for the marks of the zsh integration, bells, notifications and questions |
| `process.rs` | Folder, branch, and whether a program hides what is typed |
| `connection.rs` | Sockets of `ssh`, and the file channel over them |
| `files.rs` | The same operations for this Mac and a server, and the transfers |
| `history.rs` | Commands that ran, without secrets, and the import from zsh |
| `servers.rs` | Servers of `~/.ssh/config`, and those made in the app |
| `store.rs` | `settings`, `session` and `library`, written atomically |
| `commands.rs` | What the interface can call. Thin |
| `update.rs` | New versions: looks for them, downloads, verifies and installs. The only network code apart from `ssh` |
| `menu.rs` | Native menu, in both languages |
| `../shell/.zshenv` | Integration with zsh |

## Interface: `src`

| File | What it does |
| --- | --- |
| `lib/app.svelte.ts` | State of the window and every action |
| `lib/files.svelte.ts` | State of the file manager |
| `lib/updates.svelte.ts` | State of the update: when to look, and what the person accepted |
| `lib/terminals.ts` | xterm.js instances, which outlive the components |
| `lib/ui.svelte.ts` | Questions, menus and messages |
| `lib/workspace.ts`, `library.ts`, `file-list.ts`, `paste.ts`, `update.ts` | Pure logic, with tests |
| `lib/api.ts` | The only door to Rust |
| `lib/demo.ts` | Sample data for a browser. Not in the release build |
| `lib/i18n.svelte.ts` | Every text, in English and Spanish |
| `components/` | One file for each part of the screen |

## Decisions

- **The integration does not touch the files of the person.** The app starts zsh with its own `ZDOTDIR`, which restores the real one and then adds its hooks.
- **Its marks have a secret for each session.** A file shown with `cat` cannot pretend that a command ended.
- **SSH is the one of macOS.** A function adds the options to share the connection. Agents, `ProxyJump` and hardware keys work because nothing replaces them. See [SSH.md](SSH.md).
- **Servers made in the app have their own file**, `~/.ssh/term-vlv.conf`. The configuration of the person only gets one `Include` line, and any terminal can use them.
- **The window sets the pace.** Rust stops reading a shell when more than 1 MB is waiting to be drawn, so endless output cannot fill the memory.
- **One thread writes to each shell**, so what is typed arrives in order.
- **Every file operation says which server it is for.** If the pane is in another one, nothing happens.
- **Restored tabs start when they are visited.** Opening the app does not start twenty shells or ask for five passwords.
- **Transfers use a temporary name.** The final name appears only when the copy is complete.
- **Saved files that cannot be read are set aside**, never overwritten.
- **Updates come from GitHub Releases, signed.** A package must have the signature of the key in `tauri.conf.json`, for the version it announces. Nothing is downloaded without a click, and restarting asks the same as quitting.
- **The app is signed with a certificate of its own**, so updates keep the permissions of macOS. See [RELEASE.md](RELEASE.md#signing).
- **Dragging uses the pointer, not the drag of the browser**, because the window needs the native one to receive files from Finder.

## Saved data

`~/Library/Application Support/dev.vlv.termvlv`, readable only by the user:

| File | Content |
| --- | --- |
| `settings.json` | Language, theme and preferences |
| `session.json` | Tabs, groups, panes, folders and sizes |
| `library.json` | Favorites, groups and production marks |
| `history.jsonl` | One command per line |

`TERM_VLV_DATA_DIR` uses another folder.
