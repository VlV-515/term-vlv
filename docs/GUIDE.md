# Guide

## Tabs

The panel appears with two tabs or more. `⌘B` hides or shows it, and that choice stays.

- Drag tabs to sort them or to put them in a group. Double-click to rename; without a name, a tab shows its folder or server.
- Right-click a group to change its color, ungroup it, or close all its tabs.
- Drag the edge of the panel to change its size, and double-click it to reset it.

| Color | What happened |
| --- | --- |
| Green | The command ended |
| Red | It failed |
| Amber | It waits for an answer |

The mark stays until you open the tab. With the panel hidden, its button shows how many there are. If you are in another app and the command took more than 5 seconds, or it waits for you, macOS also notifies you. Turn that off in **Settings > General**.

## Terminal

- `⌘F` finds text. `⏎` goes to the next match and `⇧⏎` to the previous one.
- `⌘`-click opens web links in the browser, and paths that exist in a preview. A path is never run.
- Drop files from Finder to write their paths.
- `⌘←` and `⌘→` go to the start and the end of the line, and `⌘⌫` deletes it.
- Pasting several lines, or something with `sudo`, asks first.

## Favorite commands

Click a favorite to write it in the terminal, or press ▶ to run it. Write `{{name}}` in the parts that change and it asks for them:

```sh
docker logs -f {{container}} --tail {{lines}}
```

Put them in groups to keep them sorted: create one with the folder button, and drag favorites into it or use their menu. Drag favorites and groups to sort them, or use **Move up** and **Move down** in their menu. Right-click a group to rename it or change its color. Deleting a group keeps what it has.

## History

It keeps the last 20,000 commands with their folder, server, duration and result. Filter by this folder, servers or failed ones. **Import from zsh** adds what you already had.

What you type inside a server is not saved: only that server knows it.

## Servers

They come from `~/.ssh/config`. **New server** adds one with its name, address, user, port and private key, and `ssh name` then works in any terminal. Those can be edited and deleted from their menu. The ones you wrote yourself are only changed in your file.

The new ones are saved in `~/.ssh/term-vlv.conf`. The first time, the app adds one `Include` line at the start of `~/.ssh/config`, and leaves a copy of how it was in `config.before-term-vlv`.

Mark the important ones as **Production**: their terminal turns red, and running a favorite or a command of the history there needs a confirmation.

What you type yourself never asks.

Servers have groups too, separate from those of favorites. **Open all in a tab group**, in the menu of a group, connects to every server in it. Each one asks for its password when you visit its tab, not all at once. They are sorted in the same way. Groups and order do not change the configuration of SSH.

## Files

`⇧⌘E` shows the files of the terminal. In your Mac they follow the folder of the shell. In a server they start in your home folder. The two-column button shows your Mac beside it.

| Action | Keys |
| --- | --- |
| Open or preview | `Space`, `⌘↓`, double-click |
| Parent folder | `⌘↑` |
| Rename | `⏎` |
| Copy, cut, paste | `⌘C`, `⌘X`, `⌘V` |
| Delete | `⌘⌫` |
| Select several | `⌘`-click, `⇧`-click, `⇧↑`, `⇧↓`, `⌘A` |

- Dragging moves inside the same place and copies between two. Hold `⌥` to always copy.
- If a name is taken, it asks whether to keep both or replace.
- Files are written with a temporary name. Cancelling, or losing the connection, never leaves half a file with the final name.
- In your Mac, deleting sends to the Trash. **In a server it cannot be undone.**
- A copy between two servers goes through your Mac.

## Updates

The app looks for a new version on opening and every 6 hours. When there is one, a button appears at the top, which opens **Settings > Updates** with its notes. **Update and restart** downloads it, checks its signature and installs it.

- Restarting ends the terminals, the `ssh` sessions and the copies of files. If something is running it asks first, and cancelling leaves the new version ready for later. Tabs, folders and panes come back.
- If you close Settings during the download, it does not restart until you ask again.
- **Check now** looks at any time, also with the automatic search off. The menu **Term vlv > Check for updates…** does the same.

## Backup

**Settings > Backup** saves favorites, groups, production marks and settings in one JSON file. It has no servers, history, passwords or keys. Its commands and paths are readable, so do not keep secrets in them.

Importing asks whether to **combine**, which adds what you do not have and keeps your settings, or to **replace** everything.
