//! Drawing: colours, text, shapes and icons on a pixel buffer, in logical units.

use std::collections::HashMap;
use std::sync::OnceLock;

use fontdue::{Font, FontSettings};
use tiny_skia::*;

use crate::lang::{self, shape, LANGS};
use crate::themes::THEMES;
use crate::typeset::{Ink, Tb};

pub type Rgb = [u8; 3];

/// The colours a frame is drawn with.
#[derive(Clone, Copy, PartialEq)]
pub struct Theme {
    pub dark: bool,
    /// The window, behind the panel that holds the page.
    pub back: Rgb,
    pub panel: Rgb,
    pub number: Rgb,
    pub function: Rgb,
    /// The chosen one of several choices.
    pub raised: Rgb,
    pub line: Rgb,
    pub text: Rgb,
    pub dim: Rgb,
    pub faint: Rgb,
    /// What is switched on.
    pub accent: Rgb,
    pub on_accent: Rgb,
    /// What SHIFT and ALPHA do, and the other notes above the scientific keys.
    pub shift: Rgb,
    pub alpha: Rgb,
    pub note: Rgb,
}

/// Accent colours to use instead of the theme's own, for dark and light.
pub const ACCENTS: [(Rgb, Rgb); 6] = [
    ([0; 3], [0; 3]),
    ([150, 110, 255], [107, 70, 193]),
    ([60, 180, 110], [16, 124, 65]),
    ([255, 150, 60], [196, 84, 10]),
    ([240, 90, 160], [191, 30, 105]),
    ([64, 160, 255], [0, 103, 192]),
];

pub fn hex(c: u32) -> Rgb {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
/// `a` moved `k` of the way to `b`.
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f32 * (1.0 - k) + b[i] as f32 * k).round() as u8)
}
fn luma(c: Rgb) -> f32 {
    (0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32) / 255.0
}

impl Theme {
    pub fn new(theme: usize, dark: bool, accent: usize) -> Theme {
        let t = &THEMES[theme.min(THEMES.len() - 1)];
        let [back, panel, text, body, faint, own, alpha, note, shift] = if dark { t.dark } else { t.light }.map(hex);
        let accent = match ACCENTS.get(accent) {
            Some(a) if accent > 0 => [a.1, a.0][dark as usize],
            _ => own,
        };
        let ink = |k| mix(panel, text, k);
        Theme {
            dark,
            back,
            panel,
            number: ink(if dark { 0.09 } else { 0.075 }),
            function: ink(if dark { 0.035 } else { 0.03 }),
            raised: if dark { ink(0.16) } else { mix(panel, [255; 3], 0.8) },
            line: ink(0.11),
            text,
            // Many themes write body text as strongly as headings.
            dim: if body == text { mix(text, panel, 0.3) } else { body },
            faint,
            accent,
            on_accent: if luma(accent) > 0.6 { [16; 3] } else { [255; 3] },
            shift,
            alpha,
            note,
        }
    }
}

struct Glyph {
    x: i32,
    y: i32,
    w: usize,
    px: Vec<u8>,
}

/// The typefaces and their rasterised glyphs: Inter in two weights, then what it lacks.
pub struct Type {
    cache: HashMap<(usize, char, u32), Glyph>,
}

const FONTS: [&[u8]; 5] = [
    include_bytes!("../assets/Inter-Regular.ttf"),
    include_bytes!("../assets/Inter-SemiBold.ttf"),
    include_bytes!("../assets/NotoSansArabic.ttf"),
    include_bytes!("../assets/NotoSansSC.ttf"),
    include_bytes!("../assets/NotoSansJP.ttf"),
];

impl Default for Type {
    fn default() -> Self {
        Type::new()
    }
}

impl Type {
    pub fn new() -> Type {
        Type { cache: HashMap::new() }
    }
    /// Loaded when first needed, so unused scripts cost no memory.
    fn font(&self, i: usize) -> &'static Font {
        static LOADED: [OnceLock<Font>; FONTS.len()] = [const { OnceLock::new() }; FONTS.len()];
        LOADED[i].get_or_init(|| Font::from_bytes(FONTS[i], FontSettings::default()).expect("embedded font"))
    }
    /// The font to draw a character with.
    fn pick(&self, bold: bool, c: char) -> usize {
        let has = |i: usize| self.font(i).lookup_glyph_index(c) != 0;
        match c as u32 {
            0x600..=0x6ff | 0xfe70..=0xfeff if has(2) => 2,
            // Chinese and Japanese share characters but write some of them differently.
            0x2e80.. => {
                let order = if LANGS[lang::get()].0 == "ja" { [4, 3] } else { [3, 4] };
                order.into_iter().find(|i| has(*i)).unwrap_or(bold as usize)
            }
            _ => bold as usize,
        }
    }
    pub fn advance(&self, bold: bool, c: char, size: f32) -> f32 {
        self.font(self.pick(bold, c)).metrics(c, size).advance_width
    }
    pub fn width(&self, bold: bool, s: &str, size: f32) -> f32 {
        shape(s).chars().map(|c| self.advance(bold, c, size)).sum()
    }
    pub fn has(&self, c: char) -> bool {
        self.font(self.pick(false, c)).lookup_glyph_index(c) != 0
    }
    /// Break text into lines no wider than `w`.
    pub fn wrap(&self, s: &str, size: f32, w: f32) -> Vec<String> {
        let mut out = vec![String::new()];
        // Chinese and Japanese may break anywhere, other scripts at spaces.
        let mut parts: Vec<String> = vec![];
        for c in s.chars() {
            match parts.last_mut() {
                Some(p) if (c as u32) < 0x2e80 && !p.ends_with(' ') => p.push(c),
                _ => parts.push(c.into()),
            }
        }
        for p in parts {
            let line = out.last_mut().expect("never empty");
            if !line.is_empty() && self.width(false, &(line.clone() + p.trim_end()), size) > w {
                out.push(p);
            } else {
                line.push_str(&p);
            }
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn inset(&self, d: f32) -> Rect {
        rect(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    /// The part of `self` inside `o`.
    pub fn clip(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = ((self.x + self.w).min(o.x + o.w), (self.y + self.h).min(o.y + o.h));
        rect(x, y, (r - x).max(0.0), (b - y).max(0.0))
    }
    pub fn mid(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// A drawing surface; `k` pixels per logical unit.
pub struct Art<'a> {
    pub px: &'a mut Pixmap,
    pub t: &'a mut Type,
    pub th: Theme,
    pub k: f32,
    /// In right-to-left languages: left plus right edge of the area being mirrored.
    pub mirror: Option<f32>,
    ox: f32,
    oy: f32,
}

fn rgba(c: Rgb, a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn round_rect(r: Rect, q: f32) -> Option<Path> {
    let Rect { x, y, w, h } = r;
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let q = q.min(w / 2.0).min(h / 2.0);
    let c = q * 0.447_715_25;
    let mut p = PathBuilder::new();
    p.move_to(x + q, y);
    p.line_to(x + w - q, y);
    p.cubic_to(x + w - c, y, x + w, y + c, x + w, y + q);
    p.line_to(x + w, y + h - q);
    p.cubic_to(x + w, y + h - c, x + w - c, y + h, x + w - q, y + h);
    p.line_to(x + q, y + h);
    p.cubic_to(x + c, y + h, x, y + h - c, x, y + h - q);
    p.line_to(x, y + q);
    p.cubic_to(x, y + c, x + c, y, x + q, y);
    p.close();
    p.finish()
}

impl<'a> Art<'a> {
    pub fn new(px: &'a mut Pixmap, t: &'a mut Type, th: Theme, k: f32) -> Art<'a> {
        if t.cache.len() > 6000 {
            t.cache.clear();
        }
        Art { px, t, th, k, mirror: None, ox: 0.0, oy: 0.0 }
    }
    /// The same surface, borrowed again.
    pub fn again(&mut self, th: Theme) -> Art<'_> {
        Art { px: self.px, t: self.t, th, k: self.k, mirror: self.mirror, ox: self.ox, oy: self.oy }
    }
    fn at(&self) -> Transform {
        Transform::from_scale(self.k, self.k).post_translate(self.ox, self.oy)
    }
    /// Where a rectangle really goes.
    pub fn place(&self, r: Rect) -> Rect {
        match self.mirror {
            Some(m) => Rect { x: m - r.x - r.w, ..r },
            None => r,
        }
    }
    pub fn fill(&mut self, r: Rect, q: f32, c: Rgb, a: f32) {
        let Some(p) = round_rect(self.place(r), q) else { return };
        let paint = Paint { shader: Shader::SolidColor(rgba(c, a)), anti_alias: true, ..Default::default() };
        self.px.fill_path(&p, &paint, FillRule::Winding, self.at(), None);
    }
    /// Light around a point that fades out at `radius`.
    pub fn glow(&mut self, x: f32, y: f32, radius: f32, c: Rgb, a: f32) {
        let x = self.mirror.map_or(x, |m| m - x);
        let at = |a: f32| Color::from_rgba8(c[0], c[1], c[2], (a * 255.0) as u8);
        let stops = [(0.0, 1.0), (0.3, 0.75), (0.6, 0.28), (0.8, 0.08), (1.0, 0.0)];
        let stops = stops.map(|(p, k)| GradientStop::new(p, at(a * k))).to_vec();
        let mid = Point::from_xy(x, y);
        let shader = RadialGradient::new(mid, mid, radius, stops, SpreadMode::Pad, Transform::identity());
        let area = tiny_skia::Rect::from_xywh(x - radius, y - radius, 2.0 * radius, 2.0 * radius);
        if let (Some(shader), Some(area)) = (shader, area) {
            let paint = Paint { shader, ..Paint::default() };
            self.px.fill_rect(area, &paint, self.at(), None);
        }
    }
    pub fn frame(&mut self, r: Rect, q: f32, c: Rgb, a: f32, w: f32) {
        if let Some(p) = round_rect(self.place(r), q) {
            self.stroke(&p, c, a, w);
        }
    }
    fn stroke(&mut self, p: &Path, c: Rgb, a: f32, w: f32) {
        let paint = Paint { shader: Shader::SolidColor(rgba(c, a)), anti_alias: true, ..Default::default() };
        let s = Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        self.px.stroke_path(p, &paint, &s, self.at(), None);
    }
    pub fn line(&mut self, pts: &[(f32, f32)], c: Rgb, a: f32, w: f32) {
        let mut p = PathBuilder::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            let x = self.mirror.map_or(*x, |m| m - x);
            if i == 0 {
                p.move_to(x, *y)
            } else {
                p.line_to(x, *y)
            }
        }
        if let Some(p) = p.finish() {
            self.stroke(&p, c, a, w);
        }
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: Rgb) {
        self.fill(rect(x - r, y - r, 2.0 * r, 2.0 * r), r, c, 1.0);
    }
    #[allow(clippy::too_many_arguments)]
    fn char(&mut self, bold: bool, c: char, size: f32, x: f32, base: f32, col: Rgb, a: f32) {
        let size = (size * self.k).min(400.0);
        let f = self.t.pick(bold, c);
        self.t.font(f);
        let font = self.t.font(f);
        let g = self.t.cache.entry((f, c, size.to_bits())).or_insert_with(|| {
            let (m, px) = font.rasterize(c, size);
            Glyph { x: m.xmin, y: -(m.height as i32) - m.ymin, w: m.width, px }
        });
        if g.w == 0 {
            return;
        }
        let x0 = (x * self.k + self.ox).round() as i32 + g.x;
        let y0 = (base * self.k + self.oy).round() as i32 + g.y;
        let (w, h) = (self.px.width() as i32, self.px.height() as i32);
        let data = self.px.data_mut();
        for (i, cov) in g.px.iter().enumerate() {
            let (px, py) = (x0 + (i % g.w) as i32, y0 + (i / g.w) as i32);
            if *cov > 0 && px >= 0 && py >= 0 && px < w && py < h {
                let o = ((py * w + px) * 4) as usize;
                let a = *cov as f32 / 255.0 * a;
                for (d, s) in data[o..o + 3].iter_mut().zip(col) {
                    *d = (*d as f32 + (s as f32 - *d as f32) * a).round() as u8;
                }
            }
        }
    }
    /// Plain text; returns the x after it.
    pub fn text(&mut self, bold: bool, s: &str, size: f32, mut x: f32, base: f32, c: Rgb) -> f32 {
        let s = shape(s);
        let end = x + s.chars().map(|c| self.t.advance(bold, c, size)).sum::<f32>();
        if let Some(m) = self.mirror {
            x = m - end;
        }
        for ch in s.chars() {
            self.char(bold, ch, size, x, base, c, 1.0);
            x += self.t.advance(bold, ch, size);
        }
        end
    }
    pub fn right(&mut self, bold: bool, s: &str, size: f32, x: f32, base: f32, c: Rgb) {
        let w = self.t.width(bold, s, size);
        self.text(bold, s, size, x - w, base, c);
    }
    pub fn center(&mut self, bold: bool, s: &str, size: f32, r: Rect, c: Rgb) {
        let w = self.t.width(bold, s, size);
        let (x, y) = r.mid();
        self.text(bold, s, size, x - w / 2.0, y + size * 0.36, c);
    }
    /// Text cut with an ellipsis to fit `w`.
    #[allow(clippy::too_many_arguments)]
    pub fn fit(&mut self, bold: bool, s: &str, size: f32, x: f32, base: f32, w: f32, c: Rgb) {
        if self.t.width(bold, s, size) <= w {
            self.text(bold, s, size, x, base, c);
            return;
        }
        let mut s = s.to_string();
        while !s.is_empty() && self.t.width(bold, &s, size) + size > w {
            s.pop();
        }
        self.text(bold, &(s.trim_end().to_string() + "…"), size, x, base, c);
    }
    /// Laid-out math with its axis at `y`.
    pub fn math(&mut self, b: &Tb, x: f32, y: f32, c: Rgb) {
        // Formulas read from left to right everywhere.
        let mirror = self.mirror.take();
        let x = mirror.map_or(x, |m| m - x - b.w);
        for i in &b.ink {
            match i {
                Ink::Glyph { c: ch, size, x: gx, base } => {
                    self.char(false, *ch, *size, x + gx, y + base, c, 1.0)
                }
                Ink::Line { pts, w } => {
                    let pts: Vec<_> = pts.iter().map(|p| (p.0 + x, p.1 + y)).collect();
                    self.line(&pts, c, 1.0, *w);
                }
                Ink::Slot { x: sx, y: sy, w, h } => {
                    let r = rect(x + sx, y + sy, *w, *h);
                    self.fill(r, 2.0, c, 0.1);
                    self.frame(r, 2.0, c, 0.45, 0.9);
                }
            }
        }
        self.mirror = mirror;
    }
    /// Draw into `r` only: whatever `f` paints outside is dropped.
    pub fn clipped(&mut self, r: Rect, f: impl FnOnce(&mut Art)) {
        let r = self.place(r);
        let (pw, ph) = (self.px.width() as i32, self.px.height() as i32);
        let x0 = ((r.x * self.k + self.ox).round() as i32).clamp(0, pw);
        let y0 = ((r.y * self.k + self.oy).round() as i32).clamp(0, ph);
        let x1 = (((r.x + r.w) * self.k + self.ox).round() as i32).clamp(x0, pw);
        let y1 = (((r.y + r.h) * self.k + self.oy).round() as i32).clamp(y0, ph);
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let Some(mut sub) = Pixmap::new(w as u32, h as u32) else { return };
        let at = |row: usize| ((y0 as usize + row) * pw as usize + x0 as usize) * 4;
        for j in 0..h {
            let o = at(j);
            sub.data_mut()[j * w * 4..(j + 1) * w * 4].copy_from_slice(&self.px.data()[o..o + w * 4]);
        }
        let mut a = Art {
            px: &mut sub,
            t: self.t,
            th: self.th,
            k: self.k,
            mirror: self.mirror,
            ox: self.ox - x0 as f32,
            oy: self.oy - y0 as f32,
        };
        f(&mut a);
        for j in 0..h {
            let o = at(j);
            self.px.data_mut()[o..o + w * 4].copy_from_slice(&sub.data()[j * w * 4..(j + 1) * w * 4]);
        }
    }

    /// A line icon centred at a point, `s` units across.
    pub fn icon(&mut self, name: &str, cx: f32, cy: f32, s: f32, c: Rgb) {
        let (cx, name) = match (self.mirror, name) {
            (Some(m), "left") => (m - cx, "right"),
            (Some(m), "right") => (m - cx, "left"),
            (Some(m), "arrow") => (m - cx, "arrow-right"),
            (Some(m), n) => (m - cx, n),
            (None, n) => (cx, n),
        };
        let u = s / 20.0;
        let (x0, y0) = (cx - s / 2.0, cy - s / 2.0);
        let mut n: Vec<f32> = vec![];
        let mut p = PathBuilder::new();
        // Commands follow their numbers: `x y M`, `x y L`, `Z`, `x y r O`, `x y r from to A`.
        for w in icon_path(name).split_whitespace() {
            if let Ok(v) = w.parse() {
                n.push(v);
                continue;
            }
            let pt = |x: f32, y: f32| (x0 + x * u, y0 + y * u);
            match (w, n.as_slice()) {
                ("M", [x, y]) => {
                    let (x, y) = pt(*x, *y);
                    p.move_to(x, y);
                }
                ("L", v) => v.as_chunks::<2>().0.iter().for_each(|v| {
                    let (x, y) = pt(v[0], v[1]);
                    p.line_to(x, y);
                }),
                ("Z", _) => p.close(),
                ("O", [x, y, r]) => {
                    let (x, y) = pt(*x, *y);
                    p.push_circle(x, y, r * u);
                }
                ("A", [x, y, r, a, b]) => {
                    for i in 0..=16 {
                        let t = (a + (b - a) * i as f32 / 16.0).to_radians();
                        let (x, y) = pt(x + r * t.cos(), y + r * t.sin());
                        if i == 0 {
                            p.move_to(x, y)
                        } else {
                            p.line_to(x, y)
                        }
                    }
                }
                _ => debug_assert!(false, "icon {name}: {w}"),
            }
            n.clear();
        }
        if let Some(p) = p.finish() {
            self.stroke(&p, c, 1.0, (s * 0.066).max(0.9));
        }
    }
}

/// Icons on a 20 x 20 grid.
fn icon_path(name: &str) -> &'static str {
    match name {
        "menu" => "3 5.5 M 17 5.5 L 3 10 M 17 10 L 3 14.5 M 17 14.5 L",
        "history" => "10.5 10 7 -150 160 A 4.6 2.8 M 4.4 6.6 8.2 6.6 L 10.5 6 M 10.5 10.4 13.6 12 L",
        "pin" => "7 3 M 13 3 L 8 3 M 8 9 5.5 12 14.5 12 12 9 12 3 L 10 12 M 10 17.5 L",
        "back" => "7 4.5 M 18 4.5 18 15.5 7 15.5 2 10 L Z 9.5 7.5 M 14.5 12.5 L 14.5 7.5 M 9.5 12.5 L",
        "close" => "5 5 M 15 15 L 15 5 M 5 15 L",
        "down" => "5 7.5 M 10 12.5 15 7.5 L",
        "up" => "5 12.5 M 10 7.5 15 12.5 L",
        "left" => "12.5 5 M 7.5 10 12.5 15 L",
        "right" => "7.5 5 M 12.5 10 7.5 15 L",
        "swap" => "6.5 3.5 M 6.5 16 L 3 7 M 6.5 3.5 10 7 L 13.5 4 M 13.5 16.5 L 10 13 M 13.5 16.5 17 13 L",
        "refresh" => "10 10 6.5 -50 250 A 14.6 1.8 M 14.4 5.2 11 5 L",
        "trash" => "3.5 5.5 M 16.5 5.5 L 5 5.5 M 6 17 14 17 15 5.5 L 7.5 5.5 M 7.5 3 12.5 3 12.5 5.5 L 8.5 8.5 M 8.5 14 L 11.5 8.5 M 11.5 14 L",
        "standard" => "4.5 2.5 M 15.5 2.5 15.5 17.5 4.5 17.5 L Z 7.2 5.4 M 12.8 5.4 12.8 7.8 7.2 7.8 L Z 7.4 11 M 7.4 11.1 L 10 11 M 10 11.1 L 12.6 11 M 12.6 11.1 L 7.4 14.3 M 7.4 14.4 L 10 14.3 M 10 14.4 L 12.6 14.3 M 12.6 14.4 L",
        "scientific" => "7 2.5 M 13 2.5 L 8.2 2.5 M 8.2 8 3.8 15.8 4.8 17.5 15.2 17.5 16.2 15.8 11.8 8 11.8 2.5 L 5.8 13 M 14.2 13 L",
        "graph" => "3 3 M 3 17 17 17 L 5.5 13.5 M 9 8.5 11.5 11 16.5 4.5 L",
        "programmer" => "6 5.5 M 1.5 10 6 14.5 L 14 5.5 M 18.5 10 14 14.5 L 11.6 4 M 8.4 16 L",
        "date" => "3 4 M 17 4 17 17 3 17 L Z 3 7.8 M 17 7.8 L 6.5 2.5 M 6.5 5 L 13.5 2.5 M 13.5 5 L 6.8 11 M 6.8 11.1 L 10 11 M 10 11.1 L 13.2 11 M 13.2 11.1 L 6.8 14 M 6.8 14.1 L 10 14 M 10 14.1 L",
        "complex" => "3.5 2.5 M 3.5 16.5 17.5 16.5 L 3.5 16.5 M 13.5 6 L 13.8 5.7 1.6 O",
        "stats" => "3 17 M 17 17 L 5 17 M 5 11 7.6 11 7.6 17 L 8.9 17 M 8.9 4 11.5 4 11.5 17 L 12.8 17 M 12.8 8 15.4 8 15.4 17 L",
        "equation" => "2.5 6.5 M 8.5 13.5 L 8.5 6.5 M 2.5 13.5 L 11.5 8.2 M 17.5 8.2 L 11.5 11.8 M 17.5 11.8 L",
        "matrix" => "6 3 M 3 3 3 17 6 17 L 14 3 M 17 3 17 17 14 17 L 7.8 7 M 7.8 7.1 L 12.2 7 M 12.2 7.1 L 7.8 13 M 7.8 13.1 L 12.2 13 M 12.2 13.1 L",
        "table" => "3 3.5 M 17 3.5 17 16.5 3 16.5 L Z 3 7.8 M 17 7.8 L 3 12.1 M 17 12.1 L 8.5 3.5 M 8.5 16.5 L",
        "vector" => "3.5 16.5 M 16 4 L 9.5 4 M 16 4 16 10.5 L",
        "currency" => "7.5 7.5 5 O 12.5 12.5 5 O",
        "volume" => "10 2.5 M 16.8 6 16.8 14 10 17.5 3.2 14 3.2 6 L Z 3.2 6 M 10 9.6 16.8 6 L 10 9.6 M 10 17.5 L",
        "length" => "6.5 2 M 13.5 2 13.5 18 6.5 18 L Z 6.5 5.2 M 9.5 5.2 L 6.5 8.4 M 11 8.4 L 6.5 11.6 M 9.5 11.6 L 6.5 14.8 M 11 14.8 L",
        "weight" => "5.5 7 M 14.5 7 17 17 3 17 L Z 10 4.6 2.3 O",
        "temperature" => "10 14.5 3 -50 230 A 8 12.2 M 8 4 L 10 4 2 180 360 A 12 12.2 L 10 14.5 M 10 7 L",
        "energy" => "11.5 2 M 4.5 11.2 9.6 11.2 8.5 18 15.5 8.6 10.4 8.6 L Z",
        "area" => "3 3 M 17 3 17 17 3 17 L Z 6.5 13.5 M 13.5 6.5 L 9.8 6.5 M 13.5 6.5 13.5 10.2 L 6.5 9.8 M 6.5 13.5 10.2 13.5 L",
        "speed" => "10 11.5 7.5 160 380 A 10 11.5 M 13.8 7.4 L 10 11.5 1.1 O",
        "time" => "10 10 7.4 O 10 5.5 M 10 10.3 13.2 12.2 L",
        "power" => "10 11 6.6 -55 235 A 10 2.8 M 10 10 L",
        "data" => "4 3.5 M 16 3.5 16 8.6 4 8.6 L Z 4 11.4 M 16 11.4 16 16.5 4 16.5 L Z 6.6 6 M 6.6 6.1 L 6.6 13.9 M 6.6 14 L",
        "pressure" => "10 10 7.4 O 10 10 M 6.4 6.8 L 6.2 13.8 M 13.8 13.8 L",
        "angle" => "15.5 3.5 M 3.5 16.5 17 16.5 L 3.5 16.5 7 -47 0 A",
        "fuel" => "4 17 M 4 3 11.5 3 11.5 17 L 2.5 17 M 13 17 L 4 8.5 M 11.5 8.5 L 11.5 10.5 M 14 10.5 14 14 16.8 14 16.8 7 14 4.5 L",
        "settings" => "10 10 2.6 O 8.4 2.6 M 11.6 2.6 12.1 4.7 13.7 5.6 15.8 5 17.4 7.7 15.9 9.2 15.9 10.8 17.4 12.3 15.8 15 13.7 14.4 12.1 15.3 11.6 17.4 8.4 17.4 7.9 15.3 6.3 14.4 4.2 15 2.6 12.3 4.1 10.8 4.1 9.2 2.6 7.7 4.2 5 6.3 5.6 7.9 4.7 L Z",
        "arrow" => "16.5 10 M 3.5 10 L 8.5 5 M 3.5 10 8.5 15 L",
        "arrow-right" => "3.5 10 M 16.5 10 L 11.5 5 M 16.5 10 11.5 15 L",
        "search" => "9 9 5.4 O 13 13 M 16.8 16.8 L",
        "palette" => "10 17 M 6.5 16.1 4 13.6 3 10 4 6.4 6.5 3.9 10 3 13.5 3.7 16 5.6 17 8.4 16.2 10.8 14.2 11.8 12.2 11.8 11.2 12.6 11.1 13.8 11.7 14.9 11.4 16.3 10 17 L Z 6.4 9.6 0.6 O 8.6 6.4 0.6 O 12.4 6.6 0.6 O",
        "keyboard" => "3.7 5 M 16.3 5 17.6 6.3 17.6 13.7 16.3 15 3.7 15 2.4 13.7 2.4 6.3 L Z 5.8 8.4 M 5.8 8.5 L 8.6 8.4 M 8.6 8.5 L 11.4 8.4 M 11.4 8.5 L 14.2 8.4 M 14.2 8.5 L 7 11.8 M 13 11.8 L",
        "info" => "10 10 7 O 10 9.2 M 10 13.4 L 10 6.6 M 10 6.7 L",
        "min" => "5 10 M 15 10 L",
        "max" => "5.8 5.2 M 14.2 5.2 14.8 5.8 14.8 14.2 14.2 14.8 5.8 14.8 5.2 14.2 5.2 5.8 L Z",
        "restore" => "5 7.4 M 12.6 7.4 12.6 15 5 15 L Z 7.4 7.4 M 7.4 5 15 5 15 12.6 12.6 12.6 L",
        "fraction" => "6.8 2.4 M 13.2 2.4 13.2 7.6 6.8 7.6 L Z 4 10 M 16 10 L 6.8 12.4 M 13.2 12.4 13.2 17.6 6.8 17.6 L Z",
        "mixed" => "2 7 M 7 7 7 13 2 13 L Z 11.4 2.4 M 16.6 2.4 16.6 7.4 11.4 7.4 L Z 9.6 10 M 18.4 10 L 11.4 12.6 M 16.6 12.6 16.6 17.6 11.4 17.6 L Z",
        "check" => "4 10.5 M 8.2 14.5 16 5.8 L",
        "trig" => "15.5 3 M 15.5 16.5 3 16.5 L Z 15.5 13 M 12 13 12 16.5 L",
        _ => "",
    }
}

impl Art<'_> {
    /// The mark: two crescents, as in voidframe, around a division sign whose upper dot
    /// takes the accent.
    pub fn logo(&mut self, r: Rect, ink: Rgb, dot: Rgb) {
        let r = self.place(r);
        let u = r.w / 64.0;
        let mut p = PathBuilder::new();
        for turn in [false, true] {
            let mut arc = |cy: f32, q: f32, from: f32, to: f32, first: bool| {
                for i in 0..=48 {
                    let a = (from + (to - from) * i as f32 / 48.0).to_radians();
                    let (x, y) = (32.0 + q * a.cos(), cy + q * a.sin());
                    let (x, y) = if turn { (64.0 - x, 64.0 - y) } else { (x, y) };
                    let (x, y) = (r.x + x * u, r.y + y * u);
                    if first && i == 0 {
                        p.move_to(x, y)
                    } else {
                        p.line_to(x, y)
                    }
                }
            };
            arc(32.0, 28.0, 190.0, 350.0, true);
            arc(34.5, 23.0, 341.0, 196.0, false);
            p.close();
        }
        if let Some(p) = p.finish() {
            let paint = Paint { shader: Shader::SolidColor(rgba(ink, 1.0)), anti_alias: true, ..Default::default() };
            self.px.fill_path(&p, &paint, FillRule::Winding, self.at(), None);
        }
        let mirror = self.mirror.take();
        // Bolder where there are few pixels to show it.
        let v = u * if r.w * self.k < 22.0 { 1.2 } else { 1.0 };
        let (x, y) = r.mid();
        self.fill(rect(x - 12.5 * v, y - 2.6 * v, 25.0 * v, 5.2 * v), 1.6 * v, ink, 1.0);
        self.dot(x, y + 9.6 * v, 3.7 * v, ink);
        self.dot(x, y - 9.6 * v, 3.7 * v, dot);
        self.mirror = mirror;
    }
}

/// The application icon: the mark, off-white with an amber dot, on a dark tile.
pub fn app_icon(size: u32) -> Pixmap {
    let mut px = Pixmap::new(size, size).expect("icon size");
    let mut t = Type::new();
    let s = size as f32;
    let mut a = Art::new(&mut px, &mut t, Theme::new(0, true, 0), 1.0);
    a.fill(rect(0.0, 0.0, s, s), s * 0.22, [21, 21, 21], 1.0);
    // Small icons fill more of the tile.
    let w = s * if size <= 24 { 0.86 } else { 0.76 };
    a.logo(rect((s - w) / 2.0, (s - w) / 2.0, w, w), [237, 237, 237], [255, 178, 63]);
    px
}
