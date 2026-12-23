//! The capture overlay: one frozen, borderless window per display. It selects an
//! area for a plain capture, OCR, or scrolling capture, or picks a window.
//!
//! On macOS it behaves like the system grabber (⇧⌘4), which the alternative uses
//! as is: Space while dragging moves the selection, Shift locks the axis the cursor
//! moves least along, Option grows it from its center, and Space before dragging
//! switches between area and window picking. Arrow keys move the pointer by a point,
//! or by a pixel with Option, and holding Z magnifies the screen around the pointer.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Icon, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::doc::{self, R, Tool};
use crate::export;
use crate::i18n::tr;
use crate::mac::{self, Shot};
use crate::tiled::{PxRect, TiledImage};
use crate::window_capture::WindowInfo;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Area,
    Record,
    Text,
    Translate,
    Scroll { up: bool },
    Window,
}

const SPACE: u16 = 49;
const TAB: u16 = 48;
const LEFT: u16 = 123;
const RIGHT: u16 = 124;
const DOWN: u16 = 125;
const UP: u16 = 126;
const Z: u16 = 6;

/// How much holding Z magnifies, as in the alternative.
const ZOOM: f32 = 10.;
/// How far the magnified still is scaled here, with hard pixel edges. GPUI only scales
/// smoothly, so it does the rest, and the blur stays a fifth of a pixel wide.
const SHARP: u32 = 5;

/// The still magnified around `anchor` while Z is held. Pointer positions map back through
/// it, so everything else keeps working in display points.
struct Zoom {
    anchor: Point<Pixels>,
    /// The part of the still in view, in display points.
    area: Bounds<Pixels>,
    image: Arc<RenderImage>,
}

/// Where a display point shows while the view is magnified around `anchor`.
fn shown(anchor: Point<Pixels>, p: Point<Pixels>) -> Point<Pixels> {
    point(anchor.x + (p.x - anchor.x) * ZOOM, anchor.y + (p.y - anchor.y) * ZOOM)
}

/// The display point a pointer at `at` aims at in the magnified view, on the still's pixel grid.
fn aim(anchor: Point<Pixels>, at: Point<Pixels>, scale: f32) -> Point<Pixels> {
    let on_grid = |anchor: Pixels, at: Pixels| px(((anchor + (at - anchor) / ZOOM).as_f32() * scale).round() / scale);
    point(on_grid(anchor.x, at.x), on_grid(anchor.y, at.y))
}

/// `bgra` scaled up `k` times with hard pixel edges.
fn magnify(bgra: &[u8], w: u32, k: u32) -> Vec<u8> {
    let (row_len, k) = (w as usize * 4, k as usize);
    let mut out = Vec::with_capacity(bgra.len() * k * k);
    for row in bgra.chunks_exact(row_len) {
        let start = out.len();
        for pixel in row.chunks_exact(4) {
            for _ in 0..k {
                out.extend_from_slice(pixel);
            }
        }
        for _ in 1..k {
            out.extend_from_within(start..start + row_len * k);
        }
    }
    out
}

#[derive(Default)]
struct Session {
    /// Each overlay's display, so one can be kept while the others close for inline editing.
    windows: Vec<(u32, AnyWindowHandle)>,
    /// The display and global rect of the last area capture, for Repeat Area.
    last_area: Option<(u32, (f32, f32, f32, f32))>,
    /// The editor window that asked for this capture with Add Capture.
    add_to: Option<AnyWindowHandle>,
}

impl Global for Session {}

pub fn last_area(cx: &App) -> Option<(u32, (f32, f32, f32, f32))> {
    cx.try_global::<Session>().and_then(|s| s.last_area)
}

/// One overlay per display; a display with a `Shot` shows that still, one without shows the live screen.
pub fn start(
    screens: Vec<(u32, Option<Shot>)>,
    mode: Mode,
    targets: Vec<WindowInfo>,
    hotkey_at: Instant,
    add_to: Option<AnyWindowHandle>,
    inline: bool,
    cx: &mut App,
) {
    close_all(cx);
    if mode == Mode::Window && targets.is_empty() {
        crate::toast::show(tr!("No windows to capture. Try Capture Screen instead"), cx);
        return;
    }
    let first_paint = Rc::new(Cell::new(Some(hotkey_at)));
    let targets = Rc::new(targets);
    let mut windows = Vec::new();
    for (display, shot) in screens {
        let (w, h) = mac::display_points(display);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(w), px(h))))),
            titlebar: None,
            kind: WindowKind::PopUp,
            display_id: Some(DisplayId::new(display as u64)),
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            focus: true,
            show: true,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let first_paint = first_paint.clone();
        let targets = targets.clone();
        let opened = crate::open_clear_window(options, cx, |window, cx| {
            let overlay = cx.new(|cx| Overlay::new(display, (w, h), shot, mode, targets, first_paint, inline, cx.focus_handle()));
            window.focus(&overlay.read(cx).focus.clone(), cx);
            overlay
        });
        match opened {
            Ok((handle, _)) => {
                // After open, so GPUI's own show does not reorder the window again.
                let _ = handle.update(cx, |_, window, _| {
                    mac::make_overlay(window, display);
                });
                windows.push((display, handle));
            }
            Err(err) => eprintln!("jexo: overlay window failed: {err:#}"),
        }
    }
    // The overlay is a non-activating panel; activating Jexo would repaint the front app as inactive.
    if !windows.is_empty() {
        crate::grab_escape(true, cx);
    }
    let last_area = last_area(cx);
    cx.set_global(Session { windows, last_area, add_to });
}

pub fn close_all(cx: &mut App) {
    let windows = cx.try_global::<Session>().map(|s| s.windows.clone()).unwrap_or_default();
    for (_, handle) in &windows {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
    if !windows.is_empty() {
        crate::grab_escape(false, cx);
    }
    let last_area = last_area(cx);
    cx.set_global(Session { windows: Vec::new(), last_area, add_to: None });
}

/// Esc exits inline editing when it is on, and otherwise closes the selection overlay.
pub fn escape(cx: &mut App) {
    let windows = cx.try_global::<Session>().map(|s| s.windows.clone()).unwrap_or_default();
    let mut handled = false;
    for (_, handle) in windows {
        let Some(overlay) = overlay_in(handle, cx) else { continue };
        if overlay.read(cx).inline.is_some() {
            handled = true;
            let _ = overlay.update(cx, |overlay, cx| overlay.cancel_inline(cx));
        }
    }
    if !handled {
        close_all(cx);
    }
}

fn overlay_in(window: AnyWindowHandle, cx: &App) -> Option<Entity<Overlay>> {
    let root = window.downcast::<gpui_kit::base::Root>()?.read(cx).ok()?;
    root.view().clone().downcast::<Overlay>().ok()
}

pub struct Overlay {
    display: u32,
    origin: (f32, f32),
    /// The display's size in points.
    size: (f32, f32),
    /// Pixels per point of `image`.
    scale: f32,
    mode: Mode,
    /// The still shown while selecting, when the screen is frozen.
    image: Option<TiledImage>,
    zoom: Option<Zoom>,
    /// Zoomed stills that are over, until the next paint frees their textures.
    stale: Vec<Arc<RenderImage>>,
    /// Nothing of the overlay's own is drawn while the still for a zoom is taken.
    blank: bool,
    targets: Rc<Vec<WindowInfo>>,
    picking: bool,
    /// How many windows under the cursor `Tab` has skipped.
    skip: usize,
    drag: Option<Drag>,
    cursor: Option<Point<Pixels>>,
    /// Key codes that are down; see `press`.
    held: Vec<u16>,
    modifiers: Modifiers,
    first_paint: Rc<Cell<Option<Instant>>>,
    /// Area selections keep this overlay open and show the inline tools.
    inline_enabled: bool,
    inline: Option<crate::inline::Inline>,
    focus: FocusHandle,
}

impl Overlay {
    fn new(
        display: u32,
        size: (f32, f32),
        shot: Option<Shot>,
        mode: Mode,
        targets: Rc<Vec<WindowInfo>>,
        first_paint: Rc<Cell<Option<Instant>>>,
        inline_enabled: bool,
        focus: FocusHandle,
    ) -> Self {
        let scale = shot.as_ref().map_or(1., |s| s.scale);
        let image = shot.map(|s| TiledImage::from_bgra(s.width, s.height, &s.bgra));
        Self {
            display,
            origin: mac::display_origin(display),
            size,
            scale,
            mode,
            image,
            zoom: None,
            stale: Vec::new(),
            blank: false,
            targets,
            picking: mode == Mode::Window,
            skip: 0,
            drag: None,
            cursor: None,
            held: Vec::new(),
            modifiers: Modifiers::default(),
            first_paint,
            inline_enabled,
            inline: None,
            focus,
        }
    }

    fn selection(&self) -> Option<Bounds<Pixels>> {
        let (a, b) = (self.drag?.anchor, self.drag?.corner);
        let (w, h) = self.size;
        let clamp = |v: Pixels, max: f32| px(v.as_f32().clamp(0., max));
        Some(Bounds::from_corners(
            point(clamp(a.x.min(b.x), w), clamp(a.y.min(b.y), h)),
            point(clamp(a.x.max(b.x), w), clamp(a.y.max(b.y), h)),
        ))
    }

    fn track(&mut self, cursor: Point<Pixels>, cx: &mut Context<Self>) {
        if self.picking && self.cursor.is_some_and(|c| c != cursor) {
            self.skip = 0;
        }
        self.cursor = Some(cursor);
        if let Some(drag) = &mut self.drag {
            drag.update(cursor, self.held.contains(&SPACE), self.modifiers.shift, self.modifiers.alt);
        }
        cx.notify();
    }

    /// Returns false for a key that is already down. The panel gets each key-down
    /// twice and never a key-up, so the key itself is watched until it is released.
    fn press(&mut self, code: u16, cx: &mut Context<Self>) -> bool {
        if self.held.contains(&code) {
            return false;
        }
        self.held.push(code);
        cx.spawn(async move |this, cx| {
            while mac::key_pressed(code) {
                cx.background_executor().timer(Duration::from_millis(20)).await;
            }
            let _ = this.update(cx, |this, cx| {
                this.held.retain(|&c| c != code);
                if code == Z {
                    this.zoom_out();
                }
                this.refresh(cx);
            });
        })
        .detach();
        true
    }

    /// Arrow keys move the pointer by `(dx, dy)`, before or during a drag, and repeat
    /// while held. Repeat is timed here because the panel's own key repeat arrives doubled.
    fn nudge(&mut self, code: u16, dx: f32, dy: f32, cx: &mut Context<Self>) {
        if !self.press(code, cx) {
            return;
        }
        self.step(dx, dy, cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(350)).await;
            while mac::key_pressed(code) {
                if this.update(cx, |this, cx| this.step(dx, dy, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(Duration::from_millis(30)).await;
            }
        })
        .detach();
    }

    fn step(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        let Some(c) = self.cursor else { return };
        let (w, h) = self.size;
        let to = point(px((c.x.as_f32() + dx).clamp(0., w - 1.)), px((c.y.as_f32() + dy).clamp(0., h - 1.)));
        let at = self.shown(to);
        mac::warp_cursor(self.display, self.origin.0 + at.x.as_f32(), self.origin.1 + at.y.as_f32());
        self.track(to, cx);
    }

    /// Where a display point shows in the window.
    fn shown(&self, p: Point<Pixels>) -> Point<Pixels> {
        self.zoom.as_ref().map_or(p, |zoom| shown(zoom.anchor, p))
    }

    /// The display point a pointer position in the window stands for.
    fn aimed(&self, at: Point<Pixels>) -> Point<Pixels> {
        self.zoom.as_ref().map_or(at, |zoom| aim(zoom.anchor, at, self.scale))
    }

    fn zoom_in(&mut self, cx: &mut Context<Self>) {
        let Some(anchor) = self.cursor else { return };
        let Some(image) = &self.image else { return self.freeze(cx) };
        let (s, (w, h)) = (self.scale, self.size);
        // A tenth of the display stays in view, with the anchor where it was.
        let (x, y) = (anchor.x.as_f32() * (1. - 1. / ZOOM), anchor.y.as_f32() * (1. - 1. / ZOOM));
        let (x0, y0) = (((x * s).floor() as u32).min(image.width - 1), ((y * s).floor() as u32).min(image.height - 1));
        let (x1, y1) = ((((x + w / ZOOM) * s).ceil() as u32).min(image.width), (((y + h / ZOOM) * s).ceil() as u32).min(image.height));
        let rect = PxRect { x: x0, y: y0, w: x1.saturating_sub(x0).max(1), h: y1.saturating_sub(y0).max(1) };
        let pixels = magnify(&image.read(rect), rect.w, SHARP);
        self.zoom = Some(Zoom {
            anchor,
            area: Bounds::new(point(px(x0 as f32 / s), px(y0 as f32 / s)), size(px(rect.w as f32 / s), px(rect.h as f32 / s))),
            image: Arc::new(crate::tiled::frame_image(rect.w * SHARP, rect.h * SHARP, pixels)),
        });
        cx.notify();
    }

    /// The pointer goes to what it aimed at, so the selection doesn't jump.
    fn zoom_out(&mut self) {
        let Some(zoom) = self.zoom.take() else { return };
        self.stale.push(zoom.image);
        if let Some(c) = self.cursor {
            mac::warp_cursor(self.display, self.origin.0 + c.x.as_f32(), self.origin.1 + c.y.as_f32());
        }
    }

    /// A zoom needs a still. On a live screen it is taken now, and the selection goes on over it.
    fn freeze(&mut self, cx: &mut Context<Self>) {
        if self.blank {
            return;
        }
        self.blank = true;
        cx.notify();
        let display = self.display;
        cx.spawn(async move |this, cx| {
            // Lets the window server show the emptied overlay before the frame is taken.
            cx.background_executor().timer(Duration::from_millis(60)).await;
            let shot = mac::capture_display(display).await;
            let _ = this.update(cx, |this, cx| {
                this.blank = false;
                if let Some(shot) = shot {
                    this.scale = shot.scale;
                    this.image = Some(TiledImage::from_bgra(shot.width, shot.height, &shot.bgra));
                    if this.held.contains(&Z) {
                        this.zoom_in(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        match self.cursor {
            Some(c) => self.track(c, cx),
            None => cx.notify(),
        }
    }

    /// Keeps this display's overlay and closes the other displays' copies.
    fn close_others(&mut self, cx: &mut Context<Self>) {
        let windows = cx.try_global::<Session>().map(|s| s.windows.clone()).unwrap_or_default();
        for (display, handle) in windows {
            if display != self.display {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
        }
        let windows = cx.global_mut::<Session>().windows.clone();
        cx.global_mut::<Session>().windows = windows.into_iter().filter(|(display, _)| *display == self.display).collect();
    }

    /// Turns a finished selection into the inline editor without closing the overlay.
    fn start_inline(&mut self, cx: &mut Context<Self>) {
        let Some(sel) = self.selection() else { return };
        self.start_inline_at(sel, cx);
    }

    /// Builds the inline editor over `sel` from the frozen still.
    fn start_inline_at(&mut self, sel: Bounds<Pixels>, cx: &mut Context<Self>) {
        let (x, y, w, h) = (sel.origin.x.as_f32(), sel.origin.y.as_f32(), sel.size.width.as_f32(), sel.size.height.as_f32());
        if w < 2. || h < 2. {
            self.drag = None;
            cx.notify();
            return;
        }
        let s = self.scale;
        let Some(image) = &self.image else { return };
        let px = |v: f32| (v * s).round().max(0.) as u32;
        let rect = PxRect {
            x: px(x).min(image.width - 1),
            y: px(y).min(image.height - 1),
            w: px(w).min(image.width - px(x)),
            h: px(h).min(image.height - px(y)),
        };
        if rect.w < 1 || rect.h < 1 {
            return;
        }
        let bgra = image.read(rect);
        let area = Bounds::new(sel.origin, size(px(rect.w as f32 / s).into(), px(rect.h as f32 / s).into()));
        let styles = crate::settings::get(cx).styles.clone();
        self.inline = Some(crate::inline::Inline::new(TiledImage::from_bgra(rect.w, rect.h, &bgra), s, area, styles));
        if let Some(zoom) = self.zoom.take() {
            self.stale.push(zoom.image);
        }
        self.drag = None;
        let global = (self.origin.0 + x, self.origin.1 + y, w, h);
        cx.global_mut::<Session>().last_area = Some((self.display, global));
        self.close_others(cx);
        cx.notify();
        if self.mode == Mode::Translate {
            self.inline_translate(cx);
        }
    }

    fn cancel_inline(&mut self, cx: &mut Context<Self>) {
        if let Some(inline) = &mut self.inline
            && inline.is_editing_text()
        {
            inline.finish_text();
            cx.notify();
            return;
        }
        self.inline = None;
        cx.defer(close_all);
    }

    fn inline_copy(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(mut inline) = self.inline.take() else { return };
        inline.finish_text();
        let downscale = crate::settings::get(cx).downscale_retina;
        let (pixmap, scale) = inline.export_pixmap(downscale);
        let png = export::encode_png(&pixmap, scale);
        let temp = crate::editor::write_temp(&png, &crate::settings::get(cx).file_name);
        mac::copy_png(&png, temp.as_deref());
        cx.defer(close_all);
    }

    fn inline_save(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(mut inline) = self.inline.take() else { return };
        inline.finish_text();
        let downscale = crate::settings::get(cx).downscale_retina;
        let (pixmap, scale) = inline.export_pixmap(downscale);
        let path = crate::settings::get(cx).save_path();
        let format = crate::settings::get(cx).save_format;
        cx.defer(close_all);
        cx.spawn(async move |_, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let (bytes, ext) = export::for_save(&pixmap, scale, format);
                    let path = path.with_extension(ext);
                    if let Some(dir) = path.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
                    mac::mark_screenshot(&path);
                    Ok::<_, String>(path)
                })
                .await;
            cx.update(|cx| match result {
                Ok(path) => crate::toast::saved(path, cx),
                Err(err) => crate::toast::show(tr!("Couldn't save: {err}", err = err), cx),
            });
        })
        .detach();
    }

    fn inline_open_editor(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let Some(mut inline) = self.inline.take() else { return };
        inline.finish_text();
        let (image, scale, objects) = inline.document_parts();
        let doc = crate::editor::document(image, scale, objects);
        cx.defer(move |cx| {
            close_all(cx);
            crate::editor::reopen(doc, cx);
        });
    }

    fn inline_mouse_down(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(inline) = &mut self.inline else { return };
        if !inline.area.contains(&e.position) {
            return;
        }
        window.focus(&self.focus, cx);
        inline.mouse_down(e);
        cx.notify();
    }

    fn inline_mouse_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        if let Some(inline) = &mut self.inline {
            inline.mouse_move(e);
        }
        cx.notify();
    }

    fn inline_mouse_up(&mut self, cx: &mut Context<Self>) {
        if let Some(inline) = &mut self.inline {
            inline.mouse_up();
        }
        cx.notify();
    }

    fn inline_key_down(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(inline) = &mut self.inline else { return false };
        if inline.key_down(e, cx) {
            cx.notify();
            return true;
        }
        if inline.is_editing_text() {
            return false;
        }
        let k = &e.keystroke;
        let cmd = k.modifiers.platform || (!cfg!(target_os = "macos") && k.modifiers.control);
        if cmd {
            match k.key.as_str() {
                "c" => {
                    self.inline_copy(window, cx);
                    return true;
                }
                "s" => {
                    self.inline_save(window, cx);
                    return true;
                }
                "z" => {
                    if let Some(inline) = &mut self.inline {
                        if k.modifiers.shift {
                            inline.redo();
                        } else {
                            inline.undo();
                        }
                    }
                    cx.notify();
                    return true;
                }
                "y" if !cfg!(target_os = "macos") => {
                    if let Some(inline) = &mut self.inline {
                        inline.redo();
                    }
                    cx.notify();
                    return true;
                }
                _ => {}
            }
        }
        if k.key == "enter" {
            self.inline_copy(window, cx);
            return true;
        }
        false
    }

    /// Translates the selection in place: OCR and the API run off the main thread while a scan
    /// percentage animates; the result covers the selection and is included in Copy and Save.
    fn inline_translate(&mut self, cx: &mut Context<Self>) {
        let Some(inline) = self.inline.as_ref() else { return };
        if inline.translating.is_some() {
            return;
        }
        let cfg = crate::translate::Config::load(cx);
        if cfg.key.is_empty() {
            crate::toast::show(tr!("Set a translation API key in Settings"), cx);
            crate::settings_window::open(cx);
            return;
        }
        let chosen = crate::settings::get(cx).ocr_languages.clone();
        let (w, h) = (inline.image.width, inline.image.height);
        let bgra = inline.image.read(inline.image.full());
        if let Some(inline) = self.inline.as_mut() {
            inline.translating = Some(0.02);
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let start = Instant::now();
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let elapsed = start.elapsed().as_secs_f32();
                let stop = this
                    .update(cx, |this, cx| {
                        let Some(inline) = this.inline.as_mut() else { return true };
                        let Some(p) = inline.translating.as_mut() else { return true };
                        *p = 0.02 + 0.90 * (1. - (-elapsed / 2.2).exp());
                        inline.spin = elapsed;
                        cx.notify();
                        false
                    })
                    .unwrap_or(true);
                if stop {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let (tx, rx) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let result: Result<(String, Vec<(f32, f32, f32, f32)>), String> = (|| {
                    let (text, boxes) = crate::ocr::lines_with_boxes(&bgra, w, h, &chosen)?;
                    let translated = crate::translate::translate_text(&text, &cfg)?;
                    Ok((translated, boxes))
                })();
                let _ = tx.send(result);
            });
            let result = rx.await.unwrap_or_else(|_| Err(tr!("The translation service didn't answer").to_string()));
            let _ = this.update(cx, |this, cx| {
                if let Some(inline) = this.inline.as_mut() {
                    inline.translating = None;
                    match result {
                        Ok((text, boxes)) => inline.set_translation(&boxes, &text),
                        Err(err) => crate::toast::show(err, cx),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn inline_record(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if crate::record::is_recording() {
            crate::record::stop(cx);
            return;
        }
        let Some(inline) = self.inline.as_ref() else { return };
        let area = inline.area;
        let region = crate::record::Region {
            display: self.display,
            left: self.origin.0 + area.origin.x.as_f32(),
            top: self.origin.1 + area.origin.y.as_f32(),
            width: area.size.width.as_f32(),
            height: area.size.height.as_f32(),
            scale: self.scale,
        };
        if region.width < 2. || region.height < 2. {
            return;
        }
        cx.defer(move |cx| {
            close_all(cx);
            crate::record::begin_region(region, cx);
        });
    }

    fn render_inline_toolbar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let inline = self.inline.as_ref()?;
        let theme = cx.theme();
        let divider = || div().w(px(1.)).h(px(20.)).mx(px(2.)).bg(theme.border);
        let (props_tool, style) = inline.styled();
        let has_props = props_tool.uses_color() || props_tool.size_range().is_some();
        let show_props = inline.show_props && has_props;
        let mut tools = h_flex().flex_none().items_center().gap(px(2.));
        for &tool in crate::inline::TOOLS.iter() {
            tools = tools.child(
                Button::new(("inline-tool", tool as usize))
                    .icon(Icon::new(crate::inline::tool_icon(tool)))
                    .ghost()
                    .with_size(px(28.))
                    .selected(inline.tool == tool)
                    .tooltip(tool.name())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(inline) = &mut this.inline {
                            if inline.tool == tool && (tool.uses_color() || tool.size_range().is_some()) {
                                inline.show_props = !inline.show_props;
                            } else {
                                inline.set_tool(tool);
                            }
                        }
                        cx.notify();
                    })),
            );
        }
        let action = |id, icon, tip: &'static str| {
            Button::new(id).icon(Icon::new(icon)).ghost().with_size(px(28.)).tooltip(tip)
        };
        let style_dot = div()
            .id("inline-style")
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.radius)
            .cursor_pointer()
            .when(show_props, |d| d.bg(theme.secondary))
            .hover(|s| s.bg(theme.secondary_hover))
            .tooltip(move |window, cx| Tooltip::new(if show_props { tr!("Hide style") } else { tr!("Show style") }).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(inline) = &mut this.inline {
                    inline.show_props = !inline.show_props;
                }
                cx.notify();
            }))
            .child(div().size(px(14.)).rounded_full().bg(rgb(style.color)).border_1().border_color(theme.foreground));
        let top_row = h_flex()
            .items_center()
            .gap(px(2.))
            .px(px(6.))
            .py(px(5.))
            .rounded(px(12.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .shadow_lg()
            .child(tools)
            .when(has_props, |d| d.child(divider()).child(style_dot))
            .child(divider())
            .child(action("inline-translate", IconName::Languages, tr!("Translate selection")).on_click(cx.listener(
                |this, _, _, cx| this.inline_translate(cx),
            )))
            .child(
                Button::new("inline-record")
                    .icon(Icon::new(if crate::record::is_recording() { IconName::CircleStop } else { IconName::Video }).text_color(hsla(0., 0.82, 0.55, 1.)))
                    .ghost()
                    .with_size(px(28.))
                    .tooltip(if crate::record::is_recording() { tr!("Stop recording") } else { tr!("Start recording") })
                    .on_click(cx.listener(|this, _, window, cx| this.inline_record(window, cx))),
            )
            .child(action("inline-undo", IconName::Undo2, tr!("Undo")).on_click(cx.listener(|this, _, _, cx| {
                if let Some(inline) = &mut this.inline {
                    inline.undo();
                }
                cx.notify();
            })))
            .child(action("inline-redo", IconName::Redo2, tr!("Redo")).on_click(cx.listener(|this, _, _, cx| {
                if let Some(inline) = &mut this.inline {
                    inline.redo();
                }
                cx.notify();
            })))
            .child(divider())
            .child(action("inline-editor", IconName::Pen, tr!("Open in editor")).on_click(cx.listener(
                |this, _, window, cx| this.inline_open_editor(window, cx),
            )))
            .child(action("inline-save", IconName::Download, tr!("Save")).on_click(cx.listener(
                |this, _, window, cx| this.inline_save(window, cx),
            )))
            .child(action("inline-copy", IconName::Check, tr!("Copy and close")).on_click(cx.listener(
                |this, _, window, cx| this.inline_copy(window, cx),
            )))
            .child(action("inline-close", IconName::X, tr!("Cancel")).on_click(cx.listener(|this, _, _window, cx| {
                this.cancel_inline(cx);
            })));

        let props = show_props.then(|| {
            let mut row = h_flex().items_center().gap(px(8.));
            if let Some((lo, hi, _)) = props_tool.size_range() {
                let mid = lo + (hi - lo) * 0.5;
                for (i, (d, value)) in [(7., lo), (11., mid), (16., hi)].into_iter().enumerate() {
                    let selected = (style.size - value).abs() < 0.01;
                    row = row.child(
                        div()
                            .id(("inline-size", i))
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(theme.secondary_hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(inline) = &mut this.inline {
                                    inline.set_size(value);
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .size(px(d))
                                    .rounded_full()
                                    .bg(if selected { theme.foreground } else { theme.muted_foreground }),
                            ),
                    );
                }
                if props_tool.uses_color() {
                    row = row.child(divider());
                }
            }
            if props_tool.uses_color() {
            let palette: &[u32] = if props_tool == Tool::Highlighter { &doc::HIGHLIGHTS } else { &doc::PALETTE };
            for (i, &color) in palette.iter().enumerate() {
                    let selected = style.color == color;
                    row = row.child(
                        div()
                            .id(("inline-color", i))
                            .size(px(18.))
                            .flex_none()
                            .rounded(px(5.))
                            .bg(rgb(color))
                            .border_1()
                            .border_color(if selected { theme.foreground } else { theme.border })
                            .when(selected, |d| d.border_2())
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(inline) = &mut this.inline {
                                    inline.set_color(color);
                                }
                                cx.notify();
                            })),
                    );
                }
            }
            h_flex()
                .items_center()
                .px(px(10.))
                .py(px(6.))
                .rounded(px(12.))
                .bg(theme.popover)
                .border_1()
                .border_color(theme.border)
                .shadow_lg()
                .child(row)
        });

        let w = 620f32.min(self.size.0 - 16.).max(260.);
        let h = if show_props { 92. } else { 46. };
        let left = inline.area.origin.x.as_f32().min(self.size.0 - w - 8.).max(8.);
        let top = if inline.area.bottom().as_f32() + 8. + h <= self.size.1 {
            inline.area.bottom().as_f32() + 8.
        } else {
            (inline.area.origin.y.as_f32() - 8. - h).max(8.)
        };
        Some(
            v_flex()
                .absolute()
                .left(px(left))
                .top(px(top))
                .items_start()
                .gap(px(4.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(top_row)
                .when_some(props, |d, props| d.child(props))
                .into_any_element(),
        )
    }

    /// The window under the cursor, in this display's local points.
    fn target(&self) -> Option<(&WindowInfo, Bounds<Pixels>)> {
        let c = self.cursor?;
        let (gx, gy) = (self.origin.0 + c.x.as_f32(), self.origin.1 + c.y.as_f32());
        let under: Vec<_> = self
            .targets
            .iter()
            .filter(|w| {
                let (x, y, ww, hh) = w.frame;
                gx >= x && gx < x + ww && gy >= y && gy < y + hh
            })
            .collect();
        let w = *under.get(self.skip % under.len().max(1))?;
        let (x, y, ww, hh) = w.frame;
        Some((w, Bounds::new(point(px(x - self.origin.0), px(y - self.origin.1)), size(px(ww), px(hh)))))
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        if self.picking {
            return self.finish_window(cx);
        }
        let Some(sel) = self.selection() else { return };
        let (x, y, w, h) = (sel.origin.x.as_f32(), sel.origin.y.as_f32(), sel.size.width.as_f32(), sel.size.height.as_f32());
        if w < 2. || h < 2. {
            // One capture does both: a click without a drag grabs the window under the pointer.
            if matches!(self.mode, Mode::Area | Mode::Record) && self.inline.is_none() && self.target().is_some() {
                return self.finish_window(cx);
            }
            self.drag = None;
            cx.notify();
            return;
        }
        if self.inline_enabled && matches!(self.mode, Mode::Area | Mode::Translate | Mode::Record) && self.image.is_some() {
            return self.start_inline(cx);
        }
        let (display, mode, s) = (self.display, self.mode, self.scale);
        let global = (self.origin.0 + x, self.origin.1 + y, w, h);
        let frozen = self.image.as_ref().map(|image| {
            let px = |v: f32| (v * s).round().max(0.) as u32;
            let (px_x, px_y) = (px(x).min(image.width - 1), px(y).min(image.height - 1));
            let rect = PxRect { x: px_x, y: px_y, w: px(w).min(image.width - px_x), h: px(h).min(image.height - px_y) };
            mac::Shot { display, width: rect.w, height: rect.h, scale: s, bgra: image.read(rect) }
        });
        // App-level defer: a window can't be updated from inside its own `window.defer`.
        cx.defer(move |cx| {
            let add_to = cx.global_mut::<Session>().add_to.take();
            close_all(cx);
            if let Mode::Scroll { up } = mode {
                return crate::scrolling::start(global, display, up, cx);
            }
            match frozen {
                Some(shot) => finish_area(mode, global, shot, add_to, cx),
                None => crate::work(cx, async move |cx| {
                    // Lets the window server drop the overlay before the frame is taken.
                    let settle = if cfg!(target_os = "macos") { 40 } else { 120 };
                    cx.background_executor().timer(Duration::from_millis(settle)).await;
                    let Some(shot) = mac::capture_area(display, global).await else {
                        return cx.update(|cx| crate::toast::show(tr!("Couldn't capture the screen"), cx));
                    };
                    cx.update(|cx| finish_area(mode, global, shot, add_to, cx));
                }),
            }
        });
    }

    fn finish_window(&mut self, cx: &mut Context<Self>) {
        let Some((id, bounds)) = self.target().map(|(w, b)| (w.id, b)) else { return };
        // A click on a window is just a selection of it: annotate in place, like an area.
        if self.inline_enabled && matches!(self.mode, Mode::Area | Mode::Translate | Mode::Record) && self.image.is_some() {
            return self.start_inline_at(bounds, cx);
        }
        let (background, color) = crate::window_style(cx);
        cx.defer(move |cx| {
            let add_to = cx.global_mut::<Session>().add_to.take();
            close_all(cx);
            crate::work(cx, async move |cx| {
                let shot = crate::window_capture::capture(id, background, color).await;
                cx.update(|cx| match shot {
                    Some(shot) => hand_over(shot, add_to, cx),
                    None => crate::toast::show(tr!("Couldn't capture that window"), cx),
                });
            });
        });
    }
}

/// `area` is where the shot was taken, in global points.
fn finish_area(mode: Mode, area: (f32, f32, f32, f32), shot: mac::Shot, add_to: Option<AnyWindowHandle>, cx: &mut App) {
    if mode == Mode::Text {
        return crate::ocr::recognize_and_copy(shot.bgra, shot.width, shot.height, cx);
    }
    cx.global_mut::<Session>().last_area = Some((shot.display, area));
    hand_over(shot, add_to, cx);
}

fn hand_over(shot: mac::Shot, add_to: Option<AnyWindowHandle>, cx: &mut App) {
    match add_to {
        Some(editor) => {
            let image = TiledImage::from_bgra(shot.width, shot.height, &shot.bgra);
            crate::editor::add_capture(editor, image, shot.scale, cx)
        }
        None => crate::deliver_shot(shot, cx),
    }
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for image in self.stale.drain(..) {
            let _ = window.drop_image(image);
        }
        let tiles: Vec<(PxRect, Arc<RenderImage>)> =
            self.image.iter().flat_map(|image| image.tiles().map(|(r, t)| (r, t.clone()))).collect();
        let scale = self.scale;
        let picking = self.picking;
        let blank = self.blank;
        let inline = self.inline.clone();
        let inline_area = inline.as_ref().map(|i| i.area);
        // One capture does both: hovering previews the window a click would grab.
        let hover_window = (matches!(self.mode, Mode::Area | Mode::Record) && !picking && self.drag.is_none() && inline.is_none() && !blank)
            .then(|| self.target().map(|(_, b)| b))
            .flatten();
        let window_hover = picking || hover_window.is_some();
        let selection = if let Some(area) = inline_area {
            Some(area)
        } else if picking {
            self.target().map(|(_, b)| b)
        } else if let Some(b) = hover_window {
            Some(b)
        } else {
            self.selection()
        };
        let cursor = self.cursor;
        let first_paint = self.first_paint.clone();
        let editing = inline.as_ref().is_some_and(|i| i.is_editing_text());
        let text_input = editing.then(|| (cx.entity(), self.focus.clone()));
        let zoom = self.zoom.as_ref().map(|zoom| (zoom.area, zoom.image.clone()));
        // Where things are drawn: display points, magnified while zoomed.
        let anchor = self.zoom.as_ref().map(|zoom| zoom.anchor);
        let place = move |p: Point<Pixels>| anchor.map_or(p, |anchor| shown(anchor, p));

        let label = match (window_hover, selection, cursor) {
            (true, _, Some(c)) => self.target().map(|(w, _)| {
                let name = if w.title.is_empty() { w.app.clone() } else { format!("{} — {}", w.app, w.title) };
                (c, name)
            }),
            _ => None,
        };
        let numbers = match (picking, selection, cursor) {
            (false, Some(sel), Some(_)) => Some([sel.size.width, sel.size.height]),
            (false, None, Some(c)) => Some([c.x, c.y]),
            _ => None,
        }
        .map(|n| n.map(|v| v.as_f32().round() as i32))
        .filter(|_| inline.is_none() && !window_hover);
        // Without the system's screenshot cursor, the numbers it would carry go by the pointer.
        let label = label.or_else(|| match (mac::has_screenshot_cursor(), numbers, cursor) {
            (false, Some([a, b]), Some(c)) => Some((c, format!("{a}\n{b}"))),
            _ => None,
        });
        let label = label.filter(|_| !blank && inline.is_none()).map(|(c, text)| (place(c), text));
        let hint = match self.mode {
            Mode::Text => Some(tr!("Select text or a QR code")),
            Mode::Translate => Some(tr!("Select text to translate")),
            Mode::Scroll { .. } if crate::settings::get(cx).scroll_manual => Some(tr!("Select the area, then scroll it slowly · Esc stops")),
            Mode::Scroll { .. } => Some(tr!("Select the area to scroll · Hands off the mouse until it stops · Esc stops")),
            Mode::Window => Some(tr!("Click a window · Tab for the one behind · Space for an area")),
            Mode::Area | Mode::Record => None,
        }
        .filter(|_| !blank && inline.is_none());

        div()
            .track_focus(&self.focus)
            .size_full()
            .relative()
            // GPUI's cursor only when the system's is missing: setting one makes GPUI rebuild
            // the cursor rects, which would drop the system cursor put in at paint.
            .when(!mac::has_screenshot_cursor(), |d| {
                d.cursor(if window_hover { CursorStyle::PointingHand } else { CursorStyle::Crosshair })
            })
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if this.inline.is_some() {
                    if this.inline_key_down(e, window, cx) {
                        cx.stop_propagation();
                    }
                    return;
                }
                // A point, or a pixel with Option.
                let step = if e.keystroke.modifiers.alt { 1. / window.scale_factor() } else { 1. };
                match e.keystroke.key.as_str() {
                    "tab" if this.picking && this.press(TAB, cx) => {
                        this.skip += 1;
                        cx.notify();
                    }
                    "left" => this.nudge(LEFT, -step, 0., cx),
                    "right" => this.nudge(RIGHT, step, 0., cx),
                    "up" => this.nudge(UP, 0., -step, cx),
                    "down" => this.nudge(DOWN, 0., step, cx),
                    "space" if this.press(SPACE, cx) => {
                        if this.drag.is_none() && matches!(this.mode, Mode::Area | Mode::Record | Mode::Window) {
                            this.picking = !this.picking;
                            this.skip = 0;
                        }
                        this.refresh(cx);
                    }
                    // The key itself rather than its letter, so it works in every keyboard layout.
                    _ if !this.picking && mac::key_pressed(Z) && this.press(Z, cx) => {
                        this.cursor.get_or_insert(window.mouse_position());
                        this.zoom_in(cx)
                    }
                    _ => {}
                }
            }))
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.defer(close_all))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    if this.inline.is_some() {
                        return this.inline_mouse_down(e, window, cx);
                    }
                    this.modifiers = e.modifiers;
                    let at = this.aimed(e.position);
                    if !this.picking {
                        this.drag = Some(Drag::new(at));
                    }
                    this.track(at, cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| {
                // Keys go to the key window, so it follows the pointer across displays.
                if !window.is_window_active() {
                    mac::make_key(window);
                }
                if this.inline.is_some() {
                    return this.inline_mouse_move(e, cx);
                }
                this.modifiers = e.modifiers;
                this.track(this.aimed(e.position), cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, e: &MouseUpEvent, _, cx| {
                    if this.inline.is_some() {
                        return this.inline_mouse_up(cx);
                    }
                    this.track(this.aimed(e.position), cx);
                    this.finish(cx);
                }),
            )
            .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, cx| {
                if let Some(inline) = &mut this.inline {
                    inline.modifiers_changed(e.modifiers);
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        if let Some((entity, focus)) = text_input.clone() {
                            window.handle_input(&focus, ElementInputHandler::new(bounds, entity), cx);
                        }
                        mac::set_screenshot_cursor(window, picking, numbers);
                        let zoomed = zoom.is_some();
                        match zoom {
                            Some((area, image)) => {
                                let b = Bounds::from_corners(place(area.origin), place(area.bottom_right()));
                                let _ = window.paint_image(b, b, Corners::default(), image, 0, false);
                            }
                            None => {
                                for (r, tile) in tiles {
                                    let b = Bounds::new(
                                        point(px(r.x as f32 / scale), px(r.y as f32 / scale)),
                                        size(px(r.w as f32 / scale), px(r.h as f32 / scale)),
                                    );
                                    let _ = window.paint_image(b, b, Corners::default(), tile, 0, false);
                                }
                            }
                        }
                        if let Some(inline) = &inline {
                            let area = inline.area;
                            let (l, t, r, b) = (area.left(), area.top(), area.right(), area.bottom());
                            let (bl, bt, br, bb) = (bounds.left(), bounds.top(), bounds.right(), bounds.bottom());
                            let dim = hsla(0., 0., 0., 0.42);
                            for rect in [
                                Bounds::from_corners(point(bl, bt), point(br, t)),
                                Bounds::from_corners(point(bl, b), point(br, bb)),
                                Bounds::from_corners(point(bl, t), point(l, b)),
                                Bounds::from_corners(point(r, t), point(br, b)),
                            ] {
                                window.paint_quad(fill(rect, dim));
                            }
                            let view = inline.view();
                            let clip = view.rect(R::new(0., 0., inline.image.width as f32, inline.image.height as f32));
                            window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                                inline.paint(window, cx, view);
                            });
                            window.paint_quad(outline(
                                Bounds::from_corners(point(l, t), point(r, b)).dilate(px(0.5)),
                                hsla(0., 0., 0.1, 0.8),
                                BorderStyle::Solid,
                            ));
                        } else if let Some(sel) = selection.filter(|_| !blank) {
                            let b = Bounds::from_corners(place(sel.origin), place(sel.bottom_right()));
                            let tint = if window_hover { hsla(0.58, 0.9, 0.6, 0.3) } else { hsla(0., 0., 0.5, 0.2) };
                            window.paint_quad(fill(b, tint));
                            if window_hover {
                                window.paint_quad(outline(b, hsla(0.58, 0.9, 0.45, 0.9), BorderStyle::Solid));
                            }
                        }
                        // The pointer sits between pixels while zoomed; the lines show the edge it aims at.
                        if let Some(c) = cursor.filter(|_| zoomed && !picking).map(place) {
                            let view = window.viewport_size();
                            for (shift, shade) in [(-0.5, 0.), (0., 1.)] {
                                let color = hsla(0., 0., shade, 0.6);
                                window.paint_quad(fill(Bounds::new(point(c.x + px(shift), px(0.)), size(px(0.5), view.height)), color));
                                window.paint_quad(fill(Bounds::new(point(px(0.), c.y + px(shift)), size(view.width, px(0.5))), color));
                            }
                        }
                        if let Some(at) = first_paint.take() {
                            eprintln!("jexo: hotkey → overlay painted in {} ms", at.elapsed().as_millis());
                        }
                    },
                )
                .size_full(),
            )
            .children(self.render_inline_toolbar(cx))
            .children(hint.map(|hint| {
                div().absolute().top(px(48.)).w_full().flex().justify_center().child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(hsla(0., 0., 0.08, 0.82))
                        .text_color(hsla(0., 0., 1., 0.95))
                        .text_sm()
                        .child(hint),
                )
            }))
            .children(label.map(|(c, text)| {
                div()
                    .absolute()
                    .left(c.x + px(14.))
                    .top(c.y + px(14.))
                    .px_1p5()
                    .py(px(2.))
                    .rounded(cx.theme().radius)
                    .bg(hsla(0., 0., 0.08, 0.72))
                    .text_color(hsla(0., 0., 1., 0.95))
                    .text_xs()
                    .line_height(px(14.))
                    .font_family(cx.theme().mono_font_family.clone())
                    .children(text.lines().map(|l| div().child(l.to_string())).collect::<Vec<_>>())
            }))
    }
}

impl EntityInputHandler for Overlay {
    fn text_for_range(&mut self, range: std::ops::Range<usize>, adjusted: &mut Option<std::ops::Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        self.inline.as_mut().and_then(|inline| inline.text_for_range(range, adjusted))
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        self.inline.as_mut().and_then(|inline| inline.selected_text_range())
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<std::ops::Range<usize>> {
        self.inline.as_ref().and_then(|inline| inline.marked_text_range())
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(inline) = &mut self.inline {
            inline.unmark_text();
        }
    }

    fn replace_text_in_range(&mut self, range: Option<std::ops::Range<usize>>, new: &str, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(inline) = &mut self.inline {
            inline.replace_text_in_range(range, new);
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<std::ops::Range<usize>>,
        new: &str,
        new_selected: Option<std::ops::Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(inline) = &mut self.inline {
            inline.replace_and_mark_text_in_range(range, new, new_selected);
        }
        cx.notify();
    }

    fn bounds_for_range(&mut self, range: std::ops::Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        self.inline.as_ref().and_then(|inline| inline.bounds_for_range(range))
    }

    fn character_index_for_point(&mut self, point: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        self.inline.as_ref().and_then(|inline| inline.character_index_for_point(point))
    }
}

/// A selection drag: `anchor` stays put and `corner` follows the cursor.
#[derive(Clone, Copy, Debug)]
struct Drag {
    anchor: Point<Pixels>,
    corner: Point<Pixels>,
    cursor: Point<Pixels>,
    lock: Lock,
    /// Set while Option is held: the selection grows around it.
    center: Option<Point<Pixels>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lock {
    Off,
    /// Shift is down but the cursor hasn't shown which way it is going yet.
    Pending(Point<Pixels>),
    /// Only this axis follows the cursor.
    X,
    Y,
}

impl Drag {
    fn new(at: Point<Pixels>) -> Self {
        Self { anchor: at, corner: at, cursor: at, lock: Lock::Off, center: None }
    }

    fn update(&mut self, cursor: Point<Pixels>, space: bool, shift: bool, alt: bool) {
        let d = cursor - self.cursor;
        self.cursor = cursor;
        if space {
            self.anchor += d;
            self.corner += d;
            self.center = self.center.map(|c| c + d);
            if let Lock::Pending(p) = &mut self.lock {
                *p += d;
            }
            return;
        }
        self.lock = match (shift, self.lock) {
            (false, _) => Lock::Off,
            (true, Lock::Off) => Lock::Pending(cursor),
            (true, Lock::Pending(p)) => {
                let (dx, dy) = ((cursor.x - p.x).abs(), (cursor.y - p.y).abs());
                match dx.max(dy) < px(3.) {
                    true => Lock::Pending(p),
                    false if dx >= dy => Lock::X,
                    false => Lock::Y,
                }
            }
            (true, lock) => lock,
        };
        self.corner = match self.lock {
            Lock::Off => cursor,
            Lock::Pending(_) => self.corner,
            Lock::X => point(cursor.x, self.corner.y),
            Lock::Y => point(self.corner.x, cursor.y),
        };
        self.center = match (alt, self.center) {
            (false, _) => None,
            (true, None) => Some(point((self.anchor.x + self.corner.x) / 2., (self.anchor.y + self.corner.y) / 2.)),
            (true, c) => c,
        };
        if let Some(c) = self.center {
            self.anchor = point(c.x * 2. - self.corner.x, c.y * 2. - self.corner.y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Drag, aim, magnify, shown};
    use gpui_kit::{Pixels, Point, point, px};

    #[test]
    fn a_zoomed_pointer_aims_at_pixel_edges_and_back() {
        let anchor = p(100., 50.);
        assert_eq!(aim(anchor, anchor, 2.), anchor);
        // 23 points right of the anchor is 2.3 magnified, on a half-point pixel grid.
        assert_eq!(aim(anchor, p(123., 50.), 2.), p(102.5, 50.));
        assert_eq!(aim(anchor, shown(anchor, p(97.5, 61.)), 2.), p(97.5, 61.));
    }

    #[test]
    fn magnify_repeats_each_pixel() {
        let bgra = [1, 1, 1, 1, 2, 2, 2, 2];
        let row = [1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2];
        assert_eq!(magnify(&bgra, 2, 2), [row, row].concat());
    }

    fn p(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    #[test]
    fn space_moves_the_whole_selection() {
        let mut d = Drag::new(p(10., 10.));
        d.update(p(50., 30.), false, false, false);
        d.update(p(70., 40.), true, false, false);
        assert_eq!((d.anchor, d.corner), (p(30., 20.), p(70., 40.)));
        d.update(p(80., 40.), false, false, false);
        assert_eq!((d.anchor, d.corner), (p(30., 20.), p(80., 40.)));
    }

    #[test]
    fn shift_locks_the_axis_moved_least() {
        let mut d = Drag::new(p(0., 0.));
        d.update(p(50., 50.), false, false, false);
        d.update(p(51., 50.), false, true, false);
        d.update(p(70., 52.), false, true, false);
        assert_eq!(d.corner, p(70., 50.));
        d.update(p(90., 80.), false, true, false);
        assert_eq!(d.corner, p(90., 50.));
        d.update(p(90., 80.), false, false, false);
        assert_eq!(d.corner, p(90., 80.));
    }

    #[test]
    fn option_grows_from_the_center() {
        let mut d = Drag::new(p(0., 0.));
        d.update(p(40., 20.), false, false, false);
        d.update(p(40., 20.), false, false, true);
        assert_eq!((d.anchor, d.corner), (p(0., 0.), p(40., 20.)));
        d.update(p(50., 30.), false, false, true);
        assert_eq!((d.anchor, d.corner), (p(-10., -10.), p(50., 30.)));
        d.update(p(60., 30.), false, false, false);
        assert_eq!((d.anchor, d.corner), (p(-10., -10.), p(60., 30.)));
    }
}
