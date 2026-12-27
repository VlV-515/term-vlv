---
name: term-vlv
description: How to add or change a feature of Term vlv (terminal, tabs, files over SSH, bookmarks, history) and prove that it works in the real app. Use it for any change in src/ or src-tauri/.
---

# Change Term vlv

1. Find the owner of the feature in `docs/ARCHITECTURE.md`. Read that file and its tests.
2. Put logic without a screen in a pure module (`workspace.ts`, `library.ts`, `file-list.ts`, `paste.ts`) with a test next to it.
3. If Rust has to do something new:
   - write it in its module, with a test that uses `testing.rs` (`Pane` is a real shell, `Server` a real local `sshd`);
   - add a thin command in `commands.rs`, and register it in `lib.rs`;
   - add it to `Api` and `native` in `api.ts`, and give `demo.ts` an answer.
4. Add texts in both languages. If it has a shortcut, add it to `shortcuts.ts` and `menu.rs`.
5. Look at it with `npm run dev`: dark and light, English and Spanish, 1280 and 560 pixels wide.
6. If it needs a real shell or server, add a check to `tests/app.js` and run `npm run test:app`.
7. Update `docs/GUIDE.md`, then run the checks in `AGENTS.md`.

## Traps

- macOS stops drawing a covered window. In `tests/app.js` read a terminal with `terminals.text()`, not from the page.
- `ssh` finds `~/.ssh` from the user account, not from `HOME`. Tests need `-F`.
- A pane is reachable by plain `Map`s that Svelte does not watch. State that the screen shows must be `$state`.
- The Edit menu sends `copy` and `paste` events, not keys. Handle both.
- Socket paths have a limit of 104 bytes, so they live in `/tmp`.
