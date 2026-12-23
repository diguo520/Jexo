# Jexo feature map

Jexo is a lightweight, open-source screenshot tool for macOS, Windows, and Linux. This page says what Jexo builds, in what order, and what each feature must do. How the alternative does it, with screenshots, is in [the reference](feature-reference/feature-map-reference.md).

## Product in one paragraph

Press a hotkey, grab part of the screen, and land in a fast editor. Annotate, redact, measure, or recognize text there, then copy, save, pin, or drag the image out. Everything runs locally: no account, no cloud, no telemetry. Most screenshots end within seconds with one keystroke, so the speed of the capture-to-clipboard loop beats feature count.

## Features

**P0** is needed for a usable first release, **P1** is expected by people coming from the alternative, **P2** is nice to have.

| # | Feature | Priority | Reference |
|---|---------|----------|-----------|
| 01 | Area capture | P0 | [01](feature-reference/01-area-capture/feature.md) |
| 02 | Fullscreen and delayed capture | P0 | [02](feature-reference/02-fullscreen-capture/feature.md) |
| 03 | Window capture | P1 | [03](feature-reference/03-window-capture/feature.md) |
| 04 | Scrolling capture | P1 | [04](feature-reference/04-scrolling-capture/feature.md) |
| 05 | Text and QR recognition | P1 | [05](feature-reference/05-text-and-qr-recognition/feature.md) |
| 06 | After-capture preview | P1 | [06](feature-reference/06-after-capture-preview/feature.md) |
| 07 | Editor | P0 | [07](feature-reference/07-editor/feature.md) |
| 08 | Crop and selection | P0 | [08](feature-reference/08-crop-and-selection/feature.md) |
| 09 | Annotations and canvas growth | P0 | [09](feature-reference/09-annotations/feature.md) |
| 10 | Blur and erase | P0 | [10](feature-reference/10-blur-and-erase/feature.md) |
| 11 | Spotlight and magnifier | P1 | [11](feature-reference/11-spotlight-and-magnifier/feature.md) |
| 12 | Ruler | P1 | [12](feature-reference/12-ruler/feature.md) |
| 13 | Color picker | P1 | [13](feature-reference/13-color-picker/feature.md) |
| 14 | Backdrop | P1 | [14](feature-reference/14-backdrop/feature.md) |
| 15 | Compose and GIF | P2 | [15](feature-reference/15-compose-and-gif/feature.md) |
| 16 | Floating pin | P1 | [16](feature-reference/16-floating-pin/feature.md) |
| 17 | Tray and hotkeys | P0 | [17](feature-reference/17-menu-bar-and-hotkeys/feature.md) |
| 18 | Settings | P0 (subset) | [18](feature-reference/18-settings/feature.md) |

## Release slices

1. **MVP:** 01, 02, 07, 08, 09, 10, 17, 18 (the subset P0 features need). Capture, annotate, redact, copy, save.
2. **Parity:** 03, 04, 05, 06, 11, 12, 13, 14, 16.
3. **Extras:** 15, the automation API, and a screenshot library.

## Out of scope

- Cloud upload and share links.
- Licensing, paid tiers, and feature gates. Everything the alternative locks behind a license (custom colors, gradient backdrops, Add Capture) is free in Jexo.
- Telemetry. Jexo collects nothing.
- A splash window.

## Requirements per feature

### 01 Area capture
- Settings → Capture → Selection picks how Capture Area selects. macOS, the default, runs the system grabber, `screencapture -i`, as the alternative does, so the crosshair, coordinates, and keys are the system's. Jexo runs Jexo's own overlay, and options that only it can offer live under that choice, such as Freeze the screen, which selects on a still of every display taken at the hotkey so menus and hover states stay put. Text, scrolling, window, and Add Capture selections always use Jexo's overlay, and freeze only when Jexo is chosen.
- Jexo's overlay copies the system grabber: the system's own crosshair, or its camera when picking a window, read from the OS, with the numbers drawn into the cursor the way the system draws them. Windows has no screenshot cursor, so there the crosshair is GPUI's and the numbers go in a label beside the pointer.
- Show coordinates before dragging and width × height while dragging, in the editor's unit.
- `Esc` cancels, releasing the mouse confirms. Decide what a click without a drag does (the alternative ignores it).
- Repeat area remembers the last rectangle per display layout. The system grabber doesn't report its rectangle, so only selections in Jexo's overlay count.
- On macOS Jexo's overlay behaves like the system grabber: `Space` while dragging moves it, `Shift` locks an axis, `Option` grows it from its center, and `Space` before dragging toggles window picking. Windows gets its own conventions later.
- In Jexo's overlay, arrow keys move the pointer by a point, or by a pixel with `Option`, before or during a drag, for an exact edge.
- Holding `Z` in Jexo's overlay magnifies the screen 10× around the pointer, as the alternative's own grabber does since 1.10, and the pointer then aims at pixel edges. A zoom needs a still, so on a live screen `Z` freezes that display for the rest of the selection. Left out from the alternative's grabber: its lens, `⌘` to slow the pointer and the WASD keys, which the zoom and the arrow keys cover, and `Shift` for a square, which here locks an axis as in the system grabber.
- On Wayland no app can read the screen or place a window over it, so Area, Text, Window, and Add Capture open the desktop's own screenshot picker through the Screenshot portal, and Jexo takes the image it returns. Freeze the screen and Repeat Area need Jexo's overlay and are hidden there.
- Idea: snap to window or UI edges.

### 02 Fullscreen and delayed capture
- Fullscreen captures the display under the cursor. Settings → Capture → All displays in one image lays every display out as arranged, at the sharpest display's scale, with transparent gaps. On X11 that is the RandR monitor under the pointer, or the whole X screen. On Wayland the portal returns the whole desktop, since an app can't learn where the pointer is.
- Delay is configurable (3 s default), with a countdown that stays out of the shot. The delay can also start an area capture.

### 03 Window capture
- Picker overlay with hover highlight. Click captures, `Esc` cancels, `Tab` cycles through windows under the cursor.
- Capture a window even when it is partly covered.
- Background modes: wallpaper, transparent, solid color, trim shadow. Transparent output saves as PNG, never JPEG.
- Windows has DWM shadows and, on Windows 11, rounded corners. Define what transparent and trim mean there. Minimized windows can't be captured.
- On X11 a covered window captures whole when a compositing manager keeps its pixels (Composite), else the screen under it is cropped. GTK's client-side shadow is trimmed by `_GTK_FRAME_EXTENTS`. Wallpaper comes from the root's `_XROOTPMAP_ID`, which GNOME doesn't set, so there it falls back to no background. Active Window and Jexo's window picker don't exist on Wayland; the portal's picker stands in for Capture Window.

### 04 Scrolling capture
- Auto-scroll down or up. Stop on `Esc`, when nothing moves, or at max height. Keep what was captured so far.
- Manual mode as the fallback for apps that ignore synthetic scrolling: Settings → Scroll by hand. The user scrolls and Jexo stitches, so it needs no Accessibility. When frames stop overlapping, the HUD asks to scroll back and stitching resumes from the last good frame.
- Stitch by finding the overlap between frames. Ignore sticky headers and footers. Don't assume a fixed scroll step: smooth scrolling and inertia make it vary. Up to three solid bands of rows may differ between frames, so a link lit up under the pointer or a header that sticks on the first scroll doesn't end the capture.
- Show progress. A tall result must not freeze the editor.
- Say why it stopped when it is not obvious: max height reached, nothing scrolled (with the Reverse scroll direction hint), or frames that stopped overlapping. With auto-save on, that message takes the place of "Saved". Each step waits until the frame settles, and a page counts as ended only after about a second without movement, since slow pages react late. A Speed slider sets how far each step scrolls, from 20% to 60% of the area, so frames always overlap.
- macOS needs Accessibility. On Windows, wheel events go to the window under the cursor, and elevated windows ignore input from non-elevated apps, so only Scroll by hand works on them.
- On X11 XTest sends wheel clicks, one per 100 points of the step, since X has no pixel scrolling. Wayland lets no app read frames or send input, so scrolling capture is hidden there.

### 05 Text and QR recognition
- On-device only. macOS: Vision. Windows: `Windows.Media.Ocr` depends on installed language packs, and QR decoding needs a separate library. Linux: the `tesseract` command, fed the image enlarged on stdin, in the languages installed for it; Jexo doesn't link Tesseract, and says to install `tesseract-ocr` when it is missing.
- Barcodes decode first. If one is found, copy its payload, and offer Open for a URL.
- Notification with a preview of the text and actions: remove line breaks, copy again, open.
- Language setting with an automatic option and several languages at once. On macOS the list is whatever Vision on that Mac supports, named in Jexo's language, so it grows with the OS.
- In-editor OCR doesn't close the editor, or that is a setting.

### 06 After-capture preview
- Show / copy / save after capture can be combined. The choice between editor and thumbnail is a setting.
- The thumbnail stays on top, drags out as a file, has quick actions, and hides after N seconds or on close. Several can stack.
- `Esc` in the editor copies and closes (on by default). `⌘C` in the editor and in the thumbnail also copies and closes; `⇧⌘C` copies and keeps the editor open.
- The editor-or-thumbnail choice applies to every capture, not only area captures.
- Copying shows nothing, as in the alternative. Saving shows "Saved to …" with a click to reveal the file; General → Confirm saving turns it off. Errors always show. No system notifications, except on Wayland, where Jexo can't place its toast window: toasts go to the desktop's notifications, with the toast's action as the notification's, and countdowns show none.
- Wayland can't keep a thumbnail on top or place it, so there Show in Thumbnail opens the editor.

### 07 Editor
- Opens within ~150 ms after capture.
- Pixels stay crisp when zoomed in. The wheel, ⌘- or ⌃-scroll, and a trackpad pinch zoom around the pointer.
- Same tools and single-letter shortcuts as the alternative. It opens with Select, as the alternative does; Settings → Editor → Open with the last tool keeps the one used last instead.
- Objects stay editable until export.
- Copy puts both PNG and a file on the clipboard, so pasting works in chat apps and file managers. The drag handle produces a real file.
- Saved PNGs record their pixels-per-point, so a Retina screenshot reopens at its real size. On macOS saved files carry the screenshot tag, as the system's own do; Windows has no such tag.
- Dropping an image file on the editor adds it as an image object where it lands, like Paste Image.
- Save goes straight to the save folder, the Desktop until one is chosen in settings, where the alternative first asks for a folder. A second Save overwrites the file it wrote. Save As proposes the opened or last saved file's name and folder, and a timestamped name otherwise. A name typed there with a `.png`, `.jpg`, `.webp`, or `.avif` extension is saved in that format, whatever Save format says, as in the alternative since 1.10. A JPEG asked for this way shows transparency as white, and saving that editor again writes the same file in the same format.
- General → File name is a strftime template, `Jexo %Y-%m-%d at %H.%M.%S` by default, that also names copied and dragged files. It is built like the alternative's Filename Template: the field shows each date or time field as a named token, and a click on a field under it, shown with its value right now, adds one at the caret. The setting stays plain strftime text, so a field typed by hand works and becomes a token when the field loses focus. The alternative's App name token is left out: a capture doesn't carry its app.
- Save format: Auto by default, as in the alternative, or PNG, WebP, or AVIF. Auto keeps a JPEG (quality 92) only when it is smaller than the PNG; transparent images stay PNG. WebP is lossless, from libwebp: about half the size of the PNG for up to half a second, where the pure-Rust encoder GPUI ships saves only a quarter. AVIF is lossy (quality 80), for the smallest file; its encoder holds about 32 MB per megapixel, so images over 24 megapixels stay PNG. Saved PNGs are compactly compressed, about half the size of the fast PNG that Copy always uses. A PNG optimizer and palettes stay out: an optimizer gains under 10% for a second of work, and screenshots have too many colors for a palette.
- Clicking the size opens the pt/px switch and Resize: 25% to 4× presets or exact pixels, with the aspect ratio locked. Resize merges annotations into the image as in the alternative, but unlike there it can be undone.
- While an editor is open, Jexo is a regular app: Dock, `⌘Tab`, and a menu bar like the alternative's (File, Edit, Draw, Zoom) that lists every command with its shortcut, including those with no toolbar button (Reset Crop, Rasterize, Rotate, Print). Bare-letter shortcuts never fire from the menu while typing. With no editor open it lives only in the tray.

- Rotate Clockwise and Counterclockwise turn the image a quarter turn with its crop and annotations, which stay editable, as in the alternative since 1.10. Text labels stay upright and keep their center, and it is one undo step.

### 08 Crop and selection
- Non-destructive crop with reset.
- The selection resizes by its edges and corners, as in the alternative, with no handles over the content, and arrow keys nudge it. Its size shows under it in the current unit.
- `Q` and `W` center the selection's top-left or bottom-right corner at 1600%, for pixel-exact edges. Without a selection they zoom out and in.
- Autoadjust trims to the nearest uniform-background edges.
- Imprint size creates editable measurement annotations.
- Erase fills from the surrounding pixels.

### 09 Annotations and canvas growth
- All 8 tools with the same shortcuts. `Shift` constrains (45°, square, circle), `Alt` draws from the center. Arrows can curve through a midpoint handle.
- Arrows match the alternative's four styles and proportions, with the hand-drawn one as the default. `⌘` while drawing points the arrow back at the drag start. On Windows `Alt` does, since the Win key opens Start when let go, and `Ctrl` draws an arrow from its center; elsewhere in editor drags `Ctrl` stands in for `⌘`, as in skipping the snap.
- Counter continues from the highest number on the canvas and offers to renumber after a delete.
- Highlighter: flat ends, near-horizontal straight strokes come out level, and dragging its end handle draws on as one stroke, with no darker overlap.
- Text is editable after placing. Label background uses the selected color with automatic text contrast.
- Last color and size are remembered per tool. Jexo's own presets come first, and any custom color is one click further (palette, HSLA, hex).
- Edges snap within 5 pt to the image (or crop) edges and to objects of the same kind, while drawing, moving, and resizing, with a pink guide. `⌘` or `Shift` draws free. Jexo has only this mode, the alternative's default; its "Snap to Objects" mode is left out.
- Objects can be copied, pasted, duplicated with `Option`-drag, nudged, and deleted. ⌘C with a selected object copies the object and keeps the editor open; with nothing selected it copies the image and closes.
- Canvas = bounds(crop ∪ objects) + padding, where the crop is the whole image until cropped, recomputed after every edit and part of undo. Grow live while dragging, for every tool (the alternative clips freehand until release). The view never moves or rescales as the canvas grows, and a drag keeps tracking outside the window.
- Fill for the grown area: the crop's background color (default), transparent, or custom. A mostly transparent edge, as around a window capture, keeps the grown area transparent, as in the alternative. Cropped-away pixels never show through. Objects grow the canvas past each edge by up to the image's longer side, and by at least 1000 pt, so a small screenshot still has room for notes; the alternative allows 6000 pt.
- The editor can zoom out past fit, so there is room to draw outside the image. Backdrop wraps the grown canvas.

### 10 Blur and erase
- Blur, blur text, erase, erase text. The text-only modes reuse the OCR engine to find glyph boxes.
- Redaction is irreversible in the exported file: pixelation in cells of random size (as in the alternative, which also defeats depixelation tools that assume a regular grid) or a solid fill, and no original pixels in the file or its metadata.
- Redaction stays editable in the editor and is burned in on export.
- A solid black box as an explicit mode.

### 11 Spotlight and magnifier
- Spotlight: adjustable dim, rectangle or ellipse, optional outline, several spotlights merged into one overlay.
- Magnifier: the drag boxes the source and a 3× lens hangs off it. Source and lens move and resize separately, and the zoom is their size ratio. Round or rounded-square, drawn as clean geometric shapes. Render from the original pixels.

### 12 Ruler
- Hold `1` to measure vertically, `2` horizontally, or an arrow along its axis, as in the alternative. Holding `1` and `2` together measures both, so an element's width and height show at once, and a click pins both.
- Edge detection walks from the cursor until the color drifts slightly from the start pixel, so a faint divider or the first anti-aliased glyph pixel stops it, as in the alternative.
- Live overlay while the key is held. A click pins the measurement as an annotation.
- Units follow the px/pt toggle and the source display's scale.

### 13 Color picker
- Live color under the cursor, `Tab` copies. Format chosen in settings or by clicking.
- Pixel loupe near the cursor at high zoom.
- WCAG contrast between two colors, or the two dominant colors in a selection, with an AA/AAA badge.
- Read colors from the original image. Copy sRGB by default.

### 14 Backdrop
- Same controls as the alternative. Remember the last preset and allow named presets.
- Aspect-ratio presets (16:9, 4:3, 1:1, social formats) pad the canvas to the ratio.
- Stays editable until export. Suggest a gradient from the screenshot's colors.
- Inset adds a margin of the screenshot's own background color; Recenter crops to the content first so the margin is even.
- A gradient is a palette of four stops plus a kind (mesh, vertical, diagonal, radial) that applies to every palette, as in the alternative. Stops can be edited, reversed, or shuffled. Solid takes any custom color.
- Image backdrop: any PNG or JPEG, cropped to cover, with a blur scaled to the backdrop so the preview matches the export. No bundled wallpapers; Wallpaper takes what the desktop under the pointer shows, so dynamic and live wallpapers work too.

### 15 Compose and GIF
- Image objects on the canvas: move, scale, opacity, z-order. The canvas grows the same way it does for annotations.
- Add Capture (Draw menu, or ⋯ at the end of the tools with Paste Image, as in the alternative) takes an area capture and drops it onto the open editor at its real size instead of opening a new one.
- A pasted image's GIF button saves a two-frame GIF to the save folder: the image, then what lies under it, one second each, looping. Jexo's frames follow the Copy output (crop, backdrop, downscale to 1×).

### 16 Floating pin
- Always on top, borderless, with a shadow. Drag to move, scroll or pinch to scale.
- Opacity and click-through, so a pin can be used as an overlay. Holding ⌥ makes click-through pins take the mouse again, to move one or turn click-through off from its menu.
- Several pins at once. Pins don't survive a restart unless that becomes a setting.
- Decide whether pins float over full-screen apps on macOS and whether they show in Alt+Tab on Windows.
- On X11 pins are override-redirect windows that Jexo moves itself. Linux has no native context menu without GTK, and a menu drawn inside a small pin would be cut off, so Linux pins have no right-click menu yet: Close, Edit, and Copy are on the hover bar, and the wheel zooms. Wayland has no pins.

### 17 Tray and hotkeys
- Tray icon on every platform with the same menu. On Linux it is a StatusNotifierItem, which GNOME shows only with the AppIndicator extension that Ubuntu ships; the menu shows no shortcuts there. Actions a Wayland session can't run are left out of the menu. Jexo works with no window open. Hiding the icon, as the alternative allows, waits for the app bundle: relaunching Jexo is then the only way back to Settings, and that needs a Dock or Launchpad icon.
- The first ⌘Q in a Jexo window asks whether to quit (hotkeys stop) or just close the window, and remembers the answer, as the alternative does. Settings → General → ⌘Q changes it later.
- Every capture action can have a global hotkey, with a warning when the OS or another app owns the shortcut. A hotkey that an enabled macOS shortcut also uses gets a note in its Settings row naming that shortcut and its Keyboard Shortcuts section, with a button to the Keyboard Shortcuts sheet. System Settings has no link to a section inside that sheet. Jexo reads the system defaults from Keyboard settings' own `DefaultShortcutsTable.xml` and the user's changes from `com.apple.symbolichotkeys`, since a shortcut left at its default isn't in the latter.
- A hotkey on all four modifiers is written ✦, the Hyper key that Raycast, Karabiner, and PowerToys put on Caps Lock. Jexo takes the combination and leaves making the key to them: that needs a keyboard hook and, on macOS, Accessibility. Three modifiers stay spelled out, though Raycast's Hyper key leaves Shift out by default, since ⌃⌥⌘ is common without one and is Jexo's own default for Recognize Text.
- A first-run window, in place of the alternative's splash: the language and Screen Recording (macOS only; Windows asks no permission to capture), then the capture shortcuts, then appearance and launch at login. It shows while no settings file exists, so updating from an older Jexo skips it.
- Jexo defaults to ⇧⌘1/⇧⌘2, next to the system keys. Taking ⇧⌘3/⇧⌘4 instead, from the first-run window or Settings → Hotkeys (the alternative's Reassign Default), turns those two off in macOS's symbolic hotkeys and leaves ⇧⌘5 alone. On Windows the choice is Ctrl+Shift+1/Ctrl+Shift+2 next to Snipping Tool, or PrtScn/Shift+PrtScn instead of it, which turns off "Use the Print Screen key to open screen capture"; Windows reserves `Win+Shift+S`.
- One Jexo per user, `--once` aside: launching it again opens Settings in the running one, or the file passed with `--open`, so there is never a second tray icon. On Linux this is how Jexo is reached without a tray: Jexo writes its own app-menu entry, with Capture Area, Capture Screen, and Settings as its actions.
- Global hotkeys on X11 go through `global-hotkey`, as on Windows, with the Windows defaults. Wayland has no global keys for apps: Jexo asks the GlobalShortcuts portal for them, and the desktop may confirm or change them. Desktops without that portal (GNOME before 48, so Ubuntu 22.04 and 24.04) bind none, and the documented way is a custom shortcut in the desktop's keyboard settings that runs `jexo --capture area`. Linux leaves Print Screen to the desktop's screenshot tool, so the first-run window has no Instead of choice there.
- `jexo --capture <action>` (`area`, `fullscreen`, `active-window`, …) runs a capture in the running Jexo, for scripts, Shortcuts, and launchers. `--then edit,thumbnail,copy,save` replaces the after-capture settings for that one capture, like the alternative's `then=`. Jexo holds the screen recording permission, so this is off until Settings → Advanced → Automation allows it, and a request while off shows a toast with Allow, like the alternative's deep-link prompt. A URL scheme waits for the app bundle.
- `--once` is for people who bind captures in their window manager and want nothing running in between. With no Jexo running, `--capture` or `--open` runs without a tray icon, hotkeys, or update checks, and quits once its windows are closed and its saves and copies are done. On Linux it also waits while it holds the clipboard, which would be empty the moment it quit. It takes no requests from later launches: each starts its own Jexo, so none is lost to one that is quitting, and a plain launch still gets a tray icon. A running Jexo takes a `--once` request like any other. Reopen Last Screenshot has nothing to reopen there.
- Launch at login, in Settings and as a checkmark in the tray menu, as in the alternative.
- Jexo installs from a notarized DMG: drag Jexo to Applications, with the window laid out around one arrow. On Windows it installs from `Jexo-Setup.exe`, per user, as the cross-platform notes describe. On Linux it is `Jexo-linux-x64.tar.gz`, extracted anywhere the user can write.
- Updates come from GitHub releases. A daily check, on by default in Settings → General, only looks: a newer release puts a red dot on the menu bar icon and an Update to Jexo item in its menu. Choosing it downloads the notarized `Jexo.dmg`, copies the app out of it, swaps it in, and relaunches. Only a build signed with Jexo's Developer ID may replace the app, and the stable signature keeps the Screen Recording permission across updates.
- Reopen Last Screenshot (tray, optional hotkey) brings back the last closed editor with its annotations still editable, crop, and backdrop, but not its undo history. Used again it goes further back, through the last ten closed, the way a browser reopens closed tabs. That one command stands in for the alternative's Restore Previous Pic and Go to Next Pic. Each image waits as a PNG in the temp folder, removed when Jexo quits, so the resident app stays small.
- Load From Clipboard opens the clipboard's image in a new editor. It sits in the tray menu and takes a global hotkey like the captures, as in the alternative since 1.10.

### 18 Settings
- One settings window: General, Capture, Editor, Hotkeys, Advanced. Short inline help for the non-obvious settings.
- Settings live in a plain config file that can be imported and exported.
- Expose the screenshot library in the UI. Cursor capture is left out until a capture path can include the cursor.
- Appearance: System, Light, or Dark, picked from small drawings of a Jexo window. It sets the app's appearance, so blurred window backgrounds follow it too. GPUI on Windows only reads Windows' own, so Jexo picks its colors from the setting itself and sets each window's light or dark blur through DWM; the tray menu follows Windows.
- A choice that changes how something looks is picked from small drawings: Appearance, Show in (editor or thumbnail), and Window background. Numbers without natural steps, such as max scroll height, are typed in.
- Language: System, English, Simplified Chinese, or Russian, applied without a restart. System takes the first of the user's preferred languages Jexo has, else English; Traditional Chinese doesn't count as Simplified. The choice is offered in the first-run window too, where each language is written in itself.
- The English text in the source is the key into [`locales/`](../locales), one JSON file per language, and a test fails when a text has no translation, on any platform's code. Text that means two things in one language gets a prefix, as in `menu|Edit`. Error details from the OS and tools, units, and the default file name stay English, so files sort the same in every language.
- Dropped from the alternative: uploading, license, splash, diagnostics.

## Cross-platform notes

- **Windows today.** Tray, global hotkeys, area (delayed and repeated too), fullscreen, window and active-window capture, text recognition, scrolling capture, the thumbnail, pins, the editor, copy, save, printing, launch at login, the first-run window, and updates run on Windows. [`build.rs`](../build.rs) gives `Jexo.exe` its version and icon, which GPUI also gives its windows; the icon is the macOS one without the margin macOS icons keep. GPUI quits with the last window off macOS, so Jexo sets an explicit quit mode.
- **Platform seam.** [`src/win.rs`](../src/win.rs) implements the functions of [`src/mac.rs`](../src/mac.rs) under the same names and is imported as `mac` on Windows, so shared code has one call per platform need and no trait. Window capture is its own module per platform; OCR keeps its copying and toasts in the shared [`src/ocr.rs`](../src/ocr.rs) and takes the engine from [`src/win/ocr.rs`](../src/win/ocr.rs) on Windows. Scrolling capture is shared in [`src/scrolling.rs`](../src/scrolling.rs), with the pointer and the wheel from a `sys` module per platform: inside that file on macOS, [`src/win/scrolling.rs`](../src/win/scrolling.rs) on Windows. Frames come from the same area capture the overlay uses.
- **Text recognition on Windows.** `Windows.Media.Ocr` reads one language at a time and turns text in another script into garbage. So Automatic reads the image in every installed language and keeps the first language's reading unless another has clearly more letters in sound words: no capitals or digits in the middle, no mixed scripts. A lone short word can be sound in both ("Open" and "Ореп"), and there the first language wins. A language picked in Settings, which lists the installed ones, is read alone. When Automatic finds nothing, the toast names the installed languages, since Chinese without its Windows language reads as no text. It misses text that touches the image edge, so the image gets a margin first. Windows has no barcode reader for still images, so QR codes, dark on light or light on dark, come from the `rqrr` crate; other barcodes, which Vision reads on macOS, go unread.
- **Scrolling capture on Windows.** `SendInput` sends wheel events, and frames come from GDI like area capture. Windows has no pixel-unit wheel events, so each step's points go out as as many wheel units: a notch is 120 units and scrolls about 100 points in browsers and less in most other apps, which only narrows the step. Windows draws a shadow outside a window, so the HUD turns its compositor shadow off; it would otherwise reach into the frames above it.
- **Printing on Windows.** Windows' own Print dialog, then the image on one page through GDI: centered, landscape when wide, at its size on screen (a point is a 96th of an inch, as Windows draws it) or smaller to fit, with transparency printed as the white of the paper. The dialog runs on its own thread, since its modal loop would run Jexo's window messages mid-update, and it never shows with a window of another thread as its owner, so it isn't modal to the editor and centers itself over it instead; Print does nothing while a dialog is already open. No print preview or scaling choice, which macOS's panel has.
- **Install and updates on Windows.** Jexo installs from `Jexo-Setup.exe`, an Inno Setup installer ([`windows/Jexo.iss`](../windows/Jexo.iss)) that [`scripts/release-windows.ps1`](../scripts/release-windows.ps1) builds: per user with no admin prompt, into `%LOCALAPPDATA%\Programs\Jexo`, with a Start menu shortcut and an entry in Settings → Apps, and no license or folder page. Jexo has to sit in a folder the user can write, not Program Files, because it updates by replacing its own exe. The setup's AppId is fixed, so a later setup upgrades the install in place. Installing over a running Jexo, and uninstalling, first runs `Jexo.exe --quit`, which quits the running Jexo as its tray menu's Quit does, then stops one still running from the install folder five seconds later; Restart Manager can't close a tray app. Uninstalling also removes the launch-at-login value and `%LOCALAPPDATA%\Jexo\Update`, and keeps the settings in `%APPDATA%`. The release carries `Jexo-windows-x64.zip` beside the setup, with `Jexo\Jexo.exe` inside: the updater downloads it, and it doubles as a portable copy. An exe in Cargo's `target` folder is a dev build, with "Jexo Dev" settings and no updates; any other, installed or portable, uses the same settings and updates in place. The update dot is drawn into the tray icon, since Windows has no view to lay over it. Windows' own `curl` and `tar` download and unzip the release into `%LOCALAPPDATA%\Jexo\Update`. Windows renames a running exe but won't overwrite it, so Jexo's moves aside as `Jexo.exe.old` for the new one, and a hidden PowerShell waits for Jexo to quit, deletes the old exe, and starts the new one. Settings → Apps would keep showing the version the setup installed, so an installed Jexo writes its own version there when it starts. An exe run from inside the zip runs from a temp copy, so Check for Updates asks to extract it first. Jexo for Windows isn't code-signed: nothing checks the download's signature as macOS checks the Developer ID, beyond HTTPS from GitHub, and SmartScreen warns on the first run of a downloaded setup or exe (More info → Run anyway). Updates Jexo downloads itself carry no mark of the web and don't warn. With a certificate, the script should sign `Jexo.exe` and the setup, and the updater check its Authenticode signer.
- **Launch at login on Windows.** A value in the user's `Run` registry key, named like the settings folder.
- **Linux sessions.** An X11 session gets what Windows gets, through Jexo's own `x11rb` connection: Jexo reads the root window and places its overlay, toasts, thumbnail, and pins as override-redirect windows. GPUI reports one display for the whole X screen, so the overlay spans every monitor and display ids are 0. A Wayland session lets no app read the screen, read the pointer, place a window, or send input, so `direct_screen()` in [`src/main.rs`](../src/main.rs) is false there and everything that needs those falls back or hides off that one predicate: captures through the Screenshot portal, hotkeys through the GlobalShortcuts portal, toasts as notifications, no thumbnail, pins, scrolling, Active Window, Repeat Area, or Freeze. A fake overlay over a portal screenshot, or layer-shell windows, which GNOME lacks, are left out. [`src/linux.rs`](../src/linux.rs) implements `mac.rs`'s names and is imported as `mac`, like `win.rs`.
- **Install and updates on Linux.** The release's `Jexo-linux-x64.tar.gz` holds `Jexo/jexo`, built on Ubuntu 22.04 so it runs on 22.04 and later. Every start of an installed Jexo writes `~/.local/share/applications/sh.jexo.Jexo.desktop`, pointing at the running binary, and its icon into the hicolor theme: that puts Jexo in the app menu and gives portals and notifications its name. No .deb or AppImage: a .deb can't update itself without root. Updates download the same tarball with curl, or wget where curl is missing as on a fresh Ubuntu desktop, unpack it with `tar` into `~/.cache/jexo/update`, copy the new binary beside the old one and rename it over it, then start it once this Jexo has quit. Nothing checks a signature beyond HTTPS from GitHub. A binary under the temp folder or in a folder the user can't write gets a message instead of an update. Launch at login is an autostart entry from the same generator. Settings live in `~/.config/jexo`.
- **Clipboard on Linux.** GPUI's Linux clipboard writes only text, so Jexo owns the X11 clipboard selection itself and offers the PNG, as `image/png` with INCR for large images, and the saved file as a URI list. On Wayland that goes through XWayland's clipboard bridge. Recognized text goes the same way: it is ready while Jexo has no focused window, and a Wayland client may set the clipboard only while it has one. Drag out and Print have no Linux path yet, so their handle, item, and shortcut are hidden.
- **Permissions.** macOS needs Screen Recording for any capture and Accessibility for scrolling capture. Windows has no prompts, but elevated windows don't accept input from a non-elevated app.
- **HiDPI.** Sizes show in points with a px toggle. Jexo turns on per-monitor DPI awareness (v2) before its first window, so captures come in physical pixels and Windows never rescales its windows. GPUI's logical pixels play the part of macOS points. With mixed DPI, each monitor's logical origin is its physical origin divided by its own scale, as GPUI places windows, so logical coordinates aren't one continuous space across monitors; convert per monitor.
- **Capture on Windows.** GDI copies the composed desktop for area and screen capture: no prompt and no capture border, but HDR displays come out clipped to SDR and DRM content shows black. Window capture uses Windows.Graphics.Capture, which reads a covered window as the compositor has it, without the capture border. Windows draws window shadows outside the window where capture can't reach, so Transparent and Trim shadow give the same picture, and Wallpaper and Solid color only fill the rounded corners. The wallpaper is laid out from the Windows wallpaper setting; Span is laid out per display. Windows has no system grabber, so Area always uses Jexo's overlay.
- **Shortcuts.** In-app bindings are written with `cmd`, which means Ctrl on Windows; Ctrl+Y redoes as well as Ctrl+Shift+Z, Ctrl+Shift+W closes every editor, and nothing quits on Ctrl+Q, since a Windows app quits from its tray. Global hotkeys default to Ctrl+Shift+2 for Area, Ctrl+Shift+1 for Screen, and Ctrl+Shift+3 for Text, since Win+Shift+digit belongs to the taskbar, Win+Shift+S and PrtScn to Snipping Tool, and Ctrl+Alt is AltGr on many layouts. Every key Jexo shows on Windows is written as Windows writes it ("Win+Ctrl+Shift+2", "PrtScn"): the recorder, the tray menu, tooltips, and toasts. Settings warns when a hotkey lands on a Windows shortcut: PrtScn while Snipping Tool has it, Win+Shift+S, the Win+digit taskbar keys, and the rest of Windows' Win+letter keys. Use Print Screen in Settings → Hotkeys turns off Snipping Tool on PrtScn (`PrintScreenKeyForSnippingEnabled`) and gives PrtScn to Area and Shift+PrtScn to Screen. Windows moves its own switch for that value between releases (Accessibility › Keyboard, then Bluetooth & devices › Keyboard), so Settings → Hotkeys has its own Print Screen opens Snipping Tool switch, which also turns it back on. Alt+PrtScn isn't flagged: Windows copies the active window only while no app holds the key. Windows posts no key-down for PrtScn, so GPUI never sees it; a listening recorder polls the key instead. GPUI names a key by the character the current layout types on it and drops Shift when the character has it, while Windows matches accelerators and hotkeys by virtual key, which carries the US name. So Jexo's in-app bindings, written for the US layout, are mapped onto the current layout by virtual key with GPUI's key equivalents, and mapped again in place when the layout changes ([`src/win/shortcuts.rs`](../src/win/shortcuts.rs)): Ctrl+, opens Settings on a Russian layout, where that key types б, and Ctrl+Z on German is the key marked Z. macOS does the same for non-Latin layouts but keeps a Latin layout's own characters. The editor's held 1 and 2 are named by their virtual key too, and text typed into annotations and fields still comes in the layout's characters. The recorder reads which letter, digit, or punctuation key is held and reads Shift itself, so Alt+Shift+4 on a Russian layout records as Alt+Shift+4, not Alt+;. It doesn't map the typed character back (`VkKeyScanExW`, its fallback), since Alt+Shift switches the layout mid-press. A key with no US name, such as the extra key beside left Shift on ISO keyboards, can't be recorded, and Settings shows a key by its US name ("Alt+;" for German Ü). Text annotations follow Windows keys: Ctrl moves and deletes by word, Home and End go to the line's ends.
- **Settings on Windows and Linux.** Rows that do nothing there are hidden rather than disabled: Selection (neither has a system grabber, so Freeze the screen is always available) and the ⌘Q choice. On Wayland the rows for what it doesn't allow are hidden too, and Hotkeys has no System shortcuts group on Linux.
- **Clipboard.** Copy puts a PNG, a bitmap (`CF_DIB`) for apps that read only that, and the saved file on the clipboard, matching macOS's PNG plus file URL.
- **Window chrome.** On Linux Jexo asks for client-side decorations and, where the desktop grants them, draws the Windows layout of caption buttons; where it doesn't, as on X11 without a compositor, the desktop's title bar stays and the buttons hide. The editor has the Menu button there too. The editor and Settings draw Windows' minimize, maximize, and close at the right of their title area and mark them, with the drag area, as GPUI window control areas, so Windows runs the clicks, snap layouts, and double-click to maximize. The editor opens wider on Windows to fit the buttons and keep room to drag. GPUI's `start_window_move` does nothing on Windows, and a drag area under a pin would flicker its hover toolbar, since Windows reports the cursor leaving the window as it crosses between drag and client areas; so a pin starts Windows' own window move when pressed. GPUI hands a drag that leaves the window to the system only on macOS, so on Windows dragging an image out of the editor, a pin, or the thumbnail starts the shell's file drag (`SHDoDragDrop`) as soon as the drag starts, since a maximized window has no edge to leave by. A drop back on the window it came from is ignored. Windows has no menu bar, so the editor's toolbar starts with a Menu button that opens the menus the macOS menu bar has, with their shortcuts, and F11 toggles Full Screen, which AppKit runs on macOS. macOS shadows and rounded corners don't exist in the same form on Windows 10/11.
