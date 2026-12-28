//! Drawing: colours, text, shapes and icons on a pixel buffer, in logical units.

use std::collections::HashMap;

use fontdue::{Font, FontSettings};
use tiny_skia::*;

use crate::typeset::{Ink, Tb};

pub type Rgb = [u8; 3];

/// Colours of the light and dark appearance.
#[derive(Clone, Copy, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub back: Rgb,
    pub panel: Rgb,
    pub number: Rgb,
    pub function: Rgb,
    pub line: Rgb,
    pub text: Rgb,
    pub dim: Rgb,
    pub accent: Rgb,
    pub on_accent: Rgb,
}

pub const ACCENTS: [(&str, Rgb, Rgb); 5] = [
    ("Blue", [76, 194, 255], [0, 103, 192]),
    ("Violet", [184, 160, 255], [107, 70, 193]),
    ("Green", [108, 214, 150], [16, 124, 65]),
    ("Orange", [255, 170, 92], [196, 84, 10]),
    ("Pink", [255, 145, 190], [191, 30, 105]),
];

impl Theme {
    pub fn new(dark: bool, accent: usize) -> Theme {
        let a = ACCENTS[accent.min(ACCENTS.len() - 1)];
        if dark {
            Theme {
                dark,
                back: [32, 32, 32],
                panel: [44, 44, 44],
                number: [59, 59, 59],
                function: [50, 50, 50],
                line: [58, 58, 58],
                text: [255, 255, 255],
                dim: [165, 165, 165],
                accent: a.1,
                on_accent: [0, 0, 0],
            }
        } else {
            Theme {
                dark,
                back: [243, 243, 243],
                panel: [250, 250, 250],
                number: [255, 255, 255],
                function: [249, 249, 249],
                line: [222, 222, 222],
                text: [27, 27, 27],
                dim: [98, 98, 98],
                accent: a.2,
                on_accent: [255, 255, 255],
            }
        }
    }
}

struct Glyph {
    x: i32,
    y: i32,
    w: usize,
    px: Vec<u8>,
}

/// The typeface and its rasterised glyphs.
pub struct Type {
    fonts: [Font; 2],
    cache: HashMap<(bool, char, u32), Glyph>,
}

impl Default for Type {
    fn default() -> Self {
        Type::new()
    }
}

impl Type {
    pub fn new() -> Type {
        let load = |b: &[u8]| Font::from_bytes(b, FontSettings::default()).expect("embedded font");
        Type {
            fonts: [
                load(include_bytes!("../assets/Inter-Regular.ttf")),
                load(include_bytes!("../assets/Inter-SemiBold.ttf")),
            ],
            cache: HashMap::new(),
        }
    }
    pub fn advance(&self, bold: bool, c: char, size: f32) -> f32 {
        self.fonts[bold as usize].metrics(c, size).advance_width
    }
    pub fn width(&self, bold: bool, s: &str, size: f32) -> f32 {
        s.chars().map(|c| self.advance(bold, c, size)).sum()
    }
    pub fn has(&self, c: char) -> bool {
        self.fonts[0].lookup_glyph_index(c) != 0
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
        Art { px, t, th, k, ox: 0.0, oy: 0.0 }
    }
    /// The same surface, borrowed again.
    pub fn again(&mut self, th: Theme) -> Art<'_> {
        Art { px: self.px, t: self.t, th, k: self.k, ox: self.ox, oy: self.oy }
    }
    fn at(&self) -> Transform {
        Transform::from_scale(self.k, self.k).post_translate(self.ox, self.oy)
    }
    pub fn fill(&mut self, r: Rect, q: f32, c: Rgb, a: f32) {
        let Some(p) = round_rect(r, q) else { return };
        let paint = Paint { shader: Shader::SolidColor(rgba(c, a)), anti_alias: true, ..Default::default() };
        self.px.fill_path(&p, &paint, FillRule::Winding, self.at(), None);
    }
    pub fn frame(&mut self, r: Rect, q: f32, c: Rgb, a: f32, w: f32) {
        if let Some(p) = round_rect(r, q) {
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
            if i == 0 {
                p.move_to(*x, *y)
            } else {
                p.line_to(*x, *y)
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
        let font = &self.t.fonts[bold as usize];
        let g = self.t.cache.entry((bold, c, size.to_bits())).or_insert_with(|| {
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
        for ch in s.chars() {
            self.char(bold, ch, size, x, base, c, 1.0);
            x += self.t.advance(bold, ch, size);
        }
        x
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
    }
    /// Draw into `r` only: whatever `f` paints outside is dropped.
    pub fn clipped(&mut self, r: Rect, f: impl FnOnce(&mut Art)) {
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
            self.stroke(&p, c, 1.0, (s * 0.068).max(1.0));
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
        "settings" => "10 10 2.7 O 10 10 6 O 10 1.8 M 10 4 L 10 16 M 10 18.2 L 1.8 10 M 4 10 L 16 10 M 18.2 10 L 4.2 4.2 M 5.7 5.7 L 14.3 14.3 M 15.8 15.8 L 15.8 4.2 M 14.3 5.7 L 5.7 14.3 M 4.2 15.8 L",
        "check" => "4 10.5 M 8.2 14.5 16 5.8 L",
        "trig" => "15.5 3 M 15.5 16.5 3 16.5 L Z 15.5 13 M 12 13 12 16.5 L",
        _ => "",
    }
}

/// The application icon.
pub fn app_icon(size: u32) -> Pixmap {
    let mut px = Pixmap::new(size, size).expect("icon size");
    let mut t = Type::new();
    let mut a = Art::new(&mut px, &mut t, Theme::new(true, 0), size as f32 / 64.0);
    a.fill(rect(4.0, 4.0, 56.0, 56.0), 14.0, [38, 40, 46], 1.0);
    a.fill(rect(11.0, 11.0, 42.0, 13.0), 4.5, [70, 74, 84], 1.0);
    a.fill(rect(39.0, 15.5, 10.0, 4.0), 2.0, [255, 255, 255], 1.0);
    for r in 0..2 {
        for c in 0..3 {
            let b = rect(11.0 + 14.5 * c as f32, 28.0 + 13.0 * r as f32, 13.0, 11.5);
            let on = (r, c) == (1, 2);
            a.fill(b, 4.0, if on { [76, 194, 255] } else { [104, 109, 122] }, 1.0);
        }
    }
    px
}
