# Releases

GitHub Releases is the main source. SourceForge is a copy.

1. Set the version in `package.json` (`npm version X.Y.Z --no-git-tag-version`) and `src-tauri/Cargo.toml`, and in the badge of the README.
2. Write `.github/release-notes/vX.Y.Z.md`.
3. Run the checks in [TESTING.md](TESTING.md), then `./scripts/package-release.sh`. It leaves the zip and its checksum in `dist/`, for the processor of the Mac that builds it.
4. Sign the update for the apps already installed: `./scripts/package-update.sh`. It asks for the password of the [key](#key-for-updates), refuses an app without a certificate, and leaves the `.app.tar.gz` and `latest.json` in `dist/`. The app shows the notes up to `## Requirements`, `## Updating` or `## Install`.
5. Commit, then publish in GitHub:

   ```sh
   git tag -a vX.Y.Z -m "vX.Y.Z"
   git push origin master vX.Y.Z
   gh release create vX.Y.Z dist/Term-vlv-X.Y.Z-macos-arm64-unsigned.zip* \
     dist/Term-vlv-X.Y.Z-macos-arm64.app.tar.gz dist/latest.json \
     --title "Term vlv vX.Y.Z" --notes-file .github/release-notes/vX.Y.Z.md
   ```

   Installed apps read `latest.json` from the release marked as latest, so a release without it leaves them without updates. Drafts and prereleases are not offered.

6. In SourceForge, open **Files**, add the folder `vX.Y.Z`, and upload the same zip and checksum, with the release notes as `readme.md`. Mark the zip as the default download for macOS.

## Key for updates

Create it once, outside the repository, with a password:

```sh
mkdir -p ~/.tauri
npx tauri signer generate -w ~/.tauri/term-vlv.key
```

Copy the content of `~/.tauri/term-vlv.key.pub` to `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`. That half is public. While it is empty, the app does not look for updates.

**Keep a copy of `term-vlv.key` and its password outside this Mac, and never publish them.** Without them no installed app can be updated again, and anyone who has them can sign updates. The first version with a key is installed by hand; the next ones arrive on their own.

To use another file, set `TAURI_SIGNING_PRIVATE_KEY_PATH`.

## Signing

macOS ties the permissions of the app to its signature: Desktop, Documents, Downloads, full disk access. Without a certificate every build is another app and loses them, so create one once, only for this Mac:

```sh
./scripts/local-certificate.sh
```

`package-app.sh` uses it from then on, and every version keeps the permissions. The change from a build without it, such as 1.0.0, asks for them one last time. To check a build, compare this line with the one of the installed app. It must have the same `certificate leaf`:

```sh
codesign -d -r- "dist/Term vlv.app"
```

**Do not delete `Term vlv local` from Keychain Access.** A new certificate is another signature, and everyone would have to give the permissions again. Its key cannot be exported, so releases always come from this Mac. It lasts ten years.

macOS still warns the first time the app is opened. Avoiding that needs the paid Apple Developer Program. `CODESIGN_IDENTITY` goes before the local certificate:

```sh
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" ./scripts/package-release.sh
```

It must also be notarized with `xcrun notarytool` and stapled with `xcrun stapler`. The scripts do not do that yet.
