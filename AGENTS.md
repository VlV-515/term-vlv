# Term vlv Agent Guide

- Always use the local `caveman` skill in `ultra` mode for this project.

A terminal for macOS with vertical tabs, favorites, history and files over SSH. Tauri 2, Rust, Svelte 5 and xterm.js. Part of the `vlv` family: same Ayu colors, same calm.

## Start here

- `docs/ARCHITECTURE.md`: where each thing lives, and why.
- `docs/GUIDE.md`: what every feature does. Update it when one changes.
- `docs/TESTING.md`: run, check and package.
- `docs/SSH.md`: read it before touching `connection.rs` or `shell/.zshenv`.
- `docs/PLAN.md`: scope of the first version, and what is left out on purpose.
- `docs/RELEASE.md`: how to publish a version.

## Rules

- Personal and standalone: no company, ERP or workplace references, and no personal paths.
- Never use the real servers, `~/.ssh`, history or saved data in tests or pictures. Use `TERM_VLV_DATA_DIR`, `npm run dev` or `npm run test:app`.
- Never read, log or store passwords, passphrases or keys. `ssh` asks for them in the terminal.
- What a terminal prints is not trusted: never run it, and open only `http` and `https`.
- Quote every path or name that goes into a command, with `quote()` in `lib/workspace.ts`.
- Rust owns data and processes. Components call `app`, `files` or `api`, never `invoke`.
- Every text goes in `lib/i18n.svelte.ts` in both languages. The menu has its own in `menu.rs`.
- A new shortcut goes in `lib/shortcuts.ts` and in `menu.rs`. A test compares them.
- Colors come only from the tokens in `app.css`, and work in dark and light.
- Confirm what cannot be undone.
- Changes to saved data must still open what earlier versions wrote.

## Before a commit

```sh
npm run check && npm test
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Also run `npm run test:app` if terminals, SSH, files or saved data change, and `./scripts/package-app.sh` if startup or packaging do. Commit in focused steps. Do not push unless asked.
