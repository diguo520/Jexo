# Using Jexo

Jexo lives in the menu bar, or the tray on Windows and Linux. Every capture is in its menu, and Settings → Hotkeys gives any of them a shortcut.

The first launch walks through the language, Screen Recording access, the capture shortcuts, and the look. Settings → General changes the appearance later: System, Light, or Dark.

Jexo speaks English, Simplified Chinese, and Russian. It follows the system language, or English when it doesn't have yours, until you pick one on first launch or in Settings → General → Language.

## Capturing

- **Capture Area** (⇧⌘2): drag a rectangle, the same way as with the macOS ⇧⌘4. Hold `Space` while dragging to move it, `Shift` to lock an axis, or `Option` to grow it from the center. `Space` before dragging switches to picking a window. `Esc` cancels.
- Settings → Capture → Selection → Jexo switches to Jexo's own selection. Hold `Z` there to magnify the screen around the pointer, and use the arrow keys to move the pointer one point at a time, or one pixel with `Option`, for an exact edge. It can also freeze the screen: with Freeze the screen while selecting on, you select on a still of the moment you pressed the hotkey, so menus and hover states stay put.
- **Capture Screen** (⇧⌘1) takes the display under the pointer, or every display in one image with Settings → Capture → All displays in one image. **Delayed Screenshot** waits a few seconds first (3 by default, set in Settings → Capture).
- **Capture Window**: click a window. `Tab` picks the one behind it. Settings → Capture chooses what goes behind the window: wallpaper, transparency, a color, or nothing but the window.
- **Scrolling Capture**: select the area, then keep your hands off the mouse while Jexo scrolls and stitches. `Esc` stops and keeps what was captured. It needs Accessibility access. If an app ignores it, turn on Settings → Capture → Scroll by hand and scroll yourself.
- **Recognize Text or QR** (⌃⌥⌘O): select an area and its text or QR code is copied.
- **Repeat Area Capture** takes the last area again. It remembers only areas selected with Jexo's selection. **Reopen Last Screenshot** brings back the last editor you closed, with its annotations still editable. Use it again to go further back, through the last ten.
- **Load From Clipboard** opens an image you copied somewhere else in the editor.

To capture with ⇧⌘3 and ⇧⌘4 instead, pick Instead of macOS on first launch, or Use ⇧⌘3 and ⇧⌘4 in Settings → Hotkeys. Jexo turns those two shortcuts off in macOS; ⇧⌘5 still opens the macOS screenshot toolbar. To get them back, turn them on in System Settings → Keyboard → Keyboard Shortcuts → Screenshots.

When a shortcut you give Jexo is also a macOS shortcut, macOS gets it first. Settings → Hotkeys marks that shortcut in red, names the macOS shortcut and where it is, and Open Settings takes you to Keyboard Shortcuts to turn it off.

A Hyper key works in shortcuts: if Raycast, Karabiner, or a similar app makes Caps Lock hold ⌃⌥⇧⌘, hold it and press a key while recording. Jexo shows those four as ✦. To remove a shortcut, press `Esc` while recording or click the × that appears beside it.

## After a capture

A capture opens the editor or a small thumbnail (Settings → General). It can also be copied or saved at once. Drag the thumbnail into another app to drop the file there.

In the editor, `Esc` copies and closes, `⌘C` does the same, and `⇧⌘C` copies and keeps the editor open. `⌘S` saves to the save folder, the Desktop until you choose one in Settings → General. File name there sets how files are named: type the text you want and click a field, such as Year or Weekday, to put it where the caret is. Reset brings the default name back. Save format sets the file type: Auto writes a PNG, or a JPEG when that is smaller; WebP keeps every pixel in about half the size; AVIF is the smallest, with a slight loss. To save one image in another format, give it a name ending in `.png`, `.jpg`, `.webp`, or `.avif` in Save Image As. Jexo opens PNG, JPEG, and WebP files, but not AVIF.

## Editing

The editor opens with the select tool; to start with the tool you used last, turn on Settings → Editor → Open with the last tool. Each tool has a letter: `V` select and crop, `A` arrow, `T` text, `R` rectangle, `O` oval, `L` line, `D` pen, `H` highlighter, `C` counter, `B` blur and erase, `S` spotlight, `M` magnifier.

- `Shift` straightens lines and makes squares and circles. `Option` draws from the center. Holding `⌘` while drawing an arrow points it back at where you started. On Windows, `Alt` points the arrow back and `Ctrl` draws it from the center.
- Annotations past the image edge grow the canvas. The new area takes the image's background color, or stays transparent around a window capture.
- Zoom with the scroll wheel, a pinch, `⌘+` and `⌘-`. `⌘1` fits the image, `⌘0` shows it at 100%.
- With the select tool, drag to select an area: `Enter` crops to it, `A` trims it to its content, and `Q` or `W` zooms in on its corners for a pixel-exact edge.
- Edit → Rotate Clockwise or Rotate Counterclockwise turns the image together with its annotations, which stay editable.
- `K` adds a backdrop. Under Image, Wallpaper puts the screenshot on your current desktop picture. `P` switches the units between points and pixels.

## Measuring and colors

- Hold `1` to measure vertically, or `2` horizontally, between the nearest edges around the pointer. Hold both to see an element's width and height at once. Click to keep a measurement on the image.
- `Tab` copies the color under the pointer, and `⇧Tab` the color of the text under it. With an area selected, `C` copies its average color. Settings → Editor picks the color format.

## Pins

`⌘P` pins the screenshot above all windows. Scroll or pinch to resize a pin, and right-click it for opacity and click-through. A click-through pin lets clicks pass to whatever is under it. Hold `Option` to grab it again or turn click-through off. Close All Pins in the menu bar removes every pin.

## Automation

`jexo --capture <action>` runs a capture from a script, Shortcuts, or a launcher. The actions are `area`, `fullscreen`, `delayed`, `delayed-area`, `repeat-area`, `window`, `active-window`, `scrolling`, `scrolling-up`, `text`, `reopen`, `clipboard`, and `settings`.

Add `--then` to choose what happens after that one capture, instead of the after-capture settings: any of `edit`, `thumbnail`, `copy`, and `save`, separated by commas, as in `jexo --capture area --then copy,save`.

If Jexo isn't running, `--capture` starts it and it stays in the menu bar or tray. To keep nothing running between screenshots, add `--once` and bind the command in your desktop, window manager, or launcher: `jexo --capture area --once` takes the capture, stays open for its editor or thumbnail, and quits after you close it. It has no tray icon and leaves Jexo's own shortcuts unbound. `jexo --open <file> --once` edits an image the same way. When Jexo is already running, it takes the capture and keeps running.

On Linux, an app that copied something has to keep running for others to paste it. After a copy, `--once` waits in the background until you copy something else.

Jexo can record your screen, so it won't take a capture for another app until you allow it. The first request shows an Allow button. Settings → Advanced → Automation turns it on or off.

## On Windows

Install Jexo with `Jexo-Setup.exe` from the releases page. It installs for your account, without an administrator prompt, and Settings → Apps uninstalls it. Jexo isn't code-signed yet, so SmartScreen may stop the installer the first time: choose More info, then Run anyway.

Everything in this guide works the same way, with Ctrl where macOS uses `⌘` and Alt where it uses `Option`. The differences:

- The capture shortcuts are Ctrl+Shift+2 for Capture Area, Ctrl+Shift+1 for Capture Screen, and Ctrl+Shift+3 for Recognize Text or QR. Use Print Screen in Settings → Hotkeys takes PrtScn from Snipping Tool and gives it to Capture Area, and Shift+PrtScn to Capture Screen. To give PrtScn back to Snipping Tool, turn on Print Screen opens Snipping Tool there.
- Capture Area always uses Jexo's selection, so Freeze the screen is always available.
- Alt while drawing an arrow points it back at where you started, and Ctrl draws it from the center.
- Recognize Text finds the text's language among those installed in Windows, or reads only the one picked in Settings → Advanced. To read another language, add it in Windows Settings → Time & language. A lone short word may be read in your first Windows language; pick the language in Settings if it comes out wrong. Of the barcodes, only QR codes are read.
- The editor has no menu bar: its Menu button holds the same commands, and F11 toggles full screen.
- Windows asks for no permissions, but Jexo can't scroll windows of apps that run as administrator.

## On Linux

Linux support is new, and nobody has tried every desktop yet. Please [open an issue](https://github.com/diguo520/Jexo/issues) when something doesn't work. Jexo is built for Ubuntu 22.04 and later on x64.

Download `Jexo-linux-x64.tar.gz` from the releases page, extract it into a folder you own, such as your home folder, and run `Jexo/jexo`. From then on Jexo is in your app menu, where right-clicking it offers Capture Area, Capture Screen, and Settings. Keep the binary where it is: updates replace it in place, and the menu entry follows it if you move it.

Shortcuts and keys work as on Windows: Ctrl where macOS uses `⌘`, and the capture shortcuts are Ctrl+Shift+2, Ctrl+Shift+1, and Ctrl+Shift+3. Print Screen stays with the desktop's own screenshot tool. The editor's Menu button holds its commands, and F11 toggles full screen. There is no Print, and images can't be dragged out of Jexo's windows yet.

- **The tray.** Jexo's icon needs a tray that speaks StatusNotifierItem. Ubuntu's desktop has one; on plain GNOME, install the AppIndicator extension. Without a tray, open Jexo from the app menu again to get to Settings.
- **Text recognition** uses Tesseract. Install it with `sudo apt install tesseract-ocr`, and a language's data with `tesseract-ocr-deu` and the like. Settings → Advanced lists the installed languages.
- **On X11** everything in this guide works, except right-clicking a pin, which has no menu yet. Capture Screen takes the monitor under the pointer.
- **On Wayland**, the default on Ubuntu, apps can't read the screen or float windows over it, so Jexo asks the desktop. Capture Area, Recognize Text, and Capture Window open the desktop's screenshot picker; take the shot there and Jexo opens it. Capture Screen takes the whole desktop, every monitor. The desktop may ask once whether Jexo may take screenshots. Messages show as notifications, and captures open in the editor instead of a thumbnail. Scrolling capture, Active Window, Repeat Area, Freeze the screen, and pins aren't available.
- **Hotkeys on Wayland.** Jexo asks the desktop to bind its shortcuts, and the desktop may ask you to confirm or pick other keys. Many desktops, including GNOME on Ubuntu 22.04 and 24.04, can't do this yet. There, add a custom shortcut in the desktop's keyboard settings (on Ubuntu, Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts) with the command `jexo --capture area`, using the full path to the binary, and allow Automation when Jexo asks the first time. Add `--once` if you don't want Jexo to stay in the tray. The other actions are listed under [Automation](#automation).
- **Minimal installs** that run Jexo without a desktop's usual libraries need `libxcb1`, `libxkbcommon-x11-0`, and a graphics driver with Vulkan or OpenGL ES, such as Mesa's `mesa-vulkan-drivers`.

## Updates

Jexo checks GitHub for a new version once a day. When one is out, a red dot appears on the menu bar or tray icon. Choose Update to Jexo in its menu to download it and restart into it. Check for Updates… checks right away, and Settings → General turns the daily check off.
