# Feature map: reference

How the alternative (Shottr 1.9.3, macOS) behaves, as observed. What 1.10 added is listed [below](#new-in-110-not-observed) from its release notes. Each feature has a folder with a `feature.md` and screenshots. Screenshots were taken on synthetic demo images. What Jexo builds from this lives in [the Jexo feature map](../feature-map.md).

## Core flow

```
hotkey / menu bar
      │
      ▼
capture overlay ──► (area | fullscreen | window | scrolling | OCR-only)
      │
      ▼
after-capture action:  show editor  |  show thumbnail  |  copy  |  save
      │
      ▼
editor: crop · annotate · redact · measure · pick color · backdrop
      │
      ▼
output: copy · save · save as · pin to screen · drag-and-drop · print · upload
```

Most sessions end with one keystroke: `Esc` copies the image and closes the editor.

## Features

| # | Feature | Summary |
|---|---------|---------|
| 01 | [Area capture](01-area-capture/feature.md) | Frozen-screen crosshair with live coordinates and size; repeat the last area |
| 02 | [Fullscreen and delayed capture](02-fullscreen-capture/feature.md) | Whole screen instantly or after 3 s |
| 03 | [Window capture](03-window-capture/feature.md) | Pick any window or grab the active one, with a background and shadow setting |
| 04 | [Scrolling capture](04-scrolling-capture/feature.md) | Auto-scroll a region and stitch it into one tall image |
| 05 | [Text and QR recognition](05-text-and-qr-recognition/feature.md) | OCR or QR decode from the screen or the editor, straight to the clipboard |
| 06 | [After-capture preview](06-after-capture-preview/feature.md) | Floating thumbnail with quick actions, or auto copy/save |
| 07 | [Editor](07-editor/feature.md) | Canvas, toolbar, menus, zoom, copy/save/print, open file or clipboard |
| 08 | [Crop and selection](08-crop-and-selection/feature.md) | Select, crop, autoadjust to content, imprint size, erase region |
| 09 | [Annotations](09-annotations/feature.md) | Arrow, text, rectangle, oval, line, freehand, highlighter, counter; canvas grows to fit them |
| 10 | [Blur and erase](10-blur-and-erase/feature.md) | Blur, blur text only, erase, erase text only |
| 11 | [Spotlight and magnifier](11-spotlight-and-magnifier/feature.md) | Dim everything except an area; zoom-in callout |
| 12 | [Ruler](12-ruler/feature.md) | Hold a key to measure between edges in px/pt |
| 13 | [Color picker](13-color-picker/feature.md) | Color under cursor, several copy formats, WCAG contrast |
| 14 | [Backdrop](14-backdrop/feature.md) | Solid, gradient, or image background with padding, shadow, and radius |
| 15 | [Compose and GIF](15-compose-and-gif/feature.md) | Add another capture or clipboard image to the canvas; two-frame GIF |
| 16 | [Floating pin](16-floating-pin/feature.md) | Keep a screenshot on top of all windows |
| 17 | [Menu bar and hotkeys](17-menu-bar-and-hotkeys/feature.md) | Menu bar menu, global shortcuts, URL-scheme automation |
| 18 | [Settings](18-settings/feature.md) | Every preference with its default |

## Also in Shottr, not covered by a folder

- **Cloud upload and share links.** Shottr Cloud plus S3-compatible storage (Amazon, Cloudflare, Backblaze). File → Upload Image (⌘E).
- **Licensing.** Paid tiers gate some features: custom colors, gradient backdrops, Add Capture. There is also a "Friends Club" gate for experimental features and a joke "Show Annoying Fellow" menu item.
- **Telemetry.** Anonymous usage metrics, on by default, opt-out in Advanced.
- **Updater.** It downloads and reinstalls the app itself.

## Seen in the binary, not explored

These come from the Shottr binary and nib files. The UI wasn't reached, so treat them as unverified:

- **Screenshot library.** A popover that lists the screenshots Shottr saved ("Pick a folder for your screenshots. Every time you save a screenshot with Shottr, it will appear here."). It searches by the text OCR found in each shot, has 4 layouts and a context menu per item. It is off by default ("Screenshot Library is disabled") and can only be turned on by URL (`settings/library/enable|disable|limit`, then `lib`, `lib/search`). It wasn't enabled here because it would index the screenshots on this machine.
- **Cursor in screenshots.** auto / include / exclude (`settings/capturecursor/*`).
- **Custom area grabber** (`settings/areacustomgrabber/`) and a manual scrolling-capture mode (`settings/scrolling/manual/*`).

## New in 1.10, not observed

From the 1.10 release notes, and where marked, from the binary and nib files. None of it was tried here, so treat it as unverified:

- **Advanced Area Capture.** Shottr's own grabber, in place of the system one: it freezes the screen, shows a magnifying lens (`L`), zooms the whole screen 10× while `Z` is held, slows the cursor while `⌘` is held, nudges the cursor with WASD or the arrow keys (the release email says by 1 pt, or 1 px with `Option`), and `Shift` forces a square. "The legacy mode is still available in Settings → General."
- **Restore previous screenshot.** "Recent captures stay available with editable annotations (menu bar icon menu → Restore Previous Pic / Go to Next Pic)." From the binary: the captures are kept as `history_*` files in the temp folder, there is a `historyCap` setting, and undoing past an image's first step asks "We got to the bottom of the undo queue for this image. Go to the previous one?"
- **Filename Template** with a template builder (Settings → Save). From the nib: a field of tokens with a Reset button and an example (`SCR-20261109-slca.jpeg`), over a grid of tokens to add: year (4 or 2 digits), month (number, short or full name), day of month, day of year, weekday (short or full), AM/PM, hour (24 h or 12 h), minute, second, quarter, week number, a timecode (`pwyz`), and the app name.
- **Image rotation.** Edit → Rotate Clockwise / Rotate Counterclockwise. "Annotations rotate along with the image and stay editable."
- **Global hotkey for loading an image from the clipboard** (Settings → Hotkeys).
- Annotations can extend the canvas up to 6,000 pt each way.
- Rasterize (Merge) Image has the shortcut `⇧⌘R`.
- Save As keeps a typed extension (`.jpg`, `.jpeg`, `.JPG`).
- `⌘Enter` turns a selected ruler annotation into a double-sided arrow.
- Fullscreen capture takes the screen under the mouse cursor.
- The editor window can be dragged by the logo in the toolbar, and `Ctrl`-drag on the canvas no longer starts a file drag.

## Platform facts

- Sandboxed, Developer ID signed, macOS 12 or later, English-only UI.
- Area, window, scrolling, and repeat captures run the system `screencapture` tool, allowed by a sandbox exception. Fullscreen uses ScreenCaptureKit on macOS 14+ (from the binary).
- OCR and scroll stitching use Apple Vision.
