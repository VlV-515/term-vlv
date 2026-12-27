#!/usr/bin/env bash
# Packages the app as a zip with its checksum, ready for a release. Publishes nothing.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(node -p "require('$ROOT_DIR/package.json').version")"
ARCHIVE_NAME="Term-vlv-$VERSION-macos-$(uname -m)-unsigned.zip"

if [[ ! -f "$ROOT_DIR/.github/release-notes/v$VERSION.md" ]]; then
  echo "Write .github/release-notes/v$VERSION.md first" >&2
  exit 1
fi
"$ROOT_DIR/scripts/package-app.sh"

cd "$ROOT_DIR/dist"
BUILT_VERSION="$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "Term vlv.app/Contents/Info.plist")"
if [[ "$BUILT_VERSION" != "$VERSION" ]]; then
  echo "The app says $BUILT_VERSION and package.json $VERSION" >&2
  exit 1
fi
rm -f "$ARCHIVE_NAME" "$ARCHIVE_NAME.sha256"
ditto -c -k --norsrc --noextattr --keepParent "Term vlv.app" "$ARCHIVE_NAME"
shasum -a 256 "$ARCHIVE_NAME" > "$ARCHIVE_NAME.sha256"
echo "Created $ROOT_DIR/dist/$ARCHIVE_NAME"
