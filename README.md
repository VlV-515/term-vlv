# Term vlv

<p align="center">
  <img src="docs/images/app-icon.png" width="144" height="144" alt="Term vlv app icon: a golden terminal in front of three colored vertical tabs">
</p>

<p align="center">
  <strong>Your tabs, your servers, your files. One window.</strong><br>
  A terminal for macOS that tells you when it needs you.
</p>

<p align="center">
  <a href="#get-term-vlv"><strong>Get it</strong></a>
  ·
  <a href="https://github.com/VlV-515/term-vlv/releases">Releases</a>
  ·
  <a href="https://sourceforge.net/projects/term-vlv/">SourceForge</a>
  ·
  <a href="docs/GUIDE.md">Guide</a>
  ·
  <a href="#keyboard">Keyboard</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-1.1.0-E6B450" alt="Version 1.1.0">
  <img src="https://img.shields.io/badge/macOS-13%2B-000000?logo=apple&logoColor=white" alt="macOS 13 or later">
  <img src="https://img.shields.io/badge/Rust-Tauri%202-DEA584?logo=rust&logoColor=white" alt="Built with Rust and Tauri 2">
  <img src="https://img.shields.io/badge/Telemetry-None-2D7FF9" alt="No telemetry">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-8A2BE2" alt="MIT License"></a>
</p>

![Term vlv with a group of tabs on the left, a terminal connected to a server, and the files of the Mac and the server side by side](docs/images/window.png)

Type `ssh web-1` as always. The terminal knows you are in a server, and one click shows its files next to those of your Mac. You already logged in, so it does not ask for the password again.

No account, no telemetry and no cloud. It is your shell, with everything you need around it.

## Why Term vlv?

- **Tabs that call you.** A tab glows green when its command ends, red if it failed, and amber when it waits for an answer.
- **The files of your servers, one click away.** Browse, copy, move, rename, preview and drag between your Mac and the server, over the session you already have.
- **Servers in order.** The ones in your `~/.ssh/config` and the ones you add, grouped as you like. Open a whole group at once, each server in its tab.
- **Commands you do not have to remember.** Favorites in groups, with parts that change, such as `tail -f {{file}}`, and a history that also knows where each command ran.
- **Everything with `⌘K`.** Tabs, favorites, servers, history and actions in one search.
- **Careful by default.** It asks before pasting several lines, before closing something that is running, and before running a saved command in a server you marked as production.
- **Your way.** Split panes, groups, dark and light Ayu themes, 🇺🇸 English and 🇲🇽 Español.

## Get Term vlv

For macOS 13 or later on Apple silicon:

1. Download the zip from the [latest release](https://github.com/VlV-515/term-vlv/releases/latest) or from [SourceForge](https://sourceforge.net/projects/term-vlv/files/).
2. Unzip it and move `Term vlv.app` to `/Applications`.
3. Open it. The app is signed locally, not notarized by Apple, so macOS blocks the first launch: go to **System Settings > Privacy & Security** and click **Open Anyway**.

### Build it yourself

Also for Intel Macs. You need the Xcode Command Line Tools, Node.js 22 or later, and [Rust](https://rustup.rs).

```sh
git clone https://github.com/VlV-515/term-vlv.git
cd term-vlv
./scripts/package-app.sh
open "dist/Term vlv.app"
```

## Keyboard

| Action | Keys |
| --- | --- |
| Search everything | `⌘K` |
| New tab, close | `⌘T`, `⌘W` |
| Go to a tab | `⌘1` to `⌘9`, `⇧⌘[`, `⇧⌘]` |
| Move the tab | `⌥⌘↑`, `⌥⌘↓` |
| Split right, down | `⌘D`, `⇧⌘D` |
| Next and previous pane | `⌘]`, `⌘[` |
| Show or hide the tabs | `⌘B` |
| Files | `⇧⌘E` |
| Favorites, history, servers | `⇧⌘F`, `⇧⌘H`, `⇧⌘S` |
| Find in the terminal, clear it | `⌘F`, `⌥⌘K` |
| Text size | `⌘=`, `⌘-`, `⌘0` |
| Settings | `⌘,` |

## Privacy

- Passwords and keys are never read or stored. `ssh` of macOS does the login, with your `~/.ssh/config`.
- Commands that seem to have a password or a token do not reach the history. No filter is perfect: a space before a command always leaves it out.
- Everything is on your Mac, in `~/Library/Application Support/dev.vlv.termvlv`, readable only by your user.
- The app connects to two things only: the servers you open with `ssh`, and its own releases on GitHub, to look for [updates](#updates) and download the one you accept. That request has nothing about you, your commands or your servers, though GitHub sees your IP address, like any site. You can turn off the automatic search.

## Updates

On opening, and every 6 hours, the app asks GitHub for the last release. When there is a new one, a button appears at the top. Nothing is downloaded or installed until you choose **Update and restart** in **Settings > Updates**, and only versions signed by the author are accepted. If a command, an `ssh` session or a copy of files is running, it asks before restarting.

You can turn the search off there, and still use **Check now**. Version 1.0.0 does not have this: install the next one by hand. macOS then asks for the permissions of folders one last time, because that version has another signature.

## Known limits

- Notices of ended commands and the detection of servers need zsh, the shell of macOS. Other shells open and work without them.
- Knowing that a program waits is not always possible. It uses the terminal bell, notifications of the program, and common questions.
- If you jump from one server to another, the files are still those of the first.
- Opening the app again brings back tabs, folders and panes, not what was running.

## Development

Rust handles shells, SSH, files and data. Svelte draws the interface, and xterm.js the terminal.

- [Guide](docs/GUIDE.md): every feature, in detail
- [Architecture](docs/ARCHITECTURE.md): where each thing lives, and why
- [Testing and packaging](docs/TESTING.md), and [releases](docs/RELEASE.md)
- [How SSH is shared](docs/SSH.md) and [the plan of the first version](docs/PLAN.md), in Spanish

## License

[MIT](LICENSE). Icons by [Lucide](https://lucide.dev), colors by [Ayu](https://github.com/ayu-theme/ayu-colors).
