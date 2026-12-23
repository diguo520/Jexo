//! The small annotation editor that lives inside the capture overlay.
//!
//! It shares the document model, painting and export code with the main editor,
//! but keeps its own compact state so the overlay can stay open after a selection.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hasher};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::*;

use crate::doc::{self, Ctx, Handle, Object, P, Part, Prim, R, Shape, Style, Tool};
use crate::paint::{self, View};
use crate::text_edit::{self as te, TextEdit};
use crate::tiled::TiledImage;
use crate::tr;
use crate::{export, mac, pixels};

const HANDLE: f32 = 5.;

/// The tools that make sense without the full editor's canvas and crop controls.
pub const TOOLS: [Tool; 10] = [
    Tool::Select,
    Tool::Arrow,
    Tool::Text,
    Tool::Rect,
    Tool::Oval,
    Tool::Line,
    Tool::Pen,
    Tool::Highlighter,
    Tool::Counter,
    Tool::Redact,
];

#[derive(Clone)]
struct Snapshot {
    objects: Rc<Vec<Object>>,
}

#[derive(Clone)]
enum Drag {
    Create { id: u64, start: P },
    Move { id: u64, part: Part, last: P },
    Handle { id: u64, handle: Handle },
    Text,
}

#[derive(Clone, PartialEq)]
enum Source {
    Pixels(doc::PixelOp, R),
    Highlight(u64),
}

#[derive(Clone)]
struct CachedPatch {
    key: Source,
    at: R,
    image: Arc<RenderImage>,
}

/// One selection's annotations, in the selected image's pixel space.
#[derive(Clone)]
pub struct Inline {
    pub area: Bounds<Pixels>,
    pub image: TiledImage,
    pub scale: f32,
    objects: Rc<Vec<Object>>,
    next_id: u64,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    pending: Option<Snapshot>,
    pub tool: Tool,
    pub styles: BTreeMap<Tool, Style>,
    pub selected: Option<u64>,
    drag: Option<Drag>,
    pub editing: Option<TextEdit>,
    pub cursor: Option<P>,
    pub modifiers: Modifiers,
    /// The style bar (width and colors) opens from the color button and stays closed otherwise.
    pub show_props: bool,
    /// Progress 0..1 while OCR and translation run over the selection.
    pub translating: Option<f32>,
    pub translated: Option<Translated>,
    pub spin: f32,
    patches: Rc<RefCell<HashMap<u64, CachedPatch>>>,
    stale: Rc<RefCell<Vec<Arc<RenderImage>>>>,
}

#[derive(Clone)]
pub struct Translated {
    /// The selection with its original text painted out, so the new text sits on a clean plate.
    pub backdrop: Option<TiledImage>,
    pub lines: Vec<TLine>,
}

#[derive(Clone)]
pub struct TLine {
    pub at: (f32, f32),
    pub size: f32,
    pub text: String,
    pub fg: u32,
}

fn wrap_translation(text: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.lines() {
        let para = para.trim();
        if para.is_empty() {
            continue;
        }
        let mut line = String::new();
        for ch in para.chars() {
            line.push(ch);
            if line.len() == ch.len_utf8() || mac::text_width_render(&line, size, false) <= max_w {
                continue;
            }
            let mut cut = line.len() - ch.len_utf8();
            if !is_cjk(ch) && !ch.is_whitespace()
                && let Some(space) = line[..cut].rfind(' ')
                && space > 0
            {
                cut = space;
            }
            let head = line[..cut].trim_end().to_string();
            let rest = line[cut..].trim_start().to_string();
            if !head.is_empty() {
                out.push(head);
            }
            line = rest;
        }
        if !line.trim().is_empty() {
            out.push(line.trim_end().to_string());
        }
    }
    out
}

fn is_cjk(ch: char) -> bool {
    ch >= '\u{2E80}'
}

fn needs_space(a: char, b: char) -> bool {
    !is_cjk(a) && !is_cjk(b) && !b.is_ascii_punctuation() && a != '-'
}

fn join_lines(lines: &[String]) -> String {
    let mut out = String::new();
    for line in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        if let (Some(a), Some(b)) = (out.chars().last(), line.chars().next())
            && needs_space(a, b)
        {
            out.push(' ');
        }
        out.push_str(line);
    }
    out
}

fn pixel(buf: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
}

fn dist2(a: [u8; 4], b: [u8; 4]) -> u32 {
    let dr = a[2] as i32 - b[2] as i32;
    let dg = a[1] as i32 - b[1] as i32;
    let db = a[0] as i32 - b[0] as i32;
    (2 * dr * dr + 4 * dg * dg + 3 * db * db) as u32
}

fn ring_average(buf: &[u8], w: u32, h: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> [u8; 4] {
    let mut sum = [0u32; 3];
    let mut n = 0u32;
    let mut add = |x: u32, y: u32| {
        if x < w && y < h {
            let p = pixel(buf, w, x, y);
            for c in 0..3 {
                sum[c] += p[c] as u32;
            }
            n += 1;
        }
    };
    for x in x0..x1 {
        if y0 > 0 {
            add(x, y0 - 1);
        }
        if y1 < h {
            add(x, y1);
        }
    }
    for y in y0..y1 {
        if x0 > 0 {
            add(x0 - 1, y);
        }
        if x1 < w {
            add(x1, y);
        }
    }
    if n == 0 {
        return [0, 0, 0, 255];
    }
    [(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255]
}

/// The colour of the glyphs in a text box: the pixels furthest from the local background.
fn text_color(buf: &[u8], w: u32, h: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> u32 {
    let bg = ring_average(buf, w, h, x0, y0, x1, y1);
    let mut samples: Vec<(u32, [u8; 4])> = Vec::with_capacity(((x1 - x0) * (y1 - y0)) as usize);
    for y in y0..y1 {
        let row = if x0 > 0 && x1 < w {
            Some((pixel(buf, w, x0 - 1, y), pixel(buf, w, x1, y)))
        } else {
            None
        };
        for x in x0..x1 {
            let p = pixel(buf, w, x, y);
            let local = match row {
                Some((a, b)) => {
                    let t = (x - x0) as f32 / (x1 - x0).max(1) as f32;
                    let mix = |i: usize| (a[i] as f32 * (1. - t) + b[i] as f32 * t).round() as u8;
                    [mix(0), mix(1), mix(2), 255]
                }
                None => bg,
            };
            samples.push((dist2(p, local), p));
        }
    }
    if samples.is_empty() {
        return 0xFFFFFF;
    }
    samples.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let take = (samples.len() / 12).max(1);
    let mut sum = [0u64; 3];
    for (_, p) in samples.iter().take(take) {
        for c in 0..3 {
            sum[c] += p[c] as u64;
        }
    }
    let fg = [(sum[0] / take as u64) as u8, (sum[1] / take as u64) as u8, (sum[2] / take as u64) as u8, 255];
    if dist2(fg, bg) < 900 {
        let lum = 299 * bg[2] as u32 + 587 * bg[1] as u32 + 114 * bg[0] as u32;
        return if lum > 140_000 { 0x111111 } else { 0xFFFFFF };
    }
    ((fg[2] as u32) << 16) | ((fg[1] as u32) << 8) | fg[0] as u32
}

fn edge_spread(pts: &[[u8; 4]]) -> f32 {
    if pts.len() < 2 {
        return f32::MAX;
    }
    let mut mean = [0f64; 3];
    for p in pts {
        for c in 0..3 {
            mean[c] += p[c] as f64;
        }
    }
    for m in &mut mean {
        *m /= pts.len() as f64;
    }
    let var: f64 = pts.iter().map(|p| (0..3).map(|c| (p[c] as f64 - mean[c]).powi(2)).sum::<f64>()).sum();
    (var / pts.len() as f64) as f32
}

/// Paints a text box out by stretching the background from whichever pair of sides is smoother.
fn inpaint_rect(buf: &mut [u8], w: u32, h: u32, x0: u32, y0: u32, x1: u32, y1: u32) {
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let can_h = x0 > 0 && x1 < w;
    let can_v = y0 > 0 && y1 < h;
    if !can_h && !can_v {
        let fill = ring_average(buf, w, h, x0, y0, x1, y1);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * w + x) * 4) as usize;
                buf[i..i + 4].copy_from_slice(&fill);
            }
        }
        return;
    }
    let horizontal = match (can_h, can_v) {
        (true, false) => true,
        (false, true) => false,
        _ => {
            let mut side = Vec::new();
            let mut top_bottom = Vec::new();
            let step_y = ((y1 - y0) / 32).max(1);
            let mut y = y0;
            while y < y1 {
                side.push(pixel(buf, w, x0 - 1, y));
                side.push(pixel(buf, w, x1, y));
                y += step_y;
            }
            let step_x = ((x1 - x0) / 32).max(1);
            let mut x = x0;
            while x < x1 {
                top_bottom.push(pixel(buf, w, x, y0 - 1));
                top_bottom.push(pixel(buf, w, x, y1));
                x += step_x;
            }
            edge_spread(&side) <= edge_spread(&top_bottom)
        }
    };
    if horizontal {
        let den = x1 - x0 + 1;
        for y in y0..y1 {
            let a = pixel(buf, w, x0 - 1, y);
            let b = pixel(buf, w, x1, y);
            for x in x0..x1 {
                let t = x - x0 + 1;
                let i = ((y * w + x) * 4) as usize;
                for c in 0..3 {
                    buf[i + c] = ((a[c] as u32 * (den - t) + b[c] as u32 * t) / den) as u8;
                }
                buf[i + 3] = 255;
            }
        }
    } else {
        let den = y1 - y0 + 1;
        for x in x0..x1 {
            let a = pixel(buf, w, x, y0 - 1);
            let b = pixel(buf, w, x, y1);
            for y in y0..y1 {
                let t = y - y0 + 1;
                let i = ((y * w + x) * 4) as usize;
                for c in 0..3 {
                    buf[i + c] = ((a[c] as u32 * (den - t) + b[c] as u32 * t) / den) as u8;
                }
                buf[i + 3] = 255;
            }
        }
    }
}

struct SrcBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fg: u32,
}

struct Block {
    boxes: Vec<SrcBox>,
    top: f32,
    left: f32,
    right: f32,
    fg: u32,
    height: f32,
    spacing: f32,
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.)
}

fn make_block(boxes: Vec<SrcBox>) -> Block {
    let first = &boxes[0];
    let right = boxes.iter().map(|b| b.x + b.w).fold(0f32, f32::max);
    let height = median(boxes.iter().map(|b| b.h).collect());
    let padding = median(boxes.windows(2).map(|p| (p[1].y - p[0].y).max(0.)).filter(|d| *d > 0.).collect());
    let spacing = if padding > 0. { padding } else { height * doc::LINE_HEIGHT };
    Block { top: first.y, left: first.x, right, fg: first.fg, height, spacing, boxes }
}

fn build_translated(image: &TiledImage, boxes: &[(f32, f32, f32, f32)], text: &str) -> Translated {
    let (wide, high) = (image.width, image.height);
    let (wf, hf) = (wide as f32, high as f32);
    let mut out_lines: Vec<String> = text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
    if out_lines.is_empty() {
        return Translated { backdrop: None, lines: Vec::new() };
    }
    let mut canvas = image.read(image.full());
    let mut src = Vec::new();
    for &(x, y, bw, bh) in boxes {
        if bw < 2. || bh < 2. {
            continue;
        }
        let x0 = x.floor().clamp(0., (wide - 1) as f32) as u32;
        let y0 = y.floor().clamp(0., (high - 1) as f32) as u32;
        let x1 = ((x + bw).ceil().clamp(0., wf) as u32).max(x0 + 1).min(wide);
        let y1 = ((y + bh).ceil().clamp(0., hf) as u32).max(y0 + 1).min(high);
        let fg = text_color(&canvas, wide, high, x0, y0, x1, y1);
        src.push(SrcBox { x, y, w: bw, h: bh, fg });
    }
    if src.is_empty() {
        // No usable line boxes: dim the selection and flow the translation over it.
        for p in canvas.chunks_exact_mut(4) {
            for c in 0..3 {
                p[c] = (p[c] as u32 * 45 / 100) as u8;
            }
            p[3] = 255;
        }
        let pad = (wf.min(hf) * 0.06).clamp(10., 48.);
        let (max_w, max_h) = ((wf - 2. * pad).max(8.), (hf - 2. * pad).max(8.));
        let mut size = (hf * 0.22).clamp(14., 72.);
        let mut wrapped = wrap_translation(text, size, max_w);
        while wrapped.len().max(1) as f32 * size * doc::LINE_HEIGHT > max_h && size > 9. {
            size *= 0.92;
            wrapped = wrap_translation(text, size, max_w);
        }
        let total = wrapped.len() as f32 * size * doc::LINE_HEIGHT;
        let mut y = ((hf - total) / 2.).max(4.);
        let lines = wrapped
            .into_iter()
            .map(|line| {
                let at = (pad, y);
                y += size * doc::LINE_HEIGHT;
                TLine { at, size, text: line, fg: 0xFFFFFF }
            })
            .collect();
        return Translated { backdrop: Some(TiledImage::from_bgra(wide, high, &canvas)), lines };
    }
    // Lines close together with matching height and left edge form one paragraph.
    let mut groups: Vec<Vec<SrcBox>> = Vec::new();
    for b in src {
        let joins = groups.last().and_then(|g| g.last()).is_some_and(|prev| {
            let gap = b.y - (prev.y + prev.h);
            let min_h = prev.h.min(b.h);
            let max_h = prev.h.max(b.h);
            gap >= -1. && gap <= min_h * 0.85 && max_h <= min_h * 1.8 && (b.x - prev.x).abs() <= max_h * 2.
        });
        if joins {
            groups.last_mut().unwrap().push(b);
        } else {
            groups.push(vec![b]);
        }
    }
    let blocks: Vec<Block> = groups.into_iter().map(make_block).collect();
    let nblocks = blocks.len();
    let nb = blocks.iter().map(|b| b.boxes.len()).sum::<usize>();
    let mut assigned: Vec<Vec<String>> = vec![Vec::new(); nblocks];
    if out_lines.len() == nb {
        let mut it = out_lines.into_iter();
        for (i, b) in blocks.iter().enumerate() {
            for _ in 0..b.boxes.len() {
                if let Some(l) = it.next() {
                    assigned[i].push(l);
                }
            }
        }
    } else if nblocks == 1 {
        assigned[0] = out_lines;
    } else if out_lines.len() >= nblocks {
        let weights: Vec<f32> = blocks.iter().map(|b| b.boxes.len() as f32).collect();
        let total: f32 = weights.iter().sum::<f32>().max(1.);
        let remaining = out_lines.len() - nblocks;
        let mut counts = vec![1usize; nblocks];
        let mut fracs = Vec::new();
        for (i, weight) in weights.iter().enumerate() {
            let exact = remaining as f32 * weight / total;
            counts[i] += exact.floor() as usize;
            fracs.push((exact.fract(), i));
        }
        fracs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut used: usize = counts.iter().sum();
        for &(_, i) in &fracs {
            if used >= out_lines.len() {
                break;
            }
            counts[i] += 1;
            used += 1;
        }
        let mut it = out_lines.into_iter();
        for (i, count) in counts.into_iter().enumerate() {
            for _ in 0..count {
                if let Some(l) = it.next() {
                    assigned[i].push(l);
                }
            }
        }
    } else {
        let mut order: Vec<usize> = (0..nblocks).collect();
        order.sort_by(|&a, &b| blocks[b].boxes.len().cmp(&blocks[a].boxes.len()));
        order.truncate(out_lines.len());
        order.sort_unstable();
        for (i, line) in order.into_iter().zip(out_lines.drain(..)) {
            assigned[i] = vec![line];
        }
    }

    let mut lines = Vec::new();
    for (i, (block, assigned)) in blocks.iter().zip(assigned.iter()).enumerate() {
        if assigned.is_empty() {
            continue;
        }
        let para = join_lines(assigned);
        if para.is_empty() {
            continue;
        }
        for b in &block.boxes {
            let pad = (b.h * 0.04).clamp(2., 6.);
            let x0 = (b.x - pad).floor().clamp(0., wf) as u32;
            let y0 = (b.y - pad).floor().clamp(0., hf) as u32;
            let x1 = (b.x + b.w + pad).ceil().clamp(0., wf) as u32;
            let y1 = (b.y + b.h + pad).ceil().clamp(0., hf) as u32;
            inpaint_rect(&mut canvas, wide, high, x0, y0, x1, y1);
        }
        let cjk = para.chars().filter(|c| is_cjk(*c)).count() as f32;
        let letters = para.chars().filter(|c| !c.is_whitespace()).count().max(1) as f32;
        let base = if cjk / letters > 0.15 { block.height } else { block.height * 1.18 }.clamp(8., 220.);
        let slack = if block.boxes.len() == 1 {
            (block.height * 0.6).min((wf - block.right).max(0.))
        } else {
            4.
        };
        let max_w = ((block.right - block.left) + slack).max(8.);
        let limit_bottom = blocks.get(i + 1).map_or(hf - 2., |next| next.top - 2.);
        let cy0 = block.boxes[0].y + block.boxes[0].h / 2.;
        let line_h_for = |sz: f32| -> f32 {
            if block.boxes.len() > 1 {
                (block.spacing * (sz / base)).max(sz * doc::LINE_HEIGHT)
            } else {
                sz * doc::LINE_HEIGHT
            }
        };
        let mut size = base;
        let mut wrapped;
        loop {
            wrapped = wrap_translation(&para, size, max_w);
            if wrapped.is_empty() {
                break;
            }
            let lh = line_h_for(size);
            let y0 = cy0 - size * doc::LINE_HEIGHT / 2.;
            let bottom = y0 + (wrapped.len() - 1) as f32 * lh + size * doc::LINE_HEIGHT;
            if bottom <= limit_bottom || size <= base * 0.68 || size <= 7. {
                break;
            }
            size = (size * 0.94).max(7.);
        }
        let lh = line_h_for(size);
        let mut y = cy0 - size * doc::LINE_HEIGHT / 2.;
        for line in wrapped {
            lines.push(TLine { at: (block.left, y), size, text: line, fg: block.fg });
            y += lh;
        }
    }
    if lines.is_empty() {
        return Translated { backdrop: None, lines: Vec::new() };
    }
    Translated { backdrop: Some(TiledImage::from_bgra(wide, high, &canvas)), lines }
}

impl Inline {
    /// Replaces the selection's text with its translation, one box per OCR line when they line up.
    pub fn set_translation(&mut self, boxes: &[(f32, f32, f32, f32)], text: &str) {
        self.translated = Some(build_translated(&self.image, boxes, text));
    }

    pub fn new(image: TiledImage, scale: f32, area: Bounds<Pixels>, styles: BTreeMap<Tool, Style>) -> Self {
        Self {
            area,
            image,
            scale,
            objects: Rc::default(),
            next_id: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            pending: None,
            tool: Tool::Rect,
            styles,
            selected: None,
            drag: None,
            editing: None,
            cursor: None,
            modifiers: Modifiers::default(),
            show_props: false,
            translating: None,
            translated: None,
            spin: 0.,
            patches: Rc::default(),
            stale: Rc::default(),
        }
    }

    pub fn view(&self) -> View {
        View { origin: self.area.origin, k: 1. / self.scale }
    }

    fn image_rect(&self) -> R {
        R::new(0., 0., self.image.width as f32, self.image.height as f32)
    }

    fn ctx(&self) -> Ctx<'static> {
        Ctx { measure: &mac::text_width_render, scale: self.scale, unit_px: false, text: None }
    }

    pub fn style(&self, tool: Tool) -> Style {
        self.styles.get(&tool).copied().unwrap_or_else(|| tool.default_style())
    }

    pub fn styled(&self) -> (Tool, Style) {
        if let Some(o) = self.selected.and_then(|id| self.object(id))
            && let Some(tool) = o.shape.tool()
        {
            return (tool, Style { color: o.color, size: o.size / self.scale, variant: o.variant });
        }
        (self.tool, self.style(self.tool))
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.finish_text();
        self.tool = tool;
        self.selected = None;
        self.drag = None;
    }

    pub fn set_color(&mut self, color: u32) {
        let (tool, mut style) = self.styled();
        style.color = color;
        self.styles.insert(tool, style);
        if let Some(id) = self.selected {
            self.begin();
            if let Some(o) = self.object_mut(id) {
                o.color = color;
            }
            self.commit();
        }
    }

    pub fn set_size(&mut self, size: f32) {
        let (tool, mut style) = self.styled();
        style.size = size;
        self.styles.insert(tool, style);
        if let Some(id) = self.selected {
            let scale = self.scale;
            self.begin();
            if let Some(o) = self.object_mut(id) {
                o.size = size * scale;
            }
            self.commit();
        }
    }

    fn object(&self, id: u64) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    fn object_mut(&mut self, id: u64) -> Option<&mut Object> {
        Rc::make_mut(&mut self.objects).iter_mut().find(|o| o.id == id)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { objects: self.objects.clone() }
    }

    fn begin(&mut self) {
        if self.pending.is_none() {
            self.pending = Some(self.snapshot());
        }
    }

    fn commit(&mut self) {
        let Some(before) = self.pending.take() else { return };
        if *before.objects != *self.objects {
            self.undo.push(before);
            self.redo.clear();
        }
    }

    fn edit_doc(&mut self, f: impl FnOnce(&mut Self)) {
        self.begin();
        f(self);
        self.commit();
    }

    pub fn undo(&mut self) {
        self.commit();
        if let Some(s) = self.undo.pop() {
            let current = self.snapshot();
            self.objects = s.objects;
            if self.selected.is_some_and(|id| !self.objects.iter().any(|o| o.id == id)) {
                self.selected = None;
            }
            self.editing = None;
            self.redo.push(current);
        }
    }

    pub fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            let current = self.snapshot();
            self.objects = s.objects;
            if self.selected.is_some_and(|id| !self.objects.iter().any(|o| o.id == id)) {
                self.selected = None;
            }
            self.editing = None;
            self.undo.push(current);
        }
    }

    pub fn delete_selected(&mut self) {
        if let Some(id) = self.selected.take() {
            self.edit_doc(|this| Rc::make_mut(&mut this.objects).retain(|o| o.id != id));
        }
    }

    fn add(&mut self, shape: Shape, style: Style) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        Rc::make_mut(&mut self.objects).push(Object {
            id,
            shape,
            color: style.color,
            size: style.size * self.scale,
            variant: style.variant,
        });
        id
    }

    pub fn is_editing_text(&self) -> bool {
        self.editing.is_some()
    }

    pub fn finish_text(&mut self) {
        let Some(edit) = self.editing.take() else { return };
        let empty = matches!(self.object(edit.id).map(|o| &o.shape), Some(Shape::Text { text, .. }) if text.trim().is_empty());
        if empty {
            Rc::make_mut(&mut self.objects).retain(|o| o.id != edit.id);
            if self.selected == Some(edit.id) {
                self.selected = None;
            }
        }
        self.commit();
    }

    fn start_text(&mut self, id: u64) {
        let caret = match self.object(id).map(|o| &o.shape) {
            Some(Shape::Text { text, .. }) => text.len(),
            _ => return,
        };
        self.selected = Some(id);
        self.editing = Some(TextEdit::new(id, caret));
    }

    fn edited_text(&self) -> Option<(&TextEdit, &Object, &str)> {
        let edit = self.editing.as_ref()?;
        let o = self.object(edit.id)?;
        let Shape::Text { text, .. } = &o.shape else { return None };
        Some((edit, o, text))
    }

    fn set_text(&mut self, text: String) {
        let Some(id) = self.editing.as_ref().map(|e| e.id) else { return };
        if let Some(o) = self.object_mut(id)
            && let Shape::Text { text: t, .. } = &mut o.shape
        {
            *t = text;
        }
    }

    fn text_key(&mut self, e: &KeyDownEvent, cx: &mut App) -> bool {
        let Some((_, o, text)) = self.edited_text() else { return false };
        let (size, bold, mut text) = (o.size, o.variant == 0, text.to_string());
        let edit = self.editing.as_mut().unwrap();
        let k = &e.keystroke;
        let m = k.modifiers;
        let cmd = m.platform || !cfg!(target_os = "macos") && m.control;
        let (word, line) = if !cfg!(target_os = "macos") { (m.control, false) } else { (m.alt, m.platform) };
        let (sel, c, t) = (edit.selection(), edit.caret, text.as_str());
        let width = |s: &str| mac::text_width_render(s, size, bold);
        match k.key.as_str() {
            "enter" if cmd => {
                self.finish_text();
                return true;
            }
            "enter" if !m.control => edit.replace(&mut text, sel, "\n"),
            "backspace" | "delete" => {
                let back = k.key == "backspace";
                let range = if !sel.is_empty() {
                    sel
                } else if back {
                    (if line { te::line_start(t, c) } else if word { te::prev_word(t, c) } else { te::prev_char(t, c) })..c
                } else {
                    c..if line { te::line_end(t, c) } else if word { te::next_word(t, c) } else { te::next_char(t, c) }
                };
                edit.replace(&mut text, range, "");
            }
            "left" | "right" => {
                let left = k.key == "left";
                let to = if line {
                    if left { te::line_start(t, c) } else { te::line_end(t, c) }
                } else if word {
                    if left { te::prev_word(t, c) } else { te::next_word(t, c) }
                } else if !sel.is_empty() && !m.shift {
                    if left { sel.start } else { sel.end }
                } else if left {
                    te::prev_char(t, c)
                } else {
                    te::next_char(t, c)
                };
                edit.go(to, m.shift);
            }
            "up" | "down" => {
                let down = k.key == "down";
                let to = if line { if down { t.len() } else { 0 } } else { te::vertical(t, c, down, width) };
                edit.go(to, m.shift);
            }
            "home" | "end" if !cfg!(target_os = "macos") && !m.control => {
                edit.go(if k.key == "home" { te::line_start(t, c) } else { te::line_end(t, c) }, m.shift)
            }
            "home" => edit.go(0, m.shift),
            "end" => edit.go(t.len(), m.shift),
            "a" if cmd => {
                edit.anchor = 0;
                edit.caret = t.len();
            }
            "c" | "x" if cmd => {
                if !sel.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(t[sel.clone()].to_string()));
                    if k.key == "x" {
                        edit.replace(&mut text, sel, "");
                    }
                }
            }
            "v" if cmd => {
                if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    edit.replace(&mut text, sel, &s);
                }
            }
            _ => return false,
        }
        self.set_text(text);
        true
    }

    pub fn key_down(&mut self, e: &KeyDownEvent, cx: &mut App) -> bool {
        if self.editing.is_some() {
            return self.text_key(e, cx);
        }
        let k = &e.keystroke;
        let m = k.modifiers;
        if m.platform || m.control {
            return false;
        }
        let key = crate::shortcut_key(&k.key);
        if key == "delete" || key == "backspace" {
            self.delete_selected();
            return true;
        }
        if key == "escape" {
            return false;
        }
        if let Some(tool) = TOOLS.iter().copied().find(|t| t.key() == key) {
            self.set_tool(tool);
            return true;
        }
        false
    }

    fn text_index_at(&self, p: P) -> Option<usize> {
        let (_, o, text) = self.edited_text()?;
        let r = o.text_box(&self.ctx())?;
        let (pad_x, pad_y) = o.label_padding();
        let lines = text.split('\n').count();
        let line = (((p.1 - r.y - pad_y) / (o.size * doc::LINE_HEIGHT)).max(0.) as usize).min(lines - 1);
        let s = text.split('\n').take(line).map(|l| l.len() + 1).sum::<usize>();
        let bold = o.variant == 0;
        Some(s + te::index_at(&text[s..te::line_end(text, s)], p.0 - r.x - pad_x, |l| mac::text_width_render(l, o.size, bold)))
    }

    fn hit(&self, p: P) -> Option<(u64, Part)> {
        let tol = 4. / self.view().k;
        let ctx = self.ctx();
        self.objects.iter().rev().find_map(|o| o.hit(p, tol, &ctx).map(|part| (o.id, part)))
    }

    fn handle_at(&self, screen: Point<Pixels>) -> Option<(u64, Handle)> {
        let id = self.selected?;
        let o = self.object(id)?;
        let view = self.view();
        o.handles().into_iter().find_map(|(h, p)| {
            let s = view.to_screen(p);
            ((s.x - screen.x).abs() <= px(HANDLE + 3.) && (s.y - screen.y).abs() <= px(HANDLE + 3.)).then_some((id, h))
        })
    }

    pub fn mouse_down(&mut self, e: &MouseDownEvent) {
        let view = self.view();
        let p = view.to_image(e.position);
        if let Some(edit) = &self.editing {
            let id = edit.id;
            let inside = self.object(id).and_then(|o| o.text_box(&self.ctx())).is_some_and(|r| r.contains(p));
            if inside {
                if let Some(i) = self.text_index_at(p)
                    && let Some((_, _, text)) = self.edited_text()
                {
                    let word = te::prev_word(text, te::next_char(text, i));
                    let word = (word, te::next_word(text, word));
                    let ed = self.editing.as_mut().unwrap();
                    ed.marked = None;
                    if e.click_count == 2 {
                        (ed.anchor, ed.caret) = word;
                    } else {
                        ed.go(i, e.modifiers.shift);
                        self.drag = Some(Drag::Text);
                    }
                }
                return;
            }
            self.finish_text();
        }
        if self.tool == Tool::Select {
            if let Some((id, handle)) = self.handle_at(e.position) {
                self.begin();
                self.drag = Some(Drag::Handle { id, handle });
                return;
            }
            if let Some((id, part)) = self.hit(p) {
                if e.click_count >= 2 && matches!(self.object(id).map(|o| &o.shape), Some(Shape::Text { .. })) {
                    self.start_text(id);
                    return;
                }
                self.begin();
                self.selected = Some(id);
                self.drag = Some(Drag::Move { id, part, last: p });
                return;
            }
            self.selected = None;
            return;
        }
        let style = self.style(self.tool);
        let shape = match self.tool {
            Tool::Select | Tool::Image => return,
            Tool::Arrow => Shape::Arrow { from: p, to: p, bend: None },
            Tool::Line => Shape::Line { from: p, to: p, caps: [0, 0] },
            Tool::Rect => Shape::Rect { a: p, b: p },
            Tool::Oval => Shape::Oval { a: p, b: p },
            Tool::Redact => Shape::Redact { a: p, b: p },
            Tool::Spotlight => Shape::Spotlight { a: p, b: p },
            Tool::Pen => Shape::Pen { points: vec![p] },
            Tool::Highlighter => Shape::Highlighter { points: vec![p, p] },
            Tool::Magnifier => Shape::Magnifier { src: p, radius: 1., lens: p, lens_radius: 3. },
            Tool::Text => {
                self.begin();
                let size = style.size * self.scale;
                let at = (p.0, p.1 - size * doc::LINE_HEIGHT / 2.);
                let id = self.add(Shape::Text { at, text: String::new() }, style);
                self.selected = Some(id);
                self.editing = Some(TextEdit::new(id, 0));
                return;
            }
            Tool::Counter => {
                let n = doc::next_counter(&self.objects);
                let angle = self
                    .objects
                    .iter()
                    .rev()
                    .find_map(|o| match o.shape {
                        Shape::Counter { angle, .. } => Some(angle),
                        _ => None,
                    })
                    .unwrap_or(3. * std::f32::consts::FRAC_PI_4);
                self.edit_doc(|this| {
                    let id = this.add(Shape::Counter { at: p, n, angle }, style);
                    this.selected = Some(id);
                });
                return;
            }
        };
        self.begin();
        let id = self.add(shape, style);
        self.selected = Some(id);
        self.drag = Some(Drag::Create { id, start: p });
    }

    pub fn mouse_move(&mut self, e: &MouseMoveEvent) {
        let p = self.view().to_image(e.position);
        self.cursor = Some(p);
        let (shift, alt, cmd) = (e.modifiers.shift, e.modifiers.alt, cmd_held(e.modifiers));
        match self.drag.as_mut() {
            Some(Drag::Text) => {
                if let Some(i) = self.text_index_at(p)
                    && let Some(edit) = self.editing.as_mut()
                {
                    edit.go(i, true);
                }
            }
            Some(Drag::Create { id, start }) => {
                let (id, start) = (*id, *start);
                let scale = self.scale;
                if let Some(o) = self.object_mut(id) {
                    crate::editor::shape_drag(&mut o.shape, start, p, shift, alt, cmd, scale);
                }
            }
            Some(Drag::Move { id, part, last }) => {
                let (id, part) = (*id, *part);
                let d = (p.0 - last.0, p.1 - last.1);
                *last = p;
                if let Some(o) = self.object_mut(id) {
                    o.shape.translate(d, part);
                }
            }
            Some(Drag::Handle { id, handle }) => {
                let (id, handle) = (*id, *handle);
                if let Some(o) = self.object_mut(id) {
                    o.drag_handle(handle, p, shift);
                }
            }
            None => {}
        }
    }

    pub fn mouse_up(&mut self) {
        match self.drag.take() {
            Some(Drag::Create { id, .. }) => {
                let trivial = self.object(id).is_some_and(|o| crate::editor::is_trivial(o, self.scale));
                if trivial {
                    Rc::make_mut(&mut self.objects).retain(|o| o.id != id);
                    self.selected = None;
                }
                self.commit();
            }
            Some(Drag::Move { .. } | Drag::Handle { .. }) => self.commit(),
            _ => {}
        }
    }

    pub fn modifiers_changed(&mut self, modifiers: Modifiers) {
        let changed = (modifiers.shift, modifiers.alt, cmd_held(modifiers))
            != (self.modifiers.shift, self.modifiers.alt, cmd_held(self.modifiers));
        self.modifiers = modifiers;
        let (Some(Drag::Create { id, start }), Some(p), true) = (self.drag.as_ref(), self.cursor, changed) else {
            return;
        };
        let (id, start) = (*id, *start);
        let scale = self.scale;
        if let Some(o) = self.object_mut(id) {
            crate::editor::shape_drag(
                &mut o.shape,
                start,
                p,
                modifiers.shift,
                modifiers.alt,
                cmd_held(modifiers),
                scale,
            );
        }
    }

    pub fn export_pixmap(&self, downscale: bool) -> (tiny_skia::Pixmap, f32) {
        let canvas = self.image_rect();
        let ctx = Ctx { measure: &mac::text_width, scale: self.scale, unit_px: false, text: None };
        let base = self.translated.as_ref().and_then(|t| t.backdrop.as_ref()).unwrap_or(&self.image);
        let mut pixmap = export::render(&export::Scene {
            image: base,
            crop: self.image.full(),
            canvas,
            fill: None,
            objects: &self.objects,
            cx: &ctx,
        });
        if let Some(t) = &self.translated {
            for l in &t.lines {
                if let Some((tw, th, rgba)) = mac::text_image(&l.text, l.size, doc::LINE_HEIGHT, l.fg, false)
                    && let Some(img) = tiny_skia::Pixmap::from_vec(rgba, tiny_skia::IntSize::from_wh(tw, th).unwrap())
                {
                    pixmap.draw_pixmap(l.at.0.round() as i32, l.at.1.round() as i32, img.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                }
            }
        }
        match downscale && self.scale > 1. {
            true => (export::downscale(&pixmap, self.scale), 1.),
            false => (pixmap, self.scale),
        }
    }

    pub fn document_parts(&self) -> (TiledImage, f32, Rc<Vec<Object>>) {
        (self.image.clone(), self.scale, self.objects.clone())
    }

    pub fn paint(&self, window: &mut Window, cx: &mut App, view: View) {
        self.refresh_patches();
        for old in self.stale.borrow_mut().drain(..) {
            let _ = window.drop_image(old);
        }
        let lookup = |key: u64| self.patches.borrow().get(&key).map(|p| (p.at, p.image.clone()));
        let ctx = self.ctx();
        let rect = self.image_rect();
        if let Some(t) = &self.translated {
            if let Some(backdrop) = &t.backdrop {
                for (r, tile) in backdrop.tiles() {
                    let b = view.rect(R::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32));
                    let _ = window.paint_image(b, b, Corners::default(), tile.clone(), 0, false);
                }
            }
            for l in &t.lines {
                let prim = doc::Prim::Text { at: l.at, text: l.text.clone(), size: l.size, color: l.fg, bold: false };
                paint::prim(&prim, view, window, cx, &lookup);
            }
        }
        for prim in doc::scene(&self.objects, &ctx, self.image_rect()) {
            paint::prim(&prim, view, window, cx, &lookup);
        }
        if let Some(p) = self.translating {
            let (w, h) = (self.image.width as f32, self.image.height as f32);
            let min = w.min(h).max(1.);
            window.paint_quad(fill(view.rect(rect), hsla(0., 0., 0., 0.34)));
            let (cx0, cy0) = (w / 2., h / 2.);
            // A soft scan band glides down the selection; time-based phase keeps it fluid at any frame rate.
            let accent = hsla(0.57, 0.9, 0.62, 1.);
            let pad = (min * 0.05).clamp(8., 28.);
            let sweep = (w - 2. * pad).max(1.);
            let phase = (self.spin / 1.5).rem_euclid(1.);
            let beam_x = pad + phase * sweep;
            let env = (phase * 7.).clamp(0., 1.) * ((1. - phase) * 7.).clamp(0., 1.);
            let band = (w * 0.16).clamp(36., 180.);
            let strips = 22;
            let sw = band / strips as f32 + 0.5;
            let sh = h - 2. * pad;
            for i in 0..strips {
                let t = 1. - i as f32 / strips as f32;
                let sx = beam_x - (1. - t) * band - sw;
                let left = sx.max(pad);
                let right = (sx + sw).min(w - pad);
                if right > left {
                    let alpha = t * t * 0.22 * env;
                    window.paint_quad(fill(view.rect(R::new(left, pad, right - left, sh.max(1.))), hsla(0.57, 0.9, 0.62, alpha)));
                }
            }
            if sh > 1. && env > 0.01 {
                let core = R::new((beam_x - 1.).max(pad), pad, 2., sh);
                window.paint_quad(fill(view.rect(core), hsla(0.57, 1., 0.82, 0.85 * env)));
            }
            let pct = (p.clamp(0., 1.) * 100.).round() as u32;
            let text = format!("{} {pct}%", tr!("Translating"));
            let size = (min * 0.055).clamp(14., 32.);
            let tw = mac::text_width_render(&text, size, true);
            let pill_w = (tw + size * 2.4).clamp(size * 8., (w - 16.).max(size * 8.));
            let pill_h = size * 2.7;
            let (px0, py0) = (cx0 - pill_w / 2., cy0 - pill_h / 2.);
            let pill = view.rect(R::new(px0, py0, pill_w, pill_h));
            window.paint_quad(quad(
                pill,
                px(size * 0.85 * view.k),
                hsla(0., 0., 0.05, 0.68),
                px(1.),
                hsla(1., 0., 1., 0.14),
                BorderStyle::Solid,
            ));
            let prim = doc::Prim::Text { at: (cx0 - tw / 2., py0 + size * 0.42), text, size, color: 0xFFFFFF, bold: true };
            paint::prim(&prim, view, window, cx, &lookup);
            let track_w = pill_w - size * 1.8;
            let track_h = (size * 0.18).clamp(2.5, 5.);
            let track = R::new(cx0 - track_w / 2., py0 + pill_h - size * 0.68, track_w, track_h);
            window.paint_quad(fill(view.rect(track), hsla(1., 0., 1., 0.18)));
            let fill_w = (track_w * p.clamp(0., 1.)).max(track_h);
            window.paint_quad(fill(view.rect(R::new(track.x, track.y, fill_w, track_h)), accent));
        }
        let accent = hsla(0., 0., 0.29, 1.);
        let editing = self.editing.as_ref().map(|e| (e.id, e.caret, e.selection(), e.marked.clone()));
        if let Some((id, caret, sel, marked)) = editing
            && let Some(o) = self.object(id)
            && let Shape::Text { text, .. } = &o.shape
            && let Some(r) = o.text_box(&ctx)
        {
            let caret_color = if o.variant == 0 { paint::color(doc::contrast(o.color), 1.) } else { paint::color(o.color, 1.) };
            for line in label_runs(o, text, r, sel.clone()) {
                window.paint_quad(fill(view.rect(line), hsla(0.58, 0.9, 0.55, 0.4)));
            }
            for line in marked.map(|m| label_runs(o, text, r, m)).unwrap_or_default() {
                let under = R::new(line.x, line.y + line.h - o.size * 0.08, line.w, 0.);
                window.paint_quad(fill(view.rect(under).dilate(px(0.75)), caret_color));
            }
            if sel.is_empty() {
                let (x, y) = label_point(o, text, r, caret);
                window.paint_quad(fill(
                    Bounds::new(view.to_screen((x, y + o.size * 0.12)), size(px(1.5), px(o.size * 1.05 * view.k))),
                    caret_color,
                ));
            }
            window.paint_quad(quad(view.rect(r).dilate(px(3.)), px(4.), gpui_kit::transparent_black(), px(1.), accent, BorderStyle::Dashed));
        }
        if let Some(o) = self.selected.filter(|_| self.editing.is_none()).and_then(|id| self.object(id)) {
            let r = view.rect(o.bounds(&ctx)).dilate(px(3.));
            if o.handles().is_empty() {
                window.paint_quad(quad(r, px(4.), gpui_kit::transparent_black(), px(1.), accent, BorderStyle::Dashed));
            }
            for (_, p) in o.handles() {
                paint_handle(view.to_screen(p), accent, window);
            }
        }
    }

    fn refresh_patches(&self) {
        let mut cache = self.patches.borrow_mut();
        let mut stale = self.stale.borrow_mut();
        let ctx = self.ctx();
        let mut alive = Vec::new();
        let mut keep = |key: u64, fresh: Source, build: &dyn Fn() -> Option<pixels::Patch>| {
            alive.push(key);
            if cache.get(&key).is_some_and(|c| c.key == fresh) {
                return;
            }
            if let Some(patch) = build() {
                let image = Arc::new(crate::tiled::frame_image(patch.w, patch.h, patch.bgra));
                stale.extend(cache.insert(key, CachedPatch { key: fresh, at: patch.at, image }).map(|old| old.image));
            }
        };
        for prim in self.objects.iter().flat_map(|o| o.prims(&ctx)) {
            match &prim {
                Prim::Highlight { key, path, width, color, rect } => {
                    let mut h = DefaultHasher::new();
                    for seg in path {
                        let (a, b, c) = match *seg {
                            doc::Seg::M(p) | doc::Seg::L(p) => (p, p, p),
                            doc::Seg::Q(a, p) => (a, p, p),
                            doc::Seg::C(a, b, p) => (a, b, p),
                            doc::Seg::Z => Default::default(),
                        };
                        h.write(&[a.0, a.1, b.0, b.1, c.0, c.1].map(f32::to_bits).map(u32::to_le_bytes).concat());
                    }
                    h.write(&[width.to_bits(), *color].map(u32::to_le_bytes).concat());
                    keep(*key, Source::Highlight(h.finish()), &|| {
                        export::highlight_patch(&self.image, None, path, *width, *color, *rect)
                    });
                }
                Prim::Pixels { key, op, rect } => {
                    keep(*key, Source::Pixels(*op, rect.round_out()), &|| pixels::patch(&self.image, *op, *rect));
                }
                _ => {}
            }
        }
        cache.retain(|key, patch| alive.contains(key) || {
            stale.push(patch.image.clone());
            false
        });
    }

    // ---- input methods --------------------------------------------------

    fn input_range(&self, utf16: Option<Range<usize>>) -> Option<(Range<usize>, String)> {
        let (edit, _, text) = self.edited_text()?;
        let range = match utf16 {
            Some(r) => te::from_utf16(text, r.start)..te::from_utf16(text, r.end),
            None => edit.marked.clone().unwrap_or(edit.selection()),
        };
        Some((range, text.to_string()))
    }

    pub fn text_for_range(&mut self, range: Range<usize>, adjusted: &mut Option<Range<usize>>) -> Option<String> {
        let (_, _, text) = self.edited_text()?;
        let r = te::from_utf16(text, range.start)..te::from_utf16(text, range.end);
        *adjusted = Some(te::to_utf16(text, r.start)..te::to_utf16(text, r.end));
        Some(text[r].to_string())
    }

    pub fn selected_text_range(&mut self) -> Option<UTF16Selection> {
        let (edit, _, text) = self.edited_text()?;
        let sel = edit.selection();
        Some(UTF16Selection {
            range: te::to_utf16(text, sel.start)..te::to_utf16(text, sel.end),
            reversed: edit.caret < edit.anchor,
        })
    }

    pub fn marked_text_range(&self) -> Option<Range<usize>> {
        let (edit, _, text) = self.edited_text()?;
        let m = edit.marked.clone()?;
        Some(te::to_utf16(text, m.start)..te::to_utf16(text, m.end))
    }

    pub fn unmark_text(&mut self) {
        if let Some(edit) = self.editing.as_mut() {
            edit.marked = None;
        }
    }

    pub fn replace_text_in_range(&mut self, range: Option<Range<usize>>, new: &str) {
        let Some((range, mut text)) = self.input_range(range) else { return };
        if let Some(edit) = self.editing.as_mut() {
            edit.replace(&mut text, range, new);
        }
        self.set_text(text);
    }

    pub fn replace_and_mark_text_in_range(&mut self, range: Option<Range<usize>>, new: &str, new_selected: Option<Range<usize>>) {
        let Some((range, mut text)) = self.input_range(range) else { return };
        let Some(edit) = self.editing.as_mut() else { return };
        text.replace_range(range.clone(), new);
        edit.marked = (!new.is_empty()).then(|| range.start..range.start + new.len());
        let sel = new_selected.map_or(new.len()..new.len(), |r| te::from_utf16(new, r.start)..te::from_utf16(new, r.end));
        (edit.anchor, edit.caret) = (range.start + sel.start, range.start + sel.end);
        self.set_text(text);
    }

    pub fn bounds_for_range(&self, range: Range<usize>) -> Option<Bounds<Pixels>> {
        let (_, o, text) = self.edited_text()?;
        let r = o.text_box(&self.ctx())?;
        let view = self.view();
        let at = label_point(o, text, r, te::from_utf16(text, range.start));
        Some(Bounds::new(view.to_screen(at), size(px(1.), px(o.size * doc::LINE_HEIGHT * view.k))))
    }

    pub fn character_index_for_point(&self, point: Point<Pixels>) -> Option<usize> {
        let i = self.text_index_at(self.view().to_image(point))?;
        let (_, _, text) = self.edited_text()?;
        Some(te::to_utf16(text, i))
    }
}

fn cmd_held(m: Modifiers) -> bool {
    if !cfg!(target_os = "macos") { m.control } else { m.platform }
}

fn label_point(o: &Object, text: &str, r: R, i: usize) -> P {
    let (pad_x, pad_y) = o.label_padding();
    let s = te::line_start(text, i);
    let line = text[..s].matches('\n').count();
    let x = r.x + pad_x + mac::text_width_render(&text[s..i], o.size, o.variant == 0);
    (x, r.y + pad_y + line as f32 * o.size * doc::LINE_HEIGHT)
}

fn label_runs(o: &Object, text: &str, r: R, range: Range<usize>) -> Vec<R> {
    let mut out = Vec::new();
    let mut s = range.start;
    while s < range.end {
        let e = te::line_end(text, s).min(range.end);
        let (a, b) = (label_point(o, text, r, s), label_point(o, text, r, e));
        out.push(R::new(a.0, a.1, b.0 - a.0, o.size * doc::LINE_HEIGHT));
        s = e + 1;
    }
    out
}

fn paint_handle(p: Point<Pixels>, accent: Hsla, window: &mut Window) {
    let b = Bounds::new(p - point(px(HANDLE), px(HANDLE)), size(px(HANDLE * 2.), px(HANDLE * 2.)));
    window.paint_quad(quad(b, px(HANDLE), gpui_kit::white(), px(1.5), accent, BorderStyle::Solid));
}

pub fn tool_icon(tool: Tool) -> IconName {
    match tool {
        Tool::Select => IconName::SquareDashedMousePointer,
        Tool::Arrow => IconName::MoveUpRight,
        Tool::Text => IconName::Type,
        Tool::Rect => IconName::Square,
        Tool::Oval => IconName::Circle,
        Tool::Line => IconName::Slash,
        Tool::Pen => IconName::Pencil,
        Tool::Highlighter => IconName::Highlighter,
        Tool::Counter => IconName::CircleDot,
        Tool::Redact => IconName::Grid3x3,
        Tool::Spotlight => IconName::Flashlight,
        Tool::Magnifier => IconName::Search,
        Tool::Image => IconName::Square,
    }
}

#[cfg(test)]
mod tests {
    use super::{inpaint_rect, text_color};

    #[test]
    fn inpaint_restores_background_gradient() {
        let (w, h) = (40u32, 12u32);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let v = (10 + x * 4) as u8;
                buf[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        for y in 4..8 {
            for x in 8..32 {
                let i = ((y * w + x) * 4) as usize;
                buf[i..i + 4].copy_from_slice(&[250, 250, 250, 255]);
            }
        }
        inpaint_rect(&mut buf, w, h, 8, 4, 32, 8);
        for y in 4..8 {
            for x in 8..32 {
                let i = ((y * w + x) * 4) as usize;
                let expect = (10 + x * 4) as i32;
                assert!((buf[i] as i32 - expect).abs() <= 1, "x={x} got {} want {expect}", buf[i]);
            }
        }
    }

    #[test]
    fn text_color_keeps_the_glyph_colour() {
        let (w, h) = (30u32, 14u32);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for p in buf.chunks_exact_mut(4) {
            p.copy_from_slice(&[18, 16, 14, 255]);
        }
        for y in 4..10 {
            for x in 5..25 {
                let i = ((y * w + x) * 4) as usize;
                buf[i..i + 4].copy_from_slice(&[0x58, 0xD5, 0xA8, 255]);
            }
        }
        assert_eq!(text_color(&buf, w, h, 3, 2, 27, 12), 0xA8D558);
    }
}
