<h1 align="center">
  <img src="shell/icons/icon.png" width="36" align="absmiddle" alt=""> upflow
</h1>

<p align="center">
  <a href="https://github.com/thecoolersyn/upflow-macos/releases/latest"><strong>Download for macOS, Windows &amp; Linux</strong></a>
  &nbsp; · &nbsp; <a href="https://upflow.manere.dev/">Website</a>
  &nbsp; · &nbsp; <a href="docs/PATCHING.md">How the patch works</a>
</p>

<p align="center">
  <img src="docs/images/social-preview.png" width="760" alt="The upflow queue during a conversion">
</p>

<p align="center">macOS port of <a href="https://github.com/Manered/upflow">Manere's upflow</a>, with the original git history preserved.</p>

upflow prepares clips for TikTok without changing the resolution or frame rate. Drop in `montage.mp4`, hit **Convert**, and you'll find `montage_upflow.mp4` next to the original.

## Download

- On **macOS**, download the [DMG](https://github.com/thecoolersyn/upflow-macos/releases/latest), open it and drag `Upflow.app` to Applications.
- On **Windows**, extract the [portable ZIP](https://github.com/Manered/upflow/releases/latest) and open `Upflow.exe`.
- On **Linux**, make the [AppImage](https://github.com/Manered/upflow/releases/latest) executable and run it. There's also a [portable archive](docs/LINUX.md#portable-archive).
- On **NixOS** with flakes enabled, run `nix run github:Manered/upflow` for the prebuilt app.

## Features

- Each clip gets a recommended bitrate. Click the **Mbps** value to set your own.
- You can switch GPU encoding and decoding on or off separately. The CPU takes over when needed.
- On macOS, Apple VideoToolbox does hardware encoding and decoding in one pass, with zero-copy hardware frames for 8-bit sources. A reserved MP4 index keeps the media data from being rewritten during faststart or the audio patch.
- upflow copies 48 kHz stereo AAC-LC audio without re-encoding and converts other audio to match.
- Reopen upflow and your unfinished clips are still queued with the bitrates you picked.

## How it works

The workaround for TikTok's video compression is in the audio. After encoding the video as H.264, upflow [replaces the last four audio packets](docs/PATCHING.md) with about 85 ms of silence.

Clips without audio still export, but there's nothing to patch. TikTok can still re-encode a patched upload.

## Credits

The original upflow project by Manere lives at [github.com/Manered/upflow](https://github.com/Manered/upflow). This macOS port keeps that repository's history and builds on it.

Thanks to [@scaredcat719](https://github.com/scaredcat719) for testing upflow on NixOS and catching a bug with full-range recordings.

---

[macOS setup](docs/BUILDING.md#macos) · [Linux and NixOS setup](docs/LINUX.md) · [GPU support](docs/BUILDING.md#gpu-support) · [Building from source](docs/BUILDING.md) · [GPL-3.0](LICENSE)
