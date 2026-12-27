# Releases

GitHub Releases is the main source. SourceForge is a copy.

1. Set the version in `package.json` (`npm version X.Y.Z --no-git-tag-version`) and `src-tauri/Cargo.toml`, and in the badge of the README.
2. Write `.github/release-notes/vX.Y.Z.md`.
3. Run the checks in [TESTING.md](TESTING.md), then `./scripts/package-release.sh`. It leaves the zip and its checksum in `dist/`, for the processor of the Mac that builds it.
4. Commit, then publish in GitHub:

   ```sh
   git tag -a vX.Y.Z -m "vX.Y.Z"
   git push origin master vX.Y.Z
   gh release create vX.Y.Z dist/Term-vlv-X.Y.Z-macos-arm64-unsigned.zip* \
     --title "Term vlv vX.Y.Z" --notes-file .github/release-notes/vX.Y.Z.md
   ```

5. In SourceForge, open **Files**, add the folder `vX.Y.Z`, and upload the same zip and checksum, with the release notes as `readme.md`. Mark the zip as the default download for macOS.

## Signing

Without configuration the app is signed locally, and macOS warns the first time. With a Developer ID certificate:

```sh
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" ./scripts/package-release.sh
```

It must also be notarized with `xcrun notarytool` and stapled with `xcrun stapler`. The scripts do not do that yet.
