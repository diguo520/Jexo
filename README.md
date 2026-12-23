<p align="center">
  <img src="src/icon.png" width="128" height="128" alt="">
</p>

<h1 align="center">Jexo</h1>

<p align="center">
  An open-source screenshot tool for macOS, Windows, and Linux, written in Rust and drawn on the GPU.
</p>

<p align="center">
  <a href="https://github.com/diguo520/Jexo/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/diguo520/Jexo?label=release&color=7b68a6"></a>
  <img alt="macOS 15.2+ on Apple Silicon" src="https://img.shields.io/badge/macOS-15.2%2B%20on%20Apple%20Silicon-555">
  <img alt="Windows 10 and 11, x64" src="https://img.shields.io/badge/Windows-10%20and%2011%2C%20x64-555">
  <img alt="Linux, Ubuntu 22.04+, x64" src="https://img.shields.io/badge/Linux-Ubuntu%2022.04%2B%2C%20x64-555">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/diguo520/Jexo?color=555"></a>
</p>

<p align="center">
  <a href="https://github.com/diguo520/Jexo/releases"><b>Download</b></a>
  ·
  <a href="docs/user/README.md">User guide</a>
  ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<br>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/editor-dark.png">
    <img src="docs/assets/editor.png" width="800" alt="The Jexo editor: a toolbar over a screenshot with an orange arrow, a blurred redaction, and a numbered counter">
  </picture>
</p>

Jexo captures an area, a window, or a page that scrolls, and a toolbar with arrows, text, blur, counters, and measurements appears right under the selection — mark it up and copy it without opening a separate editor. It also translates the selected region in place and records it with system and microphone audio. Press Ctrl+Shift+2 (⇧⌘2 on macOS), drag, then press Esc, and the image is on the clipboard.

> [!NOTE]
> Please [open an issue](https://github.com/diguo520/Jexo/issues) when something breaks.

## Credits

Jexo is an independent, open-source fork; its capture and editing ideas trace back to [Shottr](https://shottr.cc/) and the Shotori project. Shottr remains the more polished Mac-specific tool — [buy a license](https://shottr.cc/) if that is what you want.

## Install

### macOS

1. Download `Jexo.dmg` from the [releases page](https://github.com/diguo520/Jexo/releases).
2. Open it and drag Jexo to Applications.
3. Open it. The welcome window asks for Screen Recording, then lets you pick the capture shortcuts and the appearance.

Jexo then lives in the menu bar. Scrolling capture asks for Accessibility the first time you use it.

Jexo needs macOS 15.2 or later on Apple Silicon.

### Windows

1. Download `Jexo-Setup.exe` from the [releases page](https://github.com/diguo520/Jexo/releases).
2. Run it. Jexo isn't code-signed yet, so SmartScreen may stop it the first time: choose More info, then Run anyway. It installs for your account, without an administrator prompt.

Jexo then lives in the tray. It needs Windows 10 or 11 on x64. For a portable copy, unzip `Jexo-windows-x64.zip` into any folder you can write to and run `Jexo.exe`.

### Linux

Linux support is new and hasn't been tried on every desktop yet.

1. Download `Jexo-linux-x64.tar.gz` from the [releases page](https://github.com/diguo520/Jexo/releases).
2. Extract it into a folder you own, such as your home folder, and run `Jexo/jexo`.

Jexo then lives in the tray, and in your app menu. It needs x64 and Ubuntu 22.04 or a distribution as recent. On Wayland, the default on Ubuntu, captures go through the desktop's own screenshot picker, and some features aren't available: the [user guide](docs/user/README.md#on-linux) has the details, and how to set up hotkeys on desktops that don't let apps bind them. Text recognition needs `tesseract-ocr`.

When a new release is out, a red dot appears on Jexo's menu bar or tray icon, and its menu installs the update.

## Shortcuts

| Action | macOS | Windows and Linux |
| --- | --- | --- |
| Capture Area | ⇧⌘2 | Ctrl+Shift+2 |
| Capture Screen | ⇧⌘1 | Ctrl+Shift+1 |
| Recognize Text or QR | ⌃⌥⌘O | Ctrl+Shift+3 |

On macOS, the welcome window and Settings → Hotkeys can move Capture Screen and Capture Area to ⇧⌘3 and ⇧⌘4, and Jexo turns those two off in macOS. On Windows, they can take PrtScn from Snipping Tool instead. On Linux, Print Screen stays with the desktop. Settings → Hotkeys gives every other action a shortcut too.

## What it does

- **Capture.** An area, a window, a delayed shot, or a scrolling page. Dragging an area detects the window under the cursor on its own. The selection can freeze the screen, and window captures can sit on your wallpaper or on transparency.
- **Edit.** Arrows, text, shapes, pen, highlighter, counters, blur, spotlight, and magnifier. Crop to the pixel, trim to the content, and add a backdrop.
- **Measure.** Hold `1` or `2` to measure the distance between edges. Tab copies the color under the cursor.
- **Translate.** Translate the selected region in place, drawn over the original in the source layout. Works with DeepL or any OpenAI-compatible vision endpoint; add your key in Settings.
- **Record.** Record the selection with system sound and microphone mixed together. Set the format, resolution, duration, and audio devices in Settings. Recording needs `ffmpeg` on the `PATH`.
- **Recognize.** Copy the text or QR code from any area. Recognition runs on your computer.
- **Pin.** Float a screenshot above every window. A pin can be see-through and click-through.
- **Automate.** `jexo --capture area --then copy,save` runs a capture from a script, Shortcuts, or a launcher.

The [user guide](docs/user/README.md) covers every hotkey and setting.

## Privacy

Jexo has no account, no telemetry, and no cloud of its own. It talks to GitHub only to check for updates, and sends an image to a translation provider only when you use Translate with a key you configured. Everything else — capture, editing, recognition — runs on your computer.

## Build from source

You need a recent stable Rust, plus Xcode on macOS, the Visual Studio C++ build tools on Windows, or on Linux a C toolchain and the headers `scripts/release-linux.sh` installs.

```sh
cargo build --release
./target/release/jexo
```

A bare binary is enough for development. It runs as Jexo Dev, with its own settings and menu bar or tray icon, beside an installed Jexo. `scripts/release.sh` builds the signed and notarized Mac app, `scripts/release-windows.ps1` the Windows zip, and `scripts/release-linux.sh` the Linux tarball, as [docs/operations/release.md](docs/operations/release.md) describes.

## Contributing

[docs/feature-map.md](docs/feature-map.md) lists what Jexo builds and in what order.

## License

[MIT](LICENSE)
