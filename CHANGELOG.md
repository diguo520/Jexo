# Changelog

All notable changes to Jexo. Versions follow [Semantic Versioning](https://semver.org).

## [0.4.0] - 2026-12-22

### Added
- Jexo speaks Simplified Chinese and Russian. It follows the system language until you pick one on first launch or in Settings → General → Language. The translations are machine-made, so corrections are welcome.
- `jexo --capture area --once` takes a capture without keeping Jexo in the tray: it quits when you close the editor or thumbnail. Made for shortcuts bound in a window manager or a launcher.

### Changed
- Windows: Recognize Text finds the text's language among those installed in Windows. It read only the first one, so Russian text came out as garbage on an English system. When it finds no text, it names the languages Windows can read.
- Scrolling capture ends about a second after the page stops moving, so pages that react slowly to scrolling are captured whole.

### Fixed
- Scrolling capture no longer stops partway down a page when a link lights up under the pointer or a header sticks to the top on the first scroll.
- When scrolling capture stops early, the message that says why stays on screen instead of giving way to "Saved".
- Saving after a capture creates the save folder when it is missing, such as a Linux home without a Desktop, and says so when it can't save. The capture was lost without a word.

## [0.3.2] - 2026-12-22

### Added
- Hold Z while selecting an area to magnify the screen ten times around the pointer. Option with the arrow keys moves the pointer by one pixel.
- Settings → General → File name is a builder: click a date or time field to add it to the name.
- Edit → Rotate Clockwise and Rotate Counterclockwise turn the image with its crop and annotations, which stay editable.
- Load From Clipboard can have a global hotkey, and `jexo --capture clipboard` does the same.
- ⇧⌘R rasterizes the annotations into the image.

### Changed
- macOS: the editor opens faster after a capture, in about 0.2 seconds instead of up to 0.45, and without the window's opening animation.
- Reopen Last Screenshot goes back through the last ten closed editors.
- Save Image As follows the extension typed in the name, JPEG included.
- The canvas grows further around a small screenshot, for notes beside it.

## [0.3.1] - 2026-11-24

### Added
- Settings → General → Save format has WebP and AVIF. WebP keeps every pixel in about half the size of a PNG. AVIF is the smallest, several times smaller than a PNG, with a loss that is hard to see even in small text.
- AVIF takes up to a second to save. Images too large for either format, such as long scrolling captures, stay PNG. Jexo opens WebP files, but not AVIF.

### Changed
- With Save format set to PNG, saved files are up to 45% smaller, with the same pixels. Auto already wrote PNGs this compact. Copying is as fast as before.
- Saving from the thumbnail no longer holds Jexo up while the file is written.

## [0.3.0] - 2026-11-12

### Added
- Linux, new and not yet tried on every desktop: `Jexo-linux-x64.tar.gz` runs on Ubuntu 22.04 and later on x64. Extract it into a folder you own and run `Jexo/jexo`; Jexo adds itself to the app menu and updates itself in place. Please report what breaks.
- Linux on X11: everything Jexo does on Windows, except Print, dragging images out, and the pin menu.
- Linux on Wayland: area, window, text, and screen captures through the desktop's screenshot picker, hotkeys through the desktop where it allows apps to set them, and messages as notifications. Scrolling capture, Active Window, Repeat Area, Freeze the screen, the thumbnail, and pins need X11. Where the desktop can't bind Jexo's hotkeys, as GNOME on Ubuntu 22.04 and 24.04, bind `jexo --capture area` in its keyboard settings.
- Linux: text recognition through Tesseract (`sudo apt install tesseract-ocr`).

## [0.2.8] - 2026-11-12

### Fixed
- Hovering a button in the editor's toolbar visibly highlights it, in both the light and dark themes. Menu items highlight a little more too.

## [0.2.7] - 2026-11-12

### Fixed
- The editor's toolbar shows every tool that fits, and the More (…) button comes right after the last one. At some window widths a wide gap opened before it.

## [0.2.6] - 2026-11-11

### Added
- Settings → Editor → Open with the last tool, for those who want the editor to start where they left off.
- Windows: Settings → Hotkeys has a Print Screen opens Snipping Tool switch. Turn it off to give PrtScn to Jexo, or back on to return it to Snipping Tool, without hunting for the switch in Windows Settings, which moves between Windows releases.
- Windows: the hotkey recorder records Print Screen, with or without modifiers.

### Changed
- The editor opens with the select tool, as in Shottr. It used to open with the arrow.
- The active tool in the editor's toolbar is tinted with the accent color. In the dark theme it was hard to tell which tool was active.
- The More (…) button shows only when tools don't fit the toolbar. Add Capture and Paste Image stay in the menus.

### Fixed
- Windows: dragging an image out of the editor, a pin, or the thumbnail works when the window is maximized. Dropping it back on the window it came from does nothing.
- Windows: shortcuts with Alt+Shift record correctly when Alt+Shift switches the keyboard layout.
- Windows: Alt+PrtScn is no longer flagged as taken by Windows.

## [0.2.5] - 2026-11-11

### Added
- A hotkey on all four modifiers shows as ✦, the Hyper key that Raycast, Karabiner, or PowerToys can put on Caps Lock: hold it and press a key while recording.
- Settings → Hotkeys: point at a shortcut and a × appears beside it, which clears the shortcut.

### Changed
- Settings → Hotkeys: Esc clears a shortcut while recording, as Backspace does. Click elsewhere to keep the old one.

## [0.2.4] - 2026-11-11

### Fixed
- A PNG with see-through parts keeps its colors when you open it or drop it into the editor. Its translucent areas, such as a window's shadow, used to come out too bright in the copy or the saved file.
- After Rasterize or Resize, and after undoing them, the zoomed-in view, Pixelate text, Erase text and the contrast readout follow the new image, not the old one.
- Esc closes the backdrop panel.
- Settings names the shortcut a hotkey clashes with in every case; some clashes showed an empty name.
- Windows: the tray icon's edges are no longer darkened.

### Changed
- When other apps hold some of Jexo's hotkeys, one message lists them all, also after importing settings.
- Importing settings applies the appearance and Always on top right away.

## [0.2.3] - 2026-11-07

### Fixed
- Windows: Pixelate text and Erase text now cover small text, such as names and captions in a UI at 100% scale, which Windows text recognition used to miss.

## [0.2.2] - 2026-11-06

### Fixed
- In a narrow editor window, the color, size and zoom readouts no longer run off the toolbar's edge. The tools that don't fit move into the More (…) menu instead, as in Shottr.

## [0.2.1] - 2026-11-06

### Fixed
- Windows: shortcuts in Jexo work on any keyboard layout, by the key's place on a US keyboard. On a Russian layout Ctrl+, opens Settings, and zoom, Grow and Shrink Selection, the tool letters, and holding 1 or 2 to measure all work. Text you type still comes in your layout.
- Windows: Settings no longer scrolls under its window buttons.

## [0.2.0] - 2026-11-06

Jexo for Windows. Download `Jexo-Setup.exe` from the release. It isn't code-signed yet, so SmartScreen may ask once: More info, then Run anyway.

### Added
- Windows: capture a window or the active window, even when it's covered.
- Windows: Capture Text, Recognize Text, and Blur Text read text with Windows' own text recognition, in the languages installed in Windows.
- Windows: Capture Text and Recognize Text read QR codes.
- Windows: Launch at Login.
- Windows: Print, on one page, landscape when the image is wide.
- Windows: Jexo.exe has Jexo's icon, in Explorer, the taskbar, and Alt+Tab.
- Windows: `Jexo-Setup.exe` installs Jexo for the current user with no admin prompt, with a Start menu shortcut and an entry in Settings → Apps to uninstall it. A newer setup upgrades Jexo in place, closing it first.
- Windows: updates from GitHub releases, which also carry Jexo for Windows as a portable `Jexo-windows-x64.zip`; a red dot on the tray icon tells of one.
- `jexo --quit` quits the running Jexo.
- Windows: Scrolling Capture, down or up, by itself or by hand.
- Windows: area capture shows the pointer's position, and the selection's size while dragging, beside the pointer.
- Windows: drag the image out of the editor, a pin, or the thumbnail into another app.
- Windows: the editor's Menu button lists every command with its shortcut, as the macOS menu bar does, and F11 toggles full screen.
- Windows: the first-run window, with Ctrl+Shift+1 and Ctrl+Shift+2 next to Snipping Tool or Print Screen in its place.
- Windows: Settings warns when a hotkey is one of Windows' own, and Use Print Screen gives PrtScn to Capture Area in place of Snipping Tool.

### Changed
- Windows: the editor and Settings have minimize, maximize, and close buttons, and drag by their title area. Pins drag too.
- Windows: in text annotations, Ctrl moves and deletes by word, and Home and End go to the start and end of the line.
- Windows: keys read as Windows writes them (Ctrl+Shift+2, Win, PrtScn) everywhere, Capture Text defaults to Ctrl+Shift+3, Ctrl+Y redoes, and Ctrl+Shift+W closes all editors.
- Windows: Settings hides the macOS-only Selection and ⌘Q rows, and Freeze the screen is always available.
- Windows: Alt points a new arrow back at where you started, and Ctrl draws an arrow from its center. Ctrl takes ⌘'s place in other editor drags too.
- Windows: a hotkey records the key you press on any keyboard layout, so Alt+Shift+4 on a Russian layout stays Alt+Shift+4.

## [0.1.0] - 2026-11-05

The first stable release.

### Fixed
- Updates find the newest release, however many come out in one day.

## [0.1.0-beta.11] - 2026-11-05

### Added
- A Speed slider for scrolling capture, in Settings → Capture. Faster scrolls further between frames.

### Changed
- Window background and Show in are picked from small pictures, as Appearance is.
- Max height for scrolling capture is a number you type.

## [0.1.0-beta.10] - 2026-11-05

### Changed
- Style variants in the editor are icons, as in Shottr. Hover one to see its name. Blur and erase modes keep their names.

## [0.1.0-beta.9] - 2026-11-05

### Changed
- Updating shows the download percentage, then checking and installing, until Jexo restarts. The menu bar item reads Updating to Jexo while it runs. Updates from this version on show it.

### Fixed
- Pixelate text covers each line of text and leaves the gaps between lines alone, as in Shottr.

## [0.1.0-beta.8] - 2026-11-05

### Added
- Backdrop → Image → Wallpaper puts the screenshot on your current desktop picture.

### Changed
- Capture Area selects the same way as the macOS ⇧⌘4. Settings → Capture → Selection → Jexo brings back Jexo's own selection, with arrow keys, Repeat Area Capture, and Freeze the screen. If Freeze the screen was on, Jexo's selection stays.

## [0.1.0-beta.7] - 2026-11-05

### Fixed
- Capture Area coordinates move with the pointer instead of trailing it, and look like the ones macOS shows for ⇧⌘4.

## [0.1.0-beta.6] - 2026-11-05

### Changed
- Jexo comes as a DMG: open it and drag Jexo to Applications.
- Updates download the DMG. Jexo 0.1.0-beta.5 and earlier don't see this release, so install it from the DMG once.

## [0.1.0-beta.5] - 2026-11-05

### Fixed
- Capture Area no longer flashes a gray screen when it opens.

## [0.1.0-beta.4] - 2026-11-05

### Fixed
- Capture Area no longer makes the screen blink: the app in front stays active while you select.
- Capture Area always shows the system crosshair, not the arrow.
- Recording a shortcut in Settings → Hotkeys no longer starts a macOS or Jexo capture, so ⇧⌘4 or ⇧⌘5 can be recorded.

## [0.1.0-beta.3] - 2026-11-05

### Changed
- Jexo no longer downloads updates on its own. A red dot on the menu bar icon says a new version is out, and the Update to Jexo item in its menu installs it.

### Added
- Settings → Hotkeys marks a shortcut that macOS also uses, names the macOS shortcut and its Keyboard Shortcuts section, and opens Keyboard Shortcuts.

## [0.1.0-beta.2] - 2026-11-05

### Added
- A welcome window on first launch: Screen Recording, the capture shortcuts, and the look.
- Jexo can take ⇧⌘3 and ⇧⌘4 from macOS in one click, from the welcome window or Settings → Hotkeys.
- Light and Dark appearances, besides following the system, in Settings → General.

### Changed
- A new app icon and menu bar icon.

### Fixed
- Toasts, thumbnails, pins, and the scrolling HUD no longer sit on a square background.

## [0.1.0-beta.1] - 2026-11-05

The first public beta, for macOS 15.2 or later on Apple Silicon.

### Capture
- Area, screen, window, and delayed captures, with the system's own crosshair and window cursors. Arrow keys nudge the pointer one point at a time.
- An optional freeze of the screen while selecting, so menus and hover states stay put.
- Capture Screen can take every display in one image.
- Window captures with wallpaper, transparency, a solid color, or nothing behind the window.
- Scrolling capture, automatic or by hand.
- Text and QR recognition, on device.
- Repeat Area Capture and Reopen Last Screenshot.

### Editor
- Arrow, text, rectangle, oval, line, pen, highlighter, counter, blur and erase, spotlight, and magnifier.
- Annotations past the edge grow the canvas.
- Crop, trim to content, and zoom to pixel-exact edges.
- Backdrops.
- The ruler measures between edges, and holding `1` and `2` together measures width and height at once.
- A color picker for colors and text colors.
- Copy, save, and Esc to close return at once, and encoding runs in the background.

### Pins and more
- Pins float above every window, with opacity and click-through. Hold ⌥ to reach a click-through pin again.
- `jexo --capture <action> --then <list>` runs captures from scripts, once allowed.
- Hotkeys for every action, launch at login, and a file name template.
- Settings can be imported and exported.
- Jexo updates itself from GitHub releases.
