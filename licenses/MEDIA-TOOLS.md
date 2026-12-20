# FFmpeg and x264

upflow runs FFmpeg to encode media and FFprobe to read and check the files. The portable Windows release ships both as separate executables; the macOS app ships both inside `Upflow.app/Contents/MacOS`. They are built from FFmpeg 7.1.5 with x264 revision `b35605a`. The Windows build adds NVIDIA Video Codec headers `n12.1.14.0` and AMD AMF headers `v1.4.35`, and loads the installed graphics driver at runtime for NVENC and AMF. The macOS build links the system VideoToolbox and AudioToolbox frameworks.

These builds include GPL components, including libx264. The bundled executables are distributed under the GNU General Public License, version 2 or later. The included licenses explain the terms and the warranty disclaimer.

## What ships with the releases

- `licenses/` contains the license texts from FFmpeg, x264, and AMD AMF on Windows.
- `licenses/source/` contains the corresponding source archives and the build script. The NVIDIA and AMD header archives include their license notices.
- `licenses/media-build.txt` records the exact source revisions, toolchain versions, and build configuration.

To rebuild the tools on Windows, run [`scripts/build-media-tools.sh`](../scripts/build-media-tools.sh) from the source tree in MSYS2 UCRT64. On macOS, run [`scripts/build-media-tools-macos.sh`](../scripts/build-media-tools-macos.sh) with Homebrew `nasm` and `pkg-config`. If you choose a different FFmpeg build in settings, that build comes with its own license notices.

Upstream project information is available from [FFmpeg](https://ffmpeg.org/legal.html) and [VideoLAN](https://www.videolan.org/developers/x264.html).
