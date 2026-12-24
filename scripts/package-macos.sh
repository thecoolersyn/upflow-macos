#!/usr/bin/env bash
set -euo pipefail

if [[ "$(uname -s)" != Darwin ]]; then
  echo 'Run this on macOS.' >&2
  exit 1
fi

repository_root="$(cd "$(dirname "$0")/.." && pwd)"
media_tools="$repository_root/media-tools"
output_directory="$repository_root/release"
architecture="$(uname -m)"
case "$architecture" in
  arm64) target="aarch64-apple-darwin" ;;
  x86_64) target="x86_64-apple-darwin" ;;
  *) target="$architecture-apple-darwin" ;;
esac

if [[ ! -x "$media_tools/bin/ffmpeg" || ! -x "$media_tools/bin/ffprobe" ]]; then
  echo 'Missing media tools. Run scripts/build-media-tools-macos.sh first.' >&2
  exit 1
fi

cd "$repository_root"
if ! npm ci; then
  echo 'npm ci failed, falling back to npm install.' >&2
  npm install
fi
cargo test --locked -p upflow-engine
npm run tauri -- build --bundles app --ci -- --locked

built_application=$(find "$repository_root/target/release/bundle" -maxdepth 2 -iname 'upflow.app' -print -quit)
if [[ -z "$built_application" ]]; then
  echo 'Could not find the built app bundle.' >&2
  exit 1
fi
application="$(dirname "$built_application")/Upflow.app"
if [[ "$built_application" != "$application" ]]; then
  staged_bundle="$(dirname "$built_application")/.upflow-bundle"
  rm -rf "$staged_bundle"
  mv "$built_application" "$staged_bundle"
  rm -rf "$application"
  mv "$staged_bundle" "$application"
fi

executable_directory="$application/Contents/MacOS"
resources_directory="$application/Contents/Resources"
mkdir -p "$resources_directory/licenses"
cp "$media_tools/bin/ffmpeg" "$media_tools/bin/ffprobe" "$executable_directory/"
chmod +x "$executable_directory/ffmpeg" "$executable_directory/ffprobe"
cp -R "$media_tools/licenses/." "$resources_directory/licenses/"
if [[ -d "$media_tools/source" ]]; then
  mkdir -p "$resources_directory/licenses/source"
  cp -R "$media_tools/source/." "$resources_directory/licenses/source/"
fi
cp "$repository_root/licenses/MEDIA-TOOLS.md" "$resources_directory/licenses/" 2>/dev/null || true
cp "$repository_root/LICENSE" "$repository_root/README.md" "$resources_directory/" 2>/dev/null || true
node scripts/dependency-notices.mjs "$resources_directory/licenses/dependency-notices.txt" "$target"

codesign --force --sign - "$executable_directory/ffmpeg" "$executable_directory/ffprobe"
codesign --force --deep --sign - "$application"
codesign --verify --deep --strict "$application"

version=$(node -p "require('./package.json').version")
output_directory_path=$(mkdir -p "$output_directory" && cd "$output_directory" && pwd)
archive_path="$output_directory_path/Upflow-$version-macos-$architecture.zip"
rm -f "$archive_path"
(cd "$(dirname "$application")" && zip -qr -X "$archive_path" "$(basename "$application")")

dmg_path="$output_directory_path/Upflow-$version-macos-$architecture.dmg"
rm -f "$dmg_path"
dmg_root=$(mktemp -d)
ditto "$application" "$dmg_root/Upflow.app"
ln -s /Applications "$dmg_root/Applications"
hdiutil create -volname "Upflow" -srcfolder "$dmg_root" -ov -format UDZO "$dmg_path"
rm -rf "$dmg_root"
printf '%s\n%s\n' "$archive_path" "$dmg_path"
