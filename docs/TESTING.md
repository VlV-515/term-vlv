# Testing and packaging

```sh
npm ci
npm run dev        # the interface in a browser, with sample data
npm run app        # the real app, in development
```

In the browser, `?update` pretends that there is a new version, and `?update=fail` that its download fails.

## Checks

```sh
npm run check
npm test
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm run test:app
```

- `npm test`: tabs, panes, favorites, groups, paste, files, texts in both languages, and that the menu has the same shortcuts as the interface.
- `cargo test`: real shells, and an `sshd` that only listens in `127.0.0.1` with a temporary key. It never reads `~/.ssh`.
- `npm run test:app`: opens the real window with a temporary home, drives it through [`tests/app.js`](../tests/app.js), and closes it. It takes less than a minute.

The last one uses two things that only debug builds have: `TERM_VLV_SCRIPT` runs a file in the window, and `window.termVlv` has the state.

## By hand

Nothing of this is covered by the tests:

- The windows of macOS to save and open a backup.
- Clicking a notification, and the number in the Dock.
- A real drop from Finder. The test only sends its event.
- With the window covered, macOS does not draw it: the test then skips the keyboard and says so.
- Installing an update. Only a packaged app with a key looks for them.
- A server with a second factor, `ProxyJump` or a slow network.

## Package

```sh
./scripts/package-app.sh
open "dist/Term vlv.app"
```

It is signed with the certificate of `./scripts/local-certificate.sh`, if this Mac has it. See [RELEASE.md](RELEASE.md#signing). `./scripts/generate-icons.sh` creates the icons again from `src-tauri/icons/icon.svg`.
