//! Renders the document to pixels with tiny-skia, from the same primitives the
//! screen painter uses.

use std::path::PathBuf;

use tiny_skia::{
    BlendMode, FillRule, FilterQuality, IntSize, LineCap, LineJoin, Mask, Paint, PathBuilder, Pattern, Pixmap,
    PixmapPaint, Rect, SpreadMode, Stroke, StrokeDash, Transform,
};

use crate::doc::{Ctx, LINE_HEIGHT, Object, Prim, R, Seg, scene};
use crate::pixels;
use crate::settings::SaveFormat;
use crate::tiled::{PxRect, TiledImage};

pub struct Scene<'a> {
    pub image: &'a TiledImage,
    pub crop: PxRect,
    pub canvas: R,
    /// Fill for canvas area outside the image; `None` is transparent.
    pub fill: Option<u32>,
    pub objects: &'a [Object],
    pub cx: &'a Ctx<'a>,
}

pub fn render(s: &Scene) -> Pixmap {
    let c = s.canvas.round_out();
    let (w, h) = (c.w.max(1.) as u32, c.h.max(1.) as u32);
    let base = bgra_pixmap(s.crop.w, s.crop.h, s.image.read(s.crop)).expect("crop size");
    let (bx, by) = (s.crop.x as f32 - c.x, s.crop.y as f32 - c.y);
    let mut pixmap = if bx == 0. && by == 0. && w == s.crop.w && h == s.crop.h {
        base
    } else {
        let mut canvas = Pixmap::new(w, h).expect("canvas size");
        if let Some(fill) = s.fill {
            canvas.fill(color(fill, 1.));
        }
        canvas.draw_pixmap(
            bx as i32,
            by as i32,
            base.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        canvas
    };
    let t = Transform::from_translate(-c.x, -c.y);
    for prim in scene(s.objects, s.cx, c) {
        draw(&mut pixmap, &prim, s.image, t, c);
    }
    pixmap
}

fn color(rgb: u32, alpha: f32) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
        (alpha * 255.).round() as u8,
    )
}

pub fn path(segs: &[Seg]) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    for s in segs {
        match *s {
            Seg::M(p) => pb.move_to(p.0, p.1),
            Seg::L(p) => pb.line_to(p.0, p.1),
            Seg::Q(c, p) => pb.quad_to(c.0, c.1, p.0, p.1),
            Seg::C(a, b, p) => pb.cubic_to(a.0, a.1, b.0, b.1, p.0, p.1),
            Seg::Z => pb.close(),
        }
    }
    pb.finish()
}

fn marker(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

/// What a highlighter shows on screen: the pixels under its stroke multiplied by its
/// color, transparent elsewhere. Export multiplies in place instead; both draw
/// highlighters first, so the results match.
pub fn highlight_patch(image: &TiledImage, fill: Option<u32>, segs: &[Seg], width: f32, c: u32, rect: R) -> Option<pixels::Patch> {
    let r = rect.round_out();
    let (w, h) = (r.w as u32, r.h as u32);
    let mut pm = Pixmap::new(w, h)?;
    if let Some(f) = fill {
        pm.fill(color(f, 1.));
    }
    if let Some(src) = pixels::clamp(image, r)
        && let Some(base) = bgra_pixmap(src.w, src.h, image.read(src))
    {
        let at = (src.x as i32 - r.x as i32, src.y as i32 - r.y as i32);
        pm.draw_pixmap(at.0, at.1, base.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    let mut mask = Mask::new(w, h)?;
    let outline = path(segs)?.stroke(&marker(width), 1.)?;
    mask.fill_path(&outline, FillRule::Winding, true, Transform::from_translate(-r.x, -r.y));
    let mut paint = Paint::default();
    paint.set_color(color(c, 1.));
    paint.blend_mode = BlendMode::Multiply;
    pm.fill_rect(Rect::from_xywh(0., 0., w as f32, h as f32)?, &paint, Transform::identity(), None);
    let mut bgra = pm.take();
    for (px, &a) in bgra.chunks_exact_mut(4).zip(mask.data()) {
        px.swap(0, 2);
        for ch in px.iter_mut() {
            *ch = ((*ch as u32 * a as u32 + 127) / 255) as u8;
        }
    }
    Some(pixels::Patch { at: r, w, h, bgra })
}

fn draw(pixmap: &mut Pixmap, prim: &Prim, image: &TiledImage, t: Transform, canvas: R) {
    match prim {
        Prim::Highlight { path: segs, width, color: c, .. } => {
            if let Some(p) = path(segs) {
                let mut paint = Paint::default();
                paint.set_color(color(*c, 1.));
                paint.anti_alias = true;
                paint.blend_mode = BlendMode::Multiply;
                pixmap.stroke_path(&p, &paint, &marker(*width), t, None);
            }
        }
        Prim::Fill {
            path: segs,
            color: c,
            alpha,
        } => {
            if let Some(p) = path(segs) {
                let mut paint = Paint::default();
                paint.set_color(color(*c, *alpha));
                paint.anti_alias = true;
                pixmap.fill_path(&p, &paint, FillRule::EvenOdd, t, None);
            }
        }
        Prim::Stroke {
            path: segs,
            width,
            color: c,
            dash,
        } => {
            if let Some(p) = path(segs) {
                let mut paint = Paint::default();
                paint.set_color(color(*c, 1.));
                paint.anti_alias = true;
                let stroke = Stroke {
                    width: *width,
                    line_cap: if dash.is_some() {
                        LineCap::Butt
                    } else {
                        LineCap::Round
                    },
                    line_join: LineJoin::Round,
                    dash: dash.and_then(|d| StrokeDash::new(vec![d, d * 0.75], 0.)),
                    ..Stroke::default()
                };
                pixmap.stroke_path(&p, &paint, &stroke, t, None);
            }
        }
        Prim::Text {
            at,
            text,
            size,
            color: c,
            bold,
        } => {
            if let Some((w, h, rgba)) = crate::mac::text_image(text, *size, LINE_HEIGHT, *c, *bold)
                && let Some(img) = Pixmap::from_vec(rgba, IntSize::from_wh(w, h).expect("size"))
            {
                pixmap.draw_pixmap(
                    0,
                    0,
                    img.as_ref(),
                    &PixmapPaint::default(),
                    t.pre_translate(at.0, at.1),
                    None,
                );
            }
        }
        Prim::Image { src, rect, radius, alpha, .. } => {
            let (Some(img), Some(p)) = (bgra_pixmap(src.0.w, src.0.h, src.0.bgra.clone()), path(&crate::doc::rect_path(*rect, *radius))) else {
                return;
            };
            let fit = Transform::from_row(rect.w / src.0.w as f32, 0., 0., rect.h / src.0.h as f32, rect.x, rect.y);
            let mut paint = Paint::default();
            paint.anti_alias = true;
            paint.shader = Pattern::new(img.as_ref(), SpreadMode::Pad, FilterQuality::Bicubic, *alpha, fit);
            pixmap.fill_path(&p, &paint, FillRule::Winding, t, None);
        }
        Prim::Pixels { op, rect, .. } => {
            if let Some(patch) = pixels::patch(image, *op, *rect)
                && let Some(img) = bgra_pixmap(patch.w, patch.h, patch.bgra)
            {
                pixmap.draw_pixmap(
                    (patch.at.x - canvas.x).round() as i32,
                    (patch.at.y - canvas.y).round() as i32,
                    img.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
        }
    }
}

/// Fast PNG: the capture-to-clipboard loop is dominated by encoding.
pub fn encode_png(pixmap: &Pixmap, scale: f32) -> Vec<u8> {
    let (rgba, _) = straight(pixmap);
    png_bytes(pixmap.width(), pixmap.height(), &rgba, png::ColorType::Rgba, scale, png::Compression::Fast)
}

/// The pixels with straight alpha, as encoders take them, and whether all are opaque.
fn straight(pixmap: &Pixmap) -> (Vec<u8>, bool) {
    let mut data = pixmap.data().to_vec();
    let opaque = data.chunks_exact(4).all(|p| p[3] == 255);
    if !opaque {
        for p in data.chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut p[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }
    (data, opaque)
}

/// The density records pixels per point (72 dpi each), as macOS screenshots do.
fn png_bytes(w: u32, h: u32, data: &[u8], color: png::ColorType, scale: f32, compression: png::Compression) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(compression);
    let ppm = (2834.6 * scale).round() as u32;
    encoder.set_pixel_dims(Some(png::PixelDimensions { xppu: ppm, yppu: ppm, unit: png::Unit::Meter }));
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(data);
    }
    out
}

/// Lossless, from libwebp at cwebp's `-z 2`: more effort takes longer for the same size.
fn webp_bytes(rgba: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut config = webp::WebPConfig::new().ok()?;
    // Without `exact` libwebp rewrites the color under fully transparent pixels.
    (config.lossless, config.exact, config.method, config.quality) = (1, 1, 2, 25.);
    let fits = w.max(h) <= 16383;
    fits.then(|| webp::Encoder::from_rgba(rgba, w, h).encode_advanced(&config).ok()).flatten().map(|webp| webp.to_vec())
}

/// rav1e holds about 32 MB per megapixel while it encodes, so a long scrolling capture would take gigabytes.
const AVIF_MAX_PIXELS: u32 = 24_000_000;

/// What Save writes, and its extension. An image the chosen format can't hold stays PNG:
/// transparency and sides past 65535 for JPEG, sides past 16383 for WebP.
pub fn for_save(pixmap: &Pixmap, scale: f32, format: SaveFormat) -> (Vec<u8>, &'static str) {
    use image::ImageEncoder;
    use image::codecs::{avif::AvifEncoder, jpeg};
    let (w, h) = (pixmap.width(), pixmap.height());
    let (rgba, opaque) = straight(pixmap);
    let mut out = Vec::new();
    match format {
        SaveFormat::WebP => {
            if let Some(webp) = webp_bytes(&rgba, w, h) {
                return (webp, "webp");
            }
        }
        // Speed 8 of 10: slower speeds no longer shrink a screenshot, and 10 writes it half again as large.
        SaveFormat::Avif
            if w.saturating_mul(h) <= AVIF_MAX_PIXELS
                && AvifEncoder::new_with_speed_quality(&mut out, 8, 80).write_image(&rgba, w, h, image::ExtendedColorType::Rgba8).is_ok() =>
        {
            return (out, "avif");
        }
        _ => {}
    }
    let jpeg = format == SaveFormat::Jpeg && w < 65535 && h < 65535;
    if !opaque && !jpeg {
        return (png_bytes(w, h, &rgba, png::ColorType::Rgba, scale, png::Compression::Balanced), "png");
    }
    // A JPEG that was asked for by name shows transparency as white.
    let over_white = |c: u8, a: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32) + 127) / 255) as u8;
    let rgb: Vec<u8> = match opaque {
        true => rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
        false => rgba.chunks_exact(4).flat_map(|p| [over_white(p[0], p[3]), over_white(p[1], p[3]), over_white(p[2], p[3])]).collect(),
    };
    let encode_jpeg = || {
        let mut out = Vec::new();
        let mut encoder = jpeg::JpegEncoder::new_with_quality(&mut out, 92);
        encoder.set_pixel_density(jpeg::PixelDensity::dpi((72. * scale).round() as u16));
        encoder.encode(&rgb, w, h, image::ExtendedColorType::Rgb8).is_ok().then_some(out)
    };
    if jpeg && let Some(out) = encode_jpeg() {
        return (out, "jpeg");
    }
    // A fast PNG is twice the size, and loses to JPEG even on UI screenshots.
    let png = png_bytes(w, h, &rgb, png::ColorType::Rgb, scale, png::Compression::Balanced);
    if format == SaveFormat::Auto && w < 65535 && h < 65535 && let Some(out) = encode_jpeg().filter(|out| out.len() < png.len()) {
        return (out, "jpeg");
    }
    (png, "png")
}

/// The format an extension typed into Save As asks for.
pub fn format_for(extension: &str) -> Option<SaveFormat> {
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some(SaveFormat::Png),
        "jpg" | "jpeg" => Some(SaveFormat::Jpeg),
        "webp" => Some(SaveFormat::WebP),
        "avif" => Some(SaveFormat::Avif),
        _ => None,
    }
}

/// Saves an unedited capture, returning the path: the format sets its extension.
pub fn save_capture(image: &TiledImage, scale: f32, path: PathBuf, format: SaveFormat) -> std::io::Result<PathBuf> {
    let pixmap = bgra_pixmap(image.width, image.height, image.read(image.full())).ok_or(std::io::ErrorKind::InvalidInput)?;
    let (bytes, ext) = for_save(&pixmap, scale, format);
    let path = path.with_extension(ext);
    // Not every Linux setup has a Desktop folder.
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, bytes)?;
    crate::mac::mark_screenshot(&path);
    Ok(path)
}

/// "Downscale Retina" output: one pixel per point.
pub fn downscale(pixmap: &Pixmap, scale: f32) -> Pixmap {
    let (w, h) = (
        ((pixmap.width() as f32 / scale).round() as u32).max(1),
        ((pixmap.height() as f32 / scale).round() as u32).max(1),
    );
    let Some(mut out) = Pixmap::new(w, h) else {
        return pixmap.clone();
    };
    let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
    out.draw_pixmap(0, 0, pixmap.as_ref(), &paint, Transform::from_scale(1. / scale, 1. / scale), None);
    out
}

/// Tightly packed BGRA as a PNG; `Pixmap` wants RGBA, so channels swap on the way.
pub fn encode_bgra(w: u32, h: u32, bgra: Vec<u8>, scale: f32) -> Vec<u8> {
    bgra_pixmap(w, h, bgra).map(|pixmap| encode_png(&pixmap, scale)).unwrap_or_default()
}

pub fn bgra_pixmap(w: u32, h: u32, mut bgra: Vec<u8>) -> Option<Pixmap> {
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    IntSize::from_wh(w, h).and_then(|size| Pixmap::from_vec(bgra, size))
}

/// Decodes a PNG or JPEG into tiles plus its pixels-per-point, read from the PNG's
/// density so Retina screenshots reopen at their real size.
pub fn decode(bytes: &[u8]) -> Option<(TiledImage, f32)> {
    let (w, h, bgra, scale) = decode_bgra(bytes)?;
    Some((TiledImage::from_bgra(w, h, &bgra), scale))
}

/// Premultiplied BGRA, as the document keeps its pixels.
pub fn decode_bgra(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>, f32)> {
    if let Some(shot) = decode_tiff(bytes) {
        return Some(shot);
    }
    let (w, h, mut px, scale) = decode_rgba(bytes)?;
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        let a = p[3] as u32;
        if a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    }
    Some((w, h, px, scale))
}

/// Straight-alpha RGBA.
pub fn decode_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>, f32)> {
    decode_png(bytes).or_else(|| {
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        Some((w, h, img.into_raw(), 1.))
    })
}

/// The TIFFs macOS writes for screenshots, as premultiplied BGRA. Other kinds are left to `image`.
fn decode_tiff(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>, f32)> {
    use tiff::decoder::{Decoder, DecodingResult, ifd::Value};
    use tiff::tags::Tag;
    const PREMULTIPLIED: u32 = 1;
    let mut decoder = Decoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = decoder.dimensions().ok()?;
    let alpha = decoder.find_tag(Tag::ExtraSamples).ok()??.into_u32_vec().ok()?;
    if decoder.colortype().ok()? != tiff::ColorType::RGBA(8) || alpha != [PREMULTIPLIED] {
        return None;
    }
    let dpi = match decoder.find_tag(Tag::XResolution).ok()? {
        Some(Value::Rational(n, d)) if d > 0 => n as f32 / d as f32,
        _ => 72.,
    };
    let DecodingResult::U8(mut px) = decoder.read_image().ok()? else { return None };
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some((w, h, px, (dpi / 72.).round().max(1.)))
}

fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>, f32)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let scale = match reader.info().pixel_dims {
        Some(d) if d.unit == png::Unit::Meter && d.xppu > 0 => (d.xppu as f32 / 2834.6).round().max(1.),
        _ => 1.,
    };
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (frame.width, frame.height);
    buf.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some((w, h, rgba, scale))
}

/// An endless GIF cycling through `frames`, each shown for `delay_ms`.
pub fn encode_gif(frames: &[Pixmap], delay_ms: u32) -> Result<Vec<u8>, String> {
    use image::codecs::gif::{GifEncoder, Repeat};
    let mut out = Vec::new();
    {
        // Speed 10 of 30: NeuQuant at full quality takes seconds on a Retina screenshot.
        let mut encoder = GifEncoder::new_with_speed(&mut out, 10);
        encoder.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
        for pixmap in frames {
            let rgba = pixmap.pixels().iter().flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            });
            let image = image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), rgba.collect()).ok_or("bad frame")?;
            let delay = image::Delay::from_numer_denom_ms(delay_ms, 1);
            encoder.encode_frame(image::Frame::from_parts(image, 0, 0, delay)).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixmap(alpha: u8, noisy: bool) -> Pixmap {
        let mut p = Pixmap::new(256, 256).unwrap();
        let mut seed = 1u32;
        for px in p.data_mut().chunks_exact_mut(4) {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let v = if noisy { (seed >> 16) as u8 } else { 200 };
            px.copy_from_slice(&[v.min(alpha), v.min(alpha), v.min(alpha), alpha]);
        }
        p
    }

    #[test]
    fn translucent_pixels_survive_a_round_trip() {
        let premultiplied = [50, 25, 10, 128];
        let png = encode_bgra(1, 1, premultiplied.to_vec(), 1.);
        assert_eq!(decode_bgra(&png).unwrap().2, premultiplied);
    }

    #[test]
    fn screenshot_tiffs_keep_their_pixels_and_density() {
        use tiff::encoder::{Rational, TiffEncoder, colortype::RGBA8};
        use tiff::tags::{ResolutionUnit, Tag};
        let mut file = std::io::Cursor::new(Vec::new());
        let mut encoder = TiffEncoder::new(&mut file).unwrap();
        let mut image = encoder.new_image::<RGBA8>(1, 1).unwrap();
        image.resolution(ResolutionUnit::Inch, Rational { n: 144, d: 1 });
        image.encoder().write_tag(Tag::ExtraSamples, &[1u16][..]).unwrap();
        image.write_data(&[50, 25, 10, 128]).unwrap();
        assert_eq!(decode_bgra(&file.into_inner()), Some((1, 1, vec![10, 25, 50, 128], 2.)));
    }

    #[test]
    fn auto_save_picks_the_smaller_format() {
        let ext = |p: &Pixmap, format| for_save(p, 2., format).1;
        assert_eq!(ext(&pixmap(255, true), SaveFormat::Auto), "jpeg");
        assert_eq!(ext(&pixmap(255, true), SaveFormat::Png), "png");
        assert_eq!(ext(&pixmap(255, false), SaveFormat::Auto), "png");
        assert_eq!(ext(&pixmap(128, true), SaveFormat::Auto), "png");
        assert_eq!(ext(&pixmap(128, true), SaveFormat::Jpeg), "jpeg");
        assert_eq!(format_for("JPG"), Some(SaveFormat::Jpeg));
        assert_eq!(format_for("v2"), None);
    }

    #[test]
    fn saved_files_decode_to_the_same_pixels() {
        let same = |p: &Pixmap, format| {
            let (bytes, _) = for_save(p, 2., format);
            let (w, h, rgba, _) = decode_rgba(&bytes).unwrap();
            (w, h, rgba) == (p.width(), p.height(), straight(p).0)
        };
        for alpha in [255, 128] {
            assert!(same(&pixmap(alpha, true), SaveFormat::Png));
            assert!(same(&pixmap(alpha, true), SaveFormat::WebP));
        }
    }

    #[test]
    fn saving_a_capture_creates_its_folder() {
        let home = std::env::temp_dir().join(format!("jexo-save-{}", std::process::id()));
        let image = TiledImage::from_bgra(2, 2, &[255; 16]);
        let saved = save_capture(&image, 1., home.join("Desktop/shot"), SaveFormat::Png);
        assert_eq!(saved.unwrap(), home.join("Desktop/shot.png"));
        assert!(home.join("Desktop/shot.png").exists());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn each_format_writes_its_own_file() {
        let avif = for_save(&pixmap(128, true), 2., SaveFormat::Avif);
        assert_eq!((avif.1, &avif.0[4..12]), ("avif", &b"ftypavif"[..]));
        assert_eq!(for_save(&pixmap(255, true), 2., SaveFormat::WebP).1, "webp");
        let tall = Pixmap::new(1, 16384).unwrap();
        assert_eq!(for_save(&tall, 1., SaveFormat::WebP).1, "png");
    }
}
