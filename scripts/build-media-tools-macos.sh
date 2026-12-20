#!/usr/bin/env bash
# build static FFmpeg and x264 for macOS, the source archives are the build inputs
set -euo pipefail

if [[ "$(uname -s)" != Darwin ]]; then
  echo 'Run this on macOS.' >&2
  exit 1
fi

repository_root="$(cd "$(dirname "$0")/.." && pwd)"
output_directory="$repository_root/media-tools"
work_directory="$(mktemp -d)"
trap 'rm -rf "$work_directory"' EXIT

stage_directory="$work_directory/stage"
install_prefix="$work_directory/prefix"
jobs="${UPFLOW_BUILD_JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || echo 4)}"
ffmpeg_tag=n7.1.5
ffmpeg_tag_object=eefb3654c445a9004712036be4ffb01a68b2c3e1
x264_commit=b35605ace3ddf7c1a5d67a2eb553f034aef41d55
architecture="$(uname -m)"
deployment_target="12.0"

for tool in git make clang pkg-config tar gzip nasm; do
  if ! command -v "$tool" >/dev/null; then
    echo "Missing $tool. Install it with Homebrew: brew install $tool" >&2
    exit 1
  fi
done

mkdir -p \
  "$stage_directory/bin" \
  "$stage_directory/licenses" \
  "$stage_directory/source" \
  "$work_directory/ffmpeg" \
  "$work_directory/x264"

git init -q "$work_directory/ffmpeg-git"
git -C "$work_directory/ffmpeg-git" fetch \
  --depth=1 \
  https://github.com/FFmpeg/FFmpeg.git \
  "refs/tags/$ffmpeg_tag"
[[ "$(git -C "$work_directory/ffmpeg-git" rev-parse FETCH_HEAD)" == "$ffmpeg_tag_object" ]]
git -C "$work_directory/ffmpeg-git" archive --format=tar "FETCH_HEAD^{commit}" \
  | gzip -n > "$stage_directory/source/ffmpeg-$ffmpeg_tag.tar.gz"
tar -xzf "$stage_directory/source/ffmpeg-$ffmpeg_tag.tar.gz" -C "$work_directory/ffmpeg"

git init -q "$work_directory/x264-git"
x264_url=https://code.videolan.org/videolan/x264.git
if ! git -C "$work_directory/x264-git" fetch --depth=1 "$x264_url" "$x264_commit"; then
  git -C "$work_directory/x264-git" fetch --no-tags "$x264_url" refs/heads/stable
fi
git -C "$work_directory/x264-git" archive --format=tar "$x264_commit" \
  | gzip -n > "$stage_directory/source/x264-$x264_commit.tar.gz"
tar -xzf "$stage_directory/source/x264-$x264_commit.tar.gz" -C "$work_directory/x264"

(
  cd "$work_directory/x264"
  ./configure \
    --prefix="$install_prefix" \
    --enable-static \
    --disable-cli \
    --extra-cflags="-arch $architecture -mmacosx-version-min=$deployment_target" \
    --extra-ldflags="-arch $architecture -mmacosx-version-min=$deployment_target"
  make -j"$jobs"
  make install
)

(
  cd "$work_directory/ffmpeg"
  export PKG_CONFIG_PATH="$install_prefix/lib/pkgconfig"
  ./configure \
    --prefix="$install_prefix" \
    --arch="$architecture" \
    --cc=clang \
    --enable-gpl \
    --enable-libx264 \
    --enable-videotoolbox \
    --enable-audiotoolbox \
    --disable-autodetect \
    --disable-network \
    --disable-shared \
    --enable-static \
    --disable-doc \
    --disable-debug \
    --disable-ffplay \
    --pkg-config-flags=--static \
    --extra-cflags="-I$install_prefix/include -arch $architecture -mmacosx-version-min=$deployment_target" \
    --extra-ldflags="-L$install_prefix/lib -arch $architecture -mmacosx-version-min=$deployment_target"
  make -j"$jobs" ffmpeg ffprobe
  cp ffmpeg ffprobe "$stage_directory/bin/"
)

cp "$work_directory/ffmpeg"/COPYING.* "$stage_directory/licenses/"
cp "$work_directory/x264/COPYING" "$stage_directory/licenses/x264-GPL-2.0.txt"
cp "$repository_root/scripts/build-media-tools-macos.sh" "$stage_directory/source/"
{
  printf 'FFmpeg tag: %s (%s)\nx264 commit: %s\n\n' \
    "$ffmpeg_tag" "$ffmpeg_tag_object" "$x264_commit"
  clang --version
  nasm -v
  "$stage_directory/bin/ffmpeg" -version
  "$stage_directory/bin/ffprobe" -version
} > "$stage_directory/licenses/media-build.txt"

encoders="$("$stage_directory/bin/ffmpeg" -hide_banner -encoders)"
awk '$2 == "h264_videotoolbox" { vt = 1 } $2 == "libx264" { x264 = 1 } END { exit !(vt && x264) }' <<< "$encoders"
"$stage_directory/bin/ffmpeg" -hide_banner -hwaccels | awk '/^videotoolbox[[:space:]]*$/ { found = 1 } END { exit !found }'
"$stage_directory/bin/ffmpeg" -v error -f lavfi -i 'testsrc2=s=64x64:r=25:d=1' \
  -c:v libx264 -f mp4 "$work_directory/check.mp4"
[[ "$("$stage_directory/bin/ffprobe" -v error -select_streams v:0 -show_entries stream=codec_name -of csv=p=0 "$work_directory/check.mp4" | tr -d '\r')" == h264 ]]
"$stage_directory/bin/ffmpeg" -hide_banner -v error -f lavfi -i 'testsrc2=s=64x64:r=25:d=1' \
  -frames:v 1 -c:v h264_videotoolbox -allow_sw 1 -f null - >/dev/null 2>&1 \
  || echo "Hardware VideoToolbox encoding was not available on this build machine; the binary still includes it."

mkdir -p "$output_directory"
rm -rf "$output_directory/bin" "$output_directory/licenses" "$output_directory/source"
cp -R \
  "$stage_directory/bin" \
  "$stage_directory/licenses" \
  "$stage_directory/source" \
  "$output_directory/"
printf 'macOS media tools created at %s\n' "$output_directory"
